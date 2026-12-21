//! `mukade-plugin-cli --serve` as the window uses it, and `mukade-plugin-cli ACTION` beside it: the real binary, one JSON line
//! a request, every store in scratch. These came from `mukade serve`'s tests, which answered the
//! window's plugin requests before Mukade had a command line of its own.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const PLUGIN_CLI: &str = env!("CARGO_BIN_EXE_mukade-plugin-cli");

/// A fresh folder for `tag` inside the build folder, so the tests leave nothing in the profile.
fn scratch(tag: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("mukade-plugin-cli-tests")
        .join(format!("{tag}-{}-{unique}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A running `mukade-plugin-cli --serve`, with every harness's store in its own folder of `scratch`.
struct Serve {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
}

fn stores(scratch: &Path) -> Vec<(&'static str, PathBuf)> {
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
        let mut child = Command::new(PLUGIN_CLI)
            .arg("--serve")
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

    fn answer(&mut self, op: &str, args: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{}", json!({"id": id, "op": op, "args": args})).unwrap();
        input.flush().unwrap();
        let answer = self.line();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    fn ask(&mut self, op: &str, args: Value) -> Value {
        let answer = self.answer(op, args);
        assert_eq!(answer["ok"], true, "{op}: {answer}");
        answer["result"].clone()
    }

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
fn the_first_line_names_the_protocol_and_other_operations_are_refused() {
    let scratch = scratch("serve-hello");
    let (mut serve, hello) = Serve::start(&scratch);
    assert_eq!(hello["schema"], "mukade.serve/1", "{hello}");
    let refused = serve.refusal("sessions", json!({}));
    assert_eq!(refused["kind"], "refused", "{refused}");
    let list = serve.ask("plugins", json!({"action":"list","payload":{}}));
    assert_eq!(list["jobs"], json!([]), "{list}");
}

#[test]
fn the_window_and_cli_share_a_plugin_list_and_only_sync_selected_copies() {
    let scratch = scratch("serve-plugins");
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
        // Not in key order: a sync writes the person's keys back where they were.
        r#"{"theme":"original","packages":["npm:leave-alone"]}"#,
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
    let text = std::fs::read_to_string(&settings).unwrap();
    assert!(text.find("theme") < text.find("packages"), "{text}");
    assert_eq!(first["packages"].as_array().unwrap().len(), 2);
    publish("2.0");
    let cli = Command::new(PLUGIN_CLI)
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
#[test]
fn a_pinned_plugin_keeps_its_external_commit_and_ignores_local_shorthand_collisions() {
    use std::fs;
    let scratch = scratch("pinned-plugin");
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
        let output = Command::new(PLUGIN_CLI)
            .args([action, "--input"])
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
fn a_managed_plugin_target_follows_the_scanned_identity_and_never_a_reused_folder() {
    use std::fs;
    let lab = scratch("managed-move");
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
        Command::new(PLUGIN_CLI)
            .args([op, "--input"])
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
fn legacy_portables_keep_their_receipts_across_save_scan_and_upgrade() {
    use std::fs;
    for (h, config, key) in [
        ("pi", "settings.json", "packages"),
        ("opencode", "opencode.json", "plugins"),
    ] {
        for flow in ["save", "move", "repair-then-scan"] {
            let lab = scratch(&format!("legacy-{h}-{flow}"));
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
                let out = Command::new(PLUGIN_CLI)
                    .args([op, "--input"])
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
