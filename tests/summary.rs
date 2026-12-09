//! A summary written by the source harness's own model: the command each harness is asked with,
//! where its reply is read, and what a failure leaves (design 2026-10-28, live record
//! `docs/verification/source-model-summary-live.md`).
//!
//! No real harness is reached: the runs go to fake launchers in a scratch folder.

mod support;

use mukade::hop::HopError;
use mukade::model::{HarnessId, Kind, ModelRef, Session};
use mukade::roots::StoreRoots;
use mukade::summary::{self, SummarizeOpts};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// The runs below share mukade's own temporary folder: one at a time, so each can check it left
/// nothing there.
static RUNS: Mutex<()> = Mutex::new(());

fn scratch(tag: &str) -> PathBuf {
    support::scratch(HarnessId::Pi, tag)
}

fn args_of(session: &Session, opts: &SummarizeOpts, scratch: &Path) -> Vec<String> {
    summary::summary_command(session, opts, scratch)
        .expect("a command")
        .args
}

/// The session as if every step had been answered by one model.
fn with_model(mut session: Session, provider: Option<&str>, id: &str) -> Session {
    let model = ModelRef {
        provider: provider.map(str::to_owned),
        id: id.into(),
    };
    session.meta.models = vec![model.clone()];
    set_step_models(&mut session, Some(model));
    session
}

fn set_step_models(session: &mut Session, to: Option<ModelRef>) {
    for entry in &mut session.entries {
        if let Kind::Step { model, .. } = &mut entry.kind {
            *model = to.clone();
        }
    }
}

/// A launcher that plays OpenCode: `session delete` does `on_delete`, any other call prints
/// `events` and exits with `code`.
fn fake_opencode(dir: &Path, events: &str, code: i32, on_delete: (&str, &str)) -> PathBuf {
    let file = dir.join("events.jsonl");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(&file, events).unwrap();
    support::launcher(
        &dir.join("bin"),
        "opencode",
        &format!(
            "if \"%1\"==\"session\" (\r\n{}\r\n)\r\ntype \"{}\"\r\nexit /b {code}",
            on_delete.0,
            file.display()
        ),
        &format!(
            "if [ \"$1\" = session ]; then\n{}\nfi\ncat \"{}\"\nexit {code}",
            on_delete.1,
            file.display()
        ),
    )
}

/// The first event OpenCode prints for a fork: it names the fork before any text.
const FORK_STARTED: &str =
    r#"{"type":"step_start","timestamp":1,"sessionID":"ses_fork1","part":{"type":"step-start"}}"#;

fn leftovers() -> Vec<String> {
    let Ok(dir) = mukade::portable::temp_dir() else {
        return Vec::new();
    };
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with("summary-"))
                .collect()
        })
        .unwrap_or_default()
}

/// A `.cmd` launcher (npm installs of Pi and OpenCode) cannot take a line break, and `"%^&|<>!`
/// are not safe there: the prompt is one plain line.
#[test]
fn the_prompt_is_one_line_a_cmd_launcher_can_take() {
    let prompt = summary::SUMMARY_PROMPT;
    assert!(!prompt.starts_with('-') && !prompt.contains('\n') && !prompt.contains('\r'));
    assert!(
        prompt
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " .,;:()".contains(c)),
        "{prompt}"
    );
}

/// A prompt chosen by the caller replaces the generic one as the last argument to the harness.
#[test]
fn a_custom_prompt_reaches_the_source_harness() {
    let dir = scratch("summary-custom-prompt");
    let session = support::read_source(HarnessId::ClaudeCode);
    let opts = SummarizeOpts {
        prompt: Some("Review the changes and their tests.".into()),
        ..SummarizeOpts::default()
    };
    let args = args_of(&session, &opts, &dir);
    assert_eq!(
        args.last().map(String::as_str),
        Some("Review the changes and their tests.")
    );
}

/// A `.cmd` launcher cannot take an arbitrary argument: a multiline or unsafe prompt is refused
/// before the launcher is spawned.
#[cfg(windows)]
#[test]
fn a_batch_launcher_refuses_an_unsafe_prompt_before_spawning() {
    let dir = scratch("summary-batch-prompt");
    let launcher = support::launcher(&dir.join("bin"), "pi", "echo should not run", "echo no");
    let session = support::read_source(HarnessId::Pi);
    let opts = SummarizeOpts {
        exe: Some(launcher.display().to_string()),
        prompt: Some("line one\nline two".into()),
        ..SummarizeOpts::default()
    };
    let error = summary::summary_command(&session, &opts, &dir).unwrap_err();
    assert!(matches!(error, HopError::Unsupported(_)), "{error:?}");
    assert!(error.to_string().contains("batch launcher"), "{error}");
    let HopError::Unsupported(message) = error else {
        unreachable!("matched above");
    };
    assert_eq!(
        message,
        format!(
            "the summary prompt cannot be passed through the batch launcher {}: it must be one line of ASCII letters, digits, spaces and .,;:() ; name the harness's native executable, or edit the intent prompt in the intent-prompts folder to that subset",
            launcher.display()
        )
    );
}

/// The commands of the live record's "Final commands" table, the prompt last.
#[test]
fn each_harness_gets_its_non_saving_command() {
    let dir = scratch("summary-commands");
    let prompt = summary::SUMMARY_PROMPT.to_string();
    let opts = SummarizeOpts::default();

    let claude = with_model(support::read_source(HarnessId::ClaudeCode), None, "m1");
    assert_eq!(
        args_of(&claude, &opts, &dir),
        [
            "-p",
            "--tools",
            "",
            "--resume",
            claude.meta.id.as_str(),
            "--no-session-persistence",
            "--output-format",
            "json",
            "--model",
            "m1",
            prompt.as_str(),
        ]
    );

    let codex = with_model(support::read_source(HarnessId::Codex), Some("openai"), "m1");
    let command = summary::summary_command(&codex, &opts, &dir).unwrap();
    let last = dir.join("last-message.txt");
    assert_eq!(command.output_file.as_deref(), Some(last.as_path()));
    assert_eq!(
        command.args,
        [
            "exec",
            "fork",
            codex.meta.id.as_str(),
            "--ephemeral",
            "--skip-git-repo-check",
            "-c",
            "sandbox_mode=\"read-only\"",
            "-o",
            last.to_str().unwrap(),
            "-m",
            "m1",
            prompt.as_str(),
        ]
    );

    let pi = with_model(support::read_source(HarnessId::Pi), Some("anthropic"), "m1");
    let file = pi
        .meta
        .source_path
        .clone()
        .expect("the Pi reader names its file");
    let sessions = dir.join("sessions");
    assert_eq!(
        args_of(&pi, &opts, &dir),
        [
            "-p",
            "--fork",
            file.as_str(),
            "--session-dir",
            sessions.to_str().unwrap(),
            "--no-tools",
            "--provider",
            "anthropic",
            "--model",
            "m1",
            prompt.as_str(),
        ]
    );

    let opencode = with_model(
        support::read_source(HarnessId::OpenCode),
        Some("anthropic"),
        "m1",
    );
    assert_eq!(
        args_of(&opencode, &opts, &dir),
        [
            "run",
            "--standalone",
            "--session",
            opencode.meta.id.as_str(),
            "--fork",
            "--format",
            "json",
            "-m",
            "anthropic/m1",
            "--agent",
            "mukade-no-tools",
            prompt.as_str(),
        ]
    );
}

#[test]
fn the_sessions_own_model_is_used_unless_one_is_named() {
    let dir = scratch("summary-models");
    let named = SummarizeOpts {
        model: Some("cheap".into()),
        ..SummarizeOpts::default()
    };
    let claude = with_model(support::read_source(HarnessId::ClaudeCode), None, "m1");
    assert!(
        args_of(&claude, &named, &dir)
            .windows(2)
            .any(|w| w == ["--model", "cheap"])
    );
    let pi = with_model(support::read_source(HarnessId::Pi), Some("anthropic"), "m1");
    let args = args_of(&pi, &named, &dir);
    assert!(
        args.windows(2).any(|w| w == ["--model", "cheap"]),
        "{args:?}"
    );
    assert!(!args.contains(&"--provider".to_string()), "{args:?}");

    for harness in [
        HarnessId::ClaudeCode,
        HarnessId::Codex,
        HarnessId::Pi,
        HarnessId::OpenCode,
    ] {
        let mut session = support::read_source(harness);
        session.meta.models.clear();
        set_step_models(&mut session, None);
        let args = args_of(&session, &SummarizeOpts::default(), &dir);
        assert!(
            !args
                .iter()
                .any(|a| a == "--model" || a == "-m" || a == "--provider"),
            "{harness:?}: {args:?}"
        );
    }

    // OpenCode names a model by its provider: without one, the configured default is used.
    let opencode = with_model(support::read_source(HarnessId::OpenCode), None, "m1");
    let args = args_of(&opencode, &SummarizeOpts::default(), &dir);
    assert!(!args.contains(&"-m".to_string()), "{args:?}");
}

/// A fixture, or a project deleted since: the run starts from mukade's own folder.
#[test]
fn a_session_whose_directory_is_gone_runs_from_mukades_own() {
    let dir = scratch("summary-cwd");
    let mut session = support::read_source(HarnessId::ClaudeCode);
    session.meta.cwd = Some(dir.join("gone").display().to_string());
    let command = summary::summary_command(&session, &SummarizeOpts::default(), &dir).unwrap();
    assert_eq!(command.cwd, None);
    session.meta.cwd = Some(dir.display().to_string());
    let command = summary::summary_command(&session, &SummarizeOpts::default(), &dir).unwrap();
    assert_eq!(command.cwd.as_deref(), Some(dir.as_path()));
}

/// Claude Code resumes a session by its own id; a subagent session has none it can resume
/// (`<parent-id>.<agentId>` is mukade's), so its summary is refused before anything runs.
#[test]
fn a_claude_subagent_session_is_not_summarized_by_claude() {
    let mut session = support::read_source(HarnessId::ClaudeCode);
    session.meta.id = format!("{}.a1111111111111111", session.meta.id);
    session.meta.parent = Some("c45db7bc-542c-4201-89de-b590c6fdb797".into());
    session.meta.parent_kind = Some(mukade::model::ParentKind::spawn());
    let error = summary::summary_command(
        &session,
        &SummarizeOpts::default(),
        &scratch("claude-child"),
    )
    .unwrap_err();
    assert!(
        matches!(&error, HopError::Unsupported(why) if why.contains("subagent")
            && why.ends_with("resume c45db7bc-542c-4201-89de-b590c6fdb797")),
        "{error:?}"
    );
}

/// Neither Hermes nor DeepSeek Harness has a run that saves nothing: continuing a session appends
/// to it, and a run that does not continue it cannot see it. So no summary is asked of them, and
/// the refusal says why and what to use (exit 2, before any process starts).
#[test]
fn a_hermes_or_deepseek_session_is_refused_a_summary_with_the_reason() {
    for (harness, binary, appends) in [
        (HarnessId::Hermes, "hermes", "--resume"),
        (HarnessId::DeepSeekHarness, "dsh", "--session-id"),
    ] {
        let session = support::read_source(harness);
        // A launcher that is no program: if the command were built and run, the error would be a
        // failed process, not this refusal.
        let opts = SummarizeOpts {
            exe: Some("mukade-no-such-launcher".into()),
            ..SummarizeOpts::default()
        };
        let error = summary::summary_command(&session, &opts, &scratch(binary)).unwrap_err();
        let HopError::Unsupported(why) = &error else {
            panic!("{harness}: {error:?}");
        };
        assert_eq!(error.exit_code(), 2, "{harness}");
        for part in [
            appends,
            "appends",
            "--compaction native",
            "--compaction portable",
        ] {
            assert!(why.contains(part), "{harness}: {part:?} not in {why:?}");
        }
        assert!(
            !why.contains("not implemented"),
            "{harness}: a reason, not a promise: {why:?}"
        );
        let reply = summary::parse_reply(harness, "text", None).unwrap_err();
        assert!(reply.contains("no summary run"), "{harness}: {reply}");
    }
}

/// Antigravity CLI, Antigravity IDE and VS Code Copilot have no summary run, and their readers
/// keep no compaction record, so `--compaction portable` is refused from them too: the summary
/// refusal points at the whole session, available to both dump and hop.
#[test]
fn a_source_without_a_compaction_record_is_not_pointed_at_portable() {
    use mukade::hop::{Compaction, KeepFrom, SummarySource};
    for harness in [
        HarnessId::Antigravity,
        HarnessId::AntigravityIde,
        HarnessId::VsCodeCopilot,
    ] {
        let session = support::read_source(harness);
        assert_eq!(session.meta.harness, harness);
        let opts = SummarizeOpts {
            exe: Some("mukade-no-such-launcher".into()),
            ..SummarizeOpts::default()
        };
        let error = summary::summary_command(&session, &opts, &scratch("no-record")).unwrap_err();
        let HopError::Unsupported(why) = &error else {
            panic!("{harness}: {error:?}");
        };
        assert!(
            why.contains("omitting the compaction options"),
            "{harness}: {why}"
        );
        assert!(!why.contains("--compaction native"), "{harness}: {why}");
        assert!(!why.contains("portable"), "{harness}: {why}");

        let portable = Compaction::Portable {
            summary: SummarySource::SourceRecord,
            keep_from: KeepFrom::SourceBoundary,
        };
        let refused = mukade::hop::compact(&session, &portable, &StoreRoots::default())
            .expect_err("no compaction record to carry");
        assert_eq!(refused.exit_code(), 2, "{harness}: {refused}");
    }
}

#[test]
fn a_pi_session_without_its_file_is_refused() {
    let mut session = support::read_source(HarnessId::Pi);
    session.meta.source_path = None;
    let error =
        summary::summary_command(&session, &SummarizeOpts::default(), &scratch("pi-nofile"))
            .unwrap_err();
    assert!(matches!(error, HopError::Unsupported(_)), "{error:?}");
}

#[test]
fn replies_are_read_where_each_harness_puts_them() {
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let claude = std::fs::read_to_string(fixtures.join("claude_code/summary-print.json")).unwrap();
    let reply = summary::parse_reply(HarnessId::ClaudeCode, &claude, None).unwrap();
    assert!(reply.text.starts_with("Handoff Summary"), "{}", reply.text);
    let usage: serde_json::Value = serde_json::from_str(reply.usage.as_deref().unwrap()).unwrap();
    assert_eq!(usage["total_cost_usd"], 0.51535);

    let refused = r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":""}"#;
    assert!(summary::parse_reply(HarnessId::ClaudeCode, refused, None).is_err());
    let errored =
        r#"{"type":"result","subtype":"success","is_error":true,"result":"API Error: 400"}"#;
    assert!(summary::parse_reply(HarnessId::ClaudeCode, errored, None).is_err());

    let codex = summary::parse_reply(
        HarnessId::Codex,
        "codex\nRiassunto\n",
        Some("Riassunto: è pronto.\r\n"),
    )
    .unwrap();
    assert_eq!(codex.text, "Riassunto: è pronto.");

    let opencode = std::fs::read_to_string(fixtures.join("opencode/summary-run.jsonl")).unwrap();
    let reply = summary::parse_reply(HarnessId::OpenCode, &opencode, None).unwrap();
    assert!(reply.text.starts_with("## Handoff"), "{}", reply.text);
    assert_eq!(
        reply.fork.as_deref(),
        Some("ses_e7be56c69ffer6BEbBHfEuQ7mG")
    );

    let pi = summary::parse_reply(HarnessId::Pi, "  The summary.\n", None).unwrap();
    assert_eq!(pi.text, "The summary.");

    for harness in [HarnessId::Pi, HarnessId::Codex] {
        let error = summary::parse_reply(harness, " \n", Some(" \r\n")).unwrap_err();
        assert!(error.contains("no summary"), "{error}");
    }
}

#[test]
fn a_fake_pi_summarizes_and_leaves_nothing_behind() {
    let _one = RUNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = scratch("summary-fake-pi");
    let pi = support::launcher(
        &dir.join("bin"),
        "pi",
        "echo The summary.",
        "echo The summary.",
    );
    let session = support::read_source(HarnessId::Pi);
    let before = std::fs::read(support::source_path(HarnessId::Pi)).unwrap();
    let opts = SummarizeOpts {
        exe: Some(pi.display().to_string()),
        ..SummarizeOpts::default()
    };
    let summary = summary::summarize(&session, &StoreRoots::default(), &opts).unwrap();
    assert_eq!(summary.text, "The summary.");
    assert_eq!(summary.harness, HarnessId::Pi);
    assert_eq!(summary.leftover, None);
    assert!(leftovers().is_empty(), "{:?}", leftovers());
    assert_eq!(
        std::fs::read(support::source_path(HarnessId::Pi)).unwrap(),
        before
    );
}

#[test]
fn a_summary_that_fails_writes_nothing_and_says_why() {
    let _one = RUNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = scratch("summary-fails");
    let session = support::read_source(HarnessId::Pi);
    let run = |exe: &Path, timeout: Duration| {
        summary::summarize(
            &session,
            &StoreRoots::default(),
            &SummarizeOpts {
                exe: Some(exe.display().to_string()),
                timeout,
                ..SummarizeOpts::default()
            },
        )
        .unwrap_err()
    };

    let exits = support::launcher(&dir.join("exits"), "pi", "exit /b 3", "exit 3");
    let error = run(&exits, Duration::from_secs(30));
    assert_eq!(error.exit_code(), 4);
    let HopError::SummaryFailed(reason) = &error else {
        panic!("{error:?}")
    };
    assert!(
        reason.contains("<summary prompt v1>") && reason.contains('3'),
        "{reason}"
    );
    assert!(!reason.contains(summary::SUMMARY_PROMPT), "{reason}");

    let silent = support::launcher(&dir.join("silent"), "pi", "rem", ":");
    let error = run(&silent, Duration::from_secs(30));
    assert!(error.to_string().contains("no summary"), "{error}");

    let slow = support::launcher(
        &dir.join("slow"),
        "pi",
        "ping -n 4 127.0.0.1 >nul",
        "sleep 3",
    );
    let error = run(&slow, Duration::from_millis(500));
    assert!(
        error.to_string().contains("did not finish within"),
        "{error}"
    );
    assert!(leftovers().is_empty(), "{:?}", leftovers());
}

/// The fork OpenCode makes for the summary is deleted; when it cannot be, the hop goes on and says
/// how to remove it.
#[test]
fn an_opencode_fork_that_cannot_be_deleted_is_named() {
    let _one = RUNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = scratch("summary-opencode-fork");
    let events = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("opencode")
        .join("summary-run.jsonl");
    let opencode = support::launcher(
        &dir.join("bin"),
        "opencode",
        &format!(
            "if \"%1\"==\"session\" exit /b 1\r\ntype \"{}\"",
            events.display()
        ),
        &format!(
            "[ \"$1\" = session ] && exit 1\ncat \"{}\"",
            events.display()
        ),
    );
    let session = support::read_source(HarnessId::OpenCode);
    let summary = summary::summarize(
        &session,
        &StoreRoots::default(),
        &SummarizeOpts {
            exe: Some(opencode.display().to_string()),
            ..SummarizeOpts::default()
        },
    )
    .unwrap();
    assert!(summary.text.starts_with("## Handoff"), "{}", summary.text);
    let leftover = summary.leftover.expect("the fork that stayed is named");
    assert!(
        leftover.ends_with("session delete ses_e7be56c69ffer6BEbBHfEuQ7mG --standalone"),
        "{leftover}"
    );
}

/// A Claude session that was killed or hit an API error records `<synthetic>` replies: that is no
/// model to ask, and the session's own model is the last real one that answered.
#[test]
fn a_synthetic_reply_is_not_a_model_to_ask() {
    let dir = scratch("summary-synthetic");
    let mut session = with_model(
        support::read_source(HarnessId::ClaudeCode),
        None,
        "claude-sonnet-5",
    );
    let last = session
        .entries
        .iter()
        .rposition(|entry| matches!(entry.kind, Kind::Step { .. }))
        .expect("a step");
    if let Kind::Step { model, .. } = &mut session.entries[last].kind {
        *model = Some(ModelRef {
            provider: None,
            id: "<synthetic>".into(),
        });
    }
    session.meta.models.push(ModelRef {
        provider: None,
        id: "<synthetic>".into(),
    });
    let args = args_of(&session, &SummarizeOpts::default(), &dir);
    assert!(
        args.windows(2).any(|w| w == ["--model", "claude-sonnet-5"]),
        "{args:?}"
    );
}

/// A subagent's model is recorded in the session's models, but the steps of the branch the
/// harness resumes say which model the conversation was having.
#[test]
fn the_model_of_the_conversation_wins_over_a_subagents() {
    let dir = scratch("summary-subagent-model");
    let mut session = with_model(
        support::read_source(HarnessId::ClaudeCode),
        None,
        "main-model",
    );
    session.meta.models.push(ModelRef {
        provider: None,
        id: "subagent-model".into(),
    });
    let args = args_of(&session, &SummarizeOpts::default(), &dir);
    assert!(
        args.windows(2).any(|w| w == ["--model", "main-model"]),
        "{args:?}"
    );
}

/// OpenCode's `run` has no switch for tools: every permission is denied through its inline
/// configuration, globally and in mukade's own agent (a configured agent's permissions would win
/// over the global ones, MCP tools' included), so the summarizing run cannot edit a file or run a
/// command.
#[test]
fn opencode_summarizes_with_every_tool_denied() {
    let session = support::read_source(HarnessId::OpenCode);
    let command =
        summary::summary_command(&session, &SummarizeOpts::default(), &scratch("oc-deny")).unwrap();
    let config = command
        .env
        .iter()
        .find(|(key, _)| key == "OPENCODE_CONFIG_CONTENT")
        .map(|(_, value)| serde_json::from_str::<serde_json::Value>(value).unwrap())
        .unwrap_or_else(|| panic!("{:?}", command.env));
    let deny = serde_json::json!({"*": "deny"});
    assert_eq!(config["permission"], deny);
    assert_eq!(config["agent"]["mukade-no-tools"]["permission"], deny);
    let agent = command
        .args
        .iter()
        .position(|arg| arg == "--agent")
        .unwrap();
    assert_eq!(command.args[agent + 1], "mukade-no-tools");
}

/// A run that worked instead of summarizing, or that broke off with an error, is no summary.
#[test]
fn an_opencode_run_that_used_a_tool_or_failed_is_no_summary() {
    let tool = [
        FORK_STARTED,
        r#"{"type":"tool_use","sessionID":"ses_fork1","part":{"type":"tool","tool":"read"}}"#,
        r#"{"type":"text","sessionID":"ses_fork1","part":{"type":"text","text":"Now I will fix it."}}"#,
    ]
    .join("\n");
    let error = summary::parse_reply(HarnessId::OpenCode, &tool, None).unwrap_err();
    assert!(error.contains("tool"), "{error}");
    let broken = [
        FORK_STARTED,
        r#"{"type":"text","sessionID":"ses_fork1","part":{"type":"text","text":"Handoff, half"}}"#,
        r#"{"type":"error","sessionID":"ses_fork1","error":{"name":"APIError","data":{"message":"context too long"}}}"#,
    ]
    .join("\n");
    let error = summary::parse_reply(HarnessId::OpenCode, &broken, None).unwrap_err();
    assert!(error.contains("context too long"), "{error}");
}

/// The fork exists as soon as OpenCode names it: it is deleted when the run then fails too.
#[test]
fn an_opencode_fork_is_deleted_when_the_run_fails() {
    let _one = RUNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = scratch("summary-oc-fails-deleted");
    let marker = dir.join("deleted.txt");
    let opencode = fake_opencode(
        &dir,
        FORK_STARTED,
        0,
        (
            &format!("echo deleted>\"{}\"\r\nexit /b 0", marker.display()),
            &format!("echo deleted > \"{}\"\nexit 0", marker.display()),
        ),
    );
    let error = summary::summarize(
        &support::read_source(HarnessId::OpenCode),
        &StoreRoots::default(),
        &SummarizeOpts {
            exe: Some(opencode.display().to_string()),
            ..SummarizeOpts::default()
        },
    )
    .unwrap_err();
    assert!(matches!(error, HopError::SummaryFailed(_)), "{error:?}");
    assert!(marker.exists(), "the fork was not deleted");
}

/// A failed run whose fork could not be deleted says how to remove it.
#[test]
fn a_failed_run_names_the_fork_it_left_behind() {
    let _one = RUNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = scratch("summary-oc-fails-left");
    let opencode = fake_opencode(&dir, FORK_STARTED, 1, ("exit /b 1", "exit 1"));
    let error = summary::summarize(
        &support::read_source(HarnessId::OpenCode),
        &StoreRoots::default(),
        &SummarizeOpts {
            exe: Some(opencode.display().to_string()),
            ..SummarizeOpts::default()
        },
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("session delete ses_fork1 --standalone"),
        "{error}"
    );
}

/// A tail that cannot be kept is refused before the source's model is asked: no run, no bill.
#[test]
fn a_tail_that_cannot_be_kept_is_refused_before_the_summary_is_paid_for() {
    use mukade::hop::{Compaction, KeepFrom, SummarySource};
    let scratch = scratch("summary-keep-turns-first");
    let marker = scratch.join("ran");
    let exe = support::launcher(
        &scratch,
        "fake-pi",
        &format!("@echo off\r\necho ran> \"{}\"\r\n", marker.display()),
        &format!("#!/bin/sh\necho ran > '{}'\n", marker.display()),
    );
    let mut session = support::read_source(HarnessId::Pi);
    session
        .entries
        .retain(|entry| !matches!(entry.kind, Kind::User { .. }));
    let compaction = Compaction::Portable {
        summary: SummarySource::SourceModel(SummarizeOpts {
            exe: Some(exe.display().to_string()),
            ..Default::default()
        }),
        keep_from: KeepFrom::LastTurns(2),
    };
    let error = mukade::hop::compact(&session, &compaction, &StoreRoots::default())
        .expect_err("no user turn to keep from");
    assert!(matches!(error, HopError::Unsupported(_)), "{error}");
    assert!(!marker.exists(), "the source's model was not asked");
}
