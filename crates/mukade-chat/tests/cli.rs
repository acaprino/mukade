//! `mukade-chat` as a program: an operation alone is `chat <operation>`, what `mukade` hands over
//! is taken whole, and `--serve` answers the window's requests, the chat's included.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A data folder and a home of this test's own: no chat service of the machine is asked.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("mukade-chat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("home")).unwrap();
    folder
}

fn mukade_chat(folder: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mukade-chat"))
        .args(args)
        .env("MUKADE_DATA_DIR", folder.join("data"))
        .env("HOME", folder.join("home"))
        .env("USERPROFILE", folder.join("home"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mukade-chat starts");
    let _ = child
        .stdin
        .take()
        .expect("piped")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("mukade-chat ends")
}

/// The lines a successful run printed.
fn lines(out: &Output) -> Vec<String> {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn an_operation_alone_is_a_chat_operation_and_the_whole_form_is_the_same() {
    let folder = folder("operation");
    let short = lines(&mukade_chat(&folder, &["status"], ""));
    let whole = lines(&mukade_chat(&folder, &["chat", "status"], ""));
    assert_eq!(short, whole);
    assert!(short[0].contains(r#""status":"stopped""#), "{}", short[0]);

    let unknown = mukade_chat(&folder, &["sessions"], "");
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("unknown chat command sessions"),
        "{}",
        String::from_utf8_lossy(&unknown.stderr)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn what_mukade_hands_over_is_taken_whole() {
    let folder = folder("handed");
    // `ask remote` and `models remote` are refused for want of the endpoint (exit 2): with `chat`
    // put before them they would be unknown chat commands (exit 1).
    for args in [
        &["ask", "remote", "hello", "--endpoint", "none"][..],
        &["models", "remote", "--endpoint", "none"][..],
    ] {
        let out = mukade_chat(&folder, args, "");
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {said}");
        assert!(said.contains("no endpoint named none"), "{args:?}: {said}");
    }
    // `endpoints` is the same list with and without `chat` before it.
    assert!(
        mukade_chat(&folder, &["endpoints", "list"], "")
            .status
            .success()
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn serve_names_the_protocol_and_answers_the_chat() {
    let folder = folder("serve");
    let answered = lines(&mukade_chat(
        &folder,
        &["--serve"],
        "{\"id\":1,\"op\":\"chat_status\",\"args\":{}}\n",
    ));
    assert!(
        answered[0].contains(r#""schema":"mukade.serve/1""#),
        "{}",
        answered[0]
    );
    assert!(
        answered[1].starts_with(r#"{"id":1,"ok":true,"result":{"state":"stopped""#),
        "{}",
        answered[1]
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// The service the window starts and stops is reaped by `--serve`, which runs as long as the
/// window: no defunct process is left after a stop.
#[cfg(target_os = "linux")]
#[test]
fn a_service_the_window_stops_leaves_no_defunct_process() {
    use std::io::{BufRead, BufReader};
    let folder = folder("reaped");
    let home = folder.join("home");
    let mut serve = Command::new(env!("CARGO_BIN_EXE_mukade-chat"))
        .arg("--serve")
        .env("MUKADE_DATA_DIR", folder.join("data"))
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
        .env("CODEX_HOME", home.join(".codex"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("mukade-chat starts");
    let mut input = serve.stdin.take().expect("piped");
    let mut output = BufReader::new(serve.stdout.take().expect("piped")).lines();
    let mut ask = move |id: u32, op: &str| {
        writeln!(input, "{{\"id\":{id},\"op\":\"{op}\",\"args\":{{}}}}").unwrap();
        loop {
            let line = output.next().expect("an answer").unwrap();
            if line.starts_with(&format!("{{\"id\":{id},")) {
                return line;
            }
        }
    };
    let started = ask(1, "chat_start");
    assert!(started.contains(r#""ok":true"#), "{started}");
    let stopped = ask(2, "chat_stop");
    assert!(stopped.contains(r#""status":"stopped""#), "{stopped}");

    // A child of `--serve` whose state is Z (`<pid> (<name>) <state> <parent pid> …`).
    let defunct = || {
        std::fs::read_dir("/proc")
            .unwrap()
            .filter_map(|entry| std::fs::read_to_string(entry.ok()?.path().join("stat")).ok())
            .filter(|stat| {
                let fields: Vec<&str> = stat
                    .rsplit_once(')')
                    .map_or("", |(_, rest)| rest)
                    .split_whitespace()
                    .collect();
                fields.first() == Some(&"Z")
                    && fields.get(1) == Some(&serve.id().to_string().as_str())
            })
            .collect::<Vec<_>>()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !defunct().is_empty() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let left = defunct();
    drop(ask);
    let _ = serve.wait();
    assert!(left.is_empty(), "{left:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn it_names_itself_and_tells_its_window_protocol_from_the_service() {
    let folder = folder("named");
    let identity = lines(&mukade_chat(&folder, &["--identity"], ""));
    assert!(
        identity[0].starts_with(r#"{"name":"mukade-chat","version":""#),
        "{}",
        identity[0]
    );
    for flag in ["--version", "-V"] {
        let version = lines(&mukade_chat(&folder, &[flag], ""));
        assert_eq!(
            version,
            [format!("mukade-chat {}", env!("CARGO_PKG_VERSION"))]
        );
    }
    let help = lines(&mukade_chat(&folder, &["--help"], "")).join("\n");
    assert!(help.starts_with("mukade-chat: "), "{help}");
    assert!(help.contains("mukade-chat --serve"), "{help}");
    assert!(help.contains("mukade chat start"), "{help}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// What the release runs: `chat launch` inside mukade-chat writes hooks that name mukade-chat, and
/// that command line, run as the harness runs it, joins the room. A stand-in Claude Code keeps the
/// kit's hooks and the room's variables; the hook is then run with its input.
#[cfg(unix)]
#[test]
fn a_launch_writes_hooks_that_run_mukade_chat_and_join_the_room() {
    use std::os::unix::fs::PermissionsExt;
    let folder = folder("launch");
    let claude = folder.join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\ncp \"$2/hooks/hooks.json\" \"$KEPT/hooks.json\"\nenv | grep '^MUKADE_' > \"$KEPT/env\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let home = folder.join("home");
    let run = |program: &str, args: &[&str], vars: &[(String, String)], input: &str| {
        let mut child = Command::new(program)
            .args(args)
            .env("MUKADE_DATA_DIR", folder.join("data"))
            .env("HOME", &home)
            .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
            .env("CODEX_HOME", home.join(".codex"))
            .env("MUKADE_CLAUDE_EXE", &claude)
            .env("KEPT", &folder)
            .envs(vars.iter().cloned())
            .current_dir(&home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("it starts");
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().expect("it ends")
    };
    let cli = env!("CARGO_BIN_EXE_mukade-chat");
    let launched = run(cli, &["launch", "claude_code", "--room", "r"], &[], "");
    let hooks: serde_json::Value = std::fs::read_to_string(folder.join("hooks.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let command = hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let vars: Vec<(String, String)> = std::fs::read_to_string(folder.join("env"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let hook = run("sh", &["-c", &command], &vars, r#"{"session_id":"s1"}"#);
    let stopped = run(cli, &["stop"], &[], "");
    assert!(
        launched.status.success(),
        "{}",
        String::from_utf8_lossy(&launched.stderr)
    );
    assert_eq!(
        command,
        format!("\"{cli}\" chat hook claude_code session-start")
    );
    let said = String::from_utf8_lossy(&hook.stdout);
    assert!(
        hook.status.success() && said.contains("[mukade chat] You are"),
        "{said}\n{}",
        String::from_utf8_lossy(&hook.stderr)
    );
    assert!(stopped.status.success());
    let _ = std::fs::remove_dir_all(&folder);
}

/// The desktop launch is addressable before Claude starts. Its first hook takes over the
/// original member and the messages staged by the launcher. Read launch states the way
/// the desktop does, through the JSON-lines service.
#[cfg(unix)]
#[test]
fn a_launch_joins_before_the_first_mention_and_hands_it_to_the_same_member() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Child;
    use std::time::{Duration, Instant};

    struct Run<'a> {
        folder: &'a Path,
        child: Option<Child>,
    }
    impl Drop for Run<'_> {
        fn drop(&mut self) {
            if let Some(child) = &mut self.child {
                let _ = child.kill();
                let _ = child.wait();
            }
            let _ = mukade_chat(self.folder, &["stop"], "");
            let _ = std::fs::remove_dir_all(self.folder);
        }
    }

    let folder = folder("mention");
    let mut run = Run {
        folder: &folder,
        child: None,
    };
    let home = folder.join("home");
    let claude = folder.join("claude");
    std::fs::write(
        &claude,
        r#"#!/bin/sh
set -eu
echo started >> "$HOME/starts"
test "$1" = --plugin-dir
test -n "$3"
snapshot() {
    printf '{"id":1,"op":"chat_members","args":{"room_id":"%s"}}\n' "$MUKADE_CHAT_ROOM_ID" |
        "$CHAT_CLI" --serve > "$HOME/$1"
}
snapshot before-hook
case "$*" in *direct-ping*) exit 42 ;; esac
"$CHAT_CLI" chat hook claude_code session-start > "$HOME/hook" <<'EOF'
{"session_id":"fresh"}
EOF
snapshot after-hook
case "$FAKE_EXIT" in
    fail) exit 42 ;;
    signal) kill -KILL "$$" ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let call = |args: &[&str]| {
        let reply = lines(&mukade_chat(&folder, args, "")).join("\n");
        serde_json::from_str::<serde_json::Value>(&reply).unwrap()
    };
    call(&["start"]);
    let room = call(&["open", "--name", "r"]);
    let id = room["room_id"].as_str().unwrap();
    let host = call(&[
        "join",
        "--room-id",
        id,
        "--harness",
        "host",
        "--role",
        "lead",
        "--name",
        "pm",
        "--host",
    ]);
    let handle = host["member_handle"].as_str().unwrap();
    let desktop_members = |response: &str| {
        let line = response.lines().nth(1).expect("reply after serve header");
        let mut reply: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(reply["ok"], true, "{reply}");
        reply["result"].take()
    };
    let members = || {
        let ask = serde_json::json!({"id":1, "op":"chat_members", "args":{"room_id":id}});
        let response = lines(&mukade_chat(&folder, &["--serve"], &format!("{ask}\n")));
        desktop_members(&response.join("\n"))
    };
    let wait_for = |index: usize, state: &str| {
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            let list = members();
            let member = &list["items"][index];
            if member["launch_state"] == state {
                break member.clone();
            }
            assert!(Instant::now() < deadline, "expected {state}, got {member}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let send = |text: &str| {
        call(&[
            "send",
            "--room-id",
            id,
            "--member-handle",
            handle,
            "--text",
            text,
        ])
    };
    let cli = env!("CARGO_BIN_EXE_mukade-chat");
    let launch = |mode: &str, outcome: &str| {
        Command::new(cli)
            .args(["launch", "claude_code", "--room", "r", "--role", "lead"])
            .args(["--listen", "300", mode])
            .env("MUKADE_DATA_DIR", folder.join("data"))
            .env("HOME", &home)
            .env("MUKADE_CLAUDE_EXE", &claude)
            .env("CHAT_CLI", cli)
            .env("FAKE_EXIT", outcome)
            .current_dir(&home)
            .stdin(Stdio::null())
            .spawn()
            .unwrap()
    };
    let wait_exit = |child: &mut Child| {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "launcher did not exit");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    // History longer than a delivery page must not hide the first mention.
    send(&"old history ".repeat(800));
    let child = run.child.insert(launch("--wait-for-mention", "ok"));
    let agent = wait_for(1, "waiting");
    assert_eq!(agent["harness"], "claude_code");
    assert!(agent["left_at"].is_null());
    let name = agent["name"].as_str().unwrap();
    send("plain-line");
    send("@pm self-ping");
    std::thread::sleep(Duration::from_millis(500));
    assert!(!home.join("starts").exists(), "started without a mention");
    let directed = send(&format!("@{name} direct-ping"));
    assert_eq!(
        directed["event"]["recipient_ids"],
        serde_json::json!([agent["member_id"]])
    );
    assert!(wait_exit(child).success());
    let starts = std::fs::read_to_string(home.join("starts")).unwrap();
    assert_eq!(starts, "started\n");
    let hook: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.join("hook")).unwrap()).unwrap();
    let text = hook["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(text.contains(&format!("You are {name}, a lead")));
    assert!(text.contains("plain-line") && text.contains("@pm self-ping"));
    assert!(text.contains(&format!("pm (to you): @{name} direct-ping")));
    let after = members();
    assert_eq!(after["items"].as_array().unwrap().len(), 2);
    assert_eq!(after["items"][1]["member_id"], agent["member_id"]);
    assert!(after["items"][1]["left_at"].is_string());
    assert_eq!(after["items"][1]["launch_state"], "exited");
    assert!(
        !folder
            .join("data/bus/adapters/claude_code/fresh.json")
            .exists(),
        "a manual resume must not inherit the departed member's handle"
    );

    // The default starts without any new message. Its membership precedes even SessionStart.
    let now = run.child.insert(launch("--start-now", "ok"));
    assert!(wait_exit(now).success());
    let snapshot = |file: &str| desktop_members(&std::fs::read_to_string(home.join(file)).unwrap());
    let before = snapshot("before-hook");
    assert_eq!(before["items"].as_array().unwrap().len(), 3);
    assert_eq!(before["items"][2]["launch_state"], "starting");
    let active = snapshot("after-hook");
    assert_eq!(active["items"][2]["launch_state"], "active");
    assert_eq!(
        active["items"][2]["member_id"],
        before["items"][2]["member_id"]
    );
    let name = before["items"][2]["name"].as_str().unwrap();
    assert!(
        std::fs::read_to_string(home.join("hook"))
            .unwrap()
            .contains(&format!("You are {name},"))
    );
    assert_eq!(members()["items"].as_array().unwrap().len(), 3);

    // The launcher cannot leave for itself after SIGKILL. The service must retire it.
    let waiting = run.child.insert(launch("--wait-for-mention", "ok"));
    let lost = wait_for(3, "waiting");
    waiting.kill().unwrap();
    assert!(!waiting.wait().unwrap().success());
    let retired = wait_for(3, "interrupted");
    assert_eq!(retired["member_id"], lost["member_id"]);
    assert!(retired["left_at"].is_string());
    let message = send(&format!("@{} still here?", lost["name"].as_str().unwrap()));
    assert_eq!(message["event"]["recipient_ids"], serde_json::json!([]));

    // An error exit is distinct from a signal that kills the harness.
    for (outcome, state) in [("fail", "failed"), ("signal", "interrupted")] {
        let index = members()["items"].as_array().unwrap().len();
        let status = wait_exit(run.child.insert(launch("--start-now", outcome)));
        assert!(!status.success());
        if outcome == "fail" {
            assert_eq!(status.code(), Some(42));
        }
        assert!(wait_for(index, state)["left_at"].is_string());
    }

    // Rejoining rotates the handle. The departing old launcher must leave the new one alone.
    let index = members()["items"].as_array().unwrap().len();
    let old = run.child.insert(launch("--wait-for-mention", "ok"));
    let original = wait_for(index, "waiting");
    let member_id = original["member_id"].as_str().unwrap();
    call(&["rejoin", "--room-id", id, "--member-id", member_id]);
    let _ = wait_exit(old);
    let current = members();
    assert_eq!(current["items"][index]["member_id"], member_id);
    assert!(current["items"][index]["left_at"].is_null());
    let name = original["name"].as_str().unwrap();
    let message = send(&format!("@{name} rejoined"));
    assert_eq!(
        message["event"]["recipient_ids"],
        serde_json::json!([member_id])
    );
}

/// The vault's passphrase reaches nothing `mukade-chat` starts: a harness it asks finds no
/// `MUKADE_VAULT_PASSPHRASE` in its environment.
#[cfg(unix)]
#[test]
fn the_vault_passphrase_reaches_no_program_it_starts() {
    use std::os::unix::fs::PermissionsExt;
    let folder = folder("passphrase");
    let seen = folder.join("environment");
    let harness = folder.join("pi");
    std::fs::write(&harness, format!("#!/bin/sh\nenv > '{}'\n", seen.display())).unwrap();
    std::fs::set_permissions(&harness, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mukade-chat"))
        .args(["ask", "pi", "--timeout", "5", "hi"])
        .env("MUKADE_DATA_DIR", folder.join("data"))
        .env("HOME", folder.join("home"))
        .env("MUKADE_PI_EXE", &harness)
        .env("MUKADE_VAULT_PASSPHRASE", "correct horse battery")
        .stdin(Stdio::null())
        .output()
        .expect("mukade-chat runs");
    let environment = std::fs::read_to_string(&seen)
        .unwrap_or_else(|_| panic!("the harness ran: {}", String::from_utf8_lossy(&out.stderr)));
    assert!(environment.contains("HOME="), "{environment}");
    assert!(
        !environment.contains("MUKADE_VAULT_PASSPHRASE"),
        "{environment}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}
