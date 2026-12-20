#[path = "support/chat_http.rs"]
mod chat_http;
mod support;
use mukade::{
    chat::{lifecycle, security},
    cli::chat,
    roots::StoreRoots,
};
use serde_json::json;
use std::{
    io::{self, Write},
    path::PathBuf,
};

fn scratch() -> PathBuf {
    // A folder outside any project, as the chat service requires: the scratch root the suite is
    // given, else the system's temporary folder.
    let p = std::env::var_os("MUKADE_TEST_SCRATCH_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("mukade-tests-cli-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&p).unwrap();
    p
}
#[test]
fn status_and_bad_arguments_create_nothing() {
    let root = scratch().join("missing");
    let paths = lifecycle::Paths::resolve(&root, &StoreRoots::default()).unwrap();
    assert!(!lifecycle::owner_active(&paths).unwrap());
    assert!(!root.exists());
    assert!(chat::parse(&["send".into(), "--unknown".into()]).is_err());
    assert!(
        chat::parse(&[
            "open".into(),
            "--name".into(),
            "room".into(),
            "--request-id".into(),
            "bad".into()
        ])
        .is_err()
    );
}
/// Set in the process `private_storage_lock_and_root_guards` runs its checks in.
const LOCK_PROBE: &str = "MUKADE_TEST_LOCK_PROBE";

/// The instance lock is a lock of an open file, and the process's table of open files is shared by
/// every test of this binary: a process another test starts (they start `mukade` many times) while
/// the lock is held keeps a copy of that file until it runs its program, so the lock may still be
/// held for a moment after `drop(owner)`. The checks run in a process of their own, where no other
/// test starts one.
#[test]
fn private_storage_lock_and_root_guards() {
    if std::env::var_os(LOCK_PROBE).is_none() {
        let probe = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "private_storage_lock_and_root_guards",
                "--exact",
                "--test-threads=1",
            ])
            .env(LOCK_PROBE, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&probe.stdout);
        assert!(
            probe.status.success() && said.contains("1 passed"),
            "{said}{}",
            String::from_utf8_lossy(&probe.stderr)
        );
        return;
    }
    let root = scratch();
    let paths = lifecycle::Paths::resolve(&root.join("data"), &StoreRoots::default()).unwrap();
    let owner = lifecycle::Owner::acquire(&paths).unwrap();
    assert!(lifecycle::owner_active(&paths).unwrap());
    assert!(lifecycle::Owner::acquire(&paths).is_err());
    security::verify_directory(&paths.bus_dir).unwrap();
    drop(owner);
    assert!(!lifecycle::owner_active(&paths).unwrap());
    std::fs::create_dir(root.join(".git")).unwrap();
    let refused = lifecycle::Paths::resolve(&root.join("project-data"), &StoreRoots::default())
        .expect_err("a data folder inside a project is refused");
    assert_eq!(refused.code, "data_folder_refused", "{refused}");
    assert_eq!(refused.exit_code(), 2);
    assert!(!root.join("project-data").exists());
}
struct Broken;
impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
#[tokio::test]
async fn real_sdk_delivery_flushes_before_ack_and_escapes_controls() {
    use mukade::{
        bus::Bus,
        chat::{ChatService, ServiceConfig},
    };
    let dir = scratch();
    let bus = Bus::open_in(&dir).unwrap();
    let svc = ChatService::new(
        bus,
        StoreRoots::default(),
        ServiceConfig::new(
            dir.canonicalize().unwrap(),
            "unused".into(),
            uuid::Uuid::new_v4().to_string(),
            "http://127.0.0.1:39171/mcp".into(),
            "test-secret".into(),
        )
        .unwrap(),
    );
    // Fixture identity is taken from the durable ledger.
    assert!(svc.is_err());
    let bus = Bus::open_in(&dir).unwrap();
    let sid = bus.service_id().unwrap();
    let svc = ChatService::new(
        bus,
        StoreRoots::default(),
        ServiceConfig::new(
            dir.canonicalize().unwrap(),
            sid,
            uuid::Uuid::new_v4().to_string(),
            "http://127.0.0.1:39171/mcp".into(),
            "test-secret".into(),
        )
        .unwrap(),
    )
    .unwrap();
    let client = chat_http::client(&svc).await;
    let room = client
        .call(
            "open",
            json!({"name":"cli","request_id":uuid::Uuid::new_v4().to_string()}),
        )
        .await
        .unwrap();
    let member=client.call("join",json!({"room_id":room["room_id"],"harness":"pi","role":"peer","request_id":uuid::Uuid::new_v4().to_string()})).await.unwrap();
    let args = json!({"room_id":room["room_id"],"member_handle":member["member_handle"]});
    let cmd = chat::DomainCommand {
        operation: "read".into(),
        arguments: args.clone(),
        json: true,
        output: None,
    };
    assert!(
        chat::execute(&client, &cmd, &mut Broken, &mut Vec::new())
            .await
            .is_err()
    );
    let pending = client.call("read", args.clone()).await.unwrap();
    let mut out = Vec::new();
    chat::execute(&client, &cmd, &mut out, &mut Vec::new())
        .await
        .unwrap();
    let rendered: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(rendered["batch_id"], pending["batch_id"]);
    let after = client.call("read", args).await.unwrap();
    assert_ne!(after["batch_id"], pending["batch_id"]);
    let mut escaped = Vec::new();
    chat::write_value(&mut escaped, &json!({"text":"a\u{1b}\u{202e}b"}), true).unwrap();
    assert!(!escaped.contains(&0x1b));
    assert!(!String::from_utf8_lossy(&escaped).contains('\u{202e}'));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&escaped).unwrap()["text"],
        "a\u{1b}\u{202e}b"
    );
    client.close().await;
    svc.finish_shutdown().await;
}

/// A service that cannot start says why: the parent reports the child's own error, not a
/// generic "failed before readiness".
#[test]
fn a_service_that_fails_to_start_reports_its_own_reason() {
    let root = scratch().join("data");
    let paths = lifecycle::Paths::resolve(&root, &StoreRoots::default()).unwrap();
    security::create_private_directory(&paths.bus_dir).unwrap();
    security::atomic_write(&paths.bus_dir.join("config.json"), br#"{"port":0}"#).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(["chat", "start"])
        .env("MUKADE_DATA_DIR", &root)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("Invalid persisted chat port"), "{stderr}");
    assert!(
        !lifecycle::owner_active(&paths).unwrap(),
        "no service left running"
    );
}

/// A port the service used last that another program took is said by its own code, so the window
/// can offer a new one.
#[test]
fn a_taken_port_is_said_by_its_code() {
    let root = scratch().join("data");
    let paths = lifecycle::Paths::resolve(&root, &StoreRoots::default()).unwrap();
    security::create_private_directory(&paths.bus_dir).unwrap();
    let taken = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    security::atomic_write(
        &paths.bus_dir.join("config.json"),
        format!(r#"{{"port":{port}}}"#).as_bytes(),
    )
    .unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(["chat", "start"])
        .env("MUKADE_DATA_DIR", &root)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("port_unavailable: "), "{stderr}");
    assert!(
        !lifecycle::owner_active(&paths).unwrap(),
        "no service left running"
    );
}

/// A hook of an instance that was not launched into a room does nothing at all: no output, no
/// file, exit 0, so installing the hooks can never disturb a harness.
#[test]
fn a_hook_outside_a_room_prints_nothing_and_writes_nothing() {
    use std::io::Write as _;
    let root = scratch().join("never-made");
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(["chat", "hook", "claude_code", "stop"])
        .env("MUKADE_DATA_DIR", &root)
        .env_remove("MUKADE_CHAT_ROOM_ID")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // It need not read what the harness sends: it may have exited before the write.
    if let Err(error) = child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"s1"}"#)
    {
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe, "{error}");
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
    assert!(!root.exists());
}

/// A hook that cannot reach the service still exits 0 and says why on stderr.
#[test]
fn a_hook_without_a_service_says_why_and_lets_the_harness_go_on() {
    use std::io::Write as _;
    let root = scratch().join("data");
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(["chat", "hook", "claude_code", "prompt"])
        .env("MUKADE_DATA_DIR", &root)
        .env("MUKADE_CHAT_ROOM_ID", "r1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"s1"}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("mukade chat hook"));
}

#[test]
fn launch_takes_the_room_and_passes_the_rest_to_the_harness() {
    let parsed = chat::parse(
        &[
            "launch",
            "claude_code",
            "--room",
            "design",
            "--role",
            "lead",
            "--listen",
            "120",
            "--",
            "-p",
            "--model",
            "haiku",
        ]
        .map(String::from),
    )
    .unwrap();
    let chat::Command::Launch(launch) = parsed else {
        panic!("{parsed:?}")
    };
    assert_eq!(launch.room, "design");
    assert_eq!(launch.role, "lead");
    assert_eq!(launch.listen, 120);
    assert_eq!(launch.start, chat::StartTurn::Manual);
    assert_eq!(launch.harness_args, ["-p", "--model", "haiku"]);
    for bad in [
        &["launch", "claude_code"][..],
        &["launch", "claude_code", "--room", "r", "--role", "boss"],
        &["launch", "claude_code", "--room", "r", "--listen", "99999"],
        &["launch", "claude_code", "--room", "r", "stray"],
        &[
            "launch",
            "codex",
            "--room",
            "r",
            "--start-now",
            "--wait-for-mention",
        ],
        &["hook", "claude_code", "lunch"],
    ] {
        let bad: Vec<String> = bad.iter().map(|a| a.to_string()).collect();
        assert!(chat::parse(&bad).is_err(), "{bad:?}");
    }
}

/// A data folder that is a link to a folder elsewhere. Only where a link needs no privilege to
/// make (not Windows).
#[cfg(unix)]
fn data_folder_link() -> Option<PathBuf> {
    let elsewhere = scratch().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let link = scratch().join("link");
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    Some(link)
}

#[cfg(not(unix))]
fn data_folder_link() -> Option<PathBuf> {
    None
}

/// A data folder the chat refuses (inside a project, or a link) is one refusal on every chat
/// command that needs the folder, `endpoints` and `remote` included: its own code, its message,
/// exit 2, and nothing created.
#[test]
fn a_refused_data_folder_is_one_refusal_on_every_chat_command() {
    let project = scratch().join("project");
    std::fs::create_dir_all(project.join(".git")).unwrap();
    let inside = project.join("data");
    let refused = std::iter::once((
        inside.clone(),
        "data_folder_refused: Chat data directory is inside a project; set an external MUKADE_DATA_DIR",
    ))
    .chain(data_folder_link().map(|link| {
        (
            link,
            "data_folder_refused: Cannot safely access chat storage; select an owned local MUKADE_DATA_DIR outside projects and native stores",
        )
    }));
    for (data, said) in refused {
        for args in [
            vec!["chat", "status"],
            vec!["chat", "start"],
            vec!["chat", "stop"],
            vec!["chat", "rooms"],
            vec!["chat", "launch", "claude_code", "--room", "r"],
            vec!["chat", "endpoints"],
            vec!["chat", "endpoints", "remove", "nothing"],
            vec!["chat", "remote", "somewhere", "--room", "r"],
        ] {
            let out = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
                .args(&args)
                .env("MUKADE_DATA_DIR", &data)
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
            assert_eq!(stderr.trim(), said, "{args:?}");
            assert!(out.stdout.is_empty(), "{args:?}");
        }
    }
    assert!(!inside.exists(), "nothing created inside the project");
}

/// Only a harness with an adapter is launched; another is refused before the service starts, and
/// the refusal points at what works for it. Neither of these two has an MCP configuration mukade
/// writes (`chat connect` refuses them too), so the refusal sends them to the operations by hand.
#[test]
fn launching_a_harness_without_an_adapter_starts_nothing() {
    let root = scratch().join("data");
    let server = mukade::chat::connect::Server {
        endpoint: String::new(),
        token: String::new(),
        service_id: String::new(),
    };
    for harness in ["antigravity_ide", "vscode_copilot"] {
        let id: mukade::HarnessId = harness.parse().unwrap();
        assert!(
            mukade::chat::connect::target_of(id, &mukade::catalog::Vars::from_env(), &server)
                .is_err(),
            "{harness}: chat connect refuses it"
        );
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
            .args(["chat", "launch", harness, "--room", "r"])
            .env("MUKADE_DATA_DIR", &root)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{harness}: {stderr}");
        assert_eq!(
            stderr.trim(),
            format!(
                "unsupported: {harness} has no chat adapter yet, and mukade writes no MCP \
                 configuration for it: it takes part by hand, with mukade chat join, send and \
                 wait (mukade chat --help)"
            ),
            "{harness}"
        );
        assert!(!stderr.contains("chat connect"), "{harness}: {stderr}");
        assert!(!root.join("bus").join("instance.json").exists());
    }
}

/// `chat trust` touches only a harness that needs it: Claude Code, OpenCode and Pi run their kit
/// as it is, a harness without an adapter is refused, and none of them starts a service.
#[test]
fn trust_is_answered_without_a_service_for_a_harness_that_needs_none() {
    let root = scratch().join("data");
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
            .args(args)
            .env("MUKADE_DATA_DIR", &root)
            .output()
            .unwrap()
    };
    let out = run(&["chat", "trust", "claude_code"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["status"], "not_needed", "{report}");

    for harness in ["opencode", "pi"] {
        let out = run(&["chat", "trust", harness]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["status"], "not_needed", "{report}");
    }

    let out = run(&["chat", "trust", "antigravity_ide"]);
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stderr).contains("no chat adapter"));
    assert!(!root.join("bus").join("instance.json").exists());

    // A Codex that cannot be started is named, with the reason.
    let missing = scratch().join("no-codex");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(["chat", "trust", "codex", "--dry-run"])
        .env("MUKADE_DATA_DIR", &root)
        .env("MUKADE_CODEX_EXE", &missing)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_ne!(out.status.code(), Some(0), "{said}");
    assert!(
        said.contains("the harness server could not be started: ")
            && said.contains(missing.to_str().unwrap()),
        "{said}"
    );

    for bad in [
        vec!["chat", "trust"],
        vec!["chat", "trust", "codex", "--yes"],
        vec!["chat", "trust", "codex", "pi"],
        vec!["chat", "trust", "nobody"],
    ] {
        let bad: Vec<String> = bad.iter().map(|a| a.to_string()).collect();
        assert!(chat::parse(&bad[1..]).is_err(), "{bad:?}");
    }
}

/// A reader that closes the output early (`mukade chat endpoints | head -1`) has what it wanted:
/// the command ends there, with no message and exit 0, on the commands that need no service and
/// on those that reach the service's folder.
#[test]
fn a_closed_output_ends_a_chat_command_quietly() {
    let root = scratch().join("data");
    let isolated = support::scratch(mukade::HarnessId::Pi, "chat-closed-output");
    let data = root.to_str().unwrap();
    for args in [
        &["chat", "--help"][..],
        &["chat", "tools"],
        &["chat", "trust", "claude_code"],
        &["chat", "status"],
        #[cfg(feature = "remote")]
        &["chat", "endpoints"],
    ] {
        let (code, stderr) =
            support::cli_closed_output(&isolated, args, &[("MUKADE_DATA_DIR", data)]);
        assert_eq!(code, Some(0), "{args:?}: {stderr}");
        assert_eq!(stderr, "", "{args:?}");
    }
    assert!(!root.join("bus").join("instance.json").exists());
}

/// Run mukade and collect its output, failing (not hanging) when the output never closes.
fn run_capturing(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    let child = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(args)
        .env("MUKADE_DATA_DIR", root)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    match rx.recv_timeout(std::time::Duration::from_secs(30)) {
        Ok(output) => output.unwrap(),
        Err(_) => {
            // Whatever holds the pipe is the service: stop it so the suite does not leak it.
            let _ = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
                .args(["chat", "stop"])
                .env("MUKADE_DATA_DIR", root)
                .output();
            panic!("mukade {args:?}: its output never closed");
        }
    }
}

/// A script that captures `chat start` gets its answer: the background service does not hold
/// the caller's output open. And `chat stop` answers once the service's process is gone, so the
/// data folder can be removed right after it.
#[test]
fn start_can_be_captured_and_after_stop_the_folder_can_be_removed() {
    let root = scratch().join("data");
    let started = run_capturing(&root, &["chat", "start"]);
    assert!(
        started.status.success(),
        "{}",
        String::from_utf8_lossy(&started.stderr)
    );
    assert!(String::from_utf8_lossy(&started.stdout).contains("\"running\""));
    let opened = run_capturing(&root, &["chat", "open", "--name", "r"]);
    assert!(
        opened.status.success(),
        "{}",
        String::from_utf8_lossy(&opened.stderr)
    );
    let stopped = run_capturing(&root, &["chat", "stop"]);
    assert!(
        stopped.status.success(),
        "{}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    std::fs::remove_dir_all(&root).expect("nothing of the service holds its files any more");
}

/// A service that has run with hooked sessions starts again. The hooks keep their state in the
/// service's own `bus/adapters/<harness>/` folder, and a launch that was killed leaves its kit
/// folder there: the next start accepts both, keeps them, and they stay private.
#[test]
fn the_service_starts_again_after_hooked_sessions() {
    use std::io::Write as _;
    let root = scratch().join("data");
    let run = |args: &[&str]| {
        let out = run_capturing(&root, args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    run(&["chat", "start"]);
    let room = run(&["chat", "open", "--name", "hooked"]);
    let id = room["room_id"].as_str().unwrap().to_string();
    let mut hook = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
        .args(["chat", "hook", "claude_code", "prompt"])
        .env("MUKADE_DATA_DIR", &root)
        .env("MUKADE_CHAT_ROOM_ID", &id)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    hook.stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"s1"}"#)
        .unwrap();
    let out = hook.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    let bus = root.join("bus");
    let state = bus.join("adapters").join("claude_code").join("s1.json");
    assert!(
        state.exists(),
        "the hook joined: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // What a launch killed before it could clean up leaves behind, written as a launch writes it.
    let kit = bus
        .join("adapters")
        .join("claude_code")
        .join("launch-killed");
    let plugin = kit.join(".claude-plugin").join("plugin.json");
    security::create_private_directory(plugin.parent().unwrap()).unwrap();
    security::atomic_write(&plugin, b"{}").unwrap();
    run(&["chat", "stop"]);

    let again = run(&["chat", "start"]);
    assert_eq!(again["status"], "running");
    for dir in [
        bus.join("adapters"),
        bus.join("adapters").join("claude_code"),
        kit.clone(),
        plugin.parent().unwrap().to_path_buf(),
    ] {
        security::verify_directory(&dir).unwrap();
    }
    for file in [&state, &plugin] {
        security::verify_file(file).unwrap();
    }
    assert!(
        mukade::chat::adapter::state_of(&bus, "claude_code", "s1")
            .unwrap()
            .is_some(),
        "the session's state is kept"
    );
    run(&["chat", "stop"]);
    std::fs::remove_dir_all(&root).unwrap();
}

/// What Mukade keeps in its adapters folder is still held to the folder's rules: a junction there
/// stops the start, and the error names the entry instead of sending the user to another folder.
#[cfg(windows)]
#[test]
fn a_junction_in_the_adapters_folder_stops_the_start_and_is_named() {
    let root = scratch();
    let paths = lifecycle::Paths::resolve(&root.join("data"), &StoreRoots::default()).unwrap();
    let harness = paths.bus_dir.join("adapters").join("claude_code");
    security::create_private_directory(&harness).unwrap();
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let link = harness.join("launch-linked");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&elsewhere)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let error = match lifecycle::Owner::acquire(&paths) {
        Err(e) => e,
        Ok(_) => panic!("a junction in the adapters folder is refused"),
    };
    assert!(error.message.contains("launch-linked"), "{}", error.message);
    assert!(
        !error
            .message
            .contains("select an owned local MUKADE_DATA_DIR"),
        "{}",
        error.message
    );
    std::fs::remove_dir(&link).unwrap();
}

/// An entry Mukade does not know in its bus folder still stops the start, and is named.
#[test]
fn an_unknown_folder_in_the_bus_folder_stops_the_start_and_is_named() {
    let root = scratch();
    let paths = lifecycle::Paths::resolve(&root.join("data"), &StoreRoots::default()).unwrap();
    security::create_private_directory(&paths.bus_dir.join("stranger")).unwrap();
    let error = match lifecycle::Owner::acquire(&paths) {
        Err(e) => e,
        Ok(_) => panic!("an unknown folder in bus is refused"),
    };
    assert!(error.message.contains("stranger"), "{}", error.message);
}

/// The host's operations through the real binary: it reads its own credential, which differs from
/// the one every agent is given, and what it creates is marked.
#[test]
fn the_host_command_line_uses_its_own_credential() {
    let root = scratch().join("data");
    let run = |args: &[&str]| {
        let out = run_capturing(&root, args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    run(&["chat", "start"]);
    let bus = root.join("bus");
    let member = std::fs::read_to_string(bus.join("credential")).unwrap();
    let host = std::fs::read_to_string(bus.join("host-credential")).unwrap();
    assert_eq!(host.len(), 64);
    assert_ne!(
        member, host,
        "an agent is never given the host's credential"
    );

    let room = run(&["chat", "open", "--name", "marked"]);
    let id = room["room_id"].as_str().unwrap();
    let joined = run(&[
        "chat",
        "join",
        "--room-id",
        id,
        "--harness",
        "shinatama",
        "--role",
        "peer",
        "--name",
        "shinatama",
        "--host",
    ]);
    assert_eq!(joined["host"], true);
    let listed = run(&["chat", "members", "--room-id", id]);
    assert_eq!(listed["items"][0]["host"], true);
    run(&["chat", "stop"]);
    std::fs::remove_dir_all(&root).unwrap();
}

/// A `hermes` that answers the four commands `chat trust hermes` runs as Hermes 1.0.0 does, and
/// writes down every call: `config get` prints a list as `- name` lines, or that the key is not set.
/// A Python startup warning on stderr must not become part of a successful list.
#[cfg(unix)]
const FAKE_HERMES: &str = r#"#!/bin/sh
printf '%s\n' "$*" >> "$HERMES_HOME/calls.log"
echo "RequestsDependencyWarning: unsupported dependency version" >&2
case "$1 $2 $3" in
  "config get plugins.enabled")
    if [ -f "$HERMES_HOME/enabled" ]; then printf '  - other\n  - mukade_chat\n'
    else echo "Config key not set: plugins.enabled" >&2; exit 1; fi ;;
  "config get terminal.client_env_passthrough")
    if [ -f "$HERMES_HOME/passed" ]; then cat "$HERMES_HOME/passed"; else printf '  - MY_TOOL\n'; fi ;;
  "plugins enable mukade_chat") : > "$HERMES_HOME/enabled" ;;
  "config set terminal.client_env_passthrough")
    printf '%s\n' "$4" | sed -e 's/^\[//' -e 's/\]$//' | tr ',' '\n' | sed 's/^/  - /' > "$HERMES_HOME/passed" ;;
  "config set plugins.entries.mukade_chat.allow_gateway_injection") ;;
  *) echo "unexpected: $*" >&2; exit 3 ;;
esac
"#;

/// `chat trust hermes` installs mukade's plugin in Hermes's home and enables it with Hermes's own
/// commands, keeping the names Hermes already passed through; a dry run writes nothing, and
/// trusting again changes nothing.
#[cfg(unix)]
#[test]
fn trust_installs_the_hermes_plugin_with_hermes_own_commands() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch();
    let home = root.join("hermes home");
    std::fs::create_dir_all(&home).unwrap();
    let fake = root.join("hermes");
    std::fs::write(&fake, FAKE_HERMES).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let trust = |extra: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_mukade"))
            .args(["chat", "trust", "hermes"])
            .args(extra)
            .env("MUKADE_DATA_DIR", root.join("data"))
            .env("HERMES_HOME", &home)
            .env("MUKADE_HERMES_EXE", &fake)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()
    };
    let plugin = home.join("plugins").join("mukade_chat");
    let names = [
        "MUKADE_DATA_DIR",
        "MUKADE_CHAT_ROOM_ID",
        "MUKADE_CHAT_ROLE",
        "MUKADE_CHAT_LISTEN",
        "MUKADE_CHAT_MAX_WAKES",
        "MUKADE_CHAT_LAUNCH_ID",
    ];

    let planned = trust(&["--dry-run"]);
    assert_eq!(planned["status"], "dry_run", "{planned}");
    assert_eq!(planned["passthrough_added"], json!(names));
    assert!(!plugin.exists(), "a dry run writes nothing");

    let report = trust(&[]);
    assert_eq!(report["status"], "trusted", "{report}");
    assert_eq!(report["enabled"], false);
    assert_eq!(
        report["written"],
        json!(["__init__.py", "plugin.yaml", "mukade.json"])
    );
    assert_eq!(
        std::fs::read_to_string(plugin.join("__init__.py")).unwrap(),
        include_str!("../src/chat/kits/hermes.py")
    );
    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(plugin.join("mukade.json")).unwrap()).unwrap();
    assert_eq!(config["harness"], "hermes");
    assert!(
        config["exe"].as_str().unwrap().ends_with("mukade"),
        "{config}"
    );
    let passed = std::fs::read_to_string(home.join("passed")).unwrap();
    let expected: String = std::iter::once("MY_TOOL")
        .chain(names)
        .map(|name| format!("  - {name}\n"))
        .collect();
    assert_eq!(passed, expected, "the names already there are kept");
    let calls = std::fs::read_to_string(home.join("calls.log")).unwrap();
    assert!(calls.contains("plugins enable mukade_chat\n"), "{calls}");
    assert!(
        calls.contains("config set plugins.entries.mukade_chat.allow_gateway_injection true\n"),
        "{calls}"
    );

    let again = trust(&[]);
    assert_eq!(again["written"], json!([]), "{again}");
    assert_eq!(again["enabled"], true);
    assert_eq!(again["passthrough_added"], json!([]));
    let calls = std::fs::read_to_string(home.join("calls.log")).unwrap();
    assert_eq!(calls.matches("plugins enable").count(), 1, "{calls}");
    assert_eq!(
        calls
            .matches("config set terminal.client_env_passthrough")
            .count(),
        1,
        "{calls}"
    );
}
