//! `mukade ask` as a library: the command each harness is asked with, and how its output is read
//! (design `docs/superpowers/specs/2026-12-08-ask-and-models-design.md`, live record
//! `docs/verification/ask-and-models-live.md`).
//!
//! The outputs under `fixtures/<harness>/ask/` are what the pinned harnesses printed in the live
//! lab, against the mock model: an answer to a continued session (`reply.*`) and a run whose
//! provider could not be reached (`error.*`). The runs at the end go to fake launchers: no real
//! harness is reached.

mod support;

use mukade::ask::{self, AskCommand, AskOpts, ErrorKind};
use mukade::model::HarnessId;
use mukade::roots::StoreRoots;
use std::path::{Path, PathBuf};

fn fixture(harness: HarnessId, name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(harness.as_str())
        .join("ask")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn scratch(tag: &str) -> PathBuf {
    support::scratch(HarnessId::Pi, tag)
}

fn command(harness: HarnessId, opts: &AskOpts, scratch: &Path) -> AskCommand {
    ask::ask_command(harness, "the prompt", opts, &StoreRoots::default(), scratch)
        .unwrap_or_else(|error| panic!("{harness}: {error}"))
}

fn refusal(harness: HarnessId, opts: &AskOpts) -> ask::AskError {
    ask::ask_command(
        harness,
        "the prompt",
        opts,
        &StoreRoots::default(),
        Path::new("unused"),
    )
    .expect_err("refused")
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| text.to_string()).collect()
}

fn opts() -> AskOpts {
    AskOpts::default()
}

// ------------------------------------------------------------------------------- reading answers

#[test]
fn claude_code_answer_is_read_from_its_json_result() {
    let answer = ask::parse_answer(
        HarnessId::ClaudeCode,
        &fixture(HarnessId::ClaudeCode, "reply.json"),
        None,
        &opts(),
    )
    .unwrap();
    assert_eq!(answer.text, "MOCK-REPLY 4 messages");
    assert_eq!(
        answer.session_id.as_deref(),
        Some("0e1c6c2f-4d9d-4b05-8272-fcdb639412c5")
    );
    // The model with the most output tokens in `modelUsage`.
    assert_eq!(answer.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(answer.provider, None);
    assert_eq!(answer.usage.input_tokens, Some(10));
    assert_eq!(answer.usage.output_tokens, Some(5));
    assert_eq!(answer.usage.cache_read_tokens, Some(0));
    assert_eq!(answer.usage.reasoning_tokens, Some(0));
    assert!((answer.usage.cost_usd.unwrap() - 0.00028).abs() < 1e-9);
}

#[test]
fn claude_code_error_result_is_a_failure_with_its_message() {
    // `is_error` with `subtype: success`: the API could not be reached.
    let error = ask::parse_answer(
        HarnessId::ClaudeCode,
        &fixture(HarnessId::ClaudeCode, "error.json"),
        None,
        &opts(),
    )
    .unwrap_err();
    assert!(error.contains("Connection refused"), "{error}");
    assert!(
        error.starts_with("Claude Code answered with an error: API Error"),
        "{error}"
    );
}

#[test]
fn claude_code_reads_the_result_line_among_stream_events_and_lists_errors() {
    let stdout = concat!(
        "{\"type\":\"system\",\"subtype\":\"init\"}\n",
        "{\"type\":\"result\",\"subtype\":\"error_max_turns\",\"is_error\":true,",
        "\"errors\":[\"too many turns\",{\"code\":7}]}\n"
    );
    let error = ask::parse_answer(HarnessId::ClaudeCode, stdout, None, &opts()).unwrap_err();
    assert_eq!(
        error,
        "Claude Code answered with an error (error_max_turns): too many turns; {\"code\":7}"
    );
    let none = ask::parse_answer(HarnessId::ClaudeCode, "not json", None, &opts()).unwrap_err();
    assert_eq!(none, "Claude Code printed no JSON result");
}

#[test]
fn codex_answer_is_read_from_its_events_and_its_output_file() {
    let stdout = fixture(HarnessId::Codex, "reply.jsonl");
    let answer = ask::parse_answer(HarnessId::Codex, &stdout, None, &opts()).unwrap();
    // The `error` item is a warning Codex goes on after: the run answered.
    assert_eq!(answer.text, "MOCK-REPLY 6 messages");
    assert_eq!(
        answer.session_id.as_deref(),
        Some("01a25647-3c81-7461-9a55-9ffea5444703")
    );
    assert_eq!(answer.usage.input_tokens, Some(20));
    assert_eq!(answer.usage.output_tokens, Some(10));
    assert_eq!(answer.usage.cache_read_tokens, Some(0));
    assert_eq!(answer.usage.reasoning_tokens, Some(0));
    assert_eq!(answer.usage.cost_usd, None);
    // What `-o` wrote is the answer: the whole last message, even when the events cut it.
    let from_file = ask::parse_answer(
        HarnessId::Codex,
        &stdout,
        Some("  the file's text\n"),
        &opts(),
    )
    .unwrap();
    assert_eq!(from_file.text, "the file's text");
    let blank = ask::parse_answer(HarnessId::Codex, &stdout, Some(" \n"), &opts()).unwrap();
    assert_eq!(blank.text, "MOCK-REPLY 6 messages");
}

#[test]
fn codex_failures_are_errors() {
    // The provider could not be reached: reconnect errors and no message.
    let error = ask::parse_answer(
        HarnessId::Codex,
        &fixture(HarnessId::Codex, "error.jsonl"),
        None,
        &opts(),
    )
    .unwrap_err();
    assert!(
        error.starts_with("Codex reported an error: Reconnecting"),
        "{error}"
    );
    let failed = concat!(
        "{\"type\":\"thread.started\",\"thread_id\":\"t1\"}\n",
        "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"partial\"}}\n",
        "{\"type\":\"turn.failed\",\"error\":{\"message\":\"quota exceeded\"}}\n"
    );
    assert_eq!(
        ask::parse_answer(HarnessId::Codex, failed, Some("partial"), &opts()).unwrap_err(),
        "Codex reported an error: quota exceeded"
    );
}

#[test]
fn codex_usage_is_summed_over_its_turns() {
    let stdout = concat!(
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":3,\"output_tokens\":1}}\n",
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":4,\"cached_input_tokens\":2,\"output_tokens\":5}}\n",
        "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"done\"}}\n"
    );
    let answer = ask::parse_answer(HarnessId::Codex, stdout, None, &opts()).unwrap();
    assert_eq!(answer.usage.input_tokens, Some(7));
    assert_eq!(answer.usage.output_tokens, Some(6));
    assert_eq!(answer.usage.cache_read_tokens, Some(2));
    assert_eq!(
        answer.usage.reasoning_tokens, None,
        "never reported: absent, not zero"
    );
}

#[test]
fn opencode_answer_is_the_text_of_its_last_step() {
    let answer = ask::parse_answer(
        HarnessId::OpenCode,
        &fixture(HarnessId::OpenCode, "reply.jsonl"),
        None,
        &opts(),
    )
    .unwrap();
    assert_eq!(answer.text, "MOCK-REPLY 4 messages");
    assert_eq!(
        answer.session_id.as_deref(),
        Some("ses_da9b8bb18ffeWX2vjGPC9EQTND")
    );
    assert_eq!(answer.usage.input_tokens, Some(10));
    assert_eq!(answer.usage.output_tokens, Some(5));
    assert_eq!(answer.usage.cache_read_tokens, Some(0));
    assert_eq!(answer.usage.reasoning_tokens, Some(0));
    assert_eq!(answer.usage.cost_usd, Some(0.0));
}

#[test]
fn opencode_keeps_to_its_own_session_and_its_last_step() {
    let event = |kind: &str, session: &str, part: &str| {
        format!("{{\"type\":\"{kind}\",\"sessionID\":\"{session}\",\"part\":{part}}}\n")
    };
    let stdout = [
        event("step_start", "ses_a", "{}"),
        event("text", "ses_a", "{\"text\":\"I will look.\"}"),
        event(
            "step_finish",
            "ses_a",
            "{\"tokens\":{\"input\":1,\"output\":2},\"cost\":0.5}",
        ),
        // A subagent's events carry its own session.
        event("text", "ses_sub", "{\"text\":\"the subagent's words\"}"),
        event("step_start", "ses_a", "{}"),
        event("text", "ses_a", "{\"text\":\"First part.\"}"),
        event("text", "ses_a", "{\"text\":\"Second part.\"}"),
        event(
            "step_finish",
            "ses_a",
            "{\"tokens\":{\"input\":3,\"output\":4},\"cost\":0.25}",
        ),
        // A last step that wrote nothing does not erase the answer.
        event("step_start", "ses_a", "{}"),
        event("step_finish", "ses_a", "{\"tokens\":{\"input\":1}}"),
    ]
    .concat();
    let answer = ask::parse_answer(HarnessId::OpenCode, &stdout, None, &opts()).unwrap();
    assert_eq!(answer.text, "First part.\n\nSecond part.");
    assert_eq!(answer.session_id.as_deref(), Some("ses_a"));
    assert_eq!(answer.usage.input_tokens, Some(5));
    assert_eq!(answer.usage.output_tokens, Some(6));
    assert_eq!(answer.usage.cost_usd, Some(0.75));
}

#[test]
fn opencode_error_event_is_a_failure() {
    let error = ask::parse_answer(
        HarnessId::OpenCode,
        &fixture(HarnessId::OpenCode, "error.jsonl"),
        None,
        &opts(),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "OpenCode reported an error: ECONNREFUSED: Unable to connect. Is the computer able to access the url?"
    );
    let nested = "{\"type\":\"error\",\"sessionID\":\"s\",\"error\":{\"name\":\"APIError\",\"data\":{\"message\":\"bad key\"}}}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::OpenCode, nested, None, &opts()).unwrap_err(),
        "OpenCode reported an error: bad key"
    );
}

#[test]
fn pi_answer_is_its_last_assistant_message() {
    let answer = ask::parse_answer(
        HarnessId::Pi,
        &fixture(HarnessId::Pi, "reply.jsonl"),
        None,
        &opts(),
    )
    .unwrap();
    assert_eq!(answer.text, "MOCK-REPLY 3 messages");
    assert_eq!(
        answer.session_id.as_deref(),
        Some("01a25647-52a0-75b2-a2e1-6a688db5fd38")
    );
    assert_eq!(answer.model.as_deref(), Some("mock-model"));
    assert_eq!(answer.provider.as_deref(), Some("mock"));
    assert_eq!(answer.usage.input_tokens, Some(10));
    assert_eq!(answer.usage.output_tokens, Some(5));
    assert_eq!(answer.usage.cache_read_tokens, Some(0));
    assert_eq!(answer.usage.cost_usd, Some(0.0));
}

#[test]
fn pi_error_stop_is_a_failure_with_its_message() {
    let error = ask::parse_answer(
        HarnessId::Pi,
        &fixture(HarnessId::Pi, "error.jsonl"),
        None,
        &opts(),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "Pi reported an error: Connection error.: connect ECONNREFUSED 127.0.0.1:45133"
    );
    let aborted = "{\"type\":\"message_end\",\"message\":{\"role\":\"assistant\",\"content\":[],\"stopReason\":\"aborted\"}}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::Pi, aborted, None, &opts()).unwrap_err(),
        "Pi's run was aborted"
    );
}

#[test]
fn pi_usage_counts_every_call_and_the_text_joins_its_parts() {
    let message = |text: &str, input: u64, cost: f64| {
        format!(
            "{{\"type\":\"message_end\",\"message\":{{\"role\":\"assistant\",\"provider\":\"p\",\"model\":\"m\",\"stopReason\":\"stop\",\"content\":[{{\"type\":\"thinking\",\"thinking\":\"hmm\"}},{{\"type\":\"text\",\"text\":\"{text}\"}},{{\"type\":\"text\",\"text\":\"!\"}}],\"usage\":{{\"input\":{input},\"output\":1,\"cacheRead\":2,\"cost\":{{\"total\":{cost}}}}}}}}}\n"
        )
    };
    let stdout = [
        "{\"type\":\"session\",\"id\":\"s1\"}\n".to_string(),
        message("calling a tool", 10, 0.5),
        "{\"type\":\"message_end\",\"message\":{\"role\":\"toolResult\",\"content\":[]}}\n".into(),
        message("done", 20, 0.25),
    ]
    .concat();
    let answer = ask::parse_answer(HarnessId::Pi, &stdout, None, &opts()).unwrap();
    assert_eq!(answer.text, "done!");
    assert_eq!(answer.session_id.as_deref(), Some("s1"));
    assert_eq!(answer.usage.input_tokens, Some(30));
    assert_eq!(answer.usage.cache_read_tokens, Some(4));
    assert_eq!(answer.usage.cost_usd, Some(0.75));
}

#[test]
fn hermes_answer_is_read_from_its_result() {
    let mut stdout = fixture(HarnessId::Hermes, "reply.jsonl");
    // What Hermes prints besides its events is not JSON, and is skipped.
    stdout.push_str("\nSession: local-4b82\n");
    let answer = ask::parse_answer(HarnessId::Hermes, &stdout, None, &opts()).unwrap();
    assert_eq!(answer.text, "MOCK-REPLY 4 messages");
    assert_eq!(
        answer.session_id.as_deref(),
        Some("local-4b82059ad64751286b3d31e6b5105730953efd84a1eeb2a262f00d1e050f1b19")
    );
    assert_eq!(answer.model.as_deref(), Some("mock-model"));
    assert_eq!(answer.usage.input_tokens, Some(20));
    assert_eq!(answer.usage.output_tokens, Some(10));
    assert_eq!(answer.usage.cache_read_tokens, Some(0));
}

#[test]
fn hermes_failures_are_errors() {
    // The provider could not be reached: Hermes printed its model and no result.
    let init = "{\"type\": \"system\", \"subtype\": \"init\", \"model\": \"mock-model\"}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::Hermes, init, None, &opts()).unwrap_err(),
        "Hermes printed no result"
    );
    let failed =
        "{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":0,\"error\":\"rate limited\"}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::Hermes, failed, None, &opts()).unwrap_err(),
        "Hermes reported an error: rate limited"
    );
    let code =
        "{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":3,\"error\":null,\"text\":\"\"}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::Hermes, code, None, &opts()).unwrap_err(),
        "Hermes ended the run with exit code 3"
    );
    // An empty or null error is no error.
    let fine = "{\"type\":\"text\",\"text\":\"hi\"}\n{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":0,\"error\":\"\"}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::Hermes, fine, None, &opts())
            .unwrap()
            .text,
        "hi"
    );
}

#[test]
fn deepseek_answer_is_read_from_its_final_event() {
    let answer = ask::parse_answer(
        HarnessId::DeepSeekHarness,
        &fixture(HarnessId::DeepSeekHarness, "reply.jsonl"),
        None,
        &opts(),
    )
    .unwrap();
    assert_eq!(answer.text, "MOCK-REPLY 4 messages");
    assert_eq!(
        answer.session_id.as_deref(),
        Some("session-f642b0ba-f1ff-473d-9fab-de98d198d555")
    );
    assert_eq!(answer.usage.input_tokens, Some(10));
    assert_eq!(answer.usage.output_tokens, Some(5));
}

#[test]
fn deepseek_failures_are_errors() {
    let error = ask::parse_answer(
        HarnessId::DeepSeekHarness,
        &fixture(HarnessId::DeepSeekHarness, "error.jsonl"),
        None,
        &opts(),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "DeepSeek Harness ended the run as error: Connection error.: connect ECONNREFUSED 127.0.0.1:45133"
    );
    let early = "{\"type\":\"error\",\"message\":\"unknown option '--patch'\"}\n";
    assert_eq!(
        ask::parse_answer(HarnessId::DeepSeekHarness, early, None, &opts()).unwrap_err(),
        "DeepSeek Harness reported an error: unknown option '--patch'"
    );
    assert_eq!(
        ask::parse_answer(
            HarnessId::DeepSeekHarness,
            "{\"type\":\"text\",\"text\":\"x\"}",
            None,
            &opts()
        )
        .unwrap_err(),
        "DeepSeek Harness printed no final event"
    );
}

#[test]
fn antigravity_answer_is_its_json_reply_in_the_conversation_asked_for() {
    let reply = "{\"conversation_id\":\"c1\",\"status\":\"SUCCESS\",\"response\":\"hello\"}";
    let answer = ask::parse_answer(HarnessId::Antigravity, reply, None, &opts()).unwrap();
    assert_eq!(answer.text, "hello");
    assert_eq!(answer.session_id.as_deref(), Some("c1"));
    let continued = AskOpts {
        session: Some("c1".into()),
        ..opts()
    };
    assert!(ask::parse_answer(HarnessId::Antigravity, reply, None, &continued).is_ok());
    // agy starts a new conversation for an id it does not find: that is not the one asked for.
    let elsewhere = AskOpts {
        session: Some("c0".into()),
        ..opts()
    };
    let error = ask::parse_answer(HarnessId::Antigravity, reply, None, &elsewhere).unwrap_err();
    assert!(error.contains("not c0"), "{error}");
    let failed = "{\"conversation_id\":\"c1\",\"status\":\"ERROR\",\"response\":\"quota\"}";
    assert_eq!(
        ask::parse_answer(HarnessId::Antigravity, failed, None, &opts()).unwrap_err(),
        "agy answered with status ERROR: quota"
    );
    assert!(ask::parse_answer(HarnessId::Antigravity, "plain words", None, &opts()).is_err());
}

// ------------------------------------------------------------------------------ building commands

#[test]
fn claude_code_command_reads_the_prompt_on_stdin() {
    let dir = scratch("ask-claude-command");
    let plain = command(HarnessId::ClaudeCode, &opts(), &dir);
    assert_eq!(plain.args, strings(&["-p", "--output-format", "json"]));
    assert_eq!(plain.stdin.as_deref(), Some("the prompt"));
    assert_eq!(plain.output_file, None);
    let all = AskOpts {
        model: Some("sonnet".into()),
        effort: Some("high".into()),
        session: Some("0e1c6c2f-4d9d-4b05-8272-fcdb639412c5".into()),
        ephemeral: true,
        no_tools: true,
        extra_args: strings(&["--max-turns", "3"]),
        ..opts()
    };
    assert_eq!(
        command(HarnessId::ClaudeCode, &all, &dir).args,
        strings(&[
            "-p",
            // First: `--tools` takes several values, and would swallow an option after it.
            "--tools",
            "",
            "--output-format",
            "json",
            "--model",
            "sonnet",
            "--effort",
            "high",
            "--resume",
            "0e1c6c2f-4d9d-4b05-8272-fcdb639412c5",
            "--no-session-persistence",
            "--max-turns",
            "3",
        ])
    );
    let provider = AskOpts {
        provider: Some("bedrock".into()),
        ..opts()
    };
    assert_eq!(
        refusal(HarnessId::ClaudeCode, &provider).kind,
        ErrorKind::Unsupported
    );
}

#[test]
fn codex_command_continues_resumes_or_forks() {
    let dir = scratch("ask-codex-command");
    let last = dir.join("last-message.txt").display().to_string();
    let plain = command(HarnessId::Codex, &opts(), &dir);
    assert_eq!(
        plain.args,
        strings(&["exec", "--json", "--skip-git-repo-check", "-o", &last, "-"])
    );
    assert_eq!(plain.output_file, Some(dir.join("last-message.txt")));
    assert_eq!(plain.stdin.as_deref(), Some("the prompt"));

    let resumed = AskOpts {
        session: Some("t1".into()),
        model: Some("gpt-6.2-sol".into()),
        extra_args: strings(&["-c", "sandbox_mode=\"read-only\""]),
        ..opts()
    };
    assert_eq!(
        command(HarnessId::Codex, &resumed, &dir).args,
        strings(&[
            "exec",
            "resume",
            "--json",
            "--skip-git-repo-check",
            "-o",
            &last,
            "-m",
            "gpt-6.2-sol",
            "-c",
            "sandbox_mode=\"read-only\"",
            "t1",
            "-",
        ])
    );
    // `exec resume --ephemeral` still appends to the rollout: an ephemeral continuation forks.
    let forked = AskOpts {
        session: Some("t1".into()),
        ephemeral: true,
        ..opts()
    };
    assert_eq!(
        command(HarnessId::Codex, &forked, &dir).args,
        strings(&[
            "exec",
            "fork",
            "--json",
            "--skip-git-repo-check",
            "-o",
            &last,
            "--ephemeral",
            "t1",
            "-",
        ])
    );
}

#[test]
fn codex_provider_and_effort_are_toml_strings() {
    let dir = scratch("ask-codex-toml");
    let quoted = AskOpts {
        provider: Some("my\"lab".into()),
        effort: Some("xhigh".into()),
        ..opts()
    };
    let args = command(HarnessId::Codex, &quoted, &dir).args;
    let configs: Vec<&String> = args
        .iter()
        .zip(args.iter().skip(1))
        .filter(|(flag, _)| *flag == "-c")
        .map(|(_, value)| value)
        .collect();
    assert_eq!(
        configs,
        [
            // A literal string where the value allows one: no escape to get wrong.
            r#"model_provider='my"lab'"#,
            r#"model_reasoning_effort="xhigh""#
        ]
    );
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let error = refusal(HarnessId::Codex, &no_tools);
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(error.message.contains("sandbox_mode"), "{}", error.message);
}

#[test]
fn opencode_command_names_a_model_with_its_provider_and_variant() {
    let dir = scratch("ask-opencode-command");
    let plain = command(HarnessId::OpenCode, &opts(), &dir);
    assert_eq!(
        plain.args,
        strings(&["run", "--standalone", "--format", "json"])
    );
    assert!(plain.env.is_empty());
    let all = AskOpts {
        model: Some("claude-haiku-5-5".into()),
        provider: Some("anthropic".into()),
        effort: Some("high".into()),
        session: Some("ses_1".into()),
        ephemeral: true,
        no_tools: true,
        extra_args: strings(&["--agent", "plan"]),
        ..opts()
    };
    let built = command(HarnessId::OpenCode, &all, &dir);
    assert_eq!(
        built.args,
        strings(&[
            "run",
            "--standalone",
            "--format",
            "json",
            "--session",
            "ses_1",
            "--fork",
            "-m",
            "anthropic/claude-haiku-5-5#high",
            "--agent",
            "plan",
        ])
    );
    assert_eq!(
        built.env,
        [(
            "OPENCODE_CONFIG_CONTENT".to_string(),
            "{\"permission\":{\"*\":\"deny\"}}".to_string()
        )]
    );
    // A model that names its own variant takes no effort; a provider or an effort needs a model.
    let variant = AskOpts {
        model: Some("openai/gpt-6#low".into()),
        effort: Some("high".into()),
        ..opts()
    };
    assert_eq!(
        refusal(HarnessId::OpenCode, &variant).kind,
        ErrorKind::Invalid
    );
    for lone in [
        AskOpts {
            provider: Some("openai".into()),
            ..opts()
        },
        AskOpts {
            effort: Some("high".into()),
            ..opts()
        },
    ] {
        assert_eq!(refusal(HarnessId::OpenCode, &lone).kind, ErrorKind::Invalid);
    }
}

#[test]
fn pi_command_chooses_a_model_thinking_and_no_session() {
    let dir = scratch("ask-pi-command");
    let plain = command(HarnessId::Pi, &opts(), &dir);
    assert_eq!(plain.args, strings(&["-p", "--mode", "json"]));
    let all = AskOpts {
        model: Some("mock-two".into()),
        provider: Some("mock".into()),
        effort: Some("high".into()),
        no_tools: true,
        ephemeral: true,
        extra_args: strings(&["--verbose"]),
        ..opts()
    };
    assert_eq!(
        command(HarnessId::Pi, &all, &dir).args,
        strings(&[
            "-p",
            "--mode",
            "json",
            "--provider",
            "mock",
            "--model",
            "mock-two",
            "--thinking",
            "high",
            "--no-tools",
            "--no-session",
            "--verbose",
        ])
    );
    let continued = AskOpts {
        session: Some("01a25647".into()),
        ..opts()
    };
    assert_eq!(
        command(HarnessId::Pi, &continued, &dir).args,
        strings(&["-p", "--mode", "json", "--session", "01a25647"])
    );
    let provider = AskOpts {
        provider: Some("mock".into()),
        ..opts()
    };
    assert_eq!(refusal(HarnessId::Pi, &provider).kind, ErrorKind::Invalid);
}

/// An ephemeral continuation forks the session's file into the run's own folder, which goes with
/// the run: Pi finds a session by id only in the folder it is given, so the id becomes a path.
#[test]
fn pi_ephemeral_continuation_forks_the_session_file_into_the_run() {
    let dir = scratch("ask-pi-fork");
    let id = support::stage_fixture(HarnessId::Pi, &dir);
    let roots = support::roots(&dir);
    let run = dir.join("run");
    let forked = AskOpts {
        session: Some(id.clone()),
        ephemeral: true,
        ..opts()
    };
    let built = ask::ask_command(HarnessId::Pi, "q", &forked, &roots, &run).unwrap();
    let at = built.args.iter().position(|arg| arg == "--fork").unwrap();
    let file = PathBuf::from(&built.args[at + 1]);
    assert!(file.is_file(), "{}", file.display());
    assert!(file.starts_with(dir.join("home")), "{}", file.display());
    assert_eq!(
        built.args[at + 2..at + 4],
        [
            "--session-dir".to_string(),
            run.join("sessions").display().to_string()
        ]
    );
    // A path is taken as it is.
    let by_path = AskOpts {
        session: Some(file.display().to_string()),
        ephemeral: true,
        ..opts()
    };
    let built =
        ask::ask_command(HarnessId::Pi, "q", &by_path, &StoreRoots::default(), &run).unwrap();
    assert_eq!(built.args[at + 1], file.display().to_string());
    // An id with no session is refused before Pi starts.
    let missing = AskOpts {
        session: Some("no-such-session".into()),
        ephemeral: true,
        ..opts()
    };
    let error = ask::ask_command(HarnessId::Pi, "q", &missing, &roots, &run).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Invalid);
}

#[test]
fn hermes_command_is_one_turn_read_from_stdin() {
    let dir = scratch("ask-hermes-command");
    let all = AskOpts {
        model: Some("mock-model".into()),
        provider: Some("custom".into()),
        effort: Some("high".into()),
        session: Some("local-1".into()),
        extra_args: strings(&["--base-url", "http://127.0.0.1:1/v1"]),
        ..opts()
    };
    assert_eq!(
        command(HarnessId::Hermes, &all, &dir).args,
        strings(&[
            "chat",
            "-Q",
            "--oneshot",
            "--query-file",
            "-",
            "--format",
            "stream-json",
            "-m",
            "mock-model",
            "--provider",
            "custom",
            "--reasoning",
            "high",
            "--resume",
            "local-1",
            "--base-url",
            "http://127.0.0.1:1/v1",
        ])
    );
    for refused in [
        AskOpts {
            ephemeral: true,
            ..opts()
        },
        AskOpts {
            no_tools: true,
            ..opts()
        },
    ] {
        assert_eq!(
            refusal(HarnessId::Hermes, &refused).kind,
            ErrorKind::Unsupported
        );
    }
}

#[test]
fn deepseek_model_goes_in_a_patch_after_the_callers_own() {
    let dir = scratch("ask-dsh-command");
    let model = AskOpts {
        model: Some("mock\"model: {x}".into()),
        provider: Some("mock".into()),
        session: Some("session-1".into()),
        extra_args: strings(&[
            "--patch",
            "mine.yml",
            "--approval-policy",
            "never",
            "--patch=two.yml",
        ]),
        ..opts()
    };
    let built = command(HarnessId::DeepSeekHarness, &model, &dir);
    let patch = dir.join("model.patch.yml");
    assert_eq!(
        built.args,
        strings(&[
            "--profile",
            "headless",
            // The launcher's options come before the app's first one.
            "--patch",
            "mine.yml",
            "--patch=two.yml",
            "--patch",
            &patch.display().to_string(),
            "--json",
            "--session-id",
            "session-1",
            "--approval-policy",
            "never",
            "-",
        ])
    );
    // The values are JSON strings, YAML's double-quoted scalars: nothing breaks out of them.
    assert_eq!(
        built.files,
        [(
            patch,
            "- id: agent-default-model\n  config:\n    provider: \"mock\"\n    model: \"mock\\\"model: {x}\"\n".to_string()
        )]
    );
    let plain = command(HarnessId::DeepSeekHarness, &opts(), &dir);
    assert_eq!(
        plain.args,
        strings(&["--profile", "headless", "--json", "-"])
    );
    assert!(plain.files.is_empty());
    for (refused, kind) in [
        (
            AskOpts {
                model: Some("m".into()),
                ..opts()
            },
            ErrorKind::Invalid,
        ),
        (
            AskOpts {
                provider: Some("p".into()),
                ..opts()
            },
            ErrorKind::Invalid,
        ),
        (
            AskOpts {
                effort: Some("high".into()),
                ..opts()
            },
            ErrorKind::Unsupported,
        ),
        (
            AskOpts {
                ephemeral: true,
                ..opts()
            },
            ErrorKind::Unsupported,
        ),
        (
            AskOpts {
                no_tools: true,
                ..opts()
            },
            ErrorKind::Unsupported,
        ),
    ] {
        assert_eq!(
            refusal(HarnessId::DeepSeekHarness, &refused).kind,
            kind,
            "{refused:?}"
        );
    }
}

#[test]
fn antigravity_takes_the_prompt_as_the_argument_of_p() {
    let dir = scratch("ask-agy-command");
    let continued = AskOpts {
        session: Some("c1".into()),
        extra_args: strings(&["--approval-mode", "plan"]),
        ..opts()
    };
    let built = command(HarnessId::Antigravity, &continued, &dir);
    assert_eq!(
        built.args,
        strings(&[
            "--conversation",
            "c1",
            "--output-format",
            "json",
            "--approval-mode",
            "plan",
            "-p",
            "the prompt",
        ])
    );
    assert_eq!(built.stdin, None);
    for refused in [
        AskOpts {
            model: Some("m".into()),
            ..opts()
        },
        AskOpts {
            effort: Some("high".into()),
            ..opts()
        },
        AskOpts {
            ephemeral: true,
            ..opts()
        },
        AskOpts {
            no_tools: true,
            ..opts()
        },
    ] {
        assert_eq!(
            refusal(HarnessId::Antigravity, &refused).kind,
            ErrorKind::Unsupported
        );
    }
    // A prompt that starts with '-' would be read as an option.
    let dash = ask::ask_command(
        HarnessId::Antigravity,
        "-rf everything",
        &opts(),
        &StoreRoots::default(),
        &dir,
    )
    .unwrap_err();
    assert_eq!(dash.kind, ErrorKind::Invalid);
}

/// A `.cmd` launcher cannot pass an arbitrary argument intact: a prompt given as one must be a
/// plain line there. The check is on the launcher's name, so it holds on every platform.
#[test]
fn a_batch_launcher_takes_only_a_plain_prompt_as_an_argument() {
    let dir = scratch("ask-agy-batch");
    let batch = AskOpts {
        exe: Some("C:\\tools\\agy.cmd".into()),
        ..opts()
    };
    let unsafe_prompt = ask::ask_command(
        HarnessId::Antigravity,
        "line one\nline \"two\" & more",
        &batch,
        &StoreRoots::default(),
        &dir,
    )
    .unwrap_err();
    assert_eq!(unsafe_prompt.kind, ErrorKind::Unsupported);
    assert!(
        unsafe_prompt.message.contains("batch launcher"),
        "{}",
        unsafe_prompt.message
    );
    assert!(
        ask::ask_command(
            HarnessId::Antigravity,
            "Say hi, please.",
            &batch,
            &StoreRoots::default(),
            &dir
        )
        .is_ok()
    );
    // The harnesses that read stdin take any prompt through a batch launcher.
    let pi = AskOpts {
        exe: Some("C:\\npm\\pi.cmd".into()),
        ..opts()
    };
    let built = ask::ask_command(
        HarnessId::Pi,
        "line one\nline \"two\" & more",
        &pi,
        &StoreRoots::default(),
        &dir,
    )
    .unwrap();
    assert_eq!(
        built.stdin.as_deref(),
        Some("line one\nline \"two\" & more")
    );
}

#[test]
fn harnesses_without_a_headless_run_cannot_be_asked() {
    for harness in [HarnessId::AntigravityIde, HarnessId::VsCodeCopilot] {
        let error = refusal(harness, &opts());
        assert_eq!(error.kind, ErrorKind::Unsupported, "{harness}");
        assert_eq!(error.exit_code(), 2);
        assert!(
            error.message.contains("cannot be asked"),
            "{}",
            error.message
        );
        // `ask` refuses it the same way, and starts nothing.
        let asked = ask::ask(harness, "hi", &StoreRoots::default(), &opts()).unwrap_err();
        assert_eq!(asked.kind, ErrorKind::Unsupported);
    }
}

#[test]
fn every_harness_that_can_be_asked_builds_a_command() {
    let dir = scratch("ask-every-command");
    for harness in HarnessId::ALL {
        let adapter = mukade::harnesses::get(harness);
        let built = ask::ask_command(harness, "hi", &opts(), &StoreRoots::default(), &dir);
        assert_eq!(adapter.can_ask(), built.is_ok(), "{harness}: {built:?}");
        if let Ok(built) = built {
            // The prompt is never an option, and goes where the harness reads it.
            assert!(
                built.stdin.as_deref() == Some("hi")
                    || built.args.last().map(String::as_str) == Some("hi"),
                "{harness}: {built:?}"
            );
        }
    }
}

// ------------------------------------------------------------------------- what is refused early

/// What the caller asked for is checked before any harness starts: a value that would be read as
/// an option, a control character, a folder that is not there.
#[test]
fn malformed_options_are_refused_before_anything_starts() {
    let dir = scratch("ask-checks");
    let marker = dir.join("started");
    let launcher = support::launcher(
        &dir.join("bin"),
        "pi",
        &format!("type nul > \"{}\"", marker.display()),
        &format!("touch '{}'", marker.display()),
    );
    let base = AskOpts {
        exe: Some(launcher.display().to_string()),
        ..opts()
    };
    let cases: Vec<(&str, AskOpts)> = vec![
        ("", base.clone()),
        ("   \n", base.clone()),
        ("nul\0byte", base.clone()),
        (
            "hi",
            AskOpts {
                model: Some("--help".into()),
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                model: Some(String::new()),
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                provider: Some("a\nb".into()),
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                session: Some("-x".into()),
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                effort: Some("high; rm".into()),
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                extra_args: vec!["a\0b".into()],
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                cwd: Some(dir.join("no-such-folder")),
                ..base.clone()
            },
        ),
        (
            "hi",
            AskOpts {
                timeout: std::time::Duration::ZERO,
                ..base.clone()
            },
        ),
    ];
    for (prompt, case) in cases {
        let error = ask::ask(HarnessId::Pi, prompt, &StoreRoots::default(), &case).unwrap_err();
        assert_eq!(
            error.kind,
            ErrorKind::Invalid,
            "{prompt:?} {case:?}: {error}"
        );
        assert_eq!(error.exit_code(), 2);
        assert!(!marker.exists(), "nothing starts: {prompt:?} {case:?}");
    }
}

// ----------------------------------------------------------------------------------------- runs

/// Runs against fake launchers that record what they were given. Shell scripts: the Windows
/// launchers (`.cmd`) cannot read stdin intact, which is why the real harnesses' own binaries are
/// what the live record proves there.
#[cfg(unix)]
mod run {
    use super::*;
    use mukade::ask::AskReply;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// The runs share mukade's temporary folder: one at a time, so each can check what it left.
    static RUNS: Mutex<()> = Mutex::new(());

    /// A fake harness: `--version` answers `9.8.7`; any other call records its arguments (one per
    /// line), its folder and its environment as `<record>/<what>.<n>`, then runs `body`.
    pub(super) fn fake(dir: &Path, name: &str, body: &str) -> PathBuf {
        let record = dir.join("record");
        std::fs::create_dir_all(&record).unwrap();
        let script = format!(
            "R='{record}'\n\
             if [ \"$1\" = --version ]; then echo \"{name} 9.8.7\"; exit 0; fi\n\
             n=$(cat \"$R/n\" 2>/dev/null || echo 0); n=$((n+1)); echo $n > \"$R/n\"\n\
             printf '%s\\n' \"$@\" > \"$R/args.$n\"\n\
             pwd > \"$R/cwd.$n\"\n\
             env > \"$R/env.$n\"\n\
             {body}",
            record = record.display()
        );
        support::launcher(&dir.join("bin"), name, "exit /b 1", &script)
    }

    pub(super) fn recorded(dir: &Path, what: &str, n: usize) -> String {
        std::fs::read_to_string(dir.join("record").join(format!("{what}.{n}"))).unwrap_or_default()
    }

    pub(super) fn calls(dir: &Path) -> usize {
        std::fs::read_to_string(dir.join("record").join("n"))
            .ok()
            .and_then(|n| n.trim().parse().ok())
            .unwrap_or(0)
    }

    pub(super) fn args(dir: &Path, n: usize) -> Vec<String> {
        recorded(dir, "args", n)
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Print a fixture, keeping what came in on stdin.
    fn answering(dir: &Path, harness: HarnessId, file: &str) -> String {
        let fixture_file = dir.join(file);
        std::fs::write(&fixture_file, fixture(harness, file)).unwrap();
        format!("cat > \"$R/stdin.$n\"\ncat '{}'", fixture_file.display())
    }

    fn ask_with(
        harness: HarnessId,
        prompt: &str,
        opts: &AskOpts,
    ) -> Result<AskReply, ask::AskError> {
        ask::ask(harness, prompt, &StoreRoots::default(), opts)
    }

    fn with_exe(exe: &Path) -> AskOpts {
        AskOpts {
            exe: Some(exe.display().to_string()),
            ..AskOpts::default()
        }
    }

    /// This process's run folders under `mukade-data/tmp`.
    fn own_runs() -> Vec<String> {
        let prefix = format!("ask-{}-", std::process::id());
        std::fs::read_dir(mukade::portable::temp_dir().unwrap())
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| name.starts_with(&prefix))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A prompt no shell, launcher or argument list would pass intact.
    const AWKWARD: &str =
        "Line one\n- Say \"hi\" & done $HOME `x` 'q' \\ %PATH% ^! <>|\n\tend é 漢字 🦀\n";

    #[test]
    fn each_harness_gets_the_prompt_intact_on_stdin_and_its_answer_is_read() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let cases = [
            (
                HarnessId::ClaudeCode,
                "claude",
                "reply.json",
                "MOCK-REPLY 4 messages",
                "0e1c6c2f-4d9d-4b05-8272-fcdb639412c5",
            ),
            (
                HarnessId::Codex,
                "codex",
                "reply.jsonl",
                "MOCK-REPLY 6 messages",
                "01a25647-3c81-7461-9a55-9ffea5444703",
            ),
            (
                HarnessId::OpenCode,
                "opencode",
                "reply.jsonl",
                "MOCK-REPLY 4 messages",
                "ses_da9b8bb18ffeWX2vjGPC9EQTND",
            ),
            (
                HarnessId::Pi,
                "pi",
                "reply.jsonl",
                "MOCK-REPLY 3 messages",
                "01a25647-52a0-75b2-a2e1-6a688db5fd38",
            ),
            (
                HarnessId::Hermes,
                "hermes",
                "reply.jsonl",
                "MOCK-REPLY 4 messages",
                "local-4b82059ad64751286b3d31e6b5105730953efd84a1eeb2a262f00d1e050f1b19",
            ),
            (
                HarnessId::DeepSeekHarness,
                "dsh",
                "reply.jsonl",
                "MOCK-REPLY 4 messages",
                "session-f642b0ba-f1ff-473d-9fab-de98d198d555",
            ),
        ];
        for (harness, name, file, text, session) in cases {
            let dir = scratch(&format!("ask-run-{name}"));
            let exe = fake(&dir, name, &answering(&dir, harness, file));
            let reply = ask_with(harness, AWKWARD, &with_exe(&exe))
                .unwrap_or_else(|e| panic!("{harness}: {e}"));
            assert_eq!(reply.text, text, "{harness}");
            assert_eq!(reply.session_id.as_deref(), Some(session), "{harness}");
            assert_eq!(reply.harness, harness);
            assert_eq!(reply.harness_version.as_deref(), Some("9.8.7"), "{harness}");
            assert!(!reply.ephemeral);
            assert!(
                reply
                    .usage
                    .as_ref()
                    .is_some_and(|usage| usage.input_tokens.is_some()),
                "{harness}"
            );
            assert_eq!(reply.leftover, None);
            assert_eq!(
                recorded(&dir, "stdin", 1),
                AWKWARD,
                "{harness}: the prompt on stdin, byte for byte"
            );
            assert!(
                !args(&dir, 1).iter().any(|arg| arg.contains("Line one")),
                "{harness}: never an argument"
            );
        }
        assert_eq!(
            own_runs(),
            Vec::<String>::new(),
            "every run folder is removed"
        );
    }

    #[test]
    fn a_long_prompt_reaches_the_harness_whole() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-long");
        let exe = fake(&dir, "pi", &answering(&dir, HarnessId::Pi, "reply.jsonl"));
        // Larger than a pipe's buffer: written while the harness reads.
        let prompt = "0123456789abcdef\n".repeat(64 * 1024);
        ask_with(HarnessId::Pi, &prompt, &with_exe(&exe)).unwrap();
        assert_eq!(recorded(&dir, "stdin", 1), prompt);
    }

    #[test]
    fn the_reply_says_what_was_asked_and_what_the_harness_reported() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-reported");
        let exe = fake(&dir, "pi", &answering(&dir, HarnessId::Pi, "reply.jsonl"));
        let opts = AskOpts {
            model: Some("mock-model".into()),
            provider: Some("mock".into()),
            ..with_exe(&exe)
        };
        let reply = ask_with(HarnessId::Pi, "hi", &opts).unwrap();
        assert_eq!(reply.model.as_deref(), Some("mock-model"));
        assert_eq!(reply.provider.as_deref(), Some("mock"));
        assert_eq!(reply.reported_model.as_deref(), Some("mock-model"));
        assert_eq!(reply.reported_provider.as_deref(), Some("mock"));
        let json = serde_json::to_value(&reply).unwrap();
        assert_eq!(json["harness"], "pi");
        assert_eq!(json["usage"]["input_tokens"], 10);
        assert!(
            json["usage"].get("reasoning_tokens").is_none(),
            "absent, not zero: {json}"
        );
        assert!(json["duration_ms"].is_u64());
    }

    #[test]
    fn codex_answer_is_the_file_it_was_told_to_write() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-codex-file");
        let body = format!(
            "{}\nprev=\nfor a in \"$@\"; do if [ \"$prev\" = -o ]; then printf 'the whole last message' > \"$a\"; fi; prev=$a; done",
            answering(&dir, HarnessId::Codex, "reply.jsonl")
        );
        let exe = fake(&dir, "codex", &body);
        let reply = ask_with(HarnessId::Codex, "hi", &with_exe(&exe)).unwrap();
        assert_eq!(reply.text, "the whole last message");
        let args = args(&dir, 1);
        let file = &args[args.iter().position(|arg| arg == "-o").unwrap() + 1];
        assert!(
            !Path::new(file).exists(),
            "the run folder goes with the run"
        );
    }

    #[test]
    fn the_harness_runs_in_the_folder_asked_for_with_its_store_and_variables() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-env");
        let exe = fake(
            &dir,
            "opencode",
            &answering(&dir, HarnessId::OpenCode, "reply.jsonl"),
        );
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let roots = StoreRoots {
            opencode_db: Some(dir.join("home").join("opencode.db")),
            ..StoreRoots::default()
        };
        let opts = AskOpts {
            cwd: Some(work.clone()),
            no_tools: true,
            model: Some("mock/mock-model".into()),
            ..with_exe(&exe)
        };
        ask::ask(HarnessId::OpenCode, "hi", &roots, &opts).unwrap();
        assert_eq!(
            Path::new(recorded(&dir, "cwd", 1).trim())
                .canonicalize()
                .unwrap(),
            work.canonicalize().unwrap()
        );
        let env = recorded(&dir, "env", 1);
        assert!(
            env.lines()
                .any(|line| line == "OPENCODE_CONFIG_CONTENT={\"permission\":{\"*\":\"deny\"}}"),
            "{env}"
        );
        assert!(
            env.lines().any(|line| line
                == format!(
                    "OPENCODE_DB={}",
                    dir.join("home").join("opencode.db").display()
                )),
            "{env}"
        );
    }

    #[test]
    fn deepseek_reads_the_model_patch_while_it_runs() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-dsh-patch");
        // The last `--patch` is mukade's: keep what it holds.
        let body = format!(
            "{}\nprev=\nfor a in \"$@\"; do if [ \"$prev\" = --patch ]; then cp \"$a\" \"$R/patch\"; fi; prev=$a; done",
            answering(&dir, HarnessId::DeepSeekHarness, "reply.jsonl")
        );
        let exe = fake(&dir, "dsh", &body);
        let opts = AskOpts {
            model: Some("mock-two".into()),
            provider: Some("mock".into()),
            ..with_exe(&exe)
        };
        ask_with(HarnessId::DeepSeekHarness, "hi", &opts).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("record").join("patch")).unwrap(),
            "- id: agent-default-model\n  config:\n    provider: \"mock\"\n    model: \"mock-two\"\n"
        );
    }

    #[test]
    fn antigravity_gets_the_prompt_as_its_last_argument_and_no_stdin() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-agy");
        let exe = fake(
            &dir,
            "agy",
            "cat > \"$R/stdin.$n\"\necho '{\"conversation_id\":\"c9\",\"status\":\"SUCCESS\",\"response\":\"hello there\"}'",
        );
        let reply = ask_with(HarnessId::Antigravity, "Say \"hi\" & bye", &with_exe(&exe)).unwrap();
        assert_eq!(reply.text, "hello there");
        assert_eq!(reply.session_id.as_deref(), Some("c9"));
        assert_eq!(
            args(&dir, 1),
            strings(&["--output-format", "json", "-p", "Say \"hi\" & bye"])
        );
        assert_eq!(
            recorded(&dir, "stdin", 1),
            "",
            "stdin is empty, never the caller's"
        );
    }

    #[test]
    fn a_run_that_exits_with_an_error_says_why() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-failed");
        let error_file = dir.join("error.jsonl");
        std::fs::write(&error_file, fixture(HarnessId::OpenCode, "error.jsonl")).unwrap();
        let exe = fake(
            &dir,
            "opencode",
            &format!(
                "cat '{}'\necho 'the provider is down' >&2\nexit 1",
                error_file.display()
            ),
        );
        let error = ask_with(HarnessId::OpenCode, "hi", &with_exe(&exe)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Failed);
        assert_eq!(error.exit_code(), 4);
        assert!(
            error
                .message
                .contains("run --standalone --format json exited with"),
            "{}",
            error.message
        );
        assert!(
            error
                .message
                .contains("OpenCode reported an error: ECONNREFUSED"),
            "{}",
            error.message
        );
        assert!(
            error.message.contains("(the provider is down)"),
            "{}",
            error.message
        );
        assert!(
            !error.message.contains("hi\n"),
            "the prompt is not repeated"
        );

        let silent = fake(
            &dir.join("silent"),
            "pi",
            "echo 'no such model' >&2\nexit 3",
        );
        let error = ask_with(HarnessId::Pi, "hi", &with_exe(&silent)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Failed);
        assert!(
            error
                .message
                .ends_with("exited with exit status: 3: no such model"),
            "{}",
            error.message
        );
    }

    #[test]
    fn a_run_that_exits_cleanly_without_an_answer_is_an_error() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-no-answer");
        let garbage = fake(
            &dir.join("garbage"),
            "hermes",
            "echo 'Session: x'\necho 'not an event' >&2",
        );
        let error = ask_with(HarnessId::Hermes, "hi", &with_exe(&garbage)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Answer);
        assert_eq!(error.exit_code(), 4);
        assert!(
            error
                .message
                .ends_with("Hermes printed no result (not an event)"),
            "{}",
            error.message
        );

        let empty = fake(
            &dir.join("empty"),
            "hermes",
            "echo '{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":0,\"text\":\"  \"}'",
        );
        let error = ask_with(HarnessId::Hermes, "hi", &with_exe(&empty)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Answer);
        assert!(
            error.message.ends_with("the harness returned no answer"),
            "{}",
            error.message
        );
    }

    #[test]
    fn a_run_past_its_deadline_is_stopped() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-timeout");
        let exe = fake(
            &dir,
            "pi",
            "echo $$ > \"$R/pid\"\nsleep 30 &\necho $! > \"$R/child\"\nwait",
        );
        let started = Instant::now();
        let opts = AskOpts {
            timeout: Duration::from_secs(1),
            ..with_exe(&exe)
        };
        let error = ask_with(HarnessId::Pi, "hi", &opts).unwrap_err();
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(error.kind, ErrorKind::Timeout);
        assert_eq!(error.exit_code(), 4);
        assert!(
            error.message.ends_with("did not finish within 1 s"),
            "{}",
            error.message
        );
        // The launcher and what it started are stopped, not left running.
        for what in ["pid", "child"] {
            let pid = std::fs::read_to_string(dir.join("record").join(what)).unwrap();
            let gone = (0..100).any(|_| {
                let alive = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
                    .is_ok_and(|stat| !stat.contains(") Z "));
                if alive {
                    std::thread::sleep(Duration::from_millis(50));
                }
                !alive
            });
            assert!(gone, "{what} {} still runs", pid.trim());
        }
        assert_eq!(own_runs(), Vec::<String>::new());
    }

    #[test]
    fn a_harness_that_is_not_there_is_a_spawn_error() {
        let dir = scratch("ask-run-missing");
        let opts = AskOpts {
            exe: Some(dir.join("no-such-harness").display().to_string()),
            ..AskOpts::default()
        };
        let error = ask_with(HarnessId::Codex, "hi", &opts).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Spawn);
        assert_eq!(error.exit_code(), 4);
    }

    /// A fake OpenCode whose run prints `events`, and whose `session delete` exits with `delete`.
    fn opencode(dir: &Path, events: &str, delete: i32) -> PathBuf {
        let file = dir.join("events.jsonl");
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(&file, events).unwrap();
        fake(
            dir,
            "opencode",
            &format!(
                "if [ \"$1\" = session ]; then exit {delete}; fi\ncat > \"$R/stdin.$n\"\ncat '{}'",
                file.display()
            ),
        )
    }

    fn events(session: &str) -> String {
        format!(
            "{{\"type\":\"step_start\",\"sessionID\":\"{session}\",\"part\":{{}}}}\n\
             {{\"type\":\"text\",\"sessionID\":\"{session}\",\"part\":{{\"text\":\"answer\"}}}}\n"
        )
    }

    #[test]
    fn opencode_ephemeral_run_deletes_the_session_it_made() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-oc-ephemeral");
        let exe = opencode(&dir, &events("ses_new"), 0);
        let opts = AskOpts {
            ephemeral: true,
            ..with_exe(&exe)
        };
        let reply = ask_with(HarnessId::OpenCode, "hi", &opts).unwrap();
        assert_eq!(reply.text, "answer");
        assert_eq!(reply.session_id, None, "an ephemeral run names no session");
        assert!(reply.ephemeral);
        assert_eq!(reply.leftover, None);
        assert_eq!(calls(&dir), 2);
        assert_eq!(
            args(&dir, 2),
            strings(&["session", "delete", "ses_new", "--standalone"])
        );
    }

    #[test]
    fn opencode_ephemeral_continuation_deletes_its_fork_and_never_the_session() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-oc-fork");
        let exe = opencode(&dir, &events("ses_fork"), 0);
        let opts = AskOpts {
            ephemeral: true,
            session: Some("ses_old".into()),
            ..with_exe(&exe)
        };
        ask_with(HarnessId::OpenCode, "hi", &opts).unwrap();
        assert_eq!(
            args(&dir, 1)[4..7],
            strings(&["--session", "ses_old", "--fork"])
        );
        assert_eq!(
            args(&dir, 2),
            strings(&["session", "delete", "ses_fork", "--standalone"])
        );

        // An OpenCode that answered in the session itself (no fork): nothing is deleted.
        let same = dir.join("same");
        let exe = opencode(&same, &events("ses_old"), 0);
        let opts = AskOpts {
            exe: Some(exe.display().to_string()),
            ..opts
        };
        ask_with(HarnessId::OpenCode, "hi", &opts).unwrap();
        assert_eq!(calls(&same), 1);
    }

    #[test]
    fn opencode_session_that_cannot_be_deleted_is_named_with_its_command() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-oc-leftover");
        let exe = opencode(&dir, &events("ses_left"), 1);
        let opts = AskOpts {
            ephemeral: true,
            ..with_exe(&exe)
        };
        // The answer came: the run succeeds, and says what it left.
        let reply = ask_with(HarnessId::OpenCode, "hi", &opts).unwrap();
        let leftover = reply.leftover.expect("a leftover");
        assert!(
            leftover.ends_with("session delete ses_left --standalone"),
            "{leftover}"
        );

        // The run failed and left its session: exit 5, with the command.
        let failed = dir.join("failed");
        let events = format!(
            "{}{{\"type\":\"error\",\"sessionID\":\"ses_left\",\"error\":{{\"message\":\"down\"}}}}\n",
            events("ses_left")
        );
        let exe = opencode(&failed, &events, 1);
        let opts = AskOpts {
            ephemeral: true,
            ..with_exe(&exe)
        };
        let error = ask_with(HarnessId::OpenCode, "hi", &opts).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Answer);
        assert_eq!(error.exit_code(), 5);
        assert!(
            error
                .to_string()
                .contains("session delete ses_left --standalone"),
            "{error}"
        );
    }

    #[test]
    fn a_stale_run_folder_of_a_finished_process_is_swept() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let base = mukade::portable::temp_dir().unwrap();
        // A pid no process has: the owner is gone. Two days old.
        let stale = base.join("ask-4000000000-1-0");
        let fresh = base.join("ask-4000000001-1-0");
        for dir in [&stale, &fresh] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let old = std::time::SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60);
        std::fs::File::open(&stale)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let dir = scratch("ask-run-sweep");
        let exe = fake(&dir, "pi", &answering(&dir, HarnessId::Pi, "reply.jsonl"));
        ask_with(HarnessId::Pi, "hi", &with_exe(&exe)).unwrap();
        assert!(!stale.exists(), "a stale run is swept");
        assert!(fresh.exists(), "a recent one is left to its owner");
        let _ = std::fs::remove_dir_all(&fresh);
    }
}
