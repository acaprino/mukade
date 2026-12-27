//! The one way the runtime runs a long child process: no console window, no input, its whole process
//! tree ended when it is cancelled, runs out of time or the runtime ends (Windows job object), and
//! its output left to the caller's files so a chatty process can never block on a full pipe.
//! AI adaptation (`jobs`), the factory commands (`factory`) and the simulator (`simulate`) all run
//! through `supervise`; none keeps a loop of its own.
use anyhow::{Context, Result, bail};
use std::{
    io::{Read, Seek, SeekFrom, Write},
    process::{Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

/// Whether a program is a Windows batch launcher, which cannot take every argument: Rust refuses to pass it a
/// line break.
pub fn is_batch(program: &str) -> bool {
    std::path::Path::new(program)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

/// Infer the harness of a recognized npm `.cmd` shim when the caller has only the executable path.
pub fn harness_of_shim(program: &str) -> Option<&'static str> {
    let name = std::path::Path::new(program).file_name()?.to_str()?;
    if name.eq_ignore_ascii_case("claude.cmd") {
        Some("claude-code")
    } else if name.eq_ignore_ascii_case("codex.cmd") {
        Some("codex")
    } else if name.eq_ignore_ascii_case("opencode.cmd") {
        Some("opencode")
    } else if name.eq_ignore_ascii_case("dsh.cmd") {
        Some("deepseek")
    } else {
        None
    }
}

/// Resolve `program` into a direct `(executable, prefix_args)` pair, unwrapping verified npm `.cmd`
/// shims to their native binary or `node` + entrypoint without invoking `cmd.exe`, and refusing all
/// other batch files.
pub fn unwrap_executable(program: &str, harness: Option<&str>) -> Result<(String, Vec<String>)> {
    if is_batch(program) {
        let Some(harness) = harness.or_else(|| harness_of_shim(program)) else {
            bail!("Choose an executable, not a batch launcher");
        };
        let (exe, prefix) = mukade_plugin_registry::native::unwrap_npm_launcher(program, harness)
            .context("Choose an executable, not a batch launcher")?;
        if is_batch(&exe) {
            bail!("Choose an executable, not a batch launcher");
        }
        return Ok((exe, prefix));
    }
    Ok((program.to_owned(), Vec::new()))
}

/// Build a `Command` that never dispatches through `cmd.exe`.
pub fn direct_command(program: &str, harness: Option<&str>, args: &[String]) -> Result<Command> {
    let (exe, mut full_args) = unwrap_executable(program, harness)?;
    full_args.extend_from_slice(args);
    let mut cmd = Command::new(exe);
    cmd.args(full_args);
    Ok(cmd)
}

/// Why a process was ended by the supervisor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    TimedOut,
}

/// How a supervised process ended.
pub enum Ended {
    /// It exited by itself, successfully or not.
    Finished(ExitStatus),
    /// It was killed, with the processes it started.
    Stopped(Stop),
}

/// How often a running process is looked at.
const POLL: Duration = Duration::from_millis(200);

/// Starts `command` (input closed, no window; its output is whatever the caller set) and waits for it
/// for `limit` at most, looking at `cancelled` while it runs. A process that is cancelled or out of
/// time is killed with the processes it started.
pub fn supervise(
    mut command: Command,
    cancelled: &dyn Fn() -> bool,
    limit: Duration,
) -> Result<Ended> {
    command.stdin(Stdio::null());
    watch(command, cancelled, limit)
}

/// `supervise` for a command whose input its caller has set.
fn watch(command: Command, cancelled: &dyn Fn() -> bool, limit: Duration) -> Result<Ended> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut tree = mukade_plugin_registry::process_tree::ProcessTree::spawn(command)
        .with_context(|| format!("Cannot start {program}"))?;
    let start = Instant::now();
    loop {
        if let Some(status) = tree.try_wait()? {
            return Ok(Ended::Finished(status));
        }
        let stop = if cancelled() {
            Some(Stop::Cancelled)
        } else if start.elapsed() > limit {
            Some(Stop::TimedOut)
        } else {
            None
        };
        if let Some(stop) = stop {
            tree.stop();
            return Ok(Ended::Stopped(stop));
        }
        // Short archive reads used to pay up to 200 ms per subprocess even after Python exited.
        let elapsed = start.elapsed();
        let poll = if elapsed < Duration::from_secs(1) {
            Duration::from_millis(10)
        } else {
            POLL
        };
        std::thread::sleep(poll.min(limit.saturating_sub(elapsed)));
    }
}

/// A process `capture` stopped at its limit. What it had done by then is not known: a caller whose process
/// changes something outside this computer says so (`out_of_time`).
#[derive(Debug)]
pub struct OutOfTime(String);

impl std::fmt::Display for OutOfTime {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for OutOfTime {}

/// Whether `error` is a process that ran out of time (`OutOfTime`), or was caused by one.
pub fn out_of_time(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| cause.is::<OutOfTime>())
}

/// What a process that ran to its end printed.
pub struct Captured {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

/// `supervise` with the output kept: each stream goes to an unnamed temporary file, read once the
/// process has ended. A process that was cancelled or ran out of time is an error naming `what`; the
/// second is an `OutOfTime`.
pub fn capture(
    command: Command,
    what: &str,
    cancelled: &dyn Fn() -> bool,
    limit: Duration,
) -> Result<Captured> {
    captured(command, Stdio::null(), what, cancelled, limit)
}

/// `capture` of a process that reads `input`, whole, as its input.
pub fn capture_with_input(
    command: Command,
    input: &str,
    what: &str,
    cancelled: &dyn Fn() -> bool,
    limit: Duration,
) -> Result<Captured> {
    let mut file = tempfile::tempfile()?;
    file.write_all(input.as_bytes())?;
    file.seek(SeekFrom::Start(0))?;
    captured(command, Stdio::from(file), what, cancelled, limit)
}

fn captured(
    mut command: Command,
    input: Stdio,
    what: &str,
    cancelled: &dyn Fn() -> bool,
    limit: Duration,
) -> Result<Captured> {
    let out = tempfile::tempfile()?;
    let err = tempfile::tempfile()?;
    command
        .stdin(input)
        .stdout(Stdio::from(out.try_clone()?))
        .stderr(Stdio::from(err.try_clone()?));
    let status = match watch(command, cancelled, limit)? {
        Ended::Finished(status) => status,
        Ended::Stopped(Stop::Cancelled) => bail!("{what} was cancelled"),
        Ended::Stopped(Stop::TimedOut) => {
            return Err(OutOfTime(format!(
                "{what} ran out of time ({} seconds)",
                limit.as_secs()
            ))
            .into());
        }
    };
    let read = |mut file: std::fs::File| -> Result<String> {
        let mut bytes = vec![];
        file.seek(SeekFrom::Start(0))?;
        file.read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    };
    Ok(Captured {
        status,
        stdout: read(out)?,
        stderr: read(err)?,
    })
}

/// How much of what a process printed a message repeats.
const SAID_LIMIT: usize = 2000;

/// The end of what a process printed, for the message that says why it failed: its last `SAID_LIMIT` characters,
/// after an ellipsis when there was more.
pub fn tail(text: &str) -> String {
    let text = text.trim();
    let count = text.chars().count();
    if count <= SAID_LIMIT {
        return text.to_owned();
    }
    format!(
        "…{}",
        text.chars().skip(count - SAID_LIMIT).collect::<String>()
    )
}

/// `error` followed by what explains it: how the process ended, when it failed, and what it printed as errors.
pub fn with_output(error: anyhow::Error, done: &Captured) -> anyhow::Error {
    let mut said = format!("{error:#}");
    if !done.status.success() {
        said.push_str(&format!("\n{}", done.status));
    }
    let errors = tail(&done.stderr);
    if !errors.is_empty() {
        said.push_str(&format!("\n{errors}"));
    }
    anyhow::anyhow!(said)
}

#[cfg(test)]
mod shim_tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn unwrap_executable_resolves_verified_npm_cmd_shim_and_rejects_arbitrary_batch_files() {
        let dir = tempfile::tempdir().unwrap();
        let node_name = if cfg!(windows) { "node.exe" } else { "node" };
        let node_bin = dir.path().join(node_name);
        fs::write(&node_bin, b"stub").unwrap();

        let pkg_dir = dir.path().join("node_modules/@anthropic-ai/claude-code");
        fs::create_dir_all(&pkg_dir).unwrap();
        fs::write(
            pkg_dir.join("package.json"),
            serde_json::to_vec(&json!({
                "name": "@anthropic-ai/claude-code",
                "version": "2.1.0",
                "bin": { "claude": "cli.js" }
            }))
            .unwrap(),
        )
        .unwrap();
        let cli_js = pkg_dir.join("cli.js");
        fs::write(&cli_js, "console.log('ok');\n").unwrap();

        let shim = dir.path().join("claude.cmd");
        fs::write(
            &shim,
            "\"%~dp0\\node.exe\" \"%~dp0\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n",
        )
        .unwrap();
        let shim_str = shim.to_str().unwrap();

        let (exe, prefix) = unwrap_executable(shim_str, None).unwrap();
        assert!(!is_batch(&exe));
        assert_eq!(std::path::Path::new(&exe), node_bin.as_path());
        assert_eq!(
            prefix,
            vec![
                cli_js
                    .canonicalize()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            ]
        );

        let arbitrary = dir.path().join("arbitrary.cmd");
        fs::write(&arbitrary, "@echo off\r\n").unwrap();
        assert!(unwrap_executable(arbitrary.to_str().unwrap(), None).is_err());
        assert!(unwrap_executable(arbitrary.to_str().unwrap(), Some("claude-code")).is_err());
    }
}

#[cfg(all(test, unix))]
mod lifecycle_tests {
    use super::*;
    use std::fs;

    #[test]
    fn returning_from_a_job_retires_its_delayed_writer_on_exit_failure_timeout_and_cancel() {
        let temp = tempfile::tempdir().unwrap();
        for end in ["exit", "failure", "timeout", "cancel"] {
            let dir = temp.path().join(end);
            fs::create_dir(&dir).unwrap();
            let mut cmd = Command::new("sh");
            cmd.current_dir(&dir).args(["-c", r#"(sleep 1; touch leaked) & touch started; case "$1" in exit) exit 0;; failure) exit 3;; *) wait;; esac"#, "job", end]);
            let stop = || end == "cancel" && dir.join("started").exists();
            let result = supervise(cmd, &stop, Duration::from_millis(450)).unwrap();
            assert!(dir.join("started").exists());
            match (end, result) {
                ("exit", Ended::Finished(s)) => assert!(s.success()),
                ("failure", Ended::Finished(s)) => assert_eq!(s.code(), Some(3)),
                ("timeout", Ended::Stopped(Stop::TimedOut))
                | ("cancel", Ended::Stopped(Stop::Cancelled)) => {}
                _ => panic!("unexpected outcome for {end}"),
            }
        }
        std::thread::sleep(Duration::from_millis(1100));
        for dir in fs::read_dir(temp.path()).unwrap() {
            assert!(!dir.unwrap().path().join("leaked").exists());
        }
    }
}
