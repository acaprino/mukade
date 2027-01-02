//! The chat view's reads and writes, through the running chat service only. Never `Bus::open`: it
//! creates and migrates the store, and the service owns that file. The window writes as the
//! room's host (`docs/usage/chat.md`, The host): a room's administration, and its own member's joining,
//! leaving and messages. It starts and stops the service, and launches an agent in a terminal,
//! with this command line, as `mukade chat` does.

use crate::chat::client::{ChatClient, ClientConfig};
use crate::chat::lifecycle::{self, Paths};
use crate::serve::error::{CmdError, CmdResult};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Each call to the service, connection included, gives up after this.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The most rows one page asks for: the service's own limit.
const PAGE: u64 = 500;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ChatStatus {
    /// `running`, `stopped`, `unreachable`.
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

async fn timed<T>(future: impl Future<Output = T>) -> CmdResult<T> {
    tokio::time::timeout(TIMEOUT, future)
        .await
        .map_err(|_| CmdError::unreachable("the chat service did not answer in 5 s"))
}

fn paths() -> CmdResult<Paths> {
    Paths::from_env().map_err(|error| CmdError::unreachable(error.to_string()))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| CmdError::failed(error.to_string()))?
}

type CachedSlot = tokio::sync::Mutex<Option<(ClientConfig, Arc<ChatClient>)>>;

static READ_CLIENT: OnceLock<CachedSlot> = OnceLock::new();
static WRITE_CLIENT: OnceLock<CachedSlot> = OnceLock::new();

fn read_slot() -> &'static CachedSlot {
    READ_CLIENT.get_or_init(|| tokio::sync::Mutex::new(None))
}

fn write_slot() -> &'static CachedSlot {
    WRITE_CLIENT.get_or_init(|| tokio::sync::Mutex::new(None))
}

fn same_config(a: &ClientConfig, b: &ClientConfig) -> bool {
    a.endpoint == b.endpoint
        && a.token == b.token
        && a.service_id == b.service_id
        && a.instance_id == b.instance_id
}

async fn retire_client(client: Arc<ChatClient>) {
    if let Ok(owned) = Arc::try_unwrap(client) {
        owned.close().await;
    }
}

async fn clear_cached_clients() {
    let old_read = read_slot().lock().await.take();
    let old_write = write_slot().lock().await.take();
    if let Some((_, client)) = old_read {
        retire_client(client).await;
    }
    if let Some((_, client)) = old_write {
        retire_client(client).await;
    }
}

async fn get_or_connect(
    slot: &'static CachedSlot,
    config: &ClientConfig,
) -> CmdResult<Arc<ChatClient>> {
    let mut guard = slot.lock().await;
    if let Some((saved, client)) = guard.as_ref()
        && same_config(saved, config)
    {
        return Ok(Arc::clone(client));
    }
    let previous = guard.take();
    let fresh = Arc::new(
        timed(ChatClient::connect(config))
            .await?
            .map_err(|error| CmdError::unreachable(error.to_string()))?,
    );
    *guard = Some((config.clone(), Arc::clone(&fresh)));
    drop(guard);
    if let Some((_, old)) = previous {
        retire_client(old).await;
    }
    Ok(fresh)
}

async fn evict_if_same(slot: &'static CachedSlot, failed: &Arc<ChatClient>) {
    let evicted = {
        let mut guard = slot.lock().await;
        if guard
            .as_ref()
            .is_some_and(|(_, current)| Arc::ptr_eq(current, failed))
        {
            guard.take().map(|(_, client)| client)
        } else {
            None
        }
    };
    if let Some(old) = evicted {
        retire_client(old).await;
    }
}

fn is_connection_error(code: &str) -> bool {
    matches!(
        code,
        "transport_failure" | "protocol_failure" | "service_mismatch" | "server_stopping"
    )
}

/// What the service's status says, as the status bar shows it.
pub fn status_from(value: &Value) -> ChatStatus {
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    ChatStatus {
        state: text("status").unwrap_or_else(|| "unreachable".to_string()),
        endpoint: text("endpoint"),
        data_dir: value
            .get("data_dir")
            .and_then(Value::as_str)
            .map(str::to_string),
        // A service of another version than this program says so.
        message: text("message"),
    }
}

pub async fn status() -> ChatStatus {
    let unreachable = |message: String| ChatStatus {
        state: "unreachable".to_string(),
        endpoint: None,
        data_dir: None,
        message: Some(message),
    };
    let paths = match blocking(paths).await {
        Ok(paths) => paths,
        Err(error) => return unreachable(error.message),
    };
    match timed(lifecycle::status(&paths)).await {
        Ok(Ok(value)) => status_from(&value),
        Ok(Err(error)) => unreachable(error.to_string()),
        Err(error) => unreachable(error.message),
    }
}

/// One read-only call (`rooms`, `members`, `ledger`) reusing the pinned MCP session.
pub async fn call(operation: &str, args: Value) -> CmdResult<Value> {
    let (bus_dir, config) = blocking(|| {
        let paths = paths()?;
        let config = lifecycle::client_config(&paths)
            .map_err(|error| CmdError::unreachable(error.to_string()))?;
        Ok((paths.bus_dir, config))
    })
    .await?;
    let mut reply = request_cached(read_slot(), &config, operation, args, true).await?;
    if operation == "members" {
        reply = blocking(move || {
            crate::chat::presence::annotate(&bus_dir, &mut reply);
            Ok(reply)
        })
        .await?;
    }
    Ok(reply)
}

/// The service checks the host handle, room and non-host target again for every role change.
pub const WRITES: [&str; 10] = [
    "open", "close", "reopen", "delete", "join", "rejoin", "leave", "send", "set_role", "retire",
];

/// One write reusing the pinned host MCP session: the member the window joins (`host: true`) is
/// the host's, so what it sends reaches the agents as the user's.
pub async fn write(operation: &str, args: Value) -> CmdResult<Value> {
    if !WRITES.contains(&operation) {
        return Err(CmdError::refused(format!(
            "{operation} is not a write the window makes"
        )));
    }
    let config = blocking(|| {
        let paths = paths()?;
        lifecycle::host_client_config(&paths)
            .map_err(|error| CmdError::unreachable(error.to_string()))
    })
    .await?;
    request_cached(write_slot(), &config, operation, args, false).await
}

async fn request_cached(
    slot: &'static CachedSlot,
    config: &ClientConfig,
    operation: &str,
    args: Value,
    retry_once: bool,
) -> CmdResult<Value> {
    let client = get_or_connect(slot, config).await?;
    match timed(client.call(operation, args.clone())).await {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(error)) if is_connection_error(&error.code) => {
            evict_if_same(slot, &client).await;
            if retry_once {
                let fresh = get_or_connect(slot, config).await?;
                return match timed(fresh.call(operation, args)).await {
                    Ok(Ok(reply)) => Ok(reply),
                    Ok(Err(err)) => {
                        if is_connection_error(&err.code) {
                            evict_if_same(slot, &fresh).await;
                        }
                        Err(CmdError::failed(format!("{}: {}", err.code, err.message)))
                    }
                    Err(timeout) => {
                        evict_if_same(slot, &fresh).await;
                        Err(timeout)
                    }
                };
            }
            Err(CmdError::failed(format!(
                "{}: {}",
                error.code, error.message
            )))
        }
        Ok(Err(error)) => Err(CmdError::failed(format!(
            "{}: {}",
            error.code, error.message
        ))),
        Err(timeout) => {
            evict_if_same(slot, &client).await;
            Err(timeout)
        }
    }
}

/// This program: `mukade serve` is the command line, which serves the chat and runs a launched
/// agent.
fn command_line() -> CmdResult<PathBuf> {
    std::env::current_exe().map_err(|error| CmdError::failed(error.to_string()))
}

/// Start the service with this program, as `mukade chat start` does, on `port` when one is given
/// (`0`: a free one, for a service whose port another program took). It blocks while the service
/// comes up: the request's own thread waits for it. A failure says its code, as a write's does.
pub async fn start(port: Option<u16>) -> CmdResult<Value> {
    clear_cached_clients().await;
    let paths = blocking(paths).await?;
    let cli = command_line()?;
    let port = match port {
        Some(0) => Some(free_port()?),
        port => port,
    };
    lifecycle::start_with_executable(&paths, port, &cli)
        .await
        .map_err(|error| CmdError::failed(format!("{}: {}", error.code, error.message)))
}

/// A loopback port no program listens on now.
fn free_port() -> CmdResult<u16> {
    std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| CmdError::failed(format!("no free loopback port: {error}")))
}

/// Stop the service; its rooms and messages stay.
pub async fn stop() -> CmdResult<Value> {
    clear_cached_clients().await;
    let paths = blocking(paths).await?;
    lifecycle::stop(&paths)
        .await
        .map_err(|error| CmdError::failed(error.to_string()))
}

/// The harnesses `mukade chat launch` runs: every one with a chat adapter. Codex runs the launch
/// hooks only once they are trusted, and Hermes joins only through the plugin that trusting it
/// installs (`mukade chat trust <harness>`).
pub const LAUNCHABLE: [&str; 7] = [
    "claude_code",
    "codex",
    "opencode",
    "pi",
    "deepseek_harness",
    "hermes",
    "antigravity",
];
const ROLES: [&str; 4] = ["peer", "lead", "worker", "observer"];
/// The longest a launched agent listens between turns, as the command line allows.
const MAX_LISTEN: u64 = 3600;

/// The command a launch runs: the command line's `chat launch`, which finds or opens the room.
pub fn launch_command(
    cli: &Path,
    harness: &str,
    room: &str,
    role: &str,
    listen: u64,
    wait_for_mention: bool,
) -> CmdResult<Vec<String>> {
    if !LAUNCHABLE.contains(&harness) {
        return Err(CmdError::refused(format!(
            "{harness} cannot be launched into a room"
        )));
    }
    if !ROLES.contains(&role) {
        return Err(CmdError::refused(format!("unknown role {role}")));
    }
    if listen > MAX_LISTEN {
        return Err(CmdError::refused("an agent listens 3600 seconds at most"));
    }
    if room.is_empty() {
        return Err(CmdError::refused("a launch needs a room"));
    }
    Ok(vec![
        cli.display().to_string(),
        "chat".into(),
        "launch".into(),
        harness.into(),
        "--room".into(),
        room.into(),
        "--role".into(),
        role.into(),
        "--listen".into(),
        listen.to_string(),
        if wait_for_mention {
            "--wait-for-mention"
        } else {
            "--start-now"
        }
        .into(),
    ])
}

/// The folder a launch runs in: none given (or an empty one), the terminal's own, on Windows the home
/// folder; one given that is not a folder is refused, so a mistyped one never starts the agent
/// somewhere else.
fn launch_folder(cwd: Option<&str>) -> CmdResult<Option<&Path>> {
    match cwd.filter(|cwd| !cwd.is_empty()).map(Path::new) {
        Some(cwd) if !cwd.is_dir() => Err(CmdError::refused(format!(
            "{} is not a folder",
            cwd.display()
        ))),
        cwd => Ok(cwd),
    }
}

/// Run an agent in a room, in a new terminal in `cwd`; returns the command it runs. The window
/// sees the member created by the launcher at the next poll.
pub fn launch(
    harness: &str,
    room: &str,
    role: &str,
    listen: u64,
    cwd: Option<&str>,
    wait_for_mention: bool,
) -> CmdResult<Vec<String>> {
    let argv = launch_command(
        &command_line()?,
        harness,
        room,
        role,
        listen,
        wait_for_mention,
    )?;
    let cwd = launch_folder(cwd)?;
    // The launched command line must find this window's data folder, so its service.
    let env: Vec<(OsString, Option<OsString>)> = std::env::var_os("MUKADE_DATA_DIR")
        .map(|dir| (OsString::from("MUKADE_DATA_DIR"), Some(dir)))
        .into_iter()
        .collect();
    crate::serve::terminal::launch(&argv, cwd, &env).map_err(CmdError::failed)?;
    Ok(argv)
}

/// The arguments of a page: `fixed`, the page size, and each optional value that is set.
pub fn page_args(fixed: Value, optional: &[(&str, Option<String>)]) -> Value {
    let mut args = match fixed {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    args.insert("limit".into(), json!(PAGE));
    for (key, value) in optional {
        if let Some(value) = value.as_ref().filter(|value| !value.is_empty()) {
            args.insert((*key).into(), json!(value));
        }
    }
    Value::Object(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_reply_becomes_the_status_bar() {
        let running = status_from(
            &json!({"status": "running", "endpoint": "http://127.0.0.1:4000/mcp", "data_dir": "/d"}),
        );
        assert_eq!(running.state, "running");
        assert_eq!(
            running.endpoint.as_deref(),
            Some("http://127.0.0.1:4000/mcp")
        );
        let stopped = status_from(&json!({"status": "stopped", "data_dir": "/d"}));
        assert_eq!(
            (stopped.state.as_str(), stopped.endpoint),
            ("stopped", None)
        );
        assert_eq!(status_from(&json!({})).state, "unreachable");
        let older = status_from(&json!({"status": "running", "message": "version 0.0.1"}));
        assert_eq!(older.message.as_deref(), Some("version 0.0.1"));
    }

    #[test]
    fn a_launch_runs_the_command_line_and_refuses_what_it_cannot_run() {
        let cli = Path::new("mukade");
        assert_eq!(
            launch_command(cli, "codex", "design", "worker", 300, false).unwrap(),
            [
                "mukade",
                "chat",
                "launch",
                "codex",
                "--room",
                "design",
                "--role",
                "worker",
                "--listen",
                "300",
                "--start-now"
            ]
        );
        for harness in LAUNCHABLE {
            let argv = launch_command(cli, harness, "design", "peer", 0, true).unwrap();
            assert_eq!(argv.last().unwrap(), "--wait-for-mention");
        }
        assert!(launch_command(cli, "antigravity_ide", "design", "peer", 0, false).is_err());
        assert!(launch_command(cli, "codex", "design", "host", 0, false).is_err());
        assert!(launch_command(cli, "codex", "design", "peer", 3601, false).is_err());
        assert!(launch_command(cli, "codex", "", "peer", 0, false).is_err());
    }

    #[test]
    fn a_free_port_is_one_nobody_listens_on() {
        let port = free_port().unwrap();
        assert_ne!(port, 0);
        std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
    }

    /// A launch runs in the folder given; one that is not a folder is refused, not dropped.
    #[test]
    fn a_launch_refuses_a_folder_that_is_not_one() {
        let here = std::env::temp_dir();
        let folder = here.to_str().unwrap();
        assert_eq!(launch_folder(Some(folder)).unwrap(), Some(here.as_path()));
        assert_eq!(launch_folder(None).unwrap(), None);
        assert_eq!(launch_folder(Some("")).unwrap(), None);
        let missing = here.join("mukade-no-such-folder-3f1c");
        let refused = launch_folder(missing.to_str()).unwrap_err();
        assert_eq!(refused.kind, "refused");
        assert!(
            refused.message.ends_with("is not a folder"),
            "{}",
            refused.message
        );
        let file = here.join(format!("mukade-launch-file-{}", std::process::id()));
        std::fs::write(&file, b"").unwrap();
        let refused = launch_folder(file.to_str());
        std::fs::remove_file(&file).unwrap();
        assert!(refused.is_err());
    }

    /// The window offers every harness the command line launches, and no other.
    #[test]
    fn the_launchable_harnesses_are_those_with_a_chat_adapter() {
        use crate::chat::adapter::{Delivery, Event};
        let adapted: Vec<&str> = crate::harnesses::all()
            .iter()
            .filter(|harness| {
                harness
                    .chat_hook_output(Event::Stop, &Delivery::Continue(String::new()))
                    .is_some()
            })
            .map(|harness| harness.id().as_str())
            .collect();
        let mut launchable = LAUNCHABLE.to_vec();
        launchable.sort_unstable();
        let mut adapted = adapted;
        adapted.sort_unstable();
        assert_eq!(launchable, adapted);
    }

    #[test]
    fn a_page_asks_for_the_service_limit_and_only_the_values_that_are_set() {
        let args = page_args(
            json!({"room_id": "r"}),
            &[
                ("cursor", None),
                ("text", Some("hop".into())),
                ("since", Some(String::new())),
            ],
        );
        assert_eq!(args, json!({"room_id": "r", "limit": 500, "text": "hop"}));
    }
}
