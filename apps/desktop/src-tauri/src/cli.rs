//! The window's one way to Mukade: the `mukade` command line beside it, started once with `serve`,
//! asked one JSON line at a time (`docs/usage.md`, "mukade serve"). The window links nothing of
//! Mukade: what it shows and does is an answer of that process. It is started with the window
//! (`Cli::start`), so a missing program, or one of another release, is said once when the page
//! opens; each request still says it too.
//!
//! One process for the window's life, not one per request: it keeps the installations it listed
//! and the session the reader has open, so a large session is read once for its transcript, its
//! turn limits and its raw pages; and it answers several requests at once, so the chat is polled
//! while a hop writes. When it ends, the requests still waiting are answered with why, and the next
//! request starts it again.
//!
//! A write belongs to that process: when the window goes, the end of its input lets it finish what
//! it was asked before it exits.

use crate::error::{CmdError, CmdResult};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::time::Duration;

/// The form of the protocol this window speaks: the first line `mukade serve` prints names it.
pub const SCHEMA: &str = "mukade.serve/1";

/// The variable that names another `mukade` (one built from the same sources) for development.
pub const VARIABLE: &str = "MUKADE_CLI";

/// How long the window waits, at its start, for the first line of `mukade serve`.
pub const START_WAIT: Duration = Duration::from_secs(10);

/// How many of the last lines `mukade` wrote on its error stream are kept, to say why it ended.
const STDERR_LINES: usize = 8;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// How the process is started: the program, its arguments and the variables set for it alone.
#[derive(Debug, Clone)]
pub struct Launcher {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
}

/// The file name of the command line.
pub fn executable_name() -> &'static str {
    if cfg!(windows) {
        "mukade.exe"
    } else {
        "mukade"
    }
}

impl Launcher {
    /// `mukade serve`, `mukade` being the one `MUKADE_CLI` names, else the one beside this program.
    pub fn beside_this_program() -> CmdResult<Self> {
        let named = std::env::var_os(VARIABLE).filter(|value| !value.is_empty());
        let exe = std::env::current_exe()
            .map_err(|error| CmdError::failed(format!("where is this program? {error}")))?;
        Self::serve(named.map(PathBuf::from), &exe)
    }

    /// `mukade serve` with `named`, else the `mukade` beside `exe`; refused when it is not there.
    pub fn serve(named: Option<PathBuf>, exe: &Path) -> CmdResult<Self> {
        let program = match named {
            Some(program) => program,
            None => exe.with_file_name(executable_name()),
        };
        if !program.is_file() {
            return Err(CmdError::not_found(format!(
                "{} is missing: the window does all its work through the command line {}, which \
                 the release puts beside it. Put the two programs of the release in one folder \
                 again, or name a mukade built from the same sources with {VARIABLE}.",
                program.display(),
                executable_name(),
            )));
        }
        Ok(Self {
            program,
            args: vec!["serve".into()],
            env: Vec::new(),
        })
    }

    fn spawn(&self) -> CmdResult<Connection> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .envs(self.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|error| {
            CmdError::failed(format!("{} did not start: {error}", self.program.display()))
        })?;
        let input = child.stdin.take();
        let output = child.stdout.take();
        let errors = child.stderr.take();
        let (Some(input), Some(output), Some(errors)) = (input, output, errors) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CmdError::failed(
                "the command line's pipes could not be opened",
            ));
        };
        let connection = Connection {
            input: Mutex::new(input),
            shared: Arc::new(Shared::default()),
            sequence: AtomicU64::new(1),
        };
        let stderr = connection.shared.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(errors).lines().map_while(Result::ok) {
                let mut tail = locked(&stderr.stderr);
                if tail.len() == STDERR_LINES {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });
        let shared = connection.shared.clone();
        let program = self.program.clone();
        std::thread::spawn(move || read_answers(output, child, &shared, &program));
        Ok(connection)
    }
}

/// What the reader of answers and the requests share.
#[derive(Default)]
struct Shared {
    waiting: Mutex<Waiting>,
    /// Told when the process names its protocol or ends.
    changed: Condvar,
    stderr: Mutex<VecDeque<String>>,
}

#[derive(Default)]
struct Waiting {
    /// Each request waiting for its answer, by id.
    senders: HashMap<u64, mpsc::Sender<CmdResult<Value>>>,
    /// Why no more answers come: the process ended, or it speaks another protocol.
    closed: Option<CmdError>,
    /// The process named this window's protocol.
    ready: bool,
}

impl Shared {
    /// No more answers: every request still waiting gets `why`, and so does every later one.
    fn close(&self, why: CmdError) {
        let mut waiting = locked(&self.waiting);
        for (_, sender) in waiting.senders.drain() {
            let _ = sender.send(Err(why.clone()));
        }
        waiting.closed.get_or_insert(why);
        self.changed.notify_all();
    }

    fn ready(&self) {
        locked(&self.waiting).ready = true;
        self.changed.notify_all();
    }

    fn stderr_tail(&self) -> String {
        locked(&self.stderr)
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Read the process's answers until it ends, each to the request that waits for it.
fn read_answers(
    output: std::process::ChildStdout,
    mut child: Child,
    shared: &Shared,
    program: &Path,
) {
    for line in BufReader::new(output).lines() {
        let Ok(line) = line else { break };
        // Only JSON objects are answers; any other line is not the protocol's and is passed over.
        let Ok(Value::Object(frame)) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(schema) = frame.get("schema") {
            if schema.as_str() == Some(SCHEMA) {
                shared.ready();
                continue;
            }
            let _ = child.kill();
            shared.close(CmdError::failed(format!(
                "{} speaks {schema}, and this window speaks {SCHEMA}: use the two programs of one \
                 release together",
                program.display()
            )));
            let _ = child.wait();
            return;
        }
        let Some(id) = frame.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let Some(sender) = locked(&shared.waiting).senders.remove(&id) else {
            continue;
        };
        let answer = if frame.get("ok") == Some(&Value::Bool(true)) {
            Ok(frame.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(frame
                .get("error")
                .cloned()
                .and_then(|error| serde_json::from_value(error).ok())
                .unwrap_or_else(|| CmdError::failed("the command line answered with no error")))
        };
        let _ = sender.send(answer);
    }
    let status = child
        .wait()
        .map(|status| match status.code() {
            Some(code) => format!("exit code {code}"),
            None => "stopped".to_string(),
        })
        .unwrap_or_else(|error| error.to_string());
    // The error stream ends with the process: what it said last is the reason.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let said = shared.stderr_tail();
    shared.close(CmdError::failed(format!(
        "{} ended ({status}){}; the next request starts it again",
        program.display(),
        if said.is_empty() {
            String::new()
        } else {
            format!(": {said}")
        }
    )));
}

struct Connection {
    input: Mutex<ChildStdin>,
    shared: Arc<Shared>,
    sequence: AtomicU64,
}

impl Connection {
    fn closed(&self) -> bool {
        locked(&self.shared.waiting).closed.is_some()
    }

    /// Wait until the process has named this window's protocol: why it cannot be used, otherwise.
    fn started(&self, within: Duration) -> CmdResult<()> {
        let waiting = locked(&self.shared.waiting);
        let (waiting, _) = self
            .shared
            .changed
            .wait_timeout_while(waiting, within, |waiting| {
                !waiting.ready && waiting.closed.is_none()
            })
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(why) = &waiting.closed {
            return Err(why.clone());
        }
        if !waiting.ready {
            return Err(CmdError::failed(format!(
                "the command line did not name its protocol within {} s",
                within.as_secs()
            )));
        }
        Ok(())
    }

    fn request(&self, op: &str, args: Value) -> CmdResult<Value> {
        let id = self.sequence.fetch_add(1, Ordering::Relaxed);
        let (send, receive) = mpsc::channel();
        {
            let mut waiting = locked(&self.shared.waiting);
            if let Some(why) = &waiting.closed {
                return Err(why.clone());
            }
            waiting.senders.insert(id, send);
        }
        let line = json!({ "id": id, "op": op, "args": args });
        let written = {
            let mut input = locked(&self.input);
            serde_json::to_writer(&mut *input, &line)
                .map_err(std::io::Error::from)
                .and_then(|()| input.write_all(b"\n"))
                .and_then(|()| input.flush())
        };
        if let Err(error) = written {
            locked(&self.shared.waiting).senders.remove(&id);
            return Err(CmdError::failed(format!(
                "the command line did not take the request: {error}"
            )));
        }
        receive
            .recv()
            .unwrap_or_else(|_| Err(CmdError::failed("the command line stopped answering")))
    }
}

/// The command line as the window uses it: started with the window (`start`) or at the first
/// request, and again at the next request after it ended.
pub struct Cli {
    launcher: Box<dyn Fn() -> CmdResult<Launcher> + Send + Sync>,
    connection: Mutex<Option<Arc<Connection>>>,
}

impl Cli {
    /// The `mukade` beside this program (or the one `MUKADE_CLI` names), looked for at each start,
    /// so a missing one is said at every request.
    pub fn beside_this_program() -> Self {
        Self::new(Launcher::beside_this_program)
    }

    pub fn new(launcher: impl Fn() -> CmdResult<Launcher> + Send + Sync + 'static) -> Self {
        Self {
            launcher: Box::new(launcher),
            connection: Mutex::new(None),
        }
    }

    fn connection(&self) -> CmdResult<Arc<Connection>> {
        let mut current = locked(&self.connection);
        if let Some(connection) = current.as_ref().filter(|connection| !connection.closed()) {
            return Ok(connection.clone());
        }
        let connection = Arc::new((self.launcher)()?.spawn()?);
        *current = Some(connection.clone());
        Ok(connection)
    }

    /// Start the process now, if it is not running, and wait until it names its protocol: the
    /// window does it as it opens, and the page says what this answers. It blocks.
    pub fn start(&self, within: Duration) -> CmdResult<()> {
        self.connection()?.started(within)
    }

    /// Ask for `op` with `args` and wait for the answer. It blocks: the commands call it off the
    /// window's thread.
    pub fn request(&self, op: &str, args: Value) -> CmdResult<Value> {
        self.connection()?.request(op, args)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// This test binary run again as a stand-in for `mukade serve`, in `mode`.
    fn fake(mode: &str) -> Cli {
        let mode = mode.to_string();
        Cli::new(move || {
            Ok(Launcher {
                program: std::env::current_exe().unwrap(),
                args: [
                    "cli::tests::fake_server",
                    "--exact",
                    "--quiet",
                    "--nocapture",
                    "--test-threads=1",
                ]
                .map(OsString::from)
                .to_vec(),
                env: vec![("MUKADE_FAKE_SERVE".into(), mode.clone().into())],
            })
        })
    }

    /// Not a test: the stand-in. `echo` answers each request with its op and arguments, `fail`
    /// with a refusal, `exit` ends the process; `old` speaks another protocol, `silent` none.
    #[test]
    fn fake_server() {
        let Ok(mode) = std::env::var("MUKADE_FAKE_SERVE") else {
            return;
        };
        let mut out = std::io::stdout();
        let schema = if mode == "old" {
            "mukade.serve/0"
        } else {
            SCHEMA
        };
        if mode != "silent" {
            writeln!(out, "\n{}", json!({ "schema": schema })).unwrap();
            out.flush().unwrap();
        }
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let request: Value = serde_json::from_str(&line).unwrap();
            let id = request["id"].clone();
            let answer = match request["op"].as_str().unwrap() {
                "fail" => json!({"id": id, "ok": false,
                    "error": {"kind": "refused", "message": "no", "exit_code": 2}}),
                "exit" => {
                    eprintln!("the stand-in gave up");
                    std::process::exit(3);
                }
                op => json!({"id": id, "ok": true, "result": {"op": op, "args": request["args"]}}),
            };
            writeln!(out, "{answer}").unwrap();
            out.flush().unwrap();
        }
        std::process::exit(0);
    }

    #[test]
    fn a_request_is_answered_and_an_error_answer_is_the_error() {
        let cli = fake("echo");
        let answer = cli.request("transcript", json!({"id": "s1"})).unwrap();
        assert_eq!(answer, json!({"op": "transcript", "args": {"id": "s1"}}));
        let refused = cli.request("fail", json!({})).unwrap_err();
        assert_eq!(refused, CmdError::refused("no"));
        // Several requests at once, each answered with its own.
        let cli = Arc::new(cli);
        let threads: Vec<_> = (0..8)
            .map(|n| {
                let cli = cli.clone();
                std::thread::spawn(move || cli.request("echo", json!(n)).unwrap()["args"].clone())
            })
            .collect();
        for (n, thread) in threads.into_iter().enumerate() {
            assert_eq!(thread.join().unwrap(), json!(n));
        }
    }

    #[test]
    fn a_process_that_ends_says_why_and_the_next_request_starts_it_again() {
        let cli = fake("echo");
        cli.request("echo", json!({})).unwrap();
        let gone = cli.request("exit", json!({})).unwrap_err();
        assert_eq!(gone.kind, "failed");
        assert!(gone.message.contains("exit code 3"), "{}", gone.message);
        assert!(
            gone.message.contains("the stand-in gave up"),
            "{}",
            gone.message
        );
        assert!(cli.request("echo", json!({})).is_ok(), "started again");
    }

    #[test]
    fn another_protocol_is_refused_by_name() {
        let error = fake("old").request("echo", json!({})).unwrap_err();
        assert!(
            error.message.contains("mukade.serve/0"),
            "{}",
            error.message
        );
        assert!(error.message.contains(SCHEMA), "{}", error.message);
    }

    #[test]
    fn the_window_starts_the_command_line_and_waits_for_its_protocol() {
        let cli = fake("echo");
        cli.start(START_WAIT).unwrap();
        let first = locked(&cli.connection)
            .clone()
            .expect("started before any request");
        cli.request("echo", json!({})).unwrap();
        let used = locked(&cli.connection).clone().unwrap();
        assert!(
            Arc::ptr_eq(&first, &used),
            "the request used the started process"
        );

        let old = fake("old").start(START_WAIT).unwrap_err();
        assert!(old.message.contains("mukade.serve/0"), "{}", old.message);
        let silent = fake("silent")
            .start(Duration::from_millis(300))
            .unwrap_err();
        assert!(
            silent.message.contains("did not name its protocol"),
            "{}",
            silent.message
        );
        let folder = std::env::temp_dir().join(format!("mukade-ui-none-{}", std::process::id()));
        let missing = Cli::new(move || Launcher::serve(None, &folder.join("mukade-ui")))
            .start(START_WAIT)
            .unwrap_err();
        assert_eq!(missing.kind, "not_found");
    }

    #[test]
    fn a_missing_command_line_is_refused_clearly() {
        let folder = std::env::temp_dir().join(format!("mukade-ui-alone-{}", std::process::id()));
        let error = Launcher::serve(None, &folder.join("mukade-ui")).unwrap_err();
        assert_eq!(error.kind, "not_found");
        assert!(
            error.message.contains(executable_name()),
            "{}",
            error.message
        );
        assert!(error.message.contains(VARIABLE), "{}", error.message);
        let named = Launcher::serve(Some(folder.join("elsewhere")), Path::new("x")).unwrap_err();
        assert!(named.message.contains("elsewhere"), "{}", named.message);
        // The window answers every request with that refusal, and keeps no process.
        let cli = Cli::new(move || Launcher::serve(None, &folder.join("mukade-ui")));
        assert_eq!(
            cli.request("installations", json!({})).unwrap_err().kind,
            "not_found"
        );
    }
}
