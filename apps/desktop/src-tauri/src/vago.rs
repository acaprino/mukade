//! The window's way to the harness finder: the `vago` command line beside it, run once per
//! request (`vago --identity`, `vago list|describe|scan --json`), its answer checked by its
//! schema. It came with Vago's window. The window links nothing of `vago-core` or `vago`;
//! `VAGO_CLI` names another `vago` during development.

#[cfg(windows)]
use vago_core::windows_job;

use crate::error::{CmdError, CmdResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Environment variable overriding the `vago` CLI path during development.
pub const VARIABLE: &str = "VAGO_CLI";

/// Maximum wait for a fast CLI probe (`vago --identity`).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Maximum wait for a local read-only CLI command (`list`, `describe`, `scan`).
pub const READ_TIMEOUT: Duration = Duration::from_secs(45);

/// Maximum wait for a CLI command that checks remote version feeds (`list --check-updates`).
pub const NETWORK_TIMEOUT: Duration = Duration::from_secs(60);

/// Maximum bytes retained from CLI stdout before refusing runaway output (8 MiB).
const MAX_STDOUT_BYTES: usize = 8 * 1024 * 1024;
/// Maximum bytes retained from CLI stderr (64 KiB).
const MAX_STDERR_BYTES: usize = 64 * 1024;
/// How long to drain stdout/stderr after child exit so inherited grandchild pipes cannot block forever.
const DRAIN_AFTER_EXIT: Duration = Duration::from_secs(1);

const INSTALLATIONS_SCHEMA: &str = "vago.installations/1";
const DESCRIPTION_SCHEMA: &str = "vago.description/1";
const SCAN_SCHEMA: &str = "vago.scan/1";
const FORGET_SCHEMA: &str = "vago.forget/1";

/// Machine-readable identity returned by `vago --identity`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliIdentity {
    pub name: String,
    pub version: String,
    pub target: String,
}

/// Startup payload returned to the page after probing the CLI beside the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupInfo {
    pub cli_path: String,
    pub identity: CliIdentity,
}

/// File name of the `vago` command line on this platform.
pub fn executable_name() -> &'static str {
    if cfg!(windows) { "vago.exe" } else { "vago" }
}

/// Resolved CLI invocation (program path, arguments, and optional environment overrides).
#[derive(Debug, Clone)]
pub struct Launcher {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
}

struct CapturedPipe {
    bytes: Arc<Mutex<Vec<u8>>>,
    truncated: Arc<Mutex<bool>>,
    reader: std::thread::JoinHandle<()>,
}

impl CapturedPipe {
    fn spawn(mut pipe: impl Read + Send + 'static, max_bytes: usize) -> Self {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let truncated = Arc::new(Mutex::new(false));
        let sink = Arc::clone(&bytes);
        let trunc_flag = Arc::clone(&truncated);
        let reader = std::thread::spawn(move || {
            let mut chunk = [0u8; 4096];
            loop {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        let mut guard = sink.lock().unwrap_or_else(|p| p.into_inner());
                        let rem = max_bytes.saturating_sub(guard.len());
                        if rem > 0 {
                            guard.extend_from_slice(&chunk[..n.min(rem)]);
                        }
                        if n > rem {
                            *trunc_flag.lock().unwrap_or_else(|p| p.into_inner()) = true;
                        }
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
        });
        Self {
            bytes,
            truncated,
            reader,
        }
    }

    fn take(self, deadline: Instant) -> (Vec<u8>, bool) {
        while !self.reader.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let data = self.bytes.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let truncated = *self.truncated.lock().unwrap_or_else(|p| p.into_inner());
        (data, truncated)
    }
}

fn kill_child_tree(child: &mut Child) {
    #[cfg(unix)]
    kill_group(child.id());
    let _ = child.kill();
}

#[cfg(unix)]
fn kill_group(pid: u32) {
    if let Ok(group) = i32::try_from(pid) {
        // The spawned command has a private group, including shell wrappers and pipe holders.
        unsafe {
            libc::killpg(group, libc::SIGKILL);
        }
    }
}

impl Launcher {
    /// Locate `vago` from `VAGO_CLI`, or beside the running `mukade-ui` binary, configured with `args`.
    pub fn beside_this_program(args: Vec<OsString>) -> CmdResult<Self> {
        let named = std::env::var_os(VARIABLE).filter(|value| !value.is_empty());
        let exe = std::env::current_exe().map_err(|error| {
            CmdError::failed_with(format!("could not locate this executable: {error}"), None)
        })?;
        Self::resolve(named.map(PathBuf::from), &exe, args)
    }

    /// Resolve `named` if given, otherwise `<exe_dir>/vago(.exe)`, refusing a missing file.
    pub fn resolve(named: Option<PathBuf>, exe: &Path, args: Vec<OsString>) -> CmdResult<Self> {
        let program = match named {
            Some(path) => path,
            None => exe.with_file_name(executable_name()),
        };
        if !program.is_file() {
            return Err(CmdError::not_found(format!(
                "{} is missing: the window works through the command line {}, which the release \
                 places beside it. Keep both programs in one folder, or point {VARIABLE} at a \
                 matching vago binary.",
                program.display(),
                executable_name(),
            )));
        }
        Ok(Self {
            program,
            args,
            env: Vec::new(),
        })
    }

    fn run(&self, timeout: Duration) -> CmdResult<String> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        #[cfg(windows)]
        let spawned = windows_job::Job::spawn(command);
        #[cfg(not(windows))]
        let spawned = command.spawn();
        let mut job = spawned.map_err(|error| {
            CmdError::failed_with(
                format!("{} did not start: {error}", self.program.display()),
                None,
            )
        })?;

        #[cfg(windows)]
        let child = job.leader();
        #[cfg(not(windows))]
        let child = &mut job;
        let Some(stdout_pipe) = child.stdout.take() else {
            kill_child_tree(child);
            let _ = child.wait();
            return Err(CmdError::failed_with(
                "could not open CLI stdout pipe",
                None,
            ));
        };
        let Some(stderr_pipe) = child.stderr.take() else {
            kill_child_tree(child);
            let _ = child.wait();
            return Err(CmdError::failed_with(
                "could not open CLI stderr pipe",
                None,
            ));
        };

        let out_pipe = CapturedPipe::spawn(stdout_pipe, MAX_STDOUT_BYTES);
        let err_pipe = CapturedPipe::spawn(stderr_pipe, MAX_STDERR_BYTES);

        let deadline = Instant::now() + timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        kill_child_tree(child);
                        let _ = child.wait();
                        let drain = Instant::now() + DRAIN_AFTER_EXIT;
                        let _ = out_pipe.take(drain);
                        let _ = err_pipe.take(drain);
                        return Err(CmdError::failed_with(
                            format!(
                                "{} did not finish within {} s",
                                self.program.display(),
                                timeout.as_secs()
                            ),
                            None,
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(error) => {
                    kill_child_tree(child);
                    let _ = child.wait();
                    let drain = Instant::now() + DRAIN_AFTER_EXIT;
                    let _ = out_pipe.take(drain);
                    let _ = err_pipe.take(drain);
                    return Err(CmdError::failed_with(
                        format!("could not wait for {}: {error}", self.program.display()),
                        None,
                    ));
                }
            }
        };

        #[cfg(unix)]
        kill_group(child.id());
        #[cfg(windows)]
        drop(job);
        let drain_limit = Instant::now() + DRAIN_AFTER_EXIT;
        let (stdout_bytes, stdout_truncated) = out_pipe.take(drain_limit);
        let (stderr_bytes, _) = err_pipe.take(drain_limit);
        let stdout_text = String::from_utf8_lossy(&stdout_bytes).trim().to_string();
        let stderr_text = String::from_utf8_lossy(&stderr_bytes).trim().to_string();

        if !status.success() {
            let detail = if stderr_text.is_empty() {
                status.code().map_or_else(
                    || "stopped by signal".to_string(),
                    |code| format!("exit code {code}"),
                )
            } else {
                stderr_text
            };
            return Err(CmdError::failed_with(
                format!("{} failed: {detail}", self.program.display()),
                status.code(),
            ));
        }

        if stdout_truncated {
            return Err(CmdError::failed_with(
                format!(
                    "{} output exceeded the {} MiB safety limit",
                    self.program.display(),
                    MAX_STDOUT_BYTES / (1024 * 1024)
                ),
                None,
            ));
        }

        Ok(stdout_text)
    }
}

/// Client handle shared across Tauri commands.
#[derive(Clone)]
pub struct Cli {
    launcher: Arc<dyn Fn(Vec<OsString>) -> CmdResult<Launcher> + Send + Sync>,
    probe_timeout: Duration,
    read_timeout: Duration,
    network_timeout: Duration,
}

impl Cli {
    /// Locate `vago` beside `mukade-ui` (or via `VAGO_CLI`) on each command so recovery works after
    /// the user restores the binary.
    pub fn beside_this_program() -> Self {
        Self {
            launcher: Arc::new(Launcher::beside_this_program),
            probe_timeout: PROBE_TIMEOUT,
            read_timeout: READ_TIMEOUT,
            network_timeout: NETWORK_TIMEOUT,
        }
    }

    #[cfg(test)]
    fn with_launcher(
        launcher: impl Fn(Vec<OsString>) -> CmdResult<Launcher> + Send + Sync + 'static,
        timeout: Duration,
    ) -> Self {
        Self {
            launcher: Arc::new(launcher),
            probe_timeout: timeout,
            read_timeout: timeout,
            network_timeout: timeout,
        }
    }

    /// Run `vago --identity` and verify that the binary identifies itself as `vago`.
    pub fn startup(&self) -> CmdResult<StartupInfo> {
        let launcher = (self.launcher)(vec![OsString::from("--identity")])?;
        let stdout = launcher.run(self.probe_timeout)?;
        let identity = parse_identity(&stdout, &launcher.program)?;
        Ok(StartupInfo {
            cli_path: launcher.program.display().to_string(),
            identity,
        })
    }

    /// Run `vago list [<harness>] [--check-updates] --json` and return the `vago.installations/1` JSON.
    pub fn list_installations(
        &self,
        harness: Option<&str>,
        check_updates: bool,
    ) -> CmdResult<Value> {
        let args = list_args(harness, check_updates)?;
        let timeout = if check_updates {
            self.network_timeout
        } else {
            self.read_timeout
        };
        let launcher = (self.launcher)(args)?;
        let stdout = launcher.run(timeout)?;
        parse_schema_json(&stdout, &launcher.program, "list", INSTALLATIONS_SCHEMA)
    }

    /// Run `vago describe --json -- <target>` and return the `vago.description/1` JSON.
    pub fn describe_installation(&self, target: &str) -> CmdResult<Value> {
        let trimmed = target.trim();
        if trimmed.is_empty() {
            return Err(CmdError::refused("Select an installation to inspect."));
        }
        let args = vec![
            OsString::from("describe"),
            OsString::from("--json"),
            OsString::from("--"),
            OsString::from(trimmed),
        ];
        let launcher = (self.launcher)(args)?;
        let stdout = launcher.run(self.read_timeout)?;
        parse_schema_json(&stdout, &launcher.program, "describe", DESCRIPTION_SCHEMA)
    }

    /// Run `vago scan --json -- <folder>...` and return the `vago.scan/1` JSON.
    pub fn scan_folders(&self, folders: &[String]) -> CmdResult<Value> {
        let folders: Vec<&str> = folders
            .iter()
            .map(|folder| strip_outer_quotes(folder.trim()))
            .filter(|folder| !folder.is_empty())
            .collect();
        if folders.is_empty() {
            return Err(CmdError::refused("Enter a folder path to scan."));
        }
        let mut args = vec![
            OsString::from("scan"),
            OsString::from("--json"),
            OsString::from("--"),
        ];
        args.extend(folders.into_iter().map(OsString::from));
        let launcher = (self.launcher)(args)?;
        let stdout = launcher.run(self.read_timeout)?;
        parse_schema_json(&stdout, &launcher.program, "scan", SCAN_SCHEMA)
    }

    /// Take a registered portable folder out of the list (`vago forget`): a copy deleted or moved
    /// otherwise stays listed as missing.
    pub fn forget_folder(&self, folder: &str) -> CmdResult<Value> {
        let trimmed = strip_outer_quotes(folder.trim());
        if trimmed.is_empty() {
            return Err(CmdError::refused("Name the folder to forget."));
        }
        let args = vec![
            OsString::from("forget"),
            OsString::from("--json"),
            OsString::from("--"),
            OsString::from(trimmed),
        ];
        let launcher = (self.launcher)(args)?;
        let stdout = launcher.run(self.read_timeout)?;
        parse_schema_json(&stdout, &launcher.program, "forget", FORGET_SCHEMA)
    }
}

fn strip_outer_quotes(input: &str) -> &str {
    input
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::trim)
        .unwrap_or(input)
}

fn list_args(harness: Option<&str>, check_updates: bool) -> CmdResult<Vec<OsString>> {
    let mut args = vec![OsString::from("list")];
    if let Some(id) = harness {
        let trimmed = id.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') {
            return Err(CmdError::refused(format!("invalid harness filter: {id:?}")));
        }
        args.push(OsString::from(trimmed));
    }
    if check_updates {
        args.push(OsString::from("--check-updates"));
    }
    args.push(OsString::from("--json"));
    Ok(args)
}

fn parse_identity(stdout: &str, program: &Path) -> CmdResult<CliIdentity> {
    let identity: CliIdentity = serde_json::from_str(stdout).map_err(|error| {
        CmdError::failed_with(
            format!(
                "{} returned an unreadable --identity payload: {error}",
                program.display()
            ),
            None,
        )
    })?;
    if identity.name != "vago" {
        return Err(CmdError::failed_with(
            format!(
                "{} reported name {:?}, expected \"vago\"",
                program.display(),
                identity.name
            ),
            None,
        ));
    }
    Ok(identity)
}

fn parse_schema_json(
    stdout: &str,
    program: &Path,
    command: &str,
    expected_schema: &str,
) -> CmdResult<Value> {
    let value: Value = serde_json::from_str(stdout).map_err(|error| {
        CmdError::failed_with(
            format!(
                "{} returned unreadable JSON for `{command}`: {error}",
                program.display()
            ),
            None,
        )
    })?;
    let actual = value.get("schema").and_then(Value::as_str);
    if actual != Some(expected_schema) {
        return Err(CmdError::failed_with(
            format!(
                "{} returned schema {:?} for `{command}`, expected {:?}",
                program.display(),
                actual,
                expected_schema
            ),
            None,
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    fn fake_launcher(mode: &str) -> Launcher {
        let script = match mode {
            "ok" => r#"printf '%s\n' '{"name":"vago","version":"0.1.0","target":"other"}'"#,
            "wrong_name" => {
                r#"printf '%s\n' '{"name":"mukade","version":"0.1.0","target":"other"}'"#
            }
            "list_ok" => r#"printf '%s\n' '{"schema":"vago.installations/1","installations":[]}'"#,
            "describe_ok" => {
                r#"printf '%s\n' '{"schema":"vago.description/1","installation":{},"inspection":{}}'"#
            }
            "scan_ok" => {
                r#"printf '%s\n' '{"schema":"vago.scan/1","scanned_folders":[],"found":[],"added":0}'"#
            }
            "forget_ok" => r#"printf '%s\n' '{"schema":"vago.forget/1","forgotten":[]}'"#,
            "wrong_schema" => r#"printf '%s\n' '{"schema":"vago.other/99"}'"#,
            "bad_json" => "printf 'not-json\\n'",
            "fail" => "printf 'simulated refusal\\n' >&2; exit 2",
            "hang" => "exec sleep 5",
            _ => "exit 1",
        };
        Launcher {
            program: PathBuf::from("sh"),
            args: vec![OsString::from("-c"), OsString::from(script)],
            env: Vec::new(),
        }
    }

    #[cfg(unix)]
    #[test]
    fn run_stops_pipe_holders_after_exit_and_timeout() {
        for (exit, success) in [("exit 0", true), ("exit 7", false), ("sleep 4", false)] {
            let folder = tempfile::tempdir().unwrap();
            let marker = folder.path().join("escaped");
            let mut launcher = fake_launcher("ok");
            launcher.args = vec![
                "-c".into(),
                format!("(sleep 0.6 && touch \"$1\") & {exit}").into(),
                "sh".into(),
                marker.as_os_str().into(),
            ];
            assert_eq!(launcher.run(Duration::from_millis(300)).is_ok(), success);
            std::thread::sleep(Duration::from_millis(700));
            assert!(!marker.exists(), "descendant survived {exit}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn closing_a_successful_windows_command_ends_its_background_helper() {
        let temp = tempfile::tempdir().unwrap();
        let marker = temp.path().join("escaped");
        let script = temp.path().join("helper.cmd");
        std::fs::write(
            &script,
            "@echo started > \"%VAGO_STARTED%\"\r\n@ping -n 5 127.0.0.1 >nul\r\n@echo escaped > \"%VAGO_MARKER%\"\r\n",
        )
        .unwrap();
        let mut launcher = fake_launcher("ok");
        launcher.args = vec![
            "/d".into(),
            "/c".into(),
            r#"start "" /b cmd.exe /d /c call "%VAGO_HELPER%" & ping -n 2 127.0.0.1 >nul & echo launched"#.into(),
        ];
        launcher.env = vec![
            ("VAGO_MARKER".into(), marker.as_os_str().into()),
            ("VAGO_HELPER".into(), script.as_os_str().into()),
            (
                "VAGO_STARTED".into(),
                temp.path().join("started").into_os_string(),
            ),
        ];
        assert_eq!(launcher.run(Duration::from_secs(8)).unwrap(), "launched");
        assert!(temp.path().join("started").exists());
        std::thread::sleep(Duration::from_secs(5));
        assert!(!marker.exists());
    }

    #[cfg(windows)]
    fn fake_launcher(mode: &str) -> Launcher {
        let script = match mode {
            "ok" => r#"echo {"name":"vago","version":"0.1.0","target":"other"}"#,
            "wrong_name" => r#"echo {"name":"mukade","version":"0.1.0","target":"other"}"#,
            "list_ok" => r#"echo {"schema":"vago.installations/1","installations":[]}"#,
            "describe_ok" => {
                r#"echo {"schema":"vago.description/1","installation":{},"inspection":{}}"#
            }
            "scan_ok" => {
                r#"echo {"schema":"vago.scan/1","scanned_folders":[],"found":[],"added":0}"#
            }
            "forget_ok" => r#"echo {"schema":"vago.forget/1","forgotten":[]}"#,
            "wrong_schema" => r#"echo {"schema":"vago.other/99"}"#,
            "bad_json" => "echo not-json",
            "fail" => "echo simulated refusal 1>&2 & exit /b 2",
            "hang" => "ping -n 6 127.0.0.1 >nul",
            _ => "exit /b 1",
        };
        Launcher {
            program: PathBuf::from("cmd"),
            args: vec![OsString::from("/C"), OsString::from(script)],
            env: Vec::new(),
        }
    }

    fn fake_cli(mode: &str, timeout: Duration) -> (Cli, Arc<Mutex<Vec<Vec<OsString>>>>) {
        let mode = mode.to_string();
        let captured = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&captured);
        let cli = Cli::with_launcher(
            move |args| {
                seen.lock().unwrap().push(args);
                Ok(fake_launcher(&mode))
            },
            timeout,
        );
        (cli, captured)
    }

    #[test]
    fn missing_cli_is_refused_with_clear_recovery_message() {
        let folder = std::env::temp_dir().join(format!("vago-ui-none-{}", std::process::id()));
        let err = Launcher::resolve(
            None,
            &folder.join("vago-ui"),
            vec![OsString::from("--identity")],
        )
        .unwrap_err();
        assert_eq!(err.kind, "not_found");
        assert!(err.message.contains(executable_name()), "{}", err.message);
        assert!(err.message.contains(VARIABLE), "{}", err.message);
    }

    #[test]
    fn explicit_override_path_is_used_when_present() {
        let current = std::env::current_exe().unwrap();
        let launcher = Launcher::resolve(
            Some(current.clone()),
            Path::new("ignored"),
            vec![OsString::from("--identity")],
        )
        .unwrap();
        assert_eq!(launcher.program, current);
        assert_eq!(launcher.args, vec![OsString::from("--identity")]);
    }

    #[test]
    fn startup_parses_valid_identity_payload() {
        let (cli, seen) = fake_cli("ok", PROBE_TIMEOUT);
        let info = cli.startup().unwrap();
        assert_eq!(
            info.identity,
            CliIdentity {
                name: "vago".to_string(),
                version: "0.1.0".to_string(),
                target: "other".to_string(),
            }
        );
        assert_eq!(
            seen.lock().unwrap().as_slice(),
            &[vec![OsString::from("--identity")]]
        );
    }

    #[test]
    fn startup_rejects_wrong_name_invalid_json_failure_and_timeout() {
        let wrong = fake_cli("wrong_name", PROBE_TIMEOUT)
            .0
            .startup()
            .unwrap_err();
        assert_eq!(wrong.kind, "failed");
        assert!(
            wrong.message.contains("expected \"vago\""),
            "{}",
            wrong.message
        );

        let bad = fake_cli("bad_json", PROBE_TIMEOUT).0.startup().unwrap_err();
        assert_eq!(bad.kind, "failed");
        assert!(
            bad.message.contains("unreadable --identity"),
            "{}",
            bad.message
        );

        let fail = fake_cli("fail", PROBE_TIMEOUT).0.startup().unwrap_err();
        assert_eq!(fail.kind, "failed");
        assert_eq!(fail.exit_code, Some(2));
        assert!(
            fail.message.contains("simulated refusal"),
            "{}",
            fail.message
        );

        let slow = fake_cli("hang", Duration::from_millis(150))
            .0
            .startup()
            .unwrap_err();
        assert_eq!(slow.kind, "failed");
        assert!(slow.message.contains("did not finish"), "{}", slow.message);
    }

    #[test]
    fn finder_commands_build_expected_cli_args_strip_quotes_and_validate_schemas() {
        let (list_cli, list_seen) = fake_cli("list_ok", PROBE_TIMEOUT);
        let payload = list_cli.list_installations(Some("codex"), true).unwrap();
        assert_eq!(payload["schema"], INSTALLATIONS_SCHEMA);
        assert_eq!(
            list_seen.lock().unwrap().as_slice(),
            &[vec![
                OsString::from("list"),
                OsString::from("codex"),
                OsString::from("--check-updates"),
                OsString::from("--json"),
            ]]
        );

        let (desc_cli, desc_seen) = fake_cli("describe_ok", PROBE_TIMEOUT);
        let desc = desc_cli.describe_installation("-dash-target").unwrap();
        assert_eq!(desc["schema"], DESCRIPTION_SCHEMA);
        assert_eq!(
            desc_seen.lock().unwrap().as_slice(),
            &[vec![
                OsString::from("describe"),
                OsString::from("--json"),
                OsString::from("--"),
                OsString::from("-dash-target"),
            ]]
        );

        let (scan_cli, scan_seen) = fake_cli("scan_ok", PROBE_TIMEOUT);
        let scanned = scan_cli
            .scan_folders(&[" \"D:\\Portables\" ".into(), "  ".into(), "E:\\Lab".into()])
            .unwrap();
        assert_eq!(scanned["schema"], SCAN_SCHEMA);
        assert_eq!(
            scan_seen.lock().unwrap().as_slice(),
            &[vec![
                OsString::from("scan"),
                OsString::from("--json"),
                OsString::from("--"),
                OsString::from("D:\\Portables"),
                OsString::from("E:\\Lab"),
            ]]
        );

        let (forget_cli, forget_seen) = fake_cli("forget_ok", PROBE_TIMEOUT);
        let forgotten = forget_cli.forget_folder(" \"D:\\Gone\" ").unwrap();
        assert_eq!(forgotten["schema"], FORGET_SCHEMA);
        assert_eq!(
            forget_seen.lock().unwrap().as_slice(),
            &[vec![
                OsString::from("forget"),
                OsString::from("--json"),
                OsString::from("--"),
                OsString::from("D:\\Gone"),
            ]]
        );
        assert_eq!(forget_cli.forget_folder("  ").unwrap_err().kind, "refused");
    }

    #[test]
    fn finder_commands_refuse_blank_inputs_and_wrong_schemas() {
        let (cli, _) = fake_cli("wrong_schema", PROBE_TIMEOUT);
        assert_eq!(
            cli.describe_installation("   ").unwrap_err().kind,
            "refused"
        );
        assert_eq!(cli.scan_folders(&[]).unwrap_err().kind, "refused");
        assert_eq!(
            cli.scan_folders(&["".into(), " \"\" ".into()])
                .unwrap_err()
                .kind,
            "refused"
        );
        assert_eq!(
            cli.list_installations(Some("--bad"), false)
                .unwrap_err()
                .kind,
            "refused"
        );
        let mismatch = cli.list_installations(None, false).unwrap_err();
        assert_eq!(mismatch.kind, "failed");
        assert!(
            mismatch.message.contains(INSTALLATIONS_SCHEMA),
            "{}",
            mismatch.message
        );
    }

    /// The `vago` the workspace built (`cargo build -p vago`, which Verify runs before these tests),
    /// in the profile folder above this test.
    #[cfg(unix)]
    fn built_vago() -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        exe.ancestors()
            .skip(1)
            .take(5)
            .map(|folder| folder.join(executable_name()))
            .find(|cli| cli.is_file())
            .unwrap_or_else(|| {
                panic!(
                    "no vago above {}: run `cargo build -p vago --bin vago` first",
                    exe.display()
                )
            })
    }

    /// Every path of keys in `value` (`installations[].home.path`), the elements of an array
    /// merged: the shape the page reads, without the values.
    #[cfg(unix)]
    fn key_paths(value: &Value, prefix: &str, paths: &mut std::collections::BTreeSet<String>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    let path = format!("{prefix}.{key}");
                    key_paths(inner, &path, paths);
                    paths.insert(path);
                }
            }
            Value::Array(items) => {
                for item in items {
                    key_paths(item, &format!("{prefix}[]"), paths);
                }
            }
            _ => {}
        }
    }

    /// The window and the real `vago` agree on what `list`, `describe` and `scan` say: run over a
    /// scratch home with a Claude Code on `PATH`, a portable copy and a damaged marker, each answer
    /// has the keys of the fixture apps/desktop/tests/finder.test.ts reads as the page does. A
    /// field `vago` renames, adds or drops fails here; the fixture is then written again from the
    /// real answer, and the page's types follow it.
    #[cfg(unix)]
    #[test]
    fn the_real_vago_answers_with_the_fields_the_page_reads() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            bin.join("claude"),
            "#!/bin/sh\necho \"2.1.300 (Claude Code)\"\n",
        )
        .unwrap();
        std::fs::set_permissions(bin.join("claude"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        std::fs::create_dir_all(root.join("home/.claude")).unwrap();
        std::fs::write(root.join("home/.claude/settings.json"), "{}\n").unwrap();
        std::fs::create_dir_all(root.join("box/lab/home")).unwrap();
        std::fs::create_dir_all(root.join("box/bad")).unwrap();
        let program = r#""program":{"source":"npm","current":"2.1.200"}"#;
        std::fs::write(
            root.join("box/lab/vago-portable.json"),
            format!(
                r#"{{"schema":"vago.portable/1","harness":"claude_code","name":"lab","home":"home",{program}}}"#
            ),
        )
        .unwrap();
        std::fs::write(
            root.join("box/bad/vago-portable.json"),
            format!(
                r#"{{"schema":"vago.portable/1","harness":"claude_code","home":"home",{program}}}"#
            ),
        )
        .unwrap();
        // Nothing of this process's environment reaches it: only the scratch home and PATH.
        let vago = built_vago();
        let env: Vec<OsString> = vec![
            "-i".into(),
            format!("PATH={}", bin.display()).into(),
            format!("HOME={}", root.join("home").display()).into(),
            format!(
                "VAGO_PORTABLES_FILE={}",
                root.join("portables.json").display()
            )
            .into(),
            vago.into_os_string(),
        ];
        let cli = Cli::with_launcher(
            move |args| {
                Ok(Launcher {
                    program: PathBuf::from("env"),
                    args: env.iter().cloned().chain(args).collect(),
                    env: Vec::new(),
                })
            },
            READ_TIMEOUT,
        );
        let fixtures = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/fixtures"));
        let lab = root.join("box/lab").display().to_string();
        let answers = [
            (
                "scan",
                cli.scan_folders(&[root.join("box").display().to_string()])
                    .unwrap(),
            ),
            ("list", cli.list_installations(None, false).unwrap()),
            ("describe", cli.describe_installation(&lab).unwrap()),
        ];
        for (command, answer) in answers {
            let fixture: Value = serde_json::from_str(
                &std::fs::read_to_string(fixtures.join(format!("vago-{command}.json"))).unwrap(),
            )
            .unwrap();
            let (mut live, mut kept) = (Default::default(), Default::default());
            key_paths(&answer, "", &mut live);
            key_paths(&fixture, "", &mut kept);
            assert_eq!(
                live, kept,
                "`vago {command}` and apps/desktop/tests/fixtures/vago-{command}.json differ"
            );
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchOptions {
    harness: String,
    cwd: String,
    flags: Vec<String>,
}

/// Keep the folder out of the terminal's own working directory. Vago resolves the
/// installation first, then sets the directory on the harness process alone.
fn run_args(target: &str, launch: Option<&LaunchOptions>) -> CmdResult<Vec<OsString>> {
    if target.trim().is_empty() {
        return Err(CmdError::refused("Select an installation to launch."));
    }
    let mut args = vec![OsString::from("run")];
    if let Some(options) = launch {
        vago_core::launch::arguments(&options.harness, &options.flags)
            .map_err(CmdError::refused)?;
        args.extend(["--cwd".into(), options.cwd.clone().into()]);
        for flag in &options.flags {
            args.extend(["--flag".into(), flag.into()]);
        }
    }
    args.extend(["--".into(), target.into()]);
    Ok(args)
}

/// A closed set of verbs and separate argv elements. Only a plan identifier
/// returned by Vago can turn an inspection into a write.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    action: String,
    target: String,
    version: Option<String>,
    method: Option<String>,
    portable: Option<String>,
    #[serde(default)]
    deep: bool,
    pub confirm: Option<String>,
}

impl Operation {
    fn args(&self) -> CmdResult<Vec<OsString>> {
        if !matches!(
            self.action.as_str(),
            "install"
                | "update"
                | "repair"
                | "clean"
                | "reset"
                | "rollback"
                | "uninstall"
                | "recover"
        ) || self.target.trim().is_empty()
        {
            return Err(CmdError::refused("Choose an installation and operation."));
        }
        let mut args = vec![OsString::from(&self.action), OsString::from("--json")];
        if self.deep {
            if self.action != "clean" {
                return Err(CmdError::refused("Deep cleaning only applies to Clean."));
            }
            args.push("--deep".into());
        }
        if let Some(id) = &self.confirm {
            if id.len() != 64 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(CmdError::refused("Review the plan again."));
            }
            args.extend(["--confirm".into(), id.into()]);
        } else {
            args.push("--dry-run".into());
        }
        for (flag, value) in [
            ("--method", &self.method),
            ("--portable", &self.portable),
            ("--to-version", &self.version),
        ] {
            if let Some(value) = value {
                if value.starts_with('-') || value.trim().is_empty() {
                    return Err(CmdError::refused("Enter a valid option value."));
                }
                args.push(flag.into());
                args.push(value.into());
            }
        }
        args.extend(["--".into(), self.target.clone().into()]);
        Ok(args)
    }
}

impl Cli {
    pub fn operation(&self, op: &Operation) -> CmdResult<Value> {
        let launcher = (self.launcher)(op.args()?)?;
        let stdout = launcher.run(if op.confirm.is_some() {
            Duration::from_secs(1800)
        } else {
            self.network_timeout
        })?;
        parse_schema_json(&stdout, &launcher.program, &op.action, "vago.operation/1")
    }

    pub fn history(&self) -> CmdResult<Value> {
        let launcher = (self.launcher)(vec!["history".into(), "--json".into()])?;
        let stdout = launcher.run(self.read_timeout)?;
        parse_schema_json(&stdout, &launcher.program, "history", "vago.history/1")
    }

    pub fn run_in_terminal(&self, target: String, launch: Option<LaunchOptions>) -> CmdResult<()> {
        let mut args = run_args(&target, launch.as_ref())?;
        if let Some(options) = launch {
            // Report stale copies, invalid folders and profile refusals in the dialog,
            // where the user can correct them before a terminal opens.
            let mut check = vec!["run".into(), "--dry-run".into(), "--json".into()];
            check.extend_from_slice(&args[1..]);
            let probe = (self.launcher)(check)?;
            let stdout = probe.run(self.read_timeout)?;
            let answer = parse_schema_json(&stdout, &probe.program, "run", "vago.operation/1")?;
            if answer["plan"]["harness"].as_str() != Some(options.harness.as_str()) {
                return Err(CmdError::refused(
                    "The installation changed. Refresh the list of harnesses.",
                ));
            }
        }
        // Windows locks the file of a running program and the folder it runs in. While the session is open
        // neither may be Mukade's, or Mukade could not be updated or removed.
        if cfg!(windows) {
            args.insert(1, "--no-wait".into());
        }
        let launcher = (self.launcher)(args)?;
        #[cfg(windows)]
        let mut command = {
            use std::os::windows::process::CommandExt;
            let mut cmd = Command::new(&launcher.program);
            cmd.args(&launcher.args)
                .envs(launcher.env.iter().map(|(k, v)| (k, v)))
                .creation_flags(0x10);
            if let Some(home) = std::env::home_dir() {
                cmd.current_dir(home);
            }
            cmd
        };
        #[cfg(target_os = "macos")]
        let mut command = macos_terminal_command(&launcher)?;
        #[cfg(all(unix, not(target_os = "macos")))]
        let mut command = linux_terminal_command(&launcher)?;
        let mut child = command
            .spawn()
            .map_err(|e| CmdError::failed(format!("Could not open a terminal: {e}")))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn macos_terminal_command(launcher: &Launcher) -> CmdResult<Command> {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static SEQ: AtomicU64 = AtomicU64::new(0);
    let data = vago_core::data::data_dir()
        .ok_or_else(|| CmdError::failed("Cannot locate the Mukade data folder."))?;
    let tmp = data.join("tmp");
    std::fs::create_dir_all(&tmp)
        .map_err(|e| CmdError::failed(format!("Could not prepare {}: {e}", tmp.display())))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let script_path = tmp.join(format!(
        "vago-run-{}-{nanos}-{seq}.command",
        std::process::id()
    ));
    let quote = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
    let mut script = String::from("#!/bin/sh\n");
    script.push_str(&format!(
        "rm -f -- {}\n",
        quote(&script_path.to_string_lossy())
    ));
    for (key, value) in &launcher.env {
        script.push_str(&format!(
            "export {}={}\n",
            key.to_string_lossy(),
            quote(&value.to_string_lossy())
        ));
    }
    script.push_str("exec");
    script.push(' ');
    script.push_str(&quote(&launcher.program.to_string_lossy()));
    for arg in &launcher.args {
        script.push(' ');
        script.push_str(&quote(&arg.to_string_lossy()));
    }
    script.push('\n');
    std::fs::write(&script_path, script)
        .map_err(|e| CmdError::failed(format!("Could not write {}: {e}", script_path.display())))?;
    std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| CmdError::failed(format!("Could not chmod {}: {e}", script_path.display())))?;
    let mut cmd = Command::new("open");
    cmd.args(["-a", "Terminal"])
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_terminal_command(launcher: &Launcher) -> CmdResult<Command> {
    let chosen = std::env::var("TERMINAL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .filter(|value| value.contains('/') || vago_core::exe::on_path(value).is_some())
        .or_else(|| {
            [
                "x-terminal-emulator",
                "gnome-terminal",
                "kgx",
                "ptyxis",
                "konsole",
                "xfce4-terminal",
                "mate-terminal",
                "tilix",
                "wezterm",
                "kitty",
                "foot",
                "alacritty",
                "xterm",
            ]
            .into_iter()
            .find(|candidate| vago_core::exe::on_path(candidate).is_some())
            .map(str::to_owned)
        })
        .ok_or_else(|| {
            CmdError::failed(
                "No terminal emulator found: set TERMINAL or install x-terminal-emulator.",
            )
        })?;
    let name = Path::new(&chosen)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut cmd = Command::new(&chosen);
    match name.as_str() {
        "gnome-terminal" | "kgx" | "ptyxis" | "mate-terminal" | "tilix" => {
            cmd.arg("--");
        }
        "wezterm" => {
            cmd.args(["start", "--"]);
        }
        "kitty" | "foot" => {}
        _ => {
            cmd.arg("-e");
        }
    }
    cmd.arg(&launcher.program)
        .args(&launcher.args)
        .envs(launcher.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

#[cfg(test)]
mod operation_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn terminal_uses_separate_arguments_and_only_known_flags() {
        let mut options = LaunchOptions {
            harness: "codex".into(),
            cwd: "/tmp/one & two".into(),
            flags: vec!["yolo".into()],
        };
        assert_eq!(
            run_args("--target", Some(&options)).unwrap(),
            [
                "run",
                "--cwd",
                "/tmp/one & two",
                "--flag",
                "yolo",
                "--",
                "--target"
            ]
            .map(OsString::from)
        );
        options.flags.push("--yes".into());
        assert!(run_args("codex", Some(&options)).is_err());
        assert_eq!(
            run_args("codex", None).unwrap(),
            ["run", "--", "codex"].map(OsString::from)
        );
    }

    #[test]
    fn only_a_reviewed_identifier_can_authorize_changes() {
        let mut op: Operation = serde_json::from_value(
            json!({"action":"install","target":"codex","portable":"C:\\Box with spaces"}),
        )
        .unwrap();
        assert_eq!(
            op.args().unwrap(),
            [
                "install",
                "--json",
                "--dry-run",
                "--portable",
                "C:\\Box with spaces",
                "--",
                "codex"
            ]
            .map(OsString::from)
        );
        op.confirm = Some("--yes".into());
        assert!(op.args().is_err());
        op.confirm = Some("c".repeat(64));
        assert!(op.args().unwrap().contains(&OsString::from("--confirm")));
        op.method = Some("--yes".into());
        assert!(op.args().is_err());
        op.method = None;
        op.action = "shell".into();
        assert!(op.args().is_err());
        assert!(
            serde_json::from_value::<Operation>(
                json!({"action":"reset","target":"codex","yes":true})
            )
            .is_err()
        );
    }
}
