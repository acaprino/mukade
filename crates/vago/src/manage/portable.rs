//! The launcher is the same executable as Vago, copied under the harness name.
//! It derives the environment and package entry point from the embedded
//! catalog. Marker contents are data, never a command to evaluate.
use super::*;
use marker::{PortableMarker, VersionEntry};
use std::collections::BTreeMap;

const MAKER: &str = "mukade/vago-npm-1";
fn binary(h: &str) -> String {
    format!(
        "{}{}",
        catalog::entry(h).unwrap().binary.name,
        std::env::consts::EXE_SUFFIX
    )
}
fn runtime() -> String {
    format!("node{}", std::env::consts::EXE_SUFFIX)
}
fn relative_home(h: &str) -> &'static str {
    match h {
        "codex" => "home/.codex",
        "pi" => "home/.pi/agent",
        "deepseek_harness" => "home/.dsh",
        "opencode" => "home/share/opencode",
        _ => "home",
    }
}

fn environment(h: &str) -> BTreeMap<String, marker::EnvSpec> {
    let mut vars = BTreeMap::new();
    let mut path = |key: &str, s: &str| {
        vars.insert(key.into(), marker::EnvSpec::Path { path: s.into() });
    };
    if let Some(key) = catalog::home_env(h) {
        path(key, relative_home(h));
    }
    for key in ["TEMP", "TMP", "TMPDIR"] {
        path(key, "tmp");
    }
    path("npm_config_cache", "cache/npm");
    match h {
        "claude_code" => path("CLAUDE_CODE_TMPDIR", "tmp"),
        "deepseek_harness" => path("DSH_AGENTS_HOME", "home/.agents"),
        "opencode" => {
            path("XDG_DATA_HOME", "home/share");
            path("XDG_CONFIG_HOME", "home/config");
            path("XDG_STATE_HOME", "home/state");
            path("XDG_CACHE_HOME", "cache/xdg");
        }
        _ => {}
    }
    for (key, value) in &catalog::entry(h).unwrap().update_switches.env {
        vars.insert(
            key.clone(),
            marker::EnvSpec::Value {
                value: value.clone(),
            },
        );
    }
    vars
}

fn read(root: &Path) -> Result<PortableMarker> {
    guard::contained(root, &root.join(marker::MARKER_FILE))?;
    let m = marker::parse_marker(&fs::read_to_string(root.join(marker::MARKER_FILE))?)?;
    let entry = catalog::entry(&m.harness).context("Unknown portable harness")?;
    ensure!(
        m.made_by.as_deref() == Some(MAKER)
            && m.home == relative_home(&m.harness)
            && m.program.source == "npm"
            && entry.npm_package.is_some()
            && m.program.package == entry.npm_package
            && m.env == environment(&m.harness),
        "This folder is not a managed Vago copy"
    );
    for key in m.program.versions.keys() {
        semver::Version::parse(key)?;
    }
    ensure!(
        m.program.versions.contains_key(&m.program.current),
        "Invalid current version"
    );
    Ok(m)
}

fn slot(root: &Path, m: &PortableMarker, v: &str) -> Result<PathBuf> {
    let name = m
        .program
        .versions
        .get(v)
        .and_then(|e| e.argv.first())
        .context("Missing version entry")?;
    ensure!(
        name.starts_with("build-") && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "Invalid version folder"
    );
    let path = root.join("versions").join(name);
    guard::contained(root, &path)?;
    Ok(path)
}

// Installer scripts and the launcher must see the same profile. In particular,
// OpenCode's postinstall probes its binary and creates a log.
fn configure(command: &mut Command, root: &Path, m: &PortableMarker) -> Result<()> {
    let h = &m.harness;
    let prefixes: &[&str] = match h.as_str() {
        "codex" => &["CODEX_", "OPENAI_"],
        "pi" => &["PI_"],
        "claude_code" => &["CLAUDE", "ANTHROPIC_"],
        "opencode" => &["OPENCODE"],
        _ => &["DSH_", "DEEPSEEK_"],
    };
    for (key, _) in std::env::vars_os() {
        let s = key.to_string_lossy().to_ascii_uppercase();
        if prefixes.iter().any(|k| s.starts_with(k))
            || matches!(s.as_str(), "NODE_OPTIONS" | "NODE_PATH")
        {
            command.env_remove(key);
        }
    }
    let home = root.join(&m.home);
    guard::contained(root, &home)?;
    for (name, spec) in &m.env {
        command.env(
            name,
            spec.try_resolve(root, root, &home, catalog::platform())?,
        );
    }
    for name in ["tmp", "cache"] {
        prepare(root, name)?;
    }

    command
        .env("NODE_COMPILE_CACHE", root.join("cache/node"))
        .env("npm_config_update_notifier", "false");
    Ok(())
}

fn install_flags(h: &str) -> &'static [&'static str] {
    match h {
        "opencode" | "claude_code" => &["--include=optional", "--ignore-scripts=false"],
        "pi" => &["--ignore-scripts"],
        _ => &["--include=optional"],
    }
}

fn launch_command(
    root: &Path,
    profile: &Path,
    m: &PortableMarker,
    args: &[OsString],
) -> Result<Command> {
    let h = &m.harness;
    ensure!(!guarded(h, args), "Manage portable versions from Mukade");
    let entry = catalog::entry(h).unwrap();
    let dir = slot(root, m, &m.program.current)?;
    let package = dir
        .join("node_modules")
        .join(entry.npm_package.as_ref().unwrap());
    guard::contained(&dir, &package.join("package.json"))?;
    let manifest: Value = serde_json::from_slice(&fs::read(package.join("package.json"))?)?;
    ensure!(
        manifest["name"] == m.program.package.as_ref().unwrap().as_str()
            && manifest["version"] == m.program.current,
        "Installed package identity changed"
    );
    let bin = manifest["bin"]
        .as_str()
        .or_else(|| manifest["bin"][&entry.binary.name].as_str())
        .context("No executable entry in package")?;
    let program = package.join(bin.strip_prefix("./").unwrap_or(bin));
    guard::contained(&package, &program)?;
    let mut command = if matches!(h.as_str(), "codex" | "pi" | "deepseek_harness")
        || program
            .extension()
            .is_some_and(|s| s == "js" || s == "mjs" || s == "cjs")
    {
        let node = dir.join(runtime());
        guard::contained(&dir, &node)?;
        let mut c = Command::new(node);
        c.arg(&program);
        c
    } else {
        Command::new(program)
    };
    configure(&mut command, profile, m)?;
    if h == "codex" && !args.iter().any(|arg| arg == "--no-daemon") {
        command.arg("--no-daemon");
    }
    command.args(args);
    Ok(command)
}

// Serialize first launch with other launchers after a move. Publish the
// new location last so a failed migration is retried rather than forgotten.
fn relocate_if_needed(root: &Path, m: &mut PortableMarker) -> Result<()> {
    if m.last_location.as_deref().map(Path::new) == Some(root) {
        return Ok(());
    }
    let id = root.join(".vago/id");
    guard::contained(root, &id)?;
    // Not the id itself: Windows would refuse to read it to whoever else is starting.
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(".vago/moving"))?;
    lock.lock()?;
    let own_id = fs::read(&id)?;
    *m = read(root)?;
    if let Some(old) = m.last_location.as_deref().map(Path::new) {
        if old == root {
            return Ok(());
        }
        ensure!(
            fs::read(old.join(".vago/id")).ok() != Some(own_id),
            "The original copy is still present. Only manage the original installation."
        );
        relocate::migrate(root, old, m)
            .context("Could not migrate portable settings. Close the harness and retry.")?;
    }
    let mut stamp = tempfile::NamedTempFile::new_in(root.join(".vago"))?;
    stamp.write_all(root.to_string_lossy().as_bytes())?;
    stamp.as_file().sync_all()?;
    stamp.persist(root.join(".vago/relocated"))?;
    m.last_location = Some(root.display().to_string());
    write_marker(root, m)
}

pub(crate) fn launcher(args: &[OsString]) -> Option<Result<u8>> {
    let path = std::env::current_exe().ok()?;
    let name = path.file_name()?;
    if !catalog::HARNESS_IDS
        .iter()
        .any(|id| name == std::ffi::OsStr::new(&binary(id)))
    {
        return None;
    }
    let root = path.parent()?;
    let root = marker::canonicalize_clean(root);
    let root = root.as_path();
    Some((|| {
        let mut m = read(root)?;
        ensure!(
            name == std::ffi::OsStr::new(&binary(&m.harness)),
            "Wrong portable launcher name"
        );
        // The runtime and all environment paths are relative to the launcher.
        // Leave registry discovery to the explicit scan of the new location.
        relocate_if_needed(root, &mut m)?;
        let status = launch_command(root, root, &m, args)?.status()?;
        Ok(status
            .code()
            .and_then(|c| u8::try_from(c).ok())
            .unwrap_or(1))
    })())
}

// A scan may discover a third-party marker. Management requires both
// the private local receipt and its matching installation identifier.
fn receipt(ctx: &FinderContext, folder: &Path) -> Result<PathBuf> {
    let path = folder.join(".vago/id");
    guard::contained(folder, &path).context("This portable copy was not created by Vago")?;
    let id = fs::read_to_string(path)?;
    ensure!(
        id.len() == 32 && id.bytes().all(|c| c.is_ascii_alphanumeric()),
        "Invalid portable identity"
    );
    Ok(data(ctx)?.join("managed").join(id))
}

fn issue_receipt(ctx: &FinderContext, p: &Plan, root: &Path) -> Result<()> {
    let dir = data(ctx)?.join("managed");
    fs::create_dir_all(&dir)?;
    let mut tmp = tempfile::Builder::new()
        .prefix("")
        .rand_bytes(32)
        .tempfile_in(&dir)?;
    let id = tmp.path().file_name().unwrap().to_owned();
    serde_json::to_writer(&mut tmp, &json!({"harness":p.harness,"folder":root}))?;
    tmp.as_file().sync_all()?;
    fs::create_dir(root.join(".vago"))?;
    fs::write(root.join(".vago/id"), id.as_encoded_bytes())?;
    tmp.keep()?;
    Ok(())
}

pub fn validate(p: &Plan, ctx: &FinderContext) -> Result<()> {
    let root = p.folder.as_ref().unwrap();
    let m = read(root)?;
    if let Some(launcher) = &p.executable {
        guard::contained(root, launcher)?;
    }
    let proof: Value = serde_json::from_slice(&fs::read(receipt(ctx, root)?).context(
        "This installation has no local receipt. Scanning alone grants no deletion rights.",
    )?)?;
    let original = Path::new(proof["folder"].as_str().context("Invalid local receipt")?);
    let id = fs::read(root.join(".vago/id"))?;
    let distinct = |folder: &Path| -> Result<bool> {
        if marker::canonicalize_clean(folder) == *root || !folder.try_exists()? {
            return Ok(true);
        }
        let file = folder.join(".vago/id");
        Ok(!file.try_exists()? || fs::read(file)? != id)
    };
    if let Some(registry) = ctx.portables_path.as_ref() {
        for item in
            marker::load_registry_carried_over(registry, ctx.legacy_portables_path.as_deref())?
                .portables
        {
            ensure!(
                distinct(Path::new(&item.folder))?,
                "Duplicate portable installation identifier. Only manage the original installation."
            );
        }
    }
    ensure!(
        proof["harness"] == m.harness && distinct(original)?,
        "The original copy is still present. Only manage the original installation."
    );
    ensure!(
        p.harness == m.harness && p.home == root.join(relative_home(&p.harness)),
        "Portable home mismatch"
    );
    guard::safe_root(ctx, root)?;
    for item in ["home", "versions", "cache", "tmp", ".vago"] {
        let path = root.join(item);
        if path.try_exists()? || path.is_symlink() {
            guard::contained(root, &path)?;
        }
    }
    Ok(())
}

pub fn creation(p: &mut Plan, req: &Request, ctx: &FinderContext) -> Result<()> {
    ensure!(
        catalog::entry(&p.harness).unwrap().npm_package.is_some(),
        "This harness has no supported portable distribution"
    );
    let root = req.portable.as_ref().unwrap();
    guard::safe_root(ctx, root)?;
    ensure!(
        !root.try_exists()? && !root.is_symlink() && root.parent().is_some_and(Path::is_dir),
        "Choose a new absolute folder under an existing directory"
    );
    ensure!(
        !root.starts_with(&p.home),
        "Choose a location outside the system profile"
    );
    p.target = root.display().to_string();
    p.method = "portable".into();
    p.version = None;
    p.executable = None;
    p.home = root.join(relative_home(&p.harness));
    p.source = "portable_marker".into();
    p.folder = Some(root.clone());
    p.steps.push(format!(
        "Create {} and its own launcher, runtime and profile",
        root.display()
    ));
    if p.harness == "codex" {
        p.warnings
            .push("The Codex app-server daemon may independently update its own files.".into());
    }
    Ok(())
}

pub fn clean(p: &mut Plan) -> Result<()> {
    let root = p.folder.clone().unwrap();
    let cache = root.join("cache/npm");
    if cache.try_exists()? {
        guard::contained(&root, &cache)?;
        p.remove_path(cache)?;
    }
    let m = read(&root)?;
    let mut retained = vec![slot(&root, &m, &m.program.current)?];
    if let Some(prev) = &m.program.previous {
        retained.push(slot(&root, &m, prev)?);
    }
    let mut paths = fs::read_dir(root.join("versions"))?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    for dir in paths {
        if !retained.contains(&dir)
            && dir
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("build-")
            && dir.join(".vago-build").is_file()
        {
            guard::contained(&root, &dir)?;
            p.remove_path(dir)?;
        }
    }
    Ok(())
}

pub fn plan(p: &mut Plan) -> Result<()> {
    let root = p.folder.clone().unwrap();
    match p.action.as_str() {
        "rollback" => {
            let m = read(&root)?;
            let previous = m
                .program
                .previous
                .context("No previous version to restore")?;
            p.steps.push(format!(
                "Activate version {previous}. Keep the current profile data."
            ));
            p.requested_version = Some(previous);
            p.warnings
                .push("Older programs may not support newer profile data.".into());
        }
        "uninstall" => {
            for file in fs::read_dir(&root)? {
                let name = file?.file_name();
                let name = name.to_string_lossy();
                ensure!(
                    matches!(
                        name.as_ref(),
                        "home" | "versions" | "cache" | "tmp" | ".vago" | marker::MARKER_FILE
                    ) || name == binary(&p.harness),
                    "Unexpected entry {name} in the portable folder. Move it out before removal."
                );
            }
            p.remove_path(root)?;
        }
        _ => {
            let v = system::version(p)?;
            let pkg = catalog::entry(&p.harness)
                .unwrap()
                .npm_package
                .as_ref()
                .unwrap();
            node::plan(p)?;
            p.steps.push(format!("Copy Node and run npm install --prefix <new version folder> --no-audit --no-fund {} {pkg}@{v}",install_flags(&p.harness).join(" ")));
            p.steps.push(
                "Verify the new copy, then switch the launcher and keep the previous version"
                    .into(),
            );
        }
    }
    Ok(())
}

fn prepare(root: &Path, name: &str) -> Result<()> {
    let path = root.join(name);
    ensure!(
        marker::canonicalize_clean(&path) == marker::canonicalize_clean(root).join(name),
        "Folder redirects outside its location"
    );
    fs::create_dir_all(&path)?;
    guard::contained(root, &path)
}

fn write_marker(root: &Path, m: &PortableMarker) -> Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer_pretty(&mut tmp, m)?;
    tmp.as_file().sync_all()?;
    tmp.persist(root.join(marker::MARKER_FILE))?;
    Ok(())
}

fn build(
    p: &Plan,
    root: &Path,
    profile: &Path,
    m: &mut PortableMarker,
    j: &mut Journal,
) -> Result<()> {
    let pkg = m.program.package.as_ref().unwrap();
    let dir = tempfile::Builder::new()
        .prefix("build-")
        .tempdir_in(root.join("versions"))?;
    let v = p.requested_version.as_deref().unwrap_or("latest");
    let mut tools = node::get(j)?;
    configure(&mut tools.npm, profile, m)?;
    isolate(&mut tools.npm, profile);
    j.note(
        "step",
        &format!("Install {pkg}@{v} in a new version folder"),
    )?;
    let status = tools
        .npm
        .args(["install", "--prefix"])
        .arg(dir.path())
        .args(["--no-audit", "--no-fund"])
        .args(install_flags(&p.harness))
        .arg(format!("{pkg}@{v}"))
        .current_dir(dir.path())
        .stdout(std::process::Stdio::null())
        .status()?;
    ensure!(
        status.success(),
        "Portable npm installation failed ({status})"
    );
    let file = dir
        .path()
        .join("node_modules")
        .join(pkg)
        .join("package.json");
    guard::contained(dir.path(), &file)?;
    let manifest: Value = serde_json::from_slice(&fs::read(file)?)?;
    let actual = manifest["version"]
        .as_str()
        .context("Package version missing")?;
    semver::Version::parse(actual)?;
    ensure!(
        manifest["name"] == pkg.as_str() && (v == "latest" || v == actual),
        "Unexpected npm package or version"
    );
    let name = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    fs::copy(&tools.node, dir.path().join(runtime()))?;
    fs::write(dir.path().join(".vago-build"), actual)?;
    let program = &mut m.program;
    if program.current != actual {
        if !program.current.is_empty() {
            program.previous = Some(program.current.clone());
        }
        program.current = actual.to_owned();
    }
    program
        .versions
        .retain(|v, _| Some(v) == program.previous.as_ref());
    program
        .versions
        .insert(actual.into(), VersionEntry { argv: vec![name] });
    let _ = dir.keep();
    Ok(())
}

pub fn initialize(h: &str, root: &Path, home: &Path) -> Result<()> {
    match h {
        "codex" => {
            let path = home.join("config.toml");
            if path.try_exists()? {
                guard::contained(root, &path)?;
                ensure!(path.is_file(), "Expected a portable Codex configuration");
                return Ok(());
            }
            let mut file = File::create_new(path)?;
            file.write_all(b"cli_auth_credentials_store = \"file\"\nmcp_oauth_credentials_store = \"file\"\ncheck_for_update_on_startup = false\n")?;
        }
        "opencode" => {
            prepare(root, "home/config/opencode")?;
            let file = File::create_new(root.join("home/config/opencode/opencode.json"))?;
            serde_json::to_writer(file, &json!({"update":"disable"}))?;
        }
        _ => {}
    }
    Ok(())
}

fn isolate(cmd: &mut Command, profile: &Path) {
    for name in [
        "HOME",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_CACHE_HOME",
        "XDG_CONFIG_HOME",
    ] {
        if !cmd.get_envs().any(|(key, _)| key == name) {
            cmd.env(name, profile.join("home"));
        }
    }
}

// Even --version can create sessions or logs. Test the program with a
// disposable profile before renaming any of the user's data.
pub fn preflight_reset(p: &Plan) -> Result<()> {
    let Some(exe) = &p.executable else {
        return Ok(());
    };
    let temp = tempfile::tempdir()?;
    let profile = temp.path();
    prepare(profile, relative_home(&p.harness))?;
    let mut command = if let Some(root) = &p.folder {
        launch_command(root, profile, &read(root)?, &[])?
    } else {
        let mut command = Command::new(exe);
        let trial = profile.join(relative_home(&p.harness));
        command.envs(home::probe_env_for_home(&p.harness, Some(&trial)));
        command
    };
    isolate(&mut command, profile);
    command.current_dir(profile);
    let probe = exe::probe_command(command, exe::VERSION_TIMEOUT);
    ensure!(
        probe.succeeded && !probe.placeholder,
        "Program failed its isolated version check. Repair it before resetting the profile."
    );
    let mut checked = p.clone();
    guard::fingerprint(&mut checked)?;
    ensure!(
        checked.fingerprint == p.fingerprint,
        "Profile changed during the program check. Review the plan again."
    );
    Ok(())
}

fn activate(root: &Path, p: &Plan, j: &mut Journal) -> Result<()> {
    let launcher = root.join(binary(&p.harness));
    let before = if p.action == "install" {
        None
    } else {
        Some(read(root)?)
    };
    let mut m = if let Some(previous) = &before {
        previous.clone()
    } else {
        let entry = catalog::entry(&p.harness).unwrap();
        marker::parse_marker(&json!({
            "schema":marker::PORTABLE_SCHEMA,"harness":p.harness,"made_by":MAKER,
            "name":root.file_name().unwrap().to_string_lossy(),"home":relative_home(&p.harness),
            "env":environment(&p.harness),"program":{"source":"npm","package":entry.npm_package,"current":""}
        }).to_string())?
    };
    if before.is_some() {
        relocate_if_needed(root, &mut m)?;
    }
    m.last_location = Some(root.display().to_string());
    for name in ["versions", "tmp", "cache/npm", relative_home(&p.harness)] {
        prepare(root, name)?;
    }
    if p.action == "install" {
        initialize(&p.harness, root, &p.home)?;
    }
    let trial = tempfile::tempdir_in(root.join("tmp"))?;
    prepare(trial.path(), relative_home(&p.harness))?;
    prepare(trial.path(), "cache/npm")?;
    if p.action == "rollback" {
        let prev = m.program.previous.take().unwrap();
        m.program.previous = Some(std::mem::replace(&mut m.program.current, prev));
    } else {
        build(p, root, trial.path(), &mut m, j)?;
    }
    j.note(
        "step",
        "Verify the staged program before switching versions",
    )?;
    let mut candidate = launch_command(root, trial.path(), &m, &[])?;
    isolate(&mut candidate, trial.path());
    candidate.current_dir(trial.path());
    let probe = exe::probe_command(candidate, exe::VERSION_TIMEOUT);
    ensure!(
        probe.succeeded && !probe.placeholder && probe.version.as_ref() == Some(&m.program.current),
        "The staged program failed its version check. Expected {}, received {:?}",
        m.program.current,
        probe.version
    );
    j.note("step", "Publish the launcher and version marker")?;
    if !launcher.try_exists()? || matches!(p.action.as_str(), "repair" | "update") {
        ensure!(!launcher.is_symlink(), "Unexpected launcher link");
        let tmp = tempfile::NamedTempFile::new_in(root)?;
        fs::copy(std::env::current_exe()?, tmp.path())
            .context("Copy the Vago launcher. If Mukade was updated, reopen it and retry.")?;
        tmp.persist(&launcher)?;
    }
    // The verified entry is exactly what the launcher dispatches. Running
    // it again against the live profile could mutate it before a failure.
    write_marker(root, &m)
}

pub fn apply(ctx: &FinderContext, p: &Plan, j: &mut Journal) -> Result<()> {
    let root = p.folder.as_ref().unwrap();
    let registry = ctx
        .portables_path
        .as_ref()
        .context("Missing portable registry")?;
    marker::load_registry_carried_over(registry, ctx.legacy_portables_path.as_deref())?;
    if p.action == "uninstall" {
        j.note("step", &format!("Remove portable {}", root.display()))?;
        let proof = receipt(ctx, root)?;
        fs::remove_dir_all(root)?;
        fs::remove_file(&proof)?;
        if let Some(id) = proof.file_name() {
            let original = data(ctx)?.join("managed-original").join(id);
            if original.is_file() {
                fs::remove_file(original)?;
            }
        }
        marker::update_registry(registry, |list| {
            list.portables.retain(|r| Path::new(&r.folder) != root);
        })?;
        return Ok(());
    }
    if p.action != "install" {
        let path = receipt(ctx, root)?;
        // A 0.1.8 launcher may already have changed last_location without
        // rebasing any settings. Its installation receipt still names the
        // previous folder. Only use that fallback on an explicit repair.
        let copy = marker::read_portable(root, &ctx.platform)?;
        let managed =
            marker::managed_copy(data(ctx)?, &copy).context("Missing portable receipt")?;
        if marker::needs_repair(&copy, &managed) {
            ensure!(
                p.action == "repair",
                "Use Repair to migrate this moved profile first."
            );
            relocate::migrate(root, &managed.folder, &read(root)?)?;
        }
        // Keep the original local proof so a 0.1.8 plugin registry can
        // still identify the old profile even when Repair ran first.
        if managed.folder != *root && managed.original.is_none() {
            let dir = data(ctx)?.join("managed-original");
            fs::create_dir_all(&dir)?;
            let mut original = tempfile::NamedTempFile::new_in(&dir)?;
            original.write_all(&fs::read(&path)?)?;
            original.as_file().sync_all()?;
            original.persist_noclobber(dir.join(&managed.id))?;
        }
        activate(root, p, j)?;
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut tmp, &json!({"harness":p.harness,"folder":root}))?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        return Ok(());
    }
    j.note("step", "Create the portable folder")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(root)?;
    }
    #[cfg(windows)]
    {
        fs::create_dir(root)?;
        // Do this on the empty directory, before putting any login data in it.
        let result=Command::new(system::tool("powershell.exe")?)
            .args(["-NoProfile","-NonInteractive","-Command",
                "$ErrorActionPreference='Stop'; $id=[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value; & icacls.exe $env:VAGO_NEW_FOLDER /inheritance:r /grant:r ('*'+$id+':(OI)(CI)F'); exit $LASTEXITCODE"])
            .env("VAGO_NEW_FOLDER",root).output()?;
        if !result.status.success() {
            let _ = fs::remove_dir(root);
            bail!("Cannot restrict the portable folder to your Windows account");
        }
    }
    // The chosen path is visible to other programs from creation onward.
    // Never recursively delete it on failure: it may now hold unrelated data.
    activate(root, p, j)
        .and_then(|_| issue_receipt(ctx, p, root))
        .with_context(|| {
            format!(
                "Installation incomplete. Inspect {} before retrying.",
                root.display()
            )
        })?;
    let copy = marker::read_portable(root, &ctx.platform)?;
    marker::update_registry(registry, |list| {
        marker::merge_into_registry(list, std::slice::from_ref(&copy), &ctx.platform)
    })?;
    Ok(())
}

// Only the top-level command can change the harness itself. A "plugin
// install" or a prompt containing the word "update" must still work.
fn guarded(h: &str, args: &[OsString]) -> bool {
    let mut ambiguous = false;
    let mut skip = false;
    for (index, arg) in args.iter().enumerate() {
        let arg = arg.to_string_lossy();
        if skip {
            skip = false;
            continue;
        }
        if arg == "--" {
            return false;
        }
        if arg.starts_with('-') {
            skip = matches!(
                arg.as_ref(),
                "-c" | "--config"
                    | "-m"
                    | "--model"
                    | "-C"
                    | "--cd"
                    | "--profile"
                    | "--color"
                    | "--provider"
                    | "--session"
                    | "--add-dir"
            ) || (arg == "-p" && h == "codex");
            ambiguous = !skip && !arg.contains('=');
            continue;
        }
        let blocked = match (h, arg.as_ref()) {
            ("claude_code", "install" | "update" | "upgrade")
            | ("codex", "update")
            | ("opencode", "upgrade" | "uninstall") => true,
            ("pi", "update") => {
                let mut extension = false;
                for extra in &args[index + 1..] {
                    match extra.to_string_lossy().as_ref() {
                        "self" | "pi" | "--self" | "--all" | "--force" => return true,
                        "--extensions" | "--models" => extension = true,
                        value if !value.starts_with('-') => extension = true,
                        _ => {}
                    }
                }
                !extension
            }
            _ => false,
        };
        if blocked {
            return true;
        }
        if !ambiguous {
            return false;
        }
        ambiguous = false;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_self_management_commands_are_blocked() {
        let blocked = |id: &str, cmd: &str| {
            guarded(
                id,
                &cmd.split_whitespace()
                    .map(OsString::from)
                    .collect::<Vec<_>>(),
            )
        };
        assert!(blocked("codex", "-c a=b -m model update"));
        assert!(blocked("codex", "--unknown value update"));
        assert!(blocked("claude_code", "install"));
        assert!(blocked("opencode", "uninstall"));
        assert!(blocked("pi", "update --all"));
        assert!(!blocked("pi", "update --extensions"));
        assert!(!blocked("claude_code", "plugin marketplace update"));
        assert!(!blocked("codex", "exec update"));
        assert!(!blocked("codex", "-m update exec"));
    }
}
