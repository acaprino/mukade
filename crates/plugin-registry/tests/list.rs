use mukade_plugin_registry::request;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;

fn write(path: &Path, contents: Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents.to_string()).unwrap();
}

fn entry(path: &Path) -> Value {
    json!({"id":"selected","name":"My plugin","source":path,"policy":"head","targets":[],"distributions":[]})
}

#[test]
fn one_selection_in_two_catalogs_survives_reordering_and_never_switches_plugins() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("registry");
    let store = tmp.path().join("store");
    let claude = store.join(".claude-plugin/marketplace.json");
    let codex = store.join(".agents/plugins/marketplace.json");
    let a = json!({"name":"alpha","source":"./alpha","version":"1"});
    let b = json!({"name":"beta","source":"./beta","version":"2"});
    write(&claude, json!({"plugins":[b,a]}));
    write(
        &codex,
        json!({"plugins":[{"name":"alpha","source":{"source":"local","path":"./alpha"}}]}),
    );
    write(
        &store.join("alpha/.codex-plugin/plugin.json"),
        json!({"name":"alpha","version":"1"}),
    );
    write(
        &store.join("beta/package.json"),
        json!({"name":"beta","version":"2","pi":{}}),
    );
    let mut draft = entry(&store);
    let preview = request(&data, "inspect_plugin_source", json!({"plugin":draft})).unwrap();
    assert_eq!(preview, json!({"plugins":["alpha","beta"],"harnesses":[]}));
    assert_eq!(
        request(&data, "registry", json!({})).unwrap()["plugins"],
        json!([])
    );
    draft["store_plugin"] = json!("alpha");
    request(&data, "save_plugin", json!({"plugin":draft,"revision":0})).unwrap();
    let check = || request(&data, "check", json!({})).unwrap();
    let first = check();
    let p = &first["snapshot"]["registry"]["plugins"][0];
    assert_eq!(p["distributions"].as_array().unwrap().len(), 2);
    assert_eq!(p["distributions"][0]["harness"], "claude-code");
    assert_eq!(p["distributions"][1]["harness"], "codex");
    write(&claude, json!({"plugins":[a,b]}));
    assert_eq!(
        check()["snapshot"]["registry"]["plugins"][0]["store_plugin"],
        "alpha"
    );
    write(&claude, json!({"plugins":[b]}));
    write(&codex, json!({"plugins":[]}));
    let failed = check();
    assert_eq!(failed["errors"][0]["plugin_id"], "selected");
    assert_eq!(
        failed["snapshot"]["registry"]["plugins"][0]["store_plugin"],
        "alpha"
    );
    assert_eq!(failed["plan"]["operations"], json!([]));
    write(&claude, json!({"plugins":[a,b]}));
    assert!(
        check()["snapshot"]["registry"]["plugins"][0]
            .get("source_error")
            .is_none()
    );
}

#[test]
fn a_single_store_entry_is_remembered_even_when_the_store_grows() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("registry");
    let store = tmp.path().join("store");
    let catalog = store.join(".claude-plugin/marketplace.json");
    let a = json!({"name":"first","source":"./plugins/first"});
    write(&catalog, json!({"plugins":[a]}));
    write(&store.join("plugins/first/info.json"), json!({}));
    write(
        &store.join("adapters/pi/package.json"),
        json!({"name":"first","version":"1","pi":{}}),
    );
    request(
        &data,
        "save_plugin",
        json!({"plugin":entry(&store),"revision":0}),
    )
    .unwrap();
    let resolve = || request(&data, "resolve", json!({"id":"selected"})).unwrap();
    let first = resolve();
    assert_eq!(first["registry"]["plugins"][0]["store_plugin"], "first");
    assert_eq!(
        first["registry"]["plugins"][0]["distributions"][1]["harness"],
        "pi"
    );
    write(
        &catalog,
        json!({"plugins":[{"name":"another","source":"./another"},a]}),
    );
    assert_eq!(resolve()["registry"]["plugins"][0]["store_plugin"], "first");
}

#[test]
fn git_updates_the_selected_subdirectory_and_keeps_a_pin() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("registry");
    let repo = tmp.path().join("repository");
    fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&repo)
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
    };
    git(&["init", "-b", "main"]);
    let publish = |version: &str| {
        write(
            &repo.join("plugin/package.json"),
            json!({"name":"one","version":version,"pi":{},"opencode":{}}),
        );
        git(&["add", "plugin"]);
        git(&["commit", "-m", version]);
    };
    publish("1");
    git(&["tag", "v1"]);
    let mut plugin = entry(&repo);
    plugin["source"] = json!(format!(
        "{}#plugin",
        url::Url::from_directory_path(&repo).unwrap()
    ));
    request(&data, "save_plugin", json!({"plugin":plugin,"revision":0})).unwrap();
    let resolve = || request(&data, "resolve", json!({"id":"selected"})).unwrap();
    assert_eq!(
        resolve()["registry"]["plugins"][0]["distributions"][0]["version"],
        "1"
    );
    publish("2");
    let updated = resolve();
    let mut next = updated["registry"]["plugins"][0].clone();
    assert_eq!(next["distributions"][1]["version"], "2");
    next["policy"] = json!("pinned");
    next["pinned_version"] = json!("v1");
    request(
        &data,
        "save_plugin",
        json!({"plugin":next,"revision":updated["registry"]["revision"]}),
    )
    .unwrap();
    assert_eq!(
        resolve()["registry"]["plugins"][0]["distributions"][0]["version"],
        "1"
    );
}

#[test]
fn an_unavailable_source_cannot_block_a_healthy_plugin_or_reuse_an_old_plan() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("registry");
    let source = tmp.path().join("alpha");
    let pi = tmp.path().join("pi");
    fs::create_dir(&pi).unwrap();
    let package = source.join("package.json");
    write(&package, json!({"name":"alpha","version":"1","pi":{}}));
    let target =
        json!({"id":"pi","name":"Pi","harness":"pi","executable":"pi","root":pi,"enabled":true});
    request(&data, "save_target", json!({"revision":0,"target":target})).unwrap();
    let mut plugin = entry(&source);
    plugin["targets"] = json!(["pi"]);
    request(&data, "save_plugin", json!({"revision":1,"plugin":plugin})).unwrap();
    let mut missing = entry(&tmp.path().join("missing"));
    missing["id"] = json!("unavailable");
    missing["targets"] = json!(["pi"]);
    request(&data, "save_plugin", json!({"revision":2,"plugin":missing})).unwrap();
    let checked = request(&data, "check", json!({})).unwrap();
    assert_eq!(checked["errors"][0]["plugin_id"], "unavailable");
    assert_eq!(checked["plan"]["operations"].as_array().unwrap().len(), 1);
    write(&package, json!({"name":"alpha","version":"2","pi":{}}));
    let settings = pi.join("settings.json");
    let old = request(
        &data,
        "apply",
        json!({"allow_blocked":true,"plan_id":checked["plan"]["id"]}),
    );
    assert!(old.is_err() || old.unwrap()["applied"] == 0);
    assert!(!settings.exists());
    let synced = request(&data, "sync_now", json!({})).unwrap();
    assert_eq!(synced["applied"], 1, "{synced}");
    assert_eq!(synced["inventory"][0]["plugins"][0]["version"], "2");
    let before = fs::read(&settings).unwrap();
    fs::rename(&source, tmp.path().join("moved")).unwrap();
    let blocked = request(&data, "sync_now", json!({})).unwrap();
    assert_eq!(blocked["sync"]["plan"]["operations"], json!([]));
    assert_eq!(fs::read(settings).unwrap(), before);
}
