//! Conformance tests for the Antigravity CLI reader (`agy`, conversation databases of schema 1).
//!
//! The source is pond's real agy 1.2.0 capture (`fixtures/antigravity`, Apache-2.0, see its
//! NOTICE): a conversation with tools and a failed step, a fork and its origin, a subagent and
//! its parent, and a headless run without a workspace. The store tests copy it into a scratch
//! home: nothing reads or writes the user's own `~/.gemini`.

use mukade::harnesses;
use mukade::model::{CanonicalTool, HarnessId, Kind, MetaKind, Session, StepEnd, ToolCall};
use mukade::reader::{Lookup, Reader, antigravity};
use mukade::roots::StoreRoots;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

mod support;

const TOOLS: &str = "3f72cf51-666b-4a7c-a08f-1ade2eaafa0f";
const ORIGIN: &str = "07439cf3-11de-46cd-ae53-730229b38bac";
const FORK: &str = "3abd71a7-c181-48a7-a473-16f564089f7a";
const PARENT: &str = "6479151c-9891-477a-b60d-df51a4e1dd07";
const CHILD: &str = "11b9a01c-2233-415d-b4be-a0204e8ab2ff";
const HEADLESS: &str = "109948f1-ce5f-4ece-bbe0-241cdb686b57";

const TOOLS_PROMPT: &str = "Do these in order, one tool call each: 1) run the shell command 'ls' in \
                            this directory, 2) view the file missing.txt (it does not exist; \
                            report the error), 3) run the shell command 'false', 4) view \
                            README.md. Then summarize in one line. Do not create any files.";

/// A scratch store holding the fixture conversations, and its roots.
fn store(tag: &str) -> (PathBuf, StoreRoots) {
    let scratch = support::scratch(HarnessId::Antigravity, tag);
    let store = support::stage_antigravity(&scratch);
    (store, support::roots(&scratch))
}

fn conversation(store: &Path, id: &str) -> PathBuf {
    store.join("conversations").join(format!("{id}.db"))
}

fn read(roots: &StoreRoots, id: &str) -> anyhow::Result<Session> {
    antigravity::Antigravity.read(id, roots)
}

fn kinds(session: &Session) -> Vec<&'static str> {
    session
        .entries
        .iter()
        .map(|e| support::kind_name(&e.kind))
        .collect()
}

/// Give each conversation file its own modification time, `id` order by age (the first oldest).
fn age(store: &Path, ids: &[&str]) {
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_789_000_000);
    for (n, id) in ids.iter().enumerate() {
        let file = std::fs::File::options()
            .write(true)
            .open(conversation(store, id))
            .expect("open a staged conversation");
        file.set_modified(base + Duration::from_secs(60 * n as u64))
            .expect("set its modification time");
    }
}

// ---------------------------------------------------------------------------------------------
// one conversation

#[test]
fn a_conversation_reads_as_its_prompts_and_answers() {
    let session = support::read_source(HarnessId::Antigravity);
    assert_eq!(session.meta.harness, HarnessId::Antigravity);
    assert_eq!(session.meta.harness_version, "schema 1");
    assert_eq!(session.meta.id, TOOLS);
    assert_eq!(
        session.meta.cwd.as_deref(),
        Some("/tmp/agy-fixture/project")
    );
    assert_eq!(
        session.meta.created.as_deref(),
        Some("2026-09-10T15:14:15.226Z")
    );
    assert_eq!(
        session.meta.updated.as_deref(),
        Some("2026-09-10T15:14:21.697Z"),
        "the last step's time"
    );
    assert_eq!(
        session
            .meta
            .models
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        ["gemini-3.8-flash"]
    );
    // The index names no title for it: the first prompt is the title.
    assert!(
        session
            .meta
            .title
            .as_deref()
            .is_some_and(|title| title.starts_with("Do these in order")),
        "{:?}",
        session.meta.title
    );
    assert!(session.meta.parent.is_none() && session.meta.parent_kind.is_none());
    assert!(session.meta.source_sha256.is_some());

    // The prompt, four calls each answered by its result, the closing answer.
    assert_eq!(
        kinds(&session),
        [
            "user", "step", "results", "step", "results", "step", "results", "step", "results",
            "step"
        ]
    );
    assert_eq!(support::user_texts(&session), [TOOLS_PROMPT]);
    let calls: Vec<(&str, &str, Option<&CanonicalTool>)> = session
        .entries
        .iter()
        .flat_map(|entry| match &entry.kind {
            Kind::Step { calls, .. } => calls.iter().collect::<Vec<&ToolCall>>(),
            _ => Vec::new(),
        })
        .map(|call| {
            (
                call.id.as_str(),
                call.source_name.as_str(),
                call.canonical.as_ref(),
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            ("call_1251420", "run_command", Some(&CanonicalTool::Bash)),
            ("call_1495064", "view_file", Some(&CanonicalTool::Read)),
            ("call_1658377", "run_command", Some(&CanonicalTool::Bash)),
            ("call_1894841", "view_file", Some(&CanonicalTool::Read)),
        ]
    );
    let Kind::Step {
        model,
        reasoning,
        text,
        calls,
        end,
    } = &session.entries[1].kind
    else {
        panic!("step 1 is a response");
    };
    assert_eq!(
        model.as_ref().map(|m| m.id.as_str()),
        Some("gemini-3.8-flash")
    );
    assert!(text.is_empty(), "{text:?}");
    assert_eq!(*end, StepEnd::ToolUse);
    assert!(
        reasoning[0]
            .text
            .starts_with("**Executing Ordered Commands Sequentially**"),
        "{reasoning:?}"
    );
    assert!(
        reasoning[0].opaque.is_none(),
        "Gemini's signature is dropped"
    );
    assert_eq!(
        calls[0].input,
        serde_json::json!({
            "CommandLine": "ls",
            "Cwd": "/tmp/agy-fixture/project",
            "WaitMsBeforeAsync": 5000,
            "toolAction": "Running ls",
            "toolSummary": "List directory contents",
        })
    );
    // Each result answers its call, by the call id in the step's metadata.
    let results: Vec<(String, String, bool)> = session
        .entries
        .iter()
        .flat_map(|entry| match &entry.kind {
            Kind::Results { results } => results.clone(),
            _ => Vec::new(),
        })
        .map(|r| (r.call_id, r.content.text(), r.is_error))
        .collect();
    assert_eq!(results.len(), 4);
    assert_eq!(
        results[0],
        (
            "call_1251420".to_string(),
            "\nThe command exited with code 0.\nOutput:\ncalc.py  README.md\r\n\n".to_string(),
            false
        )
    );
    // The failed view is an error result with agy's error text.
    assert_eq!(results[1].0, "call_1495064");
    assert!(results[1].2, "an error");
    assert!(
        results[1]
            .1
            .ends_with("open /tmp/agy-fixture/project/missing.txt: no such file or directory"),
        "{}",
        results[1].1
    );
    // A command that exits 1 ran: its result is not an error.
    assert_eq!(results[2].0, "call_1658377");
    assert!(
        results[2].1.contains("exited with code 1"),
        "{}",
        results[2].1
    );
    assert!(!results[2].2);
    assert!(
        results[3]
            .1
            .starts_with("File Path: `file:///tmp/agy-fixture/project/README.md`")
    );

    let Kind::Step {
        model,
        reasoning,
        text,
        end,
        ..
    } = &session.entries[9].kind
    else {
        panic!("the last step is an answer");
    };
    assert!(text[0].starts_with("Ran `ls` listing"), "{text:?}");
    assert_eq!(*end, StepEnd::Completed);
    assert_eq!(
        model.as_ref().map(|m| m.id.as_str()),
        Some("gemini-3.8-flash")
    );
    assert!(
        reasoning[0]
            .text
            .starts_with("**Finalizing problem analysis**")
    );

    // Token usage and the error's texts are in `raw`, as mukade decoded them.
    assert_eq!(
        session.entries[1].raw[0]["decoded"]["usage"],
        serde_json::json!({
            "input_tokens": 5491,
            "output_tokens": 518,
            "thinking_tokens": 461,
            "response_tokens": 57,
        })
    );
    assert_eq!(
        session.entries[9].raw[0]["decoded"]["usage"]["output_tokens"],
        664
    );
    let error = &session.entries[4].raw[0]["decoded"]["error"];
    assert!(
        error["short"]
            .as_str()
            .is_some_and(|e| e.contains("missing.txt")),
        "{error}"
    );
    assert!(
        error["full"]
            .as_str()
            .is_some_and(|e| e.contains("missing.txt")),
        "{error}"
    );
    assert!(session.entries[0].raw[0].get("decoded").is_none());

    // Every step keeps its row: the ids are the step indexes, the payload is there as hex.
    for (n, entry) in session.entries.iter().enumerate() {
        assert_eq!(entry.id, format!("step-{n}"));
        let raw = &entry.raw[0];
        assert_eq!(raw["idx"], n);
        assert_eq!(raw["step_format"], 0);
        assert!(
            raw["step_payload"]
                .as_str()
                .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        );
    }
    assert_eq!(session.entries[0].raw[0]["step_type"], 14);
    assert_eq!(session.entries[4].raw[0]["status"], 7, "the failed view");
}

/// The subagent reports to its parent through `send_message`; the parent's call that started it
/// is `invoke_subagent`, an agent call.
#[test]
fn a_subagent_and_its_parent_read_as_calls_and_results() {
    let (_, roots) = store("subagent-calls");
    let child = read(&roots, CHILD).expect("the subagent reads");
    assert_eq!(
        kinds(&child),
        ["user", "step", "results", "step", "results", "step"]
    );
    let Kind::Step { calls, text, .. } = &child.entries[3].kind else {
        panic!("step 3 is a response");
    };
    assert!(text.is_empty());
    assert_eq!(calls[0].source_name, "send_message");
    assert_eq!(
        calls[0].canonical,
        Some(CanonicalTool::Other("send_message".into()))
    );
    assert_eq!(calls[0].input["Recipient"], PARENT);
    let parent = read(&roots, PARENT).expect("the parent reads");
    // The prompt, the call, its result, the answer, the subagent's message (internal), the answer.
    assert_eq!(
        kinds(&parent),
        ["user", "step", "results", "step", "meta", "step"]
    );
    assert_eq!(
        parent.entries[4].kind,
        Kind::Meta {
            kind: MetaKind::Internal
        }
    );
    let Kind::Step { calls, .. } = &parent.entries[1].kind else {
        panic!("step 1 is a response");
    };
    assert_eq!(calls[0].canonical, Some(CanonicalTool::Agent));
    let Kind::Results { results } = &parent.entries[2].kind else {
        panic!("step 2 is a result");
    };
    assert!(
        results[0].content.text().contains(CHILD),
        "{:?}",
        results[0]
    );
}

#[test]
fn a_headless_run_has_no_folder_and_the_index_names_its_title() {
    let (store, _) = store("headless");
    let session = harnesses::get(HarnessId::Antigravity)
        .read_file(&conversation(&store, HEADLESS))
        .expect("the headless run reads");
    assert_eq!(session.meta.id, HEADLESS);
    assert_eq!(session.meta.cwd, None);
    assert_eq!(
        session.meta.title.as_deref(),
        Some("Pond Fixture Status Inquiry")
    );
    assert_eq!(kinds(&session), ["user", "step"]);
    assert_eq!(
        support::user_texts(&session),
        ["Reply with exactly: pond fixture headless turn"]
    );
}

#[test]
fn a_fork_reads_the_turns_it_copied_and_its_own() {
    let (store, roots) = store("fork");
    let fork = read(&roots, FORK).expect("the fork reads");
    let origin = read(&roots, ORIGIN).expect("the origin reads");
    assert_eq!(
        support::user_texts(&fork),
        [
            "Reply with exactly: first interactive turn",
            "Reply with exactly: turn after the rewind",
            "Reply with exactly: first turn inside the fork",
        ]
    );
    assert_eq!(support::user_texts(&origin).len(), 2);
    assert_eq!(
        fork.meta.source_path.as_deref(),
        Some(conversation(&store, FORK).to_string_lossy().as_ref())
    );
}

// ---------------------------------------------------------------------------------------------
// the store

#[test]
fn the_store_lists_every_conversation_newest_activity_first() {
    let (store, roots) = store("list");
    age(&store, &[HEADLESS, ORIGIN, FORK, PARENT, CHILD, TOOLS]);
    let listed = antigravity::Antigravity
        .list(&roots)
        .expect("the store lists");
    let ids: Vec<&str> = listed.iter().map(|info| info.id.as_str()).collect();
    assert_eq!(ids, [TOOLS, CHILD, PARENT, FORK, ORIGIN, HEADLESS]);
    for info in &listed {
        assert_eq!(info.unreadable, None, "{}", info.id);
        assert!(
            info.path.ends_with(&format!("{}.db", info.id)),
            "{}",
            info.path
        );
        assert!(info.updated.is_some(), "{}", info.id);
    }
    let headless = listed.iter().find(|info| info.id == HEADLESS).unwrap();
    assert_eq!(
        headless.title.as_deref(),
        Some("Pond Fixture Status Inquiry")
    );
    assert_eq!(headless.cwd, None);
    let tools = &listed[0];
    assert_eq!(tools.cwd.as_deref(), Some("/tmp/agy-fixture/project"));
    assert!(
        tools
            .title
            .as_deref()
            .is_some_and(|title| title.starts_with("Do these in order")),
        "{:?}",
        tools.title
    );
    assert_eq!(antigravity::Antigravity.list_all(&roots).unwrap().len(), 6);
    let stats = harnesses::get(HarnessId::Antigravity).store_stats(&roots);
    assert_eq!(stats.sessions.unwrap(), 6);
    assert!(matches!(stats.forks, Some(Ok(_))), "{:?}", stats.forks);
}

#[test]
fn a_legacy_conversation_is_listed_with_why_it_cannot_be_read() {
    let (store, roots) = store("legacy");
    let legacy = "0d2c1b00-0000-4000-8000-00000000000a";
    std::fs::write(
        store.join("conversations").join(format!("{legacy}.pb")),
        b"\x8f\x02encrypted",
    )
    .unwrap();
    // A `.pb` beside its database is agy's own leftover: the database is the conversation.
    std::fs::write(
        store.join("conversations").join(format!("{TOOLS}.pb")),
        b"\x8f\x02encrypted",
    )
    .unwrap();
    let listed = antigravity::Antigravity.list(&roots).unwrap();
    assert_eq!(listed.len(), 7);
    let row = listed.iter().find(|info| info.id == legacy).unwrap();
    assert!(
        row.unreadable
            .as_deref()
            .is_some_and(|why| why.contains("legacy") && why.contains("encrypted")),
        "{row:?}"
    );
    let tools = listed.iter().find(|info| info.id == TOOLS).unwrap();
    assert_eq!(tools.unreadable, None);
    let refused = read(&roots, legacy).unwrap_err().to_string();
    assert!(refused.contains("legacy"), "{refused}");
}

#[test]
fn a_conversation_is_read_by_its_id_or_the_only_one_it_starts() {
    let (_, roots) = store("ids");
    assert_eq!(read(&roots, "3f72").unwrap().meta.id, TOOLS);
    assert_eq!(read(&roots, TOOLS).unwrap().meta.id, TOOLS);
    // `1` starts the headless run and the subagent.
    let ambiguous = read(&roots, "1").unwrap_err();
    assert!(
        matches!(
            ambiguous.downcast_ref::<Lookup>(),
            Some(Lookup::Ambiguous(_))
        ),
        "{ambiguous:#}"
    );
    let missing = read(&roots, "ffff").unwrap_err();
    assert!(
        matches!(missing.downcast_ref::<Lookup>(), Some(Lookup::NotFound(_))),
        "{missing:#}"
    );
    let no_store = read(&StoreRoots::default(), TOOLS).unwrap_err();
    assert!(
        matches!(no_store.downcast_ref::<Lookup>(), Some(Lookup::NoStore(_))),
        "{no_store:#}"
    );
    assert!(
        no_store.to_string().contains("MUKADE_AGY_HOME"),
        "{no_store}"
    );
}

#[test]
fn a_store_agy_has_not_written_yet_lists_nothing() {
    let scratch = support::scratch(HarnessId::Antigravity, "empty");
    let roots = support::roots(&scratch);
    assert!(antigravity::Antigravity.list(&roots).unwrap().is_empty());
}

/// A database of another schema, without a table this reader needs, or with a step of another
/// format is refused with what was found, never misread.
#[test]
fn an_unknown_schema_is_refused_with_what_was_found() {
    let cases: [(&str, &str, &str); 3] = [
        ("schema", "PRAGMA user_version = 2;", "schema 2"),
        (
            "tables",
            "DROP TABLE battle_mode_infos;",
            "lacks the tables battle_mode_infos",
        ),
        (
            "format",
            "UPDATE steps SET step_format = 1 WHERE idx = 3;",
            "steps of format 1",
        ),
    ];
    for (tag, change, named) in cases {
        let (store, roots) = store(&format!("refused-{tag}"));
        let db = rusqlite::Connection::open(conversation(&store, TOOLS)).unwrap();
        db.execute_batch(change).unwrap();
        drop(db);
        let refused = format!("{:#}", read(&roots, TOOLS).unwrap_err());
        assert!(refused.contains(named), "{tag}: {refused}");
        // The listing still names it, with the same reason.
        let listed = antigravity::Antigravity.list(&roots).unwrap();
        let row = listed.iter().find(|info| info.id == TOOLS).unwrap();
        assert!(
            row.unreadable
                .as_deref()
                .is_some_and(|why| why.contains(named)),
            "{tag}: {row:?}"
        );
    }
}

/// A live conversation: agy holds it in WAL mode while it runs. The reader sees the steps in the
/// WAL, and leaves the database and its WAL as they were.
#[test]
fn a_live_conversation_is_read_with_its_latest_steps_and_left_alone() {
    let (store, roots) = store("live");
    // The headless run is the oldest file; its WAL makes it the newest activity.
    age(&store, &[HEADLESS, ORIGIN, FORK, PARENT, CHILD, TOOLS]);
    let path = conversation(&store, HEADLESS);
    let writer = rusqlite::Connection::open(&path).unwrap();
    let mode: String = writer
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    // One small insert stays below the automatic checkpoint (1000 pages).
    // A copy of the first prompt, appended as a new step: it is only in the WAL.
    writer
        .execute_batch(
            "INSERT INTO steps (idx, step_type, status, has_subtrajectory, metadata,
                 error_details, permissions, task_details, render_info, step_payload, step_format)
             SELECT 2, step_type, status, has_subtrajectory, metadata, error_details,
                 permissions, task_details, render_info, step_payload, step_format
             FROM steps WHERE idx = 0;",
        )
        .unwrap();
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    let wal = PathBuf::from(wal);
    assert!(
        std::fs::metadata(&wal).unwrap().len() > 0,
        "the step is in the WAL"
    );
    let before = std::fs::read(&path).unwrap();
    let wal_before = std::fs::read(&wal).unwrap();

    let session = read(&roots, HEADLESS).expect("a live conversation reads");
    assert_eq!(kinds(&session), ["user", "step", "user"]);
    let listed = antigravity::Antigravity.list(&roots).unwrap();
    assert_eq!(listed[0].id, HEADLESS, "the live conversation sorts first");

    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "the database is untouched"
    );
    assert_eq!(
        std::fs::read(&wal).unwrap(),
        wal_before,
        "the WAL is untouched"
    );
    drop(writer);
}

// ---------------------------------------------------------------------------------------------
// the command line

#[test]
fn the_cli_lists_and_dumps_an_antigravity_conversation() {
    let scratch = support::scratch(HarnessId::Antigravity, "cli");
    let prefix = support::stage_fixture(HarnessId::Antigravity, &scratch);
    let (ok, stdout, stderr) = support::cli(&scratch, &["list", "antigravity"]);
    assert!(ok, "{stderr}");
    let rows: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 6, "{stdout}");
    let tools = rows.iter().find(|row| row["id"] == TOOLS).expect("listed");
    assert_eq!(tools["cwd"], "/tmp/agy-fixture/project");
    assert!(tools["location"].as_str().unwrap().ends_with(".db"));

    let (ok, stdout, stderr) = support::cli(&scratch, &["dump", "antigravity", &prefix]);
    assert!(ok, "{stderr}");
    let doc: Value = serde_json::from_str(&stdout).expect("one document");
    assert_eq!(doc["meta"]["harness"], "antigravity");
    assert_eq!(doc["meta"]["id"], TOOLS);
    let messages = doc["messages"].as_array().expect("messages");
    assert!(
        messages
            .iter()
            .any(|m| m["role"] == "user" && m.to_string().contains("Do these in order")),
        "{doc:#}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m["role"] == "assistant" && m.to_string().contains("Ran `ls` listing")),
        "{doc:#}"
    );

    // `--root` names the store, and the harness is inferred from it.
    let root = scratch.join("home").join("agy");
    let (ok, stdout, stderr) = support::cli(&scratch, &["list", "--root", root.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    assert_eq!(stdout.lines().count(), 6, "{stdout}");
    let (ok, stdout, _) = support::cli(&scratch, &["detect", root.to_str().unwrap()]);
    assert!(ok);
    assert!(stdout.contains("antigravity"), "{stdout}");
}

#[test]
fn a_hop_into_antigravity_is_refused_before_anything_is_written() {
    let scratch = support::scratch(HarnessId::Antigravity, "cli-hop-into");
    let claude = support::stage_fixture(HarnessId::ClaudeCode, &scratch);
    let (code, stdout, stderr) =
        support::cli_code(&scratch, &["hop", "claude_code", &claude, "antigravity"]);
    assert_eq!(code, Some(2), "{stdout}{stderr}");
    assert!(stderr.contains("source only"), "{stderr}");
    assert!(
        !scratch.join("home").join("agy").exists(),
        "nothing written"
    );
}
