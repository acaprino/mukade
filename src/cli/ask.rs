//! `mukade ask` and `mukade models`: a harness asked a prompt headless, and the models it can
//! answer with, for a person or another program (design
//! `docs/superpowers/specs/2026-12-08-ask-and-models-design.md`).
//!
//! Both print plain text by default, the answer or one model per line, and one JSON object with
//! `--json`: `mukade.ask/1` and `mukade.models/1`. A failure with `--json` is a JSON object too,
//! `"ok": false` with the error's kind, and the exit code is that of mukade's other commands: 2
//! refused before anything was started, 4 failed, 5 failed and left something to clean up.

use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::ask::{AskError, AskOpts, ErrorKind};
use crate::model::HarnessId;
use crate::models::{ModelList, ModelsOpts};
use crate::output::out;
use crate::roots::StoreRoots;

pub const ASK_USAGE: &str = "\
mukade ask <harness> [<prompt> | -] [options] [-- <harness arguments>...]

Send one prompt to a harness's own program, headless, and print its answer. The harness answers
with its own credentials, configuration and tools; mukade calls no model itself. The prompt is
the argument, else --prompt-file, else what is piped in on stdin (`-` reads stdin too); it reaches
the harness on stdin, intact, whatever its length or characters (Antigravity CLI takes it as an
argument).

options:
  --model <id>            the model, as the harness names it (`mukade models <harness>` lists them)
  --provider <id>         the model's provider, for a harness that takes it apart (Codex, OpenCode,
                          Pi, Hermes, DeepSeek Harness)
  --effort <level>        reasoning effort or thinking level, in the harness's words (high, xhigh)
  --session <id>          continue this session of the harness instead of starting a new one
  --ephemeral             keep nothing in the harness's store (Claude Code, Codex, OpenCode, Pi)
  --no-tools              offer the model no tools (Claude Code, OpenCode, Pi)
  --prompt-file <path>    read the prompt from a file (`-`: stdin)
  --cwd <dir>             the folder the harness runs in (default: this one)
  --timeout <seconds>     stop the run after this long (default 600; 0: no deadline)
  --json                  print one JSON object (schema mukade.ask/1): text, session_id, model,
                          reported_model, usage, duration_ms; a failure too, with \"ok\": false
  --root <store>          the harness's store: its variable is set for the run
  --<harness>-exe <path>  the harness's executable (--claude-exe, --codex-exe, --pi-exe ...)
  -- <args>...            handed to the harness as they are, before the prompt

exit codes: 0 answered; 2 refused before the harness started; 4 failed; 5 failed and left a session
to remove (the error names the command).
";

pub const MODELS_USAGE: &str = "\
mukade models [<harness>] [options]

List the models a harness can be asked to use, one per line: the value `mukade ask --model` takes.
Codex, OpenCode and Pi are asked through their own commands, so the list is what their catalog
and credentials make usable; Claude Code has no such command, and the aliases it documents are
listed from mukade's catalog. Without a harness, every installed harness is listed, one
`<harness>\\t<model>` per line.

options:
  --json                  one JSON object (schema mukade.models/1) with each model's provider,
                          name, efforts, context window, and where the list came from
  --offline               no network: the harness answers from the catalog it has
  --timeout <seconds>     stop a listing after this long (default 120; 0: no deadline)
  --root <store>          the harness's store and configuration: its variable is set
  --<harness>-exe <path>  the harness's executable
";

/// The options both commands share.
#[derive(Default)]
struct Common {
    json: bool,
    timeout: Option<Duration>,
    root: Option<String>,
    exes: Vec<(HarnessId, String)>,
}

/// A `--timeout` in whole seconds; 0 sets no deadline.
fn timeout(value: &str) -> Result<Duration> {
    let seconds: u64 = value
        .parse()
        .ok()
        .with_context(|| format!("--timeout takes a number of seconds, not {value:?}"))?;
    Ok(if seconds == 0 {
        Duration::MAX
    } else {
        Duration::from_secs(seconds)
    })
}

/// Parse the options both commands share; `false` when `arg` is not one of them.
fn common(common: &mut Common, arg: &str, rest: &[String], i: &mut usize) -> Result<bool> {
    match arg {
        "--json" => common.json = true,
        "--timeout" => common.timeout = Some(timeout(&super::next(rest, i)?)?),
        "--root" => common.root = Some(super::next(rest, i)?),
        other => match super::exe_flag_harness(other) {
            Some(harness) => common.exes.push((harness, super::next(rest, i)?)),
            None => return Ok(false),
        },
    }
    Ok(true)
}

impl Common {
    /// The executable named for `harness`, if any.
    fn exe(&self, harness: HarnessId) -> Option<String> {
        self.exes
            .iter()
            .rev()
            .find(|(named, _)| *named == harness)
            .map(|(_, exe)| exe.clone())
    }

    /// The stores from the harnesses' own variables, with `--root` for `harness`; the engine kept
    /// beside a root's store is the executable unless one was named.
    fn roots(&self, harness: HarnessId) -> Result<(StoreRoots, Option<String>)> {
        let mut roots = StoreRoots::from_env();
        let mut exe = self.exe(harness);
        if let Some(root) = self.root.as_deref() {
            let found = super::locate_root(root, Some(harness), "--root")?;
            let store = found
                .as_ref()
                .map_or_else(|| PathBuf::from(root), |found| found.store.clone());
            roots.set_root(harness, &store);
            if exe.is_none() {
                exe = found
                    .and_then(|found| found.exe)
                    .or_else(|| crate::detect::engine_beside_store(harness, &store))
                    .map(|path| path.to_string_lossy().into_owned());
            }
        }
        Ok((roots, exe))
    }
}

/// Whether an executable was found for `harness`, without starting it.
fn installed(harness: HarnessId, exe: Option<&str>) -> bool {
    !matches!(
        crate::exe::resolve_source(harness, exe).1,
        crate::exe::Source::Name
    )
}

// ------------------------------------------------------------------------------------------- ask

pub fn run_ask(rest: &[String]) -> Result<()> {
    if rest.is_empty() || matches!(rest[0].as_str(), "-h" | "--help") {
        out!("{ASK_USAGE}")?;
        return Ok(());
    }
    let mut shared = Common::default();
    let mut opts = AskOpts::default();
    let mut positional: Vec<&str> = Vec::new();
    let mut prompt_file: Option<String> = None;
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        match arg {
            "--" => {
                opts.extra_args = rest[i + 1..].to_vec();
                break;
            }
            "--model" => opts.model = Some(super::next(rest, &mut i)?),
            "--provider" => opts.provider = Some(super::next(rest, &mut i)?),
            "--effort" => opts.effort = Some(super::next(rest, &mut i)?),
            "--session" => opts.session = Some(super::next(rest, &mut i)?),
            "--ephemeral" => opts.ephemeral = true,
            "--no-tools" => opts.no_tools = true,
            "--prompt-file" => prompt_file = Some(super::next(rest, &mut i)?),
            "--cwd" => {
                let cwd = super::next(rest, &mut i)?;
                opts.cwd = Some(std::path::absolute(&cwd).unwrap_or_else(|_| PathBuf::from(cwd)));
            }
            "-h" | "--help" => {
                out!("{ASK_USAGE}")?;
                return Ok(());
            }
            "-" => positional.push(arg),
            other if common(&mut shared, other, rest, &mut i)? => {}
            other if other.starts_with('-') && positional.len() == 1 => {
                anyhow::bail!(
                    "unknown option {other}: an option for the harness goes after --, and a prompt \
                     that starts with '-' is read from stdin or --prompt-file\n\n{ASK_USAGE}"
                )
            }
            other if other.starts_with("--") => {
                anyhow::bail!("unknown option {other}\n\n{ASK_USAGE}")
            }
            other => positional.push(other),
        }
        i += 1;
    }
    let (harness, prompt) = match positional.as_slice() {
        [harness] => (*harness, None),
        [harness, prompt] => (*harness, Some(*prompt)),
        [] => anyhow::bail!("name the harness to ask\n\n{ASK_USAGE}"),
        [_, _, extra, ..] => anyhow::bail!(
            "one prompt only: quote it as one argument (an unexpected {extra:?})\n\n{ASK_USAGE}"
        ),
    };
    let harness: HarnessId = harness.parse()?;
    if let Some(timeout) = shared.timeout {
        opts.timeout = timeout;
    }
    let prompt = read_prompt(prompt, prompt_file.as_deref())?;
    let (roots, exe) = shared.roots(harness)?;
    opts.exe = exe;
    // A program that stops mukade at its own deadline stops the harness too, and the run cleans up.
    crate::exe::stop_on_signals();
    let result = prompt.and_then(|prompt| crate::ask::ask(harness, &prompt, &roots, &opts));
    let mut out = crate::output::Stdout;
    match result {
        Ok(reply) => {
            let printed = if shared.json {
                let mut value = serde_json::to_value(&reply)?;
                if let Value::Object(fields) = &mut value {
                    let mut head = serde_json::Map::new();
                    head.insert("schema".into(), json!("mukade.ask/1"));
                    head.insert("ok".into(), json!(true));
                    head.extend(std::mem::take(fields));
                    *fields = head;
                }
                writeln!(out, "{value}")
            } else {
                writeln!(out, "{}", reply.text)
            };
            // What the run left behind is said even when the answer found the output closed.
            if let Some(leftover) = &reply.leftover {
                eprintln!(
                    "mukade: the run left a session in {harness}'s store; remove it with: {leftover}"
                );
            }
            printed?;
            Ok(())
        }
        Err(error) => {
            if shared.json {
                // The failure is reported with its own code whether or not its line was printed:
                // a closed output does not hide it.
                let _ = writeln!(
                    out,
                    "{}",
                    json!({
                        "schema": "mukade.ask/1",
                        "ok": false,
                        "harness": harness,
                        "error": error_json(&error),
                    })
                );
            }
            Err(error.into())
        }
    }
}

/// The prompt: the argument, a file, or stdin (`-`, or piped in with neither given). A prompt that
/// is not UTF-8 (a file PowerShell wrote in UTF-16) is refused like any value a harness cannot
/// take: the inner error, which `--json` prints. A file that cannot be read is a mistake on the
/// command line, said with its cause.
fn read_prompt(
    argument: Option<&str>,
    file: Option<&str>,
) -> Result<std::result::Result<String, AskError>> {
    let read = |from: &str, read: std::io::Result<String>| match read {
        Ok(text) => Ok(Ok(text)),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => Ok(Err(
            AskError::invalid(format!("the prompt from {from} is not UTF-8 text")),
        )),
        Err(error) => Err(anyhow::anyhow!(
            "could not read the prompt from {from}: {error}"
        )),
    };
    let from_stdin = || {
        let mut text = String::new();
        let done = std::io::stdin().read_to_string(&mut text).map(|_| text);
        read("stdin", done)
    };
    match (argument, file) {
        (Some(_), Some(_)) => {
            anyhow::bail!("give the prompt as an argument or with --prompt-file, not both")
        }
        (Some("-"), None) | (None, Some("-")) => from_stdin(),
        (Some(text), None) => Ok(Ok(text.to_string())),
        (None, Some(path)) => read(path, std::fs::read_to_string(path)),
        (None, None) if !std::io::stdin().is_terminal() => from_stdin(),
        (None, None) => anyhow::bail!(
            "no prompt: give it as an argument, with --prompt-file, or on stdin\n\n{ASK_USAGE}"
        ),
    }
}

fn error_json(error: &AskError) -> Value {
    json!({
        "kind": error.kind.as_str(),
        "message": error.message,
        "leftover": error.leftover,
    })
}

// ---------------------------------------------------------------------------------------- models

pub fn run_models(rest: &[String]) -> Result<()> {
    let mut shared = Common::default();
    let mut offline = false;
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        match arg {
            "--offline" => offline = true,
            "-h" | "--help" => {
                out!("{MODELS_USAGE}")?;
                return Ok(());
            }
            other if common(&mut shared, other, rest, &mut i)? => {}
            other if other.starts_with('-') => {
                anyhow::bail!("unknown option {other}\n\n{MODELS_USAGE}")
            }
            other => positional.push(other),
        }
        i += 1;
    }
    let only: Option<HarnessId> = match positional.as_slice() {
        [] => None,
        [harness] => Some(harness.parse()?),
        [_, extra, ..] => anyhow::bail!("one harness at most (an unexpected {extra:?})"),
    };
    if only.is_none() && (shared.root.is_some() || !shared.exes.is_empty()) {
        anyhow::bail!("--root and --<harness>-exe go with one harness: name it");
    }
    let opts_for = |exe: Option<String>| ModelsOpts {
        offline,
        timeout: shared.timeout.unwrap_or(crate::models::DEFAULT_TIMEOUT),
        exe,
    };
    let mut out = crate::output::Stdout;
    if let Some(harness) = only {
        let (roots, exe) = shared.roots(harness)?;
        let result = crate::models::list_models(harness, &roots, &opts_for(exe));
        if shared.json {
            let entry = match &result {
                Ok(list) => list_json(list)?,
                Err(error) => failed_json(harness, error),
            };
            let printed = writeln!(
                out,
                "{}",
                json!({ "schema": "mukade.models/1", "harnesses": [entry] })
            );
            // A failure keeps its own code: a closed output does not hide it.
            if result.is_ok() {
                printed?;
            }
        }
        let list = result?;
        if !shared.json {
            for model in list.models.iter().filter(|model| !model.hidden) {
                writeln!(out, "{}", model.spec)?;
            }
            if let Some(note) = &list.note {
                eprintln!("mukade: {}: {note}", list.harness);
            }
        }
        return Ok(());
    }
    // Every installed harness, listed side by side: a slow catalog refresh does not hold the rest.
    let harnesses: Vec<HarnessId> = HarnessId::ALL
        .into_iter()
        .filter(|harness| installed(*harness, None))
        .collect();
    let results: Vec<(HarnessId, std::result::Result<ModelList, AskError>)> =
        std::thread::scope(|scope| {
            let runs: Vec<_> = harnesses
                .iter()
                .map(|harness| {
                    let harness = *harness;
                    let opts = opts_for(None);
                    scope.spawn(move || {
                        let roots = StoreRoots::from_env();
                        (harness, crate::models::list_models(harness, &roots, &opts))
                    })
                })
                .collect();
            runs.into_iter()
                .map(|run| run.join().expect("a listing does not panic"))
                .collect()
        });
    if shared.json {
        let entries = results
            .iter()
            .map(|(harness, result)| match result {
                Ok(list) => list_json(list),
                Err(error) => Ok(failed_json(*harness, error)),
            })
            .collect::<Result<Vec<_>>>()?;
        writeln!(
            out,
            "{}",
            json!({ "schema": "mukade.models/1", "harnesses": entries })
        )?;
        return Ok(());
    }
    for (harness, result) in &results {
        match result {
            Ok(list) => {
                for model in list.models.iter().filter(|model| !model.hidden) {
                    writeln!(out, "{harness}\t{}", model.spec)?;
                }
            }
            Err(error) if error.kind == ErrorKind::Unsupported => {
                eprintln!("mukade: {harness}: {}", error.message);
            }
            Err(error) => eprintln!("mukade: {harness}: {error}"),
        }
    }
    Ok(())
}

fn list_json(list: &ModelList) -> Result<Value> {
    let mut value = serde_json::to_value(list)?;
    if let Value::Object(fields) = &mut value {
        fields.insert("ok".into(), json!(true));
    }
    Ok(value)
}

fn failed_json(harness: HarnessId, error: &AskError) -> Value {
    json!({ "harness": harness, "ok": false, "error": error_json(error) })
}
