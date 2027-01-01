//! The commands the interface calls. The window's own are here: the command line it was started
//! with, the native dialogs, the hop or import it waits for, and quitting. Every other command is a
//! request to `mukade serve` (`cli`) with the command's name and its arguments by their names, and
//! its answer is what the page gets: the work is the command line's.

use crate::error::{CmdError, CmdResult, RequestError};
use crate::state::{AppState, WriteKind, WriteOperation};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::State;
use tauri_plugin_dialog::DialogExt;

/// Run blocking work (a request waits for its answer) off the UI thread.
pub async fn blocking<T, F>(work: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CmdResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| CmdError::failed(format!("the worker stopped: {error}")))?
}

/// Ask the command line for `op`, off the UI thread.
async fn ask(state: &AppState, op: &'static str, args: Value) -> CmdResult<Value> {
    let state = state.clone();
    blocking(move || state.ask(op, args)).await
}

/// A command that is a request to `mukade serve` of the same name, its arguments sent by their
/// names; and the table of them all, for the test that holds each one to an operation of the
/// command line.
macro_rules! requests {
    ($( $(#[$meta:meta])* fn $name:ident($($arg:ident: $ty:ty),* $(,)?); )*) => {
        $(
            $(#[$meta])*
            #[tauri::command]
            pub async fn $name(state: State<'_, AppState>, $($arg: $ty),*) -> CmdResult<Value> {
                ask(&state, stringify!($name), json!({ $(stringify!($arg): $arg),* })).await
            }
        )*

        /// Each command that is a request, with the names of its arguments.
        #[cfg(test)]
        pub const REQUESTS: &[(&str, &[&str])] = &[
            $( (stringify!($name), &[$(stringify!($arg)),*]) ),*,
            ("hop", &["args"]),
            (
                "import",
                &["document", "into", "prompt", "cwd", "model", "model_provider", "dest_version"],
            ),
            ("chat_status", &[]),
        ];
    };
}

requests! {
    /// The standard store of each harness, then every installation the folders in `scan` hold.
    fn installations(scan: Vec<String>);
    fn sessions(installation: String);
    /// The open session drawn with `turns` user turns; `fresh` reads it again.
    fn transcript(installation: String, id: String, turns: usize, fresh: Option<bool>);
    /// The listed session's file as it is now: a live session is read again when this changes.
    fn ask_session(harness: String, prompt: String);
    fn session_stamp(installation: String, id: String);
    fn raw(installation: String, id: String, offset: usize, limit: usize);
    fn hop_options(source: String, id: String);
    fn export(installation: String, id: String, to: Option<String>);
    fn resume(installation: String, id: String);
    fn work(installation: String, id: String);
    fn handoff_options(installation: String, id: String);
    fn handoff(installation: String, id: String, dest: String, note: String);
    fn chat_rooms(cursor: Option<String>);
    fn chat_members(room_id: String);
    fn chat_ledger(room_id: String, cursor: Option<String>, since: Option<String>, text: Option<String>);
    /// A write in a room, passed through to the service; `args` carry the window's own request
    /// id, so a repeated click or a lost answer cannot write twice.
    fn chat_write(operation: String, args: Value);
    /// `port` 0: a free one, for a service whose port another program took.
    fn chat_start(port: Option<u16>);
    fn chat_stop();
    fn chat_launch(harness: String, room: String, role: String, listen: u64, cwd: Option<String>, wait_for_mention: Option<bool>);
    /// Every harness: its binary as the window would run it, its version, its standard store.
    fn harness_inventory();
    /// The plugin list, native inventories, checks and reviewed changes.
    fn plugins(action: String, payload: Value);
    /// The folders a system scan reads, one at a time.
    fn system_roots();
    fn scan_folder(dir: String);
}

/// The harness finder beside the window (`vago --identity`): its path and version, or why it
/// cannot be used. The Harnesses page asks it when it opens.
#[tauri::command]
pub async fn finder_startup(state: State<'_, AppState>) -> CmdResult<crate::vago::StartupInfo> {
    let finder = state.finder();
    blocking(move || finder.startup()).await
}

/// Every installation `vago list` finds (`vago.installations/1`); `check_updates` reads the
/// upstream version feeds too.
#[tauri::command]
pub async fn finder_list(
    state: State<'_, AppState>,
    check_updates: Option<bool>,
) -> CmdResult<Value> {
    let finder = state.finder();
    blocking(move || finder.list_installations(None, check_updates.unwrap_or(false))).await
}

/// One installation, inspected (`vago describe`, `vago.description/1`).
#[tauri::command]
pub async fn finder_describe(state: State<'_, AppState>, target: String) -> CmdResult<Value> {
    let finder = state.finder();
    blocking(move || finder.describe_installation(&target)).await
}

/// The portable copies under each of `folders`, registered (`vago scan`, `vago.scan/1`).
#[tauri::command]
pub async fn finder_scan(state: State<'_, AppState>, folders: Vec<String>) -> CmdResult<Value> {
    let finder = state.finder();
    blocking(move || finder.scan_folders(&folders)).await
}

/// A registered portable folder, taken out of the list (`vago forget`, `vago.forget/1`).
#[tauri::command]
pub async fn finder_forget(state: State<'_, AppState>, folder: String) -> CmdResult<Value> {
    let finder = state.finder();
    blocking(move || finder.forget_folder(&folder)).await
}

/// What the command line asked for: `--turns N` and each `--scan <dir>`; any legacy sandbox
/// folders migrated from `mukade-data/sandboxes.json`; and, when `mukade serve` cannot be used
/// (missing, of another release, ended at once), why: the page says it once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Startup {
    pub turns: usize,
    pub scan: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub migrated_scan: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub migration_warning: Option<String>,
    pub version: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli: Option<CmdError>,
}

/// The user turns a transcript opens with.
pub const DEFAULT_TURNS: usize = 50;

pub fn parse_args(args: &[String]) -> Startup {
    let mut turns = DEFAULT_TURNS;
    let mut scan = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--turns" {
            if let Some(value) = args.get(index + 1) {
                turns = value.parse().unwrap_or(DEFAULT_TURNS);
                index += 1;
            }
        } else if let Some(value) = arg.strip_prefix("--turns=") {
            turns = value.parse().unwrap_or(DEFAULT_TURNS);
        } else if arg == "--scan" {
            if let Some(folder) = args.get(index + 1) {
                scan.push(folder.clone());
                index += 1;
            }
        } else if let Some(folder) = arg.strip_prefix("--scan=") {
            scan.push(folder.to_string());
        }
        index += 1;
    }
    Startup {
        turns,
        scan,
        migrated_scan: Vec::new(),
        migration_warning: None,
        version: env!("CARGO_PKG_VERSION"),
        cli: None,
    }
}

/// Read legacy sandbox folders from `mukade-data/sandboxes.json` (read-only) so the window adds
/// them to its kept scan folders before dropping its old sandbox registry; the file itself stays
/// on disk for `vago scan` / `vago adopt`.
fn legacy_sandbox_folders() -> (Vec<String>, Option<String>) {
    let data = legacy_data_dir();
    data.as_deref()
        .map(legacy_sandbox_folders_in)
        .unwrap_or_default()
}

fn legacy_data_dir() -> Option<std::path::PathBuf> {
    legacy_data_dir_from(
        std::env::var_os("MUKADE_DATA_DIR"),
        std::env::var_os(crate::cli::VARIABLE),
        std::env::current_exe().ok(),
    )
}

fn legacy_data_dir_from(
    data_env: Option<std::ffi::OsString>,
    cli_env: Option<std::ffi::OsString>,
    exe: Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    if let Some(value) = data_env {
        let path = std::path::PathBuf::from(value);
        return path.is_absolute().then_some(path);
    }
    let anchor = cli_env
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .or(exe)?;
    anchor
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join("mukade-data"))
}

fn legacy_sandbox_folders_in(data_dir: &std::path::Path) -> (Vec<String>, Option<String>) {
    let path = data_dir.join("sandboxes.json");
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), None),
        Err(err) => {
            return (
                Vec::new(),
                Some(format!(
                    "Legacy sandboxes could not be migrated ({}: {err}). Use Scan folder to add them.",
                    path.display()
                )),
            );
        }
    };
    let value = match serde_json::from_str::<Value>(&raw) {
        Ok(value) => value,
        Err(err) => {
            return (
                Vec::new(),
                Some(format!(
                    "Legacy sandboxes could not be migrated ({}: {err}). Use Scan folder to add them.",
                    path.display()
                )),
            );
        }
    };
    let Some(entries) = value.as_array() else {
        return (
            Vec::new(),
            Some(format!(
                "Legacy sandboxes could not be migrated ({}: expected a JSON array). Use Scan folder to add them.",
                path.display()
            )),
        );
    };
    let mut dirs = Vec::new();
    for entry in entries {
        let Some(root) = entry.get("root").and_then(Value::as_str) else {
            continue;
        };
        if std::path::Path::new(root).is_dir() {
            let folder = root.to_string();
            if !dirs.contains(&folder) {
                dirs.push(folder);
            }
        }
    }
    (dirs, None)
}

/// The page's first call. The window started `mukade serve` as it opened; this waits until it has
/// named its protocol, or says why it cannot be used, and asks again when the page retries.
#[tauri::command]
pub async fn startup(state: State<'_, AppState>) -> CmdResult<Startup> {
    let mut startup = parse_args(&std::env::args().collect::<Vec<_>>());
    let state = state.inner().clone();
    let (migrated_scan, migration_warning, cli) = blocking(move || {
        let (migrated_scan, migration_warning) = legacy_sandbox_folders();
        let cli = state.start_cli().err();
        Ok((migrated_scan, migration_warning, cli))
    })
    .await?;
    startup.migrated_scan = migrated_scan;
    startup.migration_warning = migration_warning;
    startup.cli = cli;
    Ok(startup)
}

/// The chat service's state for the status bar. It never fails: when the command line cannot be
/// asked, the service is `unreachable`, and the reason is its message.
#[tauri::command]
pub async fn chat_status(state: State<'_, AppState>) -> CmdResult<Value> {
    Ok(ask(&state, "chat_status", json!({}))
        .await
        .unwrap_or_else(|error| json!({ "state": "unreachable", "message": error.message })))
}

/// The worker and its result belong to the window across WebView reloads; the write itself
/// belongs to the command line, which finishes it even when the window is gone.
fn start_write(
    state: &AppState,
    kind: WriteKind,
    destination: Option<String>,
    op: &'static str,
    args: Value,
) -> CmdResult<WriteOperation> {
    state.start_write(kind, destination, |id| {
        let owner = state.clone();
        tauri::async_runtime::spawn(async move {
            let worker = owner.clone();
            let result = blocking(move || Ok(worker.ask_for_write(op, args)))
                .await
                .unwrap_or_else(|error| Err(RequestError::Unknown(error)));
            owner.finish_write(id, result);
        });
    })
}

#[tauri::command]
pub fn write_status(state: State<'_, AppState>) -> Option<WriteOperation> {
    state.write_status()
}

#[tauri::command]
pub fn acknowledge_write(
    state: State<'_, AppState>,
    id: u64,
    checked_destination: Option<bool>,
) -> CmdResult<()> {
    state.acknowledge_write(id, checked_destination.unwrap_or(false))
}

#[tauri::command]
pub fn hop(state: State<'_, AppState>, args: Value) -> CmdResult<WriteOperation> {
    let destination = args.get("dest").and_then(Value::as_str).map(str::to_owned);
    start_write(
        &state,
        WriteKind::Hop,
        destination,
        "hop",
        json!({ "args": args }),
    )
}

/// A document into an installation; `cwd`, the model, its provider and the destination's version
/// are what the person states over what Mukade reads.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn import(
    state: State<'_, AppState>,
    document: String,
    into: String,
    prompt: Option<String>,
    cwd: Option<String>,
    model: Option<String>,
    model_provider: Option<String>,
    dest_version: Option<String>,
) -> CmdResult<WriteOperation> {
    start_write(
        &state,
        WriteKind::Import,
        Some(into.clone()),
        "import",
        json!({
            "document": document, "into": into, "prompt": prompt, "cwd": cwd, "model": model,
            "model_provider": model_provider, "dest_version": dest_version,
        }),
    )
}

/// A native dialog: `open` a JSON document, `save` one (with `name` proposed), or a `folder`.
/// `None` when the person cancels.
#[tauri::command]
pub async fn pick(
    app: tauri::AppHandle,
    kind: String,
    name: Option<String>,
) -> CmdResult<Option<String>> {
    blocking(move || {
        let dialog = app.dialog().file();
        let picked = match kind.as_str() {
            "open" => dialog
                .add_filter("Mukade document", &["json"])
                .blocking_pick_file(),
            "save" => dialog
                .add_filter("Mukade document", &["json"])
                .set_file_name(name.unwrap_or_else(|| "session.json".to_string()))
                .blocking_save_file(),
            "project" => dialog
                .add_filter("Mukade project", &["mp"])
                .blocking_pick_file(),
            "folder" => dialog.blocking_pick_folder(),
            other => return Err(CmdError::refused(format!("unknown dialog {other}"))),
        };
        Ok(picked
            .and_then(|path| path.into_path().ok())
            .map(|path| path.display().to_string()))
    })
    .await
}

/// The window asked to close while a hop or import ran, and the person confirmed.
#[tauri::command]
pub fn quit(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    if state.maintaining() {
        return Err(CmdError::refused(
            "Wait for maintenance to finish before quitting.",
        ));
    }
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn finder_operation(
    state: State<'_, AppState>,
    operation: crate::vago::Operation,
) -> CmdResult<Value> {
    let state = state.inner().clone();
    blocking(move || {
        let run = || state.finder().operation(&operation);
        if operation.confirm.is_some() {
            state.maintain(run)
        } else {
            run()
        }
    })
    .await
}

#[tauri::command]
pub async fn finder_history(state: State<'_, AppState>) -> CmdResult<Value> {
    let finder = state.finder();
    blocking(move || finder.history()).await
}

#[tauri::command]
pub async fn finder_run(
    state: State<'_, AppState>,
    target: String,
    launch: Option<crate::vago::LaunchOptions>,
) -> CmdResult<()> {
    let finder = state.finder();
    blocking(move || finder.run_in_terminal(target, launch)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Launcher, executable_name};
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn the_command_line_sets_the_turn_limit_and_the_folders_to_scan() {
        assert_eq!(parse_args(&args(&["mukade"])).turns, DEFAULT_TURNS);
        let startup = parse_args(&args(&[
            "mukade",
            "--turns",
            "0",
            "--scan",
            "D:\\apps",
            "--scan=E:\\more",
        ]));
        assert_eq!(startup.turns, 0, "0 means every turn");
        assert_eq!(startup.scan, vec!["D:\\apps", "E:\\more"]);
        assert_eq!(parse_args(&args(&["mukade", "--turns=7"])).turns, 7);
        assert_eq!(
            parse_args(&args(&["mukade", "--turns", "many"])).turns,
            DEFAULT_TURNS
        );
        assert!(parse_args(&args(&["mukade", "--scan"])).scan.is_empty());
    }

    /// The `mukade` the workspace built (`cargo build -p mukade`, which the Verify run does before
    /// these tests): in the profile folder above this test, `target/debug/deps/` or, with Cargo's
    /// newer build folder, `target/debug/build/<package>/<hash>/`.
    fn built_cli() -> PathBuf {
        built("mukade", &executable_name())
    }

    /// The `name` the workspace built, `file` on this platform, in the profile folder above this test.
    fn built(name: &str, file: &str) -> PathBuf {
        let exe = std::env::current_exe().unwrap();
        exe.ancestors()
            .skip(1)
            .take(5)
            .map(|folder| folder.join(file))
            .find(|cli| cli.is_file())
            .unwrap_or_else(|| {
                panic!(
                    "no {name} above {}: run `cargo build -p {name} --bin {name}` first",
                    exe.display()
                )
            })
    }

    /// A scratch folder for one test, removed at its end.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "mukade-ui-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_nanos())
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The real command line, with every store and its data folder in `scratch`: a Claude Code
    /// store holding the repository's fixture session, the others empty.
    fn real(scratch: &Path) -> Cli {
        real_program(scratch, built_cli(), Launcher::serve)
    }

    /// [`real`] with Mukade's command line, `mukade-plugin-cli --serve`, which answers `plugins`.
    fn real_plugins(scratch: &Path) -> Cli {
        let file = format!("mukade-plugin-cli{}", std::env::consts::EXE_SUFFIX);
        real_program(
            scratch,
            built("mukade-plugin-cli", &file),
            Launcher::plugins,
        )
    }

    fn real_program(
        scratch: &Path,
        program: PathBuf,
        launcher: fn(Option<PathBuf>, &Path) -> CmdResult<Launcher>,
    ) -> Cli {
        const FIXTURE: &str = "c45db7bc-542c-4201-89de-b590c6fdb797";
        let fixtures = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures"));
        let project = scratch.join("claude").join("projects").join("p");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::copy(
            fixtures.join(format!("claude_code/source/{FIXTURE}.jsonl")),
            project.join(format!("{FIXTURE}.jsonl")),
        )
        .unwrap();
        let mut env: Vec<(OsString, OsString)> = [
            ("CLAUDE_CONFIG_DIR", "claude"),
            ("CODEX_HOME", "codex"),
            ("OPENCODE_DB", "opencode/opencode.db"),
            ("PI_CODING_AGENT_DIR", "pi"),
            ("HERMES_HOME", "hermes"),
            ("DSH_HOME", "dsh"),
            ("MUKADE_AGY_HOME", "agy"),
            ("MUKADE_AGY_IDE_HOME", "agy-ide"),
            ("MUKADE_VSCODE_COPILOT_HOME", "vscode"),
            ("MUKADE_DATA_DIR", "mukade-data"),
        ]
        .into_iter()
        .map(|(name, folder)| (name.into(), scratch.join(folder).into_os_string()))
        .collect();
        env.push(("XDG_DATA_HOME".into(), scratch.join("xdg").into_os_string()));
        Cli::new(move || {
            Ok(Launcher {
                env: env.clone(),
                ..launcher(Some(program.clone()), Path::new("."))?
            })
        })
    }

    /// Every command that is a request names an operation of the command line, with arguments by
    /// the names it takes: each is sent with every argument of a type no argument has, so the
    /// command line refuses it before it does anything, and never as an unknown operation or an
    /// unknown argument.
    #[test]
    fn every_request_is_an_operation_of_the_command_line_with_its_arguments() {
        let scratch = Scratch::new("operations");
        let cli = real(&scratch.0);
        let plugins = real_plugins(&scratch.0);
        for (op, names) in REQUESTS {
            // The plugin requests are Mukade's (`AppState::command_line`).
            let cli = if *op == "plugins" { &plugins } else { &cli };
            let args: serde_json::Map<String, Value> = names
                .iter()
                .map(|name| (name.to_string(), json!(true)))
                .chain(names.is_empty().then(|| ("__".to_string(), json!(1))))
                .collect();
            let error = cli.request(op, Value::Object(args)).unwrap_err();
            assert_eq!(error.kind, "refused", "{op}: {}", error.message);
            assert!(
                error.message.starts_with(&format!("{op}: ")),
                "{op}: {}",
                error.message
            );
            let unknown_field = names.is_empty() == error.message.contains("unknown field");
            assert!(unknown_field, "{op}: {}", error.message);
        }
    }

    /// The window's way through the real command line: the installations, a session's listing, its
    /// transcript and a raw page, and a refusal with the command line's own kind.
    #[test]
    fn the_real_command_line_lists_and_reads_a_session() {
        let scratch = Scratch::new("read");
        let cli = real(&scratch.0);
        let listed = cli.request("installations", json!({"scan": []})).unwrap();
        let claude = listed["installations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|installation| installation["key"] == "claude_code")
            .cloned()
            .unwrap();
        assert_eq!(claude["count"], 1, "{claude}");
        let rows = cli
            .request("sessions", json!({"installation": "claude_code"}))
            .unwrap();
        let id = rows[0]["id"].as_str().unwrap().to_string();
        let view = cli
            .request(
                "transcript",
                json!({"installation": "claude_code", "id": id, "turns": 0, "fresh": null}),
            )
            .unwrap();
        assert_eq!(view["meta"]["harness"], "claude_code");
        assert!(view["rows"].as_array().is_some_and(|rows| !rows.is_empty()));
        let page = cli
            .request(
                "raw",
                json!({"installation": "claude_code", "id": id, "offset": 0, "limit": 3}),
            )
            .unwrap();
        assert!(page["total"].as_u64().unwrap() >= 3);
        let missing = cli
            .request(
                "export",
                json!({"installation": "claude_code", "id": "nope", "to": null}),
            )
            .unwrap_err();
        assert_eq!(missing.kind, "not_found", "{}", missing.message);
    }

    #[test]
    fn legacy_sandboxes_json_migrates_only_existing_folders_once() {
        let scratch = Scratch::new("legacy-sandboxes");
        let existing = scratch.0.join("sandboxes").join("claude_code-try");
        let gone = scratch.0.join("sandboxes").join("codex-gone");
        std::fs::create_dir_all(&existing).unwrap();
        std::fs::write(
            scratch.0.join("sandboxes.json"),
            serde_json::json!([
                { "harness": "claude_code", "name": "try", "root": existing.to_string_lossy() },
                { "harness": "claude_code", "name": "dup", "root": existing.to_string_lossy() },
                { "harness": "codex", "name": "gone", "root": gone.to_string_lossy() }
            ])
            .to_string(),
        )
        .unwrap();
        assert_eq!(
            legacy_sandbox_folders_in(&scratch.0),
            (vec![existing.to_string_lossy().into_owned()], None)
        );
        assert_eq!(
            legacy_sandbox_folders_in(&scratch.0.join("empty")),
            (Vec::new(), None)
        );
    }

    #[test]
    fn corrupt_sandboxes_json_reports_a_warning_without_failing_startup() {
        let scratch = Scratch::new("corrupt-sandboxes");
        std::fs::write(scratch.0.join("sandboxes.json"), "{ not json").unwrap();
        let (dirs, warning) = legacy_sandbox_folders_in(&scratch.0);
        assert!(dirs.is_empty());
        assert!(
            warning
                .as_deref()
                .is_some_and(|msg| msg.contains("sandboxes.json")),
            "{warning:?}"
        );

        std::fs::write(scratch.0.join("sandboxes.json"), r#"{"wrong":true}"#).unwrap();
        let (dirs, warning) = legacy_sandbox_folders_in(&scratch.0);
        assert!(dirs.is_empty());
        assert!(
            warning
                .as_deref()
                .is_some_and(|msg| msg.contains("expected a JSON array")),
            "{warning:?}"
        );
    }

    #[test]
    fn legacy_data_dir_rejects_relative_override_and_honors_cli_parent() {
        let abs = if cfg!(windows) {
            PathBuf::from(r"C:\mukade\data")
        } else {
            PathBuf::from("/opt/mukade/data")
        };
        let cli_bin = if cfg!(windows) {
            PathBuf::from(r"C:\mukade\bin\mukade.exe")
        } else {
            PathBuf::from("/opt/mukade/bin/mukade")
        };
        let ui_bin = if cfg!(windows) {
            PathBuf::from(r"C:\mukade\ui\mukade-ui.exe")
        } else {
            PathBuf::from("/opt/mukade/ui/mukade-ui")
        };
        assert_eq!(
            legacy_data_dir_from(
                Some(abs.clone().into_os_string()),
                None,
                Some(ui_bin.clone())
            ),
            Some(abs)
        );
        assert_eq!(
            legacy_data_dir_from(
                Some(OsString::from("relative/data")),
                None,
                Some(ui_bin.clone())
            ),
            None
        );
        assert_eq!(
            legacy_data_dir_from(
                None,
                Some(cli_bin.clone().into_os_string()),
                Some(ui_bin.clone())
            ),
            Some(cli_bin.parent().unwrap().join("mukade-data"))
        );
        assert_eq!(
            legacy_data_dir_from(None, Some(OsString::from("mukade")), Some(ui_bin.clone())),
            None
        );
        assert_eq!(
            legacy_data_dir_from(None, None, Some(ui_bin.clone())),
            Some(ui_bin.parent().unwrap().join("mukade-data"))
        );
    }
}
