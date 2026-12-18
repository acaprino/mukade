//! `mukade serve`: the window's work as requests and answers, one JSON object a line.
//!
//! The desktop program (`mukade-ui`) links none of Mukade: it starts the `mukade` beside it with
//! `serve` and asks it for everything it shows and does (`docs/usage/automation.md`, "mukade serve"). The
//! process lives as long as the window: it keeps the installations it listed and the session the
//! reader has open, so a large session is read once for its transcript, its turn limits and its
//! raw pages, and each request runs on a thread of its own, so the chat is polled while a hop
//! writes.
//!
//! ```text
//! out  {"schema":"mukade.serve/1","version":"0.0.1"}          once, first
//! in   {"id":1,"op":"transcript","args":{"installation":"codex","id":"…","turns":50}}
//! out  {"id":1,"ok":true,"result":{…}}
//! out  {"id":2,"ok":false,"error":{"kind":"not_found","message":"…","exit_code":2}}
//! ```
//!
//! Answers come in the order the work ends, each with the id of its request. At the end of its
//! input the process finishes the requests it has and exits: a hop or an import that started is
//! written whole even when the window is gone. At most [`MAX_RUNNING`] requests run at once (the
//! next line is read when one ends), and a line longer than [`MAX_LINE`] is refused unread.

#[cfg(feature = "chat")]
mod chat;
pub mod error;
mod inventory;
mod locations;
mod sessions;
mod state;
mod terminal;
#[cfg(windows)]
#[doc(hidden)]
pub use terminal::run_console_child;
#[cfg(test)]
mod testing;

pub mod actions;
pub mod receipt;

use error::{CmdError, CmdResult};
use locations::{InstallationView, ScanNote};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use state::AppState;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, mpsc};

/// The form of the protocol: the first line says it, and a change that breaks a reader changes
/// the number (a new operation or a new key does not).
pub const SCHEMA: &str = "mukade.serve/1";

/// Every operation `serve` answers, in the order `docs/usage/automation.md` describes them.
pub const OPERATIONS: [&str; 25] = [
    "installations",
    "sessions",
    "transcript",
    "ask_session",
    "session_stamp",
    "raw",
    "hop_options",
    "hop",
    "export",
    "import",
    "resume",
    "work",
    "handoff_options",
    "handoff",
    "plugins",
    "harness_inventory",
    "system_roots",
    "scan_folder",
    "chat_status",
    "chat_rooms",
    "chat_members",
    "chat_ledger",
    "chat_write",
    "chat_start",
    "chat_stop",
];

/// `chat_launch` is listed separately because it starts a terminal.
pub const CHAT_LAUNCH: &str = "chat_launch";

/// The longest request line `serve` reads: a longer one is skipped to its end and refused, so one
/// line cannot take the process's memory. The window's longest is a chat message.
pub const MAX_LINE: usize = 16 * 1024 * 1024;

/// The requests that run at once; the next line is read when one of them ends.
pub const MAX_RUNNING: usize = 32;

/// The operations that write a session: one of them that stops part way may have written it.
const WRITES: [&str; 2] = ["hop", "import"];

/// The first line `serve` prints.
pub fn hello() -> Value {
    json!({ "schema": SCHEMA, "version": env!("CARGO_PKG_VERSION") })
}

/// Serve the requests on standard input until it ends, the answers on standard output. Once the
/// output is found closed nobody can read an answer: a request read after that is not started,
/// and `serve` ends quietly ([`crate::output`]).
pub fn run() -> anyhow::Result<()> {
    let state = AppState::new(crate::roots::StoreRoots::standard());
    let output = Arc::new(ResponseOutput::default());
    if !output.emit(&hello()) {
        return output.result();
    }
    let (events, incoming) = mpsc::sync_channel(1);
    let input = events.clone();
    // Let failed replies stop the dispatcher even when stdin is open and idle. This reader
    // belongs to the serve process and can stay blocked until the process exits.
    std::thread::Builder::new().spawn(move || {
        let mut stdin = io::stdin().lock();
        loop {
            let event = match read_line(&mut stdin, MAX_LINE) {
                Ok(Some(line)) => ServeEvent::Record(Ok(line)),
                Ok(None) => break,
                Err(error) => ServeEvent::Record(Err(error)),
            };
            let failed = matches!(event, ServeEvent::Record(Err(_)));
            if input.send(event).is_err() || failed {
                return;
            }
        }
        let _ = input.send(ServeEvent::EndOfInput);
    })?;
    let running = Arc::new(Running::default());
    let mut workers = Vec::new();
    let result = loop {
        let bytes = match incoming.recv() {
            Ok(ServeEvent::Record(Ok(Line::Read(bytes)))) if !crate::output::closed() => bytes,
            Ok(ServeEvent::Record(Ok(Line::TooLong))) if !crate::output::closed() => {
                let refused = invalid_request(None, format!("longer than {MAX_LINE} bytes"));
                if !output.emit(&refused) {
                    break Ok(());
                }
                continue;
            }
            Ok(ServeEvent::Record(Err(error))) => break Err(error),
            Ok(ServeEvent::Record(Ok(_)) | ServeEvent::EndOfInput | ServeEvent::OutputFailed)
            | Err(_) => break Ok(()),
        };
        let line = match String::from_utf8(bytes) {
            Ok(line) => line,
            Err(error) => {
                if !output.emit(&invalid_request(None, error.utf8_error())) {
                    break Ok(());
                }
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let state = state.clone();
        let output = output.clone();
        let events = events.clone();
        let slot = running.take(MAX_RUNNING);
        let worker = std::thread::Builder::new().spawn(move || {
            let answered = output.emit(&answer(&state, &line));
            // Free the place first: the dispatcher may be waiting for it, not reading events.
            drop(slot);
            if !answered {
                let _ = events.send(ServeEvent::OutputFailed);
            }
        });
        match worker {
            Ok(worker) => workers.push(worker),
            Err(error) => break Err(error),
        }
        workers.retain(|worker| !worker.is_finished());
    };
    // Release senders before joining: a reply may have failed while the queue was full.
    drop(incoming);
    // The window is gone or done: what it asked for is finished before the process ends.
    for worker in workers {
        let _ = worker.join();
    }
    result?;
    output.result()
}

enum ServeEvent {
    Record(io::Result<Line>),
    EndOfInput,
    OutputFailed,
}

/// One line of input, without its newline, or the mark of one too long to keep.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Read(Vec<u8>),
    TooLong,
}

/// The next line of `input`, at most `max` bytes of it kept: a longer one is read to its end and
/// dropped. `None` at the end of the input; a last line without a newline is still a line.
fn read_line(input: &mut impl BufRead, max: usize) -> io::Result<Option<Line>> {
    let mut line = Some(Vec::new());
    let mut started = false;
    loop {
        let buffer = match input.fill_buf() {
            Ok(buffer) => buffer,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let end = buffer.iter().position(|byte| *byte == b'\n');
        if buffer.is_empty() || end.is_some() {
            let part = &buffer[..end.unwrap_or(0)];
            line = line.filter(|line| line.len() + part.len() <= max);
            if let Some(line) = &mut line {
                line.extend_from_slice(part);
            }
            let used = part.len() + usize::from(end.is_some());
            input.consume(used);
            if end.is_none() && !started {
                return Ok(None);
            }
            return Ok(Some(line.map_or(Line::TooLong, Line::Read)));
        }
        started = true;
        line = line.filter(|line| line.len() + buffer.len() <= max);
        if let Some(line) = &mut line {
            line.extend_from_slice(buffer);
        }
        let used = buffer.len();
        input.consume(used);
    }
}

/// How many requests run now: a slot is taken before a request starts and given back when its
/// worker ends, so a burst of lines waits instead of starting a thread each.
#[derive(Default)]
struct Running {
    count: Mutex<usize>,
    freed: Condvar,
}

/// A request's place among the [`MAX_RUNNING`]; dropping it frees the place.
struct Slot(Arc<Running>);

impl Running {
    /// Waits until fewer than `max` run, then takes a place.
    fn take(self: &Arc<Self>, max: usize) -> Slot {
        let mut count = self.count.lock().unwrap_or_else(|err| err.into_inner());
        while *count >= max {
            count = self
                .freed
                .wait(count)
                .unwrap_or_else(|err| err.into_inner());
        }
        *count += 1;
        Slot(self.clone())
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut count = self.0.count.lock().unwrap_or_else(|err| err.into_inner());
        *count -= 1;
        self.0.freed.notify_one();
    }
}

#[derive(Default)]
struct ResponseOutput {
    failure: Mutex<Option<io::Error>>,
}

impl ResponseOutput {
    /// The lock serializes complete reply lines and preserves the first write error.
    fn emit(&self, value: &Value) -> bool {
        let mut failure = self.failure.lock().unwrap_or_else(|err| err.into_inner());
        if failure.is_none() {
            let mut out = crate::output::Stdout;
            *failure = serde_json::to_writer(&mut out, value)
                .map_err(io::Error::from)
                .and_then(|()| out.write_all(b"\n"))
                .and_then(|()| out.flush())
                .err();
        }
        failure.is_none()
    }

    fn result(&self) -> anyhow::Result<()> {
        match self
            .failure
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
        {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }
}

#[derive(Deserialize)]
struct Request {
    id: u64,
    op: String,
    #[serde(default)]
    args: Option<Value>,
}

/// The refusal of a line that is not a request, with the id it carried when that is a number
/// (so the caller waiting on it gets its answer), else the id `null`.
fn invalid_request(id: Option<u64>, error: impl std::fmt::Display) -> Value {
    let error = CmdError::refused(format!(
        "not a request ({error}): {{\"id\": <number>, \"op\": <name>, \"args\": {{…}}}}"
    ));
    json!({ "id": id, "ok": false, "error": error })
}

/// What a request that stopped part way answers. A write may have landed before it stopped, so
/// its outcome is unknown and the person checks the destination before writing again.
fn stopped(op: &str) -> CmdError {
    if WRITES.contains(&op) {
        CmdError::outcome_unknown(format!(
            "{op} stopped unexpectedly: the session may already be written; check the destination \
             before writing it again"
        ))
    } else {
        CmdError::failed(format!("{op} stopped unexpectedly"))
    }
}

/// The answer to one request line. A line that is not a request is answered with its id when it
/// has a numeric one, else with the id `null`.
pub fn answer(state: &AppState, line: &str) -> Value {
    let request: Request = match serde_json::from_str(line) {
        Ok(request) => request,
        Err(error) => {
            let id = serde_json::from_str::<Value>(line)
                .ok()
                .and_then(|value| value.get("id").and_then(Value::as_u64));
            return invalid_request(id, error);
        }
    };
    let args = request.args.unwrap_or_else(|| json!({}));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        handle(state, &request.op, args)
    }))
    .unwrap_or_else(|_| Err(stopped(&request.op)));
    match outcome {
        Ok(result) => json!({ "id": request.id, "ok": true, "result": result }),
        Err(error) => json!({ "id": request.id, "ok": false, "error": error }),
    }
}

/// The arguments of `op`, refused with what is wrong with them.
fn parse<T: DeserializeOwned>(op: &str, args: Value) -> CmdResult<T> {
    serde_json::from_value(args).map_err(|error| CmdError::refused(format!("{op}: {error}")))
}

fn value<T: Serialize>(result: T) -> CmdResult<Value> {
    serde_json::to_value(result).map_err(|error| CmdError::failed(error.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Installation {
    installation: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct One {
    installation: String,
    id: String,
}

/// The arguments of an operation that takes none: `{}`, or none at all.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

/// Run one operation.
pub fn handle(state: &AppState, op: &str, args: Value) -> CmdResult<Value> {
    match op {
        "installations" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                #[serde(default)]
                scan: Vec<String>,
            }
            let args: Args = parse(op, args)?;
            value(installations_for(state, &args.scan))
        }
        "sessions" => {
            let args: Installation = parse(op, args)?;
            value(sessions(state, &args.installation)?)
        }
        "transcript" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                installation: String,
                id: String,
                turns: usize,
                #[serde(default)]
                fresh: Option<bool>,
            }
            let args: Args = parse(op, args)?;
            value(transcript(
                state,
                &args.installation,
                &args.id,
                args.turns,
                args.fresh.unwrap_or(false),
            )?)
        }
        "ask_session" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                harness: crate::model::HarnessId,
                prompt: String,
            }
            let Args { harness, prompt } = parse(op, args)?;
            if !inventory::can_ask_session(harness) {
                return Err(CmdError::refused(
                    "Ask needs a harness with ephemeral runs and full tool exclusion",
                ));
            }
            if prompt.trim().is_empty() || prompt.len() > 96 * 1024 {
                return Err(CmdError::refused(
                    "Ask needs a nonempty prompt of at most 96 KiB",
                ));
            }
            // Only the reviewed text goes to the installed harness. No continuation, arbitrary
            // executable, folder, extra arguments, or access to the reader's other entries.
            let options = crate::ask::AskOpts {
                no_tools: true,
                ephemeral: true,
                timeout: std::time::Duration::from_secs(180),
                ..Default::default()
            };
            let answer = crate::ask::ask(harness, &prompt, state.standard(), &options)
                .map_err(|error| CmdError::failed(error.to_string()))?;
            Ok(json!({
                "text": answer.text,
                "model": answer.reported_model,
                "duration_ms": answer.duration_ms,
                "leftover": answer.leftover,
            }))
        }
        "session_stamp" => {
            let args: One = parse(op, args)?;
            let path = state.listed_session(&args.installation, &args.id)?.path;
            value(stamp_of(Path::new(&path)))
        }
        "raw" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                installation: String,
                id: String,
                offset: usize,
                limit: usize,
            }
            let args: Args = parse(op, args)?;
            value(raw(
                state,
                &args.installation,
                &args.id,
                args.offset,
                args.limit,
            )?)
        }
        "hop_options" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                source: String,
                id: String,
            }
            let args: Args = parse(op, args)?;
            value(actions::hop_options(state, &args.source, &args.id)?)
        }
        "hop" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                args: actions::HopArgs,
            }
            let args: Args = parse(op, args)?;
            value(actions::hop(state, &args.args)?)
        }
        "export" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                installation: String,
                id: String,
                #[serde(default)]
                to: Option<String>,
            }
            let args: Args = parse(op, args)?;
            value(actions::export(
                state,
                &args.installation,
                &args.id,
                args.to.as_deref(),
            )?)
        }
        "import" => {
            let args: actions::ImportArgs = parse(op, args)?;
            value(actions::import(state, &args)?)
        }
        "resume" => {
            let args: One = parse(op, args)?;
            value(actions::resume(state, &args.installation, &args.id)?)
        }
        "work" => {
            let args: One = parse(op, args)?;
            value(actions::work(state, &args.installation, &args.id)?)
        }
        "handoff_options" => {
            let args: One = parse(op, args)?;
            value(actions::handoff_options(
                state,
                &args.installation,
                &args.id,
            )?)
        }
        "handoff" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                installation: String,
                id: String,
                dest: String,
                note: String,
            }
            let args: Args = parse(op, args)?;
            value(actions::handoff(
                state,
                &args.installation,
                &args.id,
                &args.dest,
                &args.note,
            )?)
        }
        "plugins" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                action: String,
                payload: Value,
            }
            let Args { action, payload } = parse(op, args)?;
            #[cfg(feature = "plugins")]
            return Ok(crate::plugins::request(&action, payload)?);
            #[cfg(not(feature = "plugins"))]
            {
                let _ = (action, payload);
                Err(CmdError::refused("This build does not include plugin sync"))
            }
        }
        "harness_inventory" => {
            parse::<Nothing>(op, args)?;
            value(inventory::inventory(state.standard()))
        }
        "system_roots" => {
            parse::<Nothing>(op, args)?;
            value(
                inventory::system_roots()
                    .iter()
                    .map(|root| root.display().to_string())
                    .collect::<Vec<_>>(),
            )
        }
        "scan_folder" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                dir: String,
            }
            let args: Args = parse(op, args)?;
            value(scan_folder(args.dir))
        }
        _ => chat_op(op, args),
    }
}

/// The chat view's operations, through the running chat service.
#[cfg(feature = "chat")]
fn chat_op(op: &str, args: Value) -> CmdResult<Value> {
    use serde_json::Map;
    match op {
        "chat_status" => {
            parse::<Nothing>(op, args)?;
            value(block(chat::status())?)
        }
        "chat_rooms" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                #[serde(default)]
                cursor: Option<String>,
            }
            let args: Args = parse(op, args)?;
            block(chat::call(
                "rooms",
                chat::page_args(json!({}), &[("cursor", args.cursor)]),
            ))?
        }
        "chat_members" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                room_id: String,
            }
            let args: Args = parse(op, args)?;
            block(chat::call(
                "members",
                chat::page_args(json!({ "room_id": args.room_id }), &[]),
            ))?
        }
        "chat_ledger" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                room_id: String,
                #[serde(default)]
                cursor: Option<String>,
                #[serde(default)]
                since: Option<String>,
                #[serde(default)]
                text: Option<String>,
            }
            let args: Args = parse(op, args)?;
            block(chat::call(
                "ledger",
                chat::page_args(
                    json!({ "room_id": args.room_id }),
                    &[
                        ("cursor", args.cursor),
                        ("since", args.since),
                        ("text", args.text),
                    ],
                ),
            ))?
        }
        "chat_write" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                operation: String,
                #[serde(default)]
                args: Option<Value>,
            }
            let args: Args = parse(op, args)?;
            let payload = args.args.unwrap_or_else(|| Value::Object(Map::new()));
            block(chat::write(&args.operation, payload))?
        }
        "chat_start" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                /// `0`: a free port, for a service whose port another program took.
                #[serde(default)]
                port: Option<u16>,
            }
            let args: Args = parse(op, args)?;
            block(chat::start(args.port))?
        }
        "chat_stop" => {
            parse::<Nothing>(op, args)?;
            block(chat::stop())?
        }
        CHAT_LAUNCH => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Args {
                harness: String,
                room: String,
                role: String,
                listen: u64,
                #[serde(default)]
                cwd: Option<String>,
            }
            let args: Args = parse(op, args)?;
            value(chat::launch(
                &args.harness,
                &args.room,
                &args.role,
                args.listen,
                args.cwd.as_deref(),
            )?)
        }
        other => Err(unknown(other)),
    }
}

#[cfg(not(feature = "chat"))]
fn chat_op(op: &str, _args: Value) -> CmdResult<Value> {
    if op.starts_with("chat_") {
        return Err(CmdError::refused(
            "this mukade was built without the chat service",
        ));
    }
    Err(unknown(op))
}

fn unknown(op: &str) -> CmdError {
    CmdError::refused(format!(
        "unknown operation {op} ({}, {CHAT_LAUNCH})",
        OPERATIONS.join(", ")
    ))
}

/// Run `future` on the chat client's runtime, from the request's own thread.
#[cfg(feature = "chat")]
fn block<T>(future: impl std::future::Future<Output = T>) -> CmdResult<T> {
    Ok(runtime()?.block_on(future))
}

/// The runtime the chat client runs on, made at the first chat request.
#[cfg(feature = "chat")]
fn runtime() -> CmdResult<&'static tokio::runtime::Runtime> {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    let made = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|error| CmdError::failed(format!("the chat client could not start: {error}")))?;
    Ok(RUNTIME.get_or_init(|| made))
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallationList {
    pub installations: Vec<InstallationView>,
    pub scans: Vec<ScanNote>,
}

/// The standard store of each harness, then every installation the folders in `scan` hold, each
/// listed once (its count, or why its store could not be read). One listing at a time: a reload
/// during a scan waits for it instead of interleaving.
pub fn installations_for(state: &AppState, scan: &[String]) -> InstallationList {
    let _one_at_a_time = state.begin_inventory();
    let mut found = locations::standard_locations(state.standard());
    let folders: Vec<PathBuf> = scan.iter().map(PathBuf::from).collect();
    let scans = locations::scan_folders(&mut found, &folders, state.standard());
    let installations = found
        .iter()
        .map(|location| {
            let mut view = InstallationView::from(location);
            match sessions::list_info(location) {
                Ok(listed) => {
                    view.count = listed.len();
                    state.set_listed(&location.key(), listed);
                }
                Err(error) => {
                    view.error = Some(error.message);
                    state.set_listed(&location.key(), Vec::new());
                }
            }
            view
        })
        .collect();
    state.set_locations(found);
    state.invalidate_transcript();
    InstallationList {
        installations,
        scans,
    }
}

/// The sessions `installations` listed for one installation, else the store's (and kept for the
/// actions).
fn sessions(state: &AppState, installation: &str) -> CmdResult<Vec<sessions::SessionRow>> {
    let location = state.location(installation)?;
    let listed = match state.listed(installation) {
        Some(listed) => listed,
        None => {
            let listed = sessions::list_info(&location)?;
            state.set_listed(installation, listed.clone());
            listed
        }
    };
    Ok(listed.into_iter().map(sessions::SessionRow::from).collect())
}

/// The open session, read when it is not the one kept (or when `fresh` asks for the file again).
fn open(
    state: &AppState,
    installation: &str,
    id: &str,
    fresh: bool,
) -> CmdResult<Arc<crate::model::Session>> {
    let generation = state.cache_generation();
    let location = state.location(installation)?;
    let cached = if fresh {
        None
    } else {
        state.cached_session(installation, id)
    };
    match cached {
        Some(session) => Ok(session),
        None => {
            Ok(state.cache_session(installation, id, generation, sessions::read(&location, id)?))
        }
    }
}

/// A change of turn limit draws the open session again without reading it again; a live session
/// that changed on disk (`fresh`) is read again.
fn transcript(
    state: &AppState,
    installation: &str,
    id: &str,
    turns: usize,
    fresh: bool,
) -> CmdResult<sessions::TranscriptView> {
    let session = open(state, installation, id, fresh)?;
    Ok(sessions::transcript(&session, turns))
}

fn raw(
    state: &AppState,
    installation: &str,
    id: &str,
    offset: usize,
    limit: usize,
) -> CmdResult<sessions::RawPage> {
    let session = open(state, installation, id, false)?;
    Ok(sessions::raw_page(&session, offset, limit.clamp(1, 200)))
}

/// `size:modified-ms` of a file, or none when it cannot be looked at: a live session open in the
/// reader is read again only when this changes.
pub fn stamp_of(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some(format!("{}:{modified}", meta.len()))
}

/// One folder of a system scan: what `crate::detect` found there, without listing sessions.
#[derive(Debug, Clone, Serialize)]
pub struct FolderScan {
    pub dir: String,
    pub found: Vec<Found>,
    pub visited: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub harness: &'static str,
    pub store: String,
    /// Portable folder root (`vago-portable.json` or legacy Mukade sandbox) to keep in `scan` so
    /// even empty portable copies stay discoverable on reload; omitted for plain stores.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
}

fn scan_folder(dir: String) -> FolderScan {
    let root = Path::new(&dir);
    let scan = crate::detect::scan_installations(root, crate::detect::DEFAULT_SCAN_DEPTH);
    FolderScan {
        found: scan
            .installations
            .iter()
            .filter(|found| !inventory::in_checkout(&found.store, root))
            .map(|found| Found {
                harness: found.harness.as_str(),
                store: found.store.display().to_string(),
                folder: found.root.as_ref().map(|root| root.display().to_string()),
                engine: found.exe.as_ref().map(|exe| exe.display().to_string()),
            })
            .collect(),
        visited: scan.visited,
        truncated: scan.truncated,
        dir,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::HarnessId;
    use crate::scratch::Scratch;
    use crate::serve::testing::{CLAUDE_FIXTURE, claude_store};

    #[test]
    fn a_stamp_changes_when_the_file_does() {
        let scratch = Scratch::new("stamp");
        let file = scratch.join("session.jsonl");
        std::fs::write(&file, "a").unwrap();
        let before = stamp_of(&file).unwrap();
        std::fs::write(&file, "ab").unwrap();
        assert_ne!(stamp_of(&file).unwrap(), before);
        assert_eq!(stamp_of(&scratch.join("none")), None);
    }

    #[test]
    fn the_installation_list_is_the_standard_stores_and_what_a_scan_adds() {
        let scratch = Scratch::new("installations");
        let state = AppState::new(claude_store(&scratch));
        let none = installations_for(&state, &[]);
        assert_eq!(none.installations.len(), HarnessId::ALL.len());
        assert!(none.installations.iter().all(|i| !i.scanned));
        assert!(none.scans.is_empty());
        // An empty folder holds no installation: one note, nothing added.
        let empty = scratch.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let scanned = installations_for(&state, &[empty.display().to_string()]);
        assert_eq!(scanned.installations.len(), none.installations.len());
        assert_eq!(scanned.scans.len(), 1);
        assert_eq!(scanned.scans[0].added, 0);
        assert!(!scanned.scans[0].stopped_early);
        // The state now answers by key, and knows what each store listed.
        assert!(state.location("claude_code").is_ok());
        let claude = none
            .installations
            .iter()
            .find(|i| i.key == "claude_code")
            .unwrap();
        assert_eq!(claude.count, 1);
        assert!(claude.error.is_none());
        assert!(state.listed_session("claude_code", CLAUDE_FIXTURE).is_ok());
    }

    #[test]
    fn a_scan_adds_only_installations_the_state_can_resolve_by_key() {
        let scratch = Scratch::new("scan-pi");
        let app = scratch.join("PortablePi");
        let sessions = app.join("agent").join("sessions").join("proj");
        std::fs::create_dir_all(&sessions).unwrap();
        let fixture = crate::serve::testing::fixtures()
            .join("pi/source")
            .read_dir()
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        std::fs::copy(fixture, sessions.join("one.jsonl")).unwrap();
        let state = AppState::new(claude_store(&scratch));
        let listed = installations_for(&state, &[app.display().to_string()]);
        let added = listed.scans[0].added;
        // What counts as a Pi store is the detector's call; the test only holds that whatever it
        // found became a keyed, scanned installation the state can resolve.
        let scanned: Vec<&InstallationView> =
            listed.installations.iter().filter(|i| i.scanned).collect();
        assert_eq!(scanned.len(), added);
        for installation in scanned {
            assert!(state.location(&installation.key).is_ok());
            assert!(installation.store.is_some());
        }
    }

    #[test]
    fn the_transcript_and_raw_pages_share_the_session_the_reader_opened() {
        let scratch = Scratch::new("read-cache");
        let state = AppState::new(claude_store(&scratch));
        installations_for(&state, &[]);
        let view = transcript(&state, "claude_code", CLAUDE_FIXTURE, 0, false).unwrap();
        assert!(view.total_turns > 0);
        let kept = state.cached_session("claude_code", CLAUDE_FIXTURE).unwrap();
        let page = raw(&state, "claude_code", CLAUDE_FIXTURE, 0, 5).unwrap();
        assert!(page.total >= page.items.len());
        let again = state.cached_session("claude_code", CLAUDE_FIXTURE).unwrap();
        assert!(
            Arc::ptr_eq(&kept, &again),
            "the raw page read the session again"
        );
        transcript(&state, "claude_code", CLAUDE_FIXTURE, 1, true).unwrap();
        let fresh = state.cached_session("claude_code", CLAUDE_FIXTURE).unwrap();
        assert!(!Arc::ptr_eq(&kept, &fresh), "fresh reads the file again");
    }

    #[test]
    fn a_request_is_answered_with_its_id_and_a_bad_one_with_a_refusal() {
        let scratch = Scratch::new("answer");
        let state = AppState::new(claude_store(&scratch));
        let listed = answer(
            &state,
            r#"{"id":7,"op":"installations","args":{"scan":[]}}"#,
        );
        assert_eq!(
            (listed["id"].as_u64(), listed["ok"].as_bool()),
            (Some(7), Some(true))
        );
        assert!(listed["result"]["installations"].is_array());
        let unknown = answer(&state, r#"{"id":8,"op":"fly"}"#);
        assert_eq!(unknown["id"], 8);
        assert_eq!(unknown["error"]["kind"], "refused");
        assert!(
            unknown["error"]["message"]
                .as_str()
                .unwrap()
                .contains("installations")
        );
        let missing = answer(&state, r#"{"id":9,"op":"sessions","args":{}}"#);
        assert_eq!(missing["error"]["kind"], "refused");
        assert!(
            missing["error"]["message"]
                .as_str()
                .unwrap()
                .contains("installation"),
            "{missing}"
        );
        let garbage = answer(&state, "not json");
        assert_eq!(
            (garbage["id"].clone(), garbage["ok"].clone()),
            (Value::Null, json!(false))
        );
        // A line with a numeric id that is not a request is refused under that id, so the
        // caller waiting on it is answered; any other id cannot be matched and stays null.
        let no_op = answer(&state, r#"{"id":11,"args":{}}"#);
        assert_eq!(
            (no_op["id"].as_u64(), no_op["error"]["kind"].as_str()),
            (Some(11), Some("refused"))
        );
        let text_id = answer(&state, r#"{"id":"12","op":"installations"}"#);
        assert_eq!(text_id["id"], Value::Null);
        let gone = answer(
            &state,
            r#"{"id":10,"op":"sessions","args":{"installation":"nope"}}"#,
        );
        assert_eq!(gone["error"]["kind"], "not_found");
        assert_eq!(gone["error"]["exit_code"], 2);
    }

    #[test]
    fn a_write_that_stops_part_way_has_an_unknown_outcome_and_a_read_has_failed() {
        for op in WRITES {
            let error = stopped(op);
            assert_eq!(error.kind, "outcome_unknown", "{op}");
            assert!(error.message.contains("check the destination"), "{op}");
        }
        assert_eq!(stopped("transcript").kind, "failed");
        assert!(OPERATIONS.contains(&"hop") && OPERATIONS.contains(&"import"));
    }

    #[test]
    fn a_line_is_read_whole_up_to_its_limit_and_a_longer_one_is_dropped() {
        let mut input = io::Cursor::new(b"short\nmuch too long\n\nlast".to_vec());
        let mut lines = Vec::new();
        while let Some(line) = read_line(&mut input, 8).unwrap() {
            lines.push(line);
        }
        assert_eq!(
            lines,
            [
                Line::Read(b"short".to_vec()),
                Line::TooLong,
                Line::Read(Vec::new()),
                Line::Read(b"last".to_vec()),
            ]
        );
        // A line longer than the reader's buffer is dropped across refills, and the next is read.
        let long = format!("{}\nnext\n", "x".repeat(20));
        let mut small = io::BufReader::with_capacity(4, long.as_bytes());
        assert_eq!(read_line(&mut small, 8).unwrap(), Some(Line::TooLong));
        assert_eq!(
            read_line(&mut small, 8).unwrap(),
            Some(Line::Read(b"next".to_vec()))
        );
        assert_eq!(read_line(&mut small, 8).unwrap(), None);
    }

    #[test]
    fn no_more_requests_run_at_once_than_the_limit() {
        let running = Arc::new(Running::default());
        let first = running.take(2);
        let second = running.take(2);
        let (taken, waiting) = mpsc::channel();
        let third = {
            let running = running.clone();
            std::thread::spawn(move || {
                let slot = running.take(2);
                taken.send(()).unwrap();
                slot
            })
        };
        assert!(
            waiting
                .recv_timeout(std::time::Duration::from_millis(100))
                .is_err(),
            "a third request started while two ran"
        );
        drop(first);
        waiting
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the third starts when one ends");
        drop((second, third.join().unwrap()));
        assert_eq!(*running.count.lock().unwrap(), 0);
    }

    #[test]
    fn every_operation_is_dispatched() {
        let state = AppState::new(crate::roots::StoreRoots::default());
        for op in OPERATIONS.into_iter().chain([CHAT_LAUNCH]) {
            // An argument no operation takes: each one refuses it before doing anything, and
            // none is unknown.
            let error = handle(&state, op, json!({"__": 1})).unwrap_err();
            assert_eq!(error.kind, "refused", "{op}");
            if !cfg!(feature = "chat") && op.starts_with("chat_") {
                assert!(
                    error.message.contains("built without the chat service"),
                    "{op}: {}",
                    error.message
                );
                continue;
            }
            assert!(
                error.message.starts_with(&format!("{op}: ")),
                "{op}: {}",
                error.message
            );
        }
    }

    #[test]
    fn scan_folder_returns_portable_root_so_empty_portable_survives_reload() {
        let scratch = Scratch::new("scan-empty-portable");
        let root = scratch.join("portables");
        let box_dir = root.join("claude-fresh");
        std::fs::create_dir_all(box_dir.join("home")).unwrap();
        let launcher = box_dir.join(if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        });
        std::fs::write(&launcher, b"launcher").unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env"],
            "harness": "claude_code",
            "name": "claude-fresh",
            "home": "home",
            "program": { "source": "npm", "current": "2.1.340" },
            "env": { "CLAUDE_CONFIG_DIR": { "home": "." } }
        });
        std::fs::write(
            box_dir.join(vago_core::marker::MARKER_FILE),
            marker.to_string(),
        )
        .unwrap();

        let scanned = scan_folder(root.display().to_string());
        assert_eq!(scanned.found.len(), 1);
        let kept_folder = scanned.found[0]
            .folder
            .clone()
            .expect("portable copy exposes its folder root for scan persistence");
        let state = AppState::new(claude_store(&scratch));
        let listed = installations_for(&state, &[kept_folder]);
        assert_eq!(listed.scans[0].added, 1);
        assert!(
            listed
                .installations
                .iter()
                .any(|item| item.scanned && item.harness == "claude_code")
        );
    }
}
