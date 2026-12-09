//! Conformance tests for the VS Code Copilot Chat reader (`vscode_copilot`, source-only).

mod support;

use mukade::model::{HarnessId, Kind, StepEnd};
use mukade::reader::{Reader, vscode_copilot};
use mukade::roots::StoreRoots;

#[test]
fn vscode_copilot_reads_jsonl_delta_log_with_tools_thinking_and_splice() {
    let session = support::read_source(HarnessId::VsCodeCopilot);
    assert_eq!(session.meta.harness, HarnessId::VsCodeCopilot);
    assert_eq!(session.meta.harness_version, "v3");
    assert_eq!(session.meta.id, "d94ed50d-af20-439a-ac2a-593b1d195439");
    assert_eq!(
        session.meta.title.as_deref(),
        Some("Check README and list files")
    );
    assert_eq!(
        session.meta.cwd.as_deref(),
        Some("C:\\work\\sample-project")
    );
    assert_eq!(session.meta.models.len(), 1);
    assert_eq!(session.meta.models[0].provider.as_deref(), Some("copilot"));
    assert_eq!(session.meta.models[0].id, "gpt-5");

    // Turn 1: user -> step (thinking + tool call + concatenated text) -> tool result.
    assert!(
        matches!(&session.entries[0].kind, Kind::User { text, .. } if text.contains("README.md"))
    );
    match &session.entries[1].kind {
        Kind::Step {
            text,
            reasoning,
            calls,
            end,
            ..
        } => {
            assert_eq!(
                text.as_slice(),
                ["I read README.md. It describes a small demo project."]
            );
            assert_eq!(reasoning.len(), 1);
            assert_eq!(reasoning[0].text, "First I will inspect the directory.");
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].id, "tc-1");
            assert_eq!(calls[0].source_name, "copilot_readFile");
            assert_eq!(*end, StepEnd::Completed);
        }
        other => panic!("expected step, got {other:?}"),
    }
    match &session.entries[2].kind {
        Kind::Results { results } => {
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].call_id, "tc-1");
            assert!(results[0].content.text().contains("Sample Project"));
        }
        other => panic!("expected tool results, got {other:?}"),
    }

    // Turn 2: spliced response (index 0 replaced "stale") + errorDetails -> StepEnd::Error.
    match &session.entries[4].kind {
        Kind::Step { text, end, .. } => {
            assert_eq!(
                text.as_slice(),
                ["Attempted the check before hitting a rate limit."]
            );
            assert_eq!(*end, StepEnd::Error);
        }
        other => panic!("expected error step, got {other:?}"),
    }
}

#[test]
fn vscode_copilot_lists_workspaces_and_empty_window_legacy_json() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "list");
    let _prefix = support::stage_fixture(HarnessId::VsCodeCopilot, &scratch);
    let roots = support::roots(&scratch);

    let listed = vscode_copilot::VsCodeCopilot.list(&roots).unwrap();
    assert_eq!(listed.len(), 2, "{listed:?}");
    let ws = listed
        .iter()
        .find(|s| s.id == "d94ed50d-af20-439a-ac2a-593b1d195439")
        .expect("workspace session listed");
    assert_eq!(ws.title.as_deref(), Some("Check README and list files"));
    assert_eq!(ws.cwd.as_deref(), Some("C:\\work\\sample-project"));
    assert!(ws.unreadable.is_none());

    let empty = listed
        .iter()
        .find(|s| s.id == "legacy-0000-4000-8000-000000000001")
        .expect("empty window legacy json listed");
    assert_eq!(empty.title.as_deref(), Some("Empty window legacy chat"));
    assert_eq!(empty.cwd, None);

    let legacy = vscode_copilot::VsCodeCopilot
        .read("legacy-0000", &roots)
        .unwrap();
    assert_eq!(legacy.meta.id, "legacy-0000-4000-8000-000000000001");
    assert_eq!(legacy.entries.len(), 2);
}

#[test]
fn vscode_copilot_cli_lists_dumps_hops_out_and_refuses_writes() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "cli");
    let prefix = support::stage_fixture(HarnessId::VsCodeCopilot, &scratch);

    let (code, stdout, stderr) = support::cli_code(&scratch, &["list", "vscode_copilot"]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stdout.contains(&prefix), "{stdout}");

    let (code, stdout, stderr) = support::cli_code(&scratch, &["dump", "vscode_copilot", &prefix]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("\"vscode_copilot\""), "{stdout}");

    let (code, stdout, stderr) = support::cli_code(
        &scratch,
        &[
            "hop",
            "vscode_copilot",
            &prefix,
            "claude_code",
            "--cwd",
            "/tmp/vscode-hop",
        ],
    );
    assert_eq!(code, Some(0), "{stdout}{stderr}");

    // Summary compaction from VS Code Copilot is refused cleanly.
    let (code, stdout, stderr) = support::cli_code(
        &scratch,
        &[
            "hop",
            "vscode_copilot",
            &prefix,
            "claude_code",
            "--cwd",
            "/tmp/vscode-hop",
            "--compaction",
            "summary",
        ],
    );
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stderr.contains("VS Code Copilot"), "{stderr}");
    assert!(stderr.contains("Keep the whole session"), "{stderr}");
    assert!(!stderr.contains("portable"), "{stderr}");
    let (code, stdout, stderr) = support::cli_code(
        &scratch,
        &[
            "dump",
            "vscode_copilot",
            &prefix,
            "--compaction",
            "portable",
        ],
    );
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stdout.is_empty(), "{stdout}");
    assert!(
        stderr.starts_with("unsupported: --compaction portable carries the source's own"),
        "{stderr}"
    );
    assert!(
        !stderr.contains("::"),
        "no name of the library's types: {stderr}"
    );

    // Hop into VS Code Copilot is refused cleanly (source-only, exit 2).
    let claude = support::stage_fixture(HarnessId::ClaudeCode, &scratch);
    let (code, stdout, stderr) =
        support::cli_code(&scratch, &["hop", "claude_code", &claude, "vscode_copilot"]);
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stderr.contains("source only"), "{stderr}");
}

/// The listing names a chat by the `sessionId` it records, and every lookup takes that id, even
/// when the chat's file is named otherwise (VS Code names it after that id; a copied or renamed file
/// need not be). The file's own name still finds it.
#[test]
fn a_chat_is_found_by_the_id_the_listing_shows_whatever_its_file_is_called() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "renamed");
    let store = support::stage_vscode_copilot(&scratch);
    let id = support::source_id(HarnessId::VsCodeCopilot);
    let chats = store
        .join("workspaceStorage")
        .join("ws1")
        .join("chatSessions");
    std::fs::rename(
        chats.join(format!("{id}.jsonl")),
        chats.join("renamed-chat.jsonl"),
    )
    .unwrap();
    let roots = support::roots(&scratch);

    let listed = vscode_copilot::VsCodeCopilot.list(&roots).unwrap();
    assert!(listed.iter().any(|s| s.id == id), "{listed:?}");
    for asked in [id, &id[..8], "renamed-chat"] {
        let session = vscode_copilot::VsCodeCopilot
            .read(asked, &roots)
            .unwrap_or_else(|error| panic!("{asked}: {error:#}"));
        assert_eq!(session.meta.id, id, "{asked}");
    }
    assert_eq!(
        vscode_copilot::VsCodeCopilot
            .overview(id, &roots)
            .unwrap()
            .id,
        id
    );
    for command in ["dump", "overview"] {
        let (code, stdout, stderr) = support::cli_code(&scratch, &[command, "vscode_copilot", id]);
        assert_eq!(code, Some(0), "{command}: {stdout}{stderr}");
        assert!(stdout.contains(id), "{command}: {stdout}");
    }
}

#[test]
fn a_reopened_chat_is_found_by_its_listed_id_and_duplicate_ids_are_refused() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "reopened");
    let store = support::stage_vscode_copilot(&scratch);
    let chats = store.join("workspaceStorage/ws1/chatSessions");
    let path = chats.join("renamed.jsonl");
    std::fs::write(
        &path,
        concat!(
            "{\"kind\":0,\"v\":{\"sessionId\":\"old\",\"requests\":[]}}\n",
            "{\"kind\":0,\"v\":{\"sessionId\":\"reopened\",\"customTitle\":\"Reopened\",\"requests\":[]}}\n"
        ),
    )
    .unwrap();
    let reader = vscode_copilot::VsCodeCopilot;
    let roots = support::roots(&scratch);
    assert_eq!(
        reader
            .overview("reopened", &roots)
            .unwrap()
            .title
            .as_deref(),
        Some("Reopened")
    );
    assert_eq!(reader.read("reopened", &roots).unwrap().meta.id, "reopened");

    std::fs::copy(&path, chats.join("reopened.jsonl")).unwrap();
    assert!(reader.overview("reopened", &roots).is_err());
    let error = reader.read("reopened", &roots).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("names 2 VS Code Copilot sessions"),
        "{error:#}"
    );
}

#[test]
fn a_changed_log_refreshes_its_indexed_session_id() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "changed-id");
    let store = support::stage_vscode_copilot(&scratch);
    let path = store.join("workspaceStorage/ws1/chatSessions/copied.jsonl");
    std::fs::write(
        &path,
        "{\"kind\":0,\"v\":{\"sessionId\":\"before\",\"requests\":[]}}\n",
    )
    .unwrap();
    let reader = vscode_copilot::VsCodeCopilot;
    let roots = support::roots(&scratch);
    assert_eq!(reader.read("before", &roots).unwrap().meta.id, "before");

    use std::io::Write;
    let mut log = std::fs::OpenOptions::new().append(true).open(path).unwrap();
    writeln!(
        log,
        "{{\"v\":{{\"sessionId\":\"after-reopen\"}},\"kind\":0}}"
    )
    .unwrap();
    drop(log);
    assert_eq!(
        reader.read("after-reopen", &roots).unwrap().meta.id,
        "after-reopen"
    );
    assert!(reader.read("before", &roots).is_err());
    assert_eq!(
        reader.overview("after-reopen", &roots).unwrap().id,
        "after-reopen"
    );
}

#[test]
fn a_replaced_log_cannot_reuse_a_cached_id_when_its_mtime_matches() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "replaced-id");
    let store = support::stage_vscode_copilot(&scratch);
    let path = store.join("workspaceStorage/ws1/chatSessions/copied.jsonl");
    let replacement = path.with_extension("tmp");
    let row = |id| format!("{{\"kind\":0,\"v\":{{\"sessionId\":\"{id}\",\"requests\":[]}}}}\n");
    std::fs::write(&path, row("old-id")).unwrap();
    let mtime = path.metadata().unwrap().modified().unwrap();
    let reader = vscode_copilot::VsCodeCopilot;
    let roots = support::roots(&scratch);
    assert!(
        reader
            .list(&roots)
            .unwrap()
            .iter()
            .any(|info| info.id == "old-id")
    );

    std::fs::write(&replacement, row("new-id")).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&replacement)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(mtime))
        .unwrap();
    std::fs::rename(replacement, &path).unwrap();
    assert_eq!(reader.read("new-id", &roots).unwrap().meta.id, "new-id");
    assert!(reader.read("old-id", &roots).is_err());
}

#[test]
fn listing_and_lookup_stop_at_the_same_incomplete_log_row() {
    let scratch = support::scratch(HarnessId::VsCodeCopilot, "partial-row");
    let store = support::stage_vscode_copilot(&scratch);
    let path = store.join("workspaceStorage/ws1/chatSessions/copied.jsonl");
    std::fs::write(path, concat!(
        "{\"kind\":0,\"v\":{\"sessionId\":\"valid-id\",\"requests\":[]}}\n",
        "{\"kind\":1,\"k\":[\"lastMessageDate\"],\"v\":}\n",
        "{\"kind\":0,\"v\":{\"sessionId\":\"ignored-id\",\"customTitle\":\"Never read\",\"requests\":[]}}\n",
    )).unwrap();
    let reader = vscode_copilot::VsCodeCopilot;
    let roots = support::roots(&scratch);
    assert_eq!(reader.overview("valid-id", &roots).unwrap().id, "valid-id");
    assert_eq!(reader.read("valid-id", &roots).unwrap().meta.id, "valid-id");
    assert!(reader.read("ignored-id", &roots).is_err());
}

#[test]
fn missing_store_root_is_refused_with_variable_name() {
    let err = vscode_copilot::VsCodeCopilot
        .list(&StoreRoots::default())
        .unwrap_err();
    assert!(
        err.to_string().contains("MUKADE_VSCODE_COPILOT_HOME"),
        "{err}"
    );
}
