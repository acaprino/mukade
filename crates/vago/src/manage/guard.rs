use super::*;

pub fn plain(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            m.file_attributes() & 0x400 == 0,
            "Refusing reparse point {}",
            path.display()
        );
    }
    ensure!(
        !m.is_symlink() && (m.is_file() || m.is_dir()),
        "Refusing link or special file {}",
        path.display()
    );
    Ok(())
}

pub fn contained(root: &Path, path: &Path) -> Result<()> {
    plain(root)?;
    let relative = path
        .strip_prefix(root)
        .context("Outside the selected folder")?;
    ensure!(
        !relative.as_os_str().is_empty(),
        "Refusing to remove the root"
    );
    let mut at = root.to_owned();
    for piece in relative.components() {
        ensure!(
            matches!(piece, std::path::Component::Normal(_)),
            "Invalid path component"
        );
        at.push(piece);
        plain(&at)?;
    }
    ensure!(
        marker::canonicalize_clean(path).starts_with(marker::canonicalize_clean(root)),
        "Path escapes the selected folder"
    );
    Ok(())
}

pub fn remove(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // A directory junction must be unlinked as a directory. Never walk it.
        if m.file_attributes() & 0x410 == 0x410 {
            fs::remove_dir(path)?;
            return Ok(());
        }
    }
    if m.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn safe_root(ctx: &FinderContext, root: &Path) -> Result<()> {
    ensure!(
        root.is_absolute()
            && root.parent().is_some()
            && (cfg!(windows) || root.parent().and_then(Path::parent).is_some()),
        "Refusing a drive or filesystem root"
    );
    ensure!(
        marker::canonicalize_clean(root) == root,
        "Refusing redirected folder {}",
        root.display()
    );
    let user = ctx
        .vars
        .home
        .as_deref()
        .context("Cannot identify the user profile")?;
    for folder in [
        "Desktop",
        "Documents",
        "Downloads",
        "Pictures",
        "Music",
        "Videos",
        "AppData",
        "Library",
        ".ssh",
        ".gnupg",
        ".local",
        ".config",
        ".cache",
    ] {
        ensure!(
            marker::canonicalize_clean(&user.join(folder)) != root,
            "Refusing a shared user folder"
        );
    }
    for path in [
        Some(user),
        ctx.vars.local_app_data.as_deref(),
        ctx.vars.app_data.as_deref(),
        ctx.vars.xdg_data_home.as_deref(),
        ctx.vars.xdg_config_home.as_deref(),
        ctx.vago_data_dir.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        ensure!(
            !marker::canonicalize_clean(path).starts_with(root),
            "Refusing a user, application or data root"
        );
    }
    for name in [
        ".git",
        "Desktop",
        "Documents",
        "Windows",
        "etc",
        "Users",
        ".ssh",
        ".gnupg",
    ] {
        ensure!(
            !root.join(name).try_exists()?,
            "Refusing a shared data root containing {name}"
        );
    }
    Ok(())
}

pub fn home(p: &Plan, ctx: &FinderContext, d: &InstallationDescription) -> Result<()> {
    safe_root(ctx, &p.home)?;
    if p.action == "reset" {
        ensure!(
            p.harness != "hermes"
                && p.harness != "deepseek_harness"
                && !(cfg!(windows) && p.harness == "pi" && p.method != "npm" && p.folder.is_none()),
            "Reset is unavailable until profile recovery and running-process checks are verified for this installation."
        );
    }
    if let Some(folder) = &p.folder {
        safe_root(ctx, folder)?;
        if p.action == "uninstall" {
            return Ok(());
        }
    } else {
        let raw = match p.source.as_str() {
            "default" => catalog::home_default_on(&p.harness, &ctx.platform, &ctx.vars),
            "environment" | "persistent_environment" => {
                let key = catalog::home_env(&p.harness).unwrap_or("XDG_DATA_HOME");
                let value = if p.source == "environment" {
                    ctx.env.process_var(key, &ctx.platform)
                } else {
                    ctx.env.persistent_var(key, &ctx.platform)
                };
                value.map(|s| {
                    if p.harness == "opencode" {
                        Path::new(s).join("opencode")
                    } else {
                        PathBuf::from(s)
                    }
                })
            }
            _ => None,
        };
        ensure!(
            raw.as_deref() == Some(&p.home),
            "Refusing an indirect or redirected home. Set an explicit absolute home first."
        );
        for id in catalog::HARNESS_IDS.iter().filter(|id| **id != p.harness) {
            let other =
                home::resolve_system_home_with_budget(id, &ctx.platform, &ctx.vars, &ctx.env, None);
            if let Some(path) = other.path.map(PathBuf::from) {
                ensure!(
                    !(path.starts_with(&p.home) || p.home.starts_with(&path)),
                    "Home overlaps {id}"
                );
            }
        }
    }
    plain(&p.home)?;
    let evidence = d.inspection.parts.iter().any(|e| {
        let entry = Path::new(&e.path);
        e.exists
            && e.verified
            && matches!(e.kind.as_str(), "config" | "login" | "sessions" | "state")
            && entry.file_name() != Some(std::ffi::OsStr::new(".env"))
            && contained(&p.home, entry).is_ok()
    });
    ensure!(
        evidence,
        "No verified harness configuration, login or session store in this folder"
    );
    Ok(())
}

pub fn idle(p: &mut Plan, d: &InstallationDescription) -> Result<()> {
    let mut stopping = vec![];
    for s in d.inspection.services.iter().filter(|s| s.running) {
        let cmd = s
            .stop_command
            .as_ref()
            .with_context(|| format!("{} is running. Close it before continuing.", s.name))?;
        let args: Vec<_> = cmd.split_whitespace().skip(1).map(String::from).collect();
        ensure!(
            p.executable.is_some()
                && args.last().is_some_and(|s| s == "stop")
                && args.iter().all(|arg| arg
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))),
            "Stop {} first",
            s.name
        );
        if p.harness == "hermes" && args.len() > 2 {
            ensure!(
                args.len() == 4
                    && d.inspection.hermes_profiles.contains(&args[1])
                    && !args[1].starts_with('-'),
                "Stop the named gateway first"
            );
        }
        stopping.extend(s.pid);
        p.steps.push(format!("Stop {cmd} (will stay stopped)"));
        p.stops.push(args);
    }
    check_processes(p, &stopping)
}

fn busy(p: &Plan, image: &str, command: &str, pid: u32) -> bool {
    let name = image
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let name = name.trim_end_matches(".exe");
    let binary = &catalog::entry(&p.harness).unwrap().binary.name;
    let tenant = match p.harness.as_str() {
        "codex" => name == "codex-app" || name.starts_with("codex-"),
        "claude_code" => name.starts_with("claude"),
        "antigravity" => name.starts_with("antigravity"),
        "deepseek_harness" => name.starts_with("deepseek"),
        _ => false,
    };

    if [Some(&p.home), p.folder.as_ref(), p.executable.as_ref()]
        .into_iter()
        .flatten()
        .any(|path| {
            Path::new(image).starts_with(path)
                || command
                    .split_whitespace()
                    .any(|arg| Path::new(arg.trim_matches('"')).starts_with(path))
        })
    {
        return true;
    }
    if name == binary || tenant {
        return same_profile(p, pid);
    }
    if name.starts_with("node") || name.starts_with("python") || name == "bun" {
        let cmd = command.replace('\\', "/");
        return same_profile(p, pid)
            && (catalog::entry(&p.harness)
                .unwrap()
                .npm_package
                .as_ref()
                .is_some_and(|pkg| cmd.contains(pkg))
                || cmd.contains(&format!("/{binary}.js"))
                || (p.harness == "hermes" && cmd.contains("hermes")));
    }
    false
}

#[cfg(target_os = "linux")]
pub fn check_processes(p: &Plan, except: &[u32]) -> Result<()> {
    // A fork can briefly have the parent's image and no readable environment.
    // Recheck the whole process table after such a match. Never treat an
    // uninspectable process that remains present as proof that the home is free.
    if linux_owner(p, except)?.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(150));
        if let Some((pid, image)) = linux_owner(p, except)? {
            bail!(
                "Close process {pid} ({}) before managing {}",
                image.display(),
                p.harness
            );
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_owner(p: &Plan, except: &[u32]) -> Result<Option<(u32, PathBuf)>> {
    for entry in fs::read_dir("/proc")?.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if pid == std::process::id() || except.contains(&pid) {
            continue;
        }
        let dir = entry.path();
        let image = fs::read_link(dir.join("exe")).unwrap_or_default();
        let cmd = fs::read(dir.join("cmdline")).unwrap_or_default();
        let args = cmd
            .split(|c| *c == 0)
            .take(4)
            .map(String::from_utf8_lossy)
            .collect::<Vec<_>>()
            .join(" ");
        let root = p.folder.as_ref().unwrap_or(&p.home);
        let holds = |path: PathBuf| {
            fs::read_link(path).is_ok_and(|f| {
                f.starts_with(root) || p.remove.iter().any(|extra| f.starts_with(extra))
            })
        };
        let in_use = busy(p, &image.to_string_lossy(), &args, pid)
            || holds(dir.join("cwd"))
            || fs::read_dir(dir.join("fd"))
                .is_ok_and(|mut fds| fds.any(|fd| fd.is_ok_and(|f| holds(f.path()))));
        if in_use && dir.exists() {
            return Ok(Some((pid, image)));
        }
    }
    Ok(None)
}

#[cfg(not(target_os = "linux"))]
pub fn check_processes(p: &Plan, except: &[u32]) -> Result<()> {
    #[cfg(windows)]
    let list=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",
        "$ErrorActionPreference='Stop'; Get-CimInstance Win32_Process | ForEach-Object { '{0} {1} {2}' -f $_.ProcessId,$_.Name,$_.CommandLine }"]).output()?;
    #[cfg(not(windows))]
    let list = Command::new("ps")
        .args(["-axo", "pid=,comm=,args="])
        .output()?;
    ensure!(
        list.status.success() && !list.stdout.is_empty(),
        "Cannot check running harnesses"
    );
    for line in String::from_utf8_lossy(&list.stdout).lines() {
        let mut fields = line.split_whitespace();
        let Some(pid) = fields.next().and_then(|i| i.parse::<u32>().ok()) else {
            continue;
        };
        if pid == std::process::id() || except.contains(&pid) {
            continue;
        }
        let image = fields.next().unwrap_or("");
        ensure!(
            !busy(p, image, line, pid),
            "Close {image} (PID {pid}) before continuing"
        );
    }
    #[cfg(target_os = "macos")]
    if p.home.exists() {
        let files = Command::new("lsof")
            .args(["-t", "+D"])
            .arg(&p.home)
            .output()?;
        ensure!(
            files.stdout.is_empty() && files.stderr.is_empty(),
            "The home is in use or could not be checked"
        );
    }
    Ok(())
}

// Bind the confirmation to the selected files, including descendants. Hash
// metadata, never read credentials or follow a link when taking the inventory.
fn stamp(path: &Path, hash: &mut Sha256) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    if meta.is_file() && plain(path).is_ok() {
        use std::os::windows::fs::OpenOptionsExt;
        // An exclusive, read-only open catches owners outside the process catalog.
        File::options()
            .read(true)
            .share_mode(0)
            .open(path)
            .with_context(|| format!("{} is in use or inaccessible", path.display()))?;
    }
    hash.update(path.as_os_str().as_encoded_bytes());
    hash.update(meta.len().to_le_bytes());
    hash.update(format!("{:?}{:?}", meta.file_type(), meta.modified()?));
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        hash.update(meta.ino().to_le_bytes());
    }
    if meta.is_dir() && plain(path).is_ok() {
        let mut children = fs::read_dir(path)?
            .map(|e| e.map(|d| d.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        children.sort();
        for child in children {
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(
                    fs::symlink_metadata(&child)?.dev() == meta.dev(),
                    "Refusing to cross a mounted filesystem"
                );
            }
            stamp(&child, hash)?;
        }
    }
    Ok(())
}

pub fn fingerprint(p: &mut Plan) -> Result<()> {
    let mut hash = Sha256::new();
    if let Some(exe) = &p.executable
        && exe.is_file()
    {
        stamp(exe, &mut hash)?;
    }
    if let Some(folder) = &p.folder
        && p.action != "install"
    {
        stamp(&folder.join(marker::MARKER_FILE), &mut hash)?;
    }
    if p.action == "reset" {
        stamp(&p.home, &mut hash)?;
    }
    for path in &p.remove {
        stamp(path, &mut hash)?;
    }
    p.fingerprint = format!("{:x}", hash.finalize());
    Ok(())
}

// A name alone cannot identify a profile. Only look up the home keys of
// an already matched candidate and err on the side of keeping its data.
#[cfg(target_os = "linux")]
fn same_profile(p: &Plan, pid: u32) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(bytes) = fs::read(format!("/proc/{pid}/environ")) else {
        return true;
    };
    let get = |key: &str| {
        bytes
            .split(|c| *c == 0)
            .find_map(|e| e.strip_prefix(key.as_bytes())?.strip_prefix(b"="))
            .map(|b| PathBuf::from(std::ffi::OsStr::from_bytes(b)))
    };
    let vars = catalog::Vars {
        home: get("HOME"),
        xdg_data_home: get("XDG_DATA_HOME"),
        ..Default::default()
    };
    let dir = catalog::home_env(&p.harness)
        .and_then(get)
        .or_else(|| catalog::home_default_on(&p.harness, "linux", &vars));
    dir.is_none_or(|dir| marker::canonicalize_clean(&dir) == p.home)
}

#[cfg(not(target_os = "linux"))]
fn same_profile(_p: &Plan, _pid: u32) -> bool {
    true
}
