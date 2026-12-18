//! `mukade serve` as the window uses it: the real binary, one JSON line a request, every store in
//! scratch. The forms of the answers are the window's (`apps/desktop/src/types.ts`).

mod support;

use mukade::model::HarnessId;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const CLAUDE_FIXTURE: &str = "c45db7bc-542c-4201-89de-b590c6fdb797";

/// A running `mukade serve` over the stores of `scratch`.
struct Serve {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
}

/// Every harness's store in its own folder of `scratch`: Claude Code's holds the fixture session.
fn stores(scratch: &Path) -> Vec<(&'static str, PathBuf)> {
    let project = scratch.join("claude").join("projects").join("p");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::copy(
        support::source_path(HarnessId::ClaudeCode),
        project.join(format!("{CLAUDE_FIXTURE}.jsonl")),
    )
    .unwrap();
    let folders = [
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
        ("XDG_DATA_HOME", "xdg"),
    ];
    folders
        .into_iter()
        .map(|(name, folder)| {
            let path = scratch.join(folder);
            let dir = if folder.ends_with(".db") {
                path.parent().unwrap().to_path_buf()
            } else {
                path.clone()
            };
            std::fs::create_dir_all(dir).unwrap();
            (name, path)
        })
        .collect()
}

impl Serve {
    fn start(scratch: &Path) -> (Self, Value) {
        Self::start_with(scratch, &[])
    }

    /// [`Serve::start`], with `overrides` set after the scratch stores.
    fn start_with(scratch: &Path, overrides: &[(&str, &str)]) -> (Self, Value) {
        let mut child = Command::new(support::BIN)
            .arg("serve")
            .envs(stores(scratch))
            .envs(overrides.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut serve = Self {
            child,
            input,
            output,
            next: 1,
        };
        let hello = serve.line();
        (serve, hello)
    }

    fn line(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|error| panic!("{error}: {line:?}"))
    }

    fn send(&mut self, op: &str, args: Value) -> u64 {
        let id = self.next;
        self.next += 1;
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{}", json!({"id": id, "op": op, "args": args})).unwrap();
        input.flush().unwrap();
        id
    }

    /// The whole answer to one request.
    fn answer(&mut self, op: &str, args: Value) -> Value {
        let id = self.send(op, args);
        let answer = self.line();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// The result of a request that must succeed.
    fn ask(&mut self, op: &str, args: Value) -> Value {
        let answer = self.answer(op, args);
        assert_eq!(answer["ok"], true, "{op}: {answer}");
        answer["result"].clone()
    }

    /// The error of a request that must fail.
    fn refusal(&mut self, op: &str, args: Value) -> Value {
        let answer = self.answer(op, args);
        assert_eq!(answer["ok"], false, "{op}: {answer}");
        answer["error"].clone()
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

#[test]
fn the_first_line_names_the_protocol_and_each_answer_its_request() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-hello");
    let (mut serve, hello) = Serve::start(&scratch);
    assert_eq!(hello["schema"], mukade::serve::SCHEMA);
    assert_eq!(hello["schema"], "mukade.serve/1");
    assert_eq!(hello["version"], env!("CARGO_PKG_VERSION"));
    let unknown = serve.refusal("fly", json!({}));
    assert_eq!(unknown["kind"], "refused");
    assert!(
        unknown["message"]
            .as_str()
            .unwrap()
            .contains("unknown operation fly")
    );
    let bad = serve.refusal("sessions", json!({"installation": 3}));
    assert_eq!(bad["kind"], "refused");
    assert!(bad["message"].as_str().unwrap().starts_with("sessions: "));
    // A line that is not a request is answered, with no id.
    writeln!(serve.input.as_mut().unwrap(), "hello?").unwrap();
    serve.input.as_mut().unwrap().flush().unwrap();
    let garbage = serve.line();
    assert_eq!(
        (garbage["id"].clone(), garbage["ok"].clone()),
        (Value::Null, json!(false))
    );
}

#[test]
fn the_window_lists_reads_and_exports_through_serve() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-read");
    let (mut serve, _) = Serve::start(&scratch);
    let listed = serve.ask("installations", json!({"scan": []}));
    let installations = listed["installations"].as_array().unwrap();
    assert_eq!(installations.len(), HarnessId::ALL.len());
    let claude = installations
        .iter()
        .find(|installation| installation["key"] == "claude_code")
        .unwrap();
    assert_eq!(
        (claude["count"].clone(), claude["destination"].clone()),
        (json!(1), json!(true))
    );
    let rows = serve.ask("sessions", json!({"installation": "claude_code"}));
    assert_eq!(rows[0]["id"], CLAUDE_FIXTURE);
    assert!(rows[0]["path"].as_str().unwrap().ends_with(".jsonl"));
    let one = json!({"installation": "claude_code", "id": CLAUDE_FIXTURE});
    let view = serve.ask(
        "transcript",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "turns": 1}),
    );
    assert_eq!(view["meta"]["harness"], "claude_code");
    assert!(view["total_turns"].as_u64().unwrap() >= 2);
    assert_eq!(
        view["hidden_turns"].as_u64().unwrap(),
        view["total_turns"].as_u64().unwrap() - 1
    );
    let page = serve.ask(
        "raw",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "offset": 0, "limit": 2}),
    );
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    assert!(
        serve
            .ask("session_stamp", one.clone())
            .as_str()
            .unwrap()
            .contains(':')
    );
    let options = serve.ask(
        "hop_options",
        json!({"source": "claude_code", "id": CLAUDE_FIXTURE}),
    );
    assert!(
        options["destinations"]
            .as_array()
            .is_some_and(|d| !d.is_empty())
    );
    assert_eq!(
        options["compactions"],
        json!(["none", "portable", "summary", "native"])
    );
    let to = scratch.join("out").join("doc.json");
    let exported = serve.ask(
        "export",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "to": to}),
    );
    assert!(exported["messages"].as_u64().unwrap() > 0);
    assert!(to.is_file());
    // Not a folder of a repository: the work is reported with the reason.
    let work = serve.ask("work", one.clone());
    assert!(work.get("folder").is_some(), "{work}");
    let harnesses = serve.ask("harness_inventory", json!({}));
    assert_eq!(harnesses.as_array().unwrap().len(), HarnessId::ALL.len());
    let scan = serve.ask("scan_folder", json!({"dir": scratch.join("out")}));
    assert_eq!(scan["found"], json!([]));
    let gone = serve.refusal(
        "transcript",
        json!({"installation": "nowhere", "id": "x", "turns": 0}),
    );
    assert_eq!(
        (gone["kind"].clone(), gone["exit_code"].clone()),
        (json!("not_found"), json!(2))
    );
}

#[cfg(unix)]
#[test]
fn the_reader_asks_once_without_tools_or_session_persistence() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-ask-reviewed");
    let fake = support::launcher(
        &scratch.join("bin"),
        "claude",
        "",
        r#"
if [ "$1" = "--version" ]; then echo 2.1.0; exit 0; fi
printf '%s\n' "$@" > "$CLAUDE_CONFIG_DIR/argv"
cat > "$CLAUDE_CONFIG_DIR/reviewed"
echo '{"type":"result","subtype":"success","result":"reviewed answer"}'
"#,
    );
    let (mut serve, _) =
        Serve::start_with(&scratch, &[("MUKADE_CLAUDE_EXE", fake.to_str().unwrap())]);
    let prompt = "visible text\nQuestion: what changed?";
    let answer = serve.ask(
        "ask_session",
        json!({"harness":"claude_code","prompt":prompt}),
    );
    assert_eq!(answer["text"], "reviewed answer");
    let config = scratch.join("claude");
    assert_eq!(
        std::fs::read_to_string(config.join("reviewed")).unwrap(),
        prompt
    );
    let args = std::fs::read_to_string(config.join("argv")).unwrap();
    assert!(args.contains("--tools\n\n") && args.contains("--strict-mcp-config"));
    assert!(args.contains("--no-session-persistence") && !args.contains("--resume"));
}

#[test]
fn the_reader_cannot_enable_tools_change_the_executable_or_resume_a_session() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-ask");
    let (mut serve, _) = Serve::start(&scratch);
    for args in [
        json!({"harness":"pi","prompt":"hello","no_tools":false}),
        json!({"harness":"pi","prompt":"hello","exe":"anything"}),
        json!({"harness":"pi","prompt":"hello","session":"original"}),
        json!({"harness":"codex","prompt":"partial tool exclusion"}),
        json!({"harness":"hermes","prompt":"retains sessions"}),
        json!({"harness":"deepseek_harness","prompt":"retains sessions"}),
        json!({"harness":"pi","prompt":"   "}),
        json!({"harness":"pi","prompt":"a".repeat(96*1024+1)}),
    ] {
        assert_eq!(serve.refusal("ask_session", args)["kind"], "refused");
    }
}

/// The window reads the stores `mukade harnesses` reads: a relative `OPENCODE_DB` is OpenCode's
/// own, under its data folder, not one beside the window's working folder.
#[test]
fn a_relative_opencode_db_is_read_where_opencode_keeps_it() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-relative-db");
    let (mut serve, _) = Serve::start_with(&scratch, &[("OPENCODE_DB", "rel.db")]);
    let harnesses = serve.ask("harness_inventory", json!({}));
    let opencode = harnesses
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["id"] == "opencode")
        .unwrap();
    let store = Path::new(opencode["store"].as_str().unwrap());
    assert!(store.is_absolute(), "{opencode}");
    assert!(
        store.ends_with(Path::new("opencode").join("rel.db")),
        "{opencode}"
    );
}

/// A real hop, fixture to fixture: the Claude Code fixture written into every other writable
/// harness's store in scratch, each with a receipt, a new id and a saved manifest; the ones that
/// need their own binary (none is installed here) refuse cleanly. Then a document imported into
/// Pi is listed there.
#[test]
fn a_fixture_session_hops_into_every_writable_harness_and_imports() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-hop");
    let (mut serve, _) = Serve::start(&scratch);
    serve.ask("installations", json!({"scan": []}));
    let typo = serve.refusal(
        "hop",
        json!({"args": {"source": "claude_code", "id": CLAUDE_FIXTURE, "dest": "pi",
            "compaction": "none", "without_tool": true}}),
    );
    assert!(
        typo["message"].as_str().unwrap().contains("without_tool"),
        "{typo}"
    );
    let options = serve.ask(
        "hop_options",
        json!({"source": "claude_code", "id": CLAUDE_FIXTURE}),
    );
    let mut written = Vec::new();
    let mut into_pi = None;
    for dest in options["destinations"].as_array().unwrap() {
        let args = json!({
            "source": "claude_code", "id": CLAUDE_FIXTURE, "dest": dest["key"],
            "compaction": "none", "dest_shell": "posix",
        });
        let answer = serve.answer("hop", json!({ "args": args }));
        if answer["ok"] == true {
            let receipt = &answer["result"];
            assert!(
                !receipt["dest_id"].as_str().unwrap().is_empty(),
                "{receipt}"
            );
            assert_eq!(receipt["dest_key"], dest["key"]);
            let manifest = receipt["manifest_path"].as_str().unwrap();
            assert!(Path::new(manifest).is_file(), "{manifest}");
            assert!(receipt.get("earlier").is_none(), "a first copy: {receipt}");
            if dest["key"] == "pi" {
                into_pi = Some(receipt["dest_id"].clone());
            }
            written.push(dest["label"].clone());
        } else {
            eprintln!("{} refused: {}", dest["label"], answer["error"]);
            assert_ne!(answer["error"]["kind"], "not_found", "{answer}");
        }
    }
    assert!(!written.is_empty(), "no destination took the hop");
    // The same unchanged session again into Pi: the receipt names the copy written before.
    let first = into_pi.expect("Pi took the hop");
    let again = serve.ask(
        "hop",
        json!({"args": {"source": "claude_code", "id": CLAUDE_FIXTURE, "dest": "pi",
            "compaction": "none", "dest_shell": "posix"}}),
    );
    assert_ne!(again["dest_id"], first);
    assert_eq!(again["earlier"]["dest_id"], first, "{again}");
    assert!(again.get("registry_error").is_none(), "{again}");
    // A summary stands for the branch the source resumes: it does not go with every branch.
    let refused = serve.refusal(
        "hop",
        json!({"args": {"source": "claude_code", "id": CLAUDE_FIXTURE, "dest": "claude_code",
            "compaction": "summary", "all_branches": true}}),
    );
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("every branch"),
        "{refused}"
    );

    let document = scratch.join("import.json");
    serve.ask(
        "export",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "to": document}),
    );
    // The hops wrote into Pi too: its listing is read again first.
    serve.ask("installations", json!({"scan": []}));
    let before = serve.ask("sessions", json!({"installation": "pi"}));
    let preview = scratch.join("preview.json");
    let mut clipped: Value = serde_json::from_slice(&std::fs::read(&document).unwrap()).unwrap();
    clipped["clipped"] = json!({"strings": 1});
    std::fs::write(&preview, serde_json::to_vec(&clipped).unwrap()).unwrap();
    let refused = serve.refusal("import", json!({"document": preview, "into": "pi"}));
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("clipped document"),
        "{refused}"
    );
    let receipt = serve.ask(
        "import",
        json!({"document": document, "into": "pi", "prompt": null}),
    );
    serve.ask("installations", json!({"scan": []}));
    let after = serve.ask("sessions", json!({"installation": "pi"}));
    let after = after.as_array().unwrap();
    assert_eq!(after.len(), before.as_array().unwrap().len() + 1);
    assert!(after.iter().any(|row| row["id"] == receipt["dest_id"]));
}

/// The window's end is the end of the input: the request it sent last is still answered, and the
/// process then ends by itself. A write the window started is finished whole.
#[test]
fn at_the_end_of_its_input_serve_finishes_what_it_was_asked_and_exits() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-eof");
    let (mut serve, _) = Serve::start(&scratch);
    let id = serve.send("installations", json!({"scan": []}));
    drop(serve.input.take());
    let answer = serve.line();
    assert_eq!(
        (answer["id"].clone(), answer["ok"].clone()),
        (json!(id), json!(true))
    );
    let status = serve.child.wait().unwrap();
    assert!(status.success(), "{status}");
}

#[test]
fn malformed_utf8_does_not_interrupt_an_accepted_import() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-invalid-utf8");
    let (mut serve, _) = Serve::start(&scratch);
    serve.ask("installations", json!({}));
    let document = scratch.join("import.json");
    serve.ask(
        "export",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "to": document}),
    );
    let id = serve.send("import", json!({"document": document, "into": "pi"}));
    let mut input = serve.input.take().unwrap();
    input.write_all(&[0xC3, b'\n']).unwrap();
    drop(input);

    let replies = [serve.line(), serve.line()];
    assert!(
        replies
            .iter()
            .any(|r| r["id"].is_null() && r["ok"] == false),
        "{replies:?}"
    );
    let written = replies.iter().find(|r| r["id"] == id).unwrap();
    assert_eq!(written["ok"], true, "{written}");
    assert!(Path::new(written["result"]["location"].as_str().unwrap()).is_file());
    assert!(serve.child.wait().unwrap().success());
}

#[test]
fn exporting_an_open_session_reads_its_latest_content() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-export-fresh");
    let (mut serve, _) = Serve::start(&scratch);
    serve.ask("installations", json!({}));
    let args = json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "turns": 0});
    let before = serve.ask("transcript", args);
    assert!(before.to_string().contains("H27-TOOLS"));

    let source = scratch.join(format!("claude/projects/p/{CLAUDE_FIXTURE}.jsonl"));
    let changed = std::fs::read_to_string(&source)
        .unwrap()
        .replace("H27-TOOLS", "UPDATED-TOOLS");
    std::fs::write(source, changed).unwrap();
    let to = scratch.join("export.json");
    serve.ask(
        "export",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "to": to}),
    );
    let exported = std::fs::read_to_string(to).unwrap();
    assert!(exported.contains("UPDATED-TOOLS"), "{exported}");
    assert!(!exported.contains("H27-TOOLS"));
}

#[test]
fn reloading_a_listing_refreshes_the_open_transcript() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-reload-transcript");
    let (mut serve, _) = Serve::start(&scratch);
    serve.ask("installations", json!({}));
    let args = json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "turns": 0});
    let before = serve.ask("transcript", args.clone());
    assert!(before.to_string().contains("H27-TOOLS"));

    let source = scratch.join(format!("claude/projects/p/{CLAUDE_FIXTURE}.jsonl"));
    let changed = std::fs::read_to_string(&source)
        .unwrap()
        .replace("H27-TOOLS", "UPDATED-TOOLS");
    std::fs::write(source, changed).unwrap();
    serve.ask("installations", json!({}));
    let after = serve.ask("transcript", args);
    assert!(after.to_string().contains("UPDATED-TOOLS"), "{after}");
}

#[cfg(feature = "chat")]
#[test]
fn the_chat_status_says_what_the_service_is_doing() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-chat");
    let (mut serve, _) = Serve::start(&scratch);
    let status = serve.ask("chat_status", json!({}));
    assert!(
        ["running", "stopped", "unreachable"].contains(&status["state"].as_str().unwrap()),
        "{status}"
    );
    let refused = serve.refusal("chat_write", json!({"operation": "kick", "args": {}}));
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("not a write the window makes"),
        "{refused}"
    );
}

/// The port the service used last, taken by another program: a start says so by its code, and a
/// start on port 0 brings the service up on a free one.
#[cfg(feature = "chat")]
#[test]
fn the_window_starts_the_chat_on_a_free_port_when_its_own_is_taken() {
    use mukade::chat::{lifecycle, security};
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-chat-port");
    // The chat's data folder must be outside any project, so not in the build folder.
    let data = std::env::var_os("MUKADE_TEST_SCRATCH_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("mukade-tests-serve-port-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&data).unwrap();
    let paths = lifecycle::Paths::resolve(&data, &mukade::roots::StoreRoots::default()).unwrap();
    security::create_private_directory(&paths.bus_dir).unwrap();
    let taken = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    security::atomic_write(
        &paths.bus_dir.join("config.json"),
        format!(r#"{{"port":{port}}}"#).as_bytes(),
    )
    .unwrap();
    let (mut serve, _) =
        Serve::start_with(&scratch, &[("MUKADE_DATA_DIR", data.to_str().unwrap())]);
    let refused = serve.refusal("chat_start", json!({}));
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .starts_with("port_unavailable: "),
        "{refused}"
    );
    let started = serve.ask("chat_start", json!({"port": 0}));
    let endpoint = started["endpoint"].as_str().unwrap().to_string();
    serve.ask("chat_stop", json!({}));
    drop(serve);
    drop(taken);
    let _ = std::fs::remove_dir_all(&data);
    assert!(endpoint.starts_with("http://127.0.0.1:"), "{started}");
    assert!(!endpoint.contains(&format!(":{port}/")), "{started}");
}

#[cfg(not(feature = "chat"))]
#[test]
fn the_service_explicitly_refuses_chat_when_disabled() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-no-chat");
    let (mut serve, _) = Serve::start(&scratch);
    let refused = serve.refusal("chat_status", json!({}));
    assert_eq!(refused["kind"], "refused");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("built without the chat service")
    );
}

#[test]
fn a_closed_output_ends_serve_with_stdin_still_open() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-closed-output");
    for read_hello in [false, true] {
        let (reader, writer) = std::io::pipe().unwrap();
        let mut reader = Some(BufReader::new(reader));
        if !read_hello {
            drop(reader.take());
        }
        let mut child = Command::new(support::BIN)
            .arg("serve")
            .envs(stores(&scratch))
            .stdin(Stdio::piped())
            .stdout(writer)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        if let Some(mut reader) = reader {
            let mut hello = String::new();
            reader.read_line(&mut hello).unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&hello).unwrap()["schema"],
                "mukade.serve/1"
            );
            drop(reader);
            writeln!(
                input,
                "{}",
                json!({"id": 1, "op": "system_roots", "args": {}})
            )
            .unwrap();
            input.flush().unwrap();
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if std::time::Instant::now() > deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "serve waited for more input after its output closed (hello read: {read_hello})"
                );
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        drop(input);
        let mut stderr = String::new();
        std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
        assert_eq!(status.code(), Some(0), "{stderr}");
        assert_eq!(stderr, "");
    }
}

#[test]
fn serve_takes_no_arguments() {
    let output = Command::new(support::BIN)
        .args(["serve", "--json"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("serve takes no arguments"));
}

/// What the window states about the destination reaches the write: a folder (a full path, the
/// session filed under it) and the destination's model, as the command line's `--cwd`, `--model`.
#[test]
fn an_import_and_a_hop_take_the_folder_and_model_the_window_states() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "serve-stated");
    let (mut serve, _) = Serve::start(&scratch);
    serve.ask("installations", json!({}));
    let document = scratch.join("import.json");
    serve.ask(
        "export",
        json!({"installation": "claude_code", "id": CLAUDE_FIXTURE, "to": document}),
    );
    let refused = serve.refusal(
        "import",
        json!({"document": document, "into": "pi", "cwd": "relative/dir"}),
    );
    assert_eq!(refused["kind"], "refused", "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("not a full path"),
        "{refused}"
    );
    let imported_into = scratch.join("imported-here");
    let imported = serve.ask(
        "import",
        json!({"document": document, "into": "pi", "cwd": imported_into,
            "model": "stated-model", "model_provider": "stated-provider"}),
    );
    let hopped_into = scratch.join("hopped-here");
    let hopped = serve.ask(
        "hop",
        json!({"args": {"source": "claude_code", "id": CLAUDE_FIXTURE, "dest": "pi",
            "compaction": "none", "cwd": hopped_into}}),
    );
    serve.ask("installations", json!({}));
    let rows = serve.ask("sessions", json!({"installation": "pi"}));
    for (receipt, folder) in [(&imported, &imported_into), (&hopped, &hopped_into)] {
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == receipt["dest_id"])
            .unwrap_or_else(|| panic!("{receipt} not in {rows}"));
        assert_eq!(row["cwd"], json!(folder.display().to_string()), "{row}");
    }
    let written = std::fs::read_to_string(imported["location"].as_str().unwrap()).unwrap();
    assert!(
        written.contains("stated-model"),
        "the stated model was not written"
    );
}

#[cfg(feature = "plugins")]
#[test]
fn the_window_and_cli_share_a_plugin_list_and_only_sync_selected_copies() {
    let scratch = support::scratch(HarnessId::Pi, "serve-plugins");
    let (mut serve, _) = Serve::start(&scratch);
    let source = scratch.join("my-plugin");
    let pi = scratch.join("pi");
    let settings = pi.join("settings.json");
    std::fs::create_dir_all(&source).unwrap();
    let publish = |version: &str| {
        std::fs::write(
            source.join("package.json"),
            json!({
                "name":"demo", "version":version, "pi":{}, "opencode":{}
            })
            .to_string(),
        )
        .unwrap();
    };
    publish("1.0");
    std::fs::write(
        &settings,
        r#"{"packages":["npm:leave-alone"],"theme":"original"}"#,
    )
    .unwrap();
    let request = |action: &str, payload: Value| json!({"action":action,"payload":payload});
    let target = json!({"id":"test-pi","name":"Pi","harness":"pi","root":pi,"executable":"pi","enabled":true});
    serve.ask(
        "plugins",
        request("save_target", json!({"revision":0,"target":target})),
    );
    let plugin = json!({"id":"demo","name":"Demo","source":source,"policy":"stable",
        "targets":["test-pi"],"distributions":[]});
    serve.ask(
        "plugins",
        request("save_plugin", json!({"revision":1,"plugin":plugin})),
    );
    let checked = serve.ask("plugins", request("check", json!({})));
    let plugins = &checked["snapshot"]["registry"]["plugins"];
    assert_eq!(plugins.as_array().unwrap().len(), 1);
    assert_eq!(plugins[0]["distributions"].as_array().unwrap().len(), 2);
    assert_eq!(checked["plan"]["operations"].as_array().unwrap().len(), 1);
    assert_eq!(checked["plan"]["operations"][0]["target_id"], "test-pi");
    let read = || serde_json::from_slice::<Value>(&std::fs::read(&settings).unwrap()).unwrap();
    assert_eq!(read()["packages"], json!(["npm:leave-alone"]));
    let before = serve.ask("plugins", request("sync_now", json!({"automatic":true})));
    assert_eq!(before["registry"]["settings"]["auto_sync"], false);
    assert_eq!(read()["packages"], json!(["npm:leave-alone"]));
    serve.ask(
        "plugins",
        request(
            "settings",
            json!({"revision":checked["snapshot"]["registry"]["revision"],"auto_sync":true}),
        ),
    );
    let synced = serve.ask("plugins", request("sync_now", json!({"automatic":true})));
    assert_eq!(synced["applied"], 1, "{synced}");
    let first = read();
    assert_eq!(first["packages"].as_array().unwrap().len(), 2);
    publish("2.0");
    let cli = Command::new(support::BIN)
        .args(["plugins", "sync_now"])
        .env("MUKADE_DATA_DIR", scratch.join("mukade-data"))
        .output()
        .unwrap();
    assert!(
        cli.status.success(),
        "{}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let next: Value = serde_json::from_slice(&cli.stdout).unwrap();
    assert_eq!(next["applied"], 1, "{next}");
    let updated = read();
    assert_eq!(updated["theme"], "original");
    assert_eq!(updated["packages"][0], "npm:leave-alone");
    assert_ne!(first["packages"][1], updated["packages"][1]);
    let again = serve.ask("plugins", request("sync_now", json!({})));
    assert_eq!(again["registry"]["revision"], next["registry"]["revision"]);
    assert_eq!(again["sync"]["plan"]["operations"], json!([]));
    serve.refusal(
        "plugins",
        request("remove_plugin", json!({"revision":1,"id":"demo"})),
    );
    serve.ask(
        "plugins",
        request(
            "remove_plugin",
            json!({"revision":again["registry"]["revision"],"id":"demo"}),
        ),
    );
    publish("3.0");
    let empty = serve.ask("plugins", request("sync_now", json!({})));
    assert_eq!(empty["registry"]["plugins"], json!([]));
    assert_eq!(read(), updated);
}

/// Both GitHub URLs are routed to disposable local repositories. Network protocols
/// are disabled, and only the child processes see the temporary Git configuration.
#[cfg(feature = "plugins")]
#[test]
fn a_pinned_plugin_keeps_its_external_commit_and_ignores_local_shorthand_collisions() {
    use std::fs;
    let scratch = support::scratch(HarnessId::Pi, "pinned-plugin");
    let upstream = scratch.join("upstream");
    let store = upstream.join("store");
    let child = upstream.join("child");
    let profile = scratch.join("pi");
    fs::create_dir_all(&profile).unwrap();
    fs::create_dir_all(store.join(".claude-plugin")).unwrap();
    fs::create_dir_all(&child).unwrap();
    let git = |repo: &Path, args: &[&str]| {
        let output = Command::new("git")
            .current_dir(repo)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    for repo in [&store, &child] {
        git(repo, &["init", "-b", "main"]);
    }
    fs::write(
        store.join(".claude-plugin/marketplace.json"),
        json!({"plugins":[
            {"name":"demo","source":{"source":"github","repo":"example/child"}}
        ]})
        .to_string(),
    )
    .unwrap();
    git(&store, &["add", "."]);
    git(&store, &["commit", "-m", "Store"]);
    let pin = git(&store, &["rev-parse", "HEAD"]);
    let publish = |version: &str| {
        fs::write(
            child.join("package.json"),
            json!({"name":"demo","version":version,"pi":{}}).to_string(),
        )
        .unwrap();
        git(&child, &["add", "."]);
        git(&child, &["commit", "-m", version]);
    };
    publish("1");
    let call = |action: &str, payload: Value| {
        let input = scratch.join("input.json");
        fs::write(&input, payload.to_string()).unwrap();
        let output = Command::new(support::BIN)
            .args(["plugins", action, "--input"])
            .arg(input)
            .current_dir(&scratch)
            .env("MUKADE_DATA_DIR", scratch.join("data"))
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env("GIT_CONFIG_COUNT", "1")
            .env(
                "GIT_CONFIG_KEY_0",
                format!("url.{}/.insteadOf", upstream.display()),
            )
            .env("GIT_CONFIG_VALUE_0", "https://github.com/example/")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    call(
        "save_target",
        json!({"revision":0,"target":{"id":"a","harness":"pi","name":"Pi","root":profile,"enabled":true,"executable":""}}),
    );
    let saved = call(
        "save_plugin",
        json!({"revision":1,"plugin":{"id":"one","name":"Demo","source":"example/store",
        "policy":"pinned","pinned_version":pin,"store_plugin":"demo","distributions":[],"targets":["a"]}}),
    );
    assert_eq!(
        saved["registry"]["plugins"][0]["source"],
        "https://github.com/example/store"
    );
    let first = call("sync_now", json!({}));
    assert_eq!(first["applied"], 1, "{first}");
    let row = &first["registry"]["plugins"][0];
    fn pi(row: &Value) -> &Value {
        row["distributions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["harness"] == "pi")
            .unwrap()
    }
    let path = Path::new(pi(row)["path"].as_str().unwrap());
    fs::write(path.join("untracked.txt"), "local change").unwrap();
    fs::write(
        path.join("package.json"),
        r#"{"name":"demo","version":"local","pi":{}}"#,
    )
    .unwrap();
    let local = scratch.join("example/store");
    fs::create_dir_all(&local).unwrap();
    fs::write(
        local.join("package.json"),
        r#"{"name":"unrelated","version":"9","pi":{}}"#,
    )
    .unwrap();
    publish("2");
    let next = call("sync_now", json!({}));
    let current = &next["registry"]["plugins"][0];
    assert!(current.get("source_error").is_none(), "{next}");
    assert_eq!(current["pin_lock"], row["pin_lock"]);
    assert_eq!(pi(current)["version"], "1");
    assert_eq!(next["sync"]["plan"]["operations"], json!([]));
    let clean = Path::new(pi(current)["path"].as_str().unwrap());
    assert!(!clean.join("untracked.txt").exists());
    // Existing installations predate the separate pin lock. Their recorded
    // checkout still identifies the original child commit on first upgrade.
    let registry = scratch.join("data/plugins/registry.json");
    let mut legacy = next["registry"].clone();
    legacy["plugins"][0]
        .as_object_mut()
        .unwrap()
        .remove("pin_lock");
    fs::write(&registry, legacy.to_string()).unwrap();
    let migrated = call("sync_now", json!({}));
    let restored = &migrated["registry"]["plugins"][0];
    assert_eq!(restored["pin_lock"], row["pin_lock"]);
    assert_eq!(pi(restored)["version"], "1");
    let mut unpinned = restored.clone();
    unpinned["policy"] = json!("head");
    call(
        "save_plugin",
        json!({"revision":migrated["registry"]["revision"],"plugin":unpinned}),
    );
    let latest = call("sync_now", json!({}));
    assert_eq!(
        latest["inventory"][0]["plugins"][0]["version"], "2",
        "{latest}"
    );
}

#[test]
#[cfg(feature = "plugins")]
fn a_managed_plugin_target_follows_the_scanned_identity_and_never_a_reused_folder() {
    use std::fs;
    let lab = support::scratch(HarnessId::Pi, "managed-move");
    let a = lab.join("old copy");
    let b = lab.join("new (È) copy");
    let managed = lab.join("managed");
    fs::create_dir_all(&managed).unwrap();
    let marker = json!({"schema":"vago.portable/1","harness":"pi","name":"demo","home":"home/.pi/agent",
        "made_by":"mukade/vago-npm-1","program":{"source":"npm","current":"1.0.0"}});
    let id = "a".repeat(32);
    let launcher = format!("pi{}", std::env::consts::EXE_SUFFIX);
    let create = |root: &Path, id: &str| {
        fs::create_dir_all(root.join("home/.pi/agent")).unwrap();
        fs::create_dir_all(root.join(".vago")).unwrap();
        fs::write(root.join(".vago/id"), id).unwrap();
        fs::write(root.join(&launcher), "").unwrap();
        fs::write(root.join("vago-portable.json"), marker.to_string()).unwrap();
        fs::write(
            managed.join(id),
            json!({"harness":"pi","folder":root}).to_string(),
        )
        .unwrap();
    };
    create(&a, &id);
    let reg = lab.join("portables.json");
    let request = |op: &str, input: Value| {
        let file = lab.join("in.json");
        fs::write(&file, input.to_string()).unwrap();
        Command::new(support::BIN)
            .args(["plugins", op, "--input"])
            .arg(file)
            .env("VAGO_PORTABLES_FILE", &reg)
            .env("MUKADE_DATA_DIR", lab.join("data"))
            .output()
            .unwrap()
    };
    let profile = a.join("home/.pi/agent");
    let target = |root: &Path| json!({"revision":0,"target":{"id":"desk","harness":"pi","name":"Pi","root":root,"executable":a.join(&launcher),"enabled":true}});
    let mismatch = request("save_target", target(&lab));
    assert!(
        !mismatch.status.success()
            && String::from_utf8_lossy(&mismatch.stderr).contains("different profile")
    );
    let saved = request("save_target", target(&profile));
    assert!(saved.status.success(), "{saved:?}");
    fs::rename(&a, &b).unwrap();
    create(&a, &"b".repeat(32));
    let register = |folders: Vec<&Path>| {
        let rows: Vec<_> = folders
            .into_iter()
            .map(|dir| json!({"folder":dir,"origin":"vago_portable","harness":"pi","name":"demo"}))
            .collect();
        fs::write(
            &reg,
            json!({"schema":"vago.portables/1","portables":rows}).to_string(),
        )
        .unwrap();
    };
    register(vec![&a]);
    let scan = || {
        let result = request("scan", json!({}));
        assert!(result.status.success(), "{result:?}");
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    assert_eq!(scan()["inventory"][0]["complete"], false);
    register(vec![&a, &b]);
    let next = scan();
    assert_eq!(
        next["registry"]["targets"][0]["root"],
        json!(b.join("home/.pi/agent").canonicalize().unwrap())
    );
    assert_eq!(next["registry"]["targets"][0]["id"], "desk");
    assert_eq!(next["inventory"][0]["complete"], true);
}

#[test]
#[cfg(feature = "plugins")]
fn legacy_portables_keep_their_receipts_across_save_scan_and_upgrade() {
    use std::fs;
    for (h, config, key) in [
        ("pi", "settings.json", "packages"),
        ("opencode", "opencode.json", "plugins"),
    ] {
        for flow in ["save", "move", "repair-then-scan"] {
            let lab = support::scratch(HarnessId::Pi, &format!("legacy-{h}-{flow}"));
            let old = lab.join("A È (日本)");
            let new = lab.join("B");
            let data = lab.join("data");
            let reg = lab.join("portables.json");
            let source = lab.join("alpha");
            let launcher = format!("{h}{}", std::env::consts::EXE_SUFFIX);
            let relative = if h == "pi" {
                "home"
            } else {
                "home/config/opencode"
            };
            let target = |dir: &Path| json!({"id":"desk","harness":h,"name":"Desk","root":dir.join(relative),"enabled":true,"executable":dir.join(&launcher)});
            let call = |op: &str, payload: Value| {
                let input = lab.join("input.json");
                fs::write(&input, payload.to_string()).unwrap();
                let out = Command::new(support::BIN)
                    .args(["plugins", op, "--input"])
                    .arg(input)
                    .env("VAGO_PORTABLES_FILE", &reg)
                    .env("MUKADE_DATA_DIR", &data)
                    .current_dir(&lab)
                    .output()
                    .unwrap();
                assert!(
                    out.status.success(),
                    "{op} {h} {flow}: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
                serde_json::from_slice::<Value>(&out.stdout).unwrap()
            };
            let publish = |v: &str| {
                fs::write(
                    source.join("package.json"),
                    json!({"name":"alpha","version":v,(h):{}}).to_string(),
                )
                .unwrap()
            };
            fs::create_dir_all(old.join(relative)).unwrap();
            fs::create_dir_all(&source).unwrap();
            fs::write(old.join(&launcher), "").unwrap();
            publish("1.0.0");
            // Save and install before making the portable metadata visible:
            // a 0.1.8 profile and receipt bound solely to the old root.
            call("save_target", json!({"revision":0,"target":target(&old)}));
            call(
                "save_plugin",
                json!({"revision":1,"plugin":{"id":"row","name":"Alpha","policy":"head","source":source,"targets":["desk"],"distributions":[]}}),
            );
            let first = call("sync_now", json!({}));
            assert_eq!(first["applied"], 1, "{first}");
            assert!(first["registry"]["targets"][0]["portable_id"].is_null());
            let id = "x".repeat(32);
            let dir = if flow == "save" {
                &old
            } else {
                fs::rename(&old, &new).unwrap();
                &new
            };
            fs::create_dir_all(dir.join(".vago")).unwrap();
            fs::write(dir.join(".vago/id"), &id).unwrap();
            fs::write(
                dir.join("vago-portable.json"),
                json!({"schema":"vago.portable/1","harness":h,"name":"demo","home":"home",
                "last_location":dir,"program":{"source":"npm","current":"1.0.0"}})
                .to_string(),
            )
            .unwrap();
            let proof = |name: &str, folder: &Path| {
                fs::create_dir_all(lab.join(name)).unwrap();
                fs::write(
                    lab.join(name).join(&id),
                    json!({"harness":h,"folder":folder}).to_string(),
                )
                .unwrap();
            };
            if flow == "repair-then-scan" {
                proof("managed-original", &old);
                proof("managed", dir);
            } else {
                proof("managed", &old);
                if flow == "move" {
                    fs::write(dir.join(".vago/relocated"), dir.to_str().unwrap()).unwrap();
                }
            }
            fs::write(
                reg.clone(),
                json!({"schema":"vago.portables/1","portables":[{"folder":dir}]}).to_string(),
            )
            .unwrap();
            let next = if flow == "repair-then-scan" {
                call("scan", json!({}))
            } else {
                call(
                    "save_target",
                    json!({"revision":first["registry"]["revision"],"target":target(dir)}),
                )
            };
            assert_eq!(next["registry"]["targets"][0]["portable_id"], id, "{next}");
            let saved = call("scan", json!({}));
            assert_eq!(
                saved["inventory"][0]["plugins"][0]["registry_id"], "row",
                "{saved}"
            );
            publish("2.0.0");
            let plan = call("check", json!({}))["plan"].clone();
            assert_eq!(plan["operations"][0]["kind"], "update", "{plan}");
            call("apply", json!({"plan_id":plan["id"]}));
            let contents: Value =
                serde_json::from_slice(&fs::read(dir.join(relative).join(config)).unwrap())
                    .unwrap();
            assert_eq!(contents[key].as_array().unwrap().len(), 1, "{contents}");
            let inventory = call("scan", json!({}))["inventory"][0].clone();
            assert_eq!(inventory["plugins"][0]["version"], "2.0.0", "{inventory}");
            assert_eq!(inventory["plugins"][0]["registry_id"], "row");
            assert_eq!(call("check", json!({}))["plan"]["operations"], json!([]));
        }
    }
}
