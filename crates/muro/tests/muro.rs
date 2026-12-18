//! `muro` runs both halves of Muro's actions, under its own name, and takes the command line
//! `mukade plugins …` hands it whole.
use serde_json::{Value, json};
use std::process::Command;

fn muro(data: &std::path::Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_muro"))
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
fn muro_answers_management_and_synthesis_and_the_forwarded_form() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path();
    assert_eq!(muro(data, &["--identity"])["name"], "muro");
    assert_eq!(muro(data, &[])["jobs"], json!([]));
    assert_eq!(muro(data, &["projects"]), json!([]));
    assert_eq!(
        muro(data, &["plugins", "registry"]),
        muro(data, &["registry"])
    );
    for (program, name) in [
        (env!("CARGO_BIN_EXE_mukade-plugins"), "mukade-plugins"),
        (env!("CARGO_BIN_EXE_mukade-synthesis"), "mukade-synthesis"),
    ] {
        let out = Command::new(program).arg("--identity").output().unwrap();
        let identity: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(identity["name"], name);
    }
}
