//! The runtime against the repository's real factory, once through: a real `.mp` (packed by the factory
//! with a small local Git source and a built release), listed, read, installed on an OpenCode target,
//! made stale by a changed file, installed again, and a request simulated through an OpenAI-compatible
//! endpoint on this machine. What the stand-in factory of the other tests cannot say: that the factory's
//! digest is the SHA-256 the registry compares, that its options are the ones the runtime passes, and
//! what its summary holds. A source checkout, Python and Git are needed; without them it returns at once.
mod common;

use mukade_plugin_factory::{factory::Factory, request, simulate};
use mukade_plugin_registry::projects as registry_projects;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
};

fn repository() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("factory")
        .canonicalize()
        .ok()?;
    let ready = root.join("mukade_build.py").is_file()
        && root.join("tests").join("test_project_file.py").is_file()
        && Command::new("git").arg("--version").output().is_ok()
        && Command::new(common::python())
            .arg("--version")
            .output()
            .is_ok();
    ready.then_some(root)
}

fn pack(repository: &Path, folder: &Path, variant: &str) -> PathBuf {
    let output = Command::new(common::python())
        .arg(repository.join("../crates/plugin-factory/tests/common/make_project.py"))
        .args([repository.as_os_str(), folder.as_os_str(), variant.as_ref()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    folder.join(format!("{variant}.mp"))
}

/// One OpenAI-compatible endpoint that answers once with `content`, and keeps what it was sent.
fn endpoint(content: &'static str) -> (String, Arc<Mutex<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!(
        "http://127.0.0.1:{}/v1",
        listener.local_addr().unwrap().port()
    );
    let seen = Arc::new(Mutex::new(String::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = vec![];
        let mut buffer = [0; 8192];
        let (end, length) = loop {
            let read = stream.read(&mut buffer).unwrap();
            received.extend_from_slice(&buffer[..read]);
            let text = String::from_utf8_lossy(&received).into_owned();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text[..end]
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                if received.len() >= end + 4 + length {
                    break (end, length);
                }
            }
            assert!(read > 0, "the client closed before it finished");
        };
        *kept.lock().unwrap() = String::from_utf8_lossy(&received[..end + 4 + length]).into_owned();
        let body = json!({"choices":[{"message":{"content":content}}]}).to_string();
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    });
    (base, seen)
}

#[test]
fn opening_a_collection_installs_only_its_sources_and_keeps_profile_opt_outs() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let packed = temp.path().join("packed");
    let profile = temp.path().join("profile");
    let unrelated = temp.path().join("unrelated");
    for path in [&packed, &profile, &unrelated] {
        fs::create_dir_all(path).unwrap();
    }
    let file = pack(&repository, &packed, "collection");
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let registry = || call("registry", json!({}));
    let current = registry();
    let mut settings = current["settings"].clone();
    settings["python"] = json!(common::python());
    settings["factory_path"] = json!(repository);
    call(
        "settings",
        json!({"revision":current["revision"],"settings":settings}),
    );
    call(
        "save_target",
        json!({"revision":registry()["revision"],"target":{
        "id":"oc","harness":"opencode","name":"OpenCode","root":profile,"executable":"","enabled":true}}),
    );
    fs::write(
        unrelated.join("package.json"),
        r#"{"name":"pending","version":"1.0.0","main":"index.js"}"#,
    )
    .unwrap();
    fs::write(
        unrelated.join("index.js"),
        "export default async () => ({})",
    )
    .unwrap();
    call(
        "save_plugin",
        json!({"revision":registry()["revision"],"plugin":{"id":"pending","name":"Pending",
        "source":unrelated,"policy":"head","targets":["oc"],"distributions":[
        {"harness":"opencode","path":unrelated,"version":"1.0.0","origin":"manual"}]}}),
    );
    let open = || call("open_project", json!({"path":file}));
    let first = open();
    assert_eq!(first["native"]["applied"], 3, "{first}");
    let coordinator = || {
        let scan = call("scan", json!({}));
        let pid = &scan["registry"]["native_projects"]["tester"]["coordinator"];
        let installed = scan["inventory"][0]["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| &p["registry_id"] == pid)
            .unwrap();
        PathBuf::from(installed["path"].as_str().unwrap())
    };
    let installed = coordinator();
    let guide = fs::read_to_string(installed.join("skills/tester/SKILL.md")).unwrap();
    assert!(guide.find("demo/skills/demo").unwrap() < guide.find("second/skills/second").unwrap());
    assert!(
        fs::read_to_string(installed.join("policy.md"))
            .unwrap()
            .contains("Review a checkout flow")
    );
    let steps = call("dispatch", json!({"target_id":"oc","command":"pair"}));
    assert!(
        steps["steps"][0]
            .as_str()
            .unwrap()
            .ends_with("/skills/demo")
    );
    assert!(
        steps["steps"][1]
            .as_str()
            .unwrap()
            .ends_with("/skills/second")
    );
    let pending = call("plan", json!({}));
    assert_eq!(
        pending["operations"].as_array().unwrap().len(),
        1,
        "{pending}"
    );
    assert_eq!(pending["operations"][0]["plugin_id"], "pending");
    let mut second = registry()["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["native_source"] == "second")
        .unwrap()
        .clone();
    second["targets"] = json!([]);
    call(
        "save_plugin",
        json!({"revision":registry()["revision"],"plugin":second}),
    );
    let reopened = open();
    assert_eq!(reopened["native"]["applied"], 1, "{reopened}");
    let filtered = coordinator();
    assert!(!filtered.join("policy.md").exists());
    assert!(
        !fs::read_to_string(filtered.join("skills/tester/SKILL.md"))
            .unwrap()
            .contains("checkout")
    );
    assert_eq!(open()["native"]["applied"], 0);
    assert!(
        registry()["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["native_source"] == "second" && p["targets"] == json!([]))
    );
    assert!(
        request(
            &data,
            "dispatch",
            json!({"target_id":"oc","command":"pair"})
        )
        .is_err()
    );
}

#[test]
fn selected_store_plugin_and_standalone_skill_gain_missing_hosts() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let store = temp.path().join("store");
    let profile = temp.path().join("profile");
    fs::create_dir_all(&profile).unwrap();
    fs::create_dir_all(store.join(".claude-plugin")).unwrap();
    fs::create_dir_all(store.join("art/.claude-plugin")).unwrap();
    fs::write(
        store.join(".claude-plugin/marketplace.json"),
        json!({"name":"tools","plugins":[
        {"name":"art","source":"./art"},{"name":"skip","source":"./skip"}]})
        .to_string(),
    )
    .unwrap();
    fs::write(
        store.join("art/.claude-plugin/plugin.json"),
        r#"{"name":"art","version":"1.0.0"}"#,
    )
    .unwrap();
    for (folder, skill) in [("art", "paint"), ("skip", "record")] {
        let dir = store.join(folder).join("skills").join(skill);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {skill}\ndescription: Use {skill}\n---\nbody"),
        )
        .unwrap();
    }
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let registry = || call("registry", json!({}));
    let current = registry();
    let mut settings = current["settings"].clone();
    settings["python"] = json!(common::python());
    settings["factory_path"] = json!(repository);
    call(
        "settings",
        json!({"revision":current["revision"],"settings":settings}),
    );
    call(
        "save_target",
        json!({"revision":registry()["revision"],"target":{
        "id":"oc","harness":"opencode","name":"OpenCode","root":profile,"executable":"","enabled":true}}),
    );
    let mut plugin = json!({"id":"art","name":"Art","policy":"head","source":store,"store_plugin":"art","targets":["oc"],"distributions":[]});
    let preview = call("inspect_plugin_source", json!({"plugin":plugin}));
    assert_eq!(preview["harnesses"].as_array().unwrap().len(), 7);
    assert!(!profile.join("opencode.json").exists());
    call(
        "save_plugin",
        json!({"plugin":plugin,"revision":registry()["revision"]}),
    );
    let result = call("sync_now", json!({}));
    assert_eq!(result["applied"], 1, "{result}");
    let row = &registry()["plugins"][0];
    let builds = row["distributions"].as_array().unwrap();
    assert!(
        builds
            .iter()
            .any(|d| d["harness"] == "claude-code" && d["portable_input"].is_null())
    );
    let prompt = call("session_start", json!({"target_id":"oc"}));
    let text = prompt["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(text.contains("Use paint") && !text.contains("record"));
    let before = fs::read(profile.join("opencode.json")).unwrap();
    let again = call("sync_now", json!({}));
    assert_eq!(again["sync"]["plan"]["operations"], json!([]), "{again}");
    assert_eq!(again["sync"]["plan"]["blockers"], json!([]), "{again}");
    assert_eq!(fs::read(profile.join("opencode.json")).unwrap(), before);
    plugin["source"] = json!(store.join("skip/skills/record"));
    plugin["store_plugin"] = Value::Null;
    let standalone = call("inspect_plugin_source", json!({"plugin":plugin}));
    assert_eq!(standalone["harnesses"].as_array().unwrap().len(), 7);
}

#[test]
fn opening_a_native_project_enrolls_and_syncs_originals_without_duplicates() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let packed = temp.path().join("packed");
    let profile = temp.path().join("profile");
    fs::create_dir_all(&packed).unwrap();
    fs::create_dir_all(&profile).unwrap();
    let file = pack(&repository, &packed, "native");
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let registry = || call("registry", json!({}));
    let current = registry();
    let mut settings = current["settings"].clone();
    settings["python"] = json!(common::python());
    settings["factory_path"] = json!(repository);
    call(
        "settings",
        json!({"revision":current["revision"],"settings":settings}),
    );
    call(
        "save_target",
        json!({"revision":registry()["revision"],"target":{
        "id":"oc","harness":"opencode","name":"OpenCode","root":profile,"executable":"","enabled":true}}),
    );
    let open = || call("open_project", json!({"path":file}));
    let first = open();
    assert_eq!(first["native"]["applied"], 2, "{first}");
    let rows = registry();
    assert_eq!(rows["plugins"][0]["native_source"], "demo");
    let controller = &rows["plugins"][1];
    assert_eq!(controller["name"], "tester");
    assert_eq!(
        controller["id"],
        rows["native_projects"]["tester"]["coordinator"]
    );
    assert_eq!(controller["native_skills"], json!(["tester"]));
    assert_eq!(controller["targets"], json!(["oc"]));
    assert_eq!(controller["distributions"].as_array().unwrap().len(), 7);
    let installed = |index: usize| {
        let scan = call("scan", json!({}));
        let plugin = scan["inventory"][0]["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["registry_id"] == rows["plugins"][index]["id"])
            .unwrap();
        PathBuf::from(plugin["path"].as_str().unwrap())
    };
    let source = installed(0);
    let digest = mukade_plugin_registry::artifact_digest(&source).unwrap();
    let snapshot = &rows["plugins"][0]["native_original"];
    let original = Path::new(snapshot["path"].as_str().unwrap());
    assert_eq!(
        mukade_plugin_registry::artifact_digest(original).unwrap(),
        snapshot["digest"]
    );
    assert_eq!(
        mukade_plugin_registry::artifact_digest(&source.join("skills/paint")).unwrap(),
        snapshot["digest"]
    );
    assert_eq!(
        fs::read(source.join("skills/paint/SKILL.md")).unwrap(),
        b"# Skill\n"
    );
    assert!(!source.join("policy.md").exists());
    let initial_controller = installed(1);
    assert_eq!(
        rows["plugins"][0]["distributions"]
            .as_array()
            .unwrap()
            .len(),
        7
    );
    assert_eq!(rows["plugins"][0]["targets"], json!(["oc"]));
    let prompt = || {
        call("session_start", json!({"target_id":"oc"}))["hookSpecificOutput"]["additionalContext"]
            .clone()
    };
    assert!(prompt().as_str().unwrap().contains("Paint a landscape"));
    let reopened = open();
    assert_eq!(reopened["native"]["applied"], 0, "{reopened}");
    assert_eq!(registry()["revision"], rows["revision"]);
    assert_eq!(registry()["plugins"].as_array().unwrap().len(), 2);
    fs::write(packed.join("native-workflows.json"), "invalid").unwrap();
    let failed = call("check", json!({}));
    assert_ne!(failed["plan"]["blockers"], json!([]));
    assert!(registry()["plugins"][0]["project_source_error"].is_string());
    assert!(prompt().as_str().unwrap().contains("Paint a landscape"));
    fs::write(
        packed.join("native-workflows.json"),
        r#"{"intents":[{"id":"art","goal":"Draw a garden","steps":["demo/skills/paint"]}]}"#,
    )
    .unwrap();
    assert_ne!(call("plan", json!({}))["blockers"], json!([]));
    call("sync_now", json!({}));
    assert!(registry()["plugins"][0]["project_source_error"].is_null());
    assert!(prompt().as_str().unwrap().contains("Draw a garden"));
    assert_eq!(installed(0), source);
    assert_eq!(
        mukade_plugin_registry::artifact_digest(&source).unwrap(),
        digest
    );
    assert_eq!(
        mukade_plugin_registry::artifact_digest(original).unwrap(),
        snapshot["digest"]
    );
    assert_eq!(&registry()["plugins"][0]["native_original"], snapshot);
    assert_ne!(installed(1), initial_controller);
    assert!(
        fs::read_to_string(installed(1).join("policy.md"))
            .unwrap()
            .contains("Draw a garden")
    );
    assert_eq!(registry()["plugins"][0]["id"], rows["plugins"][0]["id"]);
    assert_eq!(
        registry()["targets"][0]["orchestration"]["routes"]["intents"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn opening_a_collection_replaces_the_single_package_of_the_same_archive() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = pack(&repository, root, "native");
    let (data, profile) = (root.join("data"), root.join("profile"));
    add_sync_source(
        &data,
        &repository,
        &profile,
        file.to_str().unwrap(),
        "head",
        "",
    );
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let sync = || {
        let checked = call("check", json!({}));
        call("apply", json!({"plan_id":checked["plan"]["id"]}))
    };
    let installed = || {
        let config = fs::read(profile.join("opencode.json")).unwrap();
        let config: Value = serde_json::from_slice(&config).unwrap();
        config["plugins"].as_array().unwrap().clone()
    };
    let selected = || {
        let rows = call("registry", json!({}));
        let rows = rows["plugins"].as_array().unwrap();
        let package = rows.iter().find(|p| p["id"] == "sync-example").unwrap();
        package["targets"].clone()
    };
    assert_eq!(sync()["applied"], 1);
    let package = installed()[0].clone();

    // The original and the coordinator are there, and the package of the same name is not.
    let opened = call("open_project", json!({"path":file}));
    assert_eq!(opened["native"]["applied"], 2, "{opened}");
    let notice = json!("tester replaces its single package on OpenCode.");
    let told = |answer: &Value| {
        let warnings = answer["native"]["warnings"].as_array().unwrap();
        warnings.contains(&notice)
    };
    assert!(told(&opened), "{opened}");
    assert_eq!(installed().len(), 2);
    assert!(!installed().contains(&package));
    assert_eq!(selected(), json!([]));
    let plan = call("check", json!({}))["plan"].clone();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["overlaps"], json!([]), "{plan}");
    assert_eq!(plan["operations"], json!([]), "{plan}");
    let reopened = call("open_project", json!({"path":file}));
    assert_eq!(reopened["native"]["applied"], 0, "{reopened}");
    assert!(!told(&reopened), "{reopened}");

    // A package the person selects again and installs is theirs: opening uninstalls nothing.
    let revision = call("registry", json!({}))["revision"].clone();
    call(
        "select_plugin_target",
        json!({"revision":revision,"id":"sync-example","target_id":"oc"}),
    );
    assert_eq!(sync()["applied"], 1);
    call("open_project", json!({"path":file}));
    assert_eq!(installed().len(), 3);
    assert_eq!(selected(), json!(["oc"]));
}

#[test]
fn a_real_project_is_listed_read_installed_made_stale_and_simulated() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let (data, packed) = (temp.path().join("data"), temp.path().join("packed"));
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&packed).unwrap();
    let (one, two) = (
        pack(&repository, &packed, "one"),
        pack(&repository, &packed, "two"),
    );
    let file = temp.path().join("mine").join("tester.mp");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::copy(&one, &file).unwrap();
    let first = registry_projects::file_digest(&file).unwrap();
    assert_ne!(
        first,
        registry_projects::file_digest(&two).unwrap(),
        "the two variants are two files"
    );

    let call = |action: &str, payload: Value| request(&data, action, payload);
    let current = call("registry", json!({})).unwrap();
    let mut settings = current["settings"].clone();
    settings["python"] = json!(common::python());
    settings["factory_path"] = json!(repository);
    call(
        "settings",
        json!({"revision":current["revision"],"settings":settings}),
    )
    .unwrap();

    // opened from anywhere: listed under its slug, where it is
    let opened = call("open_project", json!({"path":file})).unwrap();
    assert_eq!(
        (opened["id"].as_str(), opened["plugin"]["name"].as_str()),
        (Some("tester"), Some("Tester"))
    );
    // Export-only builds have no live Sync profile.
    let exported = call("extract_project", json!({"id":"tester","harness":"vscode-copilot","folder":data.join("export"),"digest":first})).unwrap();
    assert_eq!(exported["harness"], "vscode-copilot");
    assert!(data.join("export/vscode-copilot").is_dir());
    // the list: flat counts, and the digest is the SHA-256 the registry compares
    let list = call("projects", json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 1);
    let shown = &list[0];
    assert_eq!(
        shown["digest"],
        json!(first),
        "the factory's digest is the file's SHA-256"
    );
    assert_eq!(
        (
            shown["inputs"].as_u64(),
            shown["capabilities"].as_u64(),
            shown["records"].as_u64()
        ),
        (Some(1), Some(1), Some(1))
    );
    assert!(
        shown.get("graph").is_none() && shown.get("changelog").is_none(),
        "the summary holds no capability bodies"
    );
    // the project page: the full info
    let info = call("project", json!({"id":"tester"})).unwrap();
    assert_eq!(info["digest"], json!(first));
    assert!(
        info["graph"]["capabilities"].as_array().unwrap().len() == 1
            && info["changelog"].is_string()
    );
    assert!(
        projects_cache(&data, &first)
            .join("release")
            .join("tester")
            .is_dir(),
        "unpacked into the runtime's own cache"
    );

    // installed on an OpenCode target (config files only: no harness runs), the targets set in one place
    let profile = temp.path().join("profile");
    fs::create_dir_all(&profile).unwrap();
    call("save_target", json!({"revision":call("registry", json!({})).unwrap()["revision"],"target":{
        "id":"oc","harness":"opencode","name":"OpenCode","root":profile,"executable":"","exclusive":true,"enabled":true}})).unwrap();
    // (the real `mukade factory project verify` runs here: the release in the file is the build of the package beside it)
    let done = call("install_project", json!({"id":"tester","targets":["oc"]})).unwrap();
    assert_eq!(
        (done["harnesses"].clone(), done["targets"].clone()),
        (json!(["opencode"]), json!(["oc"]))
    );
    let plugin = &done["plugin"];
    assert_eq!(plugin["targets"], json!(["oc"]));
    assert_eq!(plugin["distributions"][0]["version"], "0.1.0");
    assert_eq!(plugin["distributions"][0]["project_digest"], json!(first));
    let plan = call("plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["operations"][0]["kind"], "install");

    // the file changes: what was built is stale until the project is installed again
    fs::copy(&two, &file).unwrap();
    let second = registry_projects::file_digest(&file).unwrap();
    let blocked = call("plan", json!({})).unwrap()["blockers"][0]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        blocked.ends_with("Project file changed: open the project again"),
        "{blocked}"
    );
    assert_eq!(
        call("projects", json!({})).unwrap()[0]["digest"],
        json!(second)
    );
    call("install_project", json!({"id":"tester","targets":["oc"]})).unwrap();
    assert_eq!(call("plan", json!({})).unwrap()["blockers"], json!([]));
    assert_eq!(
        call("registry", json!({})).unwrap()["plugins"][0]["distributions"][0]["project_digest"],
        json!(second)
    );
    assert_eq!(
        fs::read_dir(mukade_plugin_factory::projects::cache_dir(&data))
            .unwrap()
            .count(),
        1,
        "only the unpack of the file as it is, which the build holds"
    );

    // the harness engine's two factory calls, with the real factory: the context it prepares for the request
    // and the validation of an answer against it (no harness runs here)
    let factory =
        Factory::from_settings(&call("registry", json!({})).unwrap()["settings"]).unwrap();
    let manifest = projects_cache(&data, &second).join("sources.json");
    let prepared = simulate::prepared(
        &factory,
        &manifest,
        "Verify the artifact",
        &["stack:rust".to_owned()],
        &|| false,
    )
    .unwrap();
    assert!(
        prepared.prompt.contains("Verify the artifact"),
        "the prompt Claude Code is given carries the request"
    );
    let context = prepared.context;
    assert_eq!(
        (context["task"].as_str(), context["stack_tokens"].clone()),
        (Some("Verify the artifact"), json!(["stack:rust"]))
    );
    let work = temp.path().join("work");
    fs::create_dir_all(&work).unwrap();
    let mut classified = context.clone();
    classified["status"] = json!("selected");
    classified["reason"] = json!("The request is to verify.");
    classified["questions"] = json!([]);
    classified["selections"] =
        json!([{"capability":"x","intent":"testing.verify","reason":"It verifies."}]);
    let judged =
        simulate::judge(&factory, &manifest, &context, &classified, &work, &|| false).unwrap();
    assert_eq!(
        (
            judged["valid"].as_bool(),
            judged["steps"][0]["capability"].as_str()
        ),
        (Some(true), Some("x")),
        "{judged}"
    );
    // an answer for another request is judged against the request that was asked, and is invalid
    let mut other = classified.clone();
    other["task"] = json!("Another request");
    let judged = simulate::judge(&factory, &manifest, &context, &other, &work, &|| false).unwrap();
    assert_eq!(judged["valid"], false, "{judged}");

    // a request through an endpoint on this machine: the key reaches it from the environment, never
    // an argument; its answer is not a classification, so it is an invalid result, not an error
    let (base, seen) = endpoint("This is not JSON.");
    let key = "sk-test-0123456789abcdef";
    // SAFETY: a name unique to this test, read by the factory's child process
    unsafe { std::env::set_var("MUKADE_TEST_REAL_KEY", key) };
    let current = call("registry", json!({})).unwrap();
    let mut settings = current["settings"].clone();
    settings["ai"] = json!({"engine":"api","api_base":base,"model":"test-model","api_key_env":"MUKADE_TEST_REAL_KEY"});
    call(
        "settings",
        json!({"revision":current["revision"],"settings":settings}),
    )
    .unwrap();
    let result = call("simulate", json!({"id":"tester","task":"--not-an-option, a request that starts with dashes","stack":["stack:rust"]})).unwrap();
    assert_eq!(
        (
            result["valid"].as_bool(),
            result["engine"].as_str(),
            result["model"].as_str()
        ),
        (Some(false), Some("api"), Some("test-model"))
    );
    assert!(
        result["errors"]
            .as_array()
            .is_some_and(|errors| !errors.is_empty()),
        "{result}"
    );
    let sent = seen.lock().unwrap().clone();
    assert!(
        sent.contains(&format!("Bearer {key}")),
        "the key reached the endpoint from the environment"
    );
    assert!(
        sent.contains("--not-an-option, a request that starts with dashes"),
        "the request is in the prompt"
    );
    assert!(
        sent.starts_with("POST /v1/chat/completions"),
        "{}",
        sent.lines().next().unwrap_or("")
    );
}

fn projects_cache(data: &Path, digest: &str) -> PathBuf {
    mukade_plugin_factory::projects::cache_dir(data).join(digest)
}

/// The same saves as Settings and Add plugin. The target uses a temporary configuration folder
/// and reads its inventory from that folder, with no live harness or account.
fn add_sync_source(
    data: &Path,
    repository: &Path,
    profile: &Path,
    source: &str,
    policy: &str,
    pin: &str,
) {
    let call = |action: &str, payload: Value| request(data, action, payload).unwrap();
    let current = call("registry", json!({}));
    let mut settings = current["settings"].clone();
    settings["python"] = json!(common::python());
    settings["factory_path"] = json!(repository);
    let saved = call(
        "settings",
        json!({"revision": current["revision"], "settings": settings}),
    );
    fs::create_dir_all(profile).unwrap();
    let saved = call(
        "save_target",
        json!({"revision": saved["registry"]["revision"], "target": {
            "id":"oc", "harness":"opencode", "name":"OpenCode", "root":profile,
            "executable":"", "exclusive":false, "enabled":true
        }}),
    );
    call(
        "save_plugin",
        json!({"revision": saved["registry"]["revision"], "plugin": {
            "id":"sync-example", "name":"Example", "source":source, "policy":policy, "pinned_version":pin,
            "distributions":[], "targets":["oc"]
        }}),
    );
}

#[test]
fn sync_checks_exports_and_installs_a_local_project_without_registering_it_in_projects() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = pack(&repository, root, "first");
    let replacement = pack(&repository, root, "second");
    let (data, profile, exports) = (
        root.join("data"),
        root.join("profile"),
        root.join("exports"),
    );
    add_sync_source(
        &data,
        &repository,
        &profile,
        file.to_str().unwrap(),
        "head",
        "",
    );
    let call = |action: &str, payload: Value| request(&data, action, payload);
    let resolved = call("resolve", json!({"id":"sync-example"})).unwrap();
    let plugin = &resolved["registry"]["plugins"][0];
    let archive = &plugin["resolved_project"];
    assert_eq!(
        archive["digest"],
        registry_projects::file_digest(&file).unwrap()
    );
    assert_eq!(
        archive["harnesses"],
        json!(["claude-code", "codex", "opencode"])
    );
    assert_eq!(call("projects", json!({})).unwrap(), json!([]));
    let export = |harness: &str| {
        call(
            "extract_plugin",
            json!({"id":"sync-example","harness":harness,"folder":exports}),
        )
    };
    assert!(export("pi").is_err());
    assert!(!exports.exists());
    let plan = call("plan", json!({})).unwrap();
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["operations"].as_array().unwrap().len(), 1);
    assert_eq!(plan["operations"][0]["target_id"], "oc");

    fs::copy(&replacement, &file).unwrap();
    assert!(
        export("opencode").is_err(),
        "a changed file must be checked before exporting"
    );
    assert!(!exports.exists());
    assert!(
        call("apply", json!({"plan_id":plan["id"]})).is_err(),
        "a changed file invalidates the plan"
    );
    assert!(!profile.join("opencode.json").exists());
    fs::write(&file, b"incomplete download").unwrap();
    let broken = call("check", json!({})).unwrap();
    assert_eq!(broken["errors"][0]["plugin_id"], "sync-example");
    assert_eq!(
        broken["plan"]["operations"],
        json!([]),
        "a failed check must not install the cached copy"
    );
    assert!(!broken["plan"]["blockers"].as_array().unwrap().is_empty());
    fs::copy(&replacement, &file).unwrap();
    let checked = call("check", json!({})).unwrap();
    assert_eq!(checked["errors"], json!([]), "{checked}");
    let updated = &checked["snapshot"]["registry"]["plugins"][0];
    assert_eq!(
        updated["resolved_project"]["digest"],
        registry_projects::file_digest(&replacement).unwrap()
    );
    assert!(
        call(
            "extract_plugin",
            json!({"id":"sync-example","harness":"opencode",
        "folder":exports,"digest":archive["digest"]})
        )
        .is_err(),
        "an export opened before the new check is stale"
    );
    assert!(!exports.exists());
    // Periodic cache cleaning must keep the checked build even though the Projects list is empty.
    mukade_plugin_factory::projects::sweep_cache(&data);
    assert_eq!(export("opencode").unwrap()["harness"], "opencode");
    let adapter = exports.join("opencode");
    assert!(adapter.join("INSTALL.md").is_file());
    assert!(
        fs::read_to_string(adapter.join("index.js"))
            .unwrap()
            .contains("// second")
    );
    assert!(!exports.join("claude-code").exists());
    assert!(
        export("opencode").is_err(),
        "repeating Export preserves the existing folder"
    );
    assert!(
        !profile.join("opencode.json").exists(),
        "export did not install the plugin"
    );

    call("apply", json!({"plan_id":checked["plan"]["id"]})).unwrap();
    let config: Value =
        serde_json::from_slice(&fs::read(profile.join("opencode.json")).unwrap()).unwrap();
    assert_eq!(config["plugins"].as_array().unwrap().len(), 1);
    assert_eq!(
        call("check", json!({})).unwrap()["plan"]["operations"],
        json!([])
    );
}

#[test]
fn a_repacked_stable_release_can_be_exported_and_does_not_hold_unrelated_removals() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = pack(&repository, root, "checked");
    let repacked = pack(&repository, root, "repacked");
    let (data, profile, exports) = (
        root.join("data"),
        root.join("profile"),
        root.join("exports"),
    );
    add_sync_source(
        &data,
        &repository,
        &profile,
        file.to_str().unwrap(),
        "stable",
        "",
    );
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let revision = call("registry", json!({}))["revision"].clone();
    call(
        "set_removal_policy",
        json!({"revision":revision,"mode":"remove"}),
    );
    let first = call("check", json!({}));
    call("apply", json!({"plan_id":first["plan"]["id"]}));
    let digest = registry_projects::file_digest(&file).unwrap();

    let config_file = profile.join("opencode.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&config_file).unwrap()).unwrap();
    config["plugins"]
        .as_array_mut()
        .unwrap()
        .push(json!("outside@1.0.0"));
    fs::write(&config_file, config.to_string()).unwrap();
    fs::copy(&repacked, &file).unwrap();
    let checked = call("check", json!({}));
    assert_eq!(
        checked["snapshot"]["registry"]["plugins"][0]["resolved_project"]["digest"],
        digest
    );
    assert_eq!(checked["plan"]["blockers"], json!([]));
    let operations = checked["plan"]["operations"].as_array().unwrap();
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0]["kind"], "remove");

    call(
        "extract_plugin",
        json!({"id":"sync-example","harness":"opencode","folder":exports,"digest":digest}),
    );
    assert!(
        fs::read_to_string(exports.join("opencode/index.js"))
            .unwrap()
            .contains("// repacked")
    );
    let applied = call(
        "apply",
        json!({"plan_id":checked["plan"]["id"],"confirm_removals":1}),
    );
    assert_eq!(applied["applied"], 1);
    let remaining: Value = serde_json::from_slice(&fs::read(&config_file).unwrap()).unwrap();
    assert_eq!(remaining["plugins"], json!([config["plugins"][0]]));

    fs::write(&config_file, config.to_string()).unwrap();
    let check = call("check", json!({}));
    fs::write(&file, "an incomplete .mp").unwrap();
    assert!(
        request(
            &data,
            "apply",
            json!({"plan_id":check["plan"]["id"],"confirm_removals":1})
        )
        .is_err()
    );
    assert_eq!(
        fs::read_to_string(&config_file).unwrap(),
        config.to_string()
    );

    fs::copy(&repacked, &file).unwrap();
    let revision = call("registry", json!({}))["revision"].clone();
    call(
        "set_removal_policy",
        json!({"revision":revision,"mode":"immediate"}),
    );
    let synced = call("sync_now", json!({}));
    assert_eq!(synced["applied"], 1, "{synced}");
}

#[test]
fn refresh_repairs_a_damaged_project_cache_when_an_installation_is_missing() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = pack(&repository, root, "stable");
    let (data, profile) = (root.join("data"), root.join("profile"));
    add_sync_source(
        &data,
        &repository,
        &profile,
        file.to_str().unwrap(),
        "stable",
        "",
    );
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let first = call("check", json!({}));
    call("apply", json!({"plan_id":first["plan"]["id"]}));

    let digest = registry_projects::file_digest(&file).unwrap();
    let adapter =
        projects_cache(&data, &digest).join("release/tester/adapters/opencode/INSTALL.md");
    let original = fs::read(&adapter).unwrap();
    fs::write(&adapter, "damaged cache").unwrap();
    fs::write(profile.join("opencode.json"), r#"{"plugins":[]}"#).unwrap();

    let checked = call("check", json!({}));
    assert_eq!(checked["plan"]["blockers"], json!([]), "{checked}");
    assert_eq!(checked["plan"]["operations"][0]["kind"], "install");
    assert_eq!(fs::read(&adapter).unwrap(), original);
    assert_eq!(
        call("apply", json!({"plan_id":checked["plan"]["id"]}))["applied"],
        1
    );
    assert_eq!(registry_projects::file_digest(&file).unwrap(), digest);
}

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(repo)
        .args([
            "-c",
            "user.name=Mukade test",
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
}

#[test]
fn a_repository_containing_only_an_mp_uses_the_archive_at_the_selected_git_ref() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let (data, profile, store) = (
        root.join("data"),
        root.join("profile"),
        root.join("remote store"),
    );
    fs::create_dir_all(&store).unwrap();
    let published = store.join("tester.mp");
    fs::copy(pack(&repository, root, "tagged"), &published).unwrap();
    git(&store, &["init"]);
    git(&store, &["add", "tester.mp"]);
    git(&store, &["commit", "-m", "Publish the first project"]);
    let pin = git(&store, &["rev-parse", "HEAD"]);
    let tagged_digest = registry_projects::file_digest(&published).unwrap();
    fs::copy(pack(&repository, root, "latest"), &published).unwrap();
    git(&store, &["commit", "-am", "Publish the next project"]);
    let latest_digest = registry_projects::file_digest(&published).unwrap();
    let url = Command::new(common::python())
        .args([
            "-c",
            "from pathlib import Path; import sys; print(Path(sys.argv[1]).as_uri())",
        ])
        .arg(&store)
        .output()
        .unwrap();
    assert!(
        url.status.success(),
        "{}",
        String::from_utf8_lossy(&url.stderr)
    );
    let source = String::from_utf8(url.stdout).unwrap();
    add_sync_source(&data, &repository, &profile, source.trim(), "pinned", &pin);
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let resolved = call("resolve", json!({"id":"sync-example"}));
    let mut plugin = resolved["registry"]["plugins"][0].clone();
    assert_eq!(plugin["upstream_revision"], pin);
    assert_eq!(plugin["resolved_project"]["digest"], tagged_digest);
    let plan = call("plan", json!({}));
    assert_eq!(plan["blockers"], json!([]), "{plan}");
    assert_eq!(plan["operations"][0]["kind"], "install");

    // Changing the normal Sync update policy should discover the next archive in the same source.
    plugin["policy"] = json!("head");
    plugin["pinned_version"] = json!("");
    call(
        "save_plugin",
        json!({"revision":resolved["registry"]["revision"], "plugin":plugin}),
    );
    assert!(
        !call("plan", json!({}))["blockers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        request(
            &data,
            "extract_plugin",
            json!({"id":"sync-example", "harness":"claude-code",
        "folder":root.join("unchecked")})
        )
        .is_err()
    );
    let checked = call("check", json!({}));
    assert_eq!(checked["errors"], json!([]), "{checked}");
    assert_eq!(
        checked["snapshot"]["registry"]["plugins"][0]["resolved_project"]["digest"],
        latest_digest
    );
    let out = root.join("claude-export");
    call(
        "extract_plugin",
        json!({"id":"sync-example","harness":"claude-code","folder":out}),
    );
    assert!(out.join("claude-code/.claude-plugin/plugin.json").is_file());
    assert_eq!(call("projects", json!({})), json!([]));
}

#[test]
fn desktop_opens_before_enrollment_and_only_installs_the_reviewed_revision() {
    let Some(repository) = repository() else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let packed = temp.path().join("packed");
    let profile = temp.path().join("profile");
    fs::create_dir(&packed).unwrap();
    fs::create_dir(&profile).unwrap();
    let file = pack(&repository, &packed, "collection");
    let call = |action: &str, payload: Value| request(&data, action, payload).unwrap();
    let registry = || call("registry", json!({}));
    let current = registry();
    let mut settings = current["settings"].clone();
    settings["python"] = json!(common::python());
    settings["factory_path"] = json!(repository);
    call(
        "settings",
        json!({"revision":current["revision"],"settings":settings}),
    );
    call(
        "save_target",
        json!({"revision":registry()["revision"],"target":{
        "id":"oc","harness":"opencode","name":"OpenCode","root":profile,"executable":"","enabled":true}}),
    );
    let open = || call("open_project", json!({"path":file,"defer_native":true}));
    let first = open();
    let pending = first["native_pending"].clone();
    assert_eq!(pending["id"], "tester");
    assert_eq!(pending["revision"]["digest"], first["digest"]);
    assert!(first["native"].is_null());
    assert_eq!(
        call("project", json!({"id":"tester"}))["digest"],
        first["digest"]
    );
    assert_eq!(registry()["plugins"], json!([]));
    let workflows = packed.join("native-workflows.json");
    fs::write(&workflows, b"{}").unwrap();
    assert!(
        request(&data, "sync_project", pending.clone())
            .unwrap_err()
            .to_string()
            .contains("changed")
    );
    fs::remove_file(workflows).unwrap();
    let original = fs::read(&file).unwrap();
    fs::write(&file, b"another version").unwrap();
    assert!(request(&data, "sync_project", pending.clone()).is_err());
    assert_eq!(registry()["plugins"], json!([]));
    fs::write(&file, original).unwrap();
    assert_eq!(call("sync_project", pending)["applied"], 3);
    let next = open();
    assert_eq!(
        call("sync_project", next["native_pending"].clone())["applied"],
        0
    );
    assert_eq!(
        call("scan", json!({}))["inventory"][0]["plugins"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}
