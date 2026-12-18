//! `mukade ask` and `mukade models`: a harness asked a prompt headless, and the models it can
//! answer with, for a person or another program (see
//! `docs/usage/ask-and-models.md`).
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

use crate::ask::{AskError, AskOpts, ErrorKind, RemoteAskOpts};
use crate::model::HarnessId;
use crate::models::{ModelList, ModelsOpts, RemoteModelList, RemoteModelsOpts};
use crate::output::out;
use crate::roots::StoreRoots;

pub const ASK_USAGE: &str = "\
mukade ask <harness> [<prompt> | -] [options] [-- <harness arguments>...]
mukade ask remote [<prompt> | -] --endpoint <name> [options]
mukade ask remote [<prompt> | -] --base-url <url> --model <id> [options]

Send one prompt to a local harness's own program, headless, or to a remote API
endpoint (`remote`), and print its answer. For local harnesses, the harness answers
with its own credentials, configuration and tools. For `remote`, mukade calls the endpoint's API
directly (OpenAI Chat Completions by default, see `mukade endpoints protocols`) using a
saved profile (`mukade endpoints add`) or ad-hoc flags; a key comes from an environment variable
(--key-env) or, for a saved profile, from the vault (endpoints.vault, opened with
MUKADE_VAULT_PASSPHRASE), never from the command line. The prompt is the argument, else --prompt-file, else
what is piped in on stdin (`-` reads stdin too); local harnesses receive it on stdin intact
(Antigravity CLI takes it as an argument).

options:
  --model <id>            the model, as the harness or endpoint names it (`mukade models`)
  --provider <id>         the model's provider, for a local harness that takes it apart (Codex,
                          OpenCode, Pi, Hermes, DeepSeek Harness)
  --effort <level>        reasoning effort or thinking level (local harnesses: their own words;
                          remote: zero, none, low, medium, high, xhigh, max, minimal)
  --session <id>          continue this session of a local harness instead of starting a new one
  --ephemeral             keep nothing in the harness's store (Claude Code, Codex, OpenCode, Pi;
                          always true for remote)
  --no-tools              offer the model no tool at all, with the harness's own switches; refused
                          (exit 2) for a harness that would still offer one, and with a harness
                          argument it does not know to give none back. Codex is run with every tool its switches
                          remove gone, and the ones its model catalog gives left: partial.
                          `mukade harnesses --json` says which (`no_tools`). Default for remote
                          unless --mcp is given, refused alongside --mcp
  --prompt-file <path>    read the prompt from a file (`-`: stdin)
  --system <text>         a system prompt: remote sends it in the system role; a local harness
                          adds it to its own with its switch where it has one, else it goes
                          ahead of the prompt (`mukade harnesses --json` says which: `system`)
  --system-file <path>    the system prompt from a file, for one that is long or starts with '-'
  --cwd <dir>             the folder a local harness runs in (default: this one)
  --timeout <seconds>     stop the run after this long (default 600; 0: no deadline)
  --json                  print one JSON object (schema mukade.ask/1): text, session_id, model,
                          reported_model, usage, duration_ms; a failure too, with \"ok\": false
  --root <store>          a local harness's store: its variable is set for the run
  --<harness>-exe <path>  a local harness's executable (--claude-exe, --codex-exe, --pi-exe ...)
  -- <args>...            handed to a local harness as they are, before the prompt

remote options (`mukade ask remote` only):
  --endpoint <name>       saved endpoint profile from `mukade endpoints` (endpoints.json, or
                          endpoints.vault with MUKADE_VAULT_PASSPHRASE set); --model,
                          --max-tokens and --output-field override the profile's values
  --base-url <url>        endpoint base URL for an ad-hoc call (e.g. https://api.openai.com/v1
                          or http://localhost:11434/v1)
  --protocol <name>       ad-hoc adapter (default openai-chat, see `mukade endpoints protocols`)
  --key-env <VARIABLE>    ad-hoc environment variable holding the API key (omit if keyless)
  --max-tokens <n>        output token limit for one answer
  --output-field <name>   openai-chat output limit field: max_tokens or max_completion_tokens
  --schema <file|{json}>  request structured output with JSON Schema (inline JSON if starting
                          with '{', else path to a JSON file)
  --schema-mode <mode>    auto, strict, tool, json or prompt (overrides the profile)
  --schema-name <name>    name for --schema (default: response; ASCII letters, digits, '-' and '_')
  --mcp <spec>            repeatable MCP server for a tool-calling loop: Streamable HTTP URL,
                          inline JSON, or JSON file (mcpServers map or single url/command entry)
  --vision                send inline MCP PNG/JPEG images to this endpoint for this run only
  --max-vision-bytes <n>  cumulative image bytes before base64 (default and maximum 134217728)
  --max-tool-rounds <n>   maximum MCP tool-calling rounds when --mcp is used (default 20, max 200)

exit codes: 0 answered; 2 refused before anything started; 4 failed; 5 failed and left a session
to remove (the error names the command).
";

pub const MODELS_USAGE: &str = "\
mukade models [<harness>] [options]
mukade models remote --endpoint <name> | --base-url <url> [options]
mukade models sync [--previous] [--json]
mukade models status [--json]
mukade models search <text> [--provider <id>] [--offline] [--json]
mukade models inspect <provider>/<model> | --endpoint <profile> [--offline] [--json]

The local models.dev registry refreshes on search, inspect and endpoints add --from
after 24 hours. Use --offline or MUKADE_MODELS_SYNC=off to skip automatic downloads.
Only sync --previous restores the preceding snapshot. Status reads local files only.
These four registry commands report mukade.models.registry/1 with --json.

List the models a harness or remote API endpoint can be asked to use, one per line: the value
`mukade ask --model` takes. Codex, OpenCode and Pi are asked through their own commands, so the
list is what their catalog and credentials make usable; Claude Code has no such command, and the
aliases it documents are listed from mukade's catalog. `remote` queries the selected endpoint's
model list where available. Without a harness, every installed local harness is listed,
one `<harness>\\t<model>` per line.

options:
  --json                  one JSON object (schema mukade.models/1) with each model's provider,
                          name, efforts, context window, and where the list came from
  --offline               no network: a local harness answers from the catalog it has
  --timeout <seconds>     stop a listing after this long (default 120; 0: no deadline)
  --root <store>          a local harness's store and configuration: its variable is set
  --<harness>-exe <path>  a local harness's executable

remote options (`mukade models remote` only):
  --endpoint <name>       saved endpoint profile from `mukade endpoints` (endpoints.json, or
                          endpoints.vault with MUKADE_VAULT_PASSPHRASE set)
  --base-url <url>        endpoint base URL for an ad-hoc listing
  --protocol <name>       ad-hoc adapter (default openai-chat, see `mukade endpoints protocols`)
  --key-env <VARIABLE>    ad-hoc environment variable holding the API key (omit if keyless)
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
        .context("--timeout takes a number of seconds")?;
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

/// Flags a caller might mistakenly pass a raw API key with: always refused without repeating it.
fn is_secret_flag(arg: &str) -> bool {
    ["--key", "--api-key", "--token", "--api-token"]
        .iter()
        .any(|flag| {
            arg.strip_prefix(*flag)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
        })
}

/// Mask any secret-shaped token in an unknown option before printing it on stderr.
fn safe_flag(arg: &str) -> String {
    let name = arg.split('=').next().unwrap_or(arg);
    crate::bus::secrets::mask(name)
}

#[cfg(feature = "remote")]
async fn wait_for_stop() {
    let mut stops = super::chat::Stops::listen();
    stops.after(0).await;
}

#[cfg(feature = "remote")]
fn run_remote_ask(
    prompt: &str,
    opts: &RemoteAskOpts,
) -> std::result::Result<crate::ask::RemoteAskReply, AskError> {
    crate::ask::block_on_remote_ask(async {
        let mut stops = super::chat::Stops::listen();
        let cancel = tokio_util::sync::CancellationToken::new();
        let stop_token = cancel.clone();
        let stopper = tokio::spawn(async move {
            stops.after(0).await;
            stop_token.cancel();
        });
        let result = crate::ask::ask_remote_cancellable(prompt, None, opts, Some(&cancel)).await;
        stopper.abort();
        result
    })
}

#[cfg(not(feature = "remote"))]
fn run_remote_ask(
    prompt: &str,
    opts: &RemoteAskOpts,
) -> std::result::Result<crate::ask::RemoteAskReply, AskError> {
    crate::ask::ask_remote(prompt, None, opts)
}

#[cfg(feature = "remote")]
fn run_remote_models(opts: &RemoteModelsOpts) -> std::result::Result<RemoteModelList, AskError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not start runtime: {error}"),
            )
        })?;
    runtime.block_on(async {
        tokio::select! {
            result = crate::models::list_remote_models_async(None, opts) => result,
            () = wait_for_stop() => Err(AskError::new(
                ErrorKind::Interrupted,
                "remote listing was stopped: mukade was asked to stop",
            )),
        }
    })
}

#[cfg(not(feature = "remote"))]
fn run_remote_models(opts: &RemoteModelsOpts) -> std::result::Result<RemoteModelList, AskError> {
    crate::models::list_remote_models(None, opts)
}

/// First remote-only option present in `remote_opts`, for refusing it on a local harness.
fn first_remote_ask_flag(
    remote_opts: &RemoteAskOpts,
    has_schema: bool,
    has_mcp: bool,
) -> Option<&'static str> {
    if remote_opts.endpoint.is_some() {
        Some("--endpoint")
    } else if remote_opts.base_url.is_some() {
        Some("--base-url")
    } else if remote_opts.protocol.is_some() {
        Some("--protocol")
    } else if remote_opts.key_env.is_some() {
        Some("--key-env")
    } else if remote_opts.max_tokens.is_some() {
        Some("--max-tokens")
    } else if remote_opts.output_field.is_some() {
        Some("--output-field")
    } else if has_schema || remote_opts.schema.is_some() {
        Some("--schema")
    } else if remote_opts.schema_mode.is_some() {
        Some("--schema-mode")
    } else if remote_opts.schema_name.is_some() {
        Some("--schema-name")
    } else if has_mcp || !remote_opts.mcp_servers.is_empty() {
        Some("--mcp")
    } else if remote_opts.vision {
        Some("--vision")
    } else if remote_opts.max_vision_bytes.is_some() {
        Some("--max-vision-bytes")
    } else if remote_opts.max_tool_rounds.is_some() {
        Some("--max-tool-rounds")
    } else {
        None
    }
}

/// First remote-only option present in `remote_opts`, for refusing it on a local harness.
fn first_remote_models_flag(remote_opts: &RemoteModelsOpts) -> Option<&'static str> {
    if remote_opts.endpoint.is_some() {
        Some("--endpoint")
    } else if remote_opts.base_url.is_some() {
        Some("--base-url")
    } else if remote_opts.protocol.is_some() {
        Some("--protocol")
    } else if remote_opts.key_env.is_some() {
        Some("--key-env")
    } else {
        None
    }
}

// ------------------------------------------------------------------------------------------- ask

pub fn run_ask(rest: &[String]) -> Result<()> {
    if rest.is_empty() || matches!(rest[0].as_str(), "-h" | "--help") {
        out!("{ASK_USAGE}")?;
        return Ok(());
    }
    let mut shared = Common::default();
    let mut opts = AskOpts::default();
    let mut remote_opts = RemoteAskOpts::default();
    let mut positional: Vec<&str> = Vec::new();
    let mut prompt_file: Option<String> = None;
    let mut raw_schema: Option<String> = None;
    let mut raw_mcps: Vec<String> = Vec::new();
    let (mut system, mut system_file): (Option<String>, Option<String>) = (None, None);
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
            "--endpoint" => remote_opts.endpoint = Some(super::next(rest, &mut i)?),
            "--base-url" => remote_opts.base_url = Some(super::next(rest, &mut i)?),
            "--protocol" => remote_opts.protocol = Some(super::next(rest, &mut i)?),
            "--key-env" => remote_opts.key_env = Some(super::next(rest, &mut i)?),
            "--system" => system = Some(super::next(rest, &mut i)?),
            "--system-file" => system_file = Some(super::next(rest, &mut i)?),
            "--output-field" => remote_opts.output_field = Some(super::next(rest, &mut i)?),
            "--max-tokens" => {
                let raw = super::next(rest, &mut i)?;
                let limit = raw.parse::<u32>().ok().filter(|n| *n > 0).ok_or_else(|| {
                    anyhow::anyhow!("--max-tokens takes a whole number from 1 to {}", u32::MAX)
                })?;
                remote_opts.max_tokens = Some(limit);
            }
            "--schema" => raw_schema = Some(super::next(rest, &mut i)?),
            "--schema-mode" => remote_opts.schema_mode = Some(super::next(rest, &mut i)?),
            "--schema-name" => remote_opts.schema_name = Some(super::next(rest, &mut i)?),
            "--mcp" => raw_mcps.push(super::next(rest, &mut i)?),
            "--vision" => remote_opts.vision = true,
            "--max-vision-bytes" => {
                remote_opts.max_vision_bytes = Some(
                    super::next(rest, &mut i)?
                        .parse()
                        .map_err(|_| anyhow::anyhow!("--max-vision-bytes takes a whole number"))?,
                );
            }
            "--max-tool-rounds" => {
                let raw = super::next(rest, &mut i)?;
                let limit = raw
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0 && *n <= crate::ask::MAX_TOOL_ROUNDS_LIMIT)
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "--max-tool-rounds takes a whole number from 1 to {}",
                            crate::ask::MAX_TOOL_ROUNDS_LIMIT
                        )
                    })?;
                remote_opts.max_tool_rounds = Some(limit);
            }
            other if is_secret_flag(other) => {
                anyhow::bail!(
                    "a key is never passed on the command line: put it in an environment variable \
                     and name the variable with --key-env, or seal it in a saved profile with \
                     `mukade endpoints add --vault --key-stdin`"
                )
            }
            "-h" | "--help" => {
                out!("{ASK_USAGE}")?;
                return Ok(());
            }
            "-" => positional.push(arg),
            other if common(&mut shared, other, rest, &mut i)? => {}
            other if other.starts_with('-') && positional.len() == 1 => {
                anyhow::bail!(
                    "unknown option {}: an option for the harness goes after --, and a prompt \
                     that starts with '-' is read from stdin or --prompt-file\n\n{ASK_USAGE}",
                    safe_flag(other)
                )
            }
            other if other.starts_with("--") => {
                anyhow::bail!("unknown option {}\n\n{ASK_USAGE}", safe_flag(other))
            }
            other => positional.push(other),
        }
        i += 1;
    }
    let (target, prompt) = match positional.as_slice() {
        [target] => (*target, None),
        [target, prompt] => (*target, Some(*prompt)),
        [] => anyhow::bail!("name the harness to ask\n\n{ASK_USAGE}"),
        [_, _, ..] => anyhow::bail!("one prompt only: quote it as one argument\n\n{ASK_USAGE}"),
    };
    // A remote endpoint is asked by `mukade-chat` when this build has no HTTP stack.
    #[cfg(not(feature = "remote"))]
    if target == "remote" {
        return super::forward_command("mukade-chat", "ask", rest);
    }
    let system = match (system, system_file) {
        (Some(_), Some(_)) => anyhow::bail!("give --system or --system-file, not both"),
        (None, Some(path)) => Some(std::fs::read_to_string(&path).map_err(|error| {
            anyhow::anyhow!("could not read the system prompt from {path}: {error}")
        })?),
        (system, None) => system,
    };
    // A file saved by a Windows editor may start with a byte order mark.
    let system = system.map(|text| {
        text.strip_prefix('\u{feff}')
            .map(str::to_owned)
            .unwrap_or(text)
    });
    let mut out = crate::output::Stdout;
    if target == "remote" {
        remote_opts.system = system;
        let prompt = read_prompt(prompt, prompt_file.as_deref())?;
        let unsupported = if opts.session.is_some() {
            Some("remote endpoints are stateless and have no sessions; --session is not supported")
        } else if opts.provider.is_some() {
            Some(
                "use --endpoint <name> or --protocol <name> \
                 with `mukade ask remote` instead of --provider",
            )
        } else if opts.cwd.is_some() {
            Some("remote endpoints run no local process; --cwd is not supported")
        } else if shared.root.is_some() {
            Some("remote endpoints have no local harness store; --root is not supported")
        } else if !shared.exes.is_empty() {
            Some("remote endpoints run no local executable; --<harness>-exe is not supported")
        } else if !opts.extra_args.is_empty() {
            Some("remote endpoints run no local program; arguments after -- are not supported")
        } else {
            None
        };
        remote_opts.model = opts.model;
        remote_opts.effort = opts.effort;
        if let Some(timeout) = shared.timeout {
            remote_opts.timeout = timeout;
        }
        let result = match unsupported {
            Some(reason) => Err(AskError::unsupported(reason)),
            None if opts.no_tools && !raw_mcps.is_empty() => {
                Err(AskError::invalid("--no-tools cannot be used with --mcp"))
            }
            None => prompt.and_then(|prompt| {
                if let Some(raw) = &raw_schema {
                    remote_opts.schema = Some(crate::ask::parse_schema_input(raw)?);
                }
                for raw in &raw_mcps {
                    remote_opts
                        .mcp_servers
                        .extend(crate::ask::parse_mcp_input(raw)?);
                }
                run_remote_ask(&prompt, &remote_opts)
            }),
        };
        return match result {
            Ok(reply) => {
                let printed = write_ask_ok(&mut out, &reply, &reply.text, shared.json)?;
                printed?;
                for warning in &reply.warnings {
                    eprintln!("mukade: remote: {warning}");
                }
                if !shared.json
                    && let Some(via) = reply.structured_via
                    && via != "strict"
                {
                    eprintln!("mukade: remote: structured output via {via}");
                }
                if !shared.json && reply.truncated {
                    eprintln!(
                        "mukade: remote: the model stopped at its output limit; raise --max-tokens if the answer is incomplete"
                    );
                }
                Ok(())
            }
            Err(error) => write_ask_err(&mut out, "remote", shared.json, error),
        };
    }
    let harness: HarnessId = target.parse()?;
    opts.system = system;
    if let Some(timeout) = shared.timeout {
        opts.timeout = timeout;
    }
    let prompt = read_prompt(prompt, prompt_file.as_deref())?;
    let result = if let Some(flag) =
        first_remote_ask_flag(&remote_opts, raw_schema.is_some(), !raw_mcps.is_empty())
    {
        Err(AskError::unsupported(format!(
            "{flag} is only for `mukade ask remote`"
        )))
    } else {
        let (roots, exe) = shared.roots(harness)?;
        opts.exe = exe;
        // A program that stops mukade at its own deadline stops the harness too, and the run cleans up.
        crate::exe::stop_on_signals();
        prompt.and_then(|prompt| crate::ask::ask(harness, &prompt, &roots, &opts))
    };
    match result {
        Ok(reply) => {
            let printed = write_ask_ok(&mut out, &reply, &reply.text, shared.json)?;
            // What the run left behind is said even when the answer found the output closed.
            if let Some(leftover) = &reply.leftover {
                eprintln!(
                    "mukade: the run left a session in {harness}'s store; remove it with: {leftover}"
                );
            }
            printed?;
            Ok(())
        }
        Err(error) => write_ask_err(&mut out, harness.as_str(), shared.json, error),
    }
}

/// Write a successful `mukade ask` answer as plain text or `mukade.ask/1` JSON (`schema` and `ok`
/// first). Returns the inner I/O result so callers can emit post-run notices even on a closed pipe.
fn write_ask_ok<T: serde::Serialize>(
    out: &mut impl Write,
    reply: &T,
    text: &str,
    as_json: bool,
) -> Result<std::io::Result<()>> {
    if as_json {
        let mut value = serde_json::to_value(reply)?;
        if let Value::Object(fields) = &mut value {
            let mut head = serde_json::Map::new();
            head.insert("schema".into(), json!("mukade.ask/1"));
            head.insert("ok".into(), json!(true));
            head.extend(std::mem::take(fields));
            *fields = head;
        }
        Ok(writeln!(out, "{value}"))
    } else {
        Ok(writeln!(out, "{text}"))
    }
}

/// Write a `mukade.ask/1` failure object when `--json` was requested and return the `AskError` so
/// its exit code is never hidden by a closed output.
fn write_ask_err(
    out: &mut impl Write,
    harness: &str,
    as_json: bool,
    error: AskError,
) -> Result<()> {
    if as_json {
        let mut failure = json!({
            "schema": "mukade.ask/1",
            "ok": false,
            "harness": harness,
            "error": error_json(&error),
        });
        // A remote `--mcp` run says what it did before failing, in the fields of an answer.
        if let (Some(object), Some(partial)) = (failure.as_object_mut(), &error.partial) {
            object.extend(
                partial
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
        }
        let _ = writeln!(out, "{failure}");
    }
    Err(error.into())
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

#[cfg(feature = "remote")]
mod registry;

pub fn run_models(rest: &[String]) -> Result<()> {
    if rest
        .iter()
        .find(|arg| !matches!(arg.as_str(), "--json" | "--offline"))
        .is_some_and(|arg| matches!(arg.as_str(), "sync" | "status" | "search" | "inspect"))
    {
        #[cfg(not(feature = "remote"))]
        return super::forward_command("mukade-chat", "models", rest);
        #[cfg(feature = "remote")]
        return registry::run(rest);
    }
    let mut shared = Common::default();
    let mut offline = false;
    let mut remote_opts = RemoteModelsOpts::default();
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let arg = rest[i].as_str();
        match arg {
            "--offline" => offline = true,
            "--endpoint" => remote_opts.endpoint = Some(super::next(rest, &mut i)?),
            "--base-url" => remote_opts.base_url = Some(super::next(rest, &mut i)?),
            "--protocol" => remote_opts.protocol = Some(super::next(rest, &mut i)?),
            "--key-env" => remote_opts.key_env = Some(super::next(rest, &mut i)?),
            other if is_secret_flag(other) => {
                anyhow::bail!(
                    "a key is never passed on the command line: put it in an environment variable \
                     and name the variable with --key-env, or seal it in a saved profile with \
                     `mukade endpoints add --vault --key-stdin`"
                )
            }
            "-h" | "--help" => {
                out!("{MODELS_USAGE}")?;
                return Ok(());
            }
            other if common(&mut shared, other, rest, &mut i)? => {}
            other if other.starts_with('-') => {
                anyhow::bail!("unknown option {}\n\n{MODELS_USAGE}", safe_flag(other))
            }
            other => positional.push(other),
        }
        i += 1;
    }
    #[cfg(not(feature = "remote"))]
    if matches!(positional.as_slice(), ["remote"]) {
        return super::forward_command("mukade-chat", "models", rest);
    }
    let mut out = crate::output::Stdout;
    if matches!(positional.as_slice(), ["remote"]) {
        remote_opts.offline = offline;
        if let Some(timeout) = shared.timeout {
            remote_opts.timeout = timeout;
        }
        let result = if shared.root.is_some() {
            Err(AskError::unsupported(
                "remote endpoints have no local harness store; --root is not supported",
            ))
        } else if !shared.exes.is_empty() {
            Err(AskError::unsupported(
                "remote endpoints run no local executable; --<harness>-exe is not supported",
            ))
        } else {
            run_remote_models(&remote_opts)
        };
        if shared.json {
            let entry = match &result {
                Ok(list) => remote_list_json(list)?,
                Err(error) => {
                    json!({ "harness": "remote", "ok": false, "error": error_json(error) })
                }
            };
            let printed = writeln!(
                out,
                "{}",
                json!({ "schema": "mukade.models/1", "harnesses": [entry] })
            );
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
    let only: Option<HarnessId> = match positional.as_slice() {
        [] => None,
        [harness] => Some(harness.parse()?),
        [_, _, ..] => anyhow::bail!("one harness at most\n\n{MODELS_USAGE}"),
    };
    if only.is_none() && first_remote_models_flag(&remote_opts).is_some() {
        anyhow::bail!(
            "--endpoint, --base-url, --protocol and --key-env go with `mukade models remote`"
        );
    }
    if only.is_none() && (shared.root.is_some() || !shared.exes.is_empty()) {
        anyhow::bail!("--root and --<harness>-exe go with one harness: name it");
    }
    let opts_for = |exe: Option<String>| ModelsOpts {
        offline,
        timeout: shared.timeout.unwrap_or(crate::models::DEFAULT_TIMEOUT),
        exe,
    };
    if let Some(harness) = only {
        let result = if let Some(flag) = first_remote_models_flag(&remote_opts) {
            Err(AskError::unsupported(format!(
                "{flag} is only for `mukade models remote`"
            )))
        } else {
            let (roots, exe) = shared.roots(harness)?;
            crate::models::list_models(harness, &roots, &opts_for(exe))
        };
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

fn remote_list_json(list: &RemoteModelList) -> Result<Value> {
    let mut value = serde_json::to_value(list)?;
    if let Value::Object(fields) = &mut value {
        fields.insert("ok".into(), json!(true));
    }
    Ok(value)
}

fn failed_json(harness: HarnessId, error: &AskError) -> Value {
    json!({ "harness": harness, "ok": false, "error": error_json(error) })
}
