use crate::storage::*;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// The harness kinds Mukade has an adapter for: every list of them is this one.
pub const HARNESSES: [&str; 7] = [
    "claude-code",
    "codex",
    "opencode",
    "pi",
    "hermes",
    "antigravity",
    "deepseek",
];
pub fn supported(h: &str) -> bool {
    HARNESSES.contains(&h)
}
/// The user folder of an Antigravity target. Its configuration folder is `<user folder>/.gemini/config`,
/// where agy keeps its plugins; agy is pointed at the user folder, through `USERPROFILE` and `HOME`.
pub fn antigravity_home(root: &Path) -> Result<PathBuf> {
    let named = |folder: &Path, name: &str| {
        folder
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    root.parent()
        .filter(|gemini| named(root, "config") && named(gemini, ".gemini"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .context("For Antigravity, choose the .gemini/config folder of a user folder: agy keeps its plugins there")
}
pub fn config(target: &Value) -> Result<PathBuf> {
    let root = Path::new(str_field(target, "root")?);
    Ok(root.join(match str_field(target, "harness")? {
        "opencode" => "opencode.json",
        "pi" => "settings.json",
        _ => bail!("No direct configuration adapter"),
    }))
}
pub fn command(
    exe: &str,
    args: &[String],
    env: &[(&str, &str)],
    cwd: Option<&Path>,
) -> Result<String> {
    command_with_limit(exe, args, env, cwd, Duration::from_secs(120))
}

fn command_with_limit(
    exe: &str,
    args: &[String],
    env: &[(&str, &str)],
    cwd: Option<&Path>,
    limit: Duration,
) -> Result<String> {
    ensure!(!exe.trim().is_empty(), "Harness executable is missing");
    ensure!(
        !Path::new(exe)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ["cmd", "bat", "ps1"]
                .iter()
                .any(|blocked| ext.eq_ignore_ascii_case(blocked))),
        "Choose a native executable (for npm harnesses use a verified Node launcher)"
    );
    use std::io::{Read, Seek, SeekFrom};
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut c = Command::new(exe);
    // A mirror nested under a profile and a digest can exceed MAX_PATH in
    // .git/objects/pack even for a short plugin name. Keep Git settings local.
    #[cfg(windows)]
    if Path::new(exe).file_name().is_some_and(|name| {
        name.eq_ignore_ascii_case("git") || name.eq_ignore_ascii_case("git.exe")
    }) {
        c.args(["-c", "core.longpaths=true"]);
    }
    c.args(args.iter().map(|s| native_arg(s)))
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .env("NO_COLOR", "1")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("FORCE_COLOR");
    for (k, v) in env {
        c.env(k, native_arg(v));
    }
    if let Some(p) = cwd {
        c.current_dir(p);
    }
    let mut tree =
        crate::process_tree::ProcessTree::spawn(c).with_context(|| format!("Cannot run {exe}"))?;
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(s) = tree.try_wait()? {
            break s;
        }
        if Instant::now() > deadline {
            tree.stop();
            bail!("Command timed out after {} seconds", limit.as_secs())
        }
        thread::sleep(Duration::from_millis(30));
    };
    drop(tree);
    // A daemon inheriting an output handle cannot hold up EOF on a regular file.
    let read_output = |file: &mut fs::File| -> Result<String> {
        file.seek(SeekFrom::Start(0))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    let stdout = read_output(&mut stdout)?;
    let stderr = read_output(&mut stderr)?;
    ensure!(
        status.success(),
        "{REFUSED}{}",
        if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        }
    );
    Ok(stdout)
}
/// How the error of a harness command that ran and failed starts.
const REFUSED: &str = "Harness command failed: ";
/// Whether the harness ran the command and failed it: not an executable that is missing, nor a
/// command that timed out.
fn refused(error: &anyhow::Error) -> bool {
    error.to_string().starts_with(REFUSED)
}
/// A harness program running beside Mukade: its process id and the project folders it was started on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub pid: u32,
    pub projects: Vec<String>,
}
/// agy refused to replace an installed plugin because Windows had its folder in use: agy moves the
/// installed copy aside before it copies the new one. `sessions` are the agy processes running at that
/// moment. On 2026-12-02 the holders were the MCP servers that two Antigravity IDE sessions had started
/// with the plugin's folder as their working folder; the plugin stayed as it was.
#[derive(Debug)]
pub struct InUse {
    pub plugin: String,
    /// The name Windows lists the harness's processes under (`agy.exe`).
    pub image: String,
    pub sessions: Vec<Session>,
}
impl InUse {
    /// What happened, what stays as it was and what to do. `others` counts the changes of the same
    /// apply that did not run because this one stopped it: the next plan holds this plugin back
    /// (`holds`) and lets them through, but only while a session is there to wait for.
    pub fn message(&self, others: usize) -> String {
        let plugin = &self.plugin;
        if self.sessions.is_empty() {
            return format!(
                "Windows did not let agy replace {plugin}: a program is using its folder. {plugin} stays as it was. Close that program, then apply again."
            );
        }
        let said = format!(
            "Windows did not let agy replace {plugin}: its folder is in use, and {}. {plugin} stays as it was.",
            sessions_phrase(&self.sessions, false)
        );
        match others {
            0 => format!("{said} Close Antigravity, then apply again."),
            1 => format!(
                "{said} Close Antigravity to update it. 1 other change was not applied: apply again now, and {plugin} waits until those sessions are closed."
            ),
            n => format!(
                "{said} Close Antigravity to update it. {n} other changes were not applied: apply again now, and {plugin} waits until those sessions are closed."
            ),
        }
    }
}
impl std::fmt::Display for InUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message(0))
    }
}
impl std::error::Error for InUse {}

/// A sharing violation from a native command, including an Antigravity replacement already
/// recognized above. The Windows error number survives translation of the command output.
pub fn files_in_use(error: &anyhow::Error) -> bool {
    error.is::<InUse>()
        || error.chain().any(|cause| {
            let message = cause.to_string();
            message.starts_with(REFUSED) && message.contains("(os error 32)")
        })
}

/// Why a plan holds `plugin` back: the sessions that had it in use at the last try are still running.
pub fn held(plugin: &str, sessions: &[Session]) -> String {
    if sessions.is_empty() {
        return format!(
            "Windows could not replace {plugin} because its folder was in use. Mukade will check again shortly."
        );
    }
    format!(
        "Windows did not let agy replace {plugin} at the last try: its folder was in use, and {}. Close Antigravity, then apply again.",
        sessions_phrase(sessions, true)
    )
}
/// "1 Antigravity session is open (alpha)", "2 Antigravity sessions are still open (alpha, beta)".
fn sessions_phrase(sessions: &[Session], still: bool) -> String {
    let (noun, verb) = if sessions.len() == 1 {
        ("session", "is")
    } else {
        ("sessions", "are")
    };
    let still = if still { " still" } else { "" };
    let mut projects: Vec<&str> = vec![];
    for project in sessions.iter().flat_map(|s| &s.projects) {
        if !projects.contains(&project.as_str()) {
            projects.push(project);
        }
    }
    let named = if projects.is_empty() {
        String::new()
    } else {
        format!(" ({})", projects.join(", "))
    };
    format!(
        "{} Antigravity {noun} {verb}{still} open{named}",
        sessions.len()
    )
}
/// Whether agy failed because it could not move the installed copy aside: agy's own words, which Windows
/// does not translate, unlike the reason it appends (seen on 2026-12-02).
fn moved_aside_refused(error: &anyhow::Error) -> bool {
    let said = format!("{error:#}");
    refused(error) && said.contains("moving the installed plugin") && said.contains(" aside")
}
/// The file name Windows lists a harness's processes under: the executable's own, with `.exe` when it
/// names none. None for a name that is not a plain file name.
fn image_name(executable: &str) -> Option<String> {
    let name = Path::new(executable).file_name()?.to_str()?;
    let name = if Path::new(name).extension().is_some() {
        name.to_owned()
    } else {
        format!("{name}.exe")
    };
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .then_some(name)
}
/// The folders a command line names with `--add-dir=`, as Antigravity IDE starts its agy sessions, each
/// by its last name.
// shortcut: a folder whose path holds " --" is cut there, enough for the folders Antigravity IDE passes;
// read the process's own arguments if one ever is.
#[cfg_attr(not(windows), allow(dead_code))]
fn projects(command_line: &str) -> Vec<String> {
    command_line
        .split("--add-dir=")
        .skip(1)
        .filter_map(|rest| {
            let path = rest.split(" --").next()?.trim().trim_matches('"');
            let name = path
                .trim_end_matches(['\\', '/'])
                .rsplit(['\\', '/'])
                .next()?;
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}
/// The processes of `image` running now, with the projects each was started on. Asked of Windows once,
/// when agy refuses; one that cannot be asked gives the running ids alone.
#[cfg(windows)]
pub fn sessions(image: &str) -> Vec<Session> {
    let script = format!(
        "try {{ [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false) }} catch {{}}; ConvertTo-Json -Compress -InputObject @(Get-CimInstance Win32_Process -Filter \"Name='{image}'\" | Select-Object ProcessId,CommandLine)"
    );
    let args = ["-NoProfile", "-NonInteractive", "-Command", script.as_str()].map(String::from);
    let listed = command("powershell", &args, &[], None)
        .ok()
        .and_then(|out| serde_json::from_str::<Value>(out.trim()).ok());
    match listed.as_ref().and_then(Value::as_array) {
        Some(listed) => listed
            .iter()
            .filter_map(|p| {
                let pid = u32::try_from(p["ProcessId"].as_u64()?).ok()?;
                Some(Session {
                    pid,
                    projects: projects(p["CommandLine"].as_str().unwrap_or("")),
                })
            })
            .collect(),
        None => running(image)
            .into_iter()
            .map(|pid| Session {
                pid,
                projects: vec![],
            })
            .collect(),
    }
}
#[cfg(not(windows))]
pub fn sessions(_image: &str) -> Vec<Session> {
    vec![]
}
/// The ids of the processes of `image` running now, from `tasklist`, which is quick: every plan with a
/// hold asks it. Its text is read leniently, since Windows writes it in the console's code page.
#[cfg(windows)]
pub fn running(image: &str) -> std::collections::BTreeSet<u32> {
    use std::os::windows::process::CommandExt;
    let filter = format!("IMAGENAME eq {image}");
    let Ok(out) = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH", "/FI", filter.as_str()])
        .stdin(Stdio::null())
        .creation_flags(0x08000000)
        .output()
    else {
        return Default::default();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split("\",\"");
            let name = fields.next()?.trim_start_matches('"');
            let pid = fields.next()?;
            if name.eq_ignore_ascii_case(image) {
                pid.parse().ok()
            } else {
                None
            }
        })
        .collect()
}
#[cfg(not(windows))]
pub fn running(_image: &str) -> std::collections::BTreeSet<u32> {
    Default::default()
}
fn native_arg(value: &str) -> String {
    if let Some(rest) = value.strip_prefix("\\\\?\\UNC\\") {
        return format!("\\\\{rest}");
    }
    value
        .strip_prefix("\\\\?\\")
        .or_else(|| value.strip_prefix("//?/"))
        .unwrap_or(value)
        .to_owned()
}
/// Resolve recognized npm shims without passing the shim or any plugin
/// arguments to cmd.exe. The package, command and entry must agree.
fn npm_entry(shim: &Path, harness: &str) -> Result<PathBuf> {
    let (binary, package) = match harness {
        "codex" => ("codex", "@openai/codex"),
        "claude-code" => ("claude", "@anthropic-ai/claude-code"),
        "opencode" => ("opencode", "@opencode/cli"),
        "deepseek" => ("dsh", "@deepseek-ai/dsh"),
        _ => bail!("Unsupported npm launcher"),
    };
    ensure!(
        shim.file_name()
            .and_then(|v| v.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case(&format!("{binary}.cmd"))),
        "Unexpected npm launcher name"
    );
    let bin = shim.parent().context("Missing npm binary directory")?;
    let modules = if bin.ends_with(".bin") {
        bin.parent().context("Missing npm installation")?.to_owned()
    } else {
        bin.join("node_modules")
    };
    let pkg = modules.join(package);
    let meta = read(&pkg.join("package.json"))?;
    let entry = meta["bin"][binary]
        .as_str()
        .or_else(|| meta["bin"].as_str())
        .context("Missing npm executable")?;
    let entry = entry.strip_prefix("./").unwrap_or(entry);
    let expected = match harness {
        "codex" => entry == "bin/codex.js",
        "claude-code" => matches!(
            entry,
            "cli.js" | "bin/claude.exe" | "bin/claude.js" | "bin/claude"
        ),
        "opencode" => matches!(
            entry,
            "bin/opencode.exe"
                | "bin/opencode"
                | "bin/opencode.js"
                | "bin/opencode.cjs"
                | "index.js"
        ),
        "deepseek" => entry == "lib/bin.js",
        _ => false,
    };
    ensure!(
        expected && meta["name"] == package,
        "Unrecognized npm package or entry"
    );
    let contents = fs::read_to_string(shim)?
        .replace('\\', "/")
        .to_ascii_lowercase();
    ensure!(
        contents.contains(&format!("/{package}/{entry}")),
        "npm shim does not point at the expected entry"
    );
    let file = pkg.join(entry).canonicalize()?;
    ensure!(
        file.is_file()
            && file.starts_with(pkg.canonicalize()?)
            && pkg.canonicalize()?.starts_with(modules.canonicalize()?),
        "npm entry outside package"
    );
    Ok(file)
}

/// Preserve the private installation identity when a path is reused.
/// Only managed copies created here have a matching local receipt.
pub(crate) fn managed_id(dir: &Path) -> Option<String> {
    let ctx = vago_core::finder::FinderContext::for_scan();
    let copy = vago_core::marker::read_portable(dir, &ctx.platform).ok()?;
    Some(vago_core::marker::managed_copy(&ctx.vago_data_dir?, &copy)?.id)
}

fn npm_node(program: &Path) -> Result<PathBuf> {
    let binary = if cfg!(windows) { "node.exe" } else { "node" };
    let node = program
        .parent()
        .context("Missing npm binary directory")?
        .join(binary);
    if node.is_file() {
        Ok(node)
    } else {
        vago_core::exe::on_path(binary).context("Node.js is required for npm plugins")
    }
}

/// Unwrap a verified Windows npm `.cmd` shim into a direct `(executable, prefix_args)` invocation
/// so callers never pass arguments through `cmd.exe`. Non-`.cmd` paths pass through unchanged.
pub fn unwrap_npm_launcher(program: &str, harness: &str) -> Result<(String, Vec<String>)> {
    let path = Path::new(program);
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd"))
    {
        return Ok((program.to_owned(), Vec::new()));
    }
    let entry = npm_entry(path, harness)?;
    let entry_str = entry.to_str().context("Invalid npm entry path")?.to_owned();
    if entry.extension().is_some_and(|ext| {
        ext.eq_ignore_ascii_case("js")
            || ext.eq_ignore_ascii_case("mjs")
            || ext.eq_ignore_ascii_case("cjs")
    }) {
        let node = npm_node(path)?;
        let node_str = node.to_str().context("Invalid node path")?.to_owned();
        Ok((node_str, vec![entry_str]))
    } else {
        Ok((entry_str, Vec::new()))
    }
}

fn validate_launcher(program: &Path, harness: &str) -> Result<()> {
    if matches!(harness, "pi" | "opencode") {
        return Ok(());
    }
    let ext = program
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    let choice = match harness {
        "codex" => "Choose codex.exe or the codex.cmd installed by npm.",
        "claude-code" => "Choose claude.exe or the claude.cmd installed by npm.",
        "deepseek" => "Choose dsh.exe or the dsh.cmd installed by npm.",
        _ => "Choose the harness's native executable.",
    };
    if ext.eq_ignore_ascii_case("cmd") {
        let entry = npm_entry(program, harness).context(choice)?;
        #[cfg(windows)]
        if entry
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("js"))
        {
            npm_node(program).context(choice)?;
        }
        #[cfg(not(windows))]
        let _ = entry;
    }
    ensure!(
        !ext.eq_ignore_ascii_case("bat")
            && !ext.eq_ignore_ascii_case("ps1")
            && !(cfg!(windows) && ext.is_empty() && program.is_file()),
        "{choice}"
    );
    Ok(())
}

pub(crate) fn target_program(target: &Value) -> Result<PathBuf> {
    use vago_core::{catalog, exe, marker};
    let h = str_field(target, "harness")?;
    let root = Path::new(str_field(target, "root")?);
    let harness = match h {
        "claude-code" => "claude_code",
        "deepseek" => "deepseek_harness",
        id => id,
    };
    if supported(h)
        && let Some(data) = vago_core::finder::FinderContext::for_scan().vago_data_dir
    {
        ensure!(
            !data
                .join("locks")
                .join(format!("{harness}.lock"))
                .try_exists()?,
            "Finish the interrupted harness reset before reading this profile."
        );
    }
    let supplied = target["executable"].as_str().unwrap_or_default();
    let mut path = PathBuf::from(exe::spawnable(supplied));
    if h == "codex" {
        path = exe::stable_codex_launcher(&path);
    }
    validate_launcher(&path, h)?;
    let actual = marker::canonicalize_clean(&path);
    if let Some(id) = target["portable_id"].as_str() {
        ensure!(
            actual.parent().and_then(managed_id).as_deref() == Some(id),
            "This portable copy moved or was replaced. Scan its new folder before syncing."
        );
    }
    if let Some(dir) = actual
        .parent()
        .filter(|dir| dir.join(marker::MARKER_FILE).is_file())
    {
        let copy = marker::read_portable(dir, catalog::platform())
            .context("Unreadable portable launcher metadata")?;
        if let Some(data) = vago_core::finder::FinderContext::for_scan().vago_data_dir
            && let Some(proof) = marker::managed_copy(&data, &copy)
        {
            ensure!(
                !marker::needs_repair(&copy, &proof),
                "Use Repair on this moved copy before syncing plugins."
            );
        }
        let profile = copy.config.as_deref().unwrap_or(&copy.home);
        ensure!(
            copy.harness == harness
                && marker::canonicalize_clean(&copy.launcher) == actual
                && marker::canonicalize_clean(profile) == marker::canonicalize_clean(root),
            "The portable launcher uses a different profile. Choose the matching installation."
        );
    }
    Ok(path)
}

fn run(target: &Value, args: &[String]) -> Result<String> {
    let h = str_field(target, "harness")?;
    let root = str_field(target, "root")?;
    let home;
    let env: Vec<(&str, &str)> = match h {
        "claude-code" => vec![("CLAUDE_CONFIG_DIR", root)],
        "codex" => vec![("CODEX_HOME", root)],
        "pi" => vec![("PI_CODING_AGENT_DIR", root)],
        "deepseek" => vec![("DSH_HOME", root)],
        "hermes" => vec![("HERMES_HOME", root)],
        // agy has no variable of its own: it reads its user home (ADR-0039), and HOME alone is ignored on Windows.
        "antigravity" => {
            home = antigravity_home(Path::new(root))?
                .to_string_lossy()
                .into_owned();
            vec![("USERPROFILE", home.as_str()), ("HOME", home.as_str())]
        }
        _ => bail!("No command adapter for {h}"),
    };
    let program = target_program(target)?;
    #[cfg(windows)]
    if program
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd"))
    {
        let entry = npm_entry(&program, h)?;
        if entry
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("js"))
        {
            let node = npm_node(&program)?;
            let mut argv = vec![entry.to_str().context("Invalid npm path")?.to_owned()];
            argv.extend_from_slice(args);
            return command(
                node.to_str().context("Invalid node path")?,
                &argv,
                &env,
                None,
            );
        }
        return command(
            entry.to_str().context("Invalid npm executable")?,
            args,
            &env,
            None,
        );
    }
    command(
        program.to_str().context("Invalid program path")?,
        args,
        &env,
        None,
    )
}
pub fn inventory(target: &Value, receipts: &Value) -> Value {
    let tid = target["id"].as_str().unwrap_or("");
    let h = target["harness"].as_str().unwrap_or("");
    // Some clients initialise their home even for a list command. A paused
    // profile is never a reason to run the client or touch that directory.
    if target["enabled"] == false {
        return json!({"target_id":tid,"complete":false,"supported":supported(h),"unscanned":true,
            "error":null,"warnings":[],"broken":[],"plugins":[],"fingerprint":""});
    }
    let result = scan_root(target).and_then(|root| {
        // Catalog installations can be absent from [plugins]. Remember the
        // configuration only when it was stable throughout the observation.
        let codex_state = (h == "codex").then(|| codex_plugin_state(root)).flatten();
        let (mut entries, fingerprint, broken) = scan_profile(target, root)?;
        let warnings: Vec<&Value> = broken.iter().map(|b| &b["message"]).collect();
        for p in &mut entries {
            let name = plugin_name(h, p);
            p["plugin_name"] = name;
        }
        let mut inventory = json!({"target_id":tid,"complete":true,"supported":supported(h),"error":null,"warnings":warnings,"broken":broken,"plugins":entries,"fingerprint":fingerprint});
        if let Some(state) = codex_state
            && codex_plugin_state(root).as_ref() == Some(&state)
        {
            inventory["codex_plugin_state"] = json!(state);
        }
        bind_receipts(&mut inventory, tid, receipts);
        Ok(inventory)
    });
    match result {
        Ok(v) => v,
        Err(e) => {
            json!({"target_id":tid,"complete":false,"supported":supported(h),"error":format!("{e:#}"),"warnings":[],"broken":[],"plugins":[],"fingerprint":""})
        }
    }
}
/// Ownership belongs to the registry. A cached observation of the host's files must show
/// the same owners as a fresh scan after an adoption, takeover or removal from the list.
pub(crate) fn bind_receipts(inventory: &mut Value, target_id: &str, receipts: &Value) {
    let Some(plugins) = inventory["plugins"].as_array_mut() else {
        return;
    };
    // A snapshot rebinds every cached profile. Index its receipts once,
    // preserving the first match if an older registry has duplicate keys.
    let mut owners = std::collections::HashMap::new();
    for (key, receipt) in receipts.as_object().into_iter().flatten() {
        if receipt["target_id"] == target_id
            && let Some(id) = receipt["native_id"].as_str()
        {
            owners.entry(id).or_insert((key, receipt));
        }
    }
    for plugin in plugins {
        let Some(fields) = plugin.as_object_mut() else {
            continue;
        };
        fields.remove("registry_id");
        fields.remove("receipt_id");
        fields.remove("component");
        plugin["managed"] = json!(false);
        if let Some((key, receipt)) = plugin["id"].as_str().and_then(|id| owners.get(id)) {
            plugin["managed"] = json!(true);
            plugin["registry_id"] = receipt["plugin_id"].clone();
            plugin["receipt_id"] = json!(key);
            if let Some(component) = receipt.get("component") {
                plugin["component"] = component.clone();
            }
        }
    }
}
/// What is installed on the target, the fingerprint of what was read, and what is broken: what the
/// harness holds that it cannot load itself and Mukade read around (`codex_broken_marketplaces`), each
/// `{"name","message","plugins"}`: the marketplace, the sentence for the person, and the ids of the
/// plugins the harness has configured from it. The inventory carries them as `broken`, and their
/// sentences as `warnings`.
fn scan(target: &Value) -> Result<(Vec<Value>, String, Vec<Value>)> {
    scan_profile(target, scan_root(target)?)
}

fn scan_root(target: &Value) -> Result<&Path> {
    target_program(target)?;
    let h = str_field(target, "harness")?;
    ensure!(
        supported(h),
        "Plugin installation adapter not available for {h}"
    );
    let root = Path::new(str_field(target, "root")?);
    ensure!(
        root.is_dir(),
        "Target configuration directory does not exist: {}",
        native_arg(&root.to_string_lossy())
    );
    ensure!(
        !root.is_symlink(),
        "Linked configuration roots are not supported"
    );
    Ok(root)
}

const PI_RESOURCES: [&str; 4] = ["extensions", "skills", "prompts", "themes"];

pub(crate) fn pi_filters(entry: &Value) -> Result<Value> {
    let mut filters = json!({});
    if let Some(autoload) = entry.get("autoload") {
        ensure!(
            autoload.is_boolean(),
            "Invalid Pi autoload. Expected a boolean"
        );
        filters["autoload"] = autoload.clone();
    }
    for key in PI_RESOURCES {
        if let Some(value) = entry.get(key) {
            ensure!(
                value
                    .as_array()
                    .is_some_and(|patterns| patterns.iter().all(Value::is_string)),
                "Invalid Pi {key} filter. Expected an array of patterns"
            );
            filters[key] = value.clone();
        }
    }
    Ok(filters)
}

fn scan_profile(target: &Value, root: &Path) -> Result<(Vec<Value>, String, Vec<Value>)> {
    let h = str_field(target, "harness")?;
    match h {
        "opencode" | "pi" => {
            let cfg = config(target)?;
            ensure!(
                !cfg.is_symlink(),
                "Linked configuration file is not supported"
            );
            if h == "opencode" {
                ensure!(
                    !root.join("opencode.jsonc").exists(),
                    "opencode.jsonc requires reconciliation before this JSON adapter can manage the target"
                );
            }
            let value = optional(&cfg)?;
            let key = if h == "pi" { "packages" } else { "plugins" };
            let mut entries = Vec::new();
            let mut seen = std::collections::HashSet::new();
            if let Some(packages) = value.get(key) {
                for v in packages
                    .as_array()
                    .context("Plugin list must be an array")?
                {
                    let s = v
                        .as_str()
                        .or_else(|| v["source"].as_str())
                        .context("Plugin entry must be a string or an object with source")?;
                    let local = local_path(h, s, root);
                    let mut entry = json!({"id":s,"name":s,"version":"","path":local.as_deref().map(Path::to_string_lossy).unwrap_or_default(),"managed":false});
                    if let Some(path) = local
                        && let Err(error) = read_package_identity(h, &path, &mut entry)
                        && h == "pi"
                    {
                        entry["pi_manifest_error"] = json!(format!(
                            "Cannot identify Pi package at {}: {error:#}",
                            path.join("package.json").display()
                        ));
                    }
                    // Only Pi can interpret a package's skill filters. Do not expose its entire directory.
                    if h == "pi" {
                        ensure!(seen.insert(s), "Duplicate Pi registration: {s}");
                        entry["pi_filters"] = pi_filters(v)?;
                        if v.get("skills").is_some() || v["autoload"] == false {
                            entry["filtered_skills"] = json!(true);
                        }
                    }
                    entries.push(entry);
                }
            }
            Ok((entries, hash(&value), vec![]))
        }
        "claude-code" => {
            let path = root.join("plugins/installed_plugins.json");
            let doc = optional(&path)?;
            let listed: Value = serde_json::from_str(&run(
                target,
                &["plugin".into(), "list".into(), "--json".into()],
            )?)
            .context("Claude plugin list did not return JSON")?;
            let listed = listed.as_array().context("Expected Claude plugin array")?;
            let entries = claude_entries(&doc, listed)?;
            Ok((
                entries,
                hash(&json!({"installed":doc,"list":listed})),
                vec![],
            ))
        }
        "deepseek" => {
            let profile = root.join("profiles").join("tui");
            let manifest = optional(&profile.join("package.json"))?;
            ensure!(
                manifest.is_object()
                    && manifest.get("dsh").is_none_or(Value::is_object)
                    && manifest["dsh"].get("profile").is_none_or(Value::is_object),
                "Invalid DeepSeek profile"
            );
            let bundles = manifest["dsh"]["profile"]
                .get("bundles")
                .map(|value| value.as_array().context("Invalid DeepSeek bundle list"))
                .transpose()?;
            if let Some(names) = bundles {
                ensure!(
                    names.iter().all(Value::is_string),
                    "Invalid DeepSeek bundle name"
                );
            }
            let mut entries = Vec::new();
            if let Some(deps) = manifest.get("dependencies") {
                for name in deps
                    .as_object()
                    .context("Invalid DeepSeek dependencies")?
                    .keys()
                {
                    ensure!(valid_name(h, name), "Invalid DeepSeek package name");
                    let enabled =
                        bundles.is_some_and(|names| names.iter().any(|bundle| bundle == name));
                    let dir = profile
                        .join("node_modules")
                        .join(name)
                        .canonicalize()
                        .context("Missing installed DeepSeek bundle")?;
                    let package = read(&dir.join("package.json"))
                        .context("Missing installed DeepSeek bundle")?;
                    if package["dsh"]["bundle"]["patch"].is_null() {
                        ensure!(
                            !enabled,
                            "Selected DeepSeek dependency is not a bundle: {name}"
                        );
                        continue;
                    }
                    ensure!(
                        package["name"] == name.as_str() && package["version"].is_string(),
                        "Invalid installed DeepSeek bundle: {name}"
                    );
                    entries.push(json!({"id":name,"name":name,"version":package["version"],"path":dir,"enabled":enabled}));
                }
            }
            Ok((entries, hash(&manifest), vec![]))
        }
        "hermes" => {
            let output = run(
                target,
                &[
                    "plugins".into(),
                    "list".into(),
                    "--user".into(),
                    "--json".into(),
                ],
            )?;
            let doc: Value =
                serde_json::from_str(&output).context("Hermes plugins list did not return JSON")?;
            let list = doc.as_array().context("Expected Hermes plugin array")?;
            let entries=list.iter().map(|p|json!({"id":p["name"],"name":p["name"],"version":p["version"],"path":root.join("plugins").join(p["name"].as_str().unwrap_or("")),"enabled":p["status"]=="enabled","managed":false})).collect();
            Ok((entries, hash(&doc), vec![]))
        }
        "codex" => {
            let output = match codex_list(target) {
                Ok(output) => output,
                // Codex refuses the whole list when one configured marketplace cannot be loaded, and
                // still starts, adds and removes (read on codex-cli 0.169.0): its files are read instead,
                // and the marketplace is named. Any other refusal stays the error it was.
                Err(refusal) => {
                    let config = match codex_config(root) {
                        Ok(config) if codex_marketplace_load_refusal(&refusal) => config,
                        _ => return Err(refusal),
                    };
                    let broken: Vec<Value> =
                        codex_broken_marketplaces(&config, &format!("{refusal:#}"))
                            .into_iter()
                            .map(|(name, message)| {
                                let plugins = codex_plugins_of(&config, &name);
                                json!({"name":name,"message":message,"plugins":plugins})
                            })
                            .collect();
                    if broken.is_empty() {
                        return Err(refusal);
                    }
                    let rows = codex_rows(&config, root);
                    let fingerprint = hash(&json!({"files":rows,"broken":broken}));
                    return Ok((codex_entries(&rows, root), fingerprint, broken));
                }
            };
            let doc: Value =
                serde_json::from_str(&output).context("Codex plugin list did not return JSON")?;
            let list = doc["installed"]
                .as_array()
                .context("Missing Codex installed array")?;
            Ok((codex_entries(list, root), hash(&doc["installed"]), vec![]))
        }
        "antigravity" => {
            let output = run(target, &["plugin".into(), "list".into(), "--json".into()])?;
            let doc: Value = serde_json::from_str(&output)
                .context("Antigravity plugin list did not return JSON")?;
            let list = doc
                .as_array()
                .context("Expected Antigravity plugin array")?;
            // agy names a plugin by its manifest's name; the version is there only when the manifest has one.
            let entries = list
                .iter()
                .map(|p| {
                    let mut entry = json!({"id":p["name"],"name":p["name"],"version":p["version"].as_str().unwrap_or(""),"path":p["path"].as_str().unwrap_or(""),"managed":false});
                    if let Some(enabled) = p["enabled"].as_bool() {
                        entry["enabled"] = json!(enabled);
                    }
                    entry
                })
                .collect();
            Ok((entries, hash(&doc), vec![]))
        }
        _ => unreachable!(),
    }
}
/// The user-scope entries of Claude Code's `installed_plugins.json` (`installed`), each with the
/// enabled state of its row in `claude plugin list --json` (`listed`) and `present`, whether the
/// folder it records exists. The command returns one row per scope: the entry takes the user-scope
/// row, or the first row of its id when none says its scope.
fn claude_entries(installed: &Value, listed: &[Value]) -> Result<Vec<Value>> {
    let mut entries = vec![];
    if let Some(plugins) = installed.get("plugins") {
        for (id, installs) in plugins
            .as_object()
            .context("Invalid Claude installed plugins")?
        {
            for p in installs.as_array().context("Invalid Claude install list")? {
                if p["scope"] != "user" {
                    continue;
                }
                let path = p["installPath"].as_str().unwrap_or("");
                let present = !path.is_empty() && Path::new(path).is_dir();
                entries.push(json!({"id":id,"name":id,"version":p["version"].as_str().unwrap_or(""),"path":path,"managed":false,"present":present}));
            }
        }
    }
    for entry in &mut entries {
        let id = entry["id"].as_str().unwrap_or("");
        let row = listed
            .iter()
            .find(|p| (p["id"] == id || p["name"] == id) && p["scope"] == "user")
            .or_else(|| listed.iter().find(|p| p["id"] == id || p["name"] == id))
            .with_context(|| format!("Claude plugin {id} missing from CLI inventory"))?;
        entry["enabled"] = row["enabled"]
            .as_bool()
            .context("Claude plugin list omitted enabled state")?
            .into();
    }
    Ok(entries)
}
/// Lists installed Codex plugins without querying OpenAI's remote plugin catalog: on codex-cli
/// 0.175.0, `remote_plugin` is on by default and `plugin list --json` opens HTTPS connections to
/// the remote catalog whenever `auth.json` exists, stalling past the 120-second timeout when the
/// endpoint hangs. Builds that do not recognize `--disable remote_plugin` fall back to plain
/// `plugin list --json`.
// shortcut: disabling `remote_plugin` omits optional `openai-curated-remote` catalog plugins from
// Codex's inventory; revisit if Codex adds a local-only installed flag.
fn codex_list(target: &Value) -> Result<String> {
    let local = [
        "plugin".into(),
        "list".into(),
        "--json".into(),
        "--disable".into(),
        "remote_plugin".into(),
    ];
    match run(target, &local) {
        Ok(output) => Ok(output),
        Err(error) if codex_unsupported_disable(&error) => {
            run(target, &["plugin".into(), "list".into(), "--json".into()])
        }
        Err(error) => Err(error),
    }
}
/// Removes ANSI CSI escape sequences (e.g. `\x1b[33m`) so CLI refusal matching works even if a
/// wrapper forces colored diagnostics.
fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}
/// Whether Codex rejected `--disable remote_plugin` because the CLI does not recognize the feature
/// flag or option (never a missing executable, timeout, or broken marketplace).
fn codex_unsupported_disable(error: &anyhow::Error) -> bool {
    if !refused(error) {
        return false;
    }
    let text = strip_ansi(&error.to_string()).to_ascii_lowercase();
    (text.contains("unknown feature") && text.contains("remote_plugin"))
        || (text.contains("invalid value")
            && text.contains("remote_plugin")
            && text.contains("--disable"))
        || text.contains("unexpected argument '--disable'")
        || text.contains("unrecognized option '--disable'")
}
fn is_codex_marketplace_load_error(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("failed to load configured marketplace")
        || lower.contains("failed to load marketplace")
}
fn codex_marketplace_load_refusal(error: &anyhow::Error) -> bool {
    refused(error) && is_codex_marketplace_load_error(&error.to_string())
}
/// The entries of `codex plugin list --json` (`installed`), each with the folder Codex installed it
/// in and whether it is switched on. `codex plugin add` puts a copy of the plugin's folder, as it is,
/// in `plugins/cache/<marketplaceName>/<name>/<version>` of its home, and the command names neither
/// that folder nor lists an entry whose folder is gone (read on codex-cli 0.171.0). A folder Mukade
/// cannot find there is left empty, as before, and nothing is said about its files.
fn codex_entries(installed: &[Value], root: &Path) -> Vec<Value> {
    installed
        .iter()
        .map(|p| {
            let part = |key: &str| p[key].as_str().filter(|s| plain_component(s));
            let folder = match (part("marketplaceName"), part("name"), part("version")) {
                (Some(market), Some(name), Some(version)) => Some(
                    root.join("plugins").join("cache").join(market).join(name).join(version),
                )
                .filter(|folder| folder.is_dir() && !folder.is_symlink()),
                _ => None,
            };
            let path = folder.map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let mut entry = json!({"id":p["pluginId"],"name":p["name"],"version":p["version"].as_str().unwrap_or(""),"path":path,"managed":false});
            if p["installPolicy"] == "INSTALLED_BY_DEFAULT" {
                entry["removal_protected"] = json!(true);
            }
            if let Some(enabled) = p["enabled"].as_bool() {
                entry["enabled"] = json!(enabled);
            }
            entry
        })
        .collect()
}
/// Codex's `config.toml`, from its home, as JSON; empty when there is no file. Mukade only reads it.
fn codex_config(root: &Path) -> Result<Value> {
    let path = root.join("config.toml");
    if !path.exists() {
        return Ok(json!({}));
    }
    let text = fs::read_to_string(&path).context("Cannot read Codex config.toml")?;
    toml::from_str(&text).context("Codex config.toml is not valid TOML")
}

fn codex_plugin_state(root: &Path) -> Option<String> {
    let config = codex_config(root).ok()?;
    Some(hash(&json!([config["plugins"], config["marketplaces"]])))
}

/// Recheck the selected copy on disk without starting a CLI. Only adoption
/// uses this shortcut. Sync and review always obtain a fresh native listing.
pub(crate) fn confirms_installation(target: &Value, inventory: &Value, entry: &Value) -> bool {
    if target["enabled"] != true {
        return false;
    }
    let (Ok(root), Some(id), Some(path), Some(version)) = (
        scan_root(target),
        entry["id"].as_str(),
        entry["path"].as_str().map(Path::new),
        entry["version"].as_str(),
    ) else {
        return false;
    };
    if !path.is_dir() || path.is_symlink() {
        return false;
    }
    match target["harness"].as_str() {
        Some("codex") => {
            let Some((name, market)) = id.split_once('@') else {
                return false;
            };
            if ![name, market, version].into_iter().all(plain_component)
                || entry["name"] != name
                || !inventory["codex_plugin_state"].is_string()
                || inventory["codex_plugin_state"].as_str() != codex_plugin_state(root).as_deref()
            {
                return false;
            }
            let copies = root.join("plugins/cache").join(market).join(name);
            path == copies.join(version) && codex_version(&copies).as_deref() == Some(version)
        }
        Some("claude-code") => {
            let Ok(installed) = read(&root.join("plugins/installed_plugins.json")) else {
                return false;
            };
            let mut rows = installed["plugins"][id]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|row| row["scope"] == "user");
            rows.next()
                .is_some_and(|row| row["installPath"] == entry["path"] && row["version"] == version)
                && rows.next().is_none()
        }
        _ => false,
    }
}
/// What Codex's own files say is installed, in rows with the fields of `codex plugin list --json` that
/// `codex_entries` reads, for when the command refuses to answer. A row is a
/// `[plugins."<name>@<marketplace>"]` table of `config.toml` whose marketplace is configured and whose
/// copy is in `plugins/cache/<marketplace>/<name>/<version>`: what the command lists when it answers
/// (read on codex-cli 0.169.0: a plugin without its copy, or of a marketplace that is not configured, is
/// not listed). `enabled` is the table's. The rows are in the order of their ids.
fn codex_rows(config: &Value, root: &Path) -> Vec<Value> {
    let mut rows = vec![];
    for (id, table) in config["plugins"].as_object().into_iter().flatten() {
        let Some((name, market)) = id.split_once('@') else {
            continue;
        };
        if !plain_component(name)
            || !plain_component(market)
            || !config["marketplaces"][market].is_object()
        {
            continue;
        }
        let copies = root.join("plugins").join("cache").join(market).join(name);
        let Some(version) = codex_version(&copies) else {
            continue;
        };
        let mut row = json!({"pluginId":id,"name":name,"marketplaceName":market,"version":version});
        if let Some(enabled) = table["enabled"].as_bool() {
            row["enabled"] = json!(enabled);
        }
        rows.push(row);
    }
    rows.sort_by(|a, b| a["pluginId"].as_str().cmp(&b["pluginId"].as_str()));
    rows
}

fn codex_version(copies: &Path) -> Option<String> {
    fs::read_dir(copies)
        .ok()?
        .flatten()
        .filter(|folder| folder.path().is_dir() && !folder.path().is_symlink())
        .filter_map(|folder| folder.file_name().into_string().ok())
        .max_by(|a, b| version_order(a).cmp(&version_order(b)))
}
/// The order of the version folders of one cached plugin; Codex reports the last. Read on codex-cli
/// 0.169.0 with several folders side by side: 1.10.0 over 1.9.0, 1.9.0 over 1.9.0-rc1 and over 1.9, a
/// word (`local`) over any number.
// shortcut: the order is inferred from those cases, not from Codex's code; a plugin Mukade installs has one folder (`codex plugin add` replaces it). Upgrade when Codex documents the choice.
fn version_order(version: &str) -> (Vec<(bool, u64, &str)>, bool, &str) {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts = core
        .split('.')
        .map(|part| match part.parse::<u64>() {
            Ok(number) => (false, number, ""),
            Err(_) => (true, 0, part),
        })
        .collect();
    (parts, core.len() == version.len(), version)
}
/// The ids of the plugins `config.toml` has a table for from the marketplace `market`, with or without
/// a copy in the cache, in order.
fn codex_plugins_of(config: &Value, market: &str) -> Vec<String> {
    let mut ids: Vec<String> = config["plugins"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(id, _)| id.clone())
        .filter(|id| id.split_once('@').is_some_and(|(_, of)| of == market))
        .collect();
    ids.sort();
    ids
}
/// The configured marketplaces Codex cannot load, each with a sentence for the person, in the order of
/// their names: a local one whose folder is gone (Mukade looks), and any other one that `refusal`, what
/// Codex answered, names between backticks, with Codex's reason. One of them is enough for
/// `codex plugin list` and `codex plugin marketplace list` to answer nothing (codex-cli 0.169.0).
fn codex_broken_marketplaces(config: &Value, refusal: &str) -> Vec<(String, String)> {
    if !is_codex_marketplace_load_error(refusal) {
        return vec![];
    }
    let mut names: Vec<&String> = config["marketplaces"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, _)| name)
        .collect();
    names.sort();
    let mut broken = vec![];
    for name in names {
        let market = &config["marketplaces"][name.as_str()];
        let folder = market["source"]
            .as_str()
            .filter(|_| market["source_type"] == "local")
            .map(native_arg);
        let prefix = format!("- `{name}`");
        if let Some(folder) = folder.filter(|folder| !Path::new(folder).is_dir()) {
            broken.push((
                name.clone(),
                format!("The marketplace {name} points to a folder that is gone: {folder}"),
            ));
        } else if let Some(line) = refusal
            .lines()
            .find(|line| line.trim_start().starts_with(&prefix))
        {
            let rest = line.trim_start().strip_prefix(&prefix).unwrap_or(line);
            let reason = rest.split_once(": ").map_or(rest, |(_, reason)| reason);
            broken.push((
                name.clone(),
                format!("The marketplace {name} cannot be loaded: {}", reason.trim()),
            ));
        }
    }
    broken
}
/// A name the harness reported that can be one folder of a path: not empty, not `.` or `..`, and
/// without a separator or a drive.
fn plain_component(s: &str) -> bool {
    !s.is_empty() && s != "." && s != ".." && !s.contains(['/', '\\', ':'])
}
/// The name a harness installs a plugin under, read from its inventory entry: the part of a Claude
/// Code or Codex id before its marketplace (`<name>@<marketplace>`), Hermes' name. The harnesses that
/// list a plugin by its folder or its source have none. It is what a plugin's manifest calls it, so
/// two entries of the same name on one harness are copies of the same plugin.
fn plugin_name(h: &str, entry: &Value) -> Value {
    match h {
        "claude-code" | "codex" => entry["id"]
            .as_str()
            .and_then(|id| id.split_once('@'))
            .map_or(Value::Null, |(name, _)| json!(name)),
        "hermes" | "antigravity" | "deepseek" => entry["name"].clone(),
        _ => Value::Null,
    }
}
fn read_package_identity(h: &str, path: &Path, entry: &mut Value) -> Result<()> {
    let manifest = path.join("package.json");
    // Pi also accepts loose extensions and resource folders with no manifest.
    if path.is_file() || !manifest.try_exists()? {
        return Ok(());
    }
    let package = read(&manifest)?;
    entry["version"] = json!(package["version"].as_str().unwrap_or_default());
    if h == "pi" {
        let name = str_field(&package, "name")?;
        ensure!(!name.is_empty(), "Empty package name");
        entry["pi_package_name"] = json!(name);
    }
    Ok(())
}

fn local_path(h: &str, s: &str, root: &Path) -> Option<PathBuf> {
    if s.starts_with("file:") {
        url::Url::parse(s).ok()?.to_file_path().ok()
    } else if h == "pi" {
        crate::sources::pi::local_path(s, root)
    } else {
        let p = Path::new(s);
        if p.is_absolute() {
            Some(p.to_owned())
        } else if s.starts_with('.') {
            Some(root.join(p))
        } else {
            None
        }
    }
}
/// The manifest of a harness's plugin, from the plugin's folder.
pub fn manifest(h: &str) -> Result<&'static str> {
    Ok(match h {
        "claude-code" => ".claude-plugin/plugin.json",
        "codex" => ".codex-plugin/plugin.json",
        "pi" | "opencode" | "deepseek" => "package.json",
        "hermes" => "plugin.yaml",
        "antigravity" => "plugin.json",
        _ => bail!("Adapter not available for {h}"),
    })
}
/// The marketplace file of a harness that has one, from the folder that is the marketplace: how the
/// harness finds the plugins of a repository, and where Mukade writes the one it installs from.
pub fn marketplace(h: &str) -> Option<&'static str> {
    match h {
        "claude-code" => Some(".claude-plugin/marketplace.json"),
        "codex" => Some(".agents/plugins/marketplace.json"),
        _ => None,
    }
}
/// The name a person reads for a harness.
pub fn harness_name(h: &str) -> &str {
    match h {
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        "opencode" => "OpenCode",
        "pi" => "Pi",
        "hermes" => "Hermes",
        "antigravity" => "Antigravity CLI",
        "deepseek" => "DeepSeek",
        other => other,
    }
}
/// A name the harness can install a plugin under, and Mukade can put in a native id.
pub fn valid_name(h: &str, name: &str) -> bool {
    if h == "deepseek" {
        let part = |s: &str| {
            plain_component(s)
                && !s.starts_with(['.', '-'])
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_.".contains(&c))
        };
        return match name.strip_prefix('@') {
            Some(scoped) => scoped
                .split_once('/')
                .is_some_and(|(scope, name)| part(scope) && part(name)),
            None => part(name),
        };
    }
    // On Antigravity the name becomes a folder under `config/plugins`.
    !name.is_empty()
        && !name.starts_with('-')
        && !name.contains(['@', '/', '\\'])
        && (h != "antigravity" || plain_component(name))
        || matches!(h, "pi" | "opencode")
}
pub fn identity(h: &str, artifact: &Path) -> Result<(String, String)> {
    let manifest = artifact.join(manifest(h)?);
    let v: Value = if h == "hermes" {
        serde_yaml::from_slice(&fs::read(manifest)?)?
    } else if h == "codex"
        && let Ok(portable) = read(&artifact.join("plugin.json"))
        && (portable["extensions"]["com.openai"].is_object()
            || portable["$schema"].as_str().is_some_and(|schema| {
                schema.starts_with("https://agent-plugins.org/schemas/")
                    && schema.ends_with("/plugin.schema.json")
            }))
    {
        portable
    } else {
        read(&manifest)?
    };
    if h == "deepseek" {
        ensure!(
            !v["dsh"]["bundle"]["patch"].is_null(),
            "Not a DeepSeek profile bundle"
        );
    }
    let name = str_field(&v, "name")?.to_owned();
    ensure!(valid_name(h, &name), "Invalid native plugin name");
    Ok((name, v["version"].as_str().unwrap_or("").to_owned()))
}

pub const HERMES_MCP: &str = "hermes-mcp";

/// Hermes loads its MCP package as a second, portable plugin (ADR-0030).
fn hermes_mcp_identity(path: &Path) -> Result<(String, String)> {
    ensure!(
        path.join("mcp.json").is_file()
            && !path.join("plugin.yaml").exists()
            && !path.join("plugin.yml").exists(),
        "Expected a portable Hermes MCP package"
    );
    let manifest = read(&path.join("plugin.json"))?;
    let name = str_field(&manifest, "name")?;
    ensure!(valid_name("hermes", name), "Invalid Hermes MCP plugin name");
    Ok((name.to_owned(), str_field(&manifest, "version")?.to_owned()))
}

/// The name and version a harness installs the plugin in `path` under, `recorded` being its
/// distribution or receipt: the manifest's. Claude Code needs neither in the manifest, nor the
/// manifest itself: it takes them from the marketplace entry, which Mukade writes from `recorded`
/// (`name`, `version`), so a missing one is taken from there.
pub fn distribution_identity(h: &str, path: &Path, recorded: &Value) -> Result<(String, String)> {
    let version = recorded["version"].as_str().unwrap_or("");
    let claude = h == "claude-code";
    let (name, declared) = if h == "hermes" && recorded["component"] == HERMES_MCP {
        hermes_mcp_identity(path)?
    } else if claude && !path.join(manifest(h)?).exists() {
        let name = recorded["name"].as_str().unwrap_or("");
        ensure!(
            valid_name(h, name),
            "No .claude-plugin/plugin.json and no valid plugin name recorded for it; check for updates"
        );
        (name.to_owned(), String::new())
    } else {
        identity(h, path)?
    };
    if declared.is_empty() {
        ensure!(
            claude && !version.is_empty(),
            "Plugin manifest must declare its version"
        );
        return Ok((name, version.to_owned()));
    }
    ensure!(
        declared == version,
        "Distribution version differs from its manifest"
    );
    Ok((name, declared))
}
/// A native id as the harness tells installations apart. agy makes the name a folder, and Windows compares folder
/// names without case: installing `demo` replaced `Demo` (probed, agy 1.5.20).
pub fn id_key(h: &str, id: &str) -> String {
    if h == "antigravity" {
        id.to_lowercase()
    } else {
        id.to_owned()
    }
}
pub fn native_id(h: &str, plugin_id: &str, name: &str, artifact: &Path) -> Result<String> {
    match h {
        "claude-code" | "codex" => Ok(format!("{name}@mukade-{plugin_id}")),
        "opencode" => Ok(url::Url::from_directory_path(artifact)
            .map_err(|_| anyhow::anyhow!("Cannot form artifact URL"))?
            .to_string()),
        "pi" => Ok(artifact.to_string_lossy().to_string()),
        "hermes" | "antigravity" | "deepseek" => Ok(name.to_owned()),
        _ => bail!("Unsupported adapter"),
    }
}
/// The marketplace Mukade installs one artifact from on Claude Code or Codex. Claude Code reads the
/// plugin's name and version from its entry when the plugin's manifest lacks them, so the entry
/// carries the ones the plan resolved.
fn market_document(h: &str, plugin_id: &str, name: &str, version: &str, build: &str) -> Value {
    let relative = format!("./releases/{build}");
    let entry = if h == "claude-code" {
        json!({"name":name,"source":relative,"version":version})
    } else {
        json!({"name":name,"source":{"source":"local","path":relative},"policy":{"installation":"AVAILABLE","authentication":"ON_INSTALL"},"category":"Productivity"})
    };
    json!({"name":format!("mukade-{plugin_id}"),"owner":{"name":"Mukade"},"interface":{"displayName":"Mukade registry"},"plugins":[entry]})
}

fn prepare_native_release(artifact: &Path, release: &Path, digest: &str) -> Result<()> {
    if tree_hash(release).ok().as_deref() == Some(digest) {
        return Ok(());
    }
    let parent = release.parent().context("Native release directory")?;
    fs::create_dir_all(parent)?;
    ensure!(
        !parent.is_symlink(),
        "Linked native release directory is not supported"
    );
    let staging = tempfile::tempdir_in(parent)?;
    let prepared = staging.path().join("prepared");
    copy_tree(artifact, &prepared)?;
    ensure!(
        tree_hash(&prepared)? == digest,
        "Native marketplace copy is corrupt"
    );
    // Keep an invalid old directory aside until the verified replacement is in place.
    let previous = staging.path().join("previous");
    let had_previous = match fs::symlink_metadata(release) {
        Ok(_) => {
            fs::rename(release, &previous)?;
            true
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    if let Err(error) = fs::rename(&prepared, release) {
        if had_previous {
            let _ = fs::rename(&previous, release);
        }
        return Err(error).context("Cannot publish verified native marketplace copy");
    }
    Ok(())
}
/// Makes `artifact` the one plugin of the marketplace `target` installs `plugin_id` from, and returns
/// the marketplace's folder.
///
/// Claude Code runs the plugin from this folder, not from the copy in its profile (seen on 2.1.351):
/// each profile has its own, so that an update of one does not reach the others. Codex runs its copy.
pub fn publish_market(
    target: &Value,
    plugin_id: &str,
    artifact: &Path,
    (name, version): (&str, &str),
) -> Result<PathBuf> {
    let h = str_field(target, "harness")?;
    let file = marketplace(h).with_context(|| format!("{h} has no marketplace"))?;
    let data = artifact
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .context("Artifact data root")?;
    let digest = tree_hash(artifact)?;
    let mut market = data.join("native-markets").join(h).join(plugin_id);
    let mut build = digest.as_str();
    if h == "claude-code" {
        // Short names: many programs on Windows cannot open a path of more than 260 characters.
        market.push(&hash(&json!(crate::service::profile_identity(target)))[..16]);
        build = &digest[..16];
    }
    prepare_native_release(artifact, &market.join("releases").join(build), &digest)?;
    write(
        &market.join(file),
        &market_document(h, plugin_id, name, version, build),
    )?;
    Ok(market)
}
/// Installs `artifact` on `target` as the plugin `name` at `version`, the identity the plan
/// resolved for it (`distribution_identity`).
pub fn install(
    target: &Value,
    plugin_id: &str,
    artifact: &Path,
    (name, version): (&str, &str),
    previous: Option<&str>,
    kind: &str,
    restore: Option<&Value>,
) -> Result<String> {
    ensure!(
        matches!(kind, "install" | "update" | "reinstall"),
        "Invalid native install operation: {kind}"
    );
    let h = str_field(target, "harness")?;
    let id = native_id(h, plugin_id, name, artifact)?;
    if matches!(h, "pi" | "opencode") {
        let path = config(target)?;
        let mut value = optional(&path)?;
        let key = if h == "pi" { "packages" } else { "plugins" };
        let list = value
            .as_object_mut()
            .context("Configuration must be an object")?
            .entry(key)
            .or_insert(json!([]))
            .as_array_mut()
            .context("Invalid plugin array")?;
        if let Some(filters) = restore {
            ensure!(
                h == "pi"
                    && previous.is_none()
                    && filters.is_object()
                    && pi_filters(filters)? == *filters,
                "Invalid Pi restore filters"
            );
            ensure!(
                !list
                    .iter()
                    .any(|v| v.as_str().or_else(|| v["source"].as_str()) == Some(&id)),
                "Pi registration changed. Check again."
            );
            let mut item = filters.clone();
            item["source"] = json!(id);
            list.push(item);
        } else if let Some(old) = previous {
            if let Some(index) = list
                .iter()
                .position(|v| v.as_str().or_else(|| v["source"].as_str()) == Some(old))
            {
                if old != id
                    && list.iter().enumerate().any(|(i, v)| {
                        i != index && v.as_str().or_else(|| v["source"].as_str()) == Some(&id)
                    })
                {
                    bail!("Replacement source already configured: {id}");
                }
                if list[index].is_object() {
                    list[index]["source"] = json!(id);
                } else {
                    list[index] = json!(id);
                }
            } else if h == "pi" {
                bail!("Pi registration disappeared. Check again before restoring it.");
            } else if !list
                .iter()
                .any(|v| v.as_str().or_else(|| v["source"].as_str()) == Some(&id))
            {
                list.push(json!(id));
            }
        } else if !list
            .iter()
            .any(|v| v.as_str().or_else(|| v["source"].as_str()) == Some(&id))
        {
            list.push(json!(id));
        }
        write(&path, &value)?;
    } else if h == "deepseek" {
        let renamed = previous.filter(|old| *old != name);
        if let Some(old) = renamed {
            let (entries, _, _) = scan(target)?;
            ensure!(
                !entries
                    .iter()
                    .any(|entry| entry["id"] == old && entry["enabled"] == false),
                "DeepSeek would enable the renamed bundle. Remove the disabled {old} or enable it before replacing it with {name}"
            );
        }
        run(
            target,
            &[
                "plugin".into(),
                "--profile".into(),
                "tui".into(),
                "add".into(),
                format!("link:{}", artifact.display()),
            ],
        )?;
        if let Some(old) = renamed {
            let (entries, _, _) = scan(target)?;
            let prepared = artifact.canonicalize()?;
            ensure!(
                entries.iter().any(|entry| entry["id"] == name
                    && entry["version"] == version
                    && entry["path"]
                        .as_str()
                        .is_some_and(|p| Path::new(p) == prepared)),
                "DeepSeek did not install the replacement bundle"
            );
            remove(target, old)?;
        }
    } else if h == "hermes" {
        // Hermes consumes Git sources. A private bare repository is its native
        // transport for an already verified immutable artifact, never a project commit.
        let data = artifact
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .context("Artifact data root")?;
        // Hermes records the source URL of each plugin, including its exact revision.
        // Give the two independently updatable packages distinct Git sources.
        let transport = if artifact.join("plugin.yaml").is_file() {
            "hermes"
        } else {
            HERMES_MCP
        };
        let repo = data.join("native-sources").join(transport).join(plugin_id);
        if !repo.exists() {
            fs::create_dir_all(repo.parent().unwrap())?;
            command(
                "git",
                &[
                    "init".into(),
                    "--bare".into(),
                    repo.to_string_lossy().to_string(),
                ],
                &[],
                None,
            )?;
        }
        let base = vec![
            "--git-dir".into(),
            repo.to_string_lossy().to_string(),
            "--work-tree".into(),
            artifact.to_string_lossy().to_string(),
            "-c".into(),
            "core.autocrlf=false".into(),
        ];
        let mut add = base.clone();
        add.extend(["add".into(), "--all".into(), "--force".into(), ".".into()]);
        command("git", &add, &[], Some(artifact))?;
        let mut commit = base;
        commit.extend([
            "-c".into(),
            "user.name=Mukade artifact transport".into(),
            "-c".into(),
            "user.email=mukade@localhost".into(),
            "commit".into(),
            "--allow-empty".into(),
            "-m".into(),
            "Prepared plugin artifact".into(),
        ]);
        command("git", &commit, &[], Some(artifact))?;
        let revision = command(
            "git",
            &[
                "--git-dir".into(),
                repo.to_string_lossy().to_string(),
                "rev-parse".into(),
                "HEAD".into(),
            ],
            &[],
            None,
        )?;
        let source = url::Url::from_directory_path(&repo)
            .map_err(|_| anyhow::anyhow!("Cannot form Hermes artifact URL"))?;
        let mut args = vec![
            "plugins".into(),
            "install".into(),
            source.to_string(),
            "--ref".into(),
            revision.trim().to_owned(),
            "--enable".into(),
            "--yes-deps".into(),
        ];
        if previous.is_some() {
            args.push("--force".into());
        }
        // The first install provisions an isolated Python environment. Keep
        // the shorter read timeout for discovery and inventory. Never retry
        // an interrupted installation as the client may have published it.
        command_with_limit(
            str_field(target, "executable")?,
            &args,
            &[
                ("HERMES_HOME", str_field(target, "root")?),
                ("GIT_CONFIG_COUNT", "1"),
                ("GIT_CONFIG_KEY_0", "core.autocrlf"),
                ("GIT_CONFIG_VALUE_0", "false"),
            ],
            None,
            Duration::from_secs(300),
        )?;
    } else if h == "antigravity" {
        // agy replaces a same-name copy directly. The plan requires review for an unowned copy.
        let installed = run(
            target,
            &[
                "plugin".into(),
                "install".into(),
                artifact.to_string_lossy().into_owned(),
            ],
        );
        if let Err(error) = installed {
            if !moved_aside_refused(&error) {
                return Err(error);
            }
            let image = image_name(str_field(target, "executable")?).unwrap_or_default();
            let open = if image.is_empty() {
                vec![]
            } else {
                sessions(&image)
            };
            return Err(InUse {
                plugin: name.to_owned(),
                image,
                sessions: open,
            }
            .into());
        }
        // The replaced name goes, unless it is the same folder as the new one. As in `install_commands`, a failed
        // removal does not fail the install.
        if let Some(old) = previous.filter(|old| id_key(h, old) != id_key(h, &id)) {
            let _ = remove(target, old);
        }
    } else {
        let market = publish_market(target, plugin_id, artifact, (name, version))?;
        let mut moved = false;
        let market_name = format!("mukade-{plugin_id}");
        match marketplace_state(target, &market_name, &market)? {
            MarketplaceState::Missing => {
                run(
                    target,
                    &[
                        "plugin".into(),
                        "marketplace".into(),
                        "add".into(),
                        market.to_string_lossy().replace('\\', "/"),
                    ],
                )?;
            }
            MarketplaceState::Relocated => {
                moved = true;
                run(
                    target,
                    &[
                        "plugin".into(),
                        "marketplace".into(),
                        "remove".into(),
                        market_name.clone(),
                    ],
                )?;
                run(
                    target,
                    &[
                        "plugin".into(),
                        "marketplace".into(),
                        "add".into(),
                        market.to_string_lossy().replace('\\', "/"),
                    ],
                )?;
            }
            MarketplaceState::Matches if h == "claude-code" => {
                run(
                    target,
                    &[
                        "plugin".into(),
                        "marketplace".into(),
                        "update".into(),
                        market_name,
                    ],
                )?;
            }
            MarketplaceState::Matches => {}
        }
        for (args, ignored) in install_commands(h, &id, previous) {
            let done = run(target, &args);
            // Claude Code uninstalls the plugins of a marketplace it removes: the old copy may be gone.
            if !ignored && !(moved && args[1] == "uninstall") {
                done?;
            }
        }
    }
    Ok(id)
}
enum MarketplaceState {
    Missing,
    Matches,
    Relocated,
}
fn normalized_path_key(path: &str) -> String {
    let cleaned = native_arg(path).replace('\\', "/");
    let trimmed = cleaned.trim_end_matches('/');
    if cfg!(windows) {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_owned()
    }
}
fn same_marketplace_root(configured: &str, expected: &Path) -> bool {
    let cleaned = native_arg(configured);
    let configured_path = Path::new(&cleaned);
    if let (Ok(left), Ok(right)) = (
        fs::canonicalize(configured_path),
        fs::canonicalize(expected),
    ) {
        return left == right;
    }
    normalized_path_key(configured) == normalized_path_key(&expected.to_string_lossy())
}
/// Whether Claude Code or Codex has the marketplace `name` configured at `expected`, missing, or
/// pointing to an older path (for example after moving a portable Mukade installation). Codex refuses
/// `marketplace list` when another marketplace cannot be loaded, so `config.toml` answers on
/// marketplace-load refusals alone.
fn marketplace_state(target: &Value, name: &str, expected: &Path) -> Result<MarketplaceState> {
    let codex = str_field(target, "harness")? == "codex";
    let args = ["plugin", "marketplace", "list", "--json"].map(String::from);
    let listed = match run(target, &args) {
        Ok(listed) => listed,
        Err(refusal) => {
            return match codex_config(Path::new(str_field(target, "root")?)) {
                Ok(config) if codex && codex_marketplace_load_refusal(&refusal) => {
                    let market = &config["marketplaces"][name];
                    if !market.is_object() {
                        return Ok(MarketplaceState::Missing);
                    }
                    let matches = market["source"]
                        .as_str()
                        .is_none_or(|source| same_marketplace_root(source, expected));
                    Ok(if matches {
                        MarketplaceState::Matches
                    } else {
                        MarketplaceState::Relocated
                    })
                }
                _ => Err(refusal),
            };
        }
    };
    let marketplaces: Value = serde_json::from_str(&listed)?;
    let list = if codex {
        marketplaces["marketplaces"].as_array()
    } else {
        marketplaces.as_array()
    }
    .context("Unexpected native marketplace list")?;
    let Some(found) = list.iter().find(|m| m["name"] == name) else {
        return Ok(MarketplaceState::Missing);
    };
    let configured = if codex {
        found["root"].as_str()
    } else {
        found["path"]
            .as_str()
            .or_else(|| found["installLocation"].as_str())
    };
    let matches = configured.is_none_or(|root| same_marketplace_root(root, expected));
    Ok(if matches {
        MarketplaceState::Matches
    } else {
        MarketplaceState::Relocated
    })
}
/// The commands that put `id` on Claude Code or Codex and take `previous`, the copy it replaces,
/// off, in the order they run, each with whether its failure is ignored. A copy under another id
/// is removed after the new one is installed, so a failed install leaves it; its removal failing
/// does not fail the install. A copy under the same id is replaced: Claude Code uninstalls it
/// first, and Codex's add replaces it.
fn install_commands(h: &str, id: &str, previous: Option<&str>) -> Vec<(Vec<String>, bool)> {
    let codex = h == "codex";
    let op = if codex { "add" } else { "install" };
    let add: Vec<String> = vec!["plugin".into(), op.into(), id.into()];
    let uninstall = |old: &str| -> Vec<String> {
        if codex {
            vec!["plugin".into(), "remove".into(), old.into()]
        } else {
            vec![
                "plugin".into(),
                "uninstall".into(),
                old.into(),
                "--scope".into(),
                "user".into(),
            ]
        }
    };
    match previous {
        Some(old) if old != id => vec![(add, false), (uninstall(old), true)],
        Some(old) if !codex => vec![(uninstall(old), false), (add, false)],
        _ => vec![(add, false)],
    }
}
pub fn activate(target: &Value, native_id: &str) -> Result<()> {
    ensure!(
        !native_id.starts_with('-') && !native_id.is_empty(),
        "Invalid native plugin selector"
    );
    ensure!(
        str_field(target, "harness")? == "claude-code",
        "Native activation unavailable for this harness"
    );
    run(
        target,
        &[
            "plugin".into(),
            "enable".into(),
            native_id.into(),
            "--scope".into(),
            "user".into(),
        ],
    )?;
    Ok(())
}
pub fn remove(target: &Value, native_id: &str) -> Result<()> {
    ensure!(
        !native_id.starts_with('-') && !native_id.is_empty(),
        "Invalid native plugin selector"
    );
    let h = str_field(target, "harness")?;
    // `agy plugin uninstall ..` would reach agy's own configuration folder.
    ensure!(
        h != "antigravity" || plain_component(native_id),
        "Invalid native plugin selector"
    );
    if matches!(h, "opencode" | "pi") {
        let cfg = config(target)?;
        let mut value = optional(&cfg)?;
        let key = if h == "pi" { "packages" } else { "plugins" };
        let list = value[key].as_array_mut().context("Missing plugin list")?;
        list.retain(|v| v.as_str().or_else(|| v["source"].as_str()) != Some(native_id));
        write(&cfg, &value)?;
    } else if h == "deepseek" {
        ensure!(valid_name(h, native_id), "Invalid DeepSeek package name");
        run(
            target,
            &[
                "plugin".into(),
                "--profile".into(),
                "tui".into(),
                "remove".into(),
                native_id.into(),
            ],
        )?;
    } else if h == "hermes" {
        run(
            target,
            &["plugins".into(), "remove".into(), native_id.into()],
        )?;
    } else {
        run(
            target,
            &[
                "plugin".into(),
                if h == "codex" { "remove" } else { "uninstall" }.into(),
                native_id.into(),
            ],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interrupted_native_release_is_replaced_with_the_verified_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let artifact = tmp.path().join("artifact");
        let release = tmp.path().join("releases").join("digest");
        fs::create_dir(&artifact).unwrap();
        fs::create_dir_all(&release).unwrap();
        fs::write(artifact.join("plugin.json"), b"verified").unwrap();
        fs::write(release.join("partial"), b"interrupted").unwrap();
        let digest = tree_hash(&artifact).unwrap();
        prepare_native_release(&artifact, &release, &digest).unwrap();
        assert_eq!(tree_hash(&release).unwrap(), digest);
        assert!(!release.join("partial").exists());
        prepare_native_release(&artifact, &release, &digest).unwrap();
        assert_eq!(tree_hash(&release).unwrap(), digest);
    }

    #[test]
    fn hermes_server_package_uses_its_own_portable_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join("plugin.json"),
            r#"{"name":"demo-mcp","version":"1.0"}"#,
        )
        .unwrap();
        fs::write(tmp.path().join("mcp.json"), "{}").unwrap();
        let record = json!({"version":"1.0","component":HERMES_MCP});
        assert_eq!(
            distribution_identity("hermes", tmp.path(), &record).unwrap(),
            ("demo-mcp".into(), "1.0".into())
        );
        assert!(identity("hermes", tmp.path()).is_err());
        fs::write(tmp.path().join("plugin.yaml"), "{}").unwrap();
        assert!(distribution_identity("hermes", tmp.path(), &record).is_err());
    }

    #[test]
    fn deepseek_inventory_keeps_disabled_bundles_and_reports_broken_profiles() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profiles/tui");
        let target = json!({"root":tmp.path(), "harness":"deepseek"});
        assert!(scan(&target).unwrap().0.is_empty());
        write(
            &profile.join("package.json"),
            &json!({"dependencies":{"demo":"1","plain":"1"},
            "dsh":{"profile":{"bundles":[]}}}),
        )
        .unwrap();
        for (name, extra) in [
            ("demo", json!({"bundle":{"patch":"./layer.yml"}})),
            ("plain", Value::Null),
        ] {
            write(
                &profile.join("node_modules").join(name).join("package.json"),
                &json!({"name":name, "version":"1", "dsh":extra}),
            )
            .unwrap();
        }
        let entries = scan(&target).unwrap().0;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["enabled"], false);
        assert!(
            install(
                &target,
                "plugin",
                tmp.path(),
                ("other", "2"),
                Some("demo"),
                "update",
                None
            )
            .unwrap_err()
            .to_string()
            .contains("would enable")
        );
        write(
            &profile.join("package.json"),
            &json!({"dsh":{"profile":{"bundles":{}}}}),
        )
        .unwrap();
        assert!(scan(&target).is_err());
    }

    #[test]
    fn pi_autoload_is_an_optional_boolean() {
        assert_eq!(pi_filters(&json!("folder")).unwrap(), json!({}));
        for value in [true, false] {
            let entry = json!({"source":"folder","autoload":value});
            assert_eq!(pi_filters(&entry).unwrap(), json!({"autoload":value}));
        }
        for value in [json!("false"), json!(0), Value::Null] {
            assert!(pi_filters(&json!({"autoload":value})).is_err());
        }
    }

    #[test]
    fn pi_replacement_preserves_resource_filters() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let old = tmp.path().join("old");
        let new = tmp.path().join("new");
        fs::create_dir_all(&profile).unwrap();
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(
            new.join("package.json"),
            r#"{"name":"pi-test","version":"1.0.0"}"#,
        )
        .unwrap();
        let target = json!({"harness":"pi","root":profile,"executable":""});
        let cfg = profile.join("settings.json");
        write(&cfg, &json!({"packages":[{"source":old.to_string_lossy(),"skills":[],"extensions":["allowed.js"]}]})).unwrap();
        install(
            &target,
            "pi-test",
            &new,
            ("pi-test", "1.0.0"),
            Some(old.to_str().unwrap()),
            "update",
            None,
        )
        .unwrap();
        let actual = read(&cfg).unwrap();
        assert_eq!(
            actual["packages"][0]["source"],
            json!(new.to_string_lossy())
        );
        assert_eq!(actual["packages"][0]["skills"], json!([]));
        assert_eq!(
            inventory(&target, &json!({}))["plugins"][0]["filtered_skills"],
            true
        );
        assert_eq!(actual["packages"][0]["extensions"], json!(["allowed.js"]));
    }

    #[test]
    #[ignore = "uses an installed Claude CLI against an isolated temporary profile"]
    fn claude_reinstall_repairs_files_and_reenables() {
        let exe = std::env::var("MUKADE_CLAUDE_TEST_EXE").expect("MUKADE_CLAUDE_TEST_EXE");
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let artifact = tmp.path().join("data/artifacts/demo/revision");
        fs::create_dir_all(&profile).unwrap();
        fs::create_dir_all(artifact.join(".claude-plugin")).unwrap();
        fs::create_dir_all(artifact.join("skills/verify")).unwrap();
        fs::write(
            artifact.join(".claude-plugin/plugin.json"),
            r#"{"name":"mukade-native-verify","version":"1.0.0"}"#,
        )
        .unwrap();
        fs::write(artifact.join("skills/verify/SKILL.md"), "ORIGINAL").unwrap();
        let target = json!({"id":"test","harness":"claude-code","root":profile,"executable":exe});
        let identity = ("mukade-native-verify", "1.0.0");
        let id = install(&target, "demo", &artifact, identity, None, "install", None).unwrap();
        let entries = inventory(&target, &json!({}));
        assert_eq!(entries["complete"], true, "{entries}");
        let installed = entries["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap();
        assert_eq!(installed["enabled"], true);
        let skill = Path::new(installed["path"].as_str().unwrap()).join("skills/verify/SKILL.md");
        assert_eq!(fs::read_to_string(&skill).unwrap(), "ORIGINAL");
        fs::write(&skill, "BROKEN").unwrap();
        run(&target, &["plugin".into(), "disable".into(), id.clone()]).unwrap();
        let disabled = inventory(&target, &json!({}));
        assert_eq!(
            disabled["plugins"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == id)
                .unwrap()["enabled"],
            false
        );
        activate(&target, &id).unwrap();
        let active = inventory(&target, &json!({}));
        assert_eq!(
            active["plugins"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == id)
                .unwrap()["enabled"],
            true
        );
        install(
            &target,
            "demo",
            &artifact,
            identity,
            Some(&id),
            "reinstall",
            None,
        )
        .unwrap();
        let repaired = inventory(&target, &json!({}));
        let installed = repaired["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap();
        let skill = Path::new(installed["path"].as_str().unwrap()).join("skills/verify/SKILL.md");
        assert_eq!(fs::read_to_string(&skill).unwrap(), "ORIGINAL");
        // The service's post-reinstall content check relies on Claude installing an exact copy.
        assert_eq!(
            tree_hash(Path::new(installed["path"].as_str().unwrap())).unwrap(),
            tree_hash(&artifact).unwrap()
        );
        fs::write(&skill, "BROKEN AGAIN").unwrap();
        install(
            &target,
            "demo",
            &artifact,
            identity,
            Some(&id),
            "update",
            None,
        )
        .unwrap();
        let updated = inventory(&target, &json!({}));
        let installed = updated["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap();
        let skill = Path::new(installed["path"].as_str().unwrap()).join("skills/verify/SKILL.md");
        assert_eq!(fs::read_to_string(skill).unwrap(), "ORIGINAL");
    }

    // Owner, 2026-11-21, "fixalo": Claude Code installs a plugin without a manifest, or whose
    // manifest declares no version, taking both from the marketplace entry. Run live that day in an
    // isolated profile: an entry's name and version became the installed id and version, and with
    // no version anywhere Claude Code recorded "unknown".
    fn plugin_folder(manifest: Option<&str>) -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir_all(t.path().join("skills/hello")).unwrap();
        fs::write(t.path().join("skills/hello/SKILL.md"), "Say hello.").unwrap();
        if let Some(text) = manifest {
            fs::create_dir_all(t.path().join(".claude-plugin")).unwrap();
            fs::write(t.path().join(".claude-plugin/plugin.json"), text).unwrap();
        }
        t
    }
    #[test]
    fn a_claude_code_plugin_takes_what_its_manifest_lacks_from_its_distribution() {
        let recorded = json!({"name":"ay","version":"1.4.0"});
        let none = plugin_folder(None);
        assert_eq!(
            distribution_identity("claude-code", none.path(), &recorded).unwrap(),
            ("ay".to_owned(), "1.4.0".to_owned())
        );
        let unversioned = plugin_folder(Some(r#"{"name":"bee"}"#));
        assert_eq!(
            distribution_identity("claude-code", unversioned.path(), &recorded).unwrap(),
            ("bee".to_owned(), "1.4.0".to_owned())
        );
        let versioned = plugin_folder(Some(r#"{"name":"bee","version":"1.4.0"}"#));
        assert_eq!(
            distribution_identity("claude-code", versioned.path(), &recorded).unwrap(),
            ("bee".to_owned(), "1.4.0".to_owned())
        );
    }
    #[test]
    fn what_a_manifest_declares_still_binds_and_other_harnesses_still_need_it() {
        let declared = plugin_folder(Some(r#"{"name":"bee","version":"2.0.0"}"#));
        let error =
            distribution_identity("claude-code", declared.path(), &json!({"version":"1.4.0"}));
        assert_eq!(
            error.unwrap_err().to_string(),
            "Distribution version differs from its manifest"
        );
        let none = plugin_folder(None);
        for recorded in [
            json!({"version":"1.4.0"}),
            json!({"name":"a@b","version":"1.4.0"}),
        ] {
            assert!(distribution_identity("claude-code", none.path(), &recorded).is_err());
        }
        assert!(distribution_identity("claude-code", none.path(), &json!({"name":"ay"})).is_err());
        let codex = tempfile::tempdir().unwrap();
        fs::create_dir_all(codex.path().join(".codex-plugin")).unwrap();
        fs::write(
            codex.path().join(".codex-plugin/plugin.json"),
            r#"{"name":"cx"}"#,
        )
        .unwrap();
        assert_eq!(
            distribution_identity(
                "codex",
                codex.path(),
                &json!({"name":"cx","version":"1.0.0"})
            )
            .unwrap_err()
            .to_string(),
            "Plugin manifest must declare its version"
        );
    }
    #[test]
    fn the_marketplace_mukade_installs_from_carries_the_resolved_name_and_version() {
        let claude = market_document("claude-code", "p1", "ay", "0123456789ab", "d1");
        assert_eq!(claude["name"], "mukade-p1");
        assert_eq!(
            claude["plugins"],
            json!([{"name":"ay","source":"./releases/d1","version":"0123456789ab"}])
        );
        let codex = market_document("codex", "p1", "cx", "1.0.0", "d1");
        assert_eq!(codex["plugins"][0]["name"], "cx");
        assert_eq!(
            codex["plugins"][0]["source"],
            json!({"source":"local","path":"./releases/d1"})
        );
    }

    fn entry<'a>(entries: &'a [Value], id: &str) -> &'a Value {
        entries.iter().find(|e| e["id"] == id).unwrap()
    }
    #[test]
    fn a_claude_code_entry_says_whether_its_folder_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let there = tmp.path().join("cache/there");
        fs::create_dir_all(&there).unwrap();
        let gone = tmp.path().join("cache/gone");
        let installed = json!({"plugins":{
            "there@m":[{"scope":"user","version":"1.0.0","installPath":there.to_string_lossy()}],
            "gone@m":[{"scope":"user","version":"1.0.0","installPath":gone.to_string_lossy()}],
            "blank@m":[{"scope":"user","version":"1.0.0","installPath":""}],
            "nopath@m":[{"scope":"user","version":"1.0.0"}],
            "project@m":[{"scope":"project","version":"1.0.0","installPath":there.to_string_lossy()}]
        }});
        let listed = vec![
            json!({"id":"there@m","scope":"user","enabled":true}),
            json!({"id":"gone@m","scope":"user","enabled":true}),
            json!({"id":"blank@m","scope":"user","enabled":true}),
            json!({"id":"nopath@m","scope":"user","enabled":true}),
            json!({"id":"project@m","scope":"project","enabled":true}),
        ];
        let entries = claude_entries(&installed, &listed).unwrap();
        assert_eq!(entries.len(), 4, "only user-scope entries are listed");
        assert_eq!(entry(&entries, "there@m")["present"], true);
        assert_eq!(
            entry(&entries, "there@m")["path"],
            json!(there.to_string_lossy())
        );
        assert_eq!(entry(&entries, "gone@m")["present"], false);
        assert_eq!(entry(&entries, "blank@m")["present"], false);
        assert_eq!(entry(&entries, "nopath@m")["present"], false);
        assert_eq!(entry(&entries, "there@m")["managed"], false);
        assert_eq!(entry(&entries, "there@m")["version"], "1.0.0");
    }
    #[test]
    fn a_claude_code_entry_takes_its_enabled_state_from_its_user_scope_row() {
        let installed = json!({"plugins":{
            "codebase-map@daodan":[{"scope":"user","version":"1.0.0","installPath":""}]
        }});
        let id = "codebase-map@daodan";
        let enabled = |listed: Vec<Value>| {
            let entries = claude_entries(&installed, &listed).unwrap();
            entry(&entries, id)["enabled"].clone()
        };
        // The user-scope row decides, whichever row comes first and whichever field names the plugin.
        assert_eq!(
            enabled(vec![
                json!({"id":id,"scope":"local","enabled":false}),
                json!({"id":id,"scope":"user","enabled":true}),
            ]),
            true
        );
        assert_eq!(
            enabled(vec![
                json!({"id":id,"scope":"user","enabled":false}),
                json!({"id":id,"scope":"local","enabled":true}),
            ]),
            false
        );
        assert_eq!(
            enabled(vec![
                json!({"name":id,"scope":"project","enabled":true}),
                json!({"name":id,"scope":"user","enabled":false}),
            ]),
            false
        );
        // With no user-scope row, or rows that carry no scope, the first row of the id decides.
        assert_eq!(
            enabled(vec![json!({"id":id,"scope":"local","enabled":false})]),
            false
        );
        assert_eq!(
            enabled(vec![
                json!({"id":id,"enabled":true}),
                json!({"id":id,"enabled":false}),
            ]),
            true
        );
    }
    #[test]
    fn a_codex_entry_has_the_folder_codex_installed_it_in_and_its_enabled_state() {
        let tmp = tempfile::tempdir().unwrap();
        let there = tmp
            .path()
            .join("plugins")
            .join("cache")
            .join("mukade-demo")
            .join("demo")
            .join("1.2.3");
        fs::create_dir_all(&there).unwrap();
        // The rows as codex-cli 0.171.0 writes them under `installed`.
        let row = |id: &str, market: &str, name: &str, version: &str, enabled: bool| {
            json!({"pluginId":id,"name":name,"marketplaceName":market,"version":version,"installed":true,"enabled":enabled,
                   "source":{"source":"local","path":"/elsewhere"},"installPolicy":"AVAILABLE","authPolicy":"ON_INSTALL"})
        };
        let installed = vec![
            row("demo@mukade-demo", "mukade-demo", "demo", "1.2.3", true),
            row("gone@mukade-demo", "mukade-demo", "gone", "1.0.0", false),
            row("up@mukade-demo", "..", "demo", "1.2.3", true),
            row(
                "sep@mukade-demo",
                "mukade-demo",
                "demo/../demo",
                "1.2.3",
                true,
            ),
        ];
        let entries = codex_entries(&installed, tmp.path());
        let demo = entry(&entries, "demo@mukade-demo");
        assert_eq!(demo["path"], json!(there.to_string_lossy()));
        assert_eq!(
            (demo["name"].as_str(), demo["version"].as_str()),
            (Some("demo"), Some("1.2.3"))
        );
        assert_eq!(
            (demo["enabled"].clone(), demo["managed"].clone()),
            (json!(true), json!(false))
        );
        assert_eq!(
            entry(&entries, "gone@mukade-demo")["path"],
            "",
            "no folder there: none is named"
        );
        assert_eq!(entry(&entries, "gone@mukade-demo")["enabled"], false);
        for id in ["up@mukade-demo", "sep@mukade-demo"] {
            assert_eq!(
                entry(&entries, id)["path"],
                "",
                "{id}: a name that is not one folder is never a path"
            );
        }
        let bare = codex_entries(&[json!({"pluginId":"a@m","name":"a"})], tmp.path());
        assert_eq!(
            (bare[0]["path"].as_str(), bare[0]["version"].as_str()),
            (Some(""), Some(""))
        );
        assert!(
            bare[0].get("enabled").is_none(),
            "a row that does not say is not said to be off"
        );
    }
    // Owner, 2026-11-25, "Mukade deve funzionare": one marketplace whose folder was gone made
    // `codex plugin list --json` answer nothing (codex-cli 0.169.0), and Sync said Codex could not be read.
    fn codex_home(config: &str, copies: &[&str]) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join("config.toml"), config).unwrap();
        for copy in copies {
            fs::create_dir_all(home.path().join("plugins").join("cache").join(copy)).unwrap();
        }
        home
    }
    #[test]
    fn codex_files_say_what_is_installed_as_the_command_would() {
        let home = codex_home(
            r#"
model = "any"
[marketplaces.lost]
source_type = "local"
source = '\\?\Z:\nowhere\lost'
[marketplaces.kept]
source_type = "git"
source = "https://example.invalid/kept.git"
[plugins."notes@lost"]
enabled = true
[plugins."off@kept"]
enabled = false
[plugins."unsaid@kept"]
[plugins."nocopy@kept"]
enabled = true
[plugins."orphan@unconfigured"]
enabled = true
[plugins."../up@kept"]
enabled = true
"#,
            &[
                "lost/notes/0.4.1",
                "kept/off/1.9.0",
                "kept/off/1.10.0",
                "kept/unsaid/2.0.0",
                "unconfigured/orphan/1.0.0",
                "kept/remote-only/1.0.0",
            ],
        );
        let config = codex_config(home.path()).unwrap();
        let rows = codex_rows(&config, home.path());
        let ids: Vec<&str> = rows
            .iter()
            .map(|r| r["pluginId"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            ["notes@lost", "off@kept", "unsaid@kept"],
            "a copy, a table and a configured marketplace"
        );
        assert_eq!(
            rows[0],
            json!({"pluginId":"notes@lost","name":"notes","marketplaceName":"lost","version":"0.4.1","enabled":true})
        );
        assert_eq!(
            (rows[1]["version"].as_str(), rows[1]["enabled"].as_bool()),
            (Some("1.10.0"), Some(false))
        );
        assert!(
            rows[2].get("enabled").is_none(),
            "a table that does not say is not said to be off"
        );
        let entries = codex_entries(&rows, home.path());
        let folder = home
            .path()
            .join("plugins")
            .join("cache")
            .join("lost")
            .join("notes")
            .join("0.4.1");
        assert_eq!(
            entry(&entries, "notes@lost")["path"],
            json!(folder.to_string_lossy())
        );
        assert_eq!(codex_rows(&json!({}), home.path()), Vec::<Value>::new());
        assert_eq!(
            codex_config(tempfile::tempdir().unwrap().path()).unwrap(),
            json!({})
        );
    }
    #[test]
    fn the_version_folder_of_a_codex_copy_is_the_one_codex_reports() {
        fn last(versions: &[&'static str]) -> &'static str {
            versions
                .iter()
                .copied()
                .max_by(|a, b| version_order(a).cmp(&version_order(b)))
                .unwrap()
        }
        assert_eq!(last(&["0.5.0", "1.10.0", "1.9.0"]), "1.10.0");
        assert_eq!(last(&["1.10.0", "2.0.0-beta", "0.5.0"]), "2.0.0-beta");
        assert_eq!(last(&["0.5.0", "1.9.0", "1.9.0-rc1", "1.9"]), "1.9.0");
        assert_eq!(last(&["0.5.0", "1.9.0", "1.9.0+b2", "10"]), "10");
        assert_eq!(last(&["1.10.0", "abc", "2.0.0-beta"]), "abc");
        assert_eq!(last(&["1.10.0", "local", "2.0.0-beta"]), "local");
        // Same-core prereleases must tie-break deterministically regardless of read_dir order.
        assert_eq!(last(&["1.0.0-alpha", "1.0.0-beta"]), "1.0.0-beta");
        assert_eq!(last(&["1.0.0-beta", "1.0.0-alpha"]), "1.0.0-beta");
    }
    fn said(broken: Vec<(String, String)>) -> Vec<String> {
        broken.into_iter().map(|(_, message)| message).collect()
    }
    #[test]
    fn a_marketplace_codex_cannot_load_is_named_in_a_sentence() {
        let here = tempfile::tempdir().unwrap();
        let config = json!({"marketplaces":{
            "lost":{"source_type":"local","source":"\\\\?\\Z:\\nowhere\\lost"},
            "here":{"source_type":"local","source":here.path().to_string_lossy()},
            "empty":{"source_type":"local","source":here.path().to_string_lossy()},
            "remote":{"source_type":"git","source":"https://example.invalid/remote.git"},
            "fine":{"source_type":"git","source":"https://example.invalid/fine.git"}
        }});
        // The refusal as codex-cli 0.169.0 words it, behind Mukade's own start.
        let refusal = format!(
            "{REFUSED}Error: failed to load configured marketplace snapshot(s):\n- `lost` at \\\\?\\Z:\\nowhere\\lost: marketplace root does not contain a supported manifest\n- `empty` at {}: marketplace root does not contain a supported manifest\n- `remote` at https://example.invalid/remote.git: failed to read manifest: permission denied",
            here.path().display()
        );
        assert_eq!(
            said(codex_broken_marketplaces(&config, &refusal)),
            vec![
                "The marketplace empty cannot be loaded: marketplace root does not contain a supported manifest".to_owned(),
                "The marketplace lost points to a folder that is gone: Z:\\nowhere\\lost".to_owned(),
                "The marketplace remote cannot be loaded: failed to read manifest: permission denied".to_owned(),
            ]
        );
        // An unrelated refusal must return nothing even when a local folder is missing or a name appears in backticks.
        assert_eq!(
            said(codex_broken_marketplaces(
                &config,
                "Harness command failed: Error: `remote` requires login"
            )),
            Vec::<String>::new()
        );
        assert_eq!(
            said(codex_broken_marketplaces(&json!({}), &refusal)),
            Vec::<String>::new()
        );
        let names: Vec<String> = codex_broken_marketplaces(&config, &refusal)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["empty", "lost", "remote"]);
        let tables =
            json!({"plugins":{"b@lost":{},"a@lost":{"enabled":false},"c@kept":{},"nomarket":{}}});
        assert_eq!(codex_plugins_of(&tables, "lost"), ["a@lost", "b@lost"]);
        assert_eq!(codex_plugins_of(&json!({}), "lost"), Vec::<String>::new());
    }
    fn session(pid: u32, projects: &[&str]) -> Session {
        Session {
            pid,
            projects: projects.iter().map(|p| (*p).to_owned()).collect(),
        }
    }
    #[test]
    fn a_plugin_in_use_says_why_what_stays_and_what_to_do() {
        let open = vec![session(17836, &["alpha"]), session(17928, &["beta"])];
        let busy = InUse {
            plugin: "gallery".into(),
            image: "agy.exe".into(),
            sessions: open.clone(),
        };
        let said = "Windows did not let agy replace gallery: its folder is in use, and 2 Antigravity sessions are open (alpha, beta). gallery stays as it was.";
        assert_eq!(
            busy.message(0),
            format!("{said} Close Antigravity, then apply again.")
        );
        assert_eq!(busy.to_string(), busy.message(0));
        assert_eq!(
            busy.message(1),
            format!(
                "{said} Close Antigravity to update it. 1 other change was not applied: apply again now, and gallery waits until those sessions are closed."
            )
        );
        assert_eq!(
            busy.message(10),
            format!(
                "{said} Close Antigravity to update it. 10 other changes were not applied: apply again now, and gallery waits until those sessions are closed."
            )
        );
        // With no session to wait for, nothing promises that the others go through on their own.
        let unknown = InUse {
            plugin: "gallery".into(),
            image: "agy.exe".into(),
            sessions: vec![],
        };
        let alone = "Windows did not let agy replace gallery: a program is using its folder. gallery stays as it was. Close that program, then apply again.";
        assert_eq!(
            (unknown.message(0), unknown.message(3)),
            (alone.to_owned(), alone.to_owned())
        );
        assert_eq!(
            held("gallery", &open),
            "Windows did not let agy replace gallery at the last try: its folder was in use, and 2 Antigravity sessions are still open (alpha, beta). Close Antigravity, then apply again."
        );
        // One session, a project named twice, a session started on none.
        assert_eq!(
            sessions_phrase(&[session(1, &[])], false),
            "1 Antigravity session is open"
        );
        assert_eq!(
            sessions_phrase(&[session(1, &["a"]), session(2, &["a", "b"])], true),
            "2 Antigravity sessions are still open (a, b)"
        );
    }
    #[test]
    fn only_agys_own_words_about_moving_the_copy_aside_mean_in_use() {
        let refusal = format!(
            "{REFUSED}Error: failed to copy plugin: moving the installed plugin C:\\Users\\a\\.gemini\\config\\plugins\\gallery aside: rename C:/Users/a/.gemini/config/plugins/gallery C:/Users/a/.gemini/config/plugins/.install-2216294680/previous: Impossibile accedere al file."
        );
        assert!(moved_aside_refused(&anyhow::anyhow!(refusal)));
        assert!(!moved_aside_refused(&anyhow::anyhow!(
            "{REFUSED}Error: install target must be a directory: x"
        )));
        // The same words that agy did not say, after it ran and failed, are no refusal of agy.
        assert!(!moved_aside_refused(&anyhow::anyhow!(
            "moving the installed plugin x aside: rename x y"
        )));
    }
    #[test]
    fn a_session_is_named_by_the_projects_it_was_started_on() {
        let hub = r"C:\Users\a\.gemini\bin\agy.exe --hub --hub-port=49302 --app_data_dir=antigravity --add-dir=d:\Projects\alpha";
        assert_eq!(projects(hub), ["alpha"]);
        assert_eq!(
            projects(r#"agy.exe "--add-dir=C:\My Projects\x y\" --add-dir=/srv/two/"#),
            ["x y", "two"]
        );
        assert_eq!(projects("agy.exe --hub"), Vec::<String>::new());
        assert_eq!(image_name("agy").as_deref(), Some("agy.exe"));
        assert_eq!(
            image_name("/home/a/.gemini/bin/agy.exe").as_deref(),
            Some("agy.exe")
        );
        assert_eq!(image_name("fake-agy.exe").as_deref(), Some("fake-agy.exe"));
        assert_eq!(image_name("a b"), None);
        assert_eq!(image_name("x'y.exe"), None);
    }
    #[test]
    fn only_a_command_the_harness_ran_and_failed_is_a_refusal() {
        assert!(refused(&anyhow::anyhow!(
            "{REFUSED}Error: failed to load marketplace(s)"
        )));
        assert!(!refused(&anyhow::anyhow!("Cannot run codex")));
        assert!(!refused(&anyhow::anyhow!(
            "Command timed out after 120 seconds"
        )));
    }
    #[test]
    fn command_rejects_uppercase_script_extensions() {
        for exe in ["C:/npm/codex.CMD", "C:/npm/tool.BAT", "C:/npm/run.PS1"] {
            let err = command(exe, &[], &[], None).unwrap_err().to_string();
            assert!(err.contains("Choose a native executable"), "{exe}: {err}");
        }
    }
    #[test]
    fn codex_unsupported_disable_matches_only_flag_rejection_refusals() {
        assert!(codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}Error: Unknown feature flag: remote_plugin"
        )));
        assert!(codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}Error: unknown feature: remote_plugin"
        )));
        assert!(codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}error: invalid value 'remote_plugin' for '--disable <FEATURE>'"
        )));
        assert!(codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}\x1b[1merror:\x1b[0m unexpected argument '\x1b[33m--disable\x1b[0m' found"
        )));
        assert!(codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}error: unrecognized option '--disable'"
        )));
        assert!(!codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}Error: Unknown feature flag: something_else"
        )));
        assert!(!codex_unsupported_disable(&anyhow::anyhow!(
            "{REFUSED}Error: failed to load configured marketplace snapshot(s)"
        )));
        assert!(!codex_unsupported_disable(&anyhow::anyhow!(
            "Command timed out after 120 seconds"
        )));
        assert!(!codex_unsupported_disable(&anyhow::anyhow!(
            "Cannot run codex: Unknown feature flag: remote_plugin"
        )));
    }
    #[test]
    fn the_plugin_name_of_an_entry_is_the_name_the_harness_installed_it_under() {
        assert_eq!(
            plugin_name(
                "claude-code",
                &json!({"id":"sample@sample","name":"sample@sample"})
            ),
            "sample"
        );
        assert_eq!(
            plugin_name(
                "codex",
                &json!({"id":"sample@mukade-sample","name":"sample"})
            ),
            "sample"
        );
        assert_eq!(plugin_name("codex", &json!({"id":"nomarket"})), Value::Null);
        assert_eq!(
            plugin_name("hermes", &json!({"id":"tidy","name":"tidy"})),
            "tidy"
        );
        for h in ["opencode", "pi"] {
            assert_eq!(
                plugin_name(h, &json!({"id":"/plugins/a","name":"/plugins/a"})),
                Value::Null,
                "{h}"
            );
        }
    }
    #[test]
    fn a_claude_code_entry_with_no_row_in_the_cli_inventory_is_an_error() {
        let installed =
            json!({"plugins":{"a@m":[{"scope":"user","version":"1.0.0","installPath":""}]}});
        let listed = vec![json!({"id":"b@m","scope":"user","enabled":true})];
        assert_eq!(
            claude_entries(&installed, &listed).unwrap_err().to_string(),
            "Claude plugin a@m missing from CLI inventory"
        );
    }

    fn words(commands: &[(Vec<String>, bool)]) -> Vec<(String, bool)> {
        commands
            .iter()
            .map(|(args, ignored)| (args.join(" "), *ignored))
            .collect()
    }
    #[test]
    fn a_changed_native_id_is_installed_before_the_old_one_is_removed() {
        assert_eq!(
            words(&install_commands(
                "claude-code",
                "codebase-map@mukade-p1",
                Some("codebase-map@daodan")
            )),
            vec![
                ("plugin install codebase-map@mukade-p1".to_owned(), false),
                (
                    "plugin uninstall codebase-map@daodan --scope user".to_owned(),
                    true
                ),
            ]
        );
        assert_eq!(
            words(&install_commands(
                "codex",
                "codebase-map@mukade-p1",
                Some("codebase-map@daodan")
            )),
            vec![
                ("plugin add codebase-map@mukade-p1".to_owned(), false),
                ("plugin remove codebase-map@daodan".to_owned(), true),
            ]
        );
    }
    #[test]
    fn a_copy_under_the_same_native_id_is_replaced_in_the_order_each_harness_needs() {
        assert_eq!(
            words(&install_commands(
                "claude-code",
                "ay@mukade-p1",
                Some("ay@mukade-p1")
            )),
            vec![
                (
                    "plugin uninstall ay@mukade-p1 --scope user".to_owned(),
                    false
                ),
                ("plugin install ay@mukade-p1".to_owned(), false),
            ]
        );
        assert_eq!(
            words(&install_commands(
                "codex",
                "ay@mukade-p1",
                Some("ay@mukade-p1")
            )),
            vec![("plugin add ay@mukade-p1".to_owned(), false)]
        );
    }
    #[test]
    fn a_first_install_runs_only_the_install_command() {
        assert_eq!(
            words(&install_commands("claude-code", "ay@mukade-p1", None)),
            vec![("plugin install ay@mukade-p1".to_owned(), false)]
        );
        assert_eq!(
            words(&install_commands("codex", "ay@mukade-p1", None)),
            vec![("plugin add ay@mukade-p1".to_owned(), false)]
        );
    }
}

#[cfg(test)]
mod launcher_tests {
    use super::*;
    #[test]
    fn only_known_entries_of_the_named_npm_package_are_launched() {
        let temp = tempfile::tempdir().unwrap();
        let prefix = temp.path().join("npm Test (È) 日本語");
        for (h, bin, pkg, entry) in [
            ("codex", "codex", "@openai/codex", "bin/codex.js"),
            (
                "claude-code",
                "claude",
                "@anthropic-ai/claude-code",
                "bin/claude.exe",
            ),
            (
                "claude-code",
                "claude",
                "@anthropic-ai/claude-code",
                "cli.js",
            ),
            ("deepseek", "dsh", "@deepseek-ai/dsh", "lib/bin.js"),
        ] {
            let dir = prefix.join("node_modules").join(pkg);
            let path = dir.join(entry);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            let shim = prefix.join(format!("{bin}.cmd"));
            let manifest = dir.join("package.json");
            fs::write(
                &shim,
                format!(
                    r#""%dp0%\node_modules\{}\{}" %*"#,
                    pkg.replace('/', "\\"),
                    entry.replace('/', "\\")
                ),
            )
            .unwrap();
            write(&manifest, &json!({"name":pkg,"bin":{(bin):entry}})).unwrap();
            assert_eq!(npm_entry(&shim, h).unwrap(), path.canonicalize().unwrap());
            validate_launcher(&shim, h).unwrap();
            write(&manifest, &json!({"name":"wrong","bin":{(bin):entry}})).unwrap();
            assert!(
                validate_launcher(&shim, h)
                    .unwrap_err()
                    .to_string()
                    .contains(&format!("{bin}.exe"))
            );
            write(&manifest, &json!({"name":pkg,"bin":{(bin):"../escape.js"}})).unwrap();
            assert!(npm_entry(&shim, h).is_err());
        }
    }
}
