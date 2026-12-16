//! `mukade-chat` as a program: an operation alone is `chat <operation>`, what `mukade` hands over
//! is taken whole, and `--serve` answers the window's requests, the chat's included.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A data folder and a home of this test's own: no chat service of the machine is asked.
fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("mukade-chat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("home")).unwrap();
    folder
}

fn mukade_chat(folder: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mukade-chat"))
        .args(args)
        .env("MUKADE_DATA_DIR", folder.join("data"))
        .env("HOME", folder.join("home"))
        .env("USERPROFILE", folder.join("home"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mukade-chat starts");
    let _ = child
        .stdin
        .take()
        .expect("piped")
        .write_all(input.as_bytes());
    child.wait_with_output().expect("mukade-chat ends")
}

/// The lines a successful run printed.
fn lines(out: &Output) -> Vec<String> {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn an_operation_alone_is_a_chat_operation_and_the_whole_form_is_the_same() {
    let folder = folder("operation");
    let short = lines(&mukade_chat(&folder, &["status"], ""));
    let whole = lines(&mukade_chat(&folder, &["chat", "status"], ""));
    assert_eq!(short, whole);
    assert!(short[0].contains(r#""status":"stopped""#), "{}", short[0]);

    let unknown = mukade_chat(&folder, &["sessions"], "");
    assert_eq!(unknown.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("unknown chat command sessions"),
        "{}",
        String::from_utf8_lossy(&unknown.stderr)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn what_mukade_hands_over_is_taken_whole() {
    let folder = folder("handed");
    // `ask remote` and `models remote` are refused for want of the endpoint (exit 2): with `chat`
    // put before them they would be unknown chat commands (exit 1).
    for args in [
        &["ask", "remote", "hello", "--endpoint", "none"][..],
        &["models", "remote", "--endpoint", "none"][..],
    ] {
        let out = mukade_chat(&folder, args, "");
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {said}");
        assert!(said.contains("no endpoint named none"), "{args:?}: {said}");
    }
    // `endpoints` is the same list with and without `chat` before it.
    assert!(
        mukade_chat(&folder, &["endpoints", "list"], "")
            .status
            .success()
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn serve_names_the_protocol_and_answers_the_chat() {
    let folder = folder("serve");
    let answered = lines(&mukade_chat(
        &folder,
        &["--serve"],
        "{\"id\":1,\"op\":\"chat_status\",\"args\":{}}\n",
    ));
    assert!(
        answered[0].contains(r#""schema":"mukade.serve/1""#),
        "{}",
        answered[0]
    );
    assert!(
        answered[1].starts_with(r#"{"id":1,"ok":true,"result":{"state":"stopped""#),
        "{}",
        answered[1]
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn identity_names_mukade_chat_and_takes_no_arguments() {
    let folder = folder("identity");
    let said = lines(&mukade_chat(&folder, &["--identity"], ""));
    assert!(
        said[0].starts_with(&format!(
            r#"{{"name":"mukade-chat","version":"{}","#,
            env!("CARGO_PKG_VERSION")
        )),
        "{}",
        said[0]
    );
    assert!(said[0].contains(r#""target":""#), "{}", said[0]);

    let extra = mukade_chat(&folder, &["--identity", "extra"], "");
    assert!(!extra.status.success());
    assert!(
        String::from_utf8_lossy(&extra.stderr).contains("--identity takes no arguments"),
        "{}",
        String::from_utf8_lossy(&extra.stderr)
    );
    let _ = std::fs::remove_dir_all(&folder);
}
