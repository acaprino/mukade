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
        ".cargo",
        ".aws",
        ".kube",
        ".npm",
        ".vscode",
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
    // A generic file name such as config.toml or settings.json is not
    // evidence that an arbitrary project directory belongs to a harness.
    if p.folder.is_none()
        && p.action == "reset"
        && catalog::home_default_on(&p.harness, &ctx.platform, &ctx.vars).as_ref() != Some(&p.home)
    {
        let specific = match p.harness.as_str() {
            "codex" => &[
                "state_5.sqlite",
                "session_index.jsonl",
                "packages/standalone",
                "sessions",
            ][..],
            "claude_code" => &[".credentials.json", "projects", "history.jsonl"][..],
            "opencode" => &["opencode.db"][..],
            "pi" => &["sessions"][..],
            "antigravity" => &["conversation_summaries.db"][..],
            _ => &[][..],
        };
        ensure!(
            specific.iter().any(|name| {
                let path = p.home.join(name);
                contained(&p.home, &path).is_ok()
                    && (path.is_file()
                        || (path.is_dir()
                            && path
                                .read_dir()
                                .is_ok_and(|mut entries| entries.next().is_some())))
            }),
            "Cannot verify ownership of this custom profile. Refusing to erase it."
        );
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

// Apply the same exclusions to sidecars, XDG subfolders, native program
// directories and recovery as to the main home. Resolve links only in
// parents of deletion targets: unlinking a launcher preserves its target.
fn under(path: &Path, root: &Path) -> bool {
    if cfg!(windows) {
        Path::new(&path.to_string_lossy().to_lowercase())
            .starts_with(root.to_string_lossy().to_lowercase())
    } else {
        path.starts_with(root)
    }
}

pub fn protect(ctx: &FinderContext, p: &Plan) -> Result<()> {
    let mut roots = p.remove.clone();
    if p.action == "reset" {
        roots.push(p.home.clone());
    }
    if roots.is_empty() {
        return Ok(());
    }
    let mut protected = Vec::new();
    for &id in catalog::HARNESS_IDS {
        if id == p.harness && p.folder.is_none() && p.action != "uninstall" {
            continue;
        }
        let other =
            home::resolve_system_home_with_budget(id, &ctx.platform, &ctx.vars, &ctx.env, None);
        if let Some(path) = other.path {
            protected.push(PathBuf::from(path));
        }
        if let Some(path) = catalog::home_default_on(id, &ctx.platform, &ctx.vars) {
            protected.push(path);
        }
        if let Some(path) =
            home::resolve_system_config(id, &ctx.platform, &ctx.vars, &ctx.env).and_then(|c| c.path)
        {
            protected.push(PathBuf::from(path));
        }
    }
    if p.action == "uninstall" && p.folder.is_none() {
        protected.push(p.home.clone());
    }
    if let Some(path) = ctx.portables_path.as_deref() {
        for entry in marker::load_registry_carried_over(path, ctx.legacy_portables_path.as_deref())?
            .portables
        {
            let folder = marker::canonicalize_clean(Path::new(&entry.folder));
            if p.folder.as_ref() != Some(&folder) && folder.is_dir() {
                protected.push(folder);
            }
        }
    }
    for root in roots {
        if root.is_dir() && plain(&root).is_ok() {
            safe_root(ctx, &root)?;
        }
        for other in &protected {
            let path = marker::canonicalize_clean(other);
            // A standalone Codex stores its program under its own home.
            let own_program = p.action == "uninstall"
                && p.method == "standalone"
                && p.harness == "codex"
                && path == p.home
                && root == p.home.join("packages/standalone");
            ensure!(
                own_program || (!under(&path, &root) && !under(&root, &path)),
                "Refusing to remove {} because it overlaps the protected profile or installation {}",
                root.display(),
                path.display()
            );
        }
    }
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

#[cfg(windows)]
fn windows_arguments(line: &str) -> Result<Vec<String>> {
    use windows_sys::Win32::{Foundation::LocalFree, UI::Shell::CommandLineToArgvW};
    if line.trim().is_empty() {
        return Ok(vec![]);
    }
    let wide: Vec<_> = line.encode_utf16().chain([0]).collect();
    let mut count = 0;
    // SAFETY: the command line is NUL-terminated. Windows returns a single
    // LocalAlloc block of count pointers to NUL-terminated UTF-16 strings.
    unsafe {
        let argv = CommandLineToArgvW(wide.as_ptr(), &mut count);
        ensure!(!argv.is_null(), "Cannot read Windows command arguments");
        let args = std::slice::from_raw_parts(argv, count as usize)
            .iter()
            .map(|&ptr| {
                let mut n = 0;
                while *ptr.add(n) != 0 {
                    n += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(ptr, n))
            })
            .collect();
        LocalFree(argv.cast());
        Ok(args)
    }
}

fn references(p: &Plan, image: &str, arguments: impl IntoIterator<Item = impl AsRef<str>>) -> bool {
    let matches = |arg: &str| {
        let value = arg
            .strip_prefix("--")
            .and_then(|v| v.split_once('='))
            .map_or(arg, |(_, v)| v);
        let path = marker::strip_verbatim_prefix(Path::new(value.trim_matches('"')));
        [Some(&p.home), p.folder.as_ref(), p.package.as_ref()]
            .into_iter()
            .flatten()
            .chain(&p.remove)
            .any(|candidate| under(&path, candidate))
    };
    matches(image) || arguments.into_iter().any(|a| matches(a.as_ref()))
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

    #[cfg(target_os = "linux")]
    if references(p, image, command.split('\0')) {
        return true;
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    if references(p, image, command.split_whitespace()) {
        return true;
    }
    if name == binary || tenant {
        return same_profile(p, pid);
    }
    if name.starts_with("node") || name.starts_with("python") || name == "bun" {
        // A runtime belongs to the package it runs, not to an arbitrary
        // word later in its command line or to an unrelated project/pi.js.
        #[cfg(any(windows, target_os = "linux"))]
        let mut argv = command.split('\0');
        #[cfg(not(any(windows, target_os = "linux")))]
        let mut argv = command.split_whitespace();
        let script = argv.nth(1).unwrap_or_default();
        let package_script = catalog::entry(&p.harness)
            .unwrap()
            .npm_package
            .as_ref()
            .is_some_and(|pkg| {
                let path = script.replace('\\', "/").to_ascii_lowercase();
                path.contains(&format!("/node_modules/{pkg}/"))
                    || path.starts_with(&format!("node_modules/{pkg}/"))
            });
        let hermes = p.harness == "hermes"
            && (script.contains("hermes")
                || (script == "-m"
                    && argv
                        .next()
                        .is_some_and(|module| module.starts_with("hermes"))));
        return (package_script || hermes) && same_profile(p, pid);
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
            .join("\0");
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

#[cfg(any(windows, test))]
fn working_inside(p: &Plan, cwd: Option<&Path>) -> bool {
    cwd.is_some_and(|path| {
        let path = marker::canonicalize_clean(path);
        under(&path, &p.home)
            || p.folder.as_ref().is_some_and(|root| under(&path, root))
            || p.remove.iter().any(|root| under(&path, root))
    })
}

#[cfg(windows)]
pub fn check_processes(p: &Plan, except: &[u32]) -> Result<()> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Process {
        process_id: u32,
        name: String,
        executable_path: Option<String>,
        command_line: Option<String>,
    }
    let list=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",
        "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $rows=@(Get-CimInstance Win32_Process | Select-Object ProcessId,Name,ExecutablePath,CommandLine); ConvertTo-Json -Compress -InputObject $rows"]).output()?;
    ensure!(list.status.success(), "Cannot check running harnesses");
    let rows: Vec<Process> =
        serde_json::from_slice(&list.stdout).context("Unreadable Windows process table")?;
    ensure!(!rows.is_empty(), "Cannot check running harnesses");
    // CIM does not expose the current directory. Read it once per process,
    // including unrelated programs with no profile path in their arguments.
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new().context("Cannot check process working directories")?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always),
    );
    for row in rows {
        let pid = row.process_id;
        if pid == std::process::id() || except.contains(&pid) {
            continue;
        }
        let image = row.executable_path.as_deref().unwrap_or(&row.name);
        let line = row.command_line.as_deref().unwrap_or_default();
        let args = windows_arguments(line)?;
        let cwd = system
            .process(Pid::from_u32(pid))
            .and_then(|process| process.cwd());
        let direct = references(p, image, args.iter()) || working_inside(p, cwd);
        // A portable launcher inherits the caller's environment, then
        // switches homes in its child. Its own location is authoritative.
        if !direct && !busy(p, image, &args.join("\0"), pid) {
            continue;
        }
        let other_portable = Path::new(image).ancestors().skip(1).take(6).any(|dir| {
            dir.join(marker::MARKER_FILE).is_file()
                && marker::read_portable(dir, "windows")
                    .is_ok_and(|copy| copy.harness == p.harness && !under(&p.home, &copy.folder))
        });
        if direct || !other_portable {
            bail!("Close {} (PID {pid}) before continuing", row.name);
        }
    }
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn check_processes(p: &Plan, except: &[u32]) -> Result<()> {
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
fn stamp(path: &Path, hash: &mut Sha256, removal: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    if removal && meta.is_file() && plain(path).is_ok() {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        // An exclusive open catches owners outside the process catalog. It asks only for the
        // right to delete: a read makes the antivirus scan every file, minutes on a Pi copy.
        File::options()
            .access_mode(DELETE)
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
            if removal && child.is_dir() && plain(&child).is_ok() {
                ensure!(
                    !child.join(marker::MARKER_FILE).try_exists()?,
                    "Nested portable installation in {}. Move it out first.",
                    child.display()
                );
            }
            stamp(&child, hash, removal)?;
        }
    }
    Ok(())
}

pub fn fingerprint(p: &mut Plan) -> Result<()> {
    let mut hash = Sha256::new();
    if let Some(exe) = &p.executable
        && exe.is_file()
    {
        stamp(exe, &mut hash, false)?;
    }
    if let Some(folder) = &p.folder
        && p.action != "install"
    {
        stamp(&folder.join(marker::MARKER_FILE), &mut hash, false)?;
    }
    for file in &p.tools {
        stamp(file, &mut hash, false)?;
        let actual = fs::canonicalize(file)?;
        if actual != *file {
            stamp(&actual, &mut hash, false)?;
        }
    }
    if let Some(program) = &p.program {
        stamp(&program.file, &mut hash, false)?;
        let actual = fs::canonicalize(&program.file)?;
        if actual != program.file {
            stamp(&actual, &mut hash, false)?;
        }
    }
    if p.action == "reset" {
        stamp(&p.home, &mut hash, true)?;
    }
    for path in &p.remove {
        if path.is_dir() && plain(path).is_ok() && p.folder.as_ref() != Some(path) {
            ensure!(
                !path.join(marker::MARKER_FILE).try_exists()?,
                "Refusing to remove a portable installation"
            );
        }
        stamp(path, &mut hash, true)?;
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

#[cfg(any(windows, test))]
fn matches_windows_home(p: &Plan, get: impl Fn(&str) -> Option<PathBuf>) -> bool {
    let vars = catalog::Vars {
        home: get("USERPROFILE").or_else(|| get("HOME")),
        xdg_data_home: get("XDG_DATA_HOME"),
        local_app_data: get("LOCALAPPDATA"),
        app_data: get("APPDATA"),
        xdg_config_home: get("XDG_CONFIG_HOME"),
    };
    let home = if p.harness == "opencode" {
        vars.xdg_data_home.as_ref().map(|dir| dir.join("opencode"))
    } else {
        catalog::home_env(&p.harness).and_then(&get)
    }
    .or_else(|| catalog::home_default_on(&p.harness, "windows", &vars));
    let Some(home) = home.filter(|dir| dir.is_absolute()) else {
        return true;
    };
    let home = marker::canonicalize_clean(&home);
    if under(&home, &p.home) || under(&p.home, &home) {
        return true;
    }
    // OpenCode's cache/config/state roots can be shared even with different data homes.
    if p.harness == "opencode" {
        for (key, default) in [
            ("XDG_CACHE_HOME", ".cache"),
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_STATE_HOME", ".local/state"),
        ] {
            if let Some(dir) = get(key).or_else(|| vars.home.as_ref().map(|h| h.join(default))) {
                let other = marker::canonicalize_clean(&dir.join("opencode"));
                if p.remove
                    .iter()
                    .any(|r| under(&other, r) || under(r, &other))
                {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(windows)]
fn same_profile(p: &Plan, pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    // Only query the matched harness PID. No process environment goes to
    // the journal, IPC or error messages. Unknown ownership remains busy.
    let Ok(mut system) = System::new() else {
        return true;
    };
    let pid = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
    );
    let Some(process) = system.process(pid) else {
        return true;
    };
    matches_windows_home(p, |key| {
        process.environ().iter().find_map(|pair| {
            let (name, value) = pair.to_str()?.split_once('=')?;
            (name.eq_ignore_ascii_case(key) && !value.is_empty()).then(|| PathBuf::from(value))
        })
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn same_profile(_p: &Plan, _pid: u32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_program_working_under_the_profile_blocks_maintenance() {
        let base = tempfile::tempdir().unwrap();
        let home = base.path().join("Profile (È) 日本");
        for action in ["clean", "reset"] {
            let p = Plan {
                home: home.clone(),
                action: action.to_owned(),
                ..Default::default()
            };
            assert!(working_inside(&p, Some(&home.join("project/subfolder"))));
            assert!(!working_inside(
                &p,
                Some(&base.path().join("Profile (È) 日本-other"))
            ));
            assert!(!working_inside(&p, None));
        }
    }

    #[test]
    fn node_does_not_own_pi_just_because_of_a_filename_or_an_argument() {
        let p = Plan {
            harness: "pi".into(),
            home: std::env::temp_dir().join("not-used"),
            ..Default::default()
        };
        assert!(busy(
            &p,
            "node.exe",
            "node\0C:\\Some Folder\\node_modules\\@earendil-works\\pi-coding-agent\\dist\\cli.js",
            u32::MAX
        ));
        for script in [
            "/project/pi.js",
            "/project/other.js\0@earendil-works/pi-coding-agent",
        ] {
            assert!(!busy(&p, "node.exe", &format!("node\0{script}"), u32::MAX));
        }
    }

    #[test]
    fn same_harness_different_windows_profile() {
        let base = tempfile::tempdir().unwrap();
        let a = base.path().join("Box A (日本語)");
        let b = base.path().join("Box B");
        for (h, key, tail) in [
            ("pi", "PI_CODING_AGENT_DIR", ""),
            ("codex", "CODEX_HOME", ""),
            ("claude_code", "CLAUDE_CONFIG_DIR", ""),
            ("opencode", "XDG_DATA_HOME", "opencode"),
        ] {
            let p = Plan {
                home: if tail.is_empty() {
                    a.clone()
                } else {
                    a.join(tail)
                },
                harness: h.into(),
                ..Default::default()
            };
            assert!(matches_windows_home(&p, |name| (name == key).then(|| a.clone())));
            assert!(!matches_windows_home(&p, |name| (name == key).then(|| b.clone())));
            assert!(matches_windows_home(&p, |_| None));
            let arg = format!("--profile={}", p.home.display());
            assert!(references(&p, "node.exe", [arg]));
            for arg in [
                format!(r"\\?\{}", p.home.join("sessions/a (1).jsonl").display()),
                format!(r"--file=\\?\{}", p.home.display()),
            ] {
                assert!(references(&p, "node.exe", [arg]));
            }
            assert!(!references(
                &p,
                "node.exe",
                [format!("{}-other", p.home.display())]
            ));
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_argv_preserves_quoted_paths() {
        let args = windows_arguments(
            r#""C:\Program Files\node.exe" "--profile=D:\Mukade Test (È)\日本語" "a b""#,
        )
        .unwrap();
        assert_eq!(
            args,
            [
                r"C:\Program Files\node.exe",
                r"--profile=D:\Mukade Test (È)\日本語",
                "a b"
            ]
        );
    }
}
