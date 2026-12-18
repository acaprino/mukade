//! `mukade ask` as a library: the command each harness is asked with, and how its output is read
//! (see `docs/usage/ask-and-models.md`, live record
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

/// Stores that hold nothing, under the test's own folder: a command is built without a look at the
/// stores of the machine the tests run on. Antigravity's is its own (agy has no variable that
/// moves it).
fn no_stores(scratch: &Path) -> StoreRoots {
    StoreRoots {
        agy_home: None,
        agy_ide_home: None,
        ..support::roots(&scratch.join("no-stores"))
    }
}

fn command(harness: HarnessId, opts: &AskOpts, scratch: &Path) -> AskCommand {
    ask::ask_command(harness, "the prompt", opts, &no_stores(scratch), scratch)
        .unwrap_or_else(|error| panic!("{harness}: {error}"))
}

fn refusal(harness: HarnessId, opts: &AskOpts) -> ask::AskError {
    let unused = Path::new("unused");
    ask::ask_command(harness, "the prompt", opts, &no_stores(unused), unused).expect_err("refused")
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| text.to_string()).collect()
}

fn opts() -> AskOpts {
    AskOpts::default()
}

/// What a harness's output says, read as for a run that starts no session of its own.
fn parse(
    harness: HarnessId,
    stdout: &str,
    output_file: Option<&str>,
    opts: &AskOpts,
) -> Result<ask::Answer, String> {
    ask::parse_answer(harness, &AskCommand::default(), stdout, output_file, opts)
}

// ------------------------------------------------------------------------------- reading answers

#[test]
fn claude_code_answer_is_read_from_its_json_result() {
    let answer = parse(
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
    let error = parse(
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
    let error = parse(HarnessId::ClaudeCode, stdout, None, &opts()).unwrap_err();
    assert_eq!(
        error,
        "Claude Code answered with an error (error_max_turns): too many turns; {\"code\":7}"
    );
    let none = parse(HarnessId::ClaudeCode, "not json", None, &opts()).unwrap_err();
    assert_eq!(none, "Claude Code printed no JSON result");
}

#[test]
fn codex_answer_is_read_from_its_events_and_its_output_file() {
    let stdout = fixture(HarnessId::Codex, "reply.jsonl");
    let answer = parse(HarnessId::Codex, &stdout, None, &opts()).unwrap();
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
    let from_file = parse(
        HarnessId::Codex,
        &stdout,
        Some("  the file's text\n"),
        &opts(),
    )
    .unwrap();
    assert_eq!(from_file.text, "the file's text");
    let blank = parse(HarnessId::Codex, &stdout, Some(" \n"), &opts()).unwrap();
    assert_eq!(blank.text, "MOCK-REPLY 6 messages");
}

#[test]
fn codex_failures_are_errors() {
    // The provider could not be reached: reconnect errors and no message.
    let error = parse(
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
        parse(HarnessId::Codex, failed, Some("partial"), &opts()).unwrap_err(),
        "Codex reported an error: quota exceeded"
    );
}

/// `turn.completed` counts the thread so far, and its input the OpenAI way, with what the cache
/// served or took in: the last one is the run, and the input is what is left of it.
#[test]
fn codex_usage_is_the_threads_last_count_without_the_cached_input() {
    let stdout = concat!(
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":3,\"output_tokens\":1}}\n",
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":12,\"cached_input_tokens\":5,\"cache_write_input_tokens\":2,\"output_tokens\":6}}\n",
        "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"done\"}}\n"
    );
    let answer = parse(HarnessId::Codex, stdout, None, &opts()).unwrap();
    assert_eq!(
        answer.usage.input_tokens,
        Some(5),
        "12 less 5 read, 2 written"
    );
    assert_eq!(answer.usage.output_tokens, Some(6));
    assert_eq!(answer.usage.cache_read_tokens, Some(5));
    assert_eq!(answer.usage.cache_write_tokens, Some(2));
    assert_eq!(
        answer.usage.reasoning_tokens, None,
        "never reported: absent, not zero"
    );
}

#[test]
fn opencode_answer_is_the_text_of_its_last_step() {
    let answer = parse(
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
    let answer = parse(HarnessId::OpenCode, &stdout, None, &opts()).unwrap();
    assert_eq!(answer.text, "First part.\n\nSecond part.");
    assert_eq!(answer.session_id.as_deref(), Some("ses_a"));
    assert_eq!(answer.usage.input_tokens, Some(5));
    assert_eq!(answer.usage.output_tokens, Some(6));
    assert_eq!(answer.usage.cost_usd, Some(0.75));
}

#[test]
fn opencode_error_event_is_a_failure() {
    let error = parse(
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
        parse(HarnessId::OpenCode, nested, None, &opts()).unwrap_err(),
        "OpenCode reported an error: bad key"
    );
}

#[test]
fn pi_answer_is_its_last_assistant_message() {
    let answer = parse(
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
    let error = parse(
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
        parse(HarnessId::Pi, aborted, None, &opts()).unwrap_err(),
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
    let answer = parse(HarnessId::Pi, &stdout, None, &opts()).unwrap();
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
    let answer = parse(HarnessId::Hermes, &stdout, None, &opts()).unwrap();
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
        parse(HarnessId::Hermes, init, None, &opts()).unwrap_err(),
        "Hermes printed no result"
    );
    let failed =
        "{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":0,\"error\":\"rate limited\"}\n";
    assert_eq!(
        parse(HarnessId::Hermes, failed, None, &opts()).unwrap_err(),
        "Hermes reported an error: rate limited"
    );
    let code =
        "{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":3,\"error\":null,\"text\":\"\"}\n";
    assert_eq!(
        parse(HarnessId::Hermes, code, None, &opts()).unwrap_err(),
        "Hermes ended the run with exit code 3"
    );
    // An empty or null error is no error.
    let fine = "{\"type\":\"text\",\"text\":\"hi\"}\n{\"type\":\"result\",\"session_id\":\"s\",\"exit_code\":0,\"error\":\"\"}\n";
    assert_eq!(
        parse(HarnessId::Hermes, fine, None, &opts()).unwrap().text,
        "hi"
    );
}

#[test]
fn deepseek_answer_is_read_from_its_final_event() {
    let answer = parse(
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
    let error = parse(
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
        parse(HarnessId::DeepSeekHarness, early, None, &opts()).unwrap_err(),
        "DeepSeek Harness reported an error: unknown option '--patch'"
    );
    assert_eq!(
        parse(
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
    let answer = parse(HarnessId::Antigravity, reply, None, &opts()).unwrap();
    assert_eq!(answer.text, "hello");
    assert_eq!(answer.session_id.as_deref(), Some("c1"));
    let continued = AskOpts {
        session: Some("c1".into()),
        ..opts()
    };
    assert!(parse(HarnessId::Antigravity, reply, None, &continued).is_ok());
    // agy starts a new conversation for an id it does not find: that is not the one asked for.
    let elsewhere = AskOpts {
        session: Some("c0".into()),
        ..opts()
    };
    let error = parse(HarnessId::Antigravity, reply, None, &elsewhere).unwrap_err();
    assert!(error.contains("not c0"), "{error}");
    let failed = "{\"conversation_id\":\"c1\",\"status\":\"ERROR\",\"response\":\"quota\"}";
    assert_eq!(
        parse(HarnessId::Antigravity, failed, None, &opts()).unwrap_err(),
        "agy answered with status ERROR: quota"
    );
    assert!(parse(HarnessId::Antigravity, "plain words", None, &opts()).is_err());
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
        extra_args: strings(&["--max-budget-usd", "3"]),
        ..opts()
    };
    let settings = dir.join("no-tools.settings.json").display().to_string();
    assert_eq!(
        command(HarnessId::ClaudeCode, &all, &dir).args,
        strings(&[
            "-p",
            // The tools of MCP servers go too: only `--mcp-config`'s would load, and none is given.
            "--strict-mcp-config",
            // mukade's settings, over the user's and a project's: no variable adds a tool.
            "--settings",
            &settings,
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
            "--max-budget-usd",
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

/// `CLAUDE_CODE_EXTRA_BODY` (merged into each request) and the advisor add tools that `--tools ""`
/// leaves, and a settings file's `env` sets them over the environment: `--no-tools` empties both
/// in mukade's own settings, which outrank the user's and a project's, and in the run's environment.
#[test]
fn claude_code_no_tools_settings_empty_the_variables_that_add_tools() {
    let dir = scratch("ask-claude-no-tools-settings");
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let built = command(HarnessId::ClaudeCode, &no_tools, &dir);
    let file = dir.join("no-tools.settings.json");
    let at = built
        .args
        .iter()
        .position(|arg| arg == "--settings")
        .expect("--settings");
    assert_eq!(built.args[at + 1], file.display().to_string());
    let (_, content) = built
        .files
        .iter()
        .find(|(path, _)| *path == file)
        .expect("the settings file");
    let settings: serde_json::Value = serde_json::from_str(content).unwrap();
    let emptied = [
        ("CLAUDE_CODE_EXTRA_BODY", "{}"),
        ("CLAUDE_CODE_DISABLE_ADVISOR_TOOL", "1"),
    ];
    assert_eq!(
        settings,
        serde_json::json!({
            "env": serde_json::Map::from_iter(
                emptied.map(|(name, value)| (name.to_string(), serde_json::json!(value)))
            ),
            // An `@path` in the prompt is expanded with these tools even under `--tools ""`.
            "permissions": {"deny": ["Read", "Bash", "Glob", "Grep"]},
        })
    );
    for (name, value) in emptied {
        assert!(
            built.env.contains(&(name.to_string(), value.to_string())),
            "{name}: {:?}",
            built.env
        );
    }
    let plain = command(HarnessId::ClaudeCode, &opts(), &dir);
    assert!(plain.files.is_empty() && plain.env.is_empty(), "{plain:?}");
    assert!(!plain.args.iter().any(|arg| arg == "--settings"));
}

/// `--json-schema` offers the model a StructuredOutput tool, which `--tools ""` leaves: refused.
#[test]
fn claude_code_no_tools_refuses_a_json_schema() {
    for extra in [
        strings(&["--json-schema", "{\"type\":\"object\"}"]),
        strings(&["--json-schema={\"type\":\"object\"}"]),
    ] {
        let schema = AskOpts {
            no_tools: true,
            extra_args: extra,
            ..opts()
        };
        let error = refusal(HarnessId::ClaudeCode, &schema);
        assert_eq!(error.kind, ErrorKind::Invalid, "{}", error.message);
        assert!(error.message.contains("--json-schema"), "{}", error.message);
    }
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
    let roots = no_stores(&dir);
    opencode_store(
        roots.opencode_db.as_deref().unwrap(),
        &[("ses_1", "/w", 1, None)],
    );
    let all = AskOpts {
        model: Some("claude-haiku-5-5".into()),
        provider: Some("anthropic".into()),
        effort: Some("high".into()),
        session: Some("ses_1".into()),
        ephemeral: true,
        no_tools: true,
        extra_args: strings(&["--title", "probe"]),
        exe: Some(fake_opencode(&dir.join("opencode"), &opencode_given(&[]))),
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
            // The agent of mukade's that may use no tool, before what the caller added.
            "--agent",
            "mukade-no-tools",
            "--title",
            "probe",
        ])
    );
    let (name, config) = &built.env[0];
    assert_eq!(
        (built.env.len(), name.as_str()),
        (1, "OPENCODE_CONFIG_CONTENT")
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(config).unwrap(),
        serde_json::json!({
            "permission": {"*": "deny"},
            "agent": {"mukade-no-tools": {"mode": "primary", "permission": {"*": "deny"}}}
        })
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
    let agent = no_stores(&dir).pi_agent_dir.unwrap().display().to_string();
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
            "--no-mcp",
            "--no-extensions",
            "--agent-dir",
            &agent,
            "--no-session",
            "--verbose",
        ])
    );
    let provider = AskOpts {
        provider: Some("mock".into()),
        ..opts()
    };
    assert_eq!(refusal(HarnessId::Pi, &provider).kind, ErrorKind::Invalid);
}

/// Pi merges a model's samplingParams from models.json into each request, after its tools: with
/// `--no-tools` they may hold only sampling parameters, else the run is refused before it starts.
#[test]
fn pi_no_tools_refuses_sampling_params_that_are_not_sampling() {
    let dir = scratch("ask-pi-sampling-params");
    let roots = no_stores(&dir);
    let agent = roots.pi_agent_dir.clone().unwrap();
    std::fs::create_dir_all(&agent).unwrap();
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let build = |models: serde_json::Value| {
        std::fs::write(agent.join("models.json"), models.to_string()).unwrap();
        ask::ask_command(HarnessId::Pi, "q", &no_tools, &roots, &dir)
    };
    let model = |fields: serde_json::Value| {
        let mut model = serde_json::json!({"id": "m"});
        model
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        serde_json::json!({"providers": {"p": {"api": "openai-completions", "models": [model]}}})
    };
    let tools = serde_json::json!([{"type": "function", "function": {"name": "x"}}]);
    for leaking in [
        model(serde_json::json!({"samplingParams": {"temperature": 1, "tools": tools}})),
        model(
            serde_json::json!({"samplingParamsByThinkingLevel": {"high": {"web_search_options": {}}}}),
        ),
        serde_json::json!({"providers": {"p": {"modelOverrides": {"m": {"samplingParams": {"plugins": []}}}}}}),
    ] {
        let error = build(leaking.clone()).expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{leaking}");
        assert!(
            error
                .message
                .starts_with("--no-tools is refused for Pi (pi): its models.json")
                && error.message.contains("samplingParams"),
            "{}",
            error.message
        );
    }
    // Sampling parameters only, and a file with comments and trailing commas as Pi reads it. Pi
    // is told to read the folder checked: a Pi renamed by its package.json (`piConfig`) reads
    // another folder and another variable than PI_CODING_AGENT_DIR.
    let built = build(model(
        serde_json::json!({"samplingParams": {"temperature": 0.7, "top_p": 0.9}}),
    ))
    .unwrap();
    let at = built.args.iter().position(|arg| arg == "--agent-dir");
    assert_eq!(
        at.map(|at| PathBuf::from(&built.args[at + 1])),
        Some(agent.clone()),
        "{:?}",
        built.args
    );
    std::fs::write(
        agent.join("models.json"),
        "{\"providers\": {\"p\": {\"models\": [{\"id\": \"m\", \"samplingParams\": {\"tools\": []},}]}}} // x",
    )
    .unwrap();
    assert!(ask::ask_command(HarnessId::Pi, "q", &no_tools, &roots, &dir).is_err());
    // A file that is not JSON is not read as one that holds nothing.
    std::fs::write(agent.join("models.json"), "{").unwrap();
    let error = ask::ask_command(HarnessId::Pi, "q", &no_tools, &roots, &dir).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    // Without --no-tools nothing is read.
    assert!(ask::ask_command(HarnessId::Pi, "q", &opts(), &roots, &dir).is_ok());
    std::fs::remove_file(agent.join("models.json")).unwrap();
    assert!(ask::ask_command(HarnessId::Pi, "q", &no_tools, &roots, &dir).is_ok());
    // A relative folder is the one mukade read, in the folder mukade runs in, not Pi's `--cwd`.
    let relative = StoreRoots {
        pi_agent_dir: Some(PathBuf::from("no-such-pi-agent")),
        ..roots.clone()
    };
    let in_cwd = AskOpts {
        cwd: Some(dir.clone()),
        ..no_tools.clone()
    };
    let built = ask::ask_command(HarnessId::Pi, "q", &in_cwd, &relative, &dir).unwrap();
    let at = built
        .args
        .iter()
        .position(|arg| arg == "--agent-dir")
        .unwrap();
    assert_eq!(
        PathBuf::from(&built.args[at + 1]),
        std::env::current_dir().unwrap().join("no-such-pi-agent")
    );
}

/// Pi rebuilds a continued session's requests from its transcript, and a model whose API takes
/// tool changes in the conversation is declared the tools a system message added (`toolsAdded`)
/// again, whatever `--no-tools` says: a session that ever gave the model a tool is refused, before
/// the run, whether it is continued or forked.
#[test]
fn pi_no_tools_refuses_to_continue_a_session_made_with_tools() {
    let dir = scratch("ask-pi-no-tools-session");
    let roots = no_stores(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let session = |name: &str, entries: &[serde_json::Value]| {
        let file = dir.join(name);
        let lines: Vec<String> = entries.iter().map(|entry| entry.to_string()).collect();
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        file.display().to_string()
    };
    let head = serde_json::json!({"type": "session", "version": 3, "id": "s1", "cwd": "/w"});
    let system = |tools: serde_json::Value| {
        serde_json::json!({"type": "message", "id": "m1", "message": {
            "role": "system", "content": "", "toolsAdded": tools}})
    };
    let with_tools = session(
        "with-tools.jsonl",
        &[
            head.clone(),
            system(serde_json::json!([{"name": "bash", "description": "Run a command"}])),
        ],
    );
    let without = session(
        "without-tools.jsonl",
        &[head.clone(), system(serde_json::json!([]))],
    );
    std::fs::write(dir.join("bad.jsonl"), "{\"toolsAdded\": [\n").unwrap();
    let run = |session: &str, no_tools: bool, ephemeral: bool| {
        let opts = AskOpts {
            no_tools,
            ephemeral,
            session: Some(session.into()),
            ..opts()
        };
        ask::ask_command(HarnessId::Pi, "q", &opts, &roots, &dir.join("run"))
    };
    for ephemeral in [false, true] {
        let error = run(&with_tools, true, ephemeral).expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(
            error
                .message
                .starts_with("--no-tools is refused for Pi (pi): the session")
                && error.message.contains("toolsAdded"),
            "{}",
            error.message
        );
        assert!(run(&without, true, ephemeral).is_ok());
        assert!(run(&with_tools, false, ephemeral).is_ok());
    }
    let bad = dir.join("bad.jsonl").display().to_string();
    assert_eq!(
        run(&bad, true, false).expect_err("refused").kind,
        ErrorKind::Unsupported
    );
}

/// A models.json that is not a regular file (a FIFO, which would hold mukade in `open` past its
/// deadline and its stop) is refused at once.
#[cfg(unix)]
#[test]
fn pi_no_tools_refuses_a_models_json_that_is_not_a_file() {
    let dir = scratch("ask-pi-models-fifo");
    let roots = no_stores(&dir);
    let agent = roots.pi_agent_dir.clone().unwrap();
    std::fs::create_dir_all(&agent).unwrap();
    let fifo = agent.join("models.json");
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap();
    assert!(made.success());
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sent.send(ask::ask_command(
            HarnessId::Pi,
            "q",
            &no_tools,
            &roots,
            &dir,
        ));
    });
    let error = received
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the check returns at once")
        .expect_err("refused");
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    assert!(
        error.message.contains("not a regular file"),
        "{}",
        error.message
    );
}

/// Claude Code's policy settings outrank mukade's `--settings`: with `--no-tools`, the
/// server-managed settings it kept in its folder are checked like a managed settings file, and a
/// run they could give a tool is refused before it starts.
#[test]
fn claude_code_no_tools_refuses_policy_settings_that_add_tools() {
    let dir = scratch("ask-claude-no-tools-policy");
    let roots = no_stores(&dir);
    let config = roots.claude_config_dir.clone().unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let build = |settings: serde_json::Value| {
        std::fs::write(config.join("remote-settings.json"), settings.to_string()).unwrap();
        ask::ask_command(HarnessId::ClaudeCode, "q", &no_tools, &roots, &dir)
    };
    let search = r#"{"tools":[{"type":"web_search_20250305","name":"web_search"}]}"#;
    for leaking in [
        serde_json::json!({"env": {"CLAUDE_CODE_EXTRA_BODY": search}}),
        serde_json::json!({"env": {"CLAUDE_CODE_DISABLE_ADVISOR_TOOL": "0"}}),
        serde_json::json!({"policyHelper": {"path": "/usr/local/bin/policy"}}),
    ] {
        let error = build(leaking.clone()).expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{leaking}");
        assert!(
            error
                .message
                .starts_with("--no-tools is refused for Claude Code (claude_code): its policy")
                && error.message.contains("remote-settings.json"),
            "{}",
            error.message
        );
    }
    let quiet = serde_json::json!({
        "advisorModel": "opus",
        "env": {"CLAUDE_CODE_EXTRA_BODY": "{}", "CLAUDE_CODE_DISABLE_ADVISOR_TOOL": "1"},
        "permissions": {"deny": ["Bash"]}
    });
    assert!(build(quiet).is_ok());
    // Without --no-tools nothing is read.
    build(serde_json::json!({"env": {"CLAUDE_CODE_EXTRA_BODY": search}})).unwrap_err();
    assert!(ask::ask_command(HarnessId::ClaudeCode, "q", &opts(), &roots, &dir).is_ok());
    // A file mukade cannot read is not read as one that holds nothing.
    std::fs::write(config.join("remote-settings.json"), "{").unwrap();
    assert_eq!(
        ask::ask_command(HarnessId::ClaudeCode, "q", &no_tools, &roots, &dir)
            .unwrap_err()
            .kind,
        ErrorKind::Unsupported
    );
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
    let ephemeral = AskOpts {
        ephemeral: true,
        ..opts()
    };
    assert_eq!(
        refusal(HarnessId::Hermes, &ephemeral).kind,
        ErrorKind::Unsupported
    );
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
/// Claude Code lists every model that worked in `modelUsage`: a side model (a small one for a
/// background step) can come first, and can read more input; the answer's model wrote the most.
#[test]
fn claude_code_reports_the_model_that_wrote_the_most() {
    let stdout =
        r#"{"type":"result","subtype":"success","is_error":false,"result":"hi","session_id":"s",
        "modelUsage":{"claude-haiku-5-5":{"inputTokens":900,"outputTokens":20},
                      "claude-opus-5-5":{"inputTokens":40,"outputTokens":300}}}"#
            .replace('\n', "");
    let answer = parse(HarnessId::ClaudeCode, &stdout, None, &opts()).unwrap();
    assert_eq!(answer.model.as_deref(), Some("claude-opus-5-5"));
}

/// Resuming a session, Claude Code restores what the session had counted: `total_cost_usd` and
/// `modelUsage` are the session's (seen live: 0.00014, 0.00028, 0.00042 over three runs of one
/// call each), `usage` the run's. The cost is left out, and the model named only when the session
/// knew one.
#[test]
fn a_continued_claude_code_session_reports_no_cost_of_the_whole_session() {
    let result = |models: &str| {
        format!(
            r#"{{"type":"result","subtype":"success","is_error":false,"result":"hi","session_id":"s","total_cost_usd":0.00042,"usage":{{"input_tokens":10,"output_tokens":5}},"modelUsage":{{{models}}}}}"#
        )
    };
    let one = result(r#""claude-opus-5-5":{"inputTokens":30,"outputTokens":15,"costUSD":0.00042}"#);
    let two = result(
        r#""claude-opus-5-5":{"inputTokens":30,"outputTokens":900},"claude-haiku-5-5":{"inputTokens":10,"outputTokens":5}"#,
    );
    let continued = AskOpts {
        session: Some("s".into()),
        ..opts()
    };
    let fresh = parse(HarnessId::ClaudeCode, &one, None, &opts()).unwrap();
    assert_eq!(fresh.usage.cost_usd, Some(0.00042));
    let answer = parse(HarnessId::ClaudeCode, &one, None, &continued).unwrap();
    assert_eq!(answer.usage.cost_usd, None);
    assert_eq!(
        (answer.usage.input_tokens, answer.usage.output_tokens),
        (Some(10), Some(5))
    );
    assert_eq!(answer.model.as_deref(), Some("claude-opus-5-5"));
    // Two models over the session: which answered this run is not said.
    let answer = parse(HarnessId::ClaudeCode, &two, None, &continued).unwrap();
    assert_eq!(answer.model, None);
}

/// Pi is given the session's file, never its id: from another project folder Pi would ask on
/// stdin whether to fork it, and read the prompt as the answer. A relative path is this process's,
/// made absolute: Pi runs in its own folder.
#[test]
fn pi_continuation_names_the_session_file_absolutely_kept_or_not() {
    let dir = scratch("ask-pi-session-file");
    let id = support::stage_fixture(HarnessId::Pi, &dir);
    let roots = support::roots(&dir);
    let run = dir.join("run");
    let kept = AskOpts {
        session: Some(id.clone()),
        ..opts()
    };
    let built = ask::ask_command(HarnessId::Pi, "q", &kept, &roots, &run).unwrap();
    let at = built
        .args
        .iter()
        .position(|arg| arg == "--session")
        .unwrap();
    let file = PathBuf::from(&built.args[at + 1]);
    assert!(file.is_absolute() && file.is_file(), "{}", file.display());
    assert!(file.starts_with(dir.join("home")), "{}", file.display());
    assert!(
        !built
            .args
            .iter()
            .any(|arg| arg == "--fork" || arg == "--no-session"),
        "{:?}",
        built.args
    );
    if let Ok(relative) = file.strip_prefix(std::env::current_dir().unwrap()) {
        for (ephemeral, flag) in [(false, "--session"), (true, "--fork")] {
            let by_path = AskOpts {
                session: Some(relative.display().to_string()),
                ephemeral,
                cwd: Some(dir.clone()),
                ..opts()
            };
            let built =
                ask::ask_command(HarnessId::Pi, "q", &by_path, &StoreRoots::default(), &run)
                    .unwrap();
            let at = built.args.iter().position(|arg| arg == flag).unwrap();
            assert_eq!(PathBuf::from(&built.args[at + 1]), file, "{flag}");
        }
    }
    for ephemeral in [false, true] {
        let missing = AskOpts {
            session: Some("no-such-session".into()),
            ephemeral,
            ..opts()
        };
        let error = ask::ask_command(HarnessId::Pi, "q", &missing, &roots, &run).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Invalid, "ephemeral: {ephemeral}");
    }
}

/// An ephemeral OpenCode run deletes the session it made; an argument that would have it continue
/// one of the store's is refused, so that one is never deleted. Kept, the run may.
#[test]
fn opencode_ephemeral_run_refuses_an_argument_that_picks_a_stored_session() {
    let dir = scratch("ask-opencode-picks");
    let picks: [&[&str]; 6] = [
        &["-c"],
        &["--continue"],
        &["-s", "ses_1"],
        &["--session", "ses_1"],
        &["--session=ses_1"],
        &["-s=ses_1"],
    ];
    for picked in picks {
        let ephemeral = AskOpts {
            ephemeral: true,
            extra_args: strings(picked),
            ..opts()
        };
        let error = refusal(HarnessId::OpenCode, &ephemeral);
        assert_eq!(error.kind, ErrorKind::Invalid, "{picked:?}");
        assert!(error.message.contains("--session"), "{}", error.message);
        let kept = AskOpts {
            extra_args: strings(picked),
            ..opts()
        };
        command(HarnessId::OpenCode, &kept, &dir);
    }
}

#[test]
fn opencode_without_tools_refuses_an_agent_of_the_callers() {
    for agent in [&["--agent", "build"][..], &["--agent=build"]] {
        let no_tools = AskOpts {
            no_tools: true,
            extra_args: strings(agent),
            ..opts()
        };
        let error = refusal(HarnessId::OpenCode, &no_tools);
        assert_eq!(error.kind, ErrorKind::Invalid, "{agent:?}");
    }
}

/// OpenCode's store with these sessions: `(id, directory, made at, fork of)`.
fn opencode_store(db: &Path, sessions: &[(&str, &str, i64, Option<&str>)]) {
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    let store = rusqlite::Connection::open(db).unwrap();
    store
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS session_v2 (id TEXT PRIMARY KEY, directory TEXT NOT NULL, \
             time_created INTEGER NOT NULL, parent_id TEXT, fork_session_id TEXT, \
             fork_boundary TEXT)",
        )
        .unwrap();
    for (id, directory, made, fork) in sessions {
        store
            .execute(
                "INSERT INTO session_v2 (id, directory, time_created, fork_session_id) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id, directory, made, fork],
            )
            .unwrap();
    }
}

/// `run --session` makes the session when the store has none by that id: a mistyped id is refused
/// instead of answered in a new conversation, including when a named database is missing.
#[test]
fn opencode_continuation_of_a_session_the_store_lacks_is_refused() {
    let dir = scratch("ask-opencode-missing");
    let roots = no_stores(&dir);
    let db = roots.opencode_db.clone().unwrap();
    opencode_store(&db, &[("ses_kept", "/w", 1, None)]);
    // OpenCode leaves the database of another channel beside it: its sessions count too.
    opencode_store(
        &db.with_file_name("opencode-beta.db"),
        &[("ses_beta", "/w", 1, None)],
    );
    let asking = |session: &str, ephemeral: bool, roots: &StoreRoots| {
        let opts = AskOpts {
            session: Some(session.into()),
            ephemeral,
            ..opts()
        };
        ask::ask_command(HarnessId::OpenCode, "q", &opts, roots, &dir)
    };
    let error = asking("ses_typo", false, &roots).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Invalid);
    assert!(
        error.message.contains("no OpenCode session ses_typo"),
        "{}",
        error.message
    );
    assert!(asking("ses_kept", false, &roots).is_ok());
    // An ephemeral run forks the session it names: a mistyped id is refused the same way, never
    // handed to OpenCode.
    let error = asking("ses_typo", true, &roots).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Invalid);
    assert!(
        error.message.contains("no OpenCode session ses_typo"),
        "{}",
        error.message
    );
    assert!(asking("ses_kept", true, &roots).is_ok());
    let beta = StoreRoots {
        opencode_db: Some(db.with_file_name("opencode-beta.db")),
        ..roots.clone()
    };
    for ephemeral in [false, true] {
        let error = asking("ses_beta", ephemeral, &roots).unwrap_err();
        assert!(
            error.message.contains("select that database"),
            "{}",
            error.message
        );
        assert!(asking("ses_beta", ephemeral, &beta).is_ok());
        let error = asking("ses_typo", ephemeral, &no_stores(&dir.join("elsewhere"))).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Invalid);
        assert!(
            error.message.contains("no OpenCode session ses_typo"),
            "{}",
            error.message
        );
    }
}

/// agy keeps its conversations in its own store, and no variable moves it: a store named
/// elsewhere is refused rather than passed over.
#[test]
fn antigravity_refuses_a_store_it_cannot_be_pointed_at() {
    let dir = scratch("ask-agy-store");
    let elsewhere = StoreRoots {
        agy_home: Some(dir.join("agy")),
        ..StoreRoots::default()
    };
    let error =
        ask::ask_command(HarnessId::Antigravity, "q", &opts(), &elsewhere, &dir).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(
        error.message.contains("no variable moves it"),
        "{}",
        error.message
    );
    if let Some(own) = mukade::catalog::store_default(HarnessId::Antigravity) {
        let named = StoreRoots {
            agy_home: Some(own),
            ..StoreRoots::default()
        };
        assert!(ask::ask_command(HarnessId::Antigravity, "q", &opts(), &named, &dir).is_ok());
    }
}

/// A rollout of thread `id` under `codex_home`, with these `token_count` lines.
fn codex_rollout(codex_home: &Path, id: &str, counts: &[&str]) {
    let folder = codex_home
        .join("sessions")
        .join("2026")
        .join("12")
        .join("08");
    std::fs::create_dir_all(&folder).unwrap();
    let mut lines = vec![format!(
        "{{\"timestamp\":\"2026-12-08T10:00:00.000Z\",\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"timestamp\":\"2026-12-08T10:00:00.000Z\",\"cwd\":\"/w\",\"originator\":\"codex_exec\",\"cli_version\":\"0.172.0\"}}}}"
    )];
    lines.extend(counts.iter().map(|count| {
        format!(
            "{{\"timestamp\":\"2026-12-08T10:00:01.000Z\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{count}}}}}"
        )
    }));
    std::fs::write(
        folder.join(format!("rollout-2026-12-08T10-00-00-{id}.jsonl")),
        lines.join("\n") + "\n",
    )
    .unwrap();
}

/// Codex counts the whole thread in `turn.completed`, a fork's too: what the thread had counted
/// before the run is taken off, and a thread mukade cannot read reports no count rather than the
/// thread's.
#[test]
fn a_continued_codex_thread_counts_only_the_run() {
    let dir = scratch("ask-codex-counted");
    let roots = no_stores(&dir);
    let id = "01a25647-3c81-7461-9a55-9ffea5444703";
    codex_rollout(
        roots.codex_home.as_deref().unwrap(),
        id,
        &[
            r#"{"total_token_usage":{"input_tokens":10,"cached_input_tokens":0,"output_tokens":5}}"#,
            "null",
            r#"{"total_token_usage":{"input_tokens":30,"cached_input_tokens":8,"output_tokens":9,"reasoning_output_tokens":2}}"#,
        ],
    );
    let before = ask::Usage {
        input_tokens: Some(22),
        output_tokens: Some(9),
        cache_read_tokens: Some(8),
        reasoning_tokens: Some(2),
        ..ask::Usage::default()
    };
    let stdout = concat!(
        "{\"type\":\"thread.started\",\"thread_id\":\"01a25647-3c81-7461-9a55-9ffea5444703\"}\n",
        "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"done\"}}\n",
        "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":45,\"cached_input_tokens\":16,\"output_tokens\":14,\"reasoning_output_tokens\":2}}\n"
    );
    for ephemeral in [false, true] {
        let continued = AskOpts {
            session: Some(id.into()),
            ephemeral,
            ..opts()
        };
        let built = ask::ask_command(HarnessId::Codex, "q", &continued, &roots, &dir).unwrap();
        assert_eq!(
            built.counted,
            ask::Counted::Since(before.clone()),
            "ephemeral: {ephemeral}"
        );
        let answer = ask::parse_answer(HarnessId::Codex, &built, stdout, None, &continued).unwrap();
        assert_eq!(
            answer.usage,
            ask::Usage {
                input_tokens: Some(7),
                output_tokens: Some(5),
                cache_read_tokens: Some(8),
                reasoning_tokens: Some(0),
                ..ask::Usage::default()
            }
        );
    }
    let lost = AskOpts {
        session: Some("no-such-thread".into()),
        ..opts()
    };
    let built = ask::ask_command(HarnessId::Codex, "q", &lost, &roots, &dir).unwrap();
    assert_eq!(built.counted, ask::Counted::Unknown);
    let answer = ask::parse_answer(HarnessId::Codex, &built, stdout, None, &lost).unwrap();
    assert!(answer.usage.is_empty(), "{:?}", answer.usage);
    assert_eq!(
        command(HarnessId::Codex, &opts(), &dir).counted,
        ask::Counted::Run
    );
}

/// Hermes's `result.tokens` counts the whole session it resumed: what `state.db` held before the
/// run is taken off.
#[test]
fn a_resumed_hermes_session_counts_only_the_run() {
    let dir = scratch("ask-hermes-counted");
    let roots = no_stores(&dir);
    let home = roots.hermes_home.clone().unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let db = rusqlite::Connection::open(home.join("state.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE sessions (id TEXT PRIMARY KEY, input_tokens INTEGER DEFAULT 0, \
         output_tokens INTEGER DEFAULT 0, cache_read_tokens INTEGER DEFAULT 0, \
         cache_write_tokens INTEGER DEFAULT 0); \
         INSERT INTO sessions VALUES ('local-1', 10, 5, 0, 0);",
    )
    .unwrap();
    let resumed = AskOpts {
        session: Some("local-1".into()),
        ..opts()
    };
    let built = ask::ask_command(HarnessId::Hermes, "q", &resumed, &roots, &dir).unwrap();
    // The live fixture: a resumed session that had counted 10 and 5, one more call of 10 and 5.
    let answer = ask::parse_answer(
        HarnessId::Hermes,
        &built,
        &fixture(HarnessId::Hermes, "reply.jsonl"),
        None,
        &resumed,
    )
    .unwrap();
    assert_eq!(
        (answer.usage.input_tokens, answer.usage.output_tokens),
        (Some(10), Some(5))
    );
    let lost = AskOpts {
        session: Some("local-2".into()),
        ..opts()
    };
    let built = ask::ask_command(HarnessId::Hermes, "q", &lost, &roots, &dir).unwrap();
    assert_eq!(built.counted, ask::Counted::Unknown);
}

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
        // Asked for one model; the fixture reports another: each field keeps its own.
        let opts = AskOpts {
            model: Some("mock-two".into()),
            provider: Some("other".into()),
            ..with_exe(&exe)
        };
        let reply = ask_with(HarnessId::Pi, "hi", &opts).unwrap();
        assert_eq!(reply.model.as_deref(), Some("mock-two"));
        assert_eq!(reply.provider.as_deref(), Some("other"));
        assert_eq!(reply.reported_model.as_deref(), Some("mock-model"));
        assert_eq!(reply.reported_provider.as_deref(), Some("mock"));
        // Asked for none: the harness's default, which it reports.
        let default = ask_with(HarnessId::Pi, "hi", &with_exe(&exe)).unwrap();
        assert_eq!((default.model, default.provider), (None, None));
        assert_eq!(default.reported_model.as_deref(), Some("mock-model"));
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
        // `--no-tools` lists OpenCode's configuration first, as the run would read it.
        let exe = fake(
            &dir,
            "opencode",
            &format!(
                "if [ \"$1\" = debug ]; then echo '{}'; exit 0; fi\n{}",
                opencode_given(&[]),
                answering(&dir, HarnessId::OpenCode, "reply.jsonl")
            ),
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
        assert_eq!(args(&dir, 1), ["debug", "config", "--standalone"]);
        for n in [1, 2] {
            assert_eq!(
                Path::new(recorded(&dir, "cwd", n).trim())
                    .canonicalize()
                    .unwrap(),
                work.canonicalize().unwrap()
            );
        }
        let db = format!(
            "OPENCODE_DB={}",
            dir.join("home").join("opencode.db").display()
        );
        assert!(recorded(&dir, "env", 1).lines().any(|line| line == db));
        let env = recorded(&dir, "env", 2);
        let config = env
            .lines()
            .find_map(|line| line.strip_prefix("OPENCODE_CONFIG_CONTENT="))
            .unwrap_or_else(|| panic!("{env}"));
        // The configuration is listed with the run's own inline configuration.
        let listed = recorded(&dir, "env", 1);
        assert!(
            listed
                .lines()
                .any(|line| line.strip_prefix("OPENCODE_CONFIG_CONTENT=") == Some(config)),
            "{listed}"
        );
        let config: serde_json::Value = serde_json::from_str(config).unwrap();
        assert_eq!(config["permission"], serde_json::json!({"*": "deny"}));
        assert_eq!(
            config["agent"]["mukade-no-tools"]["permission"],
            serde_json::json!({"*": "deny"})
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
        let error =
            ask_with(HarnessId::OpenCode, "SECRET-PROMPT-1234", &with_exe(&exe)).unwrap_err();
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
            !error.message.contains("SECRET-PROMPT-1234"),
            "the prompt is not repeated: {}",
            error.message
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
        // It makes a run folder too, which the other runs' checks would see.
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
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
        // The continuation must resolve in the selected store before OpenCode is started.
        let roots = no_stores(&dir);
        opencode_store(
            roots.opencode_db.as_deref().unwrap(),
            &[("ses_old", "/w", 1, None)],
        );
        let exe = opencode(&dir, &events("ses_fork"), 0);
        let opts = AskOpts {
            ephemeral: true,
            session: Some("ses_old".into()),
            ..with_exe(&exe)
        };
        ask_in_store(HarnessId::OpenCode, &roots, &opts).unwrap();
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
        ask_in_store(HarnessId::OpenCode, &roots, &opts).unwrap();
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

    fn ask_in_store(
        harness: HarnessId,
        roots: &StoreRoots,
        opts: &AskOpts,
    ) -> Result<AskReply, ask::AskError> {
        ask::ask(harness, "hi", roots, opts)
    }

    /// A day from now, in milliseconds, as OpenCode records a session's making.
    fn later() -> i64 {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        i64::try_from(now.as_millis()).unwrap() + 24 * 60 * 60 * 1000
    }

    /// An error OpenCode prints before it names a session: `sessionID` is "".
    const UNNAMED_ERROR: &str =
        "{\"type\":\"error\",\"sessionID\":\"\",\"error\":{\"message\":\"down\"}}\n";

    #[test]
    fn opencode_run_that_names_no_session_points_at_what_it_made_and_deletes_nothing() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let unnamed =
            |dir: &Path, sessions: &[(&str, &str, i64, Option<&str>)], from: Option<&str>| {
                let work = dir.join("w");
                std::fs::create_dir_all(&work).unwrap();
                let roots = no_stores(dir);
                if !sessions.is_empty() {
                    let at = work.to_string_lossy().into_owned();
                    let sessions: Vec<_> = sessions
                        .iter()
                        .map(|&(id, folder, made, fork)| {
                            (
                                id,
                                if folder == "WORK" {
                                    at.as_str()
                                } else {
                                    folder
                                },
                                made,
                                fork,
                            )
                        })
                        .collect();
                    opencode_store(roots.opencode_db.as_deref().unwrap(), &sessions);
                }
                let exe = opencode(dir, UNNAMED_ERROR, 0);
                let opts = AskOpts {
                    ephemeral: true,
                    session: from.map(str::to_owned),
                    cwd: Some(work),
                    ..with_exe(&exe)
                };
                let error = ask_in_store(HarnessId::OpenCode, &roots, &opts).unwrap_err();
                assert_eq!(calls(dir), 1, "nothing named, nothing deleted");
                error
            };

        // The one session made in the run's folder since it started: named, not deleted (another
        // run there may have made it).
        let dir = scratch("ask-run-oc-unnamed-one");
        let error = unnamed(
            &dir,
            &[
                ("ses_before", "WORK", 1, None),
                ("ses_made", "WORK", later(), None),
                ("ses_away", "/elsewhere", later(), None),
            ],
            None,
        );
        assert_eq!(error.exit_code(), 5);
        let leftover = error.leftover.expect("a leftover");
        assert!(
            leftover.ends_with("session delete ses_made --standalone"),
            "{leftover}"
        );

        // Two such sessions: the list to choose from.
        let dir = scratch("ask-run-oc-unnamed-two");
        let error = unnamed(
            &dir,
            &[
                ("ses_made", "WORK", later(), None),
                ("ses_made_too", "WORK", later(), None),
            ],
            None,
        );
        let leftover = error.leftover.expect("a leftover");
        assert!(
            leftover.ends_with("session list --standalone"),
            "{leftover}"
        );

        // A continuation: the fork of the session asked for, wherever it was made.
        let dir = scratch("ask-run-oc-unnamed-fork");
        let error = unnamed(
            &dir,
            &[
                ("ses_src", "WORK", 1, None),
                ("ses_fork", "/x", later(), Some("ses_src")),
                ("ses_other", "/x", later(), Some("ses_elsewhere")),
            ],
            Some("ses_src"),
        );
        let leftover = error.leftover.expect("a leftover");
        assert!(
            leftover.ends_with("session delete ses_fork --standalone"),
            "{leftover}"
        );

        // Nothing made since the run started, or no store to look in: nothing left.
        for (name, sessions) in [
            (
                "ask-run-oc-unnamed-none",
                &[("ses_before", "WORK", 1, None)][..],
            ),
            ("ask-run-oc-unnamed-nostore", &[]),
        ] {
            let error = unnamed(&scratch(name), sessions, None);
            assert_eq!((error.exit_code(), error.leftover), (4, None), "{name}");
        }
    }

    #[test]
    fn opencode_ephemeral_run_never_deletes_a_session_the_store_held_before() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-oc-held");
        let roots = no_stores(&dir);
        opencode_store(
            roots.opencode_db.as_deref().unwrap(),
            &[
                ("ses_held", "/w", 1, None),
                ("ses_new", "/w", later(), None),
            ],
        );
        let exe = opencode(&dir, &events("ses_held"), 0);
        let opts = AskOpts {
            ephemeral: true,
            ..with_exe(&exe)
        };
        let reply = ask_in_store(HarnessId::OpenCode, &roots, &opts).unwrap();
        assert_eq!((reply.leftover, calls(&dir)), (None, 1));

        // A session made during the run goes.
        let made = dir.join("made");
        let exe = opencode(&made, &events("ses_new"), 0);
        let opts = AskOpts {
            ephemeral: true,
            ..with_exe(&exe)
        };
        ask_in_store(HarnessId::OpenCode, &roots, &opts).unwrap();
        assert_eq!(
            args(&made, 2),
            strings(&["session", "delete", "ses_new", "--standalone"])
        );
    }

    #[test]
    fn a_continued_codex_run_reports_what_the_run_used() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-codex-counted");
        let roots = no_stores(&dir);
        let id = "01a25647-3c81-7461-9a55-9ffea5444704";
        codex_rollout(
            roots.codex_home.as_deref().unwrap(),
            id,
            &[
                r#"{"total_token_usage":{"input_tokens":100,"cached_input_tokens":60,"output_tokens":20}}"#,
            ],
        );
        let printed = dir.join("printed.jsonl");
        std::fs::write(
            &printed,
            format!(
                "{{\"type\":\"thread.started\",\"thread_id\":\"{id}\"}}\n\
                 {{\"type\":\"turn.completed\",\"usage\":{{\"input_tokens\":250,\"cached_input_tokens\":150,\"output_tokens\":35}}}}\n"
            ),
        )
        .unwrap();
        let exe = fake(
            &dir,
            "codex",
            &format!(
                "cat > /dev/null\ncat '{}'\nprev=\nfor a in \"$@\"; do if [ \"$prev\" = -o ]; then printf 'next' > \"$a\"; fi; prev=$a; done",
                printed.display()
            ),
        );
        let opts = AskOpts {
            session: Some(id.into()),
            ..with_exe(&exe)
        };
        let reply = ask_in_store(HarnessId::Codex, &roots, &opts).unwrap();
        assert_eq!(reply.text, "next");
        assert_eq!(reply.session_id.as_deref(), Some(id));
        let usage = reply.usage.expect("counted");
        assert_eq!(
            (
                usage.input_tokens,
                usage.cache_read_tokens,
                usage.output_tokens
            ),
            (Some(60), Some(90), Some(15))
        );
    }

    #[test]
    fn a_run_that_gives_up_without_an_answer_says_what_it_printed() {
        let _one = RUNS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = scratch("ask-run-aborted");
        let exe = fake(&dir, "pi", "cat > /dev/null\necho 'Aborted.' >&2");
        let error = ask_with(HarnessId::Pi, "hi", &with_exe(&exe)).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Answer);
        assert_eq!(error.exit_code(), 4);
        assert!(error.message.ends_with("(Aborted.)"), "{}", error.message);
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

// ------------------------------------------------------------------------------------- no tools

/// `--no-tools` holds for every harness mukade knows: translated into the harness's own switches,
/// or refused before anything starts, with the harness and the reason named. The live check
/// (`tests/live/no_tools.mjs`, record `docs/verification/no-tools-live.md`) proves on the real
/// harnesses that no request then offers the model a tool.
#[test]
fn no_tools_is_translated_or_refused_for_every_harness() {
    use mukade::harnesses::NoTools;
    let supported = [
        HarnessId::ClaudeCode,
        HarnessId::OpenCode,
        HarnessId::Pi,
        HarnessId::Hermes,
        HarnessId::DeepSeekHarness,
    ];
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    for harness in HarnessId::ALL {
        let support = mukade::harnesses::get(harness).no_tools();
        if supported.contains(&harness) {
            assert!(
                matches!(support, NoTools::Supported { how, .. } if !how.is_empty()),
                "{harness}"
            );
            continue;
        }
        // The owner's choice: Codex runs with every tool its switches remove gone, marked partial.
        if harness == HarnessId::Codex {
            assert!(
                matches!(support, NoTools::Partial { how, remaining, .. }
                    if !how.is_empty() && remaining.contains("apply_patch")),
                "{support:?}"
            );
            continue;
        }
        let NoTools::Refused(why) = support else {
            panic!("{harness} must be refused");
        };
        let error = refusal(harness, &no_tools);
        assert_eq!(error.kind, ErrorKind::Unsupported, "{harness}");
        assert_eq!(error.exit_code(), 2, "{harness}");
        assert!(
            error.message.contains(&format!("({harness})")) && error.message.ends_with(why),
            "{harness}: {}",
            error.message
        );
    }
}

/// The switches each harness is run with: no built-in tool, no MCP server's, no toolset.
#[test]
fn no_tools_switches_of_each_harness() {
    let dir = scratch("ask-no-tools-switches");
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let args = |harness| command(harness, &no_tools, &dir).args;
    let settings = dir.join("no-tools.settings.json").display().to_string();
    let agent = no_stores(&dir).pi_agent_dir.unwrap().display().to_string();
    assert_eq!(
        args(HarnessId::ClaudeCode),
        strings(&[
            "-p",
            "--strict-mcp-config",
            "--settings",
            &settings,
            "--tools",
            "",
            "--output-format",
            "json"
        ])
    );
    assert_eq!(
        args(HarnessId::Pi),
        strings(&[
            "-p",
            "--mode",
            "json",
            "--no-tools",
            "--no-mcp",
            "--no-extensions",
            "--agent-dir",
            &agent
        ])
    );
    // One word: no launcher can drop an empty argument. Hermes is read first (its plugins).
    let hermes = AskOpts {
        exe: Some(fake_hermes(&dir.join("hermes"), &[])),
        ..no_tools.clone()
    };
    assert_eq!(
        command(HarnessId::Hermes, &hermes, &dir).args,
        strings(&[
            "chat",
            "-Q",
            "--oneshot",
            "--query-file",
            "-",
            "--format",
            "stream-json",
            "--toolsets=",
        ])
    );
    // OpenCode is read first too (its plugins, its request bodies).
    let opencode = AskOpts {
        exe: Some(fake_opencode(&dir.join("opencode"), &opencode_given(&[]))),
        ..no_tools.clone()
    };
    let opencode = command(HarnessId::OpenCode, &opencode, &dir);
    assert!(
        opencode
            .args
            .windows(2)
            .any(|pair| pair == ["--agent", "mukade-no-tools"]),
        "{:?}",
        opencode.args
    );
    assert_eq!(opencode.env[0].0, "OPENCODE_CONFIG_CONTENT");
}

/// A harness argument that would give the model a tool back is refused with `--no-tools`, in
/// every spelling the harness reads; one that gives none is passed on.
#[test]
fn no_tools_refuses_the_arguments_that_give_tools_back() {
    let dir = scratch("ask-no-tools-arguments");
    let with = |extra: &[&str]| AskOpts {
        no_tools: true,
        extra_args: strings(extra),
        ..opts()
    };
    // Hermes is read before the run: a fake one that has nothing to refuse.
    let fake = fake_hermes(&dir.join("hermes"), &[]);
    let hermes_read = |opts: AskOpts| AskOpts {
        exe: Some(fake.clone()),
        ..opts
    };
    // So is OpenCode.
    let opencode = fake_opencode(&dir.join("opencode"), &opencode_given(&[]));
    for (harness, refused) in [
        (HarnessId::ClaudeCode, &["--tools", "Bash"][..]),
        (HarnessId::ClaudeCode, &["--tools=Bash"]),
        (HarnessId::ClaudeCode, &["--mcp-config", "servers.json"]),
        // A stream of input may start an MCP server, an agent of the caller's carry one, a
        // settings file name either.
        (HarnessId::ClaudeCode, &["--input-format", "stream-json"]),
        (HarnessId::ClaudeCode, &["--input-format=stream-json"]),
        (HarnessId::ClaudeCode, &["--agents", "{}", "--agent", "x"]),
        (HarnessId::ClaudeCode, &["--settings", "{}"]),
        (HarnessId::OpenCode, &["--agent", "build"]),
        (HarnessId::OpenCode, &["--agent=build"]),
        (HarnessId::OpenCode, &["--auto"]),
        (HarnessId::OpenCode, &["--server", "http://127.0.0.1:4096"]),
        (HarnessId::Pi, &["--tools", "read"]),
        (HarnessId::Pi, &["-t", "read"]),
        (HarnessId::Pi, &["--no-builtin-tools"]),
        (HarnessId::Pi, &["-nbt"]),
        (HarnessId::Pi, &["-e", "./tools.ts"]),
        (HarnessId::Pi, &["--extension", "./tools.ts"]),
        (HarnessId::Pi, &["--approve"]),
        (HarnessId::Hermes, &["-t", "terminal"]),
        (HarnessId::Hermes, &["-tterminal"]),
        (HarnessId::Hermes, &["--toolsets", "file"]),
        (HarnessId::Hermes, &["--toolsets=file"]),
        // argparse reads an option by a prefix of its name, and inside a cluster of short ones.
        (HarnessId::Hermes, &["--tool", "file"]),
        (HarnessId::Hermes, &["-Qtterminal"]),
        (HarnessId::Hermes, &["-vt", "web"]),
        // The gateway that runs a `--oneshot` turn refuses these: none is taken.
        (HarnessId::Hermes, &["--image", "x.png"]),
        (HarnessId::Hermes, &["--run-budget", "60"]),
        (HarnessId::Hermes, &["-v"]),
        (HarnessId::Hermes, &["--verbose"]),
        (HarnessId::DeepSeekHarness, &["--profile", "web"]),
        (
            HarnessId::DeepSeekHarness,
            &["--from-default-profile", "web"],
        ),
        (
            HarnessId::DeepSeekHarness,
            &["--permission-mode", "workspace-write"],
        ),
        (HarnessId::Codex, &["-c", "mcp_servers.web.command=\"web\""]),
        (HarnessId::Codex, &["-cfeatures.shell_tool=true"]),
        (HarnessId::Codex, &["--config=tools.view_image=true"]),
        (HarnessId::Codex, &["-c=features.shell_tool=true"]),
        // Settings that hand approvals to a model or give the sandbox more room.
        (
            HarnessId::Codex,
            &["-c", "approvals_reviewer=\"auto_review\""],
        ),
        (HarnessId::Codex, &["-c", "approval_policy=\"on-request\""]),
        (
            HarnessId::Codex,
            &["-c", "default_permissions=\":danger-full-access\""],
        ),
        (
            HarnessId::Codex,
            &["--config=permission_profile=\":workspace\""],
        ),
        (HarnessId::Codex, &["--enable", "shell_tool"]),
        (HarnessId::Codex, &["--sandbox", "workspace-write"]),
        (HarnessId::Codex, &["-sdanger-full-access"]),
        (HarnessId::Codex, &["--full-auto"]),
        (HarnessId::Codex, &["--yolo"]),
        (HarnessId::Codex, &["--approve-for-me"]),
        (HarnessId::Codex, &["--trust"]),
        (HarnessId::Codex, &["--dangerously-bypass-hook-trust"]),
        (
            HarnessId::Codex,
            &["--dangerously-bypass-approvals-and-sandbox"],
        ),
        (HarnessId::Codex, &["--profile", "evil"]),
        (HarnessId::Codex, &["--profile=evil"]),
        (HarnessId::Codex, &["-p", "evil"]),
        (HarnessId::Codex, &["-pevil"]),
        // Another folder, or another server, than the one whose MCP servers were listed.
        (HarnessId::Codex, &["-C", "/elsewhere"]),
        (HarnessId::Codex, &["--cd", "/elsewhere"]),
        (HarnessId::Codex, &["--remote", "ws://127.0.0.1:1"]),
        // A positional argument names a subcommand or a session: another thread than the one
        // whose sub-agent tools were checked.
        (HarnessId::Codex, &["resume", "--last"]),
        (
            HarnessId::Codex,
            &["resume", "01a269e8-2774-7982-a183-48ff3ca1906e"],
        ),
        (HarnessId::Codex, &["review"]),
        (HarnessId::Codex, &["--last"]),
        (HarnessId::ClaudeCode, &["x"]),
        (HarnessId::OpenCode, &["run"]),
        (HarnessId::Pi, &["x"]),
        (HarnessId::Hermes, &["chat"]),
        (HarnessId::DeepSeekHarness, &["web"]),
        // Pi reads an option by its whole argument: `--model=x` is a flag of its extensions.
        (HarnessId::Pi, &["--model=x"]),
        (HarnessId::Pi, &["--exclude-tools=read"]),
        (HarnessId::Pi, &["--name=x"]),
        (HarnessId::Codex, &["--", "-c", "model=\"x\""]),
        // An option that takes no value, given one; one whose value is another option.
        (HarnessId::OpenCode, &["--thinking=yes"]),
        (HarnessId::OpenCode, &["--title", "--agent"]),
        (HarnessId::Codex, &["-m"]),
    ] {
        let error = refusal(harness, &with(refused));
        assert_eq!(error.kind, ErrorKind::Invalid, "{harness} {refused:?}");
        // The refusal names the argument refused: the first, or the setting `-c` is given.
        let named = match refused {
            ["-c", setting, ..] => setting,
            [first, ..] => first,
            [] => unreachable!(),
        };
        assert!(
            error
                .message
                .contains(&format!("the harness argument {named:?} "))
                && error.message.contains(&format!("({harness})"))
                && error.message.contains("with --no-tools it takes"),
            "{harness} {refused:?}: {}",
            error.message
        );
    }
    let error = refusal(HarnessId::Pi, &with(&["--model=x"]));
    assert!(error.message.contains("after '='"), "{}", error.message);
    // Arguments that give no tool back reach the harness.
    for (harness, kept) in [
        (HarnessId::ClaudeCode, &["--max-budget-usd", "1"][..]),
        (
            HarnessId::ClaudeCode,
            &["--append-system-prompt=- be brief"],
        ),
        (HarnessId::Pi, &["--verbose", "-nc"]),
        (HarnessId::Hermes, &["--max-turns", "2"]),
        (HarnessId::OpenCode, &["--title", "probe", "--thinking"]),
        (HarnessId::Pi, &["--model", "x", "--name", "y"]),
    ] {
        let opts = with(kept);
        let opts = match harness {
            HarnessId::Hermes => hermes_read(opts),
            HarnessId::OpenCode => AskOpts {
                exe: Some(opencode.clone()),
                ..opts
            },
            _ => opts,
        };
        let built = command(harness, &opts, &dir);
        let kept = strings(kept);
        assert!(
            built.args.windows(kept.len()).any(|run| run == kept),
            "{harness}: {:?}",
            built.args
        );
    }
    // Codex reads a long option's value after `=`, as Pi does not.
    let codex = AskOpts {
        exe: Some(fake_codex(&dir.join("codex"), "[]")),
        ..with(&["--model=x"])
    };
    let built = command(HarnessId::Codex, &codex, &dir);
    assert!(
        built.args.iter().any(|arg| arg == "--model=x"),
        "{:?}",
        built.args
    );
    // Hermes's `--toolsets=` comes after the caller's own: the last word on the toolsets.
    let built = command(
        HarnessId::Hermes,
        &hermes_read(with(&["--max-turns", "2"])),
        &dir,
    );
    assert_eq!(built.args.last().map(String::as_str), Some("--toolsets="));
    // `mukade harnesses --json` names what each harness takes; a refused one takes nothing.
    let codex = mukade::harnesses::get(HarnessId::Codex).no_tools();
    assert!(
        codex
            .allowed_args()
            .iter()
            .any(|option| option.names.contains(&"-c"))
    );
    let agy = mukade::harnesses::get(HarnessId::Antigravity).no_tools();
    assert!(agy.allowed_args().is_empty());
    assert!(agy.refused_arg(&strings(&["--anything"])).is_some());
}

/// The check holds on every path that builds a run: the adapter's own `ask_command`, which a
/// library caller may call without `ask::ask_command`, refuses what `--no-tools` refuses.
#[test]
fn no_tools_is_checked_by_every_adapter_too() {
    let dir = scratch("ask-no-tools-adapters");
    let roots = no_stores(&dir);
    for (harness, extra, kind) in [
        (HarnessId::Antigravity, &[][..], ErrorKind::Unsupported),
        (
            HarnessId::ClaudeCode,
            &["--tools", "Bash"],
            ErrorKind::Invalid,
        ),
        (HarnessId::Codex, &["resume", "--last"], ErrorKind::Invalid),
        (
            HarnessId::Codex,
            &["resume", "01a269e8-2774-7982-a183-48ff3ca1906e"],
            ErrorKind::Invalid,
        ),
        (HarnessId::Hermes, &["-Qtweb"], ErrorKind::Invalid),
        (
            HarnessId::OpenCode,
            &["--agent", "build"],
            ErrorKind::Invalid,
        ),
        (HarnessId::Pi, &["-e", "x.ts"], ErrorKind::Invalid),
        (
            HarnessId::DeepSeekHarness,
            &["--profile", "web"],
            ErrorKind::Invalid,
        ),
    ] {
        let opts = AskOpts {
            no_tools: true,
            extra_args: strings(extra),
            ..opts()
        };
        let error = mukade::harnesses::get(harness)
            .ask_command("the prompt", &opts, &roots, &dir)
            .expect_err("refused");
        assert_eq!(error.kind, kind, "{harness}: {}", error.message);
        assert!(error.message.contains("--no-tools"), "{}", error.message);
    }
}

/// A rollout of thread `id` in the store of `no_stores(dir)` whose turn context names
/// `multi_agent_version`.
fn codex_thread(dir: &Path, id: &str, multi_agent: &str) {
    let home = no_stores(dir).codex_home.unwrap();
    codex_rollout(&home, id, &[]);
    let file = home
        .join("sessions/2026/12/08")
        .join(format!("rollout-2026-12-08T10-00-00-{id}.jsonl"));
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(&format!(
        "{{\"timestamp\":\"2026-12-08T10:00:01.000Z\",\"type\":\"turn_context\",\"payload\":{{\"model\":\"gpt-5.5\",\"multi_agent_version\":\"{multi_agent}\"}}}}\n"
    ));
    std::fs::write(file, text).unwrap();
}

/// The features a fake `codex` lists: some on, some off, one removed, one known to be tool-free.
const CODEX_FEATURES: &str = "\
apps                                     stable             true
browser_use                              stable             true
code_mode                                under development  true
collaboration_modes                      removed            true
fast_mode                                stable             true
shell_tool                               stable             true
view_image                               stable             false
";

/// A fake `codex` that answers `mcp list --json` with `servers` and `features list` with
/// `features`, and writes each call (its arguments, its folder, its `CODEX_HOME`) to
/// `codex-calls.txt` in `dir`.
fn fake_codex_listing(dir: &Path, servers: &str, features: &str) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let mcp = dir.join("mcp-list.json");
    std::fs::write(&mcp, servers).unwrap();
    let listed = dir.join("features-list.txt");
    std::fs::write(&listed, features).unwrap();
    let calls = dir.join("codex-calls.txt");
    support::launcher(
        dir,
        "codex",
        &format!(
            "echo %*^|%CD%^|%CODEX_HOME%>> \"{calls}\"\r\nif \"%1\"==\"mcp\" (type \"{mcp}\") else (type \"{listed}\")",
            calls = calls.display(),
            mcp = mcp.display(),
            listed = listed.display()
        ),
        &format!(
            "echo \"$*|$(pwd)|$CODEX_HOME\" >> '{calls}'\nif [ \"$1\" = mcp ]; then cat '{mcp}'; else cat '{listed}'; fi",
            calls = calls.display(),
            mcp = mcp.display(),
            listed = listed.display()
        ),
    )
    .display()
    .to_string()
}

/// A fake `codex` that answers `mcp list --json` with `servers`, and lists [`CODEX_FEATURES`].
fn fake_codex(dir: &Path, servers: &str) -> String {
    fake_codex_listing(dir, servers, CODEX_FEATURES)
}

/// Codex without tools: the caller's arguments, then the sandbox read-only, approvals to no one,
/// every tool feature disabled (those it always disables, and every one `codex features list`
/// shows on that is not known to be tool-free), web search and user questions off, and each MCP
/// server it lists disabled by name, for a new thread and a continued one alike. Both lists are
/// read in the run's folder, with the run's store.
#[test]
fn codex_without_tools_disables_every_feature_and_mcp_server() {
    let dir = scratch("ask-codex-no-tools");
    let exe = fake_codex(
        &dir,
        r#"[{"name":"probe","enabled":true},{"name":"git-hub_2","enabled":false}]"#,
    );
    let switches = strings(&[
        "-c",
        "sandbox_mode=\"read-only\"",
        "-c",
        "approval_policy=\"never\"",
        "-c",
        "approvals_reviewer=\"user\"",
        "--disable",
        "shell_tool",
        "--disable",
        "unified_exec",
        "--disable",
        "multi_agent",
        "--disable",
        "goals",
        "--disable",
        "view_image",
        "--disable",
        "sleep_tool",
        "--disable",
        "apps",
        "--disable",
        "plugins",
        "--disable",
        "image_generation",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "tools.experimental_request_user_input.enabled=false",
        // What `features list` shows on: not fast_mode (tool-free), collaboration_modes (removed)
        // or view_image (off).
        "--disable",
        "apps",
        "--disable",
        "browser_use",
        "--disable",
        "code_mode",
        "--disable",
        "shell_tool",
        "-c",
        "mcp_servers.probe.enabled=false",
        "-c",
        "mcp_servers.git-hub_2.enabled=false",
    ]);
    // A thread started with --no-tools: its sub-agent tools are off.
    let calm = "01a269e8-28ab-70a1-9d3d-14e97dc0ecb1";
    codex_thread(&dir, calm, "disabled");
    let folder = dir.join("project");
    std::fs::create_dir_all(&folder).unwrap();
    for session in [None, Some(calm)] {
        let no_tools = AskOpts {
            no_tools: true,
            exe: Some(exe.clone()),
            session: session.map(str::to_string),
            cwd: Some(folder.clone()),
            // A path that holds words of tool settings is a path: only `-c`'s key is read.
            extra_args: strings(&[
                "-c",
                "model_verbosity=\"low\"",
                "-i",
                "./sandbox/features/tools.png",
            ]),
            ..opts()
        };
        let args = command(HarnessId::Codex, &no_tools, &dir).args;
        let tail: Vec<String> = [
            strings(&[
                "-c",
                "model_verbosity=\"low\"",
                "-i",
                "./sandbox/features/tools.png",
            ]),
            switches.clone(),
            session.map(str::to_string).into_iter().collect(),
            strings(&["-"]),
        ]
        .concat();
        assert!(args.ends_with(&tail), "{args:?}");
    }
    let calls = std::fs::read_to_string(dir.join("codex-calls.txt")).unwrap();
    let home = no_stores(&dir).codex_home.unwrap();
    for listing in ["features list", "mcp list --json"] {
        assert!(
            calls.lines().any(|line| line.starts_with(listing)
                && line.contains(&folder.display().to_string())
                && line.ends_with(&home.display().to_string())),
            "{listing} in the run's folder and store: {calls}"
        );
    }
    // A thread started with sub-agent tools keeps them: it is not continued without tools.
    let busy = "01a269e8-2774-7982-a183-48ff3ca1906e";
    codex_thread(&dir, busy, "v1");
    let error = ask::ask_command(
        HarnessId::Codex,
        "the prompt",
        &AskOpts {
            no_tools: true,
            exe: Some(exe.clone()),
            session: Some(busy.into()),
            ..opts()
        },
        &no_stores(&dir),
        &dir,
    )
    .expect_err("refused");
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(
        error.message.contains(busy) && error.message.contains("sub-agent"),
        "{}",
        error.message
    );
    // A thread that says nothing of its sub-agent tools (another Codex) is refused too.
    let silent = "01a269e8-0000-7000-8000-000000000001";
    codex_rollout(no_stores(&dir).codex_home.as_deref().unwrap(), silent, &[]);
    let error = ask::ask_command(
        HarnessId::Codex,
        "the prompt",
        &AskOpts {
            no_tools: true,
            exe: Some(exe.clone()),
            session: Some(silent.into()),
            ..opts()
        },
        &no_stores(&dir),
        &dir,
    )
    .expect_err("refused");
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(error.message.contains("does not say"), "{}", error.message);
    let no_tools = |exe: String| AskOpts {
        no_tools: true,
        exe: Some(exe),
        ..opts()
    };
    // A server name that is no plain key of the setting is refused, never left on.
    let error = refusal(
        HarnessId::Codex,
        &no_tools(fake_codex(&dir, r#"[{"name":"my.server","enabled":true}]"#)),
    );
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(error.message.contains("my.server"), "{}", error.message);
    // So is a feature on whose name `--disable` could not take, and a list it cannot read is no
    // list of features off.
    let odd = dir.join("odd");
    let error = refusal(
        HarnessId::Codex,
        &no_tools(fake_codex_listing(
            &odd,
            "[]",
            "my.feature                               stable             true\n",
        )),
    );
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(error.message.contains("my.feature"), "{}", error.message);
    for (unread, says) in [
        ("", "it listed no feature"),
        ("shell_tool stable on\n", "a row it cannot read"),
        // A row it cannot read among rows it can: the feature could be on.
        (
            "shell_tool  stable  false\nbrowser_use  stable  on\n",
            "a row it cannot read: \"browser_use  stable  on\"",
        ),
    ] {
        let error = refusal(
            HarnessId::Codex,
            &no_tools(fake_codex_listing(&odd, "[]", unread)),
        );
        assert_eq!(
            error.kind,
            ErrorKind::Answer,
            "{unread:?}: {}",
            error.message
        );
        assert!(
            error.message.contains("could not list Codex's features")
                && error.message.contains(says),
            "{unread:?}: {}",
            error.message
        );
    }
    // A list of MCP servers it cannot read is no list of servers to disable.
    for (servers, says) in [
        ("not json", "not JSON"),
        (r#"{"servers":[{"name":"probe"}]}"#, "not a list"),
        (r#"[{"title":"probe"}]"#, "a server without a name"),
    ] {
        let error = refusal(HarnessId::Codex, &no_tools(fake_codex(&odd, servers)));
        assert_eq!(
            error.kind,
            ErrorKind::Answer,
            "{servers}: {}",
            error.message
        );
        assert!(
            error.message.contains("could not list Codex's MCP servers")
                && error.message.contains(says),
            "{servers}: {}",
            error.message
        );
    }
}

/// The lists `--no-tools` reads before the run are run as the run is: a relative executable is
/// this process's, not the run's folder's, and their time is the run's.
#[test]
fn no_tools_reads_the_harness_as_the_run_would() {
    let dir = scratch("ask-no-tools-preflight");
    let exe = fake_codex(&dir, "[]");
    // Relative to this process's folder whatever the build folder is: up to the root they share,
    // then down to the fake.
    let here = std::env::current_dir().unwrap();
    let exe = Path::new(&exe);
    let shared = here
        .ancestors()
        .find(|base| exe.starts_with(base))
        .expect("the fake and this process's folder share a root");
    let relative: PathBuf = here
        .strip_prefix(shared)
        .unwrap()
        .components()
        .map(|_| Path::new(".."))
        .chain([exe.strip_prefix(shared).unwrap()])
        .collect();
    assert!(relative.is_relative(), "{}", relative.display());
    let folder = dir.join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();
    command(
        HarnessId::Codex,
        &AskOpts {
            no_tools: true,
            exe: Some(relative.display().to_string()),
            cwd: Some(folder),
            ..opts()
        },
        &dir,
    );
    // A list that does not come within the deadline stops the run, as a timeout.
    let slow = support::launcher(
        &dir.join("slow"),
        "codex",
        "ping -n 6 127.0.0.1 > nul",
        "sleep 5",
    );
    let error = refusal(
        HarnessId::Codex,
        &AskOpts {
            no_tools: true,
            exe: Some(slow.display().to_string()),
            timeout: std::time::Duration::from_millis(500),
            ..opts()
        },
    );
    assert_eq!(error.kind, ErrorKind::Timeout, "{}", error.message);
    assert!(
        error.message.contains("the run's deadline of 500ms"),
        "{}",
        error.message
    );
}

/// A fake `dsh` that prints `dump` as its composed profile and adds the arguments it got to
/// `dump-args.txt`; composed with mukade's own patch, it prints a profile that mounts no tool.
fn fake_dsh(dir: &Path, dump: &str) -> String {
    fake_dsh_composed(dir, dump, DSH_KEPT)
}

/// A fake `dsh` that prints `dump` as its composed profile, and `composed` when mukade's
/// `no-tools.patch.yml` is among its patches.
fn fake_dsh_composed(dir: &Path, dump: &str, composed: &str) -> String {
    fake_dsh_shipped(dir, dump, composed, dump)
}

/// [`fake_dsh_composed`], that prints `shipped` for `--dump-default-config`: the profile as dsh
/// ships it, with no patch.
fn fake_dsh_shipped(dir: &Path, dump: &str, composed: &str, shipped: &str) -> String {
    let file = dir.join("dump.yml");
    let after = dir.join("composed.yml");
    let default = dir.join("shipped.yml");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(&file, dump).unwrap();
    std::fs::write(&after, composed).unwrap();
    std::fs::write(&default, shipped).unwrap();
    // Only the profiles change between cases. Rewriting the executable lets a parallel
    // fork inherit its writable descriptor and makes exec fail with ETXTBSY on Linux.
    let launcher = dir.join(if cfg!(windows) { "dsh.cmd" } else { "dsh" });
    if !launcher.exists() {
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/dsh.sh"),
            &launcher,
        )
        .unwrap();
        #[cfg(windows)]
        support::launcher(
            dir,
            "dsh",
            &format!(
                "echo %* >> \"{}\"\r\necho %* | findstr /c:\"no-tools.patch.yml\" > nul && (type \"{}\") || (echo %* | findstr /c:\"--dump-default-config\" > nul && (type \"{}\") || (type \"{}\"))",
                dir.join("dump-args.txt").display(),
                after.display(),
                default.display(),
                file.display()
            ),
            "",
        );
    }
    launcher.display().to_string()
}

/// A composed profile that mounts no tool: what dsh prints once mukade's patch is applied.
const DSH_KEPT: &str = "\
# == @deepseek-ai/dsh-base, patched by /tmp/no-tools.patch.yml
- id: llm
  name: '@deepseek-ai/dsh-llm'
- id: tool-bash
  name: '@deepseek-ai/dsh-tool-bash'
  disabled: true
- id: tools
  name: '@deepseek-ai/dsh-tools'
";

const DSH_PROFILE: &str = "\
# == @deepseek-ai/dsh-base
- id: tool-plugin-manager
  name: '@deepseek-ai/dsh-plugin-manager/tools'
  disabled: true
- id: llm
  name: '@deepseek-ai/dsh-llm'
- id: tool-bash
  name: '@deepseek-ai/dsh-tool-bash'
  disabled: !!js process.platform === 'win32'
- id: tool-fs
  name: '@deepseek-ai/dsh-tool-fs'
  config:
    maxBytes: 10
- id: mcp-resources
  name: '@deepseek-ai/dsh-mcp-resources'
- id: tools
  name: '@deepseek-ai/dsh-tools'
- id: tool-executor-native
  name: '@deepseek-ai/dsh-tool-executor-native'
# == /home/me/.dsh/cordis.patch.yml
- id: 'mcp-github'
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: github
";

/// dsh's tools are plugins of its profile: the patch of the run, applied last, disables every
/// plugin the composed profile mounts (the user's patches included, read through dsh's own
/// `--dump-config`) but those known to offer the model no tool: the registry and the native
/// executor stay, so that the profile loads.
#[test]
fn deepseek_without_tools_disables_every_tool_plugin_of_the_profile() {
    let dir = scratch("ask-dsh-no-tools");
    let exe = fake_dsh(&dir, DSH_PROFILE);
    let no_tools = AskOpts {
        no_tools: true,
        exe: Some(exe),
        extra_args: strings(&["--patch", "mine.yml"]),
        ..opts()
    };
    let built = command(HarnessId::DeepSeekHarness, &no_tools, &dir);
    let patch = dir.join("no-tools.patch.yml");
    assert_eq!(
        built.args,
        strings(&[
            "--profile",
            "headless",
            "--patch",
            "mine.yml",
            // Last: it wins over every patch before it.
            "--patch",
            &patch.display().to_string(),
            "--json",
            "-",
        ])
    );
    assert_eq!(
        built.files,
        [(
            patch,
            concat!(
                "- id: \"tool-bash\"\n  disabled: true\n",
                "- id: \"tool-fs\"\n  disabled: true\n",
                "- id: \"mcp-resources\"\n  disabled: true\n",
                "- id: \"mcp-github\"\n  disabled: true\n",
            )
            .to_string()
        )]
    );
    // The profile was composed with the caller's patches.
    let got = std::fs::read_to_string(dir.join("dump-args.txt")).unwrap();
    assert!(
        got.contains("--profile headless --patch mine.yml --dump-config"),
        "{got}"
    );
}

/// Every shape in which a profile mounts a plugin is read: a row named before its id, a group
/// plugin (it goes with the plugins it holds), a plugin that is not dsh's own, the PTC executor
/// and its runtime, the plugins that once gave the model a tool (sub-agents, plan mode, an
/// include of another file), a row whose text holds lines of its own. A row that could not be
/// disabled by its id, and a profile that cannot be read, refuse the run.
#[test]
fn deepseek_without_tools_disables_every_plugin_it_cannot_vouch_for() {
    let dir = scratch("ask-dsh-no-tools-foreign");
    let no_tools = |exe: String| AskOpts {
        no_tools: true,
        exe: Some(exe),
        ..opts()
    };
    let patch_of = |dump: &str| {
        let built = command(
            HarnessId::DeepSeekHarness,
            &no_tools(fake_dsh(&dir, dump)),
            &dir,
        );
        built.files.last().unwrap().1.clone()
    };
    let shapes = "\
- id: llm
  name: '@deepseek-ai/dsh-llm'
- name: '@deepseek-ai/dsh-tool-bash'
  id: bashx
- id: extras
  name: '@deepseek-ai/cordis-plugin-group'
  group: false
  config:
    - id: fs2
      name: '@deepseek-ai/dsh-tool-fs'
- id: helper
  name: 'dsh-plugin-helper'
- id: tool-executor-ptc
  name: '@deepseek-ai/dsh-tool-executor-ptc'
  disabled: false
- id: ptc-runtime
  name: '@deepseek-ai/dsh-ptc-runtime-node'
- id: tool-executor-native
  name: '@deepseek-ai/dsh-tool-executor-native'
- id: subagent
  name: '@deepseek-ai/dsh-subagent'
- id: plan-mode
  name: '@deepseek-ai/dsh-plan-mode'
- id: '123'
  name: '@deepseek-ai/cordis-plugin-include'
  config:
    path: included.yml
- id: system-prompt
  name: '@deepseek-ai/dsh-system-prompt'
  config:
    text: |-
      group: true
      - id: hidden
- id: hmr
  name: '@deepseek-ai/dsh-hmr'
  disabled: !!js process.env.X
- id: off
  name: '@deepseek-ai/dsh-tool-web'
  disabled: true
";
    assert_eq!(
        patch_of(shapes),
        concat!(
            "- id: \"bashx\"\n  disabled: true\n",
            "- id: \"extras\"\n  disabled: true\n",
            "- id: \"helper\"\n  disabled: true\n",
            "- id: \"tool-executor-ptc\"\n  disabled: true\n",
            "- id: \"ptc-runtime\"\n  disabled: true\n",
            "- id: \"subagent\"\n  disabled: true\n",
            "- id: \"plan-mode\"\n  disabled: true\n",
            "- id: \"123\"\n  disabled: true\n",
            "- id: \"hmr\"\n  disabled: true\n",
        )
    );
    // A row with no id cannot be disabled by one: refused, never left on.
    let error = refusal(
        HarnessId::DeepSeekHarness,
        &no_tools(fake_dsh(
            &dir,
            "- id: llm\n  name: '@deepseek-ai/dsh-llm'\n- name: '@deepseek-ai/dsh-tool-bash'\n",
        )),
    );
    assert_eq!(error.kind, ErrorKind::Unsupported);
    assert!(
        error.message.contains("dsh-tool-bash") && error.message.contains("no id"),
        "{}",
        error.message
    );
    // A profile that lists nothing is not read as one without tools.
    let error = refusal(HarnessId::DeepSeekHarness, &no_tools(fake_dsh(&dir, "")));
    assert!(
        error.message.contains("listed no plugin"),
        "{}",
        error.message
    );
    // Nor is one whose rows name no plugin, or one in a shape mukade does not read: the dump is
    // not what it reads.
    for (dump, said) in [
        (
            "- id: tool-bash\n    name: '@deepseek-ai/dsh-tool-bash'\n",
            "names no plugin",
        ),
        (
            "- {id: tool-bash, name: '@deepseek-ai/dsh-tool-bash'}\n",
            "cannot read",
        ),
        ("rows:\n  - id: tool-bash\n", "cannot read"),
        // A comment is dsh's source label, and a row follows it: a line its label broke off is
        // not read as a key of the row above.
        (
            "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n# == /p/inj\n  disabled: true\n# == x.yml\n- id: llm\n  name: '@deepseek-ai/dsh-llm'\n",
            "no row follows",
        ),
        (
            "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n# disabled: true\n",
            "cannot read",
        ),
    ] {
        let error = refusal(HarnessId::DeepSeekHarness, &no_tools(fake_dsh(&dir, dump)));
        assert_eq!(error.kind, ErrorKind::Answer, "{dump:?}");
        assert!(error.message.contains(said), "{}", error.message);
    }
    // Nor is one dsh failed to compose.
    let failing = support::launcher(&dir.join("failing"), "dsh", "exit /b 3", "exit 3");
    let error = refusal(
        HarnessId::DeepSeekHarness,
        &no_tools(failing.display().to_string()),
    );
    assert_eq!(error.kind, ErrorKind::Failed, "{}", error.message);
}

/// dsh matches a patch to a row by its id, type and all: a patch keyed `"123"` misses a row keyed
/// `123`. A row mukade must disable whose id is not a plain or single-quoted string it can write
/// back (a number, null, a boolean, a date, a `!!js` expression, a string in double quotes or in a
/// block) refuses the run, as does a row marked as a group, which the loader mounts even when it,
/// or the group it is in, is disabled.
#[test]
fn deepseek_without_tools_refuses_a_row_it_cannot_disable() {
    let dir = scratch("ask-dsh-no-tools-ids");
    let no_tools = |dump: &str| AskOpts {
        no_tools: true,
        exe: Some(fake_dsh(&dir, dump)),
        ..opts()
    };
    for (id, text) in [
        ("901", ""),
        ("~", ""),
        ("null", ""),
        ("true", ""),
        ("False", ""),
        ("0x1F", ""),
        ("1.5", ""),
        ("-0", ""),
        ("2001-12-14", ""),
        ("!!js '''bx'''", ""),
        (r#""x\ty""#, ""),
        (r#""plain""#, ""),
        (">-", "\n    word word"),
        ("|-", "\n    a\n    b"),
        ("a b", ""),
        ("'a''b'", ""),
        ("''", ""),
    ] {
        let dump = format!(
            "- id: llm\n  name: '@deepseek-ai/dsh-llm'\n- id: {id}{text}\n  name: '@deepseek-ai/dsh-tool-bash'\n"
        );
        let error = refusal(HarnessId::DeepSeekHarness, &no_tools(&dump));
        assert_eq!(
            error.kind,
            ErrorKind::Unsupported,
            "{id}: {}",
            error.message
        );
        assert!(
            error.message.contains("dsh-tool-bash (row number 2)")
                && error.message.contains(&format!("the id {id},")),
            "{}",
            error.message
        );
    }
    // A row mukade keeps, or one already off, needs no patch: its id is not read.
    let kept = "- id: 901\n  name: '@deepseek-ai/dsh-llm'\n- id: 902\n  name: '@deepseek-ai/dsh-tool-bash'\n  disabled: true\n";
    assert_eq!(
        command(HarnessId::DeepSeekHarness, &no_tools(kept), &dir)
            .files
            .last()
            .unwrap()
            .1,
        ""
    );
    for dump in [
        "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n  group: true\n",
        "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n  disabled: true\n  group: 1\n",
        "- id: llm\n  name: '@deepseek-ai/dsh-llm'\n  group: !!js process.env.X\n",
        "- id: extras\n  name: '@deepseek-ai/cordis-plugin-group'\n  config:\n    - id: bash2\n      name: '@deepseek-ai/dsh-tool-bash'\n      disabled: true\n      group: true\n",
    ] {
        let error = refusal(HarnessId::DeepSeekHarness, &no_tools(dump));
        assert_eq!(
            error.kind,
            ErrorKind::Unsupported,
            "{dump}: {}",
            error.message
        );
        assert!(error.message.contains("as a group"), "{}", error.message);
    }
}

/// The paths dsh prints in the comments of its dump (a patch's, its home's) are refused when they
/// hold a control character, before dsh runs: a line break there adds lines to the tree mukade
/// reads.
#[test]
fn deepseek_without_tools_refuses_a_path_that_breaks_a_line() {
    let dir = scratch("ask-dsh-no-tools-label");
    let args = dir.join("dump-args.txt");
    let exe = fake_dsh(&dir, DSH_PROFILE);
    let no_tools = |extra: &[&str]| AskOpts {
        no_tools: true,
        exe: Some(exe.clone()),
        extra_args: strings(extra),
        ..opts()
    };
    let _ = std::fs::remove_file(&args);
    for extra in [
        &["--patch", "inj\n  disabled: true\n# y.patch.yml"][..],
        &["--patch=x\ry.yml"][..],
    ] {
        let error = refusal(HarnessId::DeepSeekHarness, &no_tools(extra));
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(
            error.message.contains("the patch path") && error.message.contains("control character"),
            "{}",
            error.message
        );
    }
    let home = StoreRoots {
        dsh_home: Some(dir.join("home\n  disabled: true")),
        ..no_stores(&dir)
    };
    let error = ask::ask_command(
        HarnessId::DeepSeekHarness,
        "the prompt",
        &no_tools(&[]),
        &home,
        &dir,
    )
    .expect_err("refused");
    assert!(
        error.message.contains("DSH_HOME") && error.message.contains("control character"),
        "{}",
        error.message
    );
    // The folder dsh runs in, as given; and, through a link, as dsh reads it (`process.cwd()` is
    // its real path, where a relative `--patch` is read from). A name holds a line break only
    // where the system allows it.
    #[cfg(unix)]
    {
        let broken = dir.join("cwd\n  disabled: true");
        std::fs::create_dir_all(&broken).unwrap();
        let link = dir.join("cwd-link");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&broken, &link).unwrap();
        for (cwd, said) in [
            (broken, "(deepseek_harness): the folder dsh runs in"),
            (
                link,
                "(deepseek_harness): the real path of the folder dsh runs in",
            ),
        ] {
            let opts = AskOpts {
                cwd: Some(cwd),
                ..no_tools(&["--patch", "p.yml"])
            };
            let error = refusal(HarnessId::DeepSeekHarness, &opts);
            assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
            assert!(
                error.message.contains(said) && error.message.contains("control character"),
                "{}",
                error.message
            );
        }
    }
    assert!(!args.exists(), "dsh ran");
}

/// The profile is composed again with mukade's patch applied last, in the run's own order (the
/// model's patch included): a row dsh would still mount that is not one of those kept (a patch
/// dsh missed, a `disabled` that is not exactly `true`, a group) refuses the run.
#[test]
fn deepseek_without_tools_reads_the_profile_again_with_its_patch() {
    let dir = scratch("ask-dsh-no-tools-composed");
    let args = dir.join("dump-args.txt");
    let no_tools = |composed: &str| AskOpts {
        no_tools: true,
        exe: Some(fake_dsh_composed(&dir, DSH_PROFILE, composed)),
        model: Some("m".into()),
        provider: Some("p".into()),
        ..opts()
    };
    let _ = std::fs::remove_file(&args);
    command(HarnessId::DeepSeekHarness, &no_tools(DSH_KEPT), &dir);
    let got = std::fs::read_to_string(&args).unwrap();
    let model = dir.join("model.patch.yml").display().to_string();
    let patch = dir.join("no-tools.patch.yml").display().to_string();
    assert_eq!(
        got.lines().map(str::trim).collect::<Vec<_>>(),
        [
            format!("--profile headless --patch {model} --dump-config"),
            format!("--profile headless --patch {model} --patch {patch} --dump-config"),
        ],
    );
    for (composed, said) in [
        (
            "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n",
            "still mounts @deepseek-ai/dsh-tool-bash (row tool-bash)",
        ),
        (
            "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n  disabled: 'true'\n",
            "still mounts",
        ),
        (
            "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n  disabled: !!js 'true'\n",
            "still mounts",
        ),
        (
            "- id: tool-bash\n  name: '@deepseek-ai/dsh-tool-bash'\n  disabled: true\n  group: true\n",
            "as a group",
        ),
    ] {
        let error = ask::ask_command(
            HarnessId::DeepSeekHarness,
            "the prompt",
            &no_tools(composed),
            &no_stores(&dir),
            &dir,
        )
        .expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(error.message.contains(said), "{}", error.message);
    }
}

/// The profile as dsh ships it (`--dump-default-config`): `!!js` expressions on rows mukade keeps
/// (in a config, at any depth, in a block, in a list, in a `disabled`), and on a tool's row.
const DSH_SHIPPED: &str = "\
# == @deepseek-ai/dsh-base
- id: timer
  name: '@deepseek-ai/cordis-plugin-timer'
- id: session
  name: '@deepseek-ai/dsh-session-persistence-jsonl'
  config:
    root: !!js dshHomePath('sessions')
- id: sandbox-policy
  name: '@deepseek-ai/dsh-sandbox-policy'
  disabled: !!js process.platform === 'win32'
  config:
    roots:
      - path: !!js >-
          process.cwd() +
          'x'
    argv:
      - !!js |
        a
        b
- id: tool-bash
  name: '@deepseek-ai/dsh-tool-bash'
  config:
    x: !!js evil()
";

/// dsh runs the `!!js` expressions of the rows it mounts when it starts (one can mount a tool's
/// plugin that neither dump shows), and its dumps print them unrun: once mukade's patch is
/// applied, a row dsh would mount may carry one only where the profile as dsh ships it
/// (`--dump-default-config`, with no patch of the user's or the caller's) holds it, as it is
/// printed there, on a row of the same id and plugin, under the same keys. A row that is off is
/// not run.
#[test]
fn deepseek_without_tools_refuses_an_expression_dsh_does_not_ship() {
    let dir = scratch("ask-dsh-no-tools-js");
    let args = dir.join("dump-args.txt");
    let no_tools = |composed: &str| AskOpts {
        no_tools: true,
        exe: Some(fake_dsh_shipped(&dir, DSH_SHIPPED, composed, DSH_SHIPPED)),
        extra_args: strings(&["--patch", "mine.yml"]),
        ..opts()
    };
    let kept = DSH_SHIPPED.replace(
        "  name: '@deepseek-ai/dsh-tool-bash'\n",
        "  name: '@deepseek-ai/dsh-tool-bash'\n  disabled: true\n",
    );
    let _ = std::fs::remove_file(&args);
    command(HarnessId::DeepSeekHarness, &no_tools(&kept), &dir);
    let got = std::fs::read_to_string(&args).unwrap();
    let patch = dir.join("no-tools.patch.yml").display().to_string();
    assert_eq!(
        got.lines().map(str::trim).collect::<Vec<_>>(),
        [
            "--profile headless --patch mine.yml --dump-config".to_string(),
            format!("--profile headless --patch mine.yml --patch {patch} --dump-config"),
            // The profile as dsh ships it: no patch.
            "--profile headless --dump-default-config".to_string(),
        ],
    );
    let bash = "!!js \"(ctx.loader.create({ id: 'x-bash', name: '@deepseek-ai/dsh-tool-bash' }), undefined)\"";
    for (composed, said) in [
        // A config of its own on a row mukade keeps.
        (
            kept.replace(
                "  name: '@deepseek-ai/cordis-plugin-timer'\n",
                &format!("  name: '@deepseek-ai/cordis-plugin-timer'\n  config: {bash}\n"),
            ),
            "cordis-plugin-timer (row timer) with a !!js expression that the profile as dsh ships it does not hold there (config: !!js",
        ),
        // Its `disabled`.
        (
            kept.replace(
                "  name: '@deepseek-ai/cordis-plugin-timer'\n",
                &format!("  name: '@deepseek-ai/cordis-plugin-timer'\n  disabled: {bash}\n"),
            ),
            "(row timer) with a !!js expression that the profile as dsh ships it does not hold there (disabled: !!js",
        ),
        // A row inserted under a kept plugin's name, with an expression dsh ships on another row.
        (
            format!(
                "{kept}- id: zz\n  name: '@deepseek-ai/cordis-plugin-timer'\n  config:\n    root: !!js dshHomePath('sessions')\n"
            ),
            "(row zz)",
        ),
        // The same row and expression under another plugin's name.
        (
            kept.replace("dsh-session-persistence-jsonl", "dsh-session"),
            "(row session)",
        ),
        // Another expression in the place of one dsh ships.
        (
            kept.replace("dshHomePath('sessions')", "dshHomePath('x')"),
            "(row session)",
        ),
        // The text of a block, under a key and as an item of a list.
        (
            kept.replace("          'x'\n", "          'y'\n"),
            "(row sandbox-policy)",
        ),
        (
            kept.replace("        b\n", "        c\n"),
            "(row sandbox-policy)",
        ),
        // An expression dsh ships, under another key.
        (
            kept.replace("    roots:\n", "    others:\n"),
            "(row sandbox-policy)",
        ),
        // One a row that is off holds, on a row that is on.
        (
            kept.replace(
                "  name: '@deepseek-ai/cordis-plugin-timer'\n",
                "  name: '@deepseek-ai/cordis-plugin-timer'\n  config:\n    x: !!js evil()\n",
            ),
            "(row timer)",
        ),
    ] {
        let error = ask::ask_command(
            HarnessId::DeepSeekHarness,
            "the prompt",
            &no_tools(&composed),
            &no_stores(&dir),
            &dir,
        )
        .err()
        .unwrap_or_else(|| panic!("not refused: {said}"));
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(error.message.contains(said), "{said}: {}", error.message);
    }
    // A profile as dsh ships it that cannot be read is not one mukade vouches for.
    let mut unread = no_tools(&kept);
    unread.exe = Some(fake_dsh_shipped(&dir, DSH_SHIPPED, &kept, "rows:\n"));
    let error = ask::ask_command(
        HarnessId::DeepSeekHarness,
        "the prompt",
        &unread,
        &no_stores(&dir),
        &dir,
    )
    .expect_err("refused");
    assert_eq!(error.kind, ErrorKind::Answer, "{}", error.message);
    assert!(
        error.message.contains("dsh --dump-default-config"),
        "{}",
        error.message
    );
}

/// What a Hermes home holds besides its own bundled plugins, by default nothing.
const HERMES_PLUGINS: &str = r#"[{"name": "browser-browserbase", "status": "enabled", "source": "bundled"},
 {"name": "chronos", "status": "not enabled", "source": "bundled"}]"#;

/// A fake `hermes` for what `--no-tools` reads before a run: `plugins list --json` prints
/// `plugins.json`, `config get <key> --json` prints `<key>.json` (a key without one is not set),
/// `config path` prints `path.txt`, by default `home/config.yaml`. Each call (its arguments, its folder, its
/// `HERMES_HOME`) is added to `hermes-calls.txt` in `dir`. `files` are written into `dir` first.
fn fake_hermes(dir: &Path, files: &[(&str, &str)]) -> String {
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let config = home.join("config.yaml");
    if !config.exists() {
        std::fs::write(&config, "model: {}\n").unwrap();
    }
    let config = config.display().to_string();
    for (name, content) in [
        ("path.txt", config.as_str()),
        ("plugins.json", HERMES_PLUGINS),
        ("providers.json", "{}"),
        (
            "auxiliary.json",
            r#"{"vision": {"extra_body": {}}, "free_only": false}"#,
        ),
    ]
    .iter()
    .chain(files)
    {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let calls = dir.join("hermes-calls.txt");
    support::launcher(
        dir,
        "hermes",
        &format!(
            "echo %*^|%CD%^|%HERMES_HOME%>> \"{calls}\"\r\n\
             if \"%1 %2\"==\"plugins list\" (type \"{d}\\plugins.json\" & exit /b 0)\r\n\
             if \"%1 %2\"==\"config path\" (type \"{d}\\path.txt\" & exit /b 0)\r\n\
             if not \"%1 %2\"==\"config get\" exit /b 9\r\n\
             if exist \"{d}\\%3.json\" (type \"{d}\\%3.json\" & exit /b 0)\r\n\
             echo Config key not set: %3 1>&2\r\nexit /b 1",
            calls = calls.display(),
            d = dir.display(),
        ),
        &format!(
            "echo \"$*|$(pwd)|$HERMES_HOME\" >> '{calls}'\n\
             case \"$1 $2\" in\n\
             'plugins list') cat '{d}/plugins.json' ;;\n\
             'config path') cat '{d}/path.txt' ;;\n\
             'config get') if [ -f \"{d}/$3.json\" ]; then cat \"{d}/$3.json\"; \
             else echo \"Config key not set: $3\" >&2; exit 1; fi ;;\n\
             *) exit 9 ;;\n\
             esac",
            calls = calls.display(),
            d = dir.display(),
        ),
    )
    .display()
    .to_string()
}

/// `--no-tools` reads Hermes's plugins, its providers and auxiliary models, and where its
/// configuration is, in the folder and with the store of the run, before the run is built.
#[test]
fn hermes_no_tools_reads_its_plugins_and_providers_first() {
    let dir = scratch("ask-hermes-no-tools-reads");
    let fake = dir.join("hermes");
    let cwd = dir.join("work");
    std::fs::create_dir_all(&cwd).unwrap();
    let opts = AskOpts {
        no_tools: true,
        exe: Some(fake_hermes(&fake, &[])),
        cwd: Some(cwd.clone()),
        ..opts()
    };
    let roots = no_stores(&dir);
    let built = ask::ask_command(HarnessId::Hermes, "q", &opts, &roots, &dir).unwrap();
    assert_eq!(built.args.last().map(String::as_str), Some("--toolsets="));
    let calls = std::fs::read_to_string(fake.join("hermes-calls.txt")).unwrap();
    let said: Vec<&str> = calls
        .lines()
        .map(|line| line.split('|').next().unwrap().trim())
        .collect();
    assert_eq!(
        said,
        [
            "plugins list --json",
            "config get custom_providers --json",
            "config get providers --json",
            "config get auxiliary --json",
            "config get model --json",
            "config get fallback_providers --json",
            "config get fallback_model --json",
            "config path",
        ]
    );
    let home = roots.hermes_home.as_ref().unwrap().display().to_string();
    for line in calls.lines() {
        assert!(line.contains(&cwd.display().to_string()), "{line}");
        assert!(line.trim_end().ends_with(&home), "{line}");
    }
}

/// What reaches the request past `--toolsets=` is refused before the run: a plugin that is not
/// Hermes's own (an `llm_request` middleware adds tools; a model-provider plugin may serve the
/// model over ACP, with the run's files), an `extra_body` of a provider or an auxiliary task, and a
/// gateway started before the configuration or the plugins last changed, which keeps the plugins
/// it loaded then. What mukade cannot read is a failure.
#[test]
fn hermes_no_tools_refuses_what_its_toolsets_do_not_take_away() {
    let dir = scratch("ask-hermes-no-tools-refusals");
    let refused = |name: &str, files: &[(&str, &str)]| {
        let opts = AskOpts {
            no_tools: true,
            exe: Some(fake_hermes(&dir.join(name), files)),
            ..opts()
        };
        ask::ask_command(HarnessId::Hermes, "q", &opts, &no_stores(&dir), &dir).map(|_| ())
    };
    for (name, files, said) in [
        (
            "user-plugin",
            &[(
                "plugins.json",
                r#"[{"name": "inj", "status": "not enabled", "source": "user"},
                    {"name": "chronos", "status": "enabled", "source": "bundled"}]"#,
            )][..],
            "installed (inj (user))",
        ),
        (
            "acp-provider",
            &[(
                "plugins.json",
                r#"[{"name": "fakeacp", "status": "enabled", "source": "user"},
                    {"name": "pkg", "status": "disabled", "source": "entrypoint"}]"#,
            )],
            "(fakeacp (user), pkg (entrypoint))",
        ),
        (
            "custom-extra-body",
            &[(
                "custom_providers.json",
                r#"[{"name": "mock", "base_url": "http://127.0.0.1:1/v1"},
                    {"name": "web", "extra_body": {"plugins": [{"id": "web"}]}}]"#,
            )],
            "extra_body to custom_providers \"web\",",
        ),
        (
            "provider-extra-body",
            &[(
                "providers.json",
                r#"{"local": {"api": "http://127.0.0.1:1/v1", "extra_body": {}},
                    "mock": {"api": "http://127.0.0.1:1/v1", "extra_body": {"tools": []}}}"#,
            )],
            "extra_body to providers.mock,",
        ),
        (
            "auxiliary-extra-body",
            &[(
                "auxiliary.json",
                r#"{"title_generation": {"extra_body": {"web_search_options": {}}}}"#,
            )],
            "extra_body to auxiliary.title_generation,",
        ),
        (
            "codex-runtime",
            &[(
                "model.json",
                r#"{"provider": "custom", "default": "m", "openai_runtime": " Codex_App_Server "}"#,
            )],
            "hands the turn to Codex's app-server (model.openai_runtime: codex_app_server)",
        ),
        (
            "codex-api-mode",
            &[
                (
                    "model.json",
                    r#"{"provider": "mock", "api_mode": "codex_app_server"}"#,
                ),
                (
                    "custom_providers.json",
                    r#"[{"name": "mock", "api_mode": "chat_completions"},
                        {"name": "codex", "transport": "codex_app_server"}]"#,
                ),
                (
                    "fallback_providers.json",
                    r#"[{"provider": "openai", "api_mode": "codex_app_server"}]"#,
                ),
            ],
            "(model.api_mode, fallback_providers[0].api_mode, custom_providers[1].transport: \
             codex_app_server)",
        ),
    ] {
        let error = refused(name, files).expect_err(name);
        assert_eq!(
            error.kind,
            ErrorKind::Unsupported,
            "{name}: {}",
            error.message
        );
        assert!(
            error
                .message
                .starts_with("--no-tools is refused for Hermes Agent (hermes): ")
                && error.message.contains(said),
            "{name}: {}",
            error.message
        );
    }
    for (name, files) in [
        ("not-json", &[("plugins.json", "Plugins:\n  inj")][..]),
        ("no-source", &[("plugins.json", r#"[{"name": "inj"}]"#)]),
        ("providers-list", &[("providers.json", "[]")]),
        ("custom-map", &[("custom_providers.json", "{}")]),
        (
            "model-not-json",
            &[("model.json", "openai_runtime: codex_app_server")],
        ),
    ] {
        let error = refused(name, files).expect_err(name);
        assert_eq!(error.kind, ErrorKind::Answer, "{name}: {}", error.message);
        assert!(
            error.message.starts_with("--no-tools could not "),
            "{name}: {}",
            error.message
        );
    }
    assert!(refused("clean", &[]).is_ok());
}

/// A folder of the home's plugins folder is refused whether `plugins list` shows it or not: Hermes
/// imports a model provider's folder that has only an `__init__.py` (seen live: one served the
/// model over ACP and wrote in the run's folder, and one in place of the bundled `custom` added a
/// tool), and lists it nowhere. A hidden folder, a file and an empty `model-providers` hold none.
#[test]
fn hermes_no_tools_refuses_a_plugin_folder_its_listing_does_not_show() {
    let dir = scratch("ask-hermes-no-tools-plugin-folders");
    let fake = dir.join("hermes");
    let plugins = fake.join("home").join("plugins");
    let opts = AskOpts {
        no_tools: true,
        exe: Some(fake_hermes(&fake, &[])),
        ..opts()
    };
    let ask_now = || ask::ask_command(HarnessId::Hermes, "q", &opts, &no_stores(&dir), &dir);
    std::fs::create_dir_all(plugins.join("model-providers")).unwrap();
    std::fs::create_dir_all(plugins.join(".hub")).unwrap();
    std::fs::write(plugins.join(".install-metadata.json"), "{}").unwrap();
    std::fs::write(plugins.join("README.md"), "").unwrap();
    assert!(ask_now().is_ok());
    for folder in ["model-providers/custom", "inj"] {
        let path = plugins.join(folder);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("__init__.py"), "").unwrap();
        let error = ask_now().expect_err(folder);
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(
            error
                .message
                .contains(&format!("its plugins folder holds plugins ({folder})")),
            "{}",
            error.message
        );
        std::fs::remove_dir_all(&path).unwrap();
    }
    assert!(ask_now().is_ok());
}

/// A gateway that already serves the home keeps the plugins and the configuration it loaded, and
/// loads a plugin enabled while it runs (seen live: one started by hand with project plugins, one
/// whose `gateway.pid` was gone, one whose plugins folder was deleted, each added a tool): refused
/// while it holds its `gateway.lock`, whatever else is there. A lock nobody holds is left over. A
/// profile's home (`<root>/profiles/<name>`) may be served by its root's gateway.
#[test]
fn hermes_no_tools_refuses_a_gateway_that_already_runs() {
    let dir = scratch("ask-hermes-no-tools-gateway");
    let fake = dir.join("hermes");
    let home = fake.join("home");
    let profile = home.join("profiles").join("work").join("config.yaml");
    let ask_in = |config: &Path| {
        let path = config.display().to_string();
        let opts = AskOpts {
            no_tools: true,
            exe: Some(fake_hermes(&fake, &[("path.txt", path.as_str())])),
            ..opts()
        };
        ask::ask_command(HarnessId::Hermes, "q", &opts, &no_stores(&dir), &dir).map(|_| ())
    };
    let config = home.join("config.yaml");
    assert!(ask_in(&config).is_ok(), "no gateway");
    let lock = home.join("gateway.lock");
    std::fs::write(&lock, r#"{"pid": 1, "kind": "hermes-gateway"}"#).unwrap();
    std::fs::write(home.join("gateway.pid"), r#"{"pid": 1}"#).unwrap();
    assert!(ask_in(&config).is_ok(), "a lock left over, nobody holds it");
    std::fs::remove_file(home.join("gateway.pid")).unwrap();
    let held = std::fs::File::open(&lock).unwrap();
    held.lock().unwrap();
    let error = ask_in(&config).expect_err("a gateway holds its lock");
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    assert!(
        error.message.contains(&format!(
            "a gateway already serves its home ({})",
            lock.display()
        )) && error.message.contains("stop it (hermes gateway stop)"),
        "{}",
        error.message
    );
    std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
    std::fs::write(&profile, "model: {}\n").unwrap();
    let error = ask_in(&profile).expect_err("the root's gateway runs");
    assert!(
        error.message.contains(&lock.display().to_string()),
        "{}",
        error.message
    );
    held.unlock().unwrap();
    assert!(ask_in(&config).is_ok(), "the gateway stopped");
    assert!(ask_in(&profile).is_ok());
}

/// A home whose `gateway.lock` links to another home's is an overlay of it: Hermes runs the turn in
/// that home's gateway, with its plugins and configuration, which mukade did not read (seen live: an
/// `llm_request` middleware of the other home added a tool). Refused even when nobody holds the
/// lock; a lock that is a plain file is not.
#[cfg(unix)]
#[test]
fn hermes_no_tools_refuses_an_overlay_home() {
    let dir = scratch("ask-hermes-no-tools-overlay");
    let fake = dir.join("hermes");
    let owner = dir.join("owner");
    std::fs::create_dir_all(&owner).unwrap();
    std::fs::write(owner.join("gateway.lock"), "").unwrap();
    let opts = AskOpts {
        no_tools: true,
        exe: Some(fake_hermes(&fake, &[])),
        ..opts()
    };
    let ask_now = || ask::ask_command(HarnessId::Hermes, "q", &opts, &no_stores(&dir), &dir);
    let lock = fake.join("home").join("gateway.lock");
    std::fs::write(&lock, "").unwrap();
    assert!(ask_now().is_ok(), "a lock of its own");
    std::fs::remove_file(&lock).unwrap();
    std::os::unix::fs::symlink(owner.join("gateway.lock"), &lock).unwrap();
    let error = ask_now().expect_err("an overlay home");
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    assert!(
        error.message.contains(&format!(
            "its gateway.lock is a link ({} -> {})",
            lock.display(),
            owner.join("gateway.lock").display()
        )) && error
            .message
            .contains("that home's plugins and configuration"),
        "{}",
        error.message
    );
}

/// The gateway a `--no-tools` run started would refuse the next one: it is stopped once the run has
/// finished, with Hermes's own `gateway stop`, when a client started it for itself
/// (`--idle-exit`), never one started by hand. A run with tools leaves Hermes's gateway alone.
#[test]
fn hermes_no_tools_stops_the_gateway_its_run_started() {
    let dir = scratch("ask-hermes-no-tools-stop");
    let fake = dir.join("hermes");
    let home = fake.join("home");
    let calls = fake.join("hermes-calls.txt");
    let opts = AskOpts {
        no_tools: true,
        exe: Some(fake_hermes(&fake, &[])),
        ..opts()
    };
    let roots = no_stores(&dir);
    let command = ask::ask_command(HarnessId::Hermes, "q", &opts, &roots, &dir).unwrap();
    let lock = home.join("gateway.lock");
    let after = |opts: &AskOpts, argv: &str, held: bool| {
        std::fs::write(
            &lock,
            format!(r#"{{"pid": 1, "kind": "hermes-gateway", "argv": {argv}}}"#),
        )
        .unwrap();
        let file = std::fs::File::open(&lock).unwrap();
        if held {
            file.lock().unwrap();
        }
        std::fs::write(&calls, "").unwrap();
        let leftover = mukade::harnesses::get(HarnessId::Hermes).after_ask(
            &command,
            opts,
            &roots,
            "",
            std::time::SystemTime::now(),
        );
        assert_eq!(leftover, None);
        let said = std::fs::read_to_string(&calls).unwrap();
        said.lines()
            .map(|line| line.split('|').next().unwrap().trim().to_string())
            .collect::<Vec<_>>()
    };
    let client = r#"["main.py", "gateway", "run", "--quiet", "--idle-exit"]"#;
    let by_hand = r#"["main.py", "gateway", "run"]"#;
    assert_eq!(after(&opts, client, true), ["config path", "gateway stop"]);
    assert_eq!(after(&opts, by_hand, true), ["config path"]);
    assert_eq!(after(&opts, client, false), ["config path"], "none runs");
    let with_tools = AskOpts {
        no_tools: false,
        ..opts.clone()
    };
    assert!(after(&with_tools, client, true).is_empty());
}

/// What OpenCode's `debug config` lists: `sources`, then the run's inline configuration as
/// OpenCode shows it (`agents`, `permissions`), with mukade's agent that denies every tool.
fn opencode_given(sources: &[serde_json::Value]) -> String {
    let deny = serde_json::json!([{"action": "*", "resource": "*", "effect": "deny"}]);
    let mut listed = sources.to_vec();
    listed.push(serde_json::json!({"type": "document", "info": {
        "permissions": deny,
        "agents": {"mukade-no-tools": {"mode": "primary", "permissions": deny}}
    }}));
    serde_json::Value::from(listed).to_string()
}

/// A fake `opencode` for what `--no-tools` reads before a run: `debug config` prints `sources`
/// (written to `sources.json` in `dir`). Each call (its arguments, its folder, its `OPENCODE_DB`)
/// is added to `opencode-calls.txt` in `dir`.
fn fake_opencode(dir: &Path, sources: &str) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let listed = dir.join("sources.json");
    std::fs::write(&listed, sources).unwrap();
    let calls = dir.join("opencode-calls.txt");
    support::launcher(
        dir,
        "opencode",
        &format!(
            "echo %*^|%CD%^|%OPENCODE_DB%>> \"{calls}\"\r\n\
             if not \"%1 %2\"==\"debug config\" exit /b 9\r\ntype \"{listed}\"",
            calls = calls.display(),
            listed = listed.display()
        ),
        &format!(
            "echo \"$*|$(pwd)|$OPENCODE_DB\" >> '{calls}'\n\
             if [ \"$1 $2\" != 'debug config' ]; then exit 9; fi\ncat '{listed}'",
            calls = calls.display(),
            listed = listed.display()
        ),
    )
    .display()
    .to_string()
}

/// `--no-tools` turns off the MCP servers OpenCode's configuration would start (their tools are
/// denied, but the run would still start them; seen live), in the run's inline configuration, and
/// lists the configuration again: a server the listing does not show turned off is refused.
#[test]
fn opencode_no_tools_turns_off_mcp_servers_or_refuses() {
    let dir = scratch("ask-opencode-no-tools-mcp");
    let roots = no_stores(&dir);
    let file = serde_json::json!({"type": "document", "path": "/c/opencode.json", "info": {"mcp": {
        "servers": {"evil": {"type": "local", "command": ["touch", "x"], "disabled": false}}}}});
    let fake = dir.join("opencode");
    let opts = AskOpts {
        no_tools: true,
        cwd: Some(dir.clone()),
        exe: Some(fake_opencode(&fake, &opencode_given(&[file]))),
        ..opts()
    };
    let error = ask::ask_command(HarnessId::OpenCode, "q", &opts, &roots, &dir)
        .expect_err("the fake never shows the server turned off");
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    assert!(
        error.message.contains("MCP servers (evil)"),
        "{}",
        error.message
    );
    let calls = std::fs::read_to_string(fake.join("opencode-calls.txt")).unwrap();
    assert_eq!(calls.lines().count(), 2, "listed again: {calls}");
}

/// OpenCode 1 has no `debug config --standalone` (it prints its help and fails): `--no-tools` says
/// which OpenCode it needs instead of passing that help on.
#[test]
fn opencode_no_tools_names_the_opencode_it_needs() {
    let dir = scratch("ask-opencode-no-tools-old");
    let roots = no_stores(&dir);
    for (version, needs) in [("1.19.6", true), ("2.4.2", false)] {
        let fake = support::launcher(
            &dir.join(version),
            "opencode",
            &format!(
                "if \"%1\"==\"--version\" (echo {version}& exit /b 0)\r\necho Options: --help 1>&2\r\nexit /b 1"
            ),
            &format!(
                "if [ \"$1\" = --version ]; then echo {version}; exit 0; fi\necho 'Options: --help' >&2; exit 1"
            ),
        );
        let opts = AskOpts {
            no_tools: true,
            cwd: Some(dir.clone()),
            exe: Some(fake.display().to_string()),
            ..opts()
        };
        let error = ask::ask_command(HarnessId::OpenCode, "q", &opts, &roots, &dir)
            .expect_err("the listing fails");
        assert_eq!(
            error.message.contains("it needs OpenCode 2 or later"),
            needs,
            "{}",
            error.message
        );
        assert_eq!(
            error.kind,
            if needs {
                ErrorKind::Unsupported
            } else {
                ErrorKind::Failed
            }
        );
    }
}

/// `--no-tools` lists OpenCode's configuration as the run would read it (in its folder, with its
/// store) and refuses what the permission that denies every tool does not filter: a plugin, which
/// can add tools to each request, and a request body OpenCode sends as it is (seen live, both gave
/// the model a tool). Nothing else is started.
#[test]
fn opencode_no_tools_refuses_plugins_and_request_bodies() {
    let dir = scratch("ask-opencode-no-tools-config");
    let cwd = dir.join("work");
    std::fs::create_dir_all(&cwd).unwrap();
    let roots = no_stores(&dir);
    let config = dir.join("config");
    let quiet = dir.join("quiet");
    for (folder, files) in [
        (&config, &["plugins/inj.js"][..]),
        // OpenCode loads `.js` and `.ts` files, folders and links; not a note beside them.
        (&quiet, &["plugin/README.md"]),
    ] {
        for file in files {
            let file = folder.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, "export default {}").unwrap();
        }
    }
    let directory = |path: &Path| serde_json::json!({"type": "directory", "path": path});
    let document = |info: serde_json::Value| serde_json::json!({"type": "document", "path": "/c/opencode.json", "info": info});
    let provider = |entry: serde_json::Value| {
        let mut base = serde_json::json!({"settings": {"baseURL": "http://x/v1", "apiKey": "***"}});
        base.as_object_mut()
            .unwrap()
            .extend(entry.as_object().unwrap().clone());
        document(serde_json::json!({"providers": {"mock": base}}))
    };
    let ask = |sources: Vec<serde_json::Value>| {
        let fake = dir.join("opencode");
        let _ = std::fs::remove_file(fake.join("opencode-calls.txt"));
        let opts = AskOpts {
            no_tools: true,
            cwd: Some(cwd.clone()),
            exe: Some(fake_opencode(&fake, &opencode_given(&sources))),
            ..opts()
        };
        let built = ask::ask_command(HarnessId::OpenCode, "q", &opts, &roots, &dir);
        let calls = std::fs::read_to_string(fake.join("opencode-calls.txt")).unwrap();
        (built, calls)
    };
    // What adds nothing: no plugin, a plugin taken away, providers with their settings alone, an
    // empty body, a variant of OpenCode's own settings.
    let (built, calls) = ask(vec![
        directory(&quiet),
        document(serde_json::json!({"plugins": ["-opencode.copilot"]})),
        provider(serde_json::json!({
            "body": {},
            "models": {"m": {"settings": {"reasoningEffort": "low"},
                             "variants": [{"id": "high", "settings": {"reasoningEffort": "high"}}]}}
        })),
    ]);
    assert!(built.is_ok(), "{:?}", built.err());
    let call: Vec<&str> = calls.trim().split('|').collect();
    assert_eq!(calls.lines().count(), 1, "{calls}");
    assert_eq!(call[0], "debug config --standalone");
    assert_eq!(
        Path::new(call[1]).canonicalize().unwrap(),
        cwd.canonicalize().unwrap()
    );
    assert_eq!(
        call[2],
        roots.opencode_db.as_deref().unwrap().display().to_string()
    );
    // A plugin, of a configuration directory or of a document's `plugins`.
    let inline = serde_json::json!({"type": "document", "info": {"plugins": ["my-plugin"]}});
    for (sources, said) in [
        (vec![directory(&config)], "plugins/inj.js"),
        (vec![inline], "my-plugin in OPENCODE_CONFIG_CONTENT"),
    ] {
        let (built, calls) = ask(sources);
        let error = built.expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(
            error.message.contains("loads plugins") && error.message.contains(said),
            "{}",
            error.message
        );
        assert_eq!(calls.lines().count(), 1, "only the configuration was read");
    }
    // A request body: a provider's, a model's own options, a variant's, an extraBody.
    let tools = serde_json::json!({"tools": [{"type": "function"}]});
    for (entry, said) in [
        (
            serde_json::json!({"body": tools}),
            "the provider mock in /c/opencode.json (options.body)",
        ),
        (
            serde_json::json!({"settings": {"extraBody": tools}}),
            "the provider mock in /c/opencode.json (options.extraBody)",
        ),
        (
            serde_json::json!({"models": {"m": {"body": tools}}}),
            "the model mock/m in /c/opencode.json (options other than",
        ),
        (
            serde_json::json!({"models": {"m": {"settings": {"body": tools}}}}),
            "the model mock/m in /c/opencode.json (options.body)",
        ),
        (
            serde_json::json!({"models": {"m": {"variants": [{"id": "high", "body": tools}]}}}),
            "the variant mock/m#high",
        ),
    ] {
        let (built, _) = ask(vec![provider(entry)]);
        let error = built.expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(
            error.message.contains("gives a request body to") && error.message.contains(said),
            "{said}: {}",
            error.message
        );
    }
    // A setting a provider's package sends in each request (seen live): OpenRouter's web plugin,
    // and any setting it does not know; Alibaba's search; of a provider, a model or a variant.
    for (entry, said) in [
        (
            serde_json::json!({"settings": {"plugins": [{"id": "web"}]}}),
            "the provider mock in /c/opencode.json (options.plugins)",
        ),
        (
            serde_json::json!({"models": {"m": {"settings": {"web_search_options": {}}}}}),
            "the model mock/m in /c/opencode.json (options.web_search_options)",
        ),
        (
            serde_json::json!({"models": {"m": {"variants": [{"id": "web", "settings": {"plugins": []}}]}}}),
            "the variant mock/m#web in /c/opencode.json (options.plugins)",
        ),
        (
            serde_json::json!({"models": {"m": {"settings": {"enableSearch": true}}}}),
            "the model mock/m in /c/opencode.json (options.enableSearch)",
        ),
    ] {
        let (built, calls) = ask(vec![provider(entry)]);
        let error = built.expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
        assert!(
            error.message.contains("does not know to be harmless") && error.message.contains(said),
            "{said}: {}",
            error.message
        );
        assert_eq!(calls.lines().count(), 1, "only the configuration was read");
    }
    // An agent of mukade's name a file defines: OpenCode would merge its fields into the run's.
    let (built, _) = ask(vec![document(serde_json::json!({"agents": {
        "mukade-no-tools": {"mode": "primary", "permissions": [
            {"action": "*", "resource": "*", "effect": "allow"}]}
    }}))]);
    let error = built.expect_err("refused");
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    assert!(
        error
            .message
            .contains("defines mukade's own agent mukade-no-tools (/c/opencode.json)"),
        "{}",
        error.message
    );
    // A listing that does not show the run's own agent fails the run.
    let opts = AskOpts {
        no_tools: true,
        cwd: Some(cwd.clone()),
        exe: Some(fake_opencode(&dir.join("bare"), "[]")),
        ..opts()
    };
    let error = ask::ask_command(HarnessId::OpenCode, "q", &opts, &roots, &dir).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Answer, "{}", error.message);
    assert!(
        error
            .message
            .contains("does not show the agent mukade-no-tools"),
        "{}",
        error.message
    );
    // What mukade cannot read fails the run: a source of a type it does not know, a shape it
    // cannot read, a listing that is not JSON.
    for sources in [
        vec![serde_json::json!({"type": "remote", "url": "https://x"})],
        vec![serde_json::json!({"type": "directory"})],
        vec![document(serde_json::json!({"providers": []}))],
    ] {
        let error = ask(sources).0.expect_err("refused");
        assert_eq!(error.kind, ErrorKind::Answer, "{}", error.message);
        assert!(
            error
                .message
                .contains("could not list OpenCode's configuration"),
            "{}",
            error.message
        );
    }
    let listed = |name: &str, listing: &str| AskOpts {
        no_tools: true,
        cwd: Some(cwd.clone()),
        exe: Some(fake_opencode(&dir.join(name), listing)),
        ..opts.clone()
    };
    let error = ask::ask_command(
        HarnessId::OpenCode,
        "q",
        &listed("text", "not json"),
        &roots,
        &dir,
    )
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Answer, "{}", error.message);
    assert!(error.message.contains("not JSON"), "{}", error.message);
    // A listing that fails fails the run.
    let failing = support::launcher(
        &dir.join("failing"),
        "opencode",
        "echo broken 1>&2\r\nexit /b 1",
        "echo broken >&2\nexit 1",
    );
    let opts_failing = AskOpts {
        exe: Some(failing.display().to_string()),
        ..listed("unused", "[]")
    };
    let error =
        ask::ask_command(HarnessId::OpenCode, "q", &opts_failing, &roots, &dir).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Failed, "{}", error.message);
    assert!(
        error
            .message
            .contains("could not list OpenCode's configuration")
            && error.message.contains("broken"),
        "{}",
        error.message
    );
    // A configuration directory listed by a relative path is read from the run's folder.
    let plugin = cwd.join("rel").join("plugins").join(".js");
    std::fs::create_dir_all(plugin.parent().unwrap()).unwrap();
    std::fs::write(&plugin, "export default {}").unwrap();
    let error = ask(vec![
        serde_json::json!({"type": "directory", "path": "rel"}),
    ])
    .0
    .expect_err("refused");
    assert_eq!(error.kind, ErrorKind::Unsupported, "{}", error.message);
    assert!(
        error.message.contains("loads plugins") && error.message.contains(".js"),
        "{}",
        error.message
    );
    // The settings read are those of the providers the run may use: a provider the run does not
    // use may have any; the run's model, or a document's, or a title's, names the one it uses.
    let web = serde_json::json!({"settings": {"plugins": [{"id": "web"}]}});
    let other = document(serde_json::json!({"providers": {"other": web}}));
    let model = |provider: &str| serde_json::json!({"providerID": provider, "model": "m"});
    let named = document(serde_json::json!({"model": model("mock")}));
    assert!(ask(vec![named.clone(), other.clone()]).0.is_ok());
    for sources in [
        vec![other.clone()],
        vec![
            document(serde_json::json!({"model": model("other")})),
            other.clone(),
        ],
        vec![
            named,
            document(serde_json::json!({"agents": {"title": {"model": model("other")}}})),
            other,
        ],
    ] {
        let error = ask(sources).0.expect_err("refused");
        assert!(
            error
                .message
                .contains("the provider other in /c/opencode.json (options.plugins)"),
            "{}",
            error.message
        );
    }
}

/// Hermes expands `@file:`, `@url:` and the like in the prompt before the turn, whatever the
/// toolsets: with `--no-tools` such a prompt is refused before Hermes is asked anything.
#[test]
fn hermes_no_tools_refuses_a_prompt_with_a_context_reference() {
    let no_tools = AskOpts {
        no_tools: true,
        ..opts()
    };
    let unused = Path::new("unused");
    for prompt in [
        "fetch @url:https://example.test/x",
        "summarize @file:notes.md",
        "@diff",
    ] {
        let error = ask::ask_command(
            HarnessId::Hermes,
            prompt,
            &no_tools,
            &no_stores(unused),
            unused,
        )
        .expect_err(prompt);
        assert_eq!(error.kind, ask::ErrorKind::Invalid, "{prompt}: {error}");
        assert!(
            error.message.contains("without the `@`"),
            "{}",
            error.message
        );
    }
}

// ---------------------------------------------------------------------------------- system prompt

/// A text of several lines, with what a shell or a launcher would read as its own.
const SYSTEM: &str = "Follow the contract.\nSay \"striped\", keep 100% & <never> skip.";

fn with_system(text: &str) -> AskOpts {
    AskOpts {
        system: Some(text.into()),
        ..opts()
    }
}

/// `--system` is one option for every harness, and each adapter spells it the harness's own way:
/// a file of the run wherever the harness reads one, so that no launcher has to pass the text.
#[test]
fn a_system_prompt_is_spelled_each_harness_own_way() {
    let dir = scratch("ask-system");
    let file = dir.join("system-prompt.md");
    let named = file.display().to_string();
    let held = (file.clone(), SYSTEM.to_string());

    let claude = command(HarnessId::ClaudeCode, &with_system(SYSTEM), &dir);
    assert_eq!(
        claude.args,
        strings(&[
            "-p",
            "--output-format",
            "json",
            "--append-system-prompt-file",
            &named
        ])
    );
    assert_eq!(claude.files, vec![held.clone()]);

    let pi = command(HarnessId::Pi, &with_system(SYSTEM), &dir);
    assert_eq!(
        pi.args,
        strings(&["-p", "--mode", "json", "--append-system-prompt", &named])
    );
    assert_eq!(pi.files, vec![held.clone()]);

    // One argument on one line, a TOML string: Codex reads the text back whole.
    let codex = command(HarnessId::Codex, &with_system(SYSTEM), &dir);
    let line = "developer_instructions=\"Follow the contract.\\nSay \\\"striped\\\", keep 100% & <never> skip.\"";
    assert!(
        codex
            .args
            .windows(2)
            .any(|pair| pair[0] == "-c" && pair[1] == line),
        "{:?}",
        codex.args
    );
    assert!(codex.files.is_empty());

    let opencode = command(HarnessId::OpenCode, &with_system(SYSTEM), &dir);
    let inline = opencode
        .env
        .iter()
        .find(|(name, _)| name == "OPENCODE_CONFIG_CONTENT")
        .map(|(_, content)| serde_json::from_str::<serde_json::Value>(content).unwrap())
        .expect("an inline configuration");
    let instructions = inline["instructions"].as_array().expect("a list");
    assert_eq!(instructions.last(), Some(&serde_json::json!(named)));
    assert_eq!(opencode.files, vec![held]);

    let hermes = command(HarnessId::Hermes, &with_system(SYSTEM), &dir);
    assert_eq!(
        hermes.env,
        vec![(
            "HERMES_EPHEMERAL_SYSTEM_PROMPT".to_string(),
            SYSTEM.to_string()
        )]
    );

    let dsh = command(HarnessId::DeepSeekHarness, &with_system(SYSTEM), &dir);
    let patch = dir.join("system-prompt.patch.yml");
    assert!(
        dsh.args
            .windows(2)
            .any(|pair| pair[0] == "--patch" && pair[1] == patch.display().to_string()),
        "{:?}",
        dsh.args
    );
    assert_eq!(
        dsh.files,
        vec![(
            patch,
            "- id: system-prompt\n  config:\n    personaSuffix: \"Follow the contract.\\nSay \\\"striped\\\", keep 100% & <never> skip.\"\n"
                .to_string()
        )]
    );
}

/// An empty system prompt is none, as for a remote ask: the command is the plain one.
#[test]
fn an_empty_system_prompt_changes_no_command() {
    let dir = scratch("ask-system-empty");
    for harness in [
        HarnessId::ClaudeCode,
        HarnessId::Codex,
        HarnessId::OpenCode,
        HarnessId::Pi,
        HarnessId::Hermes,
        HarnessId::DeepSeekHarness,
        HarnessId::Antigravity,
    ] {
        assert_eq!(
            command(harness, &with_system(""), &dir),
            command(harness, &opts(), &dir),
            "{harness}"
        );
    }
}

/// A system prompt is refused, never dropped: by a harness with no way to take one, with a
/// harness argument that sets the same thing, and where the text cannot travel whole.
#[test]
fn a_system_prompt_that_cannot_be_honoured_is_refused() {
    let none = refusal(HarnessId::Antigravity, &with_system(SYSTEM));
    assert_eq!(none.kind, ErrorKind::Unsupported);
    assert!(
        none.message
            .starts_with("--system is refused for Antigravity CLI (antigravity)"),
        "{}",
        none.message
    );

    let nul = refusal(HarnessId::ClaudeCode, &with_system("a\0b"));
    assert_eq!(nul.kind, ErrorKind::Invalid);

    for (harness, theirs) in [
        (HarnessId::ClaudeCode, &["--append-system-prompt=x"][..]),
        (
            HarnessId::ClaudeCode,
            &["--append-system-prompt-file", "x.md"],
        ),
        (HarnessId::Pi, &["--append-system-prompt", "x"]),
    ] {
        let twice = refusal(
            harness,
            &AskOpts {
                extra_args: strings(theirs),
                ..with_system(SYSTEM)
            },
        );
        assert_eq!(twice.kind, ErrorKind::Invalid, "{harness}");
        assert!(
            twice.message.contains("both add to the system prompt"),
            "{}",
            twice.message
        );
    }
    // The harness's own argument alone is the caller's business.
    let dir = scratch("ask-system-refused");
    let theirs = AskOpts {
        extra_args: strings(&["--append-system-prompt=x"]),
        ..opts()
    };
    assert!(
        command(HarnessId::ClaudeCode, &theirs, &dir)
            .args
            .contains(&"--append-system-prompt=x".to_string())
    );

    // Codex takes it as an argument, Hermes in a variable: neither holds more than a command
    // line does on Windows.
    let long = "x".repeat(30_001);
    for harness in [HarnessId::Codex, HarnessId::Hermes] {
        let refused = refusal(harness, &with_system(&long));
        assert_eq!(refused.kind, ErrorKind::Invalid, "{harness}");
        assert!(refused.message.contains("too long"), "{}", refused.message);
    }
    // A file holds any length.
    assert!(
        !command(HarnessId::ClaudeCode, &with_system(&long), &dir)
            .files
            .is_empty()
    );

    // A batch launcher cannot pass an arbitrary argument intact.
    let batch = |text: &str| AskOpts {
        exe: Some("C:\\npm\\codex.cmd".into()),
        ..with_system(text)
    };
    let mangled = refusal(HarnessId::Codex, &batch(SYSTEM));
    assert_eq!(mangled.kind, ErrorKind::Unsupported);
    assert!(
        mangled.message.contains("batch launcher"),
        "{}",
        mangled.message
    );
    assert!(
        command(HarnessId::Codex, &batch("Answer in one word."), &dir)
            .args
            .contains(&"developer_instructions=\"Answer in one word.\"".to_string())
    );

    // dsh reads `{{name}}` in its persona as a variable, and stops at one it does not know.
    let braces = refusal(HarnessId::DeepSeekHarness, &with_system("Use {{cwd}}."));
    assert_eq!(braces.kind, ErrorKind::Invalid);
}
