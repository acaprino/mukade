use mukade_plugin_registry::request;
use serde_json::json;
use std::fs;

#[test]
fn import_reviews_the_exact_list_and_its_instructions_without_taking_control_of_profiles() {
    let temp = tempfile::tempdir().unwrap();
    let old = temp.path().join("old");
    let data = temp.path().join("new");
    let custom = old.join("custom-instructions/example/notes");
    fs::create_dir_all(&custom).unwrap();
    let note = custom.join("rule.md");
    fs::write(&note, "original").unwrap();
    let profile = temp.path().join("profile");
    fs::create_dir_all(&profile).unwrap();
    let registry = json!({"schema":1,"revision":44,"settings":{"auto_sync":true,"python":"unsafe","agent":"opencode"},
        "projects":[{"id":"example","path":temp.path().join("example.mp")}],
        "targets":[{"id":"oc","name":"OpenCode","harness":"opencode","root":profile,"enabled":true,"exclusive":true,"executable":"/old/launcher"}],
        "plugins":[{"id":"example","name":"Example","source":"/legacy-cache","project":"example","targets":["oc"],"policy":"head","distributions":[]}]});
    fs::write(old.join("registry.json"), registry.to_string()).unwrap();
    let preview = || {
        request(
            &data,
            "import_muro",
            json!({"directory":old,"include_ai":true}),
        )
        .unwrap()
    };
    let first = preview();
    assert_eq!(first["imported"], false);
    assert!(!data.join("registry.json").exists());
    let commit = |token| {
        request(
            &data,
            "import_registry",
            json!({"directory":old,"include_ai":true,"revision":0,"confirm":token}),
        )
    };
    fs::write(&note, "amended").unwrap();
    assert!(commit(&first["review"]).is_err());
    let result = commit(&preview()["review"]).unwrap();
    assert_eq!(result["imported"], true);
    let list = request(&data, "registry", json!({})).unwrap();
    assert_eq!(list["revision"], 1);
    assert_eq!(list["settings"]["ai"]["harness"], "opencode");
    assert_eq!(list["settings"]["auto_sync"], false);
    assert!(list["settings"]["python"].is_null());
    assert_eq!(list["targets"][0]["enabled"], false);
    assert_eq!(list["targets"][0]["executable"], "");
    assert!(list["targets"][0]["exclusive"].is_null());
    assert_eq!(
        list["plugins"][0]["source"],
        registry["projects"][0]["path"]
    );
    assert_eq!(
        fs::read_to_string(data.join("custom-instructions/example/notes/rule.md")).unwrap(),
        "amended"
    );
    assert_eq!(fs::read_to_string(note).unwrap(), "amended");
    assert_eq!(
        fs::read_to_string(old.join("registry.json")).unwrap(),
        registry.to_string()
    );
    assert!(request(&data, "import_registry", json!({"directory":old})).is_err());
}
