//! The window's one way to Mukade: the `mukade` command line beside it, started once with `serve`,
//! asked one JSON line at a time (`docs/usage/automation.md`, "mukade serve"). The window links nothing of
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

use crate::error::{CmdError, CmdResult, RequestError};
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

/// How long a request waits for its answer before the window says it got none. The operations it
/// bounds end well within it (the chat's own calls give up after 5 s); this is for one that never
/// answers, a bug or a file system that does not return. The process is left running, and a late
/// answer is passed over. A hop or an import waits without a limit: its outcome would be unknown,
/// and the page keeps it until it is checked. So do a scan ([`WALKS`]) and a plugin check or sync.
pub const REPLY_WAIT: Duration = Duration::from_secs(5 * 60);

/// The operations that walk folders. Their bound is a number of folders, not a time: a large
/// tree on a slow disk may take longer than [`REPLY_WAIT`] and still finish, so they wait for it.
const WALKS: [&str; 2] = ["installations", "scan_folder"];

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

/// The file name of `program`, a command line of the release.
fn file_name(program: &str) -> String {
    format!("{program}{}", std::env::consts::EXE_SUFFIX)
}

/// The file name of the command line.
#[cfg(test)]
pub fn executable_name() -> String {
    file_name("mukade")
}

/// The variable that names another `mukade-chat` for development, as [`VARIABLE`] names `mukade`.
pub const CHAT_VARIABLE: &str = "MUKADE_CHAT_CLI";

/// The variable that names another `mukade-plugin-cli` for development, as [`VARIABLE`] names `mukade`.
pub const PLUGIN_VARIABLE: &str = "MUKADE_PLUGIN_CLI";

impl Launcher {
    /// `mukade serve`, `mukade` being the one `MUKADE_CLI` names, else the one beside this program.
    pub fn beside_this_program() -> CmdResult<Self> {
        Self::serve(Self::named(VARIABLE), &Self::this_program()?)
    }

    /// `mukade-chat --serve`, the chat's command line, which answers the window's `chat_*`
    /// requests: the one `MUKADE_CHAT_CLI` names, else the one beside this program.
    pub fn chat_beside_this_program() -> CmdResult<Self> {
        Self::chat(Self::named(CHAT_VARIABLE), &Self::this_program()?)
    }

    /// `mukade-plugin-cli --serve`, Mukade's command line, which answers the window's `plugins` requests: the
    /// one `MUKADE_PLUGIN_CLI` names, else the one beside this program.
    pub fn plugins_beside_this_program() -> CmdResult<Self> {
        Self::plugins(
            Self::named(PLUGIN_VARIABLE).or_else(|| Self::named("MURO_CLI")),
            &Self::this_program()?,
        )
    }

    fn named(variable: &str) -> Option<PathBuf> {
        std::env::var_os(variable)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    }

    fn this_program() -> CmdResult<PathBuf> {
        std::env::current_exe()
            .map_err(|error| CmdError::failed(format!("where is this program? {error}")))
    }

    /// `mukade serve` with `named`, else the `mukade` beside `exe`; refused when it is not there.
    pub fn serve(named: Option<PathBuf>, exe: &Path) -> CmdResult<Self> {
        Self::command_line(named, exe, "mukade", "serve", VARIABLE)
    }

    /// `mukade-chat --serve` with `named`, else the `mukade-chat` beside `exe`.
    pub fn chat(named: Option<PathBuf>, exe: &Path) -> CmdResult<Self> {
        Self::command_line(named, exe, "mukade-chat", "--serve", CHAT_VARIABLE)
    }

    /// `mukade-plugin-cli --serve` with `named`, else the `mukade-plugin-cli` beside `exe`.
    pub fn plugins(named: Option<PathBuf>, exe: &Path) -> CmdResult<Self> {
        Self::command_line(named, exe, "mukade-plugin-cli", "--serve", PLUGIN_VARIABLE)
    }

    fn command_line(
        named: Option<PathBuf>,
        exe: &Path,
        name: &str,
        serve: &str,
        variable: &str,
    ) -> CmdResult<Self> {
        let file = file_name(name);
        let program = match named {
            Some(program) => program,
            None => exe.with_file_name(&file),
        };
        if !program.is_file() {
            return Err(CmdError::not_found(format!(
                "{} is missing: the window does all its work through the command line {file}, which \
                 the release puts beside it. Put the programs of the release in one folder \
                 again, or name a {name} built from the same sources with {variable}.",
                program.display(),
            )));
        }
        Ok(Self {
            program,
            args: vec![serve.into()],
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
            child: Arc::new(Mutex::new(child)),
            input: Mutex::new(input),
            shared: Arc::new(Shared::default()),
            sequence: AtomicU64::new(1),
        };
        let stderr = connection.shared.clone();
        std::thread::spawn(move || {
            for line in lossy_lines(errors) {
                let mut tail = locked(&stderr.stderr);
                if tail.len() == STDERR_LINES {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });
        let child = connection.child.clone();
        let shared = connection.shared.clone();
        let program = self.program.clone();
        std::thread::spawn(move || read_answers(output, child, &shared, &program));
        Ok(connection)
    }
}

/// The lines of `pipe` until it ends or fails, each read as UTF-8 with any byte that is not
/// replaced: a line of another encoding is passed over, and the pipe is still read to its end, so
/// the process never finds it closed.
fn lossy_lines(pipe: impl std::io::Read) -> impl Iterator<Item = String> {
    let mut reader = BufReader::new(pipe);
    let mut line = Vec::new();
    std::iter::from_fn(move || {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                Some(text.trim_end_matches(['\n', '\r']).to_string())
            }
        }
    })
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
    senders: HashMap<u64, mpsc::Sender<Result<Value, RequestError>>>,
    /// Why no more answers come: the process ended, or it speaks another protocol.
    closed: Option<CmdError>,
    /// The process named this window's protocol.
    ready: bool,
}

impl Shared {
    /// No more answers: every request still waiting gets `why`, and so does every later one.
    fn close(&self, why: CmdError) {
        let mut waiting = locked(&self.waiting);
        let why = waiting.closed.get_or_insert(why).clone();
        for (_, sender) in waiting.senders.drain() {
            let _ = sender.send(Err(RequestError::Unknown(why.clone())));
        }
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
    child: Arc<Mutex<Child>>,
    shared: &Shared,
    program: &Path,
) {
    for line in lossy_lines(output) {
        // Only JSON objects are answers; any other line is not the protocol's and is passed over.
        let Ok(Value::Object(frame)) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(schema) = frame.get("schema") {
            if schema.as_str() == Some(SCHEMA) {
                shared.ready();
                continue;
            }
            let _ = locked(&child).kill();
            shared.close(CmdError::failed(format!(
                "{} speaks {schema}, and this window speaks {SCHEMA}: use the two programs of one \
                 release together",
                program.display()
            )));
            let _ = locked(&child).wait();
            return;
        }
        let Some(id) = frame.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let Some(sender) = locked(&shared.waiting).senders.remove(&id) else {
            continue;
        };
        let answer = match frame.get("ok").and_then(Value::as_bool) {
            Some(true) => frame.get("result").cloned().map(Ok),
            Some(false) => frame
                .get("error")
                .cloned()
                .and_then(|error| serde_json::from_value::<CmdError>(error).ok())
                .map(|error| {
                    if error.kind == "outcome_unknown" {
                        Err(RequestError::Unknown(error))
                    } else {
                        Err(RequestError::Rejected(error))
                    }
                }),
            None => None,
        };
        let _ = sender.send(answer.unwrap_or_else(|| {
            Err(RequestError::Unknown(CmdError::failed(
                "the command line returned an incomplete answer",
            )))
        }));
    }
    // Let the process publish its exit status and the stderr reader collect its last lines.
    // A child can close stdout while it is still running. In that case release callers before
    // waiting for its work to finish.
    std::thread::sleep(Duration::from_millis(50));
    let status = match locked(&child).try_wait() {
        Ok(Some(status)) => how_it_ended(status),
        Ok(None) => "closed its output".to_string(),
        Err(error) => error.to_string(),
    };
    let said = shared.stderr_tail();
    // The page shows this to the person: the program's name, not the folder it was started from.
    shared.close(CmdError::failed(format!(
        "Mukade's background process ({}) ended unexpectedly ({status}){}; the next request starts it again",
        program
            .file_stem()
            .map_or_else(|| program.display().to_string(), |name| name.to_string_lossy().into_owned()),
        if said.is_empty() {
            String::new()
        } else {
            format!(": {said}")
        }
    )));
    if !locked(&shared.waiting).ready {
        let _ = locked(&child).kill();
    }
    let _ = locked(&child).wait();
}

/// How a process ended, in words: its exit code, or on Unix the signal that killed it.
fn how_it_ended(status: std::process::ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("exit code {code}");
    }
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return format!("killed by signal {signal}");
    }
    "no exit code".to_string()
}

struct Connection {
    child: Arc<Mutex<Child>>,
    input: Mutex<ChildStdin>,
    shared: Arc<Shared>,
    sequence: AtomicU64,
}

impl Connection {
    fn closed(&self) -> bool {
        if locked(&self.shared.waiting).closed.is_some() {
            return true;
        }
        // The helper may have exited before the reader sees EOF, especially if a descendant
        // still holds its output. Never wait here for a child whose reader is reaping it.
        self.child
            .try_lock()
            .is_ok_and(|mut child| child.try_wait().is_ok_and(|status| status.is_some()))
    }

    /// Wait until the process has named this window's protocol: why it cannot be used, otherwise.
    fn started(&self, within: Duration) -> CmdResult<()> {
        let waiting = locked(&self.shared.waiting);
        let (mut waiting, _) = self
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
            let why = CmdError::failed(format!(
                "the command line did not name its protocol within {} s",
                within.as_secs()
            ));
            waiting.closed = Some(why.clone());
            self.shared.changed.notify_all();
            drop(waiting);
            let mut child = locked(&self.child);
            if child.kill().is_ok() {
                let _ = child.wait();
            } else {
                let _ = child.try_wait();
            }
            return Err(why);
        }
        Ok(())
    }

    /// Send `op` and wait for its answer: `within`, when given, or until the process ends.
    fn request(
        &self,
        op: &str,
        args: Value,
        within: Option<Duration>,
    ) -> Result<Value, RequestError> {
        let id = self.sequence.fetch_add(1, Ordering::Relaxed);
        let (send, receive) = mpsc::channel();
        {
            let mut waiting = locked(&self.shared.waiting);
            if let Some(why) = &waiting.closed {
                return Err(RequestError::BeforeSend(why.clone()));
            }
            waiting.senders.insert(id, send);
        }
        let line = json!({ "id": id, "op": op, "args": args });
        let written = {
            let mut input = locked(&self.input);
            if let Some(why) = &locked(&self.shared.waiting).closed {
                return Err(RequestError::BeforeSend(why.clone()));
            }
            serde_json::to_writer(&mut *input, &line)
                .map_err(std::io::Error::from)
                .and_then(|()| input.write_all(b"\n"))
                .and_then(|()| input.flush())
        };
        if let Err(error) = written {
            self.shared.close(CmdError::failed(format!(
                "the command line did not take the request: {error}"
            )));
        }
        let stopped =
            || RequestError::Unknown(CmdError::failed("the command line stopped answering"));
        let Some(within) = within else {
            return receive.recv().unwrap_or_else(|_| Err(stopped()));
        };
        match receive.recv_timeout(within) {
            Ok(answer) => answer,
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(stopped()),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // The reader has taken the waiter: its answer is on the way (or the process ended).
                if locked(&self.shared.waiting).senders.remove(&id).is_none() {
                    return receive.recv().unwrap_or_else(|_| Err(stopped()));
                }
                let operation = match (op, line["args"]["action"].as_str()) {
                    ("plugins", Some(action)) => format!("plugins {action}"),
                    _ => op.to_owned(),
                };
                Err(RequestError::Unknown(CmdError::failed(format!(
                    "the command line did not answer {operation} within {} s; it may still be at work \
                     on it, so try again later",
                    within.as_secs()
                ))))
            }
        }
    }
}

/// The command line as the window uses it: started with the window (`start`) or at the first
/// request, and again at the next request after it ended.
pub struct Cli {
    launcher: Box<dyn Fn() -> CmdResult<Launcher> + Send + Sync>,
    current: Mutex<Current>,
    inventory_request: Mutex<()>,
    plugin_writer: Mutex<()>,
    /// How long a request other than a write waits for its answer ([`REPLY_WAIT`]).
    reply_wait: Duration,
}

#[derive(Default)]
struct Current {
    connection: Option<Arc<Connection>>,
    inventory: Option<Value>,
}

impl Cli {
    /// The `mukade` beside this program (or the one `MUKADE_CLI` names), looked for at each start,
    /// so a missing one is said at every request.
    pub fn beside_this_program() -> Self {
        Self::new(Launcher::beside_this_program)
    }

    /// The `mukade-chat` beside this program (or the one `MUKADE_CHAT_CLI` names). It is started
    /// by the first chat request, not with the window.
    pub fn chat_beside_this_program() -> Self {
        Self::new(Launcher::chat_beside_this_program)
    }

    /// The `mukade-plugin-cli` beside this program (or the one `MUKADE_PLUGIN_CLI` names). It is started by the first
    /// plugin request.
    pub fn plugins_beside_this_program() -> Self {
        Self::new(Launcher::plugins_beside_this_program)
    }

    pub fn new(launcher: impl Fn() -> CmdResult<Launcher> + Send + Sync + 'static) -> Self {
        Self {
            launcher: Box::new(launcher),
            current: Mutex::new(Current::default()),
            inventory_request: Mutex::new(()),
            plugin_writer: Mutex::new(()),
            reply_wait: REPLY_WAIT,
        }
    }

    fn connection(
        &self,
        current: &mut Current,
        within: Duration,
        restore_inventory: bool,
    ) -> CmdResult<Arc<Connection>> {
        if let Some(connection) = current.connection.as_ref().filter(|conn| !conn.closed()) {
            return Ok(connection.clone());
        }
        current.connection = None;
        let connection = Arc::new((self.launcher)()?.spawn()?);
        connection.started(within)?;
        if restore_inventory && let Some(inventory) = &current.inventory {
            connection.request("installations", inventory.clone(), None)?;
        }
        current.connection = Some(connection.clone());
        Ok(connection)
    }

    /// Start the process now, if it is not running, and wait until it names its protocol: the
    /// window does it as it opens, and the page says what this answers. It blocks.
    pub fn start(&self, within: Duration) -> CmdResult<()> {
        self.connection(&mut locked(&self.current), within, true)?;
        Ok(())
    }

    /// Ask for `op` with `args` and wait for the answer, at most [`REPLY_WAIT`] (a scan, as long
    /// as it takes). It blocks: the commands call it off the window's thread.
    pub fn request(&self, op: &str, args: Value) -> CmdResult<Value> {
        // The tray and the file watcher bypass the WebView's request queue. Join
        // registry writers here, before sending or starting the response timer.
        // Snapshot/status, job polling and cancellation must still get through.
        let action = if op == "plugins" {
            args["action"].as_str()
        } else {
            None
        };
        // Plan and scan run native commands per profile, just like check and
        // sync. Those steps have individual limits. Timing out their sum loses
        // the reply while the service is still holding the registry.
        let long_writer = matches!(
            action,
            Some(
                "inspect_plugin_source"
                    | "save_plugin"
                    | "resolve"
                    | "plan"
                    | "scan"
                    | "check"
                    | "apply"
                    | "sync_now"
            )
        );
        let writer = long_writer
            || matches!(
                action,
                Some(
                    "remove_plugin"
                        | "select_plugin_target"
                        | "save_target"
                        | "remove_target"
                        | "save_orchestration"
                        | "settings"
                        | "set_removal_policy"
                        | "recover_sync"
                        | "import_registry"
                        | "import_muro"
                )
            );
        let _writer = writer.then(|| locked(&self.plugin_writer));
        // Factory runs have their own deadline and cancellation.
        let unbounded = long_writer
            || matches!(
                action,
                Some(
                    "project_updates"
                        | "sync_project"
                        | "open_project"
                        | "release_project"
                        | "edit_project"
                        | "extract_project"
                        | "extract_plugin"
                        | "simulate"
                        | "projects"
                )
            );
        let within = (!unbounded && !WALKS.contains(&op)).then_some(self.reply_wait);
        self.send(op, args, within).map_err(CmdError::from)
    }

    /// Ask for a write (a hop, an import), and wait for its answer however long it takes, without
    /// collapsing a lost reply into a CLI refusal.
    pub fn exchange(&self, op: &str, args: Value) -> Result<Value, RequestError> {
        self.send(op, args, None)
    }

    fn send(&self, op: &str, args: Value, within: Option<Duration>) -> Result<Value, RequestError> {
        if op != "installations" {
            let connection = self.connection(&mut locked(&self.current), START_WAIT, true)?;
            return connection.request(op, args, within);
        }

        // Keep consecutive scans ordered, while letting ordinary calls use an already-ready
        // helper. A new helper must finish its first scan before any other operation uses it.
        let _listing = locked(&self.inventory_request);
        let mut current = locked(&self.current);
        current.inventory = Some(args.clone());
        if let Some(connection) = current
            .connection
            .as_ref()
            .filter(|conn| !conn.closed())
            .cloned()
        {
            drop(current);
            return connection.request(op, args, within);
        }
        let connection = self.connection(&mut current, START_WAIT, false)?;
        connection.request(op, args, within)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// This test binary run again as a stand-in for `mukade serve`, in `mode`.
    fn fake(mode: &str) -> Cli {
        let mode = mode.to_string();
        Cli::new(move || Ok(fake_launcher(&mode)))
    }

    fn fake_launcher(mode: &str) -> Launcher {
        Launcher {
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
            env: vec![("MUKADE_FAKE_SERVE".into(), mode.into())],
        }
    }

    /// Not a test: the stand-in. `echo` answers each request with its op and arguments, `fail`
    /// with a refusal, `hang` never, `scan_folder` after 600 ms, `latin1` after a line that is not UTF-8 on each pipe,
    /// `complain` after a line on its error stream, `exit` ends the process; `old` speaks another
    /// protocol, `silent` none.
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
        let mut inventory = Value::Null;
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let request: Value = serde_json::from_str(&line).unwrap();
            let id = request["id"].clone();
            let answer = match request["op"].as_str().unwrap() {
                "fail" => json!({"id": id, "ok": false,
                    "error": {"kind": "refused", "message": "no", "exit_code": 2}}),
                "uncertain" => json!({"id": id, "ok": false,
                    "error": {"kind": "outcome_unknown", "message": "check the store", "exit_code": 4}}),
                "exit" => {
                    eprintln!("the stand-in gave up");
                    std::process::exit(3);
                }
                "abort" => std::process::abort(),
                "installations" => {
                    inventory = request["args"].clone();
                    json!({"id": id, "ok": true, "result": inventory})
                }
                "installed" => json!({"id": id, "ok": true, "result": inventory}),
                "hang" => continue,
                "scan_folder" => {
                    std::thread::sleep(Duration::from_millis(600));
                    json!({"id": id, "ok": true, "result": "scanned"})
                }
                "plugins" if mode == "queue" => {
                    json!({"id": id, "ok": true, "result": request["args"]["action"]})
                }
                "plugins" => {
                    std::thread::sleep(Duration::from_millis(600));
                    json!({"id": id, "ok": true, "result": "synced"})
                }
                "latin1" => {
                    // A line in another encoding on each pipe, then the answer.
                    let mut err = std::io::stderr();
                    err.write_all(b"caf\xe9 au lait\n").unwrap();
                    err.flush().unwrap();
                    out.write_all(b"caf\xe9\n").unwrap();
                    json!({"id": id, "ok": true, "result": "after"})
                }
                "complain" => {
                    eprintln!("still heard");
                    json!({"id": id, "ok": true, "result": "said"})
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
        let Err(RequestError::Rejected(refused)) = cli.exchange("fail", json!({})) else {
            panic!("an explicit CLI refusal must have a known outcome");
        };
        assert_eq!(refused, CmdError::refused("no"));
        let Err(RequestError::Unknown(uncertain)) = cli.exchange("uncertain", json!({})) else {
            panic!("a CLI reply can explicitly say that the outcome is unknown");
        };
        assert_eq!(uncertain.kind, "outcome_unknown");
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
        let Err(RequestError::Unknown(gone)) = cli.exchange("exit", json!({})) else {
            panic!("a lost reply must preserve the unknown outcome");
        };
        assert_eq!(gone.kind, "failed");
        assert!(gone.message.contains("exit code 3"), "{}", gone.message);
        assert!(
            gone.message.contains("the stand-in gave up"),
            "{}",
            gone.message
        );
        let path = std::env::current_exe().unwrap().display().to_string();
        assert!(!gone.message.contains(&path), "{}", gone.message);
        assert!(cli.request("echo", json!({})).is_ok(), "started again");
    }

    #[cfg(unix)]
    #[test]
    fn a_process_killed_by_a_signal_says_so() {
        let cli = fake("echo");
        let Err(RequestError::Unknown(gone)) = cli.exchange("abort", json!({})) else {
            panic!("a lost reply must preserve the unknown outcome");
        };
        assert!(
            gone.message.contains("killed by signal 6"),
            "{}",
            gone.message
        );
    }

    #[test]
    fn a_background_writer_holds_edits_but_not_the_plugin_display() {
        let cli = fake("queue");
        cli.start(START_WAIT).unwrap();
        let (send, receive) = mpsc::channel();
        let background = locked(&cli.plugin_writer);
        std::thread::scope(|scope| {
            for action in ["save_plugin", "plan", "sync_now", "snapshot"] {
                let send = send.clone();
                let cli = &cli;
                scope.spawn(move || {
                    let reply = cli.request("plugins", json!({"action":action})).unwrap();
                    send.send(reply).unwrap();
                });
            }
            let first = receive.recv_timeout(START_WAIT);
            let second = receive.recv_timeout(Duration::from_millis(100));
            drop(background);
            assert_eq!(first.unwrap(), "snapshot");
            assert!(second.is_err());
        });
        assert_eq!(receive.try_iter().count(), 3);
    }

    #[test]
    fn a_request_never_answered_gives_up_and_leaves_the_process_running() {
        let mut cli = fake("echo");
        cli.reply_wait = Duration::from_millis(300);
        let error = cli.request("hang", json!({})).unwrap_err();
        assert_eq!(error.kind, "failed");
        assert!(
            error.message.contains("did not answer hang"),
            "{}",
            error.message
        );
        let first = locked(&cli.current).connection.clone().unwrap();
        assert!(
            locked(&first.shared.waiting).senders.is_empty(),
            "nothing left waiting"
        );
        assert_eq!(
            cli.request("echo", json!(1)).unwrap()["args"],
            json!(1),
            "the same process answers the next request"
        );
        let used = locked(&cli.current).connection.clone().unwrap();
        assert!(
            Arc::ptr_eq(&first, &used),
            "the process was not started again"
        );
        // A scan is bounded by its folders, not by the wait: it is answered however long it takes.
        assert_eq!(
            cli.request("scan_folder", json!({"dir": "x"})).unwrap(),
            json!("scanned")
        );
        // So are a plugin check and sync: each step they take has its own bound.
        for action in [
            "check",
            "apply",
            "sync_now",
            "open_project",
            "sync_project",
            "plan",
            "scan",
        ] {
            assert_eq!(
                cli.request("plugins", json!({"action": action})).unwrap(),
                json!("synced"),
                "{action}"
            );
        }
        // A read of the plugin list is still bounded.
        let snapshot = cli
            .request("plugins", json!({"action": "snapshot"}))
            .unwrap_err();
        assert!(
            snapshot.message.contains("did not answer plugins snapshot"),
            "{}",
            snapshot.message
        );
    }

    #[test]
    fn a_line_that_is_not_utf8_ends_neither_the_answers_nor_the_error_stream() {
        let cli = fake("echo");
        assert_eq!(cli.request("latin1", json!({})).unwrap(), json!("after"));
        // The error stream is still read: the stand-in can write to it, and say why it ended.
        assert_eq!(cli.request("complain", json!({})).unwrap(), json!("said"));
        let Err(RequestError::Unknown(gone)) = cli.exchange("exit", json!({})) else {
            panic!("the process ended");
        };
        assert!(
            gone.message.contains("caf\u{fffd} au lait"),
            "{}",
            gone.message
        );
        assert!(gone.message.contains("still heard"), "{}", gone.message);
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
        let first = locked(&cli.current)
            .connection
            .clone()
            .expect("started before any request");
        cli.request("echo", json!({})).unwrap();
        let used = locked(&cli.current).connection.clone().unwrap();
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
    fn retry_replaces_the_child_that_never_handshakes() {
        let starts = AtomicU64::new(0);
        let cli = Cli::new(move || {
            let mode = if starts.fetch_add(1, Ordering::Relaxed) == 0 {
                "silent"
            } else {
                "echo"
            };
            Ok(fake_launcher(mode))
        });
        assert!(cli.start(Duration::from_millis(300)).is_err());
        cli.start(START_WAIT).unwrap();
        assert!(cli.request("echo", json!({})).is_ok());
    }

    #[test]
    fn the_replacement_restores_the_latest_scan_before_asking_for_sessions() {
        let cli = fake("echo");
        cli.request("installations", json!({"scan": ["old"]}))
            .unwrap();
        let scan = json!({"scan": ["current"]});
        cli.request("installations", scan.clone()).unwrap();
        assert!(cli.request("exit", json!({})).is_err());
        assert_eq!(cli.request("installed", json!({})).unwrap(), scan);
    }

    #[test]
    fn the_chat_is_asked_of_its_own_command_line() {
        let folder = std::env::temp_dir().join(format!("mukade-ui-chat-{}", std::process::id()));
        let error = Launcher::chat(None, &folder.join("mukade-ui")).unwrap_err();
        assert!(
            error.message.contains(&file_name("mukade-chat")),
            "{}",
            error.message
        );
        assert!(error.message.contains(CHAT_VARIABLE), "{}", error.message);
        // A named program is started with `--serve`: `mukade-chat serve` is the chat service.
        let this = std::env::current_exe().unwrap();
        let launcher = Launcher::chat(Some(this.clone()), Path::new("x")).unwrap();
        assert_eq!(launcher.program, this);
        assert_eq!(launcher.args, vec![OsString::from("--serve")]);
    }

    #[test]
    fn a_missing_command_line_is_refused_clearly() {
        let folder = std::env::temp_dir().join(format!("mukade-ui-alone-{}", std::process::id()));
        let error = Launcher::serve(None, &folder.join("mukade-ui")).unwrap_err();
        assert_eq!(error.kind, "not_found");
        assert!(
            error.message.contains(&executable_name()),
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
