//! `mukade-plugin-cli` runs both halves of Mukade's actions, under its own name, and takes the command line
//! `mukade plugins …` hands it whole.
use serde_json::{Value, json};
use std::process::Command;

fn plugins(data: &std::path::Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_mukade-plugin-cli"))
        .args(args)
        .env("MUKADE_DATA_DIR", data)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn plugins_answers_management_and_synthesis_and_the_forwarded_form() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path();
    assert_eq!(plugins(data, &["--identity"])["name"], "mukade-plugin-cli");
    assert_eq!(plugins(data, &[])["jobs"], json!([]));
    assert_eq!(plugins(data, &["projects"]), json!([]));
    assert_eq!(
        plugins(data, &["plugins", "registry"]),
        plugins(data, &["registry"])
    );
    for (program, name) in [
        (env!("CARGO_BIN_EXE_muro"), "muro"),
        (env!("CARGO_BIN_EXE_mukade-plugins"), "mukade-plugins"),
        (env!("CARGO_BIN_EXE_mukade-synthesis"), "mukade-synthesis"),
    ] {
        let out = Command::new(program).arg("--identity").output().unwrap();
        let identity: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(identity["name"], name);
    }
}
