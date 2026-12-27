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
