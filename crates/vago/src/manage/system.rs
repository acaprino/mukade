use super::*;
use semver::Version;
use std::process::Stdio;

#[derive(Debug, Clone)]
pub struct Program {
    pub(super) file: PathBuf,
    args: Vec<String>,
    script: Option<String>,
    env: Vec<(String, String)>,
}

pub fn tool(name: &str) -> Result<PathBuf> {
    exe::on_path(name).with_context(|| format!("{name} is required on PATH"))
}

fn npm_prefix(npm: &Path) -> Result<PathBuf> {
    let out = Command::new(npm).args(["prefix", "-g"]).output()?;
    ensure!(out.status.success(), "Cannot determine npm's global prefix");
    let path = PathBuf::from(String::from_utf8(out.stdout)?.trim());
    ensure!(path.is_absolute(), "Expected an absolute npm prefix");
    Ok(marker::canonicalize_clean(&path))
}

pub fn version(p: &mut Plan) -> Result<String> {
    if p.version.is_none()
        && p.harness == "codex"
        && p.method == "standalone"
        && p.action != "install"
    {
        let releases = p.home.join("packages/standalone/releases");
        let dir = p
            .exe()?
            .ancestors()
            .find(|f| f.parent() == Some(&releases))
            .context("Unknown Codex release path")?;
        let file = dir.join("codex-package.json");
        guard::contained(&releases, &file)?;
        let meta: Value = serde_json::from_slice(&fs::read(file)?)?;
        p.version = meta["version"].as_str().map(str::to_owned);
    }
    if p.action == "repair" {
        p.requested_version = Some(
            p.version
                .clone()
                .context("Cannot identify the version to repair")?,
        );
    }
    if p.action == "update" && p.requested_version.is_none() {
        let source = vago_core::versions::source_for(&p.harness, catalog::platform())
            .context("No release feed")?;
        let body = crate::http::fetch_text(
            &source.url,
            "application/vnd.npm.install-v1+json, application/json",
        )
        .map_err(anyhow::Error::msg)?;
        p.requested_version = Some(
            vago_core::versions::parse_feed(source.kind, &body, 5)
                .map_err(anyhow::Error::msg)?
                .0
                .context("No current release")?,
        );
    }
    if let Some(v) = &p.requested_version {
        let selected = Version::parse(v)?;
        if p.action == "update" {
            let current = Version::parse(
                p.version
                    .as_deref()
                    .context("Cannot compare the current version")?,
            )?;
            ensure!(
                selected >= current,
                "An update cannot install an older version"
            );
        }
        Ok(v.clone())
    } else {
        Ok("latest".into())
    }
}

fn vendor(p: &mut Plan, base: &str, interpreter: &str, arguments: Vec<String>) -> Result<Program> {
    let url = if base == "https://opencode.ai/v2/install" {
        base.to_owned()
    } else {
        format!("{base}.{}", if cfg!(windows) { "ps1" } else { "sh" })
    };
    let (file, mut args) = if cfg!(windows) {
        (
            tool("powershell.exe")?,
            vec![
                "-NoProfile".to_owned(),
                "-ExecutionPolicy".into(),
                "RemoteSigned".into(),
                "-File".to_owned(),
            ],
        )
    } else {
        (tool(interpreter)?, vec![])
    };
    args.extend(arguments);
    p.warnings.push(format!("Download and execute the vendor's installer from {url}. It can change PATH and shell settings."));
    p.explicit = true;
    Ok(Program {
        file,
        args,
        env: vec![],
        script: Some(url),
    })
}

fn known_launcher(ctx: &FinderContext, h: &str) -> Result<PathBuf> {
    let entry = catalog::entry(h).unwrap();
    let path = entry
        .binary
        .locations
        .on(&ctx.platform)
        .first()
        .and_then(|s| catalog::expand(s, &ctx.vars))
        .context("Unknown launcher location")?;
    ensure!(path.is_absolute(), "Expected an absolute launcher");
    Ok(path)
}

fn native_remove(p: &mut Plan, ctx: &FinderContext) -> Result<()> {
    let path = known_launcher(ctx, &p.harness)?;
    ensure!(
        marker::canonicalize_clean(&path) == p.exe()?,
        "Cannot prove ownership of this launcher"
    );
    match p.harness.as_str() {
        "codex" => {
            let program = p.home.join("packages/standalone");
            guard::contained(&p.home, &program)?;
            ensure!(
                p.exe()?.starts_with(program.join("releases")),
                "The selected release is outside this home"
            );
            if cfg!(windows) {
                let link = path.parent().unwrap();
                ensure!(
                    fs::read_link(link).is_ok(),
                    "Expected the Codex bin junction"
                );
                p.remove_path(link.to_owned())?;
            } else {
                ensure!(path.is_symlink(), "Expected a standalone launcher link");
                let helper = path.with_file_name("codex-code-mode-host");
                if helper.is_symlink() && marker::canonicalize_clean(&helper).starts_with(&program)
                {
                    p.remove_path(helper)?;
                }
                p.remove_path(path)?;
            }
            p.remove_path(program)?;
        }
        "claude_code" => {
            let root = catalog::expand("{xdg_data_home}/claude", &ctx.vars)
                .context("No native version folder")?;
            guard::plain(&root)?;
            ensure!(
                root.join("versions").is_dir(),
                "Missing Claude versions folder"
            );
            ensure!(
                !root.starts_with(&p.home) && !p.home.starts_with(&root),
                "Claude installation overlaps its profile"
            );
            let versions = root.join("versions");
            guard::contained(&root, &versions)?;
            ensure!(
                p.exe()?.starts_with(&versions) || cfg!(windows),
                "Unverified Claude launcher"
            );
            p.remove_path(path)?;
            p.remove_path(versions)?;
        }
        "antigravity" => p.remove_path(path)?,
        _ => bail!("No verified standalone removal method"),
    }
    p.warnings
        .push("Shell profile and PATH entries will remain.".into());
    Ok(())
}

pub fn plan(p: &mut Plan, req: &Request, ctx: &FinderContext) -> Result<()> {
    ensure!(
        p.action != "rollback",
        "Rollback is available on managed portable copies"
    );
    let entry = catalog::entry(&p.harness).unwrap();
    if p.action == "install" {
        p.method = req.method.clone().unwrap_or_else(|| {
            match p.harness.as_str() {
                "claude_code" => "native",
                "codex" => "standalone",
                "hermes" | "antigravity" => "script",
                _ => "npm",
            }
            .into()
        });
    }
    if p.action == "uninstall" {
        p.warnings
            .push("The program will be removed. Profile data will stay on disk.".into());
        if matches!(
            (p.harness.as_str(), p.method.as_str()),
            ("codex", "standalone") | ("claude_code", "native") | ("antigravity", "script")
        ) {
            return native_remove(p, ctx);
        }
    }
    let direct = |file: PathBuf, args: Vec<&str>| Program {
        file,
        args: args.into_iter().map(str::to_owned).collect(),
        env: vec![],
        script: None,
    };
    let action = p.action.clone();
    let method = p.method.clone();
    let mut cmd = match (entry.id.as_str(), method.as_str()) {
        (_, "npm") => {
            let pkg = entry.npm_package.as_ref().context("No npm distribution")?;
            let npm = tool("npm")?;
            let prefix = npm_prefix(&npm)?;
            let modules = prefix.join(if cfg!(windows) {
                "node_modules"
            } else {
                "lib/node_modules"
            });
            let package = modules.join(pkg);
            if action != "install" {
                let found =
                    exe::package_info(p.exe()?).context("Cannot verify the installed package")?;
                ensure!(
                    found.name.as_ref() == Some(pkg)
                        && marker::canonicalize_clean(&found.dir) == package,
                    "The selected copy does not belong to this npm prefix"
                );
            } else {
                ensure!(
                    !package.try_exists()?,
                    "This npm prefix already contains the package"
                );
            }
            let mut args = vec![
                if action == "uninstall" {
                    "uninstall".into()
                } else {
                    "install".into()
                },
                "--global".into(),
                "--prefix".into(),
                prefix.display().to_string(),
            ];
            if action == "repair" {
                args.push("--force".into());
            }
            args.push(if action == "uninstall" {
                pkg.clone()
            } else {
                format!("{pkg}@{}", version(p)?)
            });
            Program {
                file: npm,
                args,
                env: vec![],
                script: None,
            }
        }
        ("codex", "standalone") => {
            let v = version(p)?;
            let launcher = known_launcher(ctx, "codex")?;
            if action != "install" {
                ensure!(
                    marker::canonicalize_clean(&launcher) == p.exe()?
                        && p.exe()?
                            .starts_with(p.home.join("packages/standalone/releases")),
                    "Only a verified standalone launcher can be managed"
                );
            }
            let mut cmd = vendor(p, "https://chatgpt.com/codex/install", "sh", vec![])?;
            cmd.env.push((
                "CODEX_INSTALL_DIR".into(),
                launcher.parent().unwrap().display().to_string(),
            ));
            cmd.env.push(("CODEX_NON_INTERACTIVE".into(), "1".into()));
            cmd.env.push(("CODEX_RELEASE".into(), v));
            p.warnings
                .push("The standalone launcher takes precedence over npm and bun copies.".into());
            if action == "repair" {
                p.steps.push(
                    "Stage the existing standalone release and restore it if verification fails"
                        .into(),
                );
            }
            cmd
        }
        ("claude_code", "native") => {
            let v = version(p)?;
            p.warnings
                .push("The installer can change the update channel and Claude settings.".into());
            if action == "install" {
                vendor(p, "https://claude.ai/install", "bash", vec![v])?
            } else {
                let mut cmd = direct(p.exe()?.to_owned(), vec!["install", &v]);
                if action == "repair" {
                    cmd.args.push("--force".into());
                }
                cmd
            }
        }
        ("opencode", "script") => {
            if action == "uninstall" {
                // OpenCode's curl uninstall leaves a manual removal step
                // and deletes shared caches. Remove only the proven binary.
                let bin = ctx
                    .vars
                    .home
                    .as_deref()
                    .context("Unknown user home")?
                    .join(".opencode/bin");
                let path = bin.join("opencode");
                guard::contained(&bin, &path)?;
                ensure!(
                    path == p.exe()? && path.is_file(),
                    "Unknown OpenCode launcher"
                );
                p.remove_path(path)?;
                p.warnings
                    .push("Shell profile, cache and PATH entries will remain.".into());
                return Ok(());
            } else {
                ensure!(!cfg!(windows), "Use npm on Windows");
                let v = version(p)?;
                vendor(
                    p,
                    "https://opencode.ai/v2/install",
                    "bash",
                    if v == "latest" {
                        vec![]
                    } else {
                        vec!["--version".into(), v]
                    },
                )?
            }
        }
        ("hermes", "script") => {
            ensure!(
                req.version.is_none(),
                "A source installation does not accept a version number"
            );
            match action.as_str() {
                "install" => {
                    p.warnings.push(
                        "The Hermes installer may request elevated access for system dependencies."
                            .into(),
                    );
                    vendor(p, "https://hermesagent.com/install", "bash", vec![])?
                }
                "repair" => direct(p.exe()?.to_owned(), vec!["pm", "repair"]),
                // Vago already requires confirmation of this exact plan. Without --yes
                // Hermes prompts again on closed stdin and reports cancellation as success.
                // The default mode keeps the profile. Never pass --full or --data here.
                "uninstall" => direct(p.exe()?.to_owned(), vec!["uninstall", "--yes"]),
                _ => direct(p.exe()?.to_owned(), vec!["update", "--yes"]),
            }
        }
        ("antigravity", "winget") if cfg!(windows) => {
            let verb = if action == "update" {
                "upgrade"
            } else {
                action.as_str()
            };
            let mut cmd = direct(
                tool("winget")?,
                vec![verb, "--id", "Google.AntigravityCLI", "--exact"],
            );
            if let Some(v) = &req.version {
                version(p)?;
                cmd.args.extend(["--version".into(), v.clone()]);
            }
            cmd
        }
        ("antigravity", "script") => {
            ensure!(
                req.version.is_none(),
                "The installer only supplies the latest release"
            );
            if action == "update" {
                direct(p.exe()?.to_owned(), vec!["update"])
            } else {
                if action == "repair" {
                    p.warnings
                        .push("Reinstalling also updates this copy to the latest release.".into());
                }
                vendor(p, "https://antigravity.google/cli/install", "bash", vec![])?
            }
        }
        (_, "apt" | "dnf" | "apk") => bail!(
            "Use {method} to manage this system package. Vago never requests administrator access."
        ),
        _ => bail!(
            "No verified {} method for {} ({method}). Use the original installer.",
            action,
            entry.display
        ),
    };
    cmd.env
        .extend(home::probe_env_for_home(&p.harness, Some(&p.home)));
    if let Some(url) = &cmd.script {
        p.steps.push(format!("Download {url} over HTTPS"));
    }
    for (name, value) in &cmd.env {
        p.steps.push(format!("{name}={value}"));
    }
    p.steps.push(format!(
        "Run {} {} {:?}",
        cmd.file.display(),
        if cmd.script.is_some() {
            "<downloaded script>"
        } else {
            ""
        },
        cmd.args
    ));
    p.program = Some(cmd);
    Ok(())
}

pub fn verify(p: &Plan, exe: &Path, expected: Option<&str>, j: &mut Journal) -> Result<()> {
    j.note("step", &format!("Verify {} --version", exe.display()))?;
    let probe = exe::probe_version_with_env(
        exe,
        &home::probe_env_for_home(&p.harness, Some(&p.home)),
        exe::VERSION_TIMEOUT,
    );
    ensure!(
        probe.succeeded && !probe.placeholder,
        "{} did not pass --version",
        exe.display()
    );
    if let Some(v) = expected {
        ensure!(
            probe.version.as_deref() == Some(v)
                || (v.contains('-') && exe::package_version(exe).as_deref() == Some(v)),
            "Expected {v}, found {:?}",
            probe.version
        );
    }
    Ok(())
}

fn install(ctx: &FinderContext, p: &Plan, program: &Program, j: &mut Journal) -> Result<()> {
    let mut command = Command::new(&program.file);
    let temp = tempfile::tempdir()?;
    if let Some(url) = &program.script {
        j.note("step", &format!("Fetch {url}"))?;
        let path = temp.path().join(if cfg!(windows) {
            "install.ps1"
        } else {
            "install.sh"
        });
        let status = Command::new(tool(if cfg!(windows) { "curl.exe" } else { "curl" })?)
            .args([
                "-q",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "-fsSL",
                "--max-time",
                "120",
                "-o",
            ])
            .arg(&path)
            .arg(url)
            .status()?;
        ensure!(
            status.success(),
            "Could not download the official installer"
        );
        if cfg!(windows) {
            command
                .args(&program.args[..4])
                .arg(&path)
                .args(&program.args[4..]);
        } else {
            command.arg(&path).args(&program.args);
        }
    } else {
        command.args(&program.args);
    }
    j.note("step", &format!("Run {}", program.file.display()))?;
    command
        .envs(program.env.iter().cloned())
        .current_dir(temp.path());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x10);
    }
    // Keep stdout reserved for the JSON response even for noisy installers.
    // On Windows CREATE_NEW_CONSOLE supplies the installer its own terminal.
    command.stdout(Stdio::from(std::io::stderr()));
    let status = command.status()?;
    ensure!(
        status.success(),
        "{} failed ({status})",
        program.file.display()
    );
    if p.action == "uninstall" {
        ensure!(
            !p.exe()?.try_exists()?,
            "The selected program is still present. Check the original installer."
        );
        return Ok(());
    }
    let mut fresh = ctx.clone();
    fresh.probe_versions = false;
    let list = finder::find_installations(&fresh, Some(&p.harness));
    let path=list.installations.iter().filter(|r|r.kind=="system" && !r.bundled && r.method==p.method)
        .filter_map(|r|r.executable.as_ref()).map(|e|Path::new(&e.path))
        .find(|path|p.method!="npm" || path.starts_with(&program.args[3]) || exe::package_info(path).is_some_and(|i|marker::canonicalize_clean(&i.dir).starts_with(&program.args[3])))
        .context("The installer finished but the expected program was not found. Check PATH and refresh.")?;
    verify(p, path, p.requested_version.as_deref(), j)
}

pub fn apply(ctx: &FinderContext, p: &Plan, j: &mut Journal) -> Result<()> {
    let Some(program) = &p.program else {
        for path in &p.remove {
            j.note("step", &format!("Remove {}", path.display()))?;
            guard::remove(path)?;
        }
        return Ok(());
    };
    if p.method == "standalone" && p.action == "repair" {
        let releases = p.home.join("packages/standalone/releases");
        let dir = p
            .exe()?
            .ancestors()
            .find(|f| f.parent() == Some(&releases))
            .context("Unknown Codex release path")?;
        guard::contained(&p.home, dir)?;
        let backup = tempfile::tempdir_in(&releases)?;
        let saved = backup.path().join("original");
        j.note("step", "Move installed release aside")?;
        fs::rename(dir, &saved)?;
        if let Err(e) = install(ctx, p, program, j) {
            let backup = backup.keep();
            if dir.exists() {
                fs::rename(dir, backup.join("failed"))?;
            }
            fs::rename(&saved, dir)?;
            return Err(e);
        }
        Ok(())
    } else {
        install(ctx, p, program, j)
    }
}
