use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn synthesis_lists_projects_and_accepts_json_on_stdin() {
    let home = tempfile::tempdir().unwrap();
    let mut cli = Command::new(env!("CARGO_BIN_EXE_mukade-synthesis"));
    cli.env("MUKADE_DATA_DIR", home.path());
    let projects = cli.output().unwrap();
    assert!(
        projects.status.success(),
        "{}",
        String::from_utf8_lossy(&projects.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&projects.stdout).unwrap(),
        json!([])
    );
    let mut child = cli
        .env("MUKADE_TEST_KEY", "private")
        .args(["env_present", "--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"name":"MUKADE_TEST_KEY"}"#)
        .unwrap();
    let response = child.wait_with_output().unwrap();
    assert!(response.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&response.stdout).unwrap(),
        json!({"set":true})
    );
}

#[test]
fn synthesis_refuses_sync_and_internal_registry_operations() {
    for action in [
        "apply",
        "sync_now",
        "save_target",
        "save_projects",
        "recover_jobs",
    ] {
        let error = mukade_plugin_core::synthesis::request(action, json!({})).unwrap_err();
        assert!(error.to_string().contains("Unsupported plugin action"));
    }
}
