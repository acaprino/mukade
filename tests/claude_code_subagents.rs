//! Claude Code subagent sessions (docs/superpowers/specs/2026-11-12-subagents-design.md, phase 1).
//!
//! A subagent's transcript is `projects/<p>/<parent-id>/subagents/agent-<agentId>.jsonl`, every
//! conversation row `isSidechain`, beside an `agent-<agentId>.meta.json` that names the call and
//! the agent type. The fixture (`fixtures/claude_code/subagents`, synthetic) holds a parent with a
//! foreground child, a background child that spawns one of its own, a teammate, a meta.json with
//! no transcript and a forked-skill record.

use mukade::model::{Kind, ParentKind, Session};
use mukade::reader::claude_code::{self, ClaudeCode};
use mukade::reader::{Lookup, Reader};
use support::CLAUDE_PARENT as PARENT;

mod support;

const FG: &str = "a1111111111111111";
const BG: &str = "a2222222222222222";
const DEEP: &str = "a4444444444444444";
const MATE: &str = "amate-6666666666666666";
/// A subagent whose meta.json has no transcript beside it.
const NEVER: &str = "a3333333333333333";

fn child(agent: &str) -> String {
    format!("{PARENT}.{agent}")
}

fn staged(tag: &str) -> mukade::roots::StoreRoots {
    let scratch = support::scratch(mukade::model::HarnessId::ClaudeCode, tag);
    support::stage_claude_subagents(&scratch)
}

fn spawn(call_id: Option<&str>, agent: &str) -> Option<ParentKind> {
    Some(ParentKind::Spawn {
        call_id: call_id.map(str::to_owned),
        agent: Some(agent.into()),
        inherits_context: false,
    })
}

/// One line per conversation entry: its kind and its first words.
fn script(session: &Session) -> Vec<String> {
    session
        .conversation()
        .map(|entry| match &entry.kind {
            Kind::User { text, .. } => format!("user: {text}"),
            Kind::Step { text, calls, .. } => {
                let calls: Vec<&str> = calls.iter().map(|c| c.source_name.as_str()).collect();
                format!("step: {} {calls:?}", text.join(" "))
            }
            Kind::Results { results } => format!("results: {}", results.len()),
            other => format!("{other:?}"),
        })
        .collect()
}

/// `list` is unchanged: the roots only. `list_all` adds every child, with its qualified id, the
/// title its meta.json gives, and how it came from its parent; one whose meta.json has no
/// transcript is listed unreadable, with the reason.
#[test]
fn list_all_lists_each_child_and_one_without_a_transcript_as_unreadable() {
    let roots = staged("sub-list");

    let roots_only = ClaudeCode.list(&roots).unwrap();
    let ids: Vec<&str> = roots_only.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, [PARENT]);
    assert_eq!(roots_only[0].parent, None);
    assert_eq!(roots_only[0].parent_kind, None);

    let all = ClaudeCode.list_all(&roots).unwrap();
    let ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            PARENT.to_string(),
            child(FG),
            child(BG),
            child(NEVER),
            child(DEEP),
            child(MATE)
        ],
        "no forked-skill record; each child after its parent"
    );
    let info = |agent: &str| all.iter().find(|s| s.id == child(agent)).unwrap();

    let fg = info(FG);
    assert_eq!(fg.title.as_deref(), Some("Read module A"));
    assert_eq!(fg.parent.as_deref(), Some(PARENT));
    assert_eq!(fg.parent_kind, spawn(Some("toolu_fg"), "Explore"));
    assert_eq!(fg.cwd.as_deref(), Some(r"D:\work\modules"));
    assert!(
        fg.path.ends_with(&format!("agent-{FG}.jsonl")),
        "the location is the transcript: {}",
        fg.path
    );
    assert!(fg.updated.is_some());
    assert_eq!(fg.unreadable, None);

    assert_eq!(
        info(BG).parent_kind,
        spawn(Some("toolu_bg"), "general-purpose")
    );
    let deep = info(DEEP);
    assert_eq!(
        deep.parent.as_deref(),
        Some(child(BG).as_str()),
        "a child of a child names the agent that spawned it"
    );
    assert_eq!(deep.parent_kind, spawn(Some("toolu_b_inner"), "Explore"));
    let mate = info(MATE);
    assert_eq!(mate.title.as_deref(), Some("Changelog keeper"));
    assert_eq!(mate.parent_kind, spawn(None, "in_process_teammate"));

    let never = info(NEVER);
    assert_eq!(
        never.unreadable.as_deref(),
        Some(format!("its transcript is not on disk: only agent-{NEVER}.meta.json is").as_str())
    );
    assert_eq!(never.title.as_deref(), Some("Never started"));
    assert_eq!(never.parent.as_deref(), Some(PARENT));
    assert_eq!(never.parent_kind, spawn(Some("toolu_never"), "Explore"));
    assert!(
        never.path.ends_with(&format!("agent-{NEVER}.meta.json")),
        "the location is the meta.json: {}",
        never.path
    );
    assert!(never.updated.is_some());
}

/// The cache keeps the children's transcripts in a table of their own; a second listing from it
/// is the first one.
#[test]
fn list_all_from_the_cache_lists_the_same_children() {
    let scratch = support::scratch(mukade::model::HarnessId::ClaudeCode, "sub-cache");
    let roots = support::stage_claude_subagents(&scratch);
    let cache = scratch.join("cache");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3_600);
    for file in support::files_under(&scratch.join("home")) {
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
    }

    let cold = claude_code::list_all_cached(&roots, Some(&cache)).unwrap();
    let warm = claude_code::list_all_cached(&roots, Some(&cache)).unwrap();

    assert_eq!(cold.len(), 6);
    assert_eq!(cold, warm);
    let tables: Vec<String> = std::fs::read_dir(&cache)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        tables.iter().any(|name| name.contains("claude-subagents")),
        "{tables:?}"
    );

    // Each child's meta.json is remembered too: a warm listing takes it from the cache while the
    // file is as it was, and reads the file again once it changed.
    let meta_table = tables
        .iter()
        .find(|name| name.contains("claude-subagent-meta"))
        .unwrap_or_else(|| panic!("{tables:?}"));
    let path = cache.join(meta_table);
    let mut table: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let (file, entry) = table
        .as_object_mut()
        .unwrap()
        .iter_mut()
        .find(|(_, entry)| entry.get("d").is_some())
        .map(|(file, entry)| (file.clone(), entry))
        .unwrap();
    entry["d"] = serde_json::json!("remembered");
    std::fs::write(&path, table.to_string()).unwrap();
    let titled = |listing: &[mukade::reader::SessionInfo]| {
        listing
            .iter()
            .any(|info| info.title.as_deref() == Some("remembered"))
    };
    assert!(titled(
        &claude_code::list_all_cached(&roots, Some(&cache)).unwrap()
    ));
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text} ")).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert!(!titled(
        &claude_code::list_all_cached(&roots, Some(&cache)).unwrap()
    ));
}

/// A child is read by its qualified id: its sidechain rows are its conversation, and its meta
/// names it, its parent and the call that started it.
#[test]
fn a_child_is_read_by_its_qualified_id() {
    let roots = staged("sub-read");

    let fg = ClaudeCode.read(&child(FG), &roots).unwrap();

    assert_eq!(fg.meta.id, child(FG));
    assert_eq!(fg.meta.parent.as_deref(), Some(PARENT));
    assert_eq!(fg.meta.parent_kind, spawn(Some("toolu_fg"), "Explore"));
    assert_eq!(fg.meta.title.as_deref(), Some("Read module A"));
    assert_eq!(fg.meta.cwd.as_deref(), Some(r"D:\work\modules"));
    assert_eq!(
        script(&fg),
        [
            "user: Read module A and report what it exports.",
            "step:  [\"Read\"]",
            "results: 1",
            "step: Module A exports parse(). []",
        ]
    );

    let deep = ClaudeCode.read(&child(DEEP), &roots).unwrap();
    assert_eq!(deep.meta.parent.as_deref(), Some(child(BG).as_str()));
}

/// A qualified id is matched exactly: an agent id's prefix, or the parent id's, finds nothing.
#[test]
fn a_child_id_is_never_a_prefix() {
    let roots = staged("sub-exact");
    for id in [
        format!("{PARENT}.a111"),
        format!("{}.{FG}", &PARENT[..8]),
        format!("{PARENT}.{NEVER}"),
    ] {
        let error = ClaudeCode.read(&id, &roots).unwrap_err();
        assert!(
            matches!(error.downcast_ref::<Lookup>(), Some(Lookup::NotFound(_))),
            "{id}: {error:#}"
        );
    }
}

/// `--from-file` of a child transcript reads the same session as its id. Without its meta.json
/// beside it, what the rows say is all there is: the parent, and a spawn with nothing recorded.
#[test]
fn a_child_transcript_reads_as_the_child_from_its_file() {
    let roots = staged("sub-file");
    let folder = roots
        .claude_projects()
        .unwrap()
        .join("D--work-modules")
        .join(PARENT)
        .join("subagents");
    let file = folder.join(format!("agent-{FG}.jsonl"));

    let from_file = claude_code::read_file(&file).unwrap();
    let by_id = ClaudeCode.read(&child(FG), &roots).unwrap();
    assert_eq!(from_file, by_id);

    let rows: Vec<serde_json::Value> = std::fs::read_to_string(&file)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let bare = claude_code::parse(&rows, None).unwrap();
    assert_eq!(bare.meta.id, child(FG));
    assert_eq!(bare.meta.parent.as_deref(), Some(PARENT));
    assert_eq!(bare.meta.parent_kind, Some(ParentKind::spawn()));
    assert_eq!(script(&bare), script(&by_id));
    assert_eq!(
        bare.meta.title.as_deref(),
        Some("Read module A and report what it exports.")
    );
}

/// A file named by the listing reads back under that same id, whatever its rows' `agentId`
/// says; a resumed agent's transcript, whose rows point into another agent's file, is refused
/// saying so.
#[test]
fn a_child_file_reads_under_its_listed_id_and_a_resumed_one_says_why_it_is_refused() {
    let roots = staged("sub-path-id");
    let folder = roots
        .claude_projects()
        .unwrap()
        .join("D--work-modules")
        .join(PARENT)
        .join("subagents");
    let original = std::fs::read_to_string(folder.join(format!("agent-{FG}.jsonl"))).unwrap();

    let renamed = folder.join("agent-a9999999999999999.jsonl");
    std::fs::write(&renamed, &original).unwrap();
    let read = claude_code::read_file(&renamed).unwrap();
    assert_eq!(read.meta.id, child("a9999999999999999"));

    let resumed = folder.join("agent-a8888888888888888.jsonl");
    let continued = original.replacen(
        "\"parentUuid\":null",
        "\"parentUuid\":\"row-in-another-agents-file\"",
        1,
    );
    assert_ne!(continued, original);
    std::fs::write(&resumed, continued).unwrap();
    let error = format!("{:#}", claude_code::read_file(&resumed).unwrap_err());
    assert!(error.contains("continues another agent's"), "{error}");
}

/// The parent reads as before: no parent of its own, and its children stay in their own files.
#[test]
fn the_parent_reads_as_a_root() {
    let roots = staged("sub-parent");
    let parent = ClaudeCode.read(&PARENT[..8], &roots).unwrap();
    assert_eq!(parent.meta.id, PARENT);
    assert_eq!(parent.meta.parent, None);
    assert_eq!(parent.meta.parent_kind, None);
    assert_eq!(script(&parent)[0], "user: What do modules A and B export?");
}

/// `mukade dump claude_code <parent-id>.<agentId>` prints the child's document, which states its
/// parent and how it came from it.
#[test]
fn a_child_is_dumped_by_its_qualified_id() {
    let scratch = support::scratch(mukade::model::HarnessId::ClaudeCode, "sub-dump");
    support::stage_claude_subagents(&scratch);

    let (ok, stdout, stderr) = support::cli(&scratch, &["dump", "claude_code", &child(BG)]);

    assert!(ok, "{stderr}");
    let doc: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(doc["meta"]["id"], child(BG));
    assert_eq!(doc["meta"]["parent"], PARENT);
    assert_eq!(
        doc["meta"]["parent_kind"],
        serde_json::json!({"kind": "spawn", "call_id": "toolu_bg", "agent": "general-purpose"})
    );
    assert_eq!(
        doc["messages"][0]["content"][0]["text"],
        "Read module B and report what it exports."
    );
}

/// A subagent's opening row is the prompt its parent gave. Claude Code marks it `isMeta` when it
/// holds an expanded instruction rather than typed text; it is still the child's prompt, so the
/// child does not start with a reply to nothing, and rows written out of order are still read.
#[test]
fn an_opening_prompt_marked_is_meta_is_the_childs_prompt() {
    let row = |uuid: &str, parent: Option<&str>, kind: &str, message: serde_json::Value| {
        serde_json::json!({
            "parentUuid": parent, "isSidechain": true, "agentId": "a7777777777777777",
            "type": kind, "message": message, "uuid": uuid,
            "timestamp": format!("2026-11-12T10:00:0{}.000Z", uuid.len()),
            "cwd": "D:/work", "sessionId": PARENT, "version": "2.1.318",
        })
    };
    let mut opening = row(
        "o",
        None,
        "user",
        serde_json::json!({"role": "user", "content": "Review the diff along ten angles."}),
    );
    opening["isMeta"] = true.into();
    let reply = |uuid: &str, parent: &str, text: &str| {
        row(
            uuid,
            Some(parent),
            "assistant",
            serde_json::json!({"id": format!("msg_{uuid}"), "role": "assistant",
                               "model": "claude-opus-5-5", "stop_reason": "end_turn",
                               "content": [{"type": "text", "text": text}]}),
        )
    };
    let follow_up = row(
        "u2",
        Some("a1"),
        "user",
        serde_json::json!({"role": "user", "content": "And the tests?"}),
    );
    let (a1, a2) = (reply("a1", "o", "Done."), reply("a2", "u2", "Covered."));
    let expected = [
        "user: Review the diff along ten angles.",
        "step: Done. []",
        "user: And the tests?",
        "step: Covered. []",
    ];
    // In file order, and with the follow-up written before the opening row: the chain decides.
    for rows in [
        vec![opening.clone(), a1.clone(), follow_up.clone(), a2.clone()],
        vec![follow_up.clone(), opening.clone(), a1.clone(), a2.clone()],
    ] {
        let session = claude_code::parse(&rows, None).unwrap();
        assert_eq!(script(&session), expected);
        assert_eq!(
            session.meta.title.as_deref(),
            Some("Review the diff along ten angles.")
        );
    }
}

/// A background child's report reaches its parent as an attachment (`queued_command`,
/// `commandMode: task-notification`): the parent's model received it, so it is a user turn in
/// place, as the plain-row form of the same notification is.
#[test]
fn a_background_childs_report_is_a_user_turn_in_its_parent() {
    let roots = staged("sub-report");
    let parent = ClaudeCode.read(&PARENT[..8], &roots).unwrap();
    let script = script(&parent);
    assert_eq!(script.len(), 8, "{script:#?}");
    assert!(
        script[6].starts_with("user: <task-notification>")
            && script[6].contains("<result>Module B exports render().</result>"),
        "{script:#?}"
    );
    assert_eq!(script[7], "step: A exports parse(), B exports render(). []");
    let report = parent.conversation().nth(6).unwrap();
    assert_eq!(report.id, "p-n1");
    assert_eq!(report.raw[0]["type"], "attachment");
}

/// A parent whose child reported into it hops into every file destination: the report is a user
/// turn there too, and the plan passes the strict provider rules.
#[test]
fn a_parent_with_a_report_hops_into_every_file_destination() {
    let roots = staged("sub-report-hop");
    let parent = ClaudeCode.read(&PARENT[..8], &roots).unwrap();
    support::assert_hops_keeping(&parent, "Module B exports render().", "sub-report-hop");
}

/// Most reports arrive while the parent is at work: after a tool's results, before the next call.
/// The report is a user turn there, the call before it keeps its answer, and every file
/// destination takes it.
#[test]
fn a_report_between_results_and_the_next_call_hops() {
    let row = |uuid: &str, parent: Option<&str>, extra: serde_json::Value| {
        let mut row = serde_json::json!({
            "parentUuid": parent, "isSidechain": false, "uuid": uuid,
            "timestamp": "2026-11-12T10:00:00.000Z", "cwd": "D:/work", "sessionId": PARENT,
            "version": "2.1.318",
        });
        row.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        row
    };
    let call = |uuid: &str, parent: &str, id: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "assistant", "message": {"id": format!("msg_{uuid}"),
                "role": "assistant", "model": "claude-opus-5-5", "stop_reason": "tool_use",
                "content": [{"type": "tool_use", "id": id, "name": "Bash",
                             "input": {"command": "ls"}}]}}),
        )
    };
    let result = |uuid: &str, parent: &str, id: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "user", "sourceToolAssistantUUID": parent,
                "message": {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": id, "content": "ok"}]}}),
        )
    };
    let rows = vec![
        row(
            "u1",
            None,
            serde_json::json!({"type": "user", "message": {"role": "user", "content": "go"}}),
        ),
        call("a1", "u1", "toolu_1"),
        result("r1", "a1", "toolu_1"),
        row(
            "n1",
            Some("r1"),
            serde_json::json!({"type": "attachment", "attachment": {
                "type": "queued_command", "commandMode": "task-notification",
                "prompt": "<task-notification>\n<result>The build is green.</result>\n</task-notification>"}}),
        ),
        call("a2", "n1", "toolu_2"),
        result("r2", "a2", "toolu_2"),
        row(
            "a3",
            Some("r2"),
            serde_json::json!({"type": "assistant", "message": {"id": "msg_a3",
                "role": "assistant", "model": "claude-opus-5-5", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": "Done."}]}}),
        ),
    ];
    let session = claude_code::parse(&rows, None).unwrap();
    assert_eq!(
        script(&session),
        [
            "user: go",
            "step:  [\"Bash\"]",
            "results: 1",
            "user: <task-notification>\n<result>The build is green.</result>\n</task-notification>",
            "step:  [\"Bash\"]",
            "results: 1",
            "step: Done. []",
        ]
    );
    support::assert_hops_keeping(&session, "The build is green.", "sub-report-mid");
}

/// A prompt the user typed while a turn ran is queued for the model as an attachment
/// (`queued_command`, `commandMode: prompt`): a user turn in place, read once even when Claude Code
/// also wrote it as a plain row.
#[test]
fn a_prompt_typed_mid_turn_is_one_user_turn_in_place() {
    let row = |uuid: &str, parent: Option<&str>, extra: serde_json::Value| {
        let mut row = serde_json::json!({
            "parentUuid": parent, "isSidechain": false, "uuid": uuid,
            "timestamp": "2026-11-12T10:00:00.000Z", "cwd": "D:/work", "sessionId": PARENT,
            "version": "2.1.322",
        });
        row.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        row
    };
    let call = |uuid: &str, parent: &str, id: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "assistant", "message": {"id": format!("msg_{uuid}"),
                "role": "assistant", "model": "claude-opus-5-5", "stop_reason": "tool_use",
                "content": [{"type": "tool_use", "id": id, "name": "Bash",
                             "input": {"command": "ls"}}]}}),
        )
    };
    let result = |uuid: &str, parent: &str, id: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "user", "sourceToolAssistantUUID": parent,
                "message": {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": id, "content": "ok"}]}}),
        )
    };
    let queued = |uuid: &str, parent: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "attachment", "attachment": {
                "type": "queued_command", "commandMode": "prompt",
                "prompt": "also check the docs"}}),
        )
    };
    let plain = |uuid: &str, parent: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "user",
                "message": {"role": "user", "content": "also check the docs"}}),
        )
    };
    let done = |uuid: &str, parent: &str| {
        row(
            uuid,
            Some(parent),
            serde_json::json!({"type": "assistant", "message": {"id": "msg_done",
                "role": "assistant", "model": "claude-opus-5-5", "stop_reason": "end_turn",
                "content": [{"type": "text", "text": "Done."}]}}),
        )
    };
    let expected = [
        "user: go",
        "step:  [\"Bash\"]",
        "results: 1",
        "user: also check the docs",
        "step: Done. []",
    ];
    let start = || {
        vec![
            row(
                "u1",
                None,
                serde_json::json!({"type": "user", "message": {"role": "user", "content": "go"}}),
            ),
            call("a1", "u1", "toolu_1"),
            result("r1", "a1", "toolu_1"),
        ]
    };
    let mut alone = start();
    alone.extend([queued("q1", "r1"), done("a2", "q1")]);
    let session = claude_code::parse(&alone, None).unwrap();
    assert_eq!(script(&session), expected);
    support::assert_hops_keeping(&session, "also check the docs", "queued-prompt");

    for twice in [
        [queued("q1", "r1"), plain("p1", "q1"), done("a2", "p1")],
        [plain("p1", "r1"), queued("q1", "p1"), done("a2", "q1")],
    ] {
        let mut rows = start();
        rows.extend(twice);
        let session = claude_code::parse(&rows, None).unwrap();
        assert_eq!(script(&session), expected);
    }
}
