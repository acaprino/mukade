//! `mukade ask` and `mukade models` on the command line: the options, where the prompt comes
//! from, what is printed, the JSON contracts `mukade.ask/1` and `mukade.models/1`, and the exit
//! codes (design `docs/superpowers/specs/2026-12-08-ask-and-models-design.md`).
//!
//! The binary runs isolated (`support::cli_in`): no real harness is found. The runs go to fake
//! launchers that record what they were given.

mod support;

use mukade::model::HarnessId;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn scratch(tag: &str) -> PathBuf {
    support::scratch(HarnessId::Pi, tag)
}

fn cli(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    support::cli_code(dir, args)
}

fn json(stdout: &str) -> Value {
    serde_json::from_str(stdout.trim()).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

// --------------------------------------------------------------------------------- the commands

#[test]
fn help_is_printed_for_both_commands() {
    let dir = scratch("cli-help");
    for args in [&["ask"][..], &["ask", "--help"], &["ask", "pi", "-h"]] {
        let (code, stdout, _) = cli(&dir, args);
        assert_eq!(code, Some(0), "{args:?}");
        assert!(stdout.starts_with("mukade ask <harness>"), "{stdout}");
        assert!(
            stdout.contains("exit codes: 0 answered; 2 refused"),
            "{stdout}"
        );
    }
    let (code, stdout, _) = cli(&dir, &["models", "--help"]);
    assert_eq!(code, Some(0));
    assert!(stdout.starts_with("mukade models [<harness>]"), "{stdout}");
    // The general usage names both.
    let (_, usage, _) = cli(&dir, &["--help"]);
    assert!(usage.contains("mukade ask   <harness>"), "{usage}");
    assert!(usage.contains("mukade models [<harness>]"), "{usage}");
}

#[test]
fn a_wrong_command_line_is_a_usage_error() {
    let dir = scratch("cli-usage");
    let cases: &[(&[&str], &str)] = &[
        (&["ask", "--json"], "name the harness to ask"),
        (&["ask", "nope", "hi"], "unknown harness \"nope\""),
        (
            &["ask", "--frobnicate", "pi"],
            "unknown option --frobnicate",
        ),
        // After the harness, a dash may be a prompt that should have gone another way.
        (
            &["ask", "pi", "--frobnicate"],
            "an option for the harness goes after --",
        ),
        (&["ask", "pi", "one", "two"], "one prompt only"),
        (
            &["ask", "pi", "--timeout", "soon", "hi"],
            "--timeout takes a number of seconds",
        ),
        (&["ask", "pi", "hi", "--prompt-file", "p.txt"], "not both"),
        (
            &["ask", "pi", "--prompt-file", "no-such-file.txt"],
            "could not read the prompt from no-such-file.txt",
        ),
        (&["ask", "pi", "--model"], "--model"),
        (&["models", "--frobnicate"], "unknown option --frobnicate"),
        (&["models", "pi", "codex"], "one harness at most"),
        (
            &["models", "--root", "x"],
            "--root and --<harness>-exe go with one harness",
        ),
        (
            &["models", "--pi-exe", "x"],
            "--root and --<harness>-exe go with one harness",
        ),
    ];
    for (args, said) in cases {
        let (code, stdout, stderr) = cli(&dir, args);
        assert_eq!(code, Some(1), "{args:?}: {stderr}");
        assert!(stderr.contains(said), "{args:?}: {stderr}");
        assert_eq!(stdout, "", "{args:?}");
    }
}

#[test]
fn a_refusal_exits_2_and_says_why_in_json_too() {
    let dir = scratch("cli-refused");
    let (code, stdout, stderr) = cli(&dir, &["ask", "vscode_copilot", "--json", "hi"]);
    assert_eq!(code, Some(2), "{stderr}");
    let reply = json(&stdout);
    assert_eq!(reply["schema"], "mukade.ask/1");
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["harness"], "vscode_copilot");
    assert_eq!(reply["error"]["kind"], "unsupported");
    assert_eq!(reply["error"]["leftover"], Value::Null);
    let message = reply["error"]["message"].as_str().unwrap();
    assert!(message.contains("cannot be asked"), "{message}");
    assert!(stderr.contains(message), "{stderr}");
    // The first two keys say what the object is.
    assert!(
        stdout.starts_with("{\"schema\":\"mukade.ask/1\",\"ok\":false,"),
        "{stdout}"
    );

    let (code, stdout, _) = cli(
        &dir,
        &[
            "ask",
            "claude_code",
            "--provider",
            "bedrock",
            "--json",
            "hi",
        ],
    );
    assert_eq!(code, Some(2));
    assert_eq!(json(&stdout)["error"]["kind"], "unsupported");

    let (code, stdout, stderr) = cli(&dir, &["ask", "pi", "--model", "-x", "hi"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert_eq!(stdout, "", "no JSON was asked for");
}

/// With no prompt argument, no file and nothing piped in, there is nothing to ask.
#[test]
fn an_empty_prompt_is_refused() {
    let dir = scratch("cli-empty");
    let (code, stdout, _) = support::cli_input(&dir, &["ask", "pi", "--json"], None, &[]);
    assert_eq!(code, Some(2));
    let reply = json(&stdout);
    assert_eq!(reply["error"]["kind"], "invalid");
    assert_eq!(reply["error"]["message"], "the prompt is empty");
}

#[test]
fn claude_code_models_are_the_aliases_it_documents() {
    let dir = scratch("cli-models-claude");
    let (code, stdout, stderr) = cli(&dir, &["models", "claude_code"]);
    assert_eq!(code, Some(0), "{stderr}");
    let specs: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        specs,
        [
            "default",
            "best",
            "fable",
            "opus",
            "sonnet",
            "haiku",
            "opus[1m]",
            "sonnet[1m]",
            "opusplan"
        ]
    );
    assert!(
        stderr.contains("Claude Code has no command that lists models"),
        "{stderr}"
    );

    let (code, stdout, _) = cli(&dir, &["models", "claude_code", "--json"]);
    assert_eq!(code, Some(0));
    let listing = json(&stdout);
    assert_eq!(listing["schema"], "mukade.models/1");
    let entry = &listing["harnesses"][0];
    assert_eq!(entry["harness"], "claude_code");
    assert_eq!(entry["ok"], true);
    assert_eq!(entry["source"], "catalog");
    assert_eq!(entry["command"], Value::Null);
    assert_eq!(entry["harness_version"], Value::Null, "not installed here");
    let sonnet = &entry["models"][4];
    assert_eq!(sonnet["spec"], "sonnet");
    assert_eq!(sonnet["alias"], true);
    assert_eq!(sonnet["hidden"], false);
    assert_eq!(
        sonnet["efforts"],
        serde_json::json!(["low", "medium", "high", "xhigh", "max"])
    );
}

#[test]
fn a_harness_with_no_model_list_is_refused_with_the_reason() {
    let dir = scratch("cli-models-refused");
    for harness in [
        "hermes",
        "deepseek_harness",
        "antigravity",
        "vscode_copilot",
    ] {
        let (code, stdout, stderr) = cli(&dir, &["models", harness]);
        assert_eq!(code, Some(2), "{harness}: {stderr}");
        assert_eq!(stdout, "");
        assert!(!stderr.trim().is_empty());
        let (code, stdout, _) = cli(&dir, &["models", harness, "--json"]);
        assert_eq!(code, Some(2));
        let entry = &json(&stdout)["harnesses"][0];
        assert_eq!(entry["ok"], false);
        assert_eq!(entry["harness"], harness);
        assert_eq!(entry["error"]["kind"], "unsupported");
    }
}

#[test]
fn every_installed_harness_is_listed_and_none_is_none() {
    let dir = scratch("cli-models-none");
    let (code, stdout, stderr) = cli(&dir, &["models"]);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(stdout, "", "nothing is installed here");
    let (code, stdout, _) = cli(&dir, &["models", "--json"]);
    assert_eq!(code, Some(0));
    assert_eq!(
        json(&stdout),
        serde_json::json!({"schema": "mukade.models/1", "harnesses": []})
    );
}

#[test]
fn harnesses_json_says_which_can_be_asked_and_how_their_models_are_listed() {
    let dir = scratch("cli-harnesses-fields");
    let (code, stdout, stderr) = cli(&dir, &["harnesses", "--json"]);
    assert_eq!(code, Some(0), "{stderr}");
    let value = json(&stdout);
    let entries = value
        .as_array()
        .or_else(|| value["harnesses"].as_array())
        .expect("a list of harnesses");
    let fields: Vec<(String, bool, Value)> = entries
        .iter()
        .map(|entry| {
            (
                entry["id"]
                    .as_str()
                    .or(entry["harness"].as_str())
                    .unwrap()
                    .to_string(),
                entry["ask"].as_bool().unwrap(),
                entry["models"].clone(),
            )
        })
        .collect();
    let expect = |id: &str, ask: bool, models: Value| (id.to_string(), ask, models);
    assert_eq!(
        fields,
        [
            expect("claude_code", true, "catalog".into()),
            expect("codex", true, "harness".into()),
            expect("opencode", true, "harness".into()),
            expect("pi", true, "harness".into()),
            expect("hermes", true, Value::Null),
            expect("deepseek_harness", true, Value::Null),
            expect("antigravity", true, Value::Null),
            expect("antigravity_ide", false, Value::Null),
            expect("vscode_copilot", false, Value::Null),
        ]
    );
}

// ----------------------------------------------------------------------------------------- runs

#[cfg(unix)]
mod run {
    use super::*;

    /// A fake harness named `name` in `dir/bin`: `--version` answers `9.8.7`; any other call
    /// records its arguments (one per line), its folder, its environment and its stdin as
    /// `<dir>/record/<what>.<n>`, then runs `body`.
    fn fake(dir: &Path, name: &str, body: &str) -> PathBuf {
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

    fn recorded(dir: &Path, what: &str, n: usize) -> String {
        std::fs::read_to_string(dir.join("record").join(format!("{what}.{n}"))).unwrap_or_default()
    }

    fn args(dir: &Path, n: usize) -> Vec<String> {
        recorded(dir, "args", n)
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn fixture(harness: &str, name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(harness)
            .join("ask")
            .join(name)
    }

    /// A fake Pi that keeps its stdin and answers with the live fixture.
    fn pi(dir: &Path) -> String {
        let exe = fake(
            dir,
            "pi",
            &format!(
                "cat > \"$R/stdin.$n\"\ncat '{}'",
                fixture("pi", "reply.jsonl").display()
            ),
        );
        exe.display().to_string()
    }

    #[test]
    fn the_answer_is_printed_as_text_or_json() {
        let dir = scratch("cli-run-pi");
        let exe = pi(&dir);
        let (code, stdout, stderr) = cli(&dir, &["ask", "pi", "--pi-exe", &exe, "Say hi"]);
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(stdout, "MOCK-REPLY 3 messages\n");
        assert_eq!(recorded(&dir, "stdin", 1), "Say hi");
        assert_eq!(args(&dir, 1), ["-p", "--mode", "json"]);

        // Options may follow the prompt.
        let (code, stdout, stderr) = cli(
            &dir,
            &[
                "ask",
                "pi",
                "Say hi",
                "--json",
                "--model",
                "mock-model",
                "--provider",
                "mock",
                "--pi-exe",
                &exe,
            ],
        );
        assert_eq!(code, Some(0), "{stderr}");
        assert!(
            stdout.starts_with("{\"schema\":\"mukade.ask/1\",\"ok\":true,"),
            "{stdout}"
        );
        let reply = json(&stdout);
        assert_eq!(reply["harness"], "pi");
        assert_eq!(reply["harness_version"], "9.8.7");
        assert_eq!(reply["text"], "MOCK-REPLY 3 messages");
        assert_eq!(reply["session_id"], "01a25647-52a0-75b2-a2e1-6a688db5fd38");
        assert_eq!(reply["ephemeral"], false);
        assert_eq!(reply["model"], "mock-model");
        assert_eq!(reply["provider"], "mock");
        assert_eq!(reply["reported_model"], "mock-model");
        assert_eq!(reply["reported_provider"], "mock");
        assert_eq!(reply["usage"]["input_tokens"], 10);
        assert_eq!(reply["usage"]["output_tokens"], 5);
        assert_eq!(reply["leftover"], Value::Null);
        assert!(reply["duration_ms"].is_u64());
        assert_eq!(
            args(&dir, 2),
            [
                "-p",
                "--mode",
                "json",
                "--provider",
                "mock",
                "--model",
                "mock-model"
            ]
        );
    }

    #[test]
    fn the_prompt_comes_from_stdin_a_file_or_the_argument() {
        let dir = scratch("cli-run-prompt");
        let exe = pi(&dir);
        let prompt = "Line one\n- a dash \"quoted\" $HOME\n";
        // Piped in, with no argument.
        let (code, _, stderr) = support::cli_input(
            &dir,
            &["ask", "pi", "--pi-exe", &exe],
            Some(prompt.as_bytes()),
            &[],
        );
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(recorded(&dir, "stdin", 1), prompt);
        // `-` reads stdin too.
        support::cli_input(
            &dir,
            &["ask", "pi", "-", "--pi-exe", &exe],
            Some(b"from the dash"),
            &[],
        );
        assert_eq!(recorded(&dir, "stdin", 2), "from the dash");
        // A file, read as it is.
        let file = dir.join("prompt.txt");
        std::fs::write(&file, prompt).unwrap();
        let (code, _, _) = cli(
            &dir,
            &[
                "ask",
                "pi",
                "--prompt-file",
                &file.display().to_string(),
                "--pi-exe",
                &exe,
            ],
        );
        assert_eq!(code, Some(0));
        assert_eq!(recorded(&dir, "stdin", 3), prompt);
        // The argument wins over what is piped in.
        support::cli_input(
            &dir,
            &["ask", "pi", "the argument", "--pi-exe", &exe],
            Some(b"piped"),
            &[],
        );
        assert_eq!(recorded(&dir, "stdin", 4), "the argument");
    }

    #[test]
    fn arguments_after_the_double_dash_reach_the_harness_as_they_are() {
        let dir = scratch("cli-run-extra");
        let exe = pi(&dir);
        let (code, _, stderr) = cli(
            &dir,
            &[
                "ask",
                "pi",
                "hi",
                "--pi-exe",
                &exe,
                "--no-tools",
                "--",
                "--verbose",
                "--json",
                "a b",
                "",
            ],
        );
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(
            args(&dir, 1),
            [
                "-p",
                "--mode",
                "json",
                "--no-tools",
                "--verbose",
                "--json",
                "a b",
                ""
            ]
        );
    }

    #[test]
    fn the_harness_runs_in_the_folder_and_store_named() {
        let dir = scratch("cli-run-cwd");
        let exe = pi(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let store = dir.join("pi-store");
        std::fs::create_dir_all(&store).unwrap();
        let (code, _, stderr) = cli(
            &dir,
            &[
                "ask",
                "pi",
                "hi",
                "--pi-exe",
                &exe,
                // Relative to the folder mukade runs in.
                "--cwd",
                "sub",
                "--root",
                &store.display().to_string(),
            ],
        );
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(
            Path::new(recorded(&dir, "cwd", 1).trim())
                .canonicalize()
                .unwrap(),
            dir.join("sub").canonicalize().unwrap()
        );
        let env = recorded(&dir, "env", 1);
        assert!(
            env.lines()
                .any(|line| line == format!("PI_CODING_AGENT_DIR={}", store.display())),
            "{env}"
        );
    }

    #[test]
    fn a_failed_run_exits_4_and_a_leftover_5() {
        let dir = scratch("cli-run-failed");
        let failing = fake(
            &dir.join("failing"),
            "pi",
            &format!("cat '{}'", fixture("pi", "error.jsonl").display()),
        );
        let (code, stdout, stderr) = cli(
            &dir,
            &[
                "ask",
                "pi",
                "hi",
                "--json",
                "--pi-exe",
                &failing.display().to_string(),
            ],
        );
        assert_eq!(code, Some(4), "{stderr}");
        let reply = json(&stdout);
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["error"]["kind"], "answer");
        assert!(
            reply["error"]["message"]
                .as_str()
                .unwrap()
                .contains("ECONNREFUSED"),
            "{reply}"
        );

        let slow = fake(&dir.join("slow"), "pi", "sleep 30");
        let (code, stdout, _) = cli(
            &dir,
            &[
                "ask",
                "pi",
                "hi",
                "--json",
                "--timeout",
                "1",
                "--pi-exe",
                &slow.display().to_string(),
            ],
        );
        assert_eq!(code, Some(4));
        assert_eq!(json(&stdout)["error"]["kind"], "timeout");

        // OpenCode, ephemeral: the run failed and its session could not be deleted.
        let events = dir.join("events.jsonl");
        std::fs::write(
            &events,
            "{\"type\":\"step_start\",\"sessionID\":\"ses_left\",\"part\":{}}\n\
             {\"type\":\"error\",\"sessionID\":\"ses_left\",\"error\":{\"message\":\"down\"}}\n",
        )
        .unwrap();
        let opencode = fake(
            &dir.join("opencode"),
            "opencode",
            &format!(
                "if [ \"$1\" = session ]; then exit 1; fi\ncat '{}'\nexit 1",
                events.display()
            ),
        );
        let (code, stdout, stderr) = cli(
            &dir,
            &[
                "ask",
                "opencode",
                "hi",
                "--ephemeral",
                "--json",
                "--opencode-exe",
                &opencode.display().to_string(),
            ],
        );
        assert_eq!(code, Some(5), "{stderr}");
        let reply = json(&stdout);
        assert_eq!(reply["error"]["kind"], "failed");
        assert!(
            reply["error"]["leftover"]
                .as_str()
                .unwrap()
                .ends_with("session delete ses_left --standalone"),
            "{reply}"
        );
    }

    #[test]
    fn an_answer_with_a_leftover_says_how_to_remove_it() {
        let dir = scratch("cli-run-leftover");
        let events = dir.join("events.jsonl");
        std::fs::write(
            &events,
            "{\"type\":\"step_start\",\"sessionID\":\"ses_kept\",\"part\":{}}\n\
             {\"type\":\"text\",\"sessionID\":\"ses_kept\",\"part\":{\"text\":\"answer\"}}\n",
        )
        .unwrap();
        let opencode = fake(
            &dir,
            "opencode",
            &format!(
                "if [ \"$1\" = session ]; then exit 1; fi\ncat '{}'",
                events.display()
            ),
        );
        let (code, stdout, stderr) = cli(
            &dir,
            &[
                "ask",
                "opencode",
                "hi",
                "--ephemeral",
                "--opencode-exe",
                &opencode.display().to_string(),
            ],
        );
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(stdout, "answer\n");
        assert!(stderr.contains("remove it with:"), "{stderr}");
        assert!(
            stderr.contains("session delete ses_kept --standalone"),
            "{stderr}"
        );
    }

    /// A fake whose model listing is the live fixture `file`.
    fn listing(dir: &Path, name: &str, harness: &str, file: &str) -> String {
        fake(
            dir,
            name,
            &format!("cat '{}'", fixture(harness, file).display()),
        )
        .display()
        .to_string()
    }

    #[test]
    fn codex_models_come_from_its_catalog_hidden_ones_left_out_of_the_text() {
        let dir = scratch("cli-models-codex");
        let exe = listing(&dir, "codex", "codex", "models.json");
        let (code, stdout, stderr) = cli(&dir, &["models", "codex", "--codex-exe", &exe]);
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(stdout, "gpt-6.2-sol\ngpt-5.5\n");
        assert!(stderr.contains("Codex's own catalog"), "{stderr}");
        assert_eq!(args(&dir, 1), ["debug", "models"]);

        let (code, stdout, _) = cli(
            &dir,
            &[
                "models",
                "codex",
                "--offline",
                "--json",
                "--codex-exe",
                &exe,
            ],
        );
        assert_eq!(code, Some(0));
        assert_eq!(args(&dir, 2), ["debug", "models", "--bundled"]);
        let entry = &json(&stdout)["harnesses"][0];
        assert_eq!(entry["source"], "harness");
        assert_eq!(entry["harness_version"], "9.8.7");
        assert_eq!(
            entry["command"],
            serde_json::json!([exe, "debug", "models", "--bundled"])
        );
        let models = entry["models"].as_array().unwrap();
        assert_eq!(models.len(), 3);
        assert_eq!(models[2]["spec"], "codex-auto-review");
        assert_eq!(models[2]["hidden"], true);
    }

    #[test]
    fn pi_and_opencode_models_name_their_provider() {
        let dir = scratch("cli-models-pi");
        let exe = listing(&dir, "pi", "pi", "models.txt");
        let (code, stdout, stderr) = cli(&dir, &["models", "pi", "--offline", "--pi-exe", &exe]);
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(stdout, "mock/mock-model\nmock/mock-two\n");
        assert_eq!(args(&dir, 1), ["--list-models", "--offline"]);

        let oc = scratch("cli-models-opencode");
        let exe = listing(&oc, "opencode", "opencode", "models.txt");
        let (code, stdout, _) = cli(&oc, &["models", "opencode", "--opencode-exe", &exe]);
        assert_eq!(code, Some(0));
        assert_eq!(stdout.lines().count(), 14);
        assert!(
            stdout.starts_with("mock/mock-model\nmock/mock-two\nopencode/big-pickle\n"),
            "{stdout}"
        );
        assert_eq!(args(&oc, 1), ["models", "--standalone"]);
        assert!(!recorded(&oc, "env", 1).contains("OPENCODE_DISABLE_MODELS_FETCH"));
        // Offline, OpenCode does not fetch models.dev.
        cli(
            &oc,
            &["models", "opencode", "--offline", "--opencode-exe", &exe],
        );
        assert!(
            recorded(&oc, "env", 2)
                .lines()
                .any(|line| line == "OPENCODE_DISABLE_MODELS_FETCH=1"),
            "{}",
            recorded(&oc, "env", 2)
        );
    }

    #[test]
    fn a_listing_that_fails_exits_4() {
        let dir = scratch("cli-models-failed");
        let exe = fake(&dir, "pi", "echo 'no credentials' >&2\nexit 1");
        let (code, stdout, stderr) = cli(
            &dir,
            &[
                "models",
                "pi",
                "--json",
                "--pi-exe",
                &exe.display().to_string(),
            ],
        );
        assert_eq!(code, Some(4), "{stderr}");
        let entry = &json(&stdout)["harnesses"][0];
        assert_eq!(entry["ok"], false);
        assert_eq!(entry["error"]["kind"], "failed");
        assert!(
            entry["error"]["message"]
                .as_str()
                .unwrap()
                .ends_with("no credentials"),
            "{entry}"
        );
    }

    /// Without a harness, every harness found on PATH is listed, side by side.
    #[test]
    fn every_installed_harness_is_listed_side_by_side() {
        let dir = scratch("cli-models-all");
        // The isolated PATH of `support::cli_in`.
        let bin = dir.join("isolated");
        listing(&bin, "pi", "pi", "models.txt");
        listing(&bin, "codex", "codex", "models.json");
        let (code, stdout, stderr) = cli(&dir, &["models"]);
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(
            stdout,
            "codex\tgpt-6.2-sol\ncodex\tgpt-5.5\npi\tmock/mock-model\npi\tmock/mock-two\n"
        );
        let (code, stdout, _) = cli(&dir, &["models", "--json"]);
        assert_eq!(code, Some(0));
        let harnesses: Vec<(String, bool)> = json(&stdout)["harnesses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                (
                    entry["harness"].as_str().unwrap().to_string(),
                    entry["ok"].as_bool().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            harnesses,
            [("codex".to_string(), true), ("pi".to_string(), true)]
        );
    }
}
