use serde_json::{Value, json};
use std::process::Command;

fn cli(data: &std::path::Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mukade-plugins"));
    command.env("MUKADE_DATA_DIR", data);
    command
}

#[test]
fn management_uses_the_portable_registry_and_enforces_public_settings() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path();
    let input = data.join("switch.json");
    std::fs::write(
        &input,
        r#"{"revision":0,"auto_sync":false,"watch_local":true}"#,
    )
    .unwrap();
    let write = cli(data)
        .args(["settings", "--input"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        write.status.success(),
        "{}",
        String::from_utf8_lossy(&write.stderr)
    );
    let out = cli(data).output().unwrap();
    let list: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(list["registry"]["settings"]["watch_local"], true);
    assert_eq!(
        list["registry"],
        mukade_plugin_core::registry::service::read_registry(&data.join("plugins")).unwrap()
    );
    assert_eq!(list["jobs"], json!([]));
    std::fs::write(
        &input,
        r#"{"revision":1,"settings":{"python":"forbidden"}}"#,
    )
    .unwrap();
    let denied = cli(data)
        .args(["settings", "--input"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("Only AI settings"));
}

#[test]
fn management_refuses_project_writes_and_private_actions() {
    for action in [
        "create_project",
        "delete_project",
        "save_projects",
        "relocate_project",
    ] {
        let error = mukade_plugin_core::management::request(action, json!({})).unwrap_err();
        assert!(error.to_string().contains("Unsupported plugin action"));
    }
}

#[test]
fn cli_routes_installed_skills_without_a_package_or_an_authoring_service() {
    let home = tempfile::tempdir().unwrap();
    let profile = home.path().join("pi");
    let skill = profile.join("local/skills/review");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: review\ndescription: Check a screen\n---\nReview it.",
    )
    .unwrap();
    std::fs::write(profile.join("settings.json"), r#"{"packages":["./local"]}"#).unwrap();
    let call = |action: &str, request: Value| {
        let file = home.path().join("payload.json");
        std::fs::write(&file, request.to_string()).unwrap();
        let out = cli(home.path())
            .args([action, "--input"])
            .arg(file)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{action}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    call(
        "save_target",
        json!({"revision":0,"target":{"id":"pi","name":"Pi","harness":"pi","enabled":true,"executable":"pi","root":profile}}),
    );
    let preview = call("orchestration", json!({"target_id":"pi","suggest":true}));
    let intent = &preview["routes"]["intents"][0];
    assert_eq!(
        intent["steps"],
        json!(["./local/skills/review"]),
        "{preview}"
    );
    call(
        "save_orchestration",
        json!({"target_id":"pi","revision":preview["revision"],"routes":preview["routes"],"confirm":preview["review"]}),
    );
    let hook = call("session_start", json!({"target_id":"pi"}));
    assert_eq!(
        hook["hookSpecificOutput"]["additionalContext"],
        preview["active"]["prompt"]
    );
    let refresh = call("post_tool_use", json!({"target_id":"pi"}));
    assert_eq!(
        refresh["hookSpecificOutput"],
        json!({"hookEventName":"PostToolUse","additionalContext":""})
    );
    let choice = call(
        "dispatch",
        json!({"target_id":"pi","task":"The form feels confusing"}),
    );
    assert_eq!(choice["status"], "selection_required");
    assert_eq!(choice["context"]["intents"][0]["id"], intent["id"]);
}
