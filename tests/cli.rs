//! The command line, end to end: the real binary over the fixtures, on a scratch store.
//!
//! Everything runs with the four store variables pointing inside Cargo's scratch area, so no real
//! store is in reach.

mod support;

use mukade::model::HarnessId;
use mukade::reader::for_harness;
use mukade::roots::StoreRoots;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

use support::{BIN, cli, cli_code, stage_fixture};

fn dump(harness: HarnessId, id: &str) -> (PathBuf, Value) {
    let scratch = support::scratch(harness, &format!("cli-dump-{}", harness.as_str()));
    let _ = stage_fixture(harness, &scratch);
    let (ok, stdout, stderr) = cli(&scratch, &["dump", harness.as_str(), id]);
    assert!(ok, "dump failed: {stderr}");
    let doc: Value = serde_json::from_str(&stdout).expect("dump prints one JSON document");
    (scratch, doc)
}

fn write_document(dest: HarnessId, doc: &Value, tag: &str, extra: &[&str]) -> (PathBuf, Value) {
    let scratch = support::scratch(dest, tag);
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(doc).unwrap()).unwrap();
    let mut args = vec!["write", dest.as_str(), file.to_str().unwrap()];
    args.extend_from_slice(extra);
    let (ok, stdout, stderr) = cli(&scratch, &args);
    assert!(ok, "write failed: {stderr}");
    let printed: Value =
        serde_json::from_str(stdout.lines().last().unwrap()).expect("write prints one JSON line");
    (scratch, printed)
}

#[test]
fn dump_prints_the_conversation_as_one_message_per_step() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    assert_eq!(doc["meta"]["harness"], "claude_code");
    assert_eq!(doc["meta"]["harness_version"], "2.1.311");
    let messages = doc["messages"].as_array().expect("messages");
    let first_assistant = messages
        .iter()
        .find(|m| m["role"] == "assistant")
        .expect("an assistant message");
    let kinds: Vec<&str> = first_assistant["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec!["thinking", "text", "tool_use", "tool_use"],
        "the two parallel calls stay together"
    );
    assert_eq!(
        first_assistant["content"][0]["opaque"]["signature"],
        "h27-mock-signature"
    );

    let first_results = messages
        .iter()
        .find(|m| m["content"][0]["type"] == "tool_result")
        .expect("a results message");
    assert_eq!(first_results["content"].as_array().unwrap().len(), 2);

    // L4: the source's own compaction summary travels as a user message.
    let summaries: Vec<&str> = messages
        .iter()
        .filter_map(|m| m["content"][0]["text"].as_str())
        .filter(|t| t.contains("H27-SUMMARY"))
        .collect();
    assert!(
        !summaries.is_empty(),
        "the source summary is in the document"
    );
    assert!(
        messages.iter().any(|m| m["compaction"].is_object()),
        "and it is marked as a compaction"
    );
}

#[test]
fn list_reports_the_session_it_can_read() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-list");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let (ok, stdout, stderr) = cli(&scratch, &["list", "claude_code"]);
    assert!(ok, "{stderr}");
    let line: Value = serde_json::from_str(stdout.lines().next().expect("one line")).unwrap();
    assert_eq!(line["id"], "c45db7bc-542c-4201-89de-b590c6fdb797");
    assert!(line["location"].as_str().unwrap().ends_with(".jsonl"));
}

/// The pair the bench uses: `dump` a source session, `write` it into another harness, read it back.
#[test]
fn dump_then_write_produces_a_session_the_destination_reader_understands() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let (scratch, printed) = write_document(
        HarnessId::Pi,
        &doc,
        "cli-write-pi",
        &[
            "--dest-version",
            "1.2.0",
            "--dest-protocol",
            "anthropic-messages",
        ],
    );
    let location = printed["location"].as_str().expect("a location");
    // Inside the test's own scratch store, wherever the scratch root is.
    assert!(Path::new(location).starts_with(&scratch), "{location}");
    assert_eq!(printed["resume"][0], "pi");

    let back = mukade::reader::pi::read_file(Path::new(location)).expect("read back");
    assert_eq!(back.meta.id, printed["id"].as_str().unwrap());
    let texts: Vec<String> = back
        .conversation()
        .filter_map(|e| match &e.kind {
            mukade::model::Kind::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t.starts_with("H27-TOOLS read")),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("H27-SUMMARY")),
        "the summary survived the hop"
    );
    assert!(
        back.interrupted_last_turn(),
        "the killed last turn is still a user turn with no reply"
    );
}

#[test]
fn write_into_the_same_harness_round_trips_the_conversation() {
    let (_, doc) = dump(HarnessId::Codex, "01a17e07");
    let (_, printed) = write_document(
        HarnessId::Codex,
        &doc,
        "cli-write-codex",
        &[
            "--dest-version",
            "0.164.0",
            "--dest-shell",
            "powershell",
            "--model-provider",
            "h27",
        ],
    );
    // The dump and the write agree on the conversation: read the written rollout back.
    let back = mukade::reader::codex::read_file(Path::new(printed["location"].as_str().unwrap()))
        .expect("read back");
    let source = mukade::reader::codex::read_file(&support::source_path(HarnessId::Codex)).unwrap();
    assert_eq!(
        support::roundtrip_script(&back),
        support::roundtrip_script(&source)
    );
    assert_eq!(
        back.meta.cwd, source.meta.cwd,
        "the project travels with the session"
    );
}

#[test]
fn detect_recognizes_a_store_and_root_infers_its_harness() {
    let scratch = support::scratch(HarnessId::Pi, "cli-detect-pi");
    let home = scratch.join("home");
    let _ = stage_fixture(HarnessId::Pi, &scratch);
    let (ok, stdout, stderr) = cli(&scratch, &["detect", home.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    let doc: Value = serde_json::from_str(&stdout).unwrap();
    let harnesses: Vec<&str> = doc["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["harness"].as_str().unwrap())
        .collect();
    assert_eq!(harnesses, vec!["pi"], "{doc}");

    // The harness can be omitted: the directory's own layout says it.
    let (ok, stdout, stderr) = cli(&scratch, &["list", "--root", home.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    let line: Value = serde_json::from_str(stdout.lines().next().expect("one line")).unwrap();
    assert_eq!(line["id"], "01a17e17-9f07-743d-8072-8b3b13d65ab5");
}

#[test]
fn an_empty_root_and_an_ambiguous_root_are_refused_for_inference() {
    let scratch = support::scratch(HarnessId::Pi, "cli-detect-empty");
    let home = scratch.join("home");
    let (ok, stdout, _) = cli(&scratch, &["detect", home.to_str().unwrap()]);
    assert!(ok);
    let doc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(doc["candidates"].as_array().unwrap().len(), 0);
    let (ok, _, stderr) = cli(&scratch, &["list", "--root", home.to_str().unwrap()]);
    assert!(!ok);
    assert!(stderr.contains("no harness store recognized"), "{stderr}");

    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-detect-ambiguous");
    let home = scratch.join("home");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let _ = stage_fixture(HarnessId::Pi, &scratch);
    let (ok, _, stderr) = cli(&scratch, &["list", "--root", home.to_str().unwrap()]);
    assert!(!ok);
    assert!(stderr.contains("more than one"), "{stderr}");
}

/// A portable JanuraCode copy below `app`: OpenCode's database under the app's data folder and
/// the engine in its Electron resources. Answers the database and the engine.
fn portable_januracode(app: &Path) -> (PathBuf, PathBuf) {
    let db = app.join("data/share/opencode/opencode.db");
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    std::fs::write(&db, b"SQLite format 3\0rest of the file").unwrap();
    let engine = app.join(if cfg!(windows) {
        "resources/opencode-cli/opencode.exe"
    } else {
        "resources/opencode-cli/opencode"
    });
    std::fs::create_dir_all(engine.parent().unwrap()).unwrap();
    std::fs::write(&engine, b"engine").unwrap();
    (db, engine)
}

#[test]
fn scan_reports_every_installation_below_a_folder() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-scan");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let (db, engine) = portable_januracode(&scratch.join("apps/JanuraCode"));

    let (ok, stdout, stderr) = cli(&scratch, &["scan", scratch.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    let doc: Value = serde_json::from_str(&stdout).expect("scan prints one JSON document");
    assert_eq!(doc["truncated"], false, "{doc}");
    let found: Vec<(&str, PathBuf, Option<PathBuf>)> = doc["installations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|found| {
            (
                found["harness"].as_str().unwrap(),
                PathBuf::from(found["store"].as_str().unwrap()),
                found["exe"].as_str().map(PathBuf::from),
            )
        })
        .collect();
    assert_eq!(
        found,
        vec![
            ("opencode", db, Some(engine)),
            ("claude_code", scratch.join("home"), None),
        ],
        "{doc}"
    );
}

#[test]
fn scan_honours_its_depth() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-scan-depth");
    let _ = portable_januracode(&scratch.join("apps/JanuraCode"));
    let (ok, stdout, stderr) = cli(
        &scratch,
        &["scan", scratch.to_str().unwrap(), "--depth", "2"],
    );
    assert!(ok, "{stderr}");
    let doc: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(doc["installations"].as_array().unwrap().len(), 0, "{doc}");
    assert_eq!(doc["truncated"], true, "{doc}");

    let (ok, _, stderr) = cli(
        &scratch,
        &["scan", scratch.to_str().unwrap(), "--depth", "x"],
    );
    assert!(!ok);
    assert!(stderr.contains("--depth"), "{stderr}");
}

#[test]
fn root_accepts_a_folder_that_holds_one_installation() {
    let scratch = support::scratch(HarnessId::Pi, "cli-root-parent");
    let _ = stage_fixture(HarnessId::Pi, &scratch);
    // The scratch folder is not a store: the Pi store is its `home` child.
    let (ok, stdout, stderr) = cli(&scratch, &["list", "--root", scratch.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    let line: Value = serde_json::from_str(stdout.lines().next().expect("one line")).unwrap();
    assert_eq!(line["id"], "01a17e17-9f07-743d-8072-8b3b13d65ab5");
}

#[test]
fn a_root_holding_several_installations_names_them() {
    let scratch = support::scratch(HarnessId::Pi, "cli-root-several");
    let _ = portable_januracode(&scratch.join("apps/one"));
    let _ = portable_januracode(&scratch.join("apps/two"));
    let (ok, _, stderr) = cli(
        &scratch,
        &[
            "list",
            "opencode",
            "--root",
            scratch.join("apps").to_str().unwrap(),
        ],
    );
    assert!(!ok);
    assert!(stderr.contains("more than one"), "{stderr}");
    // Both stores are named, so the caller can pass one of them.
    assert_eq!(stderr.matches("opencode.db").count(), 2, "{stderr}");
}

#[test]
fn hop_writes_into_the_installation_dest_root_names() {
    let scratch = support::scratch(HarnessId::Pi, "cli-dest-root");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    // A second Pi, kept in a folder of its own: recognized by its provider configuration.
    let portable = scratch.join("portable");
    let agent = portable.join("pi/agent");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("models.json"), br#"{"providers":{}}"#).unwrap();
    let (ok, stdout, stderr) = cli(
        &scratch,
        &[
            "hop",
            "claude_code",
            "c45db7bc",
            "pi",
            "--dest-root",
            portable.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
        ],
    );
    assert!(ok, "{stderr}");
    let printed: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    let location = PathBuf::from(printed["location"].as_str().unwrap());
    assert!(
        location.starts_with(&agent),
        "{} is not in {}",
        location.display(),
        agent.display()
    );
}

#[test]
fn hop_into_a_vago_portable_writes_its_store_and_resumes_with_its_launcher() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dest-vago-portable");
    let _ = stage_fixture(HarnessId::Codex, &scratch);
    let portable = scratch.join("claude-work");
    let home = portable.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let launcher_name = if cfg!(windows) {
        "claude.exe"
    } else {
        "claude"
    };
    let launcher = portable.join(launcher_name);
    std::fs::write(&launcher, b"launcher").unwrap();
    let marker = serde_json::json!({
        "schema": "vago.portable/1",
        "requires": ["env", "unset", "guards"],
        "harness": "claude_code",
        "name": "claude-work",
        "home": "home",
        "program": {
            "source": "npm",
            "package": "@anthropic-ai/claude-code",
            "current": "2.1.340"
        },
        "env": {
            "CLAUDE_CONFIG_DIR": { "home": "." }
        }
    });
    std::fs::write(
        portable.join(mukade::vago::marker::MARKER_FILE),
        marker.to_string(),
    )
    .unwrap();

    let (ok, stdout, stderr) = cli(
        &scratch,
        &[
            "hop",
            "codex",
            "01a17e07",
            "claude_code",
            "--dest-root",
            portable.to_str().unwrap(),
            "--dest-version",
            "2.1.340",
        ],
    );
    assert!(ok, "{stderr}");
    let printed: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    let location =
        mukade::vago::marker::canonicalize_clean(Path::new(printed["location"].as_str().unwrap()));
    let expected_home = mukade::vago::marker::canonicalize_clean(&home);
    assert!(
        location.starts_with(&expected_home),
        "{} is not in {}",
        location.display(),
        expected_home.display()
    );
    let expected_launcher = mukade::vago::marker::canonicalize_clean(&launcher);
    assert_eq!(
        mukade::vago::marker::canonicalize_clean(Path::new(printed["resume"][0].as_str().unwrap())),
        expected_launcher
    );
}

#[test]
fn hop_into_wrong_harness_or_incompatible_vago_portable_is_refused_without_writing() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dest-vago-refused");
    let _ = stage_fixture(HarnessId::Codex, &scratch);

    let claude_box = scratch.join("claude-work");
    std::fs::create_dir_all(claude_box.join("home")).unwrap();
    std::fs::write(
        claude_box.join(mukade::vago::marker::MARKER_FILE),
        serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env"],
            "harness": "claude_code",
            "name": "claude-work",
            "home": "home",
            "program": { "source": "npm", "current": "2.1.340" },
            "env": { "CLAUDE_CONFIG_DIR": { "home": "." } }
        })
        .to_string(),
    )
    .unwrap();
    let before = support::files_under(&claude_box);
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "codex",
            "01a17e07",
            "codex",
            "--dest-root",
            claude_box.to_str().unwrap(),
            "--dest-version",
            "0.172.0",
        ],
    );
    assert_ne!(code, Some(0), "{stdout}");
    assert!(stderr.contains("claude_code portable copy"), "{stderr}");
    assert_eq!(support::files_under(&claude_box), before);

    let future_box = scratch.join("future-claude");
    std::fs::create_dir_all(future_box.join("home")).unwrap();
    std::fs::write(
        future_box.join(mukade::vago::marker::MARKER_FILE),
        r#"{"schema":"vago.portable/1","requires":["future_cap"],"harness":"claude_code","name":"future","home":"home","program":{"source":"npm","current":"3.0.0"}}"#,
    )
    .unwrap();
    let before_future = support::files_under(&future_box);
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "codex",
            "01a17e07",
            "claude_code",
            "--dest-root",
            future_box.to_str().unwrap(),
            "--dest-version",
            "2.1.340",
        ],
    );
    assert_ne!(code, Some(0), "{stdout}");
    assert!(stderr.contains("future_cap"), "{stderr}");
    assert_eq!(support::files_under(&future_box), before_future);
}

/// A hop of the staged Codex rollout into `dest`, filed under `<scratch>/work`: what it printed.
fn hop_codex_into(scratch: &Path, dest: HarnessId, extra: &[&str]) -> Value {
    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut args = vec![
        "hop",
        "codex",
        "01a17e07",
        dest.as_str(),
        "--dest-version",
        "1.2.0",
        "--model-provider",
        "h27",
        "--cwd",
        work.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    let (ok, stdout, stderr) = cli(scratch, &args);
    assert!(ok, "{stderr}");
    serde_json::from_str(stdout.lines().last().unwrap()).unwrap()
}

/// The manifest's counts of shell calls written as calls and as text.
fn shell_counts(printed: &Value) -> (u64, u64) {
    let counts = &printed["manifest"]["counts"];
    (
        counts["tool_calls"].as_u64().unwrap(),
        counts["tools_text_form"].as_u64().unwrap(),
    )
}

/// Without `--dest-shell` a hop takes the shell the destination runs: Codex runs PowerShell on
/// Windows and a POSIX shell elsewhere, so the rollout's two calls of that dialect stay calls and
/// its `<environment_context>` names the shell. `--dest-shell none` keeps them text form.
#[test]
fn a_hop_into_codex_takes_the_shell_codex_runs() {
    let scratch = support::scratch(HarnessId::Codex, "cli-codex-shell");
    let _ = stage_fixture(HarnessId::Codex, &scratch);
    let shell = if cfg!(windows) { "powershell" } else { "bash" };
    if !cfg!(windows) {
        // Off Windows a Codex rollout declares a POSIX shell.
        let rollout = scratch.join(
            "home/sessions/2026/10/27/rollout-2026-10-27T16-43-08-01a17e07-93f7-7a73-85c7-9f0205836600.jsonl",
        );
        let text = std::fs::read_to_string(&rollout).unwrap();
        std::fs::write(
            &rollout,
            text.replace("<shell>powershell</shell>", "<shell>bash</shell>"),
        )
        .unwrap();
    }

    let printed = hop_codex_into(&scratch, HarnessId::Codex, &[]);
    assert_eq!(shell_counts(&printed), (2, 0), "{printed}");
    let written = std::fs::read_to_string(printed["location"].as_str().unwrap()).unwrap();
    assert!(
        written.contains(&format!("<shell>{shell}</shell>")),
        "the rollout names the shell"
    );

    let printed = hop_codex_into(&scratch, HarnessId::Codex, &["--dest-shell", "none"]);
    assert_eq!(shell_counts(&printed), (0, 2), "{printed}");
    let printed = hop_codex_into(&scratch, HarnessId::Codex, &["--dest-shell", "NONE"]);
    assert_eq!(shell_counts(&printed), (0, 2), "in any case: {printed}");
}

/// Pi runs its `bash` tool with the `shellPath` its settings name, the project's over the agent
/// folder's: a PowerShell call stays a call toward a Pi that runs pwsh, and is text toward one that
/// runs its default POSIX shell.
#[test]
fn a_hop_into_pi_takes_the_shell_its_settings_name() {
    let scratch = support::scratch(HarnessId::Pi, "cli-pi-shell");
    let _ = stage_fixture(HarnessId::Codex, &scratch);

    let printed = hop_codex_into(&scratch, HarnessId::Pi, &[]);
    assert_eq!(shell_counts(&printed), (0, 2), "a POSIX shell: {printed}");

    std::fs::write(
        scratch.join("home/settings.json"),
        r#"{"shellPath":"C:\\Program Files\\PowerShell\\7\\pwsh.exe"}"#,
    )
    .unwrap();
    let printed = hop_codex_into(&scratch, HarnessId::Pi, &[]);
    assert_eq!(shell_counts(&printed), (2, 0), "pwsh: {printed}");

    let project = scratch.join("work/.pi/settings.json");
    std::fs::create_dir_all(project.parent().unwrap()).unwrap();
    std::fs::write(&project, r#"{"shellPath":"/bin/bash"}"#).unwrap();
    let printed = hop_codex_into(&scratch, HarnessId::Pi, &[]);
    assert_eq!(
        shell_counts(&printed),
        (0, 2),
        "the project's bash: {printed}"
    );

    let printed = hop_codex_into(&scratch, HarnessId::Pi, &["--dest-shell", "pwsh"]);
    assert_eq!(shell_counts(&printed), (2, 0), "the flag wins: {printed}");
}

/// A Claude Code installation whose newest transcript records a PowerShell session offers its
/// `PowerShell` tool: a PowerShell call becomes one. Without that evidence it stays text. The
/// sessions mukade writes there record no snapshot, so they do not hide it from the next hop.
#[test]
fn a_hop_into_claude_code_writes_powershell_calls_where_it_runs_the_tool() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-claude-powershell");
    let _ = stage_fixture(HarnessId::Codex, &scratch);

    let printed = hop_codex_into(&scratch, HarnessId::ClaudeCode, &[]);
    assert_eq!(shell_counts(&printed), (0, 2), "no evidence: {printed}");

    // Claude Code records Node's name for the platform it runs on.
    let platform = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        os => os,
    };
    let snapshot = serde_json::json!({
        "type": "attachment",
        "attachment": {
            "type": "environment",
            "snapshot": {"platform": platform, "shell": "PowerShell (primary); Bash tool also available for POSIX scripts"}
        }
    });
    let transcript = scratch.join("home/projects/elsewhere/session.jsonl");
    std::fs::create_dir_all(transcript.parent().unwrap()).unwrap();
    std::fs::write(&transcript, format!("{snapshot}\n")).unwrap();
    for hop in 1..=6 {
        let printed = hop_codex_into(&scratch, HarnessId::ClaudeCode, &[]);
        assert_eq!(
            shell_counts(&printed),
            (2, 0),
            "hop {hop}, PowerShell offered: {printed}"
        );
        let written = std::fs::read_to_string(printed["location"].as_str().unwrap()).unwrap();
        assert!(
            written.contains(r#""name":"PowerShell""#),
            "a PowerShell call"
        );
    }
}

/// A reserved file the destination cannot take is refused before anything is planned (exit 2, as
/// docs/usage/automation.md says): OpenCode keeps no file per session, and a file destination keeps its
/// sessions inside its own store.
#[test]
fn a_dest_path_the_destination_cannot_take_is_refused() {
    let scratch = support::scratch(HarnessId::Pi, "cli-dest-path-refused");
    let home = scratch.join("home");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let cases = [
        (HarnessId::OpenCode, home.join("reserved.json")),
        (HarnessId::Pi, scratch.join("outside.jsonl")),
        (HarnessId::ClaudeCode, scratch.join("outside.jsonl")),
    ];
    for (dest, path) in cases {
        let (code, stdout, stderr) = cli_code(
            &scratch,
            &[
                "hop",
                "claude_code",
                "c45db7bc",
                dest.as_str(),
                "--dest-version",
                "1.2.0",
                "--dest-path",
                path.to_str().unwrap(),
            ],
        );
        assert_eq!(code, Some(2), "{dest}: {stdout}{stderr}");
        assert!(stderr.contains("--dest-path"), "{dest}: {stderr}");
        assert!(
            stdout.trim().is_empty(),
            "{dest}: no session reported: {stdout}"
        );
        assert!(
            !path.exists(),
            "{dest}: nothing written at the reserved file"
        );
    }
    assert!(!home.join("sessions").exists(), "no Pi session written");
    assert!(
        !home.join("opencode.db").exists(),
        "no OpenCode store written"
    );
}

/// A reserved `--dest-id` the destination's store already holds is refused before anything is
/// written (exit 2), wherever the store holds it: Claude Code and Pi file a session under its
/// project's folder, and Codex and Pi put the time in the file's name, so the same id from another
/// `--cwd` would have landed beside the first session as a second one with its id.
#[test]
fn a_reserved_id_the_destination_store_holds_is_refused() {
    for dest in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
        let id = if dest == HarnessId::Codex {
            "5ab1c0de0000400080000000000000bb"
        } else {
            "5ab1c0de-0000-4000-8000-0000000000bb"
        };
        let scratch = support::scratch(dest, "cli-dest-id-held");
        let source = stage_fixture(HarnessId::ClaudeCode, &scratch);
        let hop = |cwd: &Path, id: &str| {
            cli_code(
                &scratch,
                &[
                    "hop",
                    "claude_code",
                    source.as_str(),
                    dest.as_str(),
                    "--dest-version",
                    "0.164.0",
                    "--dest-id",
                    id,
                    "--cwd",
                    cwd.to_str().unwrap(),
                ],
            )
        };
        let (code, stdout, stderr) = hop(&scratch.join("one"), id);
        assert_eq!(code, Some(0), "{dest}: {stdout}{stderr}");
        let receipt: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let written = PathBuf::from(receipt["location"].as_str().unwrap());
        let (code, stdout, stderr) = cli_code(&scratch, &["overview", dest.as_str(), id]);
        assert_eq!(code, Some(0), "{dest}: {stdout}{stderr}");
        let overview: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(overview["id"], id);
        let (code, stdout, stderr) = hop(&scratch.join("two"), id);
        assert_eq!(code, Some(2), "{dest}: {stdout}{stderr}");
        assert!(
            stderr.starts_with("unsupported: ")
                && stderr.contains(&format!("already has a session {id} (")),
            "{dest}: {stderr}"
        );
        assert!(stderr.contains("--dest-id"), "{dest}: {stderr}");
        assert!(
            stdout.trim().is_empty(),
            "{dest}: nothing reported: {stdout}"
        );
        let holding: Vec<PathBuf> = support::files_under(&scratch.join("home"))
            .into_iter()
            .filter(|file| file.to_string_lossy().contains(id))
            .collect();
        assert_eq!(
            holding.len(),
            1,
            "{dest}: one session has the id: {holding:?}"
        );
        let renamed = written.with_file_name("custom-name.jsonl");
        std::fs::rename(&written, &renamed).unwrap();
        let (code, stdout, stderr) = hop(&scratch.join("three"), &id.to_ascii_uppercase());
        assert_eq!(code, Some(2), "{dest}: {stdout}{stderr}");
        assert!(stderr.contains("custom-name.jsonl"), "{dest}: {stderr}");

        if dest == HarnessId::Codex {
            std::fs::write(
                support::roots(&scratch).codex_archived_sessions().unwrap(),
                b"not a directory",
            )
            .unwrap();
            let (code, stdout, stderr) = hop(
                &scratch.join("four"),
                "5ab1c0de-0000-4000-8000-0000000000cc",
            );
            assert_eq!(code, Some(2), "{stdout}{stderr}");
            assert!(stderr.contains("archived_sessions"), "{stderr}");
        }
    }
}

#[test]
fn simultaneous_hops_to_different_projects_share_a_destination_reservation() {
    let dest = HarnessId::ClaudeCode;
    let scratch = support::scratch(dest, "cli-dest-id-concurrent");
    let source = stage_fixture(dest, &scratch);
    let id = "5ab1c0de-0000-4000-8000-0000000000cc";
    let start = std::sync::Barrier::new(2);
    let hop = |project: &str| {
        let cwd = scratch.join(project);
        start.wait();
        cli_code(
            &scratch,
            &[
                "hop",
                dest.as_str(),
                &source,
                dest.as_str(),
                "--dest-version",
                "0.164.0",
                "--dest-id",
                id,
                "--cwd",
                cwd.to_str().unwrap(),
            ],
        )
    };
    let runs = std::thread::scope(|scope| {
        let one = scope.spawn(|| hop("one"));
        let two = scope.spawn(|| hop("two"));
        [one.join().unwrap(), two.join().unwrap()]
    });
    let mut codes = runs.each_ref().map(|(code, _, _)| *code);
    codes.sort();
    assert_eq!(codes, [Some(0), Some(2)], "{runs:?}");
    let (_, _, refusal) = runs.iter().find(|(code, _, _)| *code == Some(2)).unwrap();
    assert!(refusal.contains("--dest-id"), "{refusal}");
    let files = support::files_under(&scratch.join("home/projects"));
    assert_eq!(
        files
            .iter()
            .filter(|file| file.ends_with(format!("{id}.jsonl")))
            .count(),
        1
    );
}

/// What Hermes and DeepSeek Harness refuse of a write is refused before anything runs, with the
/// exit codes every destination gives: a flag the destination takes no part of (`--dest-id` toward
/// Hermes, `--dest-agent`, `--metadata-file`) is a command-line mistake (exit 1), and what it cannot
/// do (`--dest-path`, `--compaction native`) is unsupported (exit 2).
#[test]
fn what_hermes_and_deepseek_refuse_of_a_write_has_the_codes_every_destination_gives() {
    let scratch = support::scratch(HarnessId::Hermes, "cli-hermes-dsh-refusals");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let metadata = scratch.join("metadata.json");
    std::fs::write(&metadata, "{}").unwrap();
    let id = "5ab1c0de-0000-4000-8000-0000000000aa";
    let outside = scratch.join("outside.jsonl");
    let cases: [(HarnessId, Vec<&str>, i32, &str); 8] = [
        (HarnessId::Hermes, vec!["--dest-id", id], 1, "--dest-id"),
        (
            HarnessId::Hermes,
            vec!["--dest-agent", "x"],
            1,
            "--dest-agent",
        ),
        (
            HarnessId::Hermes,
            vec!["--metadata-file", metadata.to_str().unwrap()],
            1,
            "--metadata-file",
        ),
        (
            HarnessId::Hermes,
            vec!["--dest-path", outside.to_str().unwrap()],
            2,
            "--dest-path",
        ),
        (
            HarnessId::Hermes,
            vec!["--compaction", "native", "--context-window", "100000"],
            2,
            "--compaction native",
        ),
        (
            HarnessId::DeepSeekHarness,
            vec!["--dest-agent", "x"],
            1,
            "--dest-agent",
        ),
        (
            HarnessId::DeepSeekHarness,
            vec!["--dest-path", outside.to_str().unwrap()],
            2,
            "--dest-path",
        ),
        (
            HarnessId::DeepSeekHarness,
            vec!["--compaction", "native", "--context-window", "100000"],
            2,
            "--compaction native",
        ),
    ];
    for (dest, flags, expected, named) in cases {
        let mut args = vec!["hop", "claude_code", "c45db7bc", dest.as_str()];
        args.extend(flags.iter().copied());
        let (code, stdout, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(expected), "{dest} {flags:?}: {stdout}{stderr}");
        assert!(stderr.contains(named), "{dest} {flags:?}: {stderr}");
        assert!(
            stdout.trim().is_empty(),
            "{dest}: nothing reported: {stdout}"
        );
    }
    assert!(!outside.exists());
}

#[test]
fn dest_root_is_refused_outside_hop() {
    let scratch = support::scratch(HarnessId::Pi, "cli-dest-root-list");
    let (ok, _, stderr) = cli(
        &scratch,
        &["list", "pi", "--dest-root", scratch.to_str().unwrap()],
    );
    assert!(!ok);
    assert!(stderr.contains("--dest-root"), "{stderr}");
}

#[test]
fn hop_infers_the_source_harness_from_root() {
    let scratch = support::scratch(HarnessId::Pi, "cli-hop-infer");
    let home = scratch.join("home");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let (ok, stdout, stderr) = cli(
        &scratch,
        &[
            "hop",
            "--root",
            home.to_str().unwrap(),
            "c45db7bc",
            "pi",
            "--dest-version",
            "1.2.0",
        ],
    );
    assert!(ok, "{stderr}");
    let printed: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    let location = printed["location"].as_str().unwrap();
    assert!(Path::new(location).is_file(), "{location}");
}

#[test]
fn a_custom_pi_binary_is_named_in_the_resume_command() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let exe = if cfg!(windows) {
        "D:\\pi-portable\\bin\\pi.cmd"
    } else {
        "/opt/pi-portable/bin/pi"
    };
    let (_, printed) = write_document(
        HarnessId::Pi,
        &doc,
        "cli-write-pi-exe",
        &["--dest-version", "1.2.0", "--pi-exe", exe],
    );
    assert_eq!(printed["resume"][0], exe);
    assert_eq!(printed["resume"][1], "-p");
}

#[test]
fn an_empty_exe_flag_falls_back_to_the_default_binary_name() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let (_, printed) = write_document(
        HarnessId::Pi,
        &doc,
        "cli-write-pi-empty-exe",
        &["--dest-version", "1.2.0", "--pi-exe", ""],
    );
    assert_eq!(printed["resume"][0], "pi");
}

#[test]
fn an_empty_root_is_rejected() {
    let scratch = support::scratch(HarnessId::Pi, "cli-empty-root");
    let (ok, _, stderr) = cli(&scratch, &["list", "pi", "--root", ""]);
    assert!(!ok);
    assert!(stderr.contains("non-empty"), "{stderr}");
}

#[test]
fn bad_arguments_fail_loudly() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-bad");
    let (code, _, stderr) = cli_code(&scratch, &["dump", "nonesuch", "x"]);
    assert_eq!(code, Some(1), "a usage error");
    assert!(stderr.contains("unknown harness"), "{stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["fly", "pi"]);
    assert_eq!(code, Some(1), "a usage error");
    assert!(stderr.contains("unknown command"), "{stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["dump", "claude_code", "c45db7bc"]);
    assert_eq!(code, Some(2), "a session that is not there is refused");
    assert!(stderr.contains("no Claude Code session"), "{stderr}");
}

/// A reader that closes the output early (`mukade list … | head -1`) has what it wanted: the
/// command ends there, with no message and exit 0, whatever it was printing and however.
#[test]
fn a_closed_output_ends_every_command_quietly() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-closed-output");
    let id = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let home = scratch.join("home");
    let home = home.to_str().unwrap();
    let cases: &[&[&str]] = &[
        &["list", "claude_code"],
        &[
            "overview",
            "claude_code",
            support::source_id(HarnessId::ClaudeCode),
        ],
        &["dump", "claude_code", &id],
        // Over 400 KB: the stream fails while an entry is written, not only at the last flush.
        &["dump", "claude_code", &id, "--stream"],
        &["dump", "claude_code", &id, "--clip", "1024"],
        &["harnesses"],
        &["harnesses", "--json"],
        &["detect", home],
        &["scan", home],
        &["intents"],
        &["--identity"],
        &["--help"],
        &["list", "--help"],
    ];
    for args in cases {
        let (code, stderr) = support::cli_closed_output(&scratch, args, &[]);
        assert_eq!(code, Some(0), "{args:?}: {stderr}");
        assert_eq!(stderr, "", "{args:?}");
    }
}

/// The manifest is saved before the receipt is printed: a reader that closed the output early
/// loses neither the session nor its manifest, and the command ends quietly.
#[test]
fn a_closed_output_keeps_the_manifest_of_a_written_session() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::Pi, "cli-write-closed-output");
    let id = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let written = scratch.join("written.json");
    let hopped = scratch.join("hopped.json");
    let runs: [&[&str]; 2] = [
        &[
            "write",
            "pi",
            file.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
            "--manifest",
            written.to_str().unwrap(),
        ],
        &[
            "hop",
            "claude_code",
            &id,
            "pi",
            "--dest-version",
            "1.2.0",
            "--manifest",
            hopped.to_str().unwrap(),
        ],
    ];
    for args in runs {
        let (code, stderr) = support::cli_closed_output(&scratch, args, &[]);
        assert_eq!(code, Some(0), "{args:?}: {stderr}");
        assert_eq!(stderr, "", "{args:?}");
    }
    for manifest in [written, hopped] {
        let saved: Value = serde_json::from_str(
            &std::fs::read_to_string(&manifest).expect("the manifest is saved"),
        )
        .unwrap();
        let session = saved["dest"]["location"]
            .as_str()
            .unwrap_or_else(|| panic!("the manifest names the written session: {saved}"));
        assert!(Path::new(session).exists(), "{saved}");
    }
}

/// A manifest that cannot be saved once the session was written needs recovery (exit 5), and a
/// closed output does not hide it.
#[test]
fn a_manifest_that_cannot_be_saved_needs_recovery_even_with_a_closed_output() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::Pi, "cli-write-manifest-unsaved-closed");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let manifest = scratch.join("no-such-dir").join("manifest.json");
    let (code, stderr) = support::cli_closed_output(
        &scratch,
        &[
            "write",
            "pi",
            file.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
            "--manifest",
            manifest.to_str().unwrap(),
        ],
        &[],
    );
    assert_eq!(code, Some(5), "{stderr}");
    assert!(
        stderr.contains(&format!(
            "but its manifest could not be saved to {}",
            manifest.display()
        )),
        "{stderr}"
    );
}

#[test]
fn a_manifest_cannot_replace_the_import_document_or_the_reserved_destination() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::Pi, "cli-manifest-collision");
    let input = scratch.join("document.json");
    let original = serde_json::to_vec(&doc).unwrap();
    std::fs::write(&input, &original).unwrap();
    let alias = scratch.join("import-alias.json");
    std::fs::hard_link(&input, &alias).unwrap();
    let destination = scratch.join("home/sessions/reserved.jsonl");
    let sidecar = scratch.join("home/opencode.db-wal");
    let other_db = scratch.join("profile-custom.db");
    rusqlite::Connection::open(&other_db)
        .unwrap()
        .execute("CREATE TABLE retained (text)", [])
        .unwrap();
    let other_sidecar = scratch.join("profile-custom.db-wal");
    let opaque = std::fs::read(&other_db).unwrap();
    for path in [&alias, &destination, &other_db, &other_sidecar] {
        let (code, _, stderr) = cli_code(
            &scratch,
            &[
                "write",
                "pi",
                input.to_str().unwrap(),
                "--dest-version",
                "1.2.0",
                "--dest-path",
                destination.to_str().unwrap(),
                "--manifest",
                path.to_str().unwrap(),
            ],
        );
        assert_eq!(code, Some(2), "{stderr}");
        assert!(stderr.contains("--manifest"), "{stderr}");
        assert!(!destination.exists());
        assert_eq!(std::fs::read(&input).unwrap(), original);
        assert_eq!(std::fs::read(&other_db).unwrap(), opaque);
        assert!(!other_sidecar.exists());
    }

    let session = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let source =
        scratch.join("home/projects/claude-project/c45db7bc-542c-4201-89de-b590c6fdb797.jsonl");
    let original = std::fs::read(&source).unwrap();
    for (harness, path) in [("pi", &source), ("opencode", &sidecar)] {
        let (code, _, stderr) = cli_code(
            &scratch,
            &[
                "hop",
                "claude_code",
                &session,
                harness,
                "--manifest",
                path.to_str().unwrap(),
            ],
        );
        assert_eq!(code, Some(2), "{stderr}");
        assert!(stderr.contains("--manifest"), "{stderr}");
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert!(!sidecar.exists());
    }
}

/// Once the session is written, its receipt reaches stdout whatever fails after: a caller that
/// sees no receipt writes the session again. The unsaved manifest needs recovery: exit 5.
#[test]
fn a_manifest_that_cannot_be_saved_still_prints_the_written_session() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::Pi, "cli-write-manifest-unsaved");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let manifest = scratch.join("no-such-dir").join("manifest.json");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "write",
            "pi",
            file.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
            "--manifest",
            manifest.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(5), "the manifest was not saved: {stderr}");
    let printed: Value =
        serde_json::from_str(stdout.lines().last().expect("the receipt is printed"))
            .expect("the receipt is one JSON line");
    let location = printed["location"].as_str().unwrap();
    assert!(Path::new(location).exists());
    assert_eq!(
        stderr.trim_end(),
        format!(
            "the session was written ({location}), but its manifest could not be saved to {}",
            manifest.display()
        ),
    );
}

/// §5: a resume that fails after the write still hands back the receipt and the manifest.
#[test]
fn a_failed_resume_prints_the_written_session_and_saves_its_manifest() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::Pi, "cli-write-resume-fails");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let pi = support::launcher(&scratch.join("bin"), "pi", "exit /b 3", "exit 3");
    let manifest = scratch.join("manifest.json");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "write",
            "pi",
            file.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
            "--cwd",
            work.to_str().unwrap(),
            "--pi-exe",
            pi.to_str().unwrap(),
            "--resume-prompt",
            "hello",
            "--manifest",
            manifest.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(5), "{stderr}");
    let printed: Value =
        serde_json::from_str(stdout.lines().last().expect("the receipt is printed"))
            .expect("the receipt is one JSON line");
    assert!(Path::new(printed["location"].as_str().unwrap()).exists());
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).expect("the manifest is saved"))
            .unwrap();
    assert!(
        saved["losses"]
            .as_array()
            .unwrap()
            .iter()
            .any(|loss| loss.as_str().unwrap().contains("resume prompt")),
        "{saved}"
    );
}

/// A written document's manifest names the harness the document came from, and fingerprints the
/// document itself: it holds no source records.
#[test]
fn a_written_document_names_its_source_and_has_a_fingerprint() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let (_, printed) = write_document(
        HarnessId::Pi,
        &doc,
        "cli-write-source-facts",
        &["--dest-version", "1.2.0"],
    );
    let source = &printed["manifest"]["source"];
    assert_eq!(source["harness"], "claude_code", "{source}");
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_ne!(source["content_sha256"], empty, "{source}");
}

/// Exit codes (technical design 5.5.2): a session that is not there is refused (2); one that is
/// there but cannot be read needs recovery (5). Neither writes anything.
#[test]
fn a_missing_session_is_refused_and_a_corrupt_one_is_unreadable() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-exit-codes");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let dir = scratch.join("home").join("projects").join("claude-project");
    std::fs::write(
        dir.join("deadbeef-0000-4000-8000-000000000000.jsonl"),
        "{not json\n{\"type\":\"user\"}\n",
    )
    .unwrap();
    let hop = |id: &str| {
        cli_code(
            &scratch,
            &["hop", "claude_code", id, "pi", "--dest-version", "1.2.0"],
        )
    };
    let (code, _, stderr) = hop("ffffffff");
    assert_eq!(code, Some(2), "{stderr}");
    let (code, _, stderr) = hop("deadbeef");
    assert_eq!(code, Some(5), "{stderr}");
    assert!(
        !scratch.join("home").join("sessions").exists(),
        "nothing was written"
    );
}

/// A flag without its value does not take the next flag as one, and nothing is left unread.
#[test]
fn a_flag_without_its_value_and_a_stray_operand_are_refused() {
    let scratch = support::scratch(HarnessId::Pi, "cli-parsing");
    let (code, _, stderr) = cli_code(
        &scratch,
        &[
            "write",
            "pi",
            "doc.json",
            "--manifest",
            "--dest-version",
            "1.2.0",
        ],
    );
    assert_ne!(code, Some(0));
    assert!(stderr.contains("needs a value"), "{stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["dump", "pi", "an-id", "another"]);
    assert_ne!(code, Some(0));
    assert!(stderr.contains("unexpected"), "{stderr}");
}

/// `mukade --help` is a request, not an error.
#[test]
fn help_prints_the_usage_and_succeeds() {
    let scratch = support::scratch(HarnessId::Pi, "cli-help");
    let (code, stdout, _) = cli_code(&scratch, &["--help"]);
    assert_eq!(code, Some(0));
    assert!(stdout.contains("mukade hop"), "{stdout}");
}

/// An empty store variable is not a store: it would put the session beside the current directory.
#[test]
fn an_empty_store_variable_is_not_a_store() {
    let scratch = support::scratch(HarnessId::Pi, "cli-empty-root");
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let output = Command::new(BIN)
        .args([
            "write",
            "pi",
            file.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
        ])
        .current_dir(&scratch)
        .env("PI_CODING_AGENT_DIR", "")
        .env_remove("MUKADE_PI_EXE")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!scratch.join("sessions").exists(), "nothing beside the cwd");
}

/// `dump --output` writes the document as UTF-8 itself: a shell pipe would re-encode it with the
/// console's code page (PowerShell's `Set-Content` turns an em dash into mojibake).
#[test]
fn dump_writes_utf8_to_a_file() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dump-output");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let file = scratch.join("document.json");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "dump",
            "claude_code",
            "c45db7bc",
            "--output",
            file.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stdout.trim().is_empty(),
        "the document goes to the file: {stdout}"
    );
    let written: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let (_, printed) = dump(HarnessId::ClaudeCode, "c45db7bc");
    assert_eq!(written["messages"], printed["messages"]);
    assert!(
        written.to_string().contains("—"),
        "the em dash of the fixture survives"
    );
}

#[test]
fn a_dump_cannot_replace_the_source_or_its_hard_link() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dump-source");
    let id = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let source =
        scratch.join("home/projects/claude-project/c45db7bc-542c-4201-89de-b590c6fdb797.jsonl");
    let original = std::fs::read(&source).unwrap();
    let alias = scratch.join("alias.jsonl");
    std::fs::hard_link(&source, &alias).unwrap();

    for (mode, output) in [
        (&["--stream"][..], &source),
        (&["--clip", "1024"][..], &alias),
    ] {
        let mut args = vec![
            "dump",
            "claude_code",
            &id,
            "--output",
            output.to_str().unwrap(),
        ];
        args.extend_from_slice(mode);
        let (code, _, stderr) = cli_code(&scratch, &args);
        assert_ne!(code, Some(0), "{stderr}");
        assert!(stderr.contains("replace the session source"), "{stderr}");
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert_eq!(std::fs::read(&alias).unwrap(), original);
    }
    let (code, _, stderr) = cli_code(
        &scratch,
        &[
            "dump",
            "claude_code",
            "--from-file",
            source.to_str().unwrap(),
            "--output",
            alias.to_str().unwrap(),
        ],
    );
    assert_ne!(code, Some(0), "{stderr}");
    assert!(stderr.contains("replace the session source"), "{stderr}");
    assert_eq!(std::fs::read(&source).unwrap(), original);
    assert_eq!(std::fs::read(&alias).unwrap(), original);
}

/// A source can be read from a file alone: no store is staged, and the document still names the
/// session it came from.
#[test]
fn dump_reads_a_source_from_a_file_without_a_store() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dump-from-file");
    let fixture = support::source_path(HarnessId::ClaudeCode);
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "dump",
            "claude_code",
            "--from-file",
            fixture.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let doc: Value = serde_json::from_str(&stdout).expect("one document");
    assert_eq!(doc["meta"]["id"], "c45db7bc-542c-4201-89de-b590c6fdb797");
    assert!(
        !scratch.join("home").join("projects").exists(),
        "no store was needed"
    );
}

/// `--timing` states where the time went, phase by phase, and leaves stdout for the receipt.
#[test]
fn timing_reports_each_phase_on_stderr() {
    let scratch = support::scratch(HarnessId::Pi, "cli-timing");
    let fixture = support::source_path(HarnessId::ClaudeCode);
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "claude_code",
            "fixture",
            "pi",
            "--from-file",
            fixture.to_str().unwrap(),
            "--cwd",
            scratch.to_str().unwrap(),
            "--dest-version",
            "1.4.0",
            "--timing",
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    for phase in ["read file", "plan", "strict check", "write files", "total"] {
        assert!(
            stderr.lines().any(|line| line.contains(phase)),
            "no {phase:?} phase in:\n{stderr}"
        );
    }
    let receipt: Value = serde_json::from_str(stdout.lines().last().unwrap()).expect("a receipt");
    assert!(receipt["location"].is_string(), "{receipt}");
}

/// A failed external import may have written before failing, so its outcome needs reconciliation.
#[test]
fn a_failed_external_import_reports_an_unknown_outcome() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::OpenCode, "cli-exit-4");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let opencode = support::launcher(&scratch.join("bin"), "opencode", "exit /b 1", "exit 1");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "write",
            "opencode",
            file.to_str().unwrap(),
            "--opencode-exe",
            opencode.to_str().unwrap(),
            "--dest-version",
            "2.1.4",
            "--project-id",
            "global",
            "--model-provider",
            "h27",
            "--model",
            "m1",
        ],
    );
    assert_eq!(code, Some(5), "{stderr}");
    assert!(stderr.contains("outcome unknown"), "{stderr}");
    assert!(
        stdout.trim().is_empty(),
        "no receipt for a write that did not happen"
    );
}

/// `--all-branches` carries a Codex paginated thread whole; without it only the active part
/// travels. Another harness refuses the flag before anything is read or written.
#[test]
fn all_branches_carries_a_paginated_codex_thread_whole() {
    let scratch = support::scratch(HarnessId::Codex, "cli-all-branches");
    let thread = "01a181df-cfb6-79e2-8977-37b2cfde0b79";
    let day = scratch.join("home/sessions/2026/10/28");
    std::fs::create_dir_all(&day).unwrap();
    let line = |ordinal: u64, kind: &str, payload: Value| {
        serde_json::json!({"timestamp": format!("2026-10-28T10:{ordinal:02}:00.000Z"),
                           "ordinal": ordinal, "type": kind, "payload": payload})
        .to_string()
            + "\n"
    };
    let say = |ordinal: u64, text: &str| {
        line(
            ordinal,
            "response_item",
            serde_json::json!({"type": "message", "role": "user",
                               "content": [{"type": "input_text", "text": text}]}),
        )
    };
    let meta = serde_json::json!({"id": thread, "session_id": thread, "cwd": "D:/w"});
    let kept = line(0, "session_meta", meta.clone()) + &say(1, "KEPT-TURN");
    std::fs::write(
        day.join(format!("rollout-2026-10-28T10-38-11-{thread}.jsonl")),
        kept.clone() + &say(2, "ABANDONED-TURN"),
    )
    .unwrap();
    let mut page_meta = meta;
    page_meta["history_base"] = serde_json::json!({"thread_id": thread,
        "end_ordinal_exclusive": 2, "end_byte_offset": kept.len()});
    std::fs::write(
        day.join(format!(
            "rollout-2026-10-28T13-29-27-{thread}_01a1827c-9cd7-7180-8a25-b3d7e423149a.jsonl"
        )),
        line(2, "session_meta", page_meta) + &say(3, "ACTIVE-TURN"),
    )
    .unwrap();

    let (ok, active, stderr) = cli(&scratch, &["dump", "codex", thread]);
    assert!(ok, "{stderr}");
    assert!(active.contains("KEPT-TURN") && active.contains("ACTIVE-TURN"));
    assert!(!active.contains("ABANDONED-TURN"), "{active}");
    let (ok, all, stderr) = cli(&scratch, &["dump", "codex", thread, "--all-branches"]);
    assert!(ok, "{stderr}");
    for turn in ["KEPT-TURN", "ABANDONED-TURN", "ACTIVE-TURN"] {
        assert!(all.contains(turn), "{turn}: {all}");
    }
    // A harness that keeps one branch only (no tree, no pages) refuses the flag.
    for harness in ["opencode", "hermes", "deepseek_harness"] {
        let (code, _, stderr) = cli_code(&scratch, &["dump", harness, "x", "--all-branches"]);
        assert_eq!(code, Some(2), "{harness}: {stderr}");
        assert!(stderr.contains("--all-branches"), "{harness}: {stderr}");
    }
}

/// Codex 0.165 keeps its compaction summary encrypted: `message` is empty and the summary is an
/// encrypted `compaction` item. A portable hop has nothing to carry and refuses before writing; a
/// whole-history hop leaves the empty summary out and counts it.
#[test]
fn an_encrypted_codex_summary_is_never_an_empty_message() {
    let scratch = support::scratch(HarnessId::Codex, "cli-encrypted-summary");
    let thread = "01a181e2-4cd9-7c63-82b8-f75e3d6bb172";
    let day = scratch.join("home/sessions/2026/10/28");
    std::fs::create_dir_all(&day).unwrap();
    let line = |ordinal: u64, kind: &str, payload: Value| {
        serde_json::json!({"timestamp": format!("2026-10-28T10:{ordinal:02}:00.000Z"),
                           "ordinal": ordinal, "type": kind, "payload": payload})
        .to_string()
            + "\n"
    };
    let say = |ordinal: u64, role: &str, text: &str| {
        let block = if role == "user" {
            "input_text"
        } else {
            "output_text"
        };
        line(
            ordinal,
            "response_item",
            serde_json::json!({"type": "message", "role": role,
                               "content": [{"type": block, "text": text}]}),
        )
    };
    let rollout = line(
        0,
        "session_meta",
        serde_json::json!({"id": thread, "session_id": thread, "cwd": "D:/w"}),
    ) + &say(1, "user", "BEFORE")
        + &say(2, "assistant", "REPLY")
        + &line(
            3,
            "compacted",
            serde_json::json!({"message": "", "replacement_history": [
                {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "BEFORE"}]},
                {"type": "compaction", "id": "cmp_1", "encrypted_content": "gAAAAB-ENCRYPTED"}]}),
        )
        + &say(4, "user", "AFTER");
    std::fs::write(
        day.join(format!("rollout-2026-10-28T10-40-54-{thread}.jsonl")),
        rollout,
    )
    .unwrap();
    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let hop = |extra: &[&str]| {
        let mut args = vec![
            "hop",
            "codex",
            thread,
            "pi",
            "--cwd",
            work.to_str().unwrap(),
            "--dest-version",
            "1.4.0",
        ];
        args.extend_from_slice(extra);
        cli_code(&scratch, &args)
    };

    let (code, stdout, stderr) = hop(&["--compaction", "portable"]);
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stderr.contains("no readable text"), "{stderr}");
    assert!(
        !stderr.contains("::"),
        "no name of the library's types: {stderr}"
    );

    let (code, stdout, stderr) = hop(&[]);
    assert_eq!(code, Some(0), "{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    let losses = receipt["manifest"]["losses"].to_string();
    assert!(losses.contains("no readable text"), "{losses}");
    let written = std::fs::read_to_string(receipt["location"].as_str().unwrap()).unwrap();
    assert!(written.contains("BEFORE") && written.contains("AFTER"));
    assert!(
        !written.contains(r#""text":"""#),
        "no empty message: {written}"
    );
}

/// A fake Pi that answers the summary prompt with a fixed text, in the scratch's own `bin`.
fn summarizing_pi(scratch: &Path, answer: &str) -> String {
    let windows = format!("echo {answer}");
    let unix = format!("echo '{answer}'");
    support::launcher(&scratch.join("bin"), "pi", &windows, &unix)
        .to_string_lossy()
        .into_owned()
}

/// Export the summary to a file with `dump`, import it later with `write`.
#[test]
fn dump_exports_a_model_summary_and_write_imports_it() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dump-summary");
    let id = stage_fixture(HarnessId::Pi, &scratch);
    let pi = summarizing_pi(&scratch, "The summary.");
    let doc_file = scratch.join("summary.json");
    let (code, _, stderr) = cli_code(
        &scratch,
        &[
            "dump",
            "pi",
            &id,
            "--compaction",
            "summary",
            "--pi-exe",
            &pi,
            "--output",
            doc_file.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&doc_file).unwrap()).unwrap();
    let messages = doc["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 1, "{messages:?}");
    let text = messages[0]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with(mukade::summary::MODEL_SUMMARY_HANDOFF),
        "{text}"
    );
    assert!(text.contains("The summary."), "{text}");

    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let (_, printed) = write_document(
        HarnessId::ClaudeCode,
        &doc,
        "cli-write-summary",
        &["--dest-version", "2.1.312", "--cwd", work.to_str().unwrap()],
    );
    assert!(Path::new(printed["location"].as_str().unwrap()).is_file());
    // The imported document still says who wrote its summary.
    let manifest = &printed["manifest"];
    assert_eq!(manifest["options"]["compaction"], "summary");
    assert_eq!(manifest["options"]["summary"]["harness"], "pi");
    let losses = manifest["losses"].to_string();
    assert!(
        losses.contains("travelled as a summary written by pi's model"),
        "{losses}"
    );
    assert!(
        !losses.contains("the source's compaction summary travels"),
        "{losses}"
    );
    assert!(
        !losses.contains("the source's own compaction is in the session"),
        "{losses}"
    );

    // A fork the summarizing run could not delete is still named when the document is imported.
    let mut with_leftover = doc.clone();
    with_leftover["summary"]["summary"]["leftover"] =
        Value::from("opencode session delete ses_fork1 --standalone");
    let (_, printed) = write_document(
        HarnessId::ClaudeCode,
        &with_leftover,
        "cli-write-summary-leftover",
        &["--dest-version", "2.1.312", "--cwd", work.to_str().unwrap()],
    );
    let losses = printed["manifest"]["losses"].to_string();
    assert!(losses.contains("session delete ses_fork1"), "{losses}");
}

/// A `--dest-path` the destination refuses is refused before the source is read: the summarizing
/// model never runs.
#[test]
fn a_refused_dest_path_stops_the_hop_before_the_summary_runs() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dest-path-before-summary");
    let id = stage_fixture(HarnessId::Pi, &scratch);
    let ran = scratch.join("summary-ran.txt");
    let pi = support::launcher(
        &scratch.join("bin"),
        "pi",
        &format!("echo ran>>\"{}\"\r\necho The summary.", ran.display()),
        &format!("echo ran >> '{}'\necho The summary.", ran.display()),
    );
    let outside = scratch.join("outside.jsonl");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "pi",
            &id,
            "claude_code",
            "--compaction",
            "summary",
            "--pi-exe",
            pi.to_str().unwrap(),
            "--dest-version",
            "2.1.312",
            "--dest-path",
            outside.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stderr.contains("--dest-path"), "{stderr}");
    assert!(
        !ran.exists(),
        "the summarizing model ran before the refusal"
    );
    assert!(!outside.exists(), "nothing written at the refused path");

    let (code, stdout, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &[
            "hop",
            "pi",
            &id,
            "claude_code",
            "--compaction",
            "summary",
            "--pi-exe",
            pi.to_str().unwrap(),
        ],
        &[("CLAUDE_CONFIG_DIR", "")],
    );
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stderr.contains("CLAUDE_CONFIG_DIR is not set"), "{stderr}");
    assert!(!ran.exists(), "no summary without a destination store");
}

#[test]
fn hop_with_a_model_summary_keeps_the_turns_asked_for() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-hop-summary");
    let id = stage_fixture(HarnessId::Pi, &scratch);
    let pi = summarizing_pi(&scratch, "The summary.");
    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "pi",
            &id,
            "claude_code",
            "--compaction",
            "summary",
            "--keep-turns",
            "1",
            "--pi-exe",
            &pi,
            "--dest-version",
            "2.1.312",
            "--cwd",
            work.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let printed: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    assert_eq!(printed["manifest"]["options"]["compaction"], "summary");
    assert_eq!(printed["manifest"]["options"]["summary"]["harness"], "pi");
    let written =
        mukade::reader::claude_code::read_file(Path::new(printed["location"].as_str().unwrap()))
            .unwrap();
    let users: Vec<String> = written
        .conversation()
        .filter_map(|entry| match &entry.kind {
            mukade::model::Kind::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(users.len(), 2, "the handoff, then one kept turn: {users:?}");
    assert!(users[0].contains("The summary."), "{users:?}");
}

#[test]
fn intents_lists_the_editable_prompt_folder_and_custom_files() {
    let scratch = support::scratch(HarnessId::Pi, "cli-intents");
    let folder = scratch.join("custom-intents");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("security.md"), "Check every input boundary.").unwrap();
    let (code, stdout, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &["intents"],
        &[("MUKADE_INTENT_DIR", folder.to_str().unwrap())],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let printed: Value = serde_json::from_str(&stdout).expect("one JSON document");
    assert_eq!(printed["default"], "generic");
    assert_eq!(printed["directory"], folder.display().to_string());
    let names: Vec<&str> = printed["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["name"].as_str())
        .collect();
    for expected in [
        "generic",
        "continue",
        "execute",
        "review",
        "analyze",
        "brainstorm",
        "plan",
        "security",
    ] {
        assert!(names.contains(&expected), "{names:?}");
    }
    let security = printed["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == "security")
        .unwrap();
    assert_eq!(security["builtin"], false);
    assert_eq!(security["custom"], true);

    let (code, _, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &["intents"],
        &[("MUKADE_INTENT_DIR", "relative-intents")],
    );
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("MUKADE_INTENT_DIR must be an absolute folder"),
        "{stderr}"
    );
}

#[test]
fn a_named_intent_prompt_reaches_the_source_model() {
    let scratch = support::scratch(HarnessId::Pi, "cli-intent-prompt");
    let id = stage_fixture(HarnessId::Pi, &scratch);
    let intents = scratch.join("intent-prompts");
    std::fs::create_dir_all(&intents).unwrap();
    std::fs::write(intents.join("custom.md"), "CUSTOMINTENTMARKER").unwrap();
    let observed = scratch.join("observed-args.txt");
    let pi = support::launcher(
        &scratch.join("bin"),
        "pi",
        &format!("echo %*>>\"{}\"\r\necho The summary.", observed.display()),
        &format!(
            "printf '%s\\n' \"$*\" >> '{}'\necho The summary.",
            observed.display()
        ),
    );
    let output = scratch.join("summary.json");
    let (code, _, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &[
            "dump",
            "pi",
            &id,
            "--intent",
            "custom",
            "--pi-exe",
            pi.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
        ],
        &[("MUKADE_INTENT_DIR", intents.to_str().unwrap())],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let args = std::fs::read_to_string(&observed).expect("the fake pi records its arguments");
    assert!(args.contains("CUSTOMINTENTMARKER"), "{args}");
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(output).unwrap()).expect("a document");
    let text = doc["messages"][0]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("The summary."), "{text}");
    assert_eq!(doc["summary"]["summary"]["prompt"], "custom", "{doc}");
}

#[test]
fn summary_flags_and_combinations_that_cannot_work_are_refused() {
    let scratch = support::scratch(HarnessId::Pi, "cli-summary-refused");
    let id = stage_fixture(HarnessId::Pi, &scratch);
    for (args, expected) in [
        (
            vec!["hop", "pi", id.as_str(), "claude_code", "--keep-turns", "1"],
            1,
        ),
        (
            vec![
                "hop",
                "pi",
                id.as_str(),
                "claude_code",
                "--summary-model",
                "x",
            ],
            1,
        ),
        (vec!["dump", "pi", id.as_str(), "--summary-timeout", "5"], 1),
        (
            vec![
                "hop",
                "pi",
                id.as_str(),
                "claude_code",
                "--compaction",
                "summary",
                "--keep-turns",
                "x",
            ],
            1,
        ),
    ] {
        let (code, _, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(expected), "{args:?}: {stderr}");
    }
    let (code, _, stderr) = cli_code(
        &scratch,
        &["hop", "pi", &id, "claude_code", "--compaction", "bogus"],
    );
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("none, portable, summary, native"),
        "{stderr}"
    );

    // An intent is a summary prompt: it implies the summary transport, and cannot be combined
    // with another one. An unknown intent is refused before the source is read.
    for (extra, message) in [
        (
            vec!["--intent", "review", "--compaction", "none"],
            "goes with --compaction summary",
        ),
        (
            vec!["--intent", "no-such-intent"],
            "unknown intent no-such-intent",
        ),
    ] {
        let mut args = vec!["hop", "pi", "not-there", "claude_code"];
        args.extend(extra);
        let (code, _, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(1), "{args:?}: {stderr}");
        assert!(stderr.contains(message), "{args:?}: {stderr}");
    }
    let (code, _, stderr) = cli_code(&scratch, &["list", "pi", "--intent", "review"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("--intent is supported only by dump and hop"),
        "{stderr}"
    );

    let codex_id = stage_fixture(HarnessId::Codex, &scratch);
    let (code, _, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "codex",
            &codex_id,
            "pi",
            "--compaction",
            "summary",
            "--all-branches",
        ],
    );
    assert_eq!(code, Some(2), "{stderr}");
    let claude_file = support::source_path(HarnessId::ClaudeCode);
    let (code, _, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "claude_code",
            "x",
            "pi",
            "--compaction",
            "summary",
            "--from-file",
            claude_file.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(2), "{stderr}");
}

#[test]
fn a_summary_that_fails_writes_nothing() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-summary-fails");
    let id = stage_fixture(HarnessId::Pi, &scratch);
    let pi = support::launcher(&scratch.join("bin"), "pi", "exit /b 3", "exit 3");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "hop",
            "pi",
            &id,
            "claude_code",
            "--compaction",
            "summary",
            "--pi-exe",
            pi.to_str().unwrap(),
            "--dest-version",
            "2.1.312",
        ],
    );
    assert_eq!(code, Some(4), "{stdout}{stderr}");
    assert!(stderr.contains("summary failed"), "{stderr}");
    assert!(
        !scratch.join("home").join("projects").exists(),
        "nothing was written to the destination"
    );
}

#[test]
fn harnesses_lists_supported_binaries_stores_and_native_lineage_info() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses");
    stage_fixture(HarnessId::ClaudeCode, &scratch);
    stage_fixture(HarnessId::Pi, &scratch);
    let pi_fork = scratch.join("home/sessions/--pi-project--/2026-10-30T14-00-00-000Z_fork.jsonl");
    std::fs::write(
        pi_fork,
        "{\"type\":\"session\",\"id\":\"fork\",\"parentSession\":\"parent\"}\n",
    )
    .unwrap();
    let (ok, stdout, stderr) = cli(&scratch, &["harnesses"]);
    assert!(ok, "{stderr}");
    for harness in ["claude_code", "codex", "opencode", "pi"] {
        assert!(stdout.contains(harness), "missing {harness}: {stdout}");
    }
    assert!(stdout.contains("recorded: forkedFrom"), "{stdout}");
    assert!(
        stdout.contains("recorded: parent_id, fork_session_id, fork_boundary"),
        "{stdout}"
    );
    assert!(stdout.contains("recorded: parentSession"), "{stdout}");
    assert!(
        stdout.contains("recorded: forked_from_id, parent_thread_id"),
        "{stdout}"
    );
    assert!(stdout.contains("status:   recognized"), "{stdout}");
    assert!(stdout.contains("sessions: 1"), "{stdout}");
    // Claude Code's store has no fork: a count, not "not recorded".
    assert!(stdout.contains("forks:    0"), "{stdout}");
    assert!(
        stdout.contains("layout:   projects/<project>/<session-id>.jsonl"),
        "{stdout}"
    );
    assert!(
        stdout.contains("catalog mukade.harness-catalog/1"),
        "{stdout}"
    );
    let pi_section = stdout.split("\npi (Pi) - ").nth(1).expect("Pi section");
    assert!(pi_section.contains("sessions: 2"), "{pi_section}");
    assert!(pi_section.contains("forks:    1"), "{pi_section}");
}

#[test]
fn harness_inventory_uses_standard_store_roots_when_the_variables_are_unset() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses-default-roots");
    let home = scratch.join("home");
    let isolated = scratch.join("isolated");
    let bin = isolated.join("bin");
    std::fs::create_dir_all(&bin).unwrap();

    let claude_file = home.join(".claude/projects/project/claude.jsonl");
    std::fs::create_dir_all(claude_file.parent().unwrap()).unwrap();
    std::fs::copy(support::source_path(HarnessId::ClaudeCode), &claude_file).unwrap();

    let codex_file =
        home.join(".codex/sessions/2026/10/30/rollout-2026-10-30T14-00-00-codex.jsonl");
    std::fs::create_dir_all(codex_file.parent().unwrap()).unwrap();
    std::fs::copy(support::source_path(HarnessId::Codex), &codex_file).unwrap();

    let pi_file = home.join(".pi/agent/sessions/--project--/2026-10-30T14-00-00-000Z_pi.jsonl");
    std::fs::create_dir_all(pi_file.parent().unwrap()).unwrap();
    std::fs::copy(support::source_path(HarnessId::Pi), &pi_file).unwrap();

    let xdg_data = home.join("xdg-data");
    let db_path = xdg_data.join("opencode").join("opencode.db");
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE session_v2 (
             id TEXT PRIMARY KEY, title TEXT, directory TEXT, time_updated INTEGER,
             time_archived INTEGER, parent_id TEXT, fork_session_id TEXT
         );
         INSERT INTO session_v2 VALUES ('root', 'Root', 'D:/work', 1, NULL, NULL, NULL);",
    )
    .unwrap();
    drop(db);

    let output = Command::new(BIN)
        .arg("harnesses")
        .env("PATH", &bin)
        .env("USERPROFILE", &home)
        .env("HOME", &home)
        .env("APPDATA", &isolated)
        .env("LOCALAPPDATA", &isolated)
        .env("XDG_DATA_HOME", &xdg_data)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .env_remove("OPENCODE_DB")
        .env_remove("PI_CODING_AGENT_DIR")
        .env_remove("MUKADE_CLAUDE_EXE")
        .env_remove("MUKADE_CODEX_EXE")
        .env_remove("MUKADE_OPENCODE_EXE")
        .env_remove("MUKADE_PI_EXE")
        .env_remove("MUKADE_DATA_DIR")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for (harness, expected_root, expected_config) in [
        ("claude_code", home.join(".claude"), home.join(".claude")),
        ("codex", home.join(".codex"), home.join(".codex")),
        ("opencode", db_path, home.join(".config").join("opencode")),
        (
            "pi",
            home.join(".pi").join("agent"),
            home.join(".pi").join("agent"),
        ),
    ] {
        let config = format!("config:   {}", expected_config.display());
        let section = stdout
            .split(&format!("\n{harness} ("))
            .nth(1)
            .expect("harness section");
        let section = section.split("\n\n").next().unwrap_or(section);
        assert!(section.contains("status:   recognized"), "{section}");
        assert!(section.contains("sessions: 1"), "{section}");
        assert!(
            section.contains(&expected_root.display().to_string()),
            "expected {} in {section}",
            expected_root.display()
        );
        assert!(section.contains(&config), "expected {config} in {section}");
    }
}

#[test]
fn harness_inventory_counts_all_opencode_sessions_and_only_forks_as_forks() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-harnesses-opencode");
    let db_path = scratch.join("home/opencode.db");
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE session_v2 (
             id TEXT PRIMARY KEY, title TEXT, directory TEXT, time_updated INTEGER,
             time_archived INTEGER, parent_id TEXT, fork_session_id TEXT, fork_boundary TEXT
         );
         INSERT INTO session_v2 VALUES ('root', 'Root', 'D:/work', 1, NULL, NULL, NULL, NULL);
         INSERT INTO session_v2 VALUES ('child-a', 'Child A', 'D:/work', 2, NULL, 'root', NULL, NULL);
         INSERT INTO session_v2 VALUES ('child-b', 'Fork B', 'D:/work', 3, NULL, NULL, 'root',
             '{\"type\":\"through\",\"messageID\":\"msg_1\"}');
         INSERT INTO session_v2 VALUES ('child-c', 'No boundary', 'D:/work', 4, NULL, NULL, 'root', NULL);
         INSERT INTO session_v2 VALUES ('child-d', 'Spawned copy', 'D:/work', 5, NULL, 'root', 'root',
             '{\"type\":\"through\",\"messageID\":\"msg_1\"}');",
    )
    .unwrap();
    drop(db);

    let (ok, stdout, stderr) = cli(&scratch, &["harnesses"]);
    assert!(ok, "{stderr}");
    let section = stdout
        .split("\nopencode (")
        .nth(1)
        .expect("OpenCode section");
    assert!(section.contains("sessions: 5"), "{section}");
    // A fork as the listing reads one: a source with a boundary and no spawner. `child-a` and
    // `child-d` are subagents (`parent_id`); `child-c` names a source without a boundary. Only
    // `child-b` is a fork.
    assert!(section.contains("forks:    1"), "{section}");
    assert!(
        section.contains("layout:   opencode.db (SQLite; session_v2, session_message)"),
        "{section}"
    );
}

#[test]
fn reader_list_all_includes_opencode_forks_while_list_keeps_roots() {
    let scratch = support::scratch(HarnessId::OpenCode, "reader-list-all");
    let db_path = scratch.join("home/opencode.db");
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE session_v2 (
             id TEXT PRIMARY KEY, title TEXT, directory TEXT, time_updated INTEGER,
             time_archived INTEGER, parent_id TEXT, fork_session_id TEXT
         );
         INSERT INTO session_v2 VALUES ('root', 'Root', 'D:/work', 1, NULL, NULL, NULL);
         INSERT INTO session_v2 VALUES ('child-a', 'Fork A', 'D:/work', 2, NULL, 'root', NULL);
         INSERT INTO session_v2 VALUES ('child-b', 'Fork B', 'D:/work', 3, NULL, NULL, 'root');",
    )
    .unwrap();
    drop(db);

    let roots = StoreRoots {
        opencode_db: Some(db_path),
        ..Default::default()
    };
    let reader = for_harness(HarnessId::OpenCode).unwrap();
    let listed = reader.list(&roots).unwrap();
    let all = reader.list_all(&roots).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(all.len(), 3);
    assert!(listed.iter().all(|info| info.parent.is_none()));
    let child = all.iter().find(|info| info.id == "child-a").unwrap();
    assert_eq!(child.parent.as_deref(), Some("root"));
    assert_eq!(
        child.parent_kind,
        Some(mukade::model::ParentKind::spawn()),
        "`parent_id` is the session that spawned this one"
    );
}

/// Run the inventory with isolated homes and binaries, then apply only this test's environment.
fn harnesses_with(scratch: &Path, overrides: &[(&str, &str)]) -> (bool, String, String) {
    harnesses_args(scratch, &[], overrides)
}

fn harnesses_args(
    scratch: &Path,
    args: &[&str],
    overrides: &[(&str, &str)],
) -> (bool, String, String) {
    let home = scratch.join("home");
    let isolated = scratch.join("isolated");
    std::fs::create_dir_all(isolated.join("bin")).unwrap();
    let mut command = Command::new(BIN);
    command
        .arg("harnesses")
        .args(args)
        .env("PATH", isolated.join("bin"))
        .env("USERPROFILE", &home)
        .env("HOME", &home)
        .env("APPDATA", &isolated)
        .env("LOCALAPPDATA", &isolated)
        .env("XDG_DATA_HOME", home.join("xdg-data"))
        .env("CLAUDE_CONFIG_DIR", &home)
        .env("CODEX_HOME", &home)
        .env("OPENCODE_DB", home.join("opencode.db"))
        .env("PI_CODING_AGENT_DIR", &home)
        .env_remove("MUKADE_CLAUDE_EXE")
        .env_remove("MUKADE_CODEX_EXE")
        .env_remove("MUKADE_OPENCODE_EXE")
        .env_remove("MUKADE_PI_EXE")
        .env_remove("MUKADE_DATA_DIR");
    for (name, value) in overrides {
        command.env(name, value);
    }
    let output = command.output().expect("the inventory must run");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn create_opencode_inventory_db(path: &Path, forked: bool) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch(
        "CREATE TABLE session_v2 (
             id TEXT PRIMARY KEY, title TEXT, directory TEXT, time_updated INTEGER,
             time_archived INTEGER, parent_id TEXT, fork_session_id TEXT, fork_boundary TEXT
         );
         INSERT INTO session_v2 VALUES ('root', 'Root', 'D:/work', 1, NULL, NULL, NULL, NULL);",
    )
    .unwrap();
    if forked {
        db.execute(
            "INSERT INTO session_v2 VALUES ('fork', 'Fork', 'D:/work', 2, NULL, NULL, 'root',
                 '{\"type\":\"through\",\"messageID\":\"msg_1\"}')",
            [],
        )
        .unwrap();
    }
}

#[test]
fn harness_inventory_reads_an_explicit_opencode_database_with_a_custom_name() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-harnesses-custom-db");
    let db_path = scratch.join("home/custom-name.db");
    create_opencode_inventory_db(&db_path, true);
    let (ok, stdout, stderr) =
        harnesses_with(&scratch, &[("OPENCODE_DB", db_path.to_str().unwrap())]);
    assert!(ok, "{stderr}");
    let section = stdout.split("\nopencode (").nth(1).unwrap();
    assert!(section.contains("status:   recognized"), "{section}");
    assert!(section.contains("sessions: 2"), "{section}");
    assert!(section.contains("forks:    1"), "{section}");

    rusqlite::Connection::open(&db_path)
        .unwrap()
        .execute("DELETE FROM session_v2", [])
        .unwrap();
    let (ok, stdout, stderr) =
        harnesses_with(&scratch, &[("OPENCODE_DB", db_path.to_str().unwrap())]);
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "opencode");
    assert!(section.contains("status:   recognized"), "{section}");
    assert!(section.contains("sessions: 0"), "{section}");
}

#[test]
fn harness_inventory_resolves_a_relative_opencode_database_under_its_data_directory() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-harnesses-relative-db");
    let db_path = scratch
        .join("home")
        .join("xdg-data")
        .join("opencode")
        .join("custom.db");
    create_opencode_inventory_db(&db_path, false);
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[("OPENCODE_DB", "custom.db")]);
    assert!(ok, "{stderr}");
    let section = stdout.split("\nopencode (").nth(1).unwrap();
    assert!(
        section.contains(&db_path.display().to_string()),
        "{section}"
    );
    assert!(section.contains("status:   recognized"), "{section}");
    assert!(section.contains("sessions: 1"), "{section}");
}

#[test]
fn harness_inventory_does_not_treat_opencode_memory_as_a_file() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-harnesses-memory-db");
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[("OPENCODE_DB", ":memory:")]);
    assert!(ok, "{stderr}");
    let section = stdout.split("\nopencode (").nth(1).unwrap();
    assert!(
        section.contains("status:   non-persistent (:memory:)"),
        "{section}"
    );
    assert!(section.contains("sessions: unknown"), "{section}");
}

/// One harness's block of the inventory.
fn inventory_section<'a>(stdout: &'a str, harness: &str) -> &'a str {
    let section = stdout
        .split(&format!("\n{harness} ("))
        .nth(1)
        .unwrap_or_else(|| panic!("no {harness} section in {stdout}"));
    section.split("\n\n").next().unwrap_or(section)
}

#[test]
fn harness_inventory_counts_an_explicit_empty_store_as_zero() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses-empty-store");
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[]);
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "claude_code");
    // An empty store is said to be empty, not recognized: it has no layout to recognize.
    assert!(section.contains("status:   empty"), "{section}");
    assert!(section.contains("sessions: 0"), "{section}");
}

/// A store a variable names is said to be what was found there: `recognized` only for the
/// harness's own layout, `empty` for a folder that holds no file, and otherwise a configured store
/// whose layout is not recognized.
#[test]
fn harness_inventory_says_what_an_explicit_store_holds() {
    let scratch = support::scratch(HarnessId::Pi, "cli-harnesses-explicit-status");
    let empty = scratch.join("home").join("empty-pi");
    std::fs::create_dir_all(empty.join("sessions")).unwrap();
    let other = scratch.join("home").join("other-pi");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("notes.txt"), "not a Pi store").unwrap();

    let (ok, stdout, stderr) = harnesses_with(
        &scratch,
        &[("PI_CODING_AGENT_DIR", empty.to_str().unwrap())],
    );
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "pi");
    assert!(section.contains("status:   empty"), "{section}");
    assert!(section.contains("sessions: 0"), "{section}");
    assert!(
        section.contains("[PI_CODING_AGENT_DIR; environment]"),
        "{section}"
    );

    let (ok, stdout, stderr) = harnesses_with(
        &scratch,
        &[("PI_CODING_AGENT_DIR", other.to_str().unwrap())],
    );
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "pi");
    assert!(
        section.contains("status:   configured, layout not recognized"),
        "{section}"
    );
    assert!(!section.contains("status:   recognized"), "{section}");

    let notes = other.join("notes.txt");
    let (ok, stdout, stderr) = harnesses_with(
        &scratch,
        &[("MUKADE_VSCODE_COPILOT_HOME", notes.to_str().unwrap())],
    );
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "vscode_copilot");
    assert!(
        section.contains("status:   configured, layout not recognized"),
        "{section}"
    );

    // The same store with a Pi session in it is Pi's.
    support::stage_fixture(HarnessId::Pi, &scratch);
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[]);
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "pi");
    assert!(section.contains("status:   recognized"), "{section}");
    assert!(section.contains("sessions: 1"), "{section}");
}

/// Antigravity IDE keeps Antigravity CLI's layout: its standard store is recognized as the IDE's,
/// though detection names the CLI for it.
#[test]
fn harness_inventory_recognizes_the_antigravity_ide_store_in_its_standard_place() {
    let scratch = support::scratch(HarnessId::AntigravityIde, "cli-harnesses-agy-ide");
    let staged = support::stage_antigravity_ide(&scratch);
    let standard = scratch.join("home").join(".gemini").join("antigravity");
    std::fs::create_dir_all(standard.parent().unwrap()).unwrap();
    std::fs::rename(&staged, &standard).unwrap();
    // Empty is unset: the inventory looks at the standard store.
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[("MUKADE_AGY_IDE_HOME", "")]);
    assert!(ok, "{stderr}");
    let section = inventory_section(&stdout, "antigravity_ide");
    assert!(
        section.contains(&standard.display().to_string()),
        "{section}"
    );
    assert!(
        section.contains("[MUKADE_AGY_IDE_HOME; default]"),
        "{section}"
    );
    assert!(section.contains("status:   recognized"), "{section}");
    assert!(!section.contains("sessions: 0"), "{section}");
}

#[test]
fn harness_inventory_probes_a_configured_binary_without_creating_probe_files() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses-version-probe");
    let executable = support::launcher(
        &scratch.join("bin"),
        "claude",
        "echo claude-code 9.9.9",
        "echo claude-code 9.9.9",
    );
    let data = scratch.join("probe-data");
    let (ok, stdout, stderr) = harnesses_with(
        &scratch,
        &[
            ("MUKADE_CLAUDE_EXE", executable.to_str().unwrap()),
            ("MUKADE_DATA_DIR", data.to_str().unwrap()),
        ],
    );
    assert!(ok, "{stderr}");
    let section = stdout.split("\nclaude_code (").nth(1).unwrap();
    assert!(section.contains("version:  9.9.9"), "{section}");
    assert!(section.contains("[MUKADE_CLAUDE_EXE]"), "{section}");
    assert!(
        !data.exists(),
        "the version probe wrote to {}",
        data.display()
    );
}

/// A variable that names a binary that is not there does not make it configured: a spawn of it
/// would fail.
#[test]
fn harness_inventory_says_a_configured_binary_that_is_not_there() {
    let scratch = support::scratch(HarnessId::Codex, "cli-harnesses-named-absent");
    let gone = scratch.join("gone").join("codex");
    let (ok, stdout, stderr) =
        harnesses_with(&scratch, &[("MUKADE_CODEX_EXE", gone.to_str().unwrap())]);
    assert!(ok, "{stderr}");
    let section = stdout.split("\ncodex (").nth(1).unwrap();
    assert!(section.contains("- configured, no such file"), "{section}");
    assert!(section.contains("[MUKADE_CODEX_EXE]"), "{section}");
    assert!(section.contains("version:  unknown"), "{section}");
}

#[test]
fn harness_inventory_uses_a_managed_pi_launcher_from_the_catalog() {
    let scratch = support::scratch(HarnessId::Pi, "cli-harnesses-managed-pi");
    let executable = support::launcher(
        &scratch.join("home").join(".pi").join("agent").join("bin"),
        "pi",
        "echo pi 9.8.7",
        "echo pi 9.8.7",
    );
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[]);
    assert!(ok, "{stderr}");
    let section = stdout.split("\npi (").nth(1).unwrap();
    assert!(
        section.contains(&executable.display().to_string()),
        "{section}"
    );
    assert!(section.contains("[catalog location]"), "{section}");
    assert!(section.contains("version:  9.8.7"), "{section}");
}

#[test]
fn harness_inventory_reports_pi_header_errors_instead_of_zero_forks() {
    let scratch = support::scratch(HarnessId::Pi, "cli-harnesses-malformed-pi");
    let file = scratch.join("home/sessions/--project--/bad.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "not-json\n").unwrap();
    let (ok, stdout, stderr) = harnesses_with(&scratch, &[]);
    assert!(ok, "{stderr}");
    let section = stdout.split("\npi (").nth(1).unwrap();
    assert!(section.contains("sessions: 1"), "{section}");
    assert!(
        section.contains("forks:    unknown (parse Pi session header"),
        "{section}"
    );
}

#[test]
fn harnesses_rejects_options_it_does_not_define() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses-options");
    let (code, _, stderr) = cli_code(&scratch, &["harnesses", "--root", "elsewhere"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("harnesses takes no options"), "{stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["harnesses", "--json", "--root", "elsewhere"]);
    assert_eq!(code, Some(1), "{stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["harnesses", "claude_code"]);
    assert_eq!(code, Some(1), "one harness is the JSON form's: {stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["harnesses", "nobody", "--json"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("unknown harness"), "{stderr}");
    let (code, _, stderr) = cli_code(&scratch, &["intents", "--json"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("--json is supported only by work and harnesses"),
        "{stderr}"
    );
}

/// The form a program reads (including the plugin manager): what was found, never the plain command name of a harness
/// that was not, and the configuration folder with the default beside the one in use.
#[test]
fn harnesses_json_names_what_was_found_and_where_each_harness_is_configured() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses-json");
    let executable = support::launcher(
        &scratch.join("bin"),
        "claude",
        "echo claude-code 9.9.9",
        "echo claude-code 9.9.9",
    );
    let home = scratch.join("home");
    let data = scratch.join("probe-data");
    let overrides = [
        ("MUKADE_CLAUDE_EXE", executable.to_str().unwrap()),
        ("MUKADE_DATA_DIR", data.to_str().unwrap()),
    ];
    let (ok, stdout, stderr) = harnesses_args(&scratch, &["--json"], &overrides);
    assert!(ok, "{stderr}");
    let all: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
    assert_eq!(stdout, format!("{all}\n"));
    assert_eq!(all["schema"], "mukade.harnesses/1");
    let rows = all["harnesses"].as_array().unwrap();
    let named: Vec<_> = rows
        .iter()
        .map(|row| row["harness"].as_str().unwrap())
        .collect();
    assert_eq!(named, HarnessId::ALL.map(|harness| harness.as_str()));

    let row = |id: &str| rows.iter().find(|row| row["harness"] == id).unwrap();
    let claude = row("claude_code");
    assert_eq!(claude["name"], "Claude Code");
    assert_eq!(claude["executable"]["path"], executable.to_str().unwrap());
    assert_eq!(claude["executable"]["source"], "environment");
    assert_eq!(claude["version"], "9.9.9");
    assert_eq!(claude["config"]["path"], home.to_str().unwrap());
    assert_eq!(claude["config"]["source"], "environment");
    let default = claude["config"]["default"].as_str().unwrap();
    assert_eq!(Path::new(default), home.join(".claude"));
    // Nothing on PATH and no known location: no executable, no version asked for.
    assert!(row("codex")["executable"].is_null(), "{stdout}");
    assert!(row("codex")["version"].is_null(), "{stdout}");
    assert!(
        row("deepseek_harness")["config"]["path"].is_string(),
        "{stdout}"
    );

    let (ok, stdout, stderr) = harnesses_args(&scratch, &["claude_code", "--json"], &overrides);
    assert!(ok, "{stderr}");
    let one: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
    assert_eq!(one["harnesses"], serde_json::json!([claude]));
}

/// Golden check for `harnesses --json` under a completely fixed environment: verifies every
/// harness row (`mukade.harnesses/1`) stays identical across the migration to `vago-core`.
#[test]
fn harnesses_json_golden_output_matches_vago_core_backed_catalog() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-harnesses-golden");
    let home = scratch.join("home");
    let isolated = scratch.join("isolated");
    let path_bin = isolated.join("bin");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&path_bin).unwrap();

    let claude_exe = support::launcher(
        &scratch.join("env-bin"),
        "claude",
        "echo 2.1.340 (Claude Code)",
        "echo '2.1.340 (Claude Code)'",
    );
    let codex_exe = support::launcher(
        &path_bin,
        "codex",
        "echo codex-cli 0.172.0",
        "echo codex-cli 0.172.0",
    );
    let pi_catalog_exe = support::launcher(
        &home.join(".pi").join("agent").join("bin"),
        "pi",
        "echo pi 1.7.0",
        "echo pi 1.7.0",
    );
    let data = scratch.join("probe-data");

    let mut command = Command::new(BIN);
    command
        .args(["harnesses", "--json"])
        .env("PATH", &path_bin)
        .env("USERPROFILE", &home)
        .env("HOME", &home)
        .env("APPDATA", &isolated)
        .env("LOCALAPPDATA", &isolated)
        .env("XDG_DATA_HOME", home.join("xdg-data"))
        .env("XDG_CONFIG_HOME", home.join("xdg-config"))
        .env("CLAUDE_CONFIG_DIR", home.join("custom-claude"))
        .env("MUKADE_CLAUDE_EXE", &claude_exe)
        .env("MUKADE_DATA_DIR", &data);
    for var in [
        "CODEX_HOME",
        "OPENCODE_DB",
        "PI_CODING_AGENT_DIR",
        "HERMES_HOME",
        "DSH_HOME",
        "MUKADE_AGY_HOME",
        "MUKADE_AGY_IDE_HOME",
        "MUKADE_VSCODE_COPILOT_HOME",
        "MUKADE_CODEX_EXE",
        "MUKADE_OPENCODE_EXE",
        "MUKADE_PI_EXE",
        "MUKADE_HERMES_EXE",
        "MUKADE_DSH_EXE",
        "MUKADE_AGY_EXE",
        "MUKADE_AGY_IDE_EXE",
        "MUKADE_VSCODE_EXE",
    ] {
        command.env_remove(var);
    }
    let output = command.output().expect("harnesses --json runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: Value =
        serde_json::from_slice(&output.stdout).expect("harnesses --json prints one JSON object");
    let text = |p: PathBuf| p.to_string_lossy().into_owned();
    let hermes_default = if cfg!(windows) {
        isolated.join("hermes")
    } else {
        home.join(".hermes")
    };
    // The refusals' words are the adapters' own (checked in tests/ask.rs).
    let refusal = |harness| match mukade::harnesses::get(harness).no_tools() {
        mukade::harnesses::NoTools::Refused(reason) => reason,
        other => panic!("{harness}: {other:?}"),
    };
    let agy_refusal = refusal(HarnessId::Antigravity);
    let mukade::harnesses::NoTools::Partial {
        how: codex_how,
        remaining: codex_remaining,
        ..
    } = mukade::harnesses::get(HarnessId::Codex).no_tools()
    else {
        panic!("Codex runs with the tools it cannot remove, marked partial");
    };
    // The arguments each takes with --no-tools, written out: any change to what a harness takes is
    // seen here. `any` takes its value after `=` too, `spaced` only as the next argument.
    let any = |names: &[&str]| serde_json::json!({"names": names, "value": "any", "equals": true});
    let spaced =
        |names: &[&str]| serde_json::json!({"names": names, "value": "any", "equals": false});
    let flag = |names: &[&str]| serde_json::json!({"names": names, "value": "none"});
    let claude_args = serde_json::json!([
        any(&["--append-system-prompt"]),
        any(&["--system-prompt"]),
        any(&["--fallback-model"]),
        any(&["--max-budget-usd"]),
        any(&["--effort"]),
        any(&["-n", "--name"]),
        flag(&["--exclude-dynamic-system-prompt-sections"]),
        flag(&["--disable-slash-commands"]),
        flag(&["--no-session-persistence"]),
    ]);
    let codex_args = serde_json::json!([
        {
            "names": ["-c", "--config"],
            "value": "keys",
            "keys": [
                "model",
                "model_provider",
                "model_reasoning_effort",
                "model_reasoning_summary",
                "model_verbosity",
                "model_context_window",
                "model_auto_compact_token_limit",
                "service_tier",
                "hide_agent_reasoning",
                "show_raw_agent_reasoning"
            ],
            "equals": true
        },
        any(&["-m", "--model"]),
        any(&["--disable"]),
        any(&["-i", "--image"]),
        any(&["--output-schema"]),
        any(&["--local-provider"]),
        any(&["--color"]),
        flag(&["--oss"]),
        flag(&["--strict-config"]),
    ]);
    let opencode_args = serde_json::json!([
        any(&["--title"]),
        any(&["-f", "--file"]),
        any(&["--log-level"]),
        flag(&["--thinking"]),
        flag(&["--print-logs"]),
        flag(&["--archived"]),
    ]);
    let pi_args = serde_json::json!([
        spaced(&["--model"]),
        spaced(&["--provider"]),
        spaced(&["--api-key"]),
        spaced(&["--system-prompt"]),
        spaced(&["--append-system-prompt"]),
        spaced(&["--thinking"]),
        spaced(&["-n", "--name"]),
        spaced(&["-xt", "--exclude-tools"]),
        flag(&["-ne", "--no-extensions"]),
        flag(&["-ns", "--no-skills"]),
        flag(&["-np", "--no-prompt-templates"]),
        flag(&["-nc", "--no-context-files"]),
        flag(&["-na", "--no-approve"]),
        flag(&["--no-themes"]),
        flag(&["--offline"]),
        flag(&["--verbose"]),
    ]);
    let hermes_args = serde_json::json!([
        any(&["-m", "--model"]),
        any(&["--provider"]),
        any(&["--base-url"]),
        any(&["--api-key"]),
        any(&["--reasoning"]),
        any(&["--max-turns"]),
        any(&["--source"]),
        flag(&["--ignore-rules"]),
        flag(&["--pass-session-id"]),
    ]);
    let expected = serde_json::json!({
        "schema": "mukade.harnesses/1",
        "harnesses": [
            {
                "harness": "claude_code",
                "name": "Claude Code",
                "executable": { "path": text(claude_exe), "source": "environment" },
                "version": "2.1.340",
                "config": {
                    "path": text(home.join("custom-claude")),
                    "source": "environment",
                    "default": text(home.join(".claude"))
                },
                "ask": true,
                "models": "catalog",
                "system": {"mode": "native", "how": "--append-system-prompt-file"},
                "no_tools": {"supported": true, "partial": false, "how": "--strict-mcp-config --tools \"\" --settings <CLAUDE_CODE_EXTRA_BODY={}, CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1>, and no managed settings that give a tool back", "args": claude_args}
            },
            {
                "harness": "codex",
                "name": "Codex CLI",
                "executable": { "path": text(codex_exe), "source": "path" },
                "version": "0.172.0",
                "config": {
                    "path": text(home.join(".codex")),
                    "source": "default",
                    "default": text(home.join(".codex"))
                },
                "ask": true,
                "models": "harness",
                "system": {"mode": "native", "how": "-c developer_instructions=<text>; ahead of the prompt where a batch launcher cannot carry it"},
                "no_tools": {"supported": true, "partial": true, "how": codex_how, "remaining": codex_remaining, "args": codex_args}
            },
            {
                "harness": "opencode",
                "name": "OpenCode",
                "executable": null,
                "version": null,
                "config": {
                    "path": text(home.join("xdg-config").join("opencode")),
                    "source": "default",
                    "default": text(home.join("xdg-config").join("opencode"))
                },
                "ask": true,
                "models": "harness",
                "system": {"mode": "native", "how": "OPENCODE_CONFIG_CONTENT, with a file of the run added to its instructions"},
                "no_tools": {"supported": true, "partial": false, "how": "--agent mukade-no-tools, an agent whose permission denies every tool (OPENCODE_CONFIG_CONTENT)", "args": opencode_args}
            },
            {
                "harness": "pi",
                "name": "Pi",
                "executable": { "path": text(pi_catalog_exe), "source": "catalog" },
                "version": "1.7.0",
                "config": {
                    "path": text(home.join(".pi").join("agent")),
                    "source": "default",
                    "default": text(home.join(".pi").join("agent"))
                },
                "ask": true,
                "models": "harness",
                "system": {"mode": "native", "how": "--append-system-prompt <file>"},
                "no_tools": {"supported": true, "partial": false, "how": "--no-tools --no-mcp --no-extensions --agent-dir <the folder checked>, and models.json's samplingParams only sampling parameters, and no session made with tools", "args": pi_args}
            },
            {
                "harness": "hermes",
                "name": "Hermes Agent",
                "executable": null,
                "version": null,
                "config": {
                    "path": text(hermes_default.clone()),
                    "source": "default",
                    "default": text(hermes_default)
                },
                "ask": true,
                "models": null,
                "system": {"mode": "native", "how": "HERMES_EPHEMERAL_SYSTEM_PROMPT=<text>; ahead of the prompt where it is too long for a variable"},
                "no_tools": {"supported": true, "partial": false, "how": "--toolsets= (no toolset)", "args": hermes_args}
            },
            {
                "harness": "deepseek_harness",
                "name": "DeepSeek Harness",
                "executable": null,
                "version": null,
                "config": {"path":text(home.join(".dsh")),"source":"default","default":text(home.join(".dsh"))},
                "ask": true,
                "models": null,
                "system": {"mode": "native", "how": "a patch that sets the personaSuffix of the system-prompt plugin; ahead of the prompt where the text holds {{"},
                "no_tools": {"supported": true, "partial": false, "how": "a patch, applied last, that disables every plugin of the headless profile (the caller's patches included) but those known to offer the model no tool", "args": [{"names": ["--patch"], "value": "any", "equals": true}]}
            },
            {
                "harness": "antigravity",
                "name": "Antigravity CLI",
                "executable": null,
                "version": null,
                "config": {
                    "path": text(home.join(".gemini").join("config")),
                    "source": "default",
                    "default": text(home.join(".gemini").join("config"))
                },
                "ask": true,
                "models": null,
                "system": {"mode": "prepended"},
                "no_tools": {"supported": false, "reason": agy_refusal}
            },
            {
                "harness": "antigravity_ide",
                "name": "Antigravity IDE",
                "executable": null,
                "version": null,
                "config": {
                    "path": text(home.join(".gemini").join("config")),
                    "source": "default",
                    "default": text(home.join(".gemini").join("config"))
                },
                "ask": false,
                "models": null,
                "system": {"mode": "prepended"},
                "no_tools": {"supported": false, "reason": "it has no headless run mukade can start"}
            },
            {
                "harness": "vscode_copilot",
                "name": "VS Code Copilot",
                "executable": null,
                "version": null,
                "config": null,
                "ask": false,
                "models": null,
                "system": {"mode": "prepended"},
                "no_tools": {"supported": false, "reason": "it has no headless run mukade can start"}
            }
        ]
    });
    assert_eq!(actual, expected);
}

#[test]
fn harnesses_json_resolves_mukade_only_vscode_override() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "cli-harnesses-vscode-env");
    let code_exe = support::launcher(&scratch.join("bin"), "code", "echo 1.99.0", "echo 1.99.0");
    let data = scratch.join("probe-data");
    let overrides = [
        ("MUKADE_VSCODE_EXE", code_exe.to_str().unwrap()),
        ("MUKADE_DATA_DIR", data.to_str().unwrap()),
    ];
    let (ok, stdout, stderr) = harnesses_args(&scratch, &["vscode_copilot", "--json"], &overrides);
    assert!(ok, "{stderr}");
    let out: Value = serde_json::from_str(&stdout).expect("one JSON object");
    let row = &out["harnesses"][0];
    assert_eq!(row["harness"], "vscode_copilot");
    assert_eq!(row["executable"]["path"], code_exe.to_str().unwrap());
    assert_eq!(row["executable"]["source"], "environment");
    assert_eq!(row["version"], "1.99.0");
}

/// `--identity` is machine-readable and takes no arguments; `--version` is its name and version.
#[test]
fn identity_prints_the_name_version_and_target() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-identity");
    let (code, stdout, stderr) = cli_code(&scratch, &["--identity"]);
    assert_eq!(code, Some(0), "{stderr}");
    let identity: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(identity["name"], "mukade");
    assert_eq!(identity["version"], env!("CARGO_PKG_VERSION"));
    let expected_target = if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
        "x86_64-pc-windows-msvc"
    } else {
        "other"
    };
    assert_eq!(identity["target"], expected_target);
    let (code, _, stderr) = cli_code(&scratch, &["--identity", "extra"]);
    assert_ne!(code, Some(0));
    assert!(stderr.contains("takes no arguments"), "{stderr}");
    for flag in ["--version", "-V"] {
        let (code, stdout, stderr) = cli_code(&scratch, &[flag]);
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(stdout, format!("mukade {}\n", env!("CARGO_PKG_VERSION")));
    }
}

/// Every option states which commands it belongs to, and every value is checked before a store is
/// read: a caller cannot believe a typo took effect.
#[test]
fn options_are_refused_where_they_cannot_apply() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-option-refusals");
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let document = scratch.join("document.json");
    std::fs::write(&document, serde_json::to_string(&doc).unwrap()).unwrap();
    let document = document.to_str().unwrap();

    let hash = "0".repeat(64);
    let cases: Vec<(Vec<&str>, &str)> = vec![
        (
            vec!["list", "claude_code", "--without-tools"],
            "--without-tools is supported only by hop, write and document",
        ),
        (
            vec!["list", "claude_code", "--interrupted", "drop"],
            "--interrupted is supported only by hop, write and document",
        ),
        (
            vec!["write", "pi", document, "--interrupted", "maybe"],
            "unknown --interrupted maybe",
        ),
        (
            vec!["dump", "claude_code", "c45db7bc", "--expect-sha256", "abc"],
            "--expect-sha256 is supported only by hop",
        ),
        (
            vec!["hop", "claude_code", "x", "pi", "--expect-sha256", "zz"],
            "--expect-sha256 must be a 64-digit SHA-256",
        ),
        (
            vec!["list", "claude_code", "--tool-map", "tools.json"],
            "--tool-map is supported only by hop, write and document",
        ),
        (
            vec!["list", "claude_code", "--dest-id", "x"],
            "--dest-id, --dest-agent and --metadata-file are supported only",
        ),
        (
            vec![
                "document",
                "opencode",
                "claude_code",
                "x",
                "--dest-path",
                "out.jsonl",
            ],
            "--dest-path is supported only by hop and write",
        ),
        (
            vec![
                "document",
                "opencode",
                "claude_code",
                "x",
                "--dest-version",
                "2.1.4",
            ],
            "--dest-version is supported only by hop and write",
        ),
        (
            vec!["write", "pi", document, "--dest-agent", "analyst"],
            "--dest-agent and --metadata-file are supported only for an OpenCode destination",
        ),
        (
            vec!["write", "pi", document, "--reasoning", "nope"],
            "unknown --reasoning nope",
        ),
        (
            vec!["write", "pi", document, "--dest-shell", "nope"],
            "unknown --dest-shell nope (bash, sh, zsh, dash, ksh, posix, powershell, pwsh, none)",
        ),
        (
            vec!["write", "pi", document, "--compaction", "bogus"],
            "--compaction is supported only by dump, hop and document (document: native only)",
        ),
        (
            vec!["write", "pi", document, "--summary-timeout", "5"],
            "--keep-turns, --summary-model and --summary-timeout are supported only by dump and hop",
        ),
        (
            vec!["write", "pi", document, "--dest-id", "not-a-uuid"],
            "invalid destination session ID",
        ),
        (
            vec!["write", "opencode", document, "--dest-id", "../invalid"],
            "invalid destination session ID",
        ),
        (
            vec![
                "hop",
                "claude_code",
                "x",
                "pi",
                "--compaction",
                "summary",
                "--summary-timeout",
                "0",
            ],
            "not a number of seconds",
        ),
        (
            vec![
                "hop",
                "claude_code",
                "x",
                "pi",
                "--compaction",
                "summary",
                "--keep-turns",
                "-1",
            ],
            "not a number of turns",
        ),
    ];
    for (args, expected) in cases {
        // A hash of zeros passes the syntax check, so the hop fails on the source, not the flag.
        if args.contains(&hash.as_str()) {
            continue;
        }
        let (code, _, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(1), "{args:?} was not a usage error: {stderr}");
        assert!(stderr.contains(expected), "{args:?}: {stderr}");
    }
}

/// Each command takes the options of its own row, and any other is refused (exit 1) before
/// anything is read or written, with the option and the commands that take it: an option a
/// command ignored would let a caller believe it took effect.
#[test]
fn every_command_refuses_an_option_it_does_not_use() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-unused-options");
    let id = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let id = id.as_str();
    let home = scratch.join("home");
    let home = home.to_str().unwrap();
    let out = scratch.join("out.json");
    let out = out.to_str().unwrap();
    let doc = scratch.join("document.json");
    std::fs::write(&doc, "{}").unwrap();
    let doc = doc.to_str().unwrap();
    let writers = "supported only by hop, write and document";
    let by_dump = "is supported only by dump";
    let by_hop_write = "is supported only by hop and write";
    let by_readers = "is supported only by dump, hop and document";
    let root = "--root is supported only by list, overview, resume, work, handoff, dump, hop, \
                write and document";
    let exe = "--claude-exe is supported only by hop, write, document, handoff, resume and \
               dump, where they start that harness (dump only to summarize)";
    let from_source = "it starts its source, claude_code, only for --compaction summary \
                       or --intent";
    let opencode = "(an OpenCode session is read with the opencode MUKADE_OPENCODE_EXE \
                    names, else the one on PATH)";
    let document = ["document", "opencode", "claude_code", id];
    let cases: Vec<(Vec<&str>, String)> = vec![
        (
            vec!["list", "claude_code", "--output", out],
            format!("--output {by_dump}"),
        ),
        (
            vec!["list", "claude_code", "--manifest", out],
            format!("--manifest {by_hop_write}"),
        ),
        (
            vec!["list", "claude_code", "--cwd", "work"],
            format!("--cwd is {writers}"),
        ),
        (
            vec!["list", "claude_code", "--model", "m1"],
            format!("--model is {writers}"),
        ),
        (
            vec!["list", "claude_code", "--resume-prompt", "go on"],
            format!("--resume-prompt {by_hop_write}"),
        ),
        (
            vec!["list", "claude_code", "--from-file", doc],
            format!("--from-file {by_readers}"),
        ),
        (
            vec!["list", "claude_code", "--all-branches"],
            format!("--all-branches {by_readers}"),
        ),
        (
            vec!["list", "claude_code", "--reasoning", "bogus"],
            format!("--reasoning is {writers}"),
        ),
        (
            vec!["list", "claude_code", "--dest-shell", "bogus"],
            format!("--dest-shell is {writers}"),
        ),
        (
            vec!["list", "claude_code", "--dest-version", "1.0"],
            format!("--dest-version {by_hop_write}"),
        ),
        (
            vec!["list", "claude_code", "--project-id", "global"],
            format!("--project-id is {writers}"),
        ),
        (
            vec!["list", "claude_code", "--claude-exe", "claude"],
            exe.to_string(),
        ),
        (
            vec!["overview", "claude_code", id, "--cwd", "work"],
            format!("--cwd is {writers}"),
        ),
        (
            vec!["overview", "claude_code", id, "--model", "m1"],
            format!("--model is {writers}"),
        ),
        (
            vec!["overview", "claude_code", id, "--manifest", out],
            format!("--manifest {by_hop_write}"),
        ),
        (
            vec!["overview", "claude_code", id, "--all-branches"],
            format!("--all-branches {by_readers}"),
        ),
        (
            vec!["overview", "claude_code", id, "--from-file", doc],
            format!("--from-file {by_readers}"),
        ),
        (
            vec!["resume", "claude_code", id, "--resume-prompt", "hello"],
            format!("--resume-prompt {by_hop_write}"),
        ),
        (
            vec!["resume", "claude_code", id, "--pi-exe", "pi"],
            "--pi-exe is not used here: this resume starts only claude_code".into(),
        ),
        (
            vec!["work", "claude_code", id, "--model", "m1"],
            format!("--model is {writers}"),
        ),
        (
            vec!["handoff", "claude_code", id, "codex", "--cwd", "work"],
            format!("--cwd is {writers}"),
        ),
        (
            vec!["dump", "claude_code", id, "--manifest", out],
            format!("--manifest {by_hop_write}"),
        ),
        (
            vec!["dump", "claude_code", id, "--reasoning", "drop"],
            format!("--reasoning is {writers}"),
        ),
        (
            [document.to_vec(), vec!["--output", out]].concat(),
            format!("--output {by_dump}"),
        ),
        (
            [document.to_vec(), vec!["--manifest", out]].concat(),
            format!("--manifest {by_hop_write}"),
        ),
        (
            [document.to_vec(), vec!["--resume-prompt", "go on"]].concat(),
            format!("--resume-prompt {by_hop_write}"),
        ),
        (
            vec!["write", "pi", doc, "--all-branches"],
            format!("--all-branches {by_readers}"),
        ),
        (
            vec!["write", "pi", doc, "--from-file", doc],
            format!("--from-file {by_readers}"),
        ),
        (
            vec!["detect", home, "--root", home],
            format!("{root}; detect takes no options"),
        ),
        (
            vec!["detect", home, "--cwd", "work"],
            format!("--cwd is {writers}; detect takes no options"),
        ),
        (
            vec!["scan", home, "--root", home],
            format!("{root}; scan takes only --depth"),
        ),
        // An executable is the binary of a harness the command starts, and of no other.
        (
            vec!["dump", "claude_code", id, "--claude-exe", "claude"],
            format!("--claude-exe is not used here: this dump starts no harness; {from_source}"),
        ),
        (
            vec!["dump", "claude_code", id, "--pi-exe", "pi"],
            "--pi-exe is not used here: this dump starts no harness".into(),
        ),
        (
            vec!["hop", "claude_code", id, "codex", "--pi-exe", "pi"],
            "--pi-exe is not used here: this hop starts only codex".into(),
        ),
        (
            vec!["hop", "claude_code", id, "codex", "--claude-exe", "claude"],
            format!("--claude-exe is not used here: this hop starts only codex; {from_source}"),
        ),
        (
            vec!["hop", "claude_code", id, "codex", "--vscode-exe", "code"],
            "--vscode-exe is not used here: this hop starts only codex".into(),
        ),
        (
            vec!["hop", "opencode", "x", "pi", "--opencode-exe", "opencode"],
            opencode.to_string(),
        ),
        (
            vec!["write", "pi", doc, "--codex-exe", "codex"],
            "--codex-exe is not used here: this write starts only pi".into(),
        ),
        (
            [document.to_vec(), vec!["--claude-exe", "claude"]].concat(),
            "--claude-exe is not used here: this document starts only opencode".into(),
        ),
        (
            vec![
                "handoff",
                "claude_code",
                id,
                "codex",
                "--claude-exe",
                "claude",
            ],
            "--claude-exe is not used here: this handoff starts only codex".into(),
        ),
    ];
    for (args, expected) in cases {
        let (code, stdout, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(1), "{args:?}: {stderr}");
        assert!(stdout.is_empty(), "{args:?}: {stdout}");
        assert!(
            stderr.contains(&expected),
            "{args:?}: expected {expected:?} in {stderr:?}"
        );
        assert!(!Path::new(out).exists(), "{args:?} wrote {out}");
    }
}

/// `document`'s `--root` names the store of the source it reads, as a hop's does, whatever the
/// source harness: the destination is always OpenCode, which `document` does not read.
#[test]
fn document_root_names_the_store_of_its_source() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-document-root");
    let id = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let elsewhere = scratch.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let home = scratch.join("home");
    let args = [
        "document",
        "opencode",
        "claude_code",
        id.as_str(),
        "--root",
        home.to_str().unwrap(),
        "--cwd",
        "/work",
        "--project-id",
        "p1",
        "--model-provider",
        "anthropic",
        "--model",
        "claude-x",
    ];
    // The environment names an empty store: only --root can lead to the session.
    let (code, stdout, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &args,
        &[("CLAUDE_CONFIG_DIR", elsewhere.to_str().unwrap())],
    );
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    let out: Value = serde_json::from_str(stdout.trim().lines().last().unwrap()).unwrap();
    assert!(
        out["document"]["messages"]
            .as_array()
            .is_some_and(|m| !m.is_empty()),
        "{out}"
    );
}

/// `--dest-protocol` names one of the three protocols, by any name a provider gives it; anything
/// else is refused before a store is read, since an unknown protocol would drop every reasoning
/// block as "made by another provider protocol".
#[test]
fn dest_protocol_refuses_a_name_it_does_not_know() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dest-protocol");
    let id = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let refused =
        "unknown --dest-protocol anthropc (anthropic-messages, openai-responses, openai-chat)";
    for args in [
        vec![
            "hop",
            "claude_code",
            id.as_str(),
            "pi",
            "--dest-protocol",
            "anthropc",
        ],
        vec!["write", "pi", "absent.json", "--dest-protocol", "anthropc"],
    ] {
        let (code, stdout, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(1), "{args:?}: {stderr}");
        assert!(stdout.is_empty(), "{args:?}: {stdout}");
        assert!(stderr.contains(refused), "{args:?}: {stderr}");
    }
    assert!(
        !scratch.join("home").join("sessions").exists(),
        "nothing was written"
    );

    // A provider's own name for a protocol is that protocol: the signed reasoning of the Claude
    // fixture is kept toward Pi, where without a protocol it is dropped as unknown.
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let unknown = "the destination's provider protocol is not known";
    let (_, named) = write_document(
        HarnessId::Pi,
        &doc,
        "cli-dest-protocol-alias",
        &["--dest-version", "1.2.0", "--dest-protocol", "Anthropic"],
    );
    let losses = named["manifest"]["losses"].to_string();
    assert!(!losses.contains(unknown), "{losses}");
    let (_, unnamed) = write_document(
        HarnessId::Pi,
        &doc,
        "cli-dest-protocol-none",
        &["--dest-version", "1.2.0"],
    );
    let losses = unnamed["manifest"]["losses"].to_string();
    assert!(losses.contains(unknown), "{losses}");
}

/// A `dump` that cannot write its output file says why and prints no document to stdout.
#[test]
fn dump_output_to_an_unwritable_path_fails_with_a_reason() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-dump-unwritable");
    stage_fixture(HarnessId::ClaudeCode, &scratch);
    let output = scratch.join("no-such-dir").join("document.json");
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "dump",
            "claude_code",
            "c45db7bc",
            "--output",
            output.to_str().unwrap(),
        ],
    );
    assert_ne!(code, Some(0));
    assert!(stdout.trim().is_empty(), "{stdout}");
    assert!(stderr.contains("no-such-dir"), "{stderr}");
    assert!(!output.exists());
}

/// A document whose content the interchange model does not know is refused before any write.
#[test]
fn write_refuses_a_document_with_an_unknown_block() {
    let scratch = support::scratch(HarnessId::Pi, "cli-write-unknown-block");
    let (_, mut doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    doc["messages"][0]["content"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"type": "hologram", "data": 1}));
    let document = scratch.join("document.json");
    std::fs::write(&document, serde_json::to_string(&doc).unwrap()).unwrap();
    let (code, _, stderr) = cli_code(
        &scratch,
        &[
            "write",
            "pi",
            document.to_str().unwrap(),
            "--dest-version",
            "1.2.0",
        ],
    );
    assert_ne!(code, Some(0));
    assert!(stderr.contains("hologram"), "{stderr}");
    assert!(
        !scratch.join("home").join("sessions").exists(),
        "nothing was written"
    );
}
#[test]
fn list_opencode_reads_root_sessions_from_the_selected_store_without_changing_it() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-list-opencode");
    let database = scratch.join("sessions.db");
    {
        let db = rusqlite::Connection::open(&database).unwrap();
        db.execute_batch(
            "CREATE TABLE session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, title TEXT,
                 directory TEXT, time_updated INTEGER, time_archived INTEGER);
             INSERT INTO session_v2 VALUES ('ses_open', NULL, 'Open', 'D:/work', 2000, NULL);
             INSERT INTO session_v2 VALUES ('ses_archived', NULL, 'Archived', 'D:/other', 1000, 1500);
             INSERT INTO session_v2 VALUES ('ses_child', 'ses_open', 'Child', 'D:/work', 3000, NULL);",
        )
        .unwrap();
    }
    let before = std::fs::read(&database).unwrap();
    let (code, stdout, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &["list", "opencode", "--root", database.to_str().unwrap()],
        &[
            ("OPENCODE_DB", scratch.join("wrong.db").to_str().unwrap()),
            (
                "MUKADE_OPENCODE_EXE",
                scratch.join("no-engine").to_str().unwrap(),
            ),
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let rows: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2, "two root sessions: {rows:?}");
    assert_eq!(rows[0]["id"], "ses_open");
    assert_eq!(rows[0]["title"], "Open");
    assert_eq!(rows[0]["cwd"], "D:/work");
    assert_eq!(rows[0]["archived"], false);
    assert_eq!(rows[1]["id"], "ses_archived");
    assert_eq!(rows[1]["archived"], true);
    assert_eq!(
        std::fs::read(&database).unwrap(),
        before,
        "the source database must stay unchanged"
    );
    assert!(!scratch.join("wrong.db").exists());
}

/// A live store may hold sessions only in its WAL: `list` sees them without checkpointing, and
/// neither file is rewritten.
#[test]
fn list_opencode_sees_uncheckpointed_wal_without_modifying_the_store() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-list-opencode-wal");
    let database = scratch.join("sessions.db");
    let db = rusqlite::Connection::open(&database).unwrap();
    db.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
         CREATE TABLE session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, title TEXT,
             directory TEXT, time_updated INTEGER, time_archived INTEGER);
         INSERT INTO session_v2 VALUES ('ses_live', NULL, 'Live', 'D:/work', 2000, NULL);",
    )
    .unwrap();
    let wal = PathBuf::from(format!("{}-wal", database.display()));
    let before_db = std::fs::read(&database).unwrap();
    let before_wal = std::fs::read(&wal).unwrap();
    let (code, stdout, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &["list", "opencode", "--root", database.to_str().unwrap()],
        &[(
            "MUKADE_OPENCODE_EXE",
            scratch.join("no-engine").to_str().unwrap(),
        )],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let rows: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], "ses_live");
    assert_eq!(std::fs::read(&database).unwrap(), before_db);
    assert_eq!(std::fs::read(&wal).unwrap(), before_wal);
    drop(db);
}

#[test]
fn native_compaction_flags_are_refused_where_they_cannot_work() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-native-compaction-flags");
    let fixture = support::source_path(HarnessId::OpenCode);
    let cwd = scratch.to_str().unwrap();
    let absent = scratch.join("absent.json");
    let document = || {
        vec![
            "document".to_string(),
            "opencode".into(),
            "opencode".into(),
            "fixture".into(),
            "--from-file".into(),
            fixture.to_str().unwrap().into(),
            "--cwd".into(),
            cwd.into(),
            "--dest-id".into(),
            "ses_preview".into(),
            "--project-id".into(),
            "global".into(),
            "--model-provider".into(),
            "h27".into(),
            "--model".into(),
            "m1".into(),
        ]
    };
    let run = |args: Vec<String>, expected: &str| {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (code, _, stderr) = support::cli(&scratch, &refs);
        assert!(!code, "{refs:?} should fail");
        assert!(stderr.contains(expected), "{refs:?}: {stderr}");
    };

    run(
        [document(), vec!["--compaction".into(), "native".into()]].concat(),
        "--context-window is required with --compaction native",
    );
    run(
        [
            document(),
            vec![
                "--compaction".into(),
                "native".into(),
                "--context-window".into(),
                "40000".into(),
                "--keep-turns".into(),
                "2".into(),
            ],
        ]
        .concat(),
        "--keep-turns, --summary-model and --summary-timeout are supported only by dump and hop",
    );
    run(
        [document(), vec!["--context-window".into(), "40000".into()]].concat(),
        "--context-window, --max-output-tokens and --text-token-factor go with --compaction native",
    );
    // `document` writes OpenCode's own boundary or none: it says so, and who takes the others.
    for mode in ["none", "portable", "summary"] {
        run(
            [document(), vec!["--compaction".into(), mode.into()]].concat(),
            "document takes --compaction native only: --compaction none, portable and summary are \
             supported only by dump and hop",
        );
    }
    // The estimate never goes below chars/3: a factor below 1 would change nothing.
    let native = |factor: &str| -> Vec<String> {
        [
            "--compaction",
            "native",
            "--context-window",
            "40000",
            "--text-token-factor",
            factor,
        ]
        .map(String::from)
        .to_vec()
    };
    run(
        [document(), native("0.5")].concat(),
        "--text-token-factor 0.5: a token factor is a number of at least 1",
    );
    run(
        [
            vec![
                "hop".to_string(),
                "opencode".into(),
                "fixture".into(),
                "pi".into(),
                "--from-file".into(),
                fixture.to_str().unwrap().into(),
            ],
            native("0.75"),
        ]
        .concat(),
        "--text-token-factor 0.75: a token factor is a number of at least 1",
    );
    run(
        vec![
            "dump".into(),
            "opencode".into(),
            "fixture".into(),
            "--from-file".into(),
            fixture.to_str().unwrap().into(),
            "--compaction".into(),
            "native".into(),
            "--context-window".into(),
            "40000".into(),
        ],
        "--compaction native needs a destination writer: use document or hop",
    );
    run(
        vec![
            "write".into(),
            "pi".into(),
            absent.to_str().unwrap().into(),
            "--compaction".into(),
            "native".into(),
            "--context-window".into(),
            "40000".into(),
        ],
        "--compaction is supported only by dump, hop and document (document: native only)",
    );
}

/// A Pi session of two turns, each interrupted after the model had begun to answer.
fn all_interrupted_pi_source(scratch: &Path) -> (PathBuf, &'static str) {
    let id = "01a17e17-9f07-743d-8072-8b3b13d60001";
    let message = |id: &str, parent: Value, message: Value| {
        serde_json::json!({"type": "message", "id": id, "parentId": parent,
            "timestamp": "2026-11-10T10:00:01.000Z", "message": message})
    };
    let prompt = |text: &str| serde_json::json!({"role": "user", "content": [{"type": "text", "text": text}]});
    let cut = |text: &str| {
        serde_json::json!({"role": "assistant", "content": [{"type": "text", "text": text}],
            "api": "anthropic-messages", "provider": "anthropic", "model": "claude-opus-5-5",
            "stopReason": "aborted"})
    };
    let rows = [
        serde_json::json!({"type": "session", "version": 3, "id": id,
            "timestamp": "2026-11-10T10:00:00.000Z", "cwd": scratch.to_str().unwrap()}),
        message("u1", Value::Null, prompt("PROMPT-1")),
        message("a1", "u1".into(), cut("PARTIAL-1")),
        message("u2", "a1".into(), prompt("PROMPT-2")),
        message("a2", "u2".into(), cut("PARTIAL-2")),
    ];
    let file = scratch.join("all-interrupted.jsonl");
    let text: String = rows.iter().map(|row| format!("{row}\n")).collect();
    std::fs::write(&file, text).unwrap();
    (file, id)
}

fn hop_all_interrupted(tag: &str, extra: &[&str]) -> (Value, String) {
    let scratch = support::scratch(HarnessId::ClaudeCode, tag);
    let (source, id) = all_interrupted_pi_source(&scratch);
    let mut args = vec![
        "hop",
        "pi",
        id,
        "claude_code",
        "--from-file",
        source.to_str().unwrap(),
        "--dest-version",
        "2.1.312",
    ];
    args.extend_from_slice(extra);
    let (ok, stdout, stderr) = cli(&scratch, &args);
    assert!(ok, "{stderr}");
    let printed: Value = serde_json::from_str(stdout.lines().last().unwrap()).unwrap();
    let written = std::fs::read_to_string(printed["location"].as_str().unwrap()).unwrap();
    (printed, written)
}

/// A conversation with no finished turn at all is exported whole: nothing asks for a completed
/// turn, and what the model had written when it was interrupted travels.
#[test]
fn a_session_of_only_interrupted_turns_is_exported_whole() {
    let (printed, written) = hop_all_interrupted("cli-interrupted-keep", &[]);
    for text in ["PROMPT-1", "PARTIAL-1", "PROMPT-2", "PARTIAL-2"] {
        assert!(written.contains(text), "{text} did not travel");
    }
    assert_eq!(printed["manifest"]["options"]["interrupted"], "keep");
    assert_eq!(
        printed["manifest"]["counts"]["dropped_interrupted_steps"],
        0
    );
}

/// `--interrupted drop`, end to end: the prompts are written, the cut-off replies are not, and
/// the manifest says what was left out.
#[test]
fn interrupted_drop_writes_the_prompts_without_the_cut_off_replies() {
    let (printed, written) =
        hop_all_interrupted("cli-interrupted-drop", &["--interrupted", "drop"]);
    for text in ["PROMPT-1", "PROMPT-2"] {
        assert!(written.contains(text), "{text} did not travel");
    }
    assert!(!written.contains("PARTIAL"), "a cut-off reply travelled");
    let manifest = &printed["manifest"];
    assert_eq!(manifest["options"]["interrupted"], "drop");
    assert_eq!(manifest["counts"]["dropped_interrupted_steps"], 2);
    let losses = manifest["losses"].as_array().unwrap();
    assert!(
        losses
            .iter()
            .any(|loss| loss.as_str().unwrap().contains("interrupted turns")),
        "{losses:?}"
    );
}

/// The JSON rows `mukade list` printed.
fn list_rows(stdout: &str) -> Vec<Value> {
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON object per line"))
        .collect()
}

/// `list --children` lists the subagent sessions too, each naming its parent and how it came from
/// it; without the flag the rows are the roots, as before, with no `parent` or `kind` key.
#[test]
fn list_children_names_each_childs_parent_and_kind() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-list-children");
    support::stage_claude_subagents(&scratch);
    let parent = support::CLAUDE_PARENT;

    let (ok, stdout, stderr) = cli(&scratch, &["list", "claude_code"]);
    assert!(ok, "{stderr}");
    let roots = list_rows(&stdout);
    assert_eq!(roots.len(), 1);
    let keys: Vec<&String> = roots[0].as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "id",
            "title",
            "cwd",
            "timestamp",
            "location",
            "archived",
            "unreadable",
            "live"
        ],
        "a root without a parent prints the keys it always printed"
    );

    let (ok, stdout, stderr) = cli(&scratch, &["list", "claude_code", "--children"]);
    assert!(ok, "{stderr}");
    let all = list_rows(&stdout);
    assert_eq!(all.len(), 6, "{stdout}");
    let row = |id: &str| all.iter().find(|r| r["id"] == id).unwrap().clone();
    assert!(row(parent).get("parent").is_none());
    let fg = row(&format!("{parent}.a1111111111111111"));
    assert_eq!(fg["parent"], parent);
    assert_eq!(fg["kind"], "spawn");
    assert_eq!(fg["title"], "Read module A");
    let deep = row(&format!("{parent}.a4444444444444444"));
    assert_eq!(deep["parent"], format!("{parent}.a2222222222222222"));
    // A subagent whose meta.json has no transcript is a row too, unreadable, with the reason.
    let never = row(&format!("{parent}.a3333333333333333"));
    assert_eq!(never["parent"], parent);
    assert_eq!(never["kind"], "spawn");
    assert_eq!(
        never["unreadable"],
        "its transcript is not on disk: only agent-a3333333333333333.meta.json is"
    );
}

/// A root that is a fork (a Pi `parentSession`) names its parent and `kind: fork` without the
/// flag: the only change to `list` without `--children`.
#[test]
fn list_names_a_forks_parent() {
    let scratch = support::scratch(HarnessId::Pi, "cli-list-fork");
    stage_fixture(HarnessId::Pi, &scratch);
    let fork = scratch.join("home/sessions/--pi-project--/2026-10-30T14-00-00-000Z_fork.jsonl");
    std::fs::write(
        fork,
        "{\"type\":\"session\",\"version\":3,\"id\":\"fork\",\"parentSession\":\"parent\",\"cwd\":\"C:/work\"}\n",
    )
    .unwrap();

    let (ok, stdout, stderr) = cli(&scratch, &["list", "pi"]);

    assert!(ok, "{stderr}");
    let rows = list_rows(&stdout);
    let fork = rows.iter().find(|r| r["id"] == "fork").unwrap();
    assert_eq!(fork["parent"], "parent");
    assert_eq!(fork["kind"], "fork");
    let root = rows.iter().find(|r| r["id"] != "fork").unwrap();
    assert!(
        root.get("parent").is_none() && root.get("kind").is_none(),
        "{root}"
    );
}

/// An OpenCode fork (`fork_session_id` with its `fork_boundary`) is a root that names its source;
/// a child (`parent_id`) is listed with `--children`.
#[test]
fn list_names_an_opencode_forks_source_and_a_childs_spawner() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-list-oc-lineage");
    let db_path = scratch.join("home/opencode.db");
    let db = rusqlite::Connection::open(&db_path).unwrap();
    db.execute_batch(
        "CREATE TABLE session_v2 (
             id TEXT PRIMARY KEY, title TEXT, directory TEXT, time_updated INTEGER,
             time_archived INTEGER, parent_id TEXT, fork_session_id TEXT, fork_boundary TEXT
         );
         INSERT INTO session_v2 VALUES ('root', 'Root', 'D:/work', 1, NULL, NULL, NULL, NULL);
         INSERT INTO session_v2 VALUES ('child', 'Child', 'D:/work', 2, NULL, 'root', NULL, NULL);
         INSERT INTO session_v2 VALUES ('fork', 'Fork', 'D:/work', 3, NULL, NULL, 'root',
             '{\"type\":\"through\",\"messageID\":\"msg_1\"}');",
    )
    .unwrap();
    drop(db);

    let (ok, stdout, stderr) = cli(&scratch, &["list", "opencode"]);
    assert!(ok, "{stderr}");
    let rows = list_rows(&stdout);
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["fork", "root"]);
    assert_eq!(rows[0]["parent"], "root");
    assert_eq!(rows[0]["kind"], "fork");

    let (ok, stdout, stderr) = cli(&scratch, &["list", "opencode", "--children"]);
    assert!(ok, "{stderr}");
    let rows = list_rows(&stdout);
    let child = rows.iter().find(|r| r["id"] == "child").unwrap();
    assert_eq!(child["parent"], "root");
    assert_eq!(child["kind"], "spawn");
}

#[test]
fn children_is_a_list_dump_hop_and_write_option() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-children-only-list");
    let (code, _, stderr) = cli_code(&scratch, &["harnesses", "--children"]);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(
        stderr.contains("--children is supported only by list, dump, hop and write"),
        "{stderr}"
    );
}

/// `dump` with a summary from OpenCode names the fork the summarizing run could not delete, so
/// the user can remove it; the document is still written and holds the command too.
#[test]
fn dump_names_the_fork_a_summary_left_in_the_source_store() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-dump-summary-leftover");
    // Native separators: `type` in the Windows launcher finds no file named with `/`.
    let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("opencode");
    let rows = fixtures.join("source").join("rows.json");
    let id = "ses_e82023514ffe02y4T8OoUu99VZ";
    let database = scratch.join("opencode.db");
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute_batch(&format!(
            "CREATE TABLE session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, title TEXT,
                 directory TEXT, time_updated INTEGER, time_archived INTEGER);
             INSERT INTO session_v2 VALUES ('{id}', NULL, 'Source', 'D:/work', 2000, NULL);"
        ))
        .unwrap();
    // `session export` prints the session, `session delete` fails, a run prints a summary.
    let events = fixtures.join("summary-run.jsonl");
    let opencode = support::launcher(
        &scratch.join("bin"),
        "opencode",
        &format!(
            "if \"%2\"==\"export\" (type \"{}\"\r\nexit /b 0)\r\nif \"%1\"==\"session\" exit /b 1\r\ntype \"{}\"\r\nexit /b 0",
            rows.display(),
            events.display()
        ),
        &format!(
            "if [ \"$2\" = export ]; then cat \"{}\"; exit 0; fi\nif [ \"$1\" = session ]; then exit 1; fi\ncat \"{}\"\nexit 0",
            rows.display(),
            events.display()
        ),
    );
    let output = scratch.join("doc.json");
    let (code, _, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &[
            "dump",
            "opencode",
            id,
            "--root",
            database.to_str().unwrap(),
            "--compaction",
            "summary",
            "--output",
            output.to_str().unwrap(),
        ],
        &[("MUKADE_OPENCODE_EXE", opencode.to_str().unwrap())],
    );
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stderr.contains("the summarizing run left a fork in the source store: run ")
            && stderr.contains("session delete ses_e7be56c69ffer6BEbBHfEuQ7mG --standalone"),
        "{stderr}"
    );
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&output).unwrap()).unwrap();
    assert!(
        doc.to_string().contains("session delete"),
        "the document names it too"
    );
}

// --- the reads of a session of any size (docs/adr/ADR-0004) -------------------------------------

const SOURCES: [(HarnessId, &str); 3] = [
    (
        HarnessId::ClaudeCode,
        "c45db7bc-542c-4201-89de-b590c6fdb797",
    ),
    (HarnessId::Codex, "01a17e07-93f7-7a73-85c7-9f0205836600"),
    (HarnessId::Pi, "01a17e17-9f07-743d-8072-8b3b13d65ab5"),
];

#[test]
fn overview_prints_the_row_list_prints_for_that_session() {
    for (harness, id) in SOURCES {
        let scratch = support::scratch(harness, "cli-overview");
        let _ = stage_fixture(harness, &scratch);
        let (ok, listed, stderr) = cli(&scratch, &["list", harness.as_str()]);
        assert!(ok, "{harness}: {stderr}");
        let row: Value = listed
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|row| row["id"] == id)
            .expect("the listing has the session");
        let (ok, stdout, stderr) = cli(&scratch, &["overview", harness.as_str(), id]);
        assert!(ok, "{harness}: {stderr}");
        let printed: Value = serde_json::from_str(stdout.trim()).expect("one JSON row");
        assert_eq!(printed, row, "{harness}");
    }
}

#[test]
fn overview_refuses_a_missing_session_a_prefix_and_extra_arguments() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-overview-refuse");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    for args in [
        ["overview", "claude_code", "no-such-session"],
        ["overview", "claude_code", "c45db7bc"],
    ] {
        let (code, _, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(2), "{args:?}: {stderr}");
        assert!(
            stderr.contains("no Claude Code session") || stderr.contains("claude_code session"),
            "{stderr}"
        );
    }
    let (code, _, stderr) = cli_code(&scratch, &["overview", "claude_code"]);
    assert_ne!(code, Some(0));
    assert!(stderr.contains("overview needs a session id"), "{stderr}");
}

#[test]
fn resume_opens_the_exact_thread_in_this_terminal_and_returns_its_status() {
    let scratch = support::scratch(HarnessId::Codex, "cli-resume");
    let id = support::source_id(HarnessId::Codex);
    let project = scratch.join("my project");
    let home = scratch.join("isolated/.codex");
    let sessions = home.join("sessions/2026/10/27");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&sessions).unwrap();
    let header = serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":project}});
    std::fs::write(
        sessions.join(format!("rollout-2026-10-27T16-43-08-{id}.jsonl")),
        format!("{header}\n"),
    )
    .unwrap();
    let exe = support::launcher(
        &scratch.join("bin"),
        "fake-codex",
        "echo %~1 %~2\r\necho %CD%\r\necho %CODEX_HOME%\r\nset /p answer=\r\necho %answer%\r\nexit /b 17",
        "echo \"$@\"; pwd; echo \"$CODEX_HOME\"; read -r answer; echo \"$answer\"; exit 17",
    );
    let (code, stdout, stderr) = support::cli_input(
        &scratch,
        &["resume", "codex", id],
        Some(b"hello\n"),
        &[
            ("CODEX_HOME", ""),
            ("MUKADE_CODEX_EXE", exe.to_str().unwrap()),
        ],
    );
    assert_eq!(code, Some(17), "{stderr}");
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some(format!("resume {id}").as_str()));
    assert_eq!(Path::new(lines.next().unwrap()), project);
    assert_eq!(Path::new(lines.next().unwrap()), home);
    assert_eq!(lines.collect::<Vec<_>>(), ["hello"]);
}

#[test]
fn resume_infers_pi_and_keeps_its_session_file_and_profile_after_changing_directory() {
    let scratch = support::scratch(HarnessId::Pi, "cli-resume-pi");
    let project = scratch.join("project");
    let profile = scratch.join("other profile");
    let sessions = profile.join("sessions/--project--");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&sessions).unwrap();
    let (source, id) = all_interrupted_pi_source(&project);
    let file = sessions.join(format!("2026-11-10T10-00-00-000Z_{id}.jsonl"));
    std::fs::copy(source, &file).unwrap();
    let exe = support::launcher(
        &scratch.join("bin"),
        "fake-pi",
        "echo %~1\r\necho %~2\r\necho %PI_CODING_AGENT_DIR%\r\necho %CD%",
        "printf '%s\\n' \"$@\" \"$PI_CODING_AGENT_DIR\"; pwd",
    );
    let relative = exe.strip_prefix(&scratch).unwrap().to_str().unwrap();
    let (code, stdout, stderr) = cli_code(
        &scratch,
        &[
            "resume",
            id,
            "--root",
            "other profile",
            "--pi-exe",
            relative,
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some("--session"));
    assert_eq!(Path::new(lines.next().unwrap()), file);
    assert_eq!(Path::new(lines.next().unwrap()), profile);
    assert_eq!(Path::new(lines.next().unwrap()), project);
    assert_eq!(lines.next(), None);
}

#[test]
fn resume_without_a_folder_starts_only_the_selected_opencode() {
    let scratch = support::scratch(HarnessId::OpenCode, "cli-resume-opencode");
    let database = scratch.join("home/opencode.db");
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute_batch(
            "CREATE TABLE session_v2 (id TEXT PRIMARY KEY, parent_id TEXT, title TEXT,
                 directory TEXT, time_updated INTEGER, time_archived INTEGER);
             INSERT INTO session_v2 VALUES ('ses_open', NULL, 'Open', NULL, 2000, NULL);",
        )
        .unwrap();
    let other = support::launcher(
        &scratch,
        "other",
        "echo started>unexpected",
        "touch unexpected",
    );
    let chosen = support::launcher(
        &scratch,
        "chosen",
        "echo %~1 %~2 %~3 %~4\r\necho %CD%",
        "echo \"$@\"; pwd",
    );
    let (code, stdout, stderr) = support::cli_in(
        &scratch,
        &scratch,
        &[
            "resume",
            "opencode",
            "ses_open",
            "--opencode-exe",
            chosen.to_str().unwrap(),
        ],
        &[("MUKADE_OPENCODE_EXE", other.to_str().unwrap())],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let mut lines = stdout.lines();
    assert_eq!(lines.next(), Some("mini --standalone --session ses_open"));
    assert_eq!(Path::new(lines.next().unwrap()), scratch);
    assert!(!scratch.join("unexpected").exists());
}

#[test]
fn resume_never_starts_a_different_session_or_a_refused_alternative() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-resume-refuse");
    support::stage_claude_subagents(&scratch);
    let parent = support::CLAUDE_PARENT;
    let child = format!("{parent}.a1111111111111111");
    let missing = format!("{parent}.a3333333333333333");
    let exe = support::launcher(&scratch, "unexpected", "echo started", "echo started");
    for (id, reason) in [
        (child.as_str(), "subagent"),
        (missing.as_str(), "its transcript is not on disk"),
        (&parent[..8], "no claude_code session"),
    ] {
        let (code, stdout, stderr) = cli_code(
            &scratch,
            &[
                "resume",
                "claude_code",
                id,
                "--claude-exe",
                exe.to_str().unwrap(),
            ],
        );
        assert_eq!(code, Some(2), "{stderr}");
        assert!(stdout.is_empty(), "{stdout}");
        assert!(stderr.contains(reason), "{stderr}");
    }
}

#[test]
fn dump_clip_prints_the_document_with_what_was_cut() {
    for (harness, id) in SOURCES {
        let scratch = support::scratch(harness, "cli-clip");
        let _ = stage_fixture(harness, &scratch);
        let (ok, whole, stderr) = cli(&scratch, &["dump", harness.as_str(), id]);
        assert!(ok, "{stderr}");
        let whole: Value = serde_json::from_str(&whole).unwrap();
        let (ok, clipped, stderr) =
            cli(&scratch, &["dump", harness.as_str(), id, "--clip", "1024"]);
        assert!(ok, "{harness}: {stderr}");
        let clipped: Value = serde_json::from_str(&clipped).expect("one JSON document");
        assert_eq!(clipped["clipped"]["max_string_bytes"], 1024, "{harness}");
        assert_eq!(clipped["clipped"]["streamed"], false, "{harness}");
        assert_eq!(
            clipped["messages"].as_array().unwrap().len(),
            whole["messages"].as_array().unwrap().len()
        );
        // Without its `clipped` key a document with nothing cut is the plain document.
        if clipped["clipped"]["strings"] == 0 {
            let mut same = clipped.clone();
            same.as_object_mut().unwrap().remove("clipped");
            assert_eq!(same, whole, "{harness}");
        }
    }
}

#[test]
fn a_clipped_document_is_not_written_to_a_harness() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-clip-write");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let (ok, doc, stderr) = cli(
        &scratch,
        &["dump", "claude_code", "c45db7bc", "--clip", "1024"],
    );
    assert!(ok, "{stderr}");
    let file = scratch.join("clipped.json");
    std::fs::write(&file, doc).unwrap();
    let path = file.to_str().unwrap();
    let (code, stdout, stderr) = cli_code(&scratch, &["write", "pi", path]);
    // A refusal before anything is written: `unsupported:`, exit 2, naming the file.
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.starts_with(&format!("unsupported: {path}: this is a clipped document")),
        "{stderr}"
    );
    assert!(stdout.trim().is_empty(), "{stdout}");
    assert!(
        !scratch.join("home").join("sessions").exists(),
        "nothing written"
    );
}

/// Each harness, the variable that names its store, and its name in the refusal.
const STORE_VARIABLES: [(&str, &str, &str); 9] = [
    ("claude_code", "CLAUDE_CONFIG_DIR", "Claude Code"),
    ("codex", "CODEX_HOME", "Codex"),
    ("opencode", "OPENCODE_DB", "OpenCode"),
    ("pi", "PI_CODING_AGENT_DIR", "Pi"),
    ("hermes", "HERMES_HOME", "Hermes"),
    ("deepseek_harness", "DSH_HOME", "DeepSeek Harness"),
    ("antigravity", "MUKADE_AGY_HOME", "Antigravity CLI"),
    ("antigravity_ide", "MUKADE_AGY_IDE_HOME", "Antigravity IDE"),
    (
        "vscode_copilot",
        "MUKADE_VSCODE_COPILOT_HOME",
        "VS Code Copilot",
    ),
];

/// [`cli_code`] with the variable `unset` removed from the environment.
fn cli_without(scratch: &Path, unset: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let output = support::cli_command(scratch, scratch, args, &[])
        .env_remove(unset)
        .output()
        .expect("the binary must run");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A store that is not named is one refusal, whatever reads it: `list` says it as `overview`,
/// `dump` and a hop's source do (`not found:`, exit 2), and only a listing says "to list".
#[test]
fn a_store_that_is_not_named_is_refused_alike_by_every_reading_command() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-no-store");
    for (harness, variable, label) in STORE_VARIABLES {
        let (code, stdout, stderr) = cli_without(&scratch, variable, &["list", harness]);
        assert_eq!(code, Some(2), "list {harness}: {stderr}");
        // `list` assumes no default store; it names the one `mukade harnesses` reads, if any.
        let refused = format!("not found: {variable} is not set: no {label} store to list");
        let said = stderr.trim();
        let default = said
            .strip_prefix(&format!(
                "{refused} (the default store, which `mukade harnesses` reads, is "
            ))
            .and_then(|rest| {
                rest.strip_suffix(&format!(": set {variable} to it, or pass --root)"))
            });
        assert!(
            said == refused || default.is_some(),
            "list {harness}: {said}"
        );
        if harness == "pi" {
            assert_eq!(
                default.map(Path::new),
                Some(scratch.join("isolated").join(".pi").join("agent").as_path()),
                "{said}"
            );
        }
        assert!(stdout.is_empty(), "list {harness}: {stdout}");

        let read = format!("not found: {variable} is not set: no {label} store to read");
        let (code, _, stderr) = cli_without(&scratch, variable, &["overview", harness, "abc"]);
        assert_eq!(code, Some(2), "overview {harness}: {stderr}");
        assert_eq!(stderr.trim(), read, "overview {harness}");
        // With OPENCODE_DB unset, a session is read in the store OpenCode's configuration names.
        if harness == "opencode" {
            continue;
        }
        for args in [
            vec!["dump", harness, "abc"],
            vec!["dump", harness, "abc", "--clip", "1024"],
            vec!["dump", harness, "abc", "--stream"],
            vec!["hop", harness, "abc", "pi", "--dest-version", "1.2.0"],
        ] {
            let (code, _, stderr) = cli_without(&scratch, variable, &args);
            assert_eq!(code, Some(2), "{args:?}: {stderr}");
            assert_eq!(stderr.trim(), read, "{args:?}");
        }
    }
}

/// A store that does not exist holds no session: `list` lists nothing and succeeds, whatever the
/// harness, the database ones (OpenCode, Hermes) as the folder ones, and makes nothing there.
#[test]
fn list_of_a_store_that_does_not_exist_lists_nothing_for_every_harness() {
    let scratch = support::scratch(HarnessId::Hermes, "cli-list-missing-store");
    let missing = scratch.join("home").join("missing");
    for (harness, variable, _) in STORE_VARIABLES {
        // OpenCode's variable names its database file; the others name a folder.
        let store = if harness == "opencode" {
            missing.join("opencode.db")
        } else {
            missing.clone()
        };
        for args in [vec!["list", harness], vec!["list", harness, "--children"]] {
            let (code, stdout, stderr) = support::cli_in(
                &scratch,
                &scratch,
                &args,
                &[(variable, store.to_str().unwrap())],
            );
            assert_eq!(code, Some(0), "{args:?}: {stderr}");
            assert!(stdout.is_empty(), "{args:?}: {stdout}");
        }
        let (code, stdout, stderr) = support::cli_code(
            &scratch,
            &["list", harness, "--root", store.to_str().unwrap()],
        );
        assert_eq!(code, Some(0), "list {harness} --root: {stderr}");
        assert!(stdout.is_empty(), "list {harness} --root: {stdout}");
        assert!(
            !missing.exists(),
            "list {harness} made {}",
            missing.display()
        );
    }
}

/// A destination whose store is not named is refused before anything is written, as a source's
/// is: `not found:`, exit 2, for every destination that needs its variable.
#[test]
fn a_destination_whose_store_is_not_named_is_refused_with_nothing_written() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::Pi, "cli-no-dest-store");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let path = file.to_str().unwrap();
    let cwd = scratch.to_str().unwrap();
    for (dest, variable, what) in [
        (
            "claude_code",
            "CLAUDE_CONFIG_DIR",
            "the Claude Code session",
        ),
        ("codex", "CODEX_HOME", "the Codex rollout"),
        ("pi", "PI_CODING_AGENT_DIR", "the Pi session"),
        ("hermes", "HERMES_HOME", "the Hermes session"),
        (
            "deepseek_harness",
            "DSH_HOME",
            "the DeepSeek Harness session",
        ),
        (
            "antigravity",
            "MUKADE_AGY_HOME",
            "the Antigravity conversation",
        ),
    ] {
        let (code, stdout, stderr) = cli_without(
            &scratch,
            variable,
            &["write", dest, path, "--cwd", cwd, "--dest-version", "1.0.0"],
        );
        assert_eq!(code, Some(2), "{dest}: {stderr}");
        assert_eq!(
            stderr.trim(),
            format!("not found: {variable} is not set: nowhere to write {what}"),
            "{dest}"
        );
        assert!(stdout.trim().is_empty(), "{dest}: {stdout}");
    }
    assert_eq!(
        support::files_under(&scratch.join("home")),
        Vec::<PathBuf>::new(),
        "nothing written"
    );
}

/// An OpenCode or Hermes destination whose executable cannot be started at all wrote nothing: the
/// write failed (exit 4) and names the executable; its outcome is not unknown (exit 5).
#[test]
fn an_import_whose_executable_cannot_be_started_failed_with_nothing_written() {
    let (_, doc) = dump(HarnessId::ClaudeCode, "c45db7bc");
    let scratch = support::scratch(HarnessId::OpenCode, "cli-import-not-started");
    let file = scratch.join("document.json");
    std::fs::write(&file, serde_json::to_string(&doc).unwrap()).unwrap();
    let missing = scratch.join("bin").join(if cfg!(windows) {
        "missing.exe"
    } else {
        "missing"
    });
    let exe = missing.to_str().unwrap();
    let path = file.to_str().unwrap();
    for (dest, flags, name) in [
        (
            "opencode",
            vec![
                "--opencode-exe",
                exe,
                "--dest-version",
                "2.1.4",
                "--project-id",
                "global",
                "--model-provider",
                "h27",
                "--model",
                "m1",
            ],
            "OpenCode",
        ),
        ("hermes", vec!["--hermes-exe", exe], "Hermes"),
    ] {
        let mut args = vec!["write", dest, path];
        args.extend(flags);
        let (code, stdout, stderr) = cli_code(&scratch, &args);
        assert_eq!(code, Some(4), "{dest}: {stderr}");
        assert!(
            stderr.starts_with(&format!(
                "write failed: the {name} executable {exe} could not be started: "
            )),
            "{dest}: {stderr}"
        );
        assert!(!stderr.contains("outcome unknown"), "{dest}: {stderr}");
        assert!(stdout.trim().is_empty(), "{dest}: {stdout}");
    }
    assert!(!scratch.join("home").join("opencode.db").exists());
    assert!(!scratch.join("home").join("hermes").exists());
}

#[test]
fn dump_stream_prints_every_entry_in_full_then_the_meta() {
    for (harness, id) in SOURCES {
        let scratch = support::scratch(harness, "cli-stream");
        let roots = stage_fixture(harness, &scratch);
        let full = for_harness(harness)
            .unwrap()
            .read(&roots, &support::roots(&scratch))
            .unwrap();
        let (ok, stdout, stderr) = cli(&scratch, &["dump", harness.as_str(), id, "--stream"]);
        assert!(ok, "{harness}: {stderr}");
        let lines: Vec<Value> = stdout
            .lines()
            .map(|line| serde_json::from_str(line).expect("one JSON value per line"))
            .collect();
        let (meta, entries) = lines.split_last().expect("a meta line");
        assert_eq!(
            meta["meta"],
            serde_json::to_value(&full.meta).unwrap(),
            "{harness}"
        );
        assert_eq!(entries.len(), full.entries.len(), "{harness}");
        for (line, entry) in entries.iter().zip(&full.entries) {
            assert_eq!(line, &serde_json::to_value(entry).unwrap(), "{harness}");
        }
        // The same to a file.
        let out = scratch.join("stream.jsonl");
        let (ok, stdout, stderr) = cli(
            &scratch,
            &[
                "dump",
                harness.as_str(),
                id,
                "--stream",
                "--output",
                out.to_str().unwrap(),
            ],
        );
        assert!(ok && stdout.is_empty(), "{harness}: {stderr}");
        assert_eq!(
            std::fs::read_to_string(&out).unwrap().lines().count(),
            entries.len() + 1
        );
    }
}

#[test]
fn clip_and_stream_are_refused_where_they_make_no_sense() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-clip-refuse");
    let _ = stage_fixture(HarnessId::ClaudeCode, &scratch);
    let cases: [(&[&str], &str); 7] = [
        (
            &["dump", "claude_code", "c45db7bc", "--clip", "abc"],
            "--clip takes a number of bytes",
        ),
        (
            &["dump", "claude_code", "c45db7bc", "--clip", "0"],
            "--clip takes a number of bytes",
        ),
        (
            &[
                "dump",
                "claude_code",
                "c45db7bc",
                "--clip",
                "2048",
                "--stream",
            ],
            "cannot go together",
        ),
        (
            &["list", "claude_code", "--clip", "2048"],
            "supported only by dump",
        ),
        (
            &[
                "dump",
                "claude_code",
                "c45db7bc",
                "--stream",
                "--all-branches",
            ],
            "cannot go with",
        ),
        (
            &[
                "dump",
                "claude_code",
                "c45db7bc",
                "--clip",
                "2048",
                "--compaction",
                "none",
            ],
            "cannot go with",
        ),
        (
            &["dump", "claude_code", "--from-file", "x.jsonl", "--stream"],
            "cannot go with",
        ),
    ];
    for (args, expected) in cases {
        let (code, stdout, stderr) = cli_code(&scratch, args);
        assert_ne!(code, Some(0), "{args:?}");
        assert!(stdout.is_empty(), "{args:?}: {stdout}");
        assert!(stderr.contains(expected), "{args:?}: {stderr}");
    }
}

#[test]
fn the_help_names_the_new_commands_and_options() {
    let scratch = support::scratch(HarnessId::ClaudeCode, "cli-help-reads");
    let (ok, help, _) = cli(&scratch, &["--help"]);
    assert!(ok);
    for word in [
        "mukade overview <harness> <session-id>",
        "mukade resume <harness> <session-id>",
        "--clip <bytes>",
        "--stream",
    ] {
        assert!(help.contains(word), "the help lacks {word}");
    }
}
