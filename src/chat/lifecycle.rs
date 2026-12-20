//! One OS-held owner per canonical data directory; PIDs are diagnostic only.
use super::{ChatService, ServiceConfig, client::ClientConfig, security};
use crate::{
    bus::{Bus, ChatError},
    roots::StoreRoots,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File, TryLockError},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub const DEADLINE: Duration = Duration::from_secs(10);
fn failure(message: &str) -> ChatError {
    ChatError::new("transport_failure", message)
}
const UNSAFE_STORAGE: &str = "Cannot safely access chat storage; select an owned local MUKADE_DATA_DIR outside projects and native stores";
fn storage(_: std::io::Error) -> ChatError {
    failure(UNSAFE_STORAGE)
}
/// The code of a refused data folder ([`Paths::resolve`]).
const FOLDER_REFUSED: &str = "data_folder_refused";
/// The data folder is refused before anything is read or written in it: it is not absolute, is a
/// link, lies inside a project, a native harness store or a synchronized folder, or cannot be
/// checked safely. A refusal with a code of its own, exit 2 on every chat command: nothing failed
/// in transport, the folder has to be another.
fn folder_refused(message: &str) -> ChatError {
    ChatError::new(FOLDER_REFUSED, message)
}
/// [`folder_refused`] for a check of the folder that could not be made.
fn folder_unsafe(_: std::io::Error) -> ChatError {
    folder_refused(UNSAFE_STORAGE)
}
/// One entry inside the bus folder fails its check. The folder itself is fine, so the error names
/// the entry instead of sending the user to choose another data folder.
fn entry_refused(path: &Path) -> ChatError {
    failure(&format!(
        "Chat storage entry {} is unknown, a link, or not private to this user; remove it or restore its owner and permissions",
        path.display()
    ))
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub data_dir: PathBuf,
    pub bus_dir: PathBuf,
}
impl Paths {
    pub fn from_env() -> Result<Self, ChatError> {
        Self::resolve(
            &crate::portable::data_dir()
                .ok_or_else(|| folder_refused("MUKADE_DATA_DIR must be absolute"))?,
            &StoreRoots::from_env(),
        )
    }
    pub fn resolve(data: &Path, roots: &StoreRoots) -> Result<Self, ChatError> {
        let data_dir = security::resolve(data).map_err(folder_unsafe)?;
        let bus_dir = security::resolve(&data_dir.join("bus")).map_err(folder_unsafe)?;
        // The private boundary itself must not be a symlink/junction, even if its target is safe.
        for p in [data, &data.join("bus")] {
            if let Ok(m) = fs::symlink_metadata(p) {
                if m.file_type().is_symlink() {
                    return Err(folder_unsafe(std::io::ErrorKind::PermissionDenied.into()));
                }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if m.file_attributes() & 0x400 != 0 {
                        return Err(folder_unsafe(std::io::ErrorKind::PermissionDenied.into()));
                    }
                }
            }
        }
        let vars = crate::catalog::Vars::from_env();
        for p in [&data_dir, &bus_dir] {
            for a in p.ancestors() {
                match fs::symlink_metadata(a.join(".git")) {
                    Ok(_) => {
                        return Err(folder_refused(
                            "Chat data directory is inside a project; set an external MUKADE_DATA_DIR",
                        ));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(folder_unsafe(e)),
                }
            }
            for h in crate::HarnessId::ALL {
                if let Some(mut root) = roots
                    .root(h)
                    .map(Path::to_owned)
                    .or_else(|| crate::catalog::store_default_with(h, &vars))
                {
                    root = crate::harnesses::get(h).store_folder(&root);
                    if !root.is_absolute() {
                        root = std::path::absolute(root).map_err(folder_unsafe)?;
                    }
                    if security::contains(&security::resolve(&root).map_err(folder_unsafe)?, p) {
                        return Err(folder_refused(
                            "Chat data directory is inside a native harness store",
                        ));
                    }
                }
            }
            for var in [
                "MUKADE_WORKSPACE_ROOTS",
                "MUKADE_SYNC_ROOTS",
                "OneDrive",
                "OneDriveCommercial",
                "OneDriveConsumer",
                "DROPBOX_HOME",
                "GOOGLE_DRIVE_HOME",
            ] {
                if let Some(value) = std::env::var_os(var) {
                    for root in std::env::split_paths(&value) {
                        if root.as_os_str().is_empty() {
                            continue;
                        }
                        let root = security::resolve(&root).map_err(folder_unsafe)?;
                        if security::contains(&root, p) {
                            return Err(folder_refused(
                                "Chat data directory is inside a configured workspace or synchronized folder",
                            ));
                        }
                    }
                }
            }
            security::ensure_local(p).map_err(folder_unsafe)?;
        }
        Ok(Self { data_dir, bus_dir })
    }
    pub fn state_path(&self) -> PathBuf {
        self.bus_dir.join("instance.json")
    }
    pub fn credential_path(&self) -> PathBuf {
        self.bus_dir.join("credential")
    }
    /// The host's own credential. The member credential is given to every agent; this one is
    /// read only by `mukade chat` when it runs a host operation.
    pub fn host_credential_path(&self) -> PathBuf {
        self.bus_dir.join("host-credential")
    }
}

pub struct Owner {
    paths: Paths,
    _lock: File,
    _directory: File,
}
impl Owner {
    pub fn acquire(paths: &Paths) -> Result<Self, ChatError> {
        security::create_private_directory(&paths.data_dir).map_err(storage)?;
        security::create_private_directory(&paths.bus_dir).map_err(storage)?;
        let directory = security::hold_directory(&paths.bus_dir).map_err(storage)?;
        if !security::contains(
            &paths.bus_dir,
            &paths.bus_dir.canonicalize().map_err(storage)?,
        ) {
            return Err(failure("Chat directory changed during startup"));
        }
        let lock_path = paths.bus_dir.join("instance.lock");
        if lock_path.exists() {
            security::protect_file(&lock_path).map_err(storage)?;
        }
        let lock = security::open_lock(&lock_path, true).map_err(storage)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(ChatError::new(
                    "already_running",
                    "Another process owns this chat data directory",
                ));
            }
            Err(TryLockError::Error(e)) => return Err(storage(e)),
        }
        // Migrate known legacy application files only, after owning the instance lock.
        for e in fs::read_dir(&paths.bus_dir).map_err(storage)? {
            let e = e.map_err(storage)?;
            let name = e.file_name();
            let name = name.to_string_lossy();
            if matches!(
                name.as_ref(),
                "bus.db"
                    | "bus.db-wal"
                    | "bus.db-shm"
                    | "bus.db-journal"
                    | "schema.lock"
                    | "config.json"
                    | "credential"
                    | "host-credential"
                    | "instance.json"
            ) || name.starts_with(".publish-")
            {
                security::protect_file(&e.path()).map_err(|_| entry_refused(&e.path()))?;
            } else if matches!(name.as_ref(), "backups" | "adapters") {
                // Mukade's own folders: `backups` (connect), `adapters` (hook state and launch kits).
                protect_tree(&e.path())?;
            } else {
                security::verify_file(&e.path()).map_err(|_| entry_refused(&e.path()))?;
            }
        }
        Ok(Self {
            paths: paths.clone(),
            _lock: lock,
            _directory: directory,
        })
    }
    pub fn clear_instance(&self, id: &str) -> Result<(), ChatError> {
        if let Some(state) = read_state(&self.paths)?
            && state.instance_id == id
        {
            fs::remove_file(self.paths.state_path()).map_err(storage)?;
        }
        Ok(())
    }
}
/// One of Mukade's own folders inside `bus`, at every depth: each folder and file must be owned by
/// this user, be no link or reparse point, and each file have one name; its permissions are then
/// made private. A link is never followed: it is not a folder here, and `protect_file` refuses it.
/// An entry that vanishes during the walk (a launch removing its kit, a write publishing its
/// temporary file) is not there to protect.
fn protect_tree(p: &Path) -> Result<(), ChatError> {
    let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    // Never recreate a folder that went away: only an existing one is checked and protected.
    match fs::symlink_metadata(p) {
        Err(e) if gone(&e) => return Ok(()),
        r => r.map(drop).map_err(|_| entry_refused(p))?,
    }
    match security::create_private_directory(p) {
        Err(e) if gone(&e) => return Ok(()),
        r => r.map_err(|_| entry_refused(p))?,
    }
    let entries = match fs::read_dir(p) {
        Err(e) if gone(&e) => return Ok(()),
        r => r.map_err(|_| entry_refused(p))?,
    };
    for e in entries {
        let e = e.map_err(|_| entry_refused(p))?;
        let path = e.path();
        match e.file_type() {
            Err(e) if gone(&e) => {}
            Err(_) => return Err(entry_refused(&path)),
            Ok(t) if t.is_dir() => protect_tree(&path)?,
            Ok(_) => match security::protect_file(&path) {
                Err(e) if gone(&e) => {}
                r => r.map_err(|_| entry_refused(&path))?,
            },
        }
    }
    Ok(())
}

/// Read-only probe: never create a path or truncate the persistent lock.
pub fn owner_active(paths: &Paths) -> Result<bool, ChatError> {
    match fs::symlink_metadata(&paths.bus_dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(storage(e)),
        Ok(_) => security::verify_directory(&paths.bus_dir).map_err(storage)?,
    }
    let lock = match security::open_lock(&paths.bus_dir.join("instance.lock"), false) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(storage(e)),
    };
    match lock.try_lock() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(e)) => Err(storage(e)),
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub data_dir: PathBuf,
    pub endpoint: String,
    pub pid: u32,
    pub service_id: String,
    pub instance_id: String,
    pub server_version: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    port: u16,
}
pub fn read_state(paths: &Paths) -> Result<Option<Instance>, ChatError> {
    let bytes = match security::read_private(&paths.state_path()) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(storage(e)),
    };
    let state: Instance =
        serde_json::from_slice(&bytes).map_err(|_| failure("Invalid chat instance metadata"))?;
    if state.data_dir != paths.data_dir || uuid::Uuid::parse_str(&state.instance_id).is_err() {
        return Err(failure(
            "Chat instance metadata does not match this directory",
        ));
    }
    Ok(Some(state))
}
/// Protected credential/config primitive for explicit harness connection commands. No token is logged.
fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}
pub fn client_config(paths: &Paths) -> Result<ClientConfig, ChatError> {
    if !owner_active(paths)? {
        return Err(failure("Chat service is stopped; run `mukade chat start`"));
    }
    let state = read_state(paths)?.ok_or_else(|| {
        failure("Chat service is starting or unreachable; inspect `mukade chat status`")
    })?;
    let token = read_credential(paths)?;
    // Validate the URL before a caller is allowed to send the credential.
    ServiceConfig::new(
        paths.data_dir.clone(),
        state.service_id.clone(),
        state.instance_id.clone(),
        state.endpoint.clone(),
        token.clone(),
    )?;
    Ok(ClientConfig {
        endpoint: state.endpoint,
        token,
        service_id: state.service_id,
        instance_id: state.instance_id,
    })
}
/// `client_config` with the host's credential, for the operations only the host may run.
pub fn host_client_config(paths: &Paths) -> Result<ClientConfig, ChatError> {
    let mut config = client_config(paths)?;
    config.token = read_host_credential(paths)?;
    Ok(config)
}
pub fn read_credential(paths: &Paths) -> Result<String, ChatError> {
    read_token(paths, &paths.credential_path())
}
pub fn read_host_credential(paths: &Paths) -> Result<String, ChatError> {
    read_token(paths, &paths.host_credential_path())
}
fn read_token(paths: &Paths, file: &Path) -> Result<String, ChatError> {
    security::verify_directory(&paths.bus_dir).map_err(storage)?;
    let token = String::from_utf8(security::read_private(file).map_err(storage)?)
        .map_err(|_| failure("Invalid chat credential file"))?;
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(failure("Invalid chat credential file"));
    }
    Ok(token)
}
pub async fn status(paths: &Paths) -> Result<Value, ChatError> {
    if !owner_active(paths)? {
        return Ok(json!({"status":"stopped","data_dir":paths.data_dir}));
    }
    let state = read_state(paths)?;
    let running = match client_config(paths) {
        Ok(c) => c.health().await.is_ok_and(|h| h.status == "running"),
        Err(_) => false,
    };
    let mut v = match state {
        Some(state) if running => running_state(state),
        Some(state) => serde_json::to_value(state).unwrap(),
        None => json!({"data_dir":paths.data_dir}),
    };
    if !running {
        v["status"] = json!("unreachable");
    }
    Ok(v)
}
/// A running service as `status` and `start` say it: its instance, and a `message` when it is
/// another version than this program (one started before an update keeps running until stopped).
fn running_state(state: Instance) -> Value {
    let message = (state.server_version != env!("CARGO_PKG_VERSION")).then(|| {
        format!(
            "The chat service running is version {}, this program is {}: stop the service and start it again to run this version",
            state.server_version,
            env!("CARGO_PKG_VERSION")
        )
    });
    let mut v = serde_json::to_value(state).unwrap();
    v["status"] = json!("running");
    if let Some(message) = message {
        v["message"] = json!(message);
    }
    v
}
fn check_port(state: &Instance, port: Option<u16>) -> Result<(), ChatError> {
    if let Some(p) = port {
        let cfg = ServiceConfig::new(
            state.data_dir.clone(),
            state.service_id.clone(),
            state.instance_id.clone(),
            state.endpoint.clone(),
            "validation".into(),
        )?;
        if cfg.listen_addr().port() != p {
            return Err(ChatError::new(
                "configuration_conflict",
                "The running service uses another port; stop it before changing --port",
            ));
        }
    }
    Ok(())
}

pub async fn start(paths: &Paths, port: Option<u16>) -> Result<Value, ChatError> {
    start_with_executable(paths, port, &std::env::current_exe().map_err(storage)?).await
}
pub async fn start_with_executable(
    paths: &Paths,
    port: Option<u16>,
    exe: &Path,
) -> Result<Value, ChatError> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        if owner_active(paths)? {
            if let Some(state) = read_state(paths)? {
                check_port(&state, port)?;
                if let Ok(config) = client_config(paths)
                    && let Ok(Ok(health)) = tokio::time::timeout(
                        deadline.saturating_duration_since(Instant::now()),
                        config.health(),
                    )
                    .await
                    && health.status == "running"
                {
                    return Ok(running_state(state));
                }
            }
            if Instant::now() >= deadline {
                return Err(failure(
                    "Chat instance is locked but unreachable; no second service was started",
                ));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        }
        let spawn = uuid::Uuid::new_v4().to_string();
        let mut command = Command::new(exe);
        command
            .args(["chat", "serve", "--parent-id", &spawn])
            .env("MUKADE_DATA_DIR", &paths.data_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(port) = port {
            command.args(["--port", &port.to_string()]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
        }
        let mut child =
            spawn_detached(&mut command).map_err(|_| failure("Could not spawn chat service"))?;
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut line = String::new();
            let result = BufReader::new(stdout)
                .take(16385)
                .read_line(&mut line)
                .map(|_| line);
            let _ = tx.send(result);
        });
        let ready = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
        let accepted = (|| -> Result<Instance, ChatError> {
            let line = ready
                .map_err(|_| failure("Chat startup readiness timed out"))?
                .map_err(storage)?;
            if line.len() > 16384 {
                return Err(failure("Invalid chat startup readiness"));
            }
            let state: Instance = match serde_json::from_str(&line) {
                Ok(state) => state,
                Err(_) => {
                    // The child's own reason, when it gave one.
                    #[derive(Deserialize)]
                    struct Failed {
                        error: ChatError,
                    }
                    return Err(serde_json::from_str::<Failed>(&line).map_or_else(
                        |_| failure("Chat service failed before readiness"),
                        |failed| failed.error,
                    ));
                }
            };
            if state.instance_id != spawn
                || state.pid != child.id()
                || state.data_dir != paths.data_dir
            {
                return Err(failure("Chat startup identity mismatch"));
            }
            let recorded =
                read_state(paths)?.ok_or_else(|| failure("Chat readiness metadata missing"))?;
            if recorded.instance_id != spawn
                || recorded.endpoint != state.endpoint
                || recorded.service_id != state.service_id
                || !owner_active(paths)?
            {
                return Err(failure("Chat startup metadata mismatch"));
            }
            check_port(&state, port)?;
            let _ = client_config(paths)?;
            if Instant::now() >= deadline {
                return Err(failure("Chat startup deadline expired"));
            }
            child
                .stdin
                .as_mut()
                .ok_or_else(|| failure("Chat startup pipe closed"))?
                .write_all(b"COMMIT\n")
                .map_err(storage)?;
            Ok(state)
        })();
        match accepted {
            Ok(state) => {
                drop(child.stdin.take());
                // Reaped when it ends: a long-lived caller (the window's `--serve`) is left no
                // defunct process after each stop, and a stop that looks for the process with
                // `ps` (no /proc) sees it gone.
                std::thread::spawn(move || child.wait());
                return Ok(running_state(state));
            }
            Err(e) => {
                drop(child.stdin.take());
                let _ = child.kill();
                let _ = child.wait();
                // The only PID ever terminated is our still-owned Child handle.
                if !owner_active(paths).unwrap_or(true)
                    && let Ok(owner) = Owner::acquire(paths)
                {
                    let _ = owner.clear_instance(&spawn);
                }
                if owner_active(paths).unwrap_or(false) && Instant::now() < deadline {
                    continue;
                }
                return Err(e);
            }
        }
    }
}
pub async fn stop(paths: &Paths) -> Result<Value, ChatError> {
    let deadline = Instant::now() + DEADLINE;
    if !owner_active(paths)? {
        return Ok(json!({"status":"stopped","data_dir":paths.data_dir}));
    }
    let config = client_config(paths)?;
    let instance = config.instance_id.clone();
    // The process of this very instance: the lock goes before the process has closed its
    // database, and "stopped" means the files are free.
    let pid = read_state(paths)?
        .filter(|s| s.instance_id == instance)
        .map(|s| s.pid);
    tokio::time::timeout(DEADLINE, config.shutdown())
        .await
        .map_err(|_| failure("Chat shutdown request timed out"))??;
    loop {
        let released =
            !owner_active(paths)? || read_state(paths)?.is_some_and(|s| s.instance_id != instance);
        let exited = pid.is_none_or(|pid| {
            matches!(crate::process::inspect(pid), crate::process::Process::Gone)
        });
        if released && exited {
            return Ok(
                json!({"status":"stopped","instance_id":instance,"data_dir":paths.data_dir}),
            );
        }
        if Instant::now() >= deadline {
            return Err(failure(
                "Chat shutdown deadline expired; the owned instance has not stopped",
            ));
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}
/// Foreground owner. Caller must terminate its own process after a deadline error;
/// a runtime may still own blocking database work. Never invoke process termination here.
pub async fn serve(
    paths: Paths,
    port: Option<u16>,
    parent_id: Option<String>,
) -> Result<(), ChatError> {
    let reports_to_parent = parent_id.is_some();
    let result = async {
        let owner = Owner::acquire(&paths)?;
        let instance = parent_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let result = serve_owned(&owner, port, parent_id, instance.clone()).await;
        let cleanup = owner.clear_instance(&instance);
        result.and(cleanup)
    }
    .await;
    // A child started by `chat start` tells its parent why it stopped: the parent reads one
    // line, and a failure before readiness is that line. After readiness nobody reads it.
    if reports_to_parent && let Err(error) = &result {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{}", json!({ "error": error }));
        let _ = out.flush();
    }
    result
}
async fn serve_owned(
    owner: &Owner,
    port: Option<u16>,
    parent_id: Option<String>,
    instance: String,
) -> Result<(), ChatError> {
    let paths = &owner.paths;
    let saved = match security::read_private(&paths.bus_dir.join("config.json")) {
        Ok(bytes) => Some(
            serde_json::from_slice::<Config>(&bytes)
                .map_err(|_| failure("Invalid chat configuration"))?,
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(storage(e)),
    };
    if saved.as_ref().is_some_and(|c| c.port == 0) {
        return Err(failure("Invalid persisted chat port"));
    }
    let listener = tokio::net::TcpListener::bind((
        std::net::Ipv4Addr::LOCALHOST,
        port.or(saved.map(|c| c.port)).unwrap_or(0),
    ))
    .await
    .map_err(|_| {
        ChatError::new(
            "port_unavailable",
            "Chat loopback port is unavailable; stop the conflicting listener or explicitly choose --port",
        )
    })?;
    let bound_port = listener.local_addr().map_err(storage)?.port();
    let token = if paths.credential_path().exists() {
        read_credential(paths)?
    } else {
        let token = new_token();
        security::atomic_write(&paths.credential_path(), token.as_bytes()).map_err(storage)?;
        token
    };
    let host_token = if paths.host_credential_path().exists() {
        read_host_credential(paths)?
    } else {
        let token = new_token();
        security::atomic_write(&paths.host_credential_path(), token.as_bytes()).map_err(storage)?;
        token
    };
    let dir = paths.bus_dir.clone();
    let bus = tokio::task::spawn_blocking(move || Bus::open_in(&dir))
        .await
        .map_err(|_| failure("Chat database initialization failed"))?
        .map_err(ChatError::from)?;
    let state = Instance {
        data_dir: paths.data_dir.clone(),
        endpoint: format!("http://127.0.0.1:{bound_port}/mcp"),
        pid: std::process::id(),
        service_id: bus.service_id()?,
        instance_id: instance,
        server_version: env!("CARGO_PKG_VERSION").into(),
    };
    let service = ChatService::new(
        bus,
        StoreRoots::from_env(),
        ServiceConfig::new(
            state.data_dir.clone(),
            state.service_id.clone(),
            state.instance_id.clone(),
            state.endpoint.clone(),
            token,
        )?
        .with_host_token(host_token)?,
    )?;
    for name in ["bus.db", "bus.db-wal", "bus.db-shm", "schema.lock"] {
        let p = paths.bus_dir.join(name);
        if p.exists() {
            security::protect_file(&p).map_err(storage)?;
        }
    }
    security::atomic_write(
        &paths.bus_dir.join("config.json"),
        &serde_json::to_vec(&Config { port: bound_port }).unwrap(),
    )
    .map_err(storage)?;
    security::atomic_write(&paths.state_path(), &serde_json::to_vec(&state).unwrap())
        .map_err(storage)?;
    if parent_id.is_some() {
        let mut out = std::io::stdout().lock();
        writeln!(out, "{}", serde_json::to_string(&state).unwrap()).map_err(storage)?;
        out.flush().map_err(storage)?;
        drop(out);
        let (tx, rx) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let result = std::io::stdin()
                .lock()
                .take(16)
                .read_line(&mut line)
                .map(|_| line);
            let _ = tx.send(result);
        });
        let gate = tokio::time::timeout(DEADLINE, rx)
            .await
            .map_err(|_| failure("Chat startup parent deadline expired"))?
            .map_err(|_| failure("Chat startup parent disappeared"))?
            .map_err(storage)?;
        if gate != "COMMIT\n" {
            return Err(failure("Chat startup was not committed by its parent"));
        }
    }
    // Never expose a healthy endpoint while the parent can still abort its child.
    let serving = tokio::spawn({
        let s = service.clone();
        async move { s.serve(listener).await }
    });
    let mut launches = tokio::time::interval(Duration::from_secs(2));
    let stop = service.stopping_token();
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    loop {
        tokio::select! {
            _ = stop.cancelled() => break,
            _ = &mut interrupt => { service.begin_shutdown(); break; }
            _ = launches.tick() => service.reap_launches().await,
        }
    }
    if tokio::time::timeout(DEADLINE, async {
        service.finish_shutdown().await;
        let _ = serving.await;
    })
    .await
    .is_err()
    {
        service.transport_token().cancel();
        return Err(failure(
            "Chat shutdown deadline expired; terminating the owned service process",
        ));
    }
    Ok(())
}

/// Spawn the background service without handing it this process's own standard handles.
///
/// On Windows a child inherits every inheritable handle of its parent, not only the stdio it is
/// given. The service outlives `chat start`, so it would keep the caller's output pipe open, and
/// a script that captures `mukade chat start` would wait for it for ever. Those three handles stop
/// being inheritable for the spawn and are restored after it; the child's own pipes are unaffected.
#[cfg(windows)]
fn spawn_detached(command: &mut Command) -> std::io::Result<std::process::Child> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{
        GetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation,
    };
    let ours: [HANDLE; 3] = [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ];
    let mut cleared = Vec::new();
    for handle in ours {
        let mut flags = 0u32;
        // SAFETY: the handles are this process's own standard handles, valid for its lifetime;
        // a null or invalid one makes the calls fail, and it is then left alone.
        let inheritable = !handle.is_null()
            && unsafe { GetHandleInformation(handle, &mut flags) } != 0
            && flags & HANDLE_FLAG_INHERIT != 0;
        if inheritable && unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) } != 0 {
            cleared.push(handle);
        }
    }
    let child = command.spawn();
    for handle in cleared {
        // SAFETY: as above; this restores the flag the handle had.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    }
    child
}

/// Elsewhere the child's standard streams replace the parent's, which it does not keep. The service
/// gets a process group of its own, as `CREATE_NO_WINDOW` keeps console events from it on Windows: a
/// Ctrl-C or a hang-up in the terminal that started it stops that command, not the service every
/// room shares (a remote member stopped by Ctrl-C must still be able to leave its room).
#[cfg(not(windows))]
fn spawn_detached(command: &mut Command) -> std::io::Result<std::process::Child> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    command.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_of_another_version_is_said_to_be_one() {
        let state = |version: &str| Instance {
            data_dir: PathBuf::from("/d"),
            endpoint: "http://127.0.0.1:4000/mcp".into(),
            pid: 1,
            service_id: "s".into(),
            instance_id: "i".into(),
            server_version: version.into(),
        };
        let same = running_state(state(env!("CARGO_PKG_VERSION")));
        assert_eq!(same["status"], "running");
        assert!(same.get("message").is_none(), "{same}");
        let older = running_state(state("0.0.1"));
        assert_eq!(older["status"], "running");
        let said = older["message"].as_str().unwrap();
        assert!(
            said.contains("version 0.0.1") && said.contains("start it again"),
            "{said}"
        );
    }
}
