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
        let mut child = Command::new(support::BIN)
            .arg("serve")
            .envs(stores(scratch))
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
            written.push(dest["label"].clone());
        } else {
            eprintln!("{} refused: {}", dest["label"], answer["error"]);
            assert_ne!(answer["error"]["kind"], "not_found", "{answer}");
        }
    }
    assert!(!written.is_empty(), "no destination took the hop");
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
