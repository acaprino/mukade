//! Pi: sessions under `PI_CODING_AGENT_DIR/sessions/`.

use super::{Destination, Harness, InterchangeDocument, StoreStats};
use crate::ask::{self, Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Opaque, Protocol, Session};
use crate::models::{Listing, ModelInfo};
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{self, Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{self, EditCall, GrepCall, Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, media::Image};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) struct Pi;

/// The file of the Pi session to continue, absolute: `session` itself when it is a session file
/// (a relative path is this process's, not the folder Pi runs in), else the file of the session
/// with that id in the store `roots` names, or in Pi's own.
fn session_file(session: &str, roots: &StoreRoots) -> Result<PathBuf, AskError> {
    let file = if Path::new(session).is_file() {
        PathBuf::from(session)
    } else {
        let mut lookup = roots.clone();
        if lookup.pi_agent_dir.is_none() {
            lookup.pi_agent_dir = crate::catalog::config_root(HarnessId::Pi).map(|(path, _)| path);
        }
        crate::reader::pi::locate(session, &lookup)
            .map_err(|error| AskError::invalid(format!("the session to continue: {error}")))?
    };
    Ok(std::path::absolute(&file).unwrap_or(file))
}

/// What a model of Pi's models.json may merge into its requests with `--no-tools`: sampling
/// parameters, none of which offers the model a tool.
const SAMPLING_PARAMS: &[&str] = &[
    "temperature",
    "top_p",
    "top_k",
    "min_p",
    "top_a",
    "typical_p",
    "presence_penalty",
    "frequency_penalty",
    "repetition_penalty",
    "seed",
    "stop",
    "max_tokens",
    "max_completion_tokens",
];

/// Pi merges a model's `samplingParams` (and those of its thinking level) from models.json into
/// every request body, after the tools: a `tools` there reaches the model whatever `--no-tools`
/// says. The file is the one in Pi's agent folder; one that cannot be read is refused. Returns
/// that folder, absolute, for `--agent-dir`: a Pi whose package.json renames it (`piConfig`, or
/// `PI_PACKAGE_DIR`) reads another folder and another variable, and would not read the file
/// checked here.
fn no_tools_models_json(opts: &AskOpts, roots: &StoreRoots) -> Result<PathBuf, AskError> {
    let refused =
        |why: String| AskError::unsupported(format!("--no-tools is refused for Pi (pi): {why}"));
    let folder = match roots.pi_agent_dir.clone() {
        Some(folder) => folder,
        None => match crate::catalog::config_root(HarnessId::Pi) {
            Some((folder, _)) => agent_folder(&folder, opts).ok_or_else(|| {
                refused(format!(
                    "mukade cannot tell which folder {} names, to check its models.json",
                    folder.display()
                ))
            })?,
            None => {
                return Err(refused(
                    "mukade cannot find Pi's agent folder, to check its models.json".into(),
                ));
            }
        },
    };
    let folder = std::path::absolute(&folder).map_err(|error| {
        refused(format!(
            "mukade cannot tell which folder {} names, to check its models.json: {error}",
            folder.display()
        ))
    })?;
    let file = folder.join("models.json");
    let text = match super::read_setup_file(&file) {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(folder),
        Err(error) => {
            return Err(refused(format!(
                "its models.json ({}) could not be read: {error}",
                file.display()
            )));
        }
    };
    let document: Value = serde_json::from_str(&super::opencode::strip_jsonc(
        text.trim_start_matches('\u{feff}'),
    ))
    .map_err(|error| {
        refused(format!(
            "its models.json ({}) is not JSON mukade can read: {error}",
            file.display()
        ))
    })?;
    match foreign_sampling_param(&document) {
        Some(name) => Err(refused(format!(
            "its models.json ({}) merges {name:?} into a model's requests (samplingParams), \
             which could offer the model a tool; with --no-tools it takes there only {}",
            file.display(),
            SAMPLING_PARAMS.join(", ")
        ))),
        None => Ok(folder),
    }
}

/// Pi rebuilds each request of a session it continues from the transcript, and a system message
/// whose `toolsAdded` gave the model tools declares them again to a model whose API takes tool
/// changes in the conversation (Anthropic's messages with native tool changes, the Responses
/// API's `additional_tools`), whatever `--no-tools` says. With `--no-tools`, a session that ever
/// gave the model a tool, or that mukade cannot read, is refused.
fn no_tools_session(file: &Path) -> Result<(), AskError> {
    use std::io::BufRead;
    let refused = |why: String| {
        AskError::unsupported(format!(
            "--no-tools is refused for Pi (pi): the session to continue ({}) {why}",
            file.display()
        ))
    };
    let handle = match super::open_setup_file(file) {
        Ok(Some(handle)) => handle,
        Ok(None) => return Err(refused("is not there".into())),
        Err(error) => return Err(refused(format!("could not be read: {error}"))),
    };
    for line in std::io::BufReader::new(handle).lines() {
        let line = line.map_err(|error| refused(format!("could not be read: {error}")))?;
        if !line.contains("toolsAdded") {
            continue;
        }
        let entry: Value = serde_json::from_str(&line).map_err(|error| {
            refused(format!(
                "has an entry that names toolsAdded and is not JSON mukade can read: {error}"
            ))
        })?;
        if adds_tools(&entry) {
            return Err(refused(
                "was made with tools (toolsAdded): Pi would declare them to the model again".into(),
            ));
        }
    }
    Ok(())
}

/// Whether a `toolsAdded` anywhere in `value` may name a tool: one that is not empty.
fn adds_tools(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(name, field)| match name.as_str() {
            "toolsAdded" => {
                !matches!(field, Value::Null)
                    && field.as_array().is_none_or(|tools| !tools.is_empty())
            }
            _ => adds_tools(field),
        }),
        Value::Array(items) => items.iter().any(adds_tools),
        _ => false,
    }
}

/// The folder Pi reads `PI_CODING_AGENT_DIR` as: `~` is the home folder, and a relative path is
/// the folder Pi runs in. `None` for a form mukade does not read the way Pi does (a `file:` URL).
fn agent_folder(folder: &Path, opts: &AskOpts) -> Option<PathBuf> {
    let text = folder.to_str()?;
    if text.starts_with("file:") {
        return None;
    }
    let home = || crate::catalog::Vars::from_env().home;
    let rest = text
        .strip_prefix("~/")
        .or_else(|| cfg!(windows).then(|| text.strip_prefix("~\\")).flatten());
    let folder = match rest {
        _ if text == "~" => home()?,
        Some(rest) => home()?.join(rest),
        None => folder.to_path_buf(),
    };
    Some(match &opts.cwd {
        Some(cwd) if folder.is_relative() => cwd.join(folder),
        _ => folder,
    })
}

/// The first key of a `samplingParams`, anywhere in models.json, that is not a sampling parameter.
fn foreign_sampling_param(value: &Value) -> Option<String> {
    let foreign = |params: &Value| match params.as_object() {
        Some(params) => params
            .keys()
            .find(|name| !SAMPLING_PARAMS.contains(&name.as_str()))
            .cloned(),
        None => Some(params.to_string()),
    };
    match value {
        Value::Object(fields) => fields.iter().find_map(|(name, field)| match name.as_str() {
            "samplingParams" => foreign(field),
            "samplingParamsByThinkingLevel" => match field.as_object() {
                Some(levels) => levels.values().find_map(foreign),
                None => Some(field.to_string()),
            },
            _ => foreign_sampling_param(field),
        }),
        Value::Array(items) => items.iter().find_map(foreign_sampling_param),
        _ => None,
    }
}

impl Harness for Pi {
    fn id(&self) -> HarnessId {
        HarnessId::Pi
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::pi::Pi
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::pi::read_file(path)
    }

    #[cfg(feature = "chat")]
    fn chat_mcp_target(
        &self,
        vars: &crate::catalog::Vars,
        server: &crate::chat::connect::Server,
    ) -> Option<crate::chat::connect::Target> {
        let folder = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let path = folder("PI_CODING_AGENT_DIR")
            .or_else(|| {
                vars.home
                    .as_ref()
                    .map(|home| home.join(".pi").join("agent"))
            })?
            .join("mcp.json");
        Some(crate::chat::connect::Target {
            path,
            format: crate::chat::connect::Format::Json,
            tables: vec!["mcpServers"],
            entry: serde_json::json!({"url": server.endpoint, "headers": server.headers(), "timeout": 330, "exposure": "direct"}),
        })
    }

    /// The extension hands the answer over itself (a message with the turn, or a continuation),
    /// so it reads mukade's own plugin format.
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        crate::chat::adapter::plugin_json(event, delivery)
    }

    /// An extension for one run (`pi -e`): it registers the MCP entry for this session and runs
    /// the hooks at session start, at each prompt and before a run settles. Nothing of the
    /// user's is written; the credential stays in the environment.
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let source = kit.plugin_source(
            "pi",
            serde_json::json!({"endpoint": kit.server.endpoint}),
            include_str!("../chat/kits/pi.js"),
        );
        let extension = kit.write("pi-extension/mukade-chat.ts", source.as_bytes())?;
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command
            .arg("-e")
            .arg(plain(&extension))
            .args(&kit.args)
            .env(
                "MUKADE_CHAT_AUTHORIZATION",
                format!("Bearer {}", kit.server.token),
            )
            .env("MUKADE_CHAT_SERVICE_ID", &kit.server.service_id);
        Ok(Some(command))
    }

    fn user_origin(&self, raw: Option<&serde_json::Value>) -> crate::reader::origin::Origin {
        use crate::reader::origin::Origin;
        let Some(raw) = raw else {
            return Origin::Unknown;
        };
        {
            match raw.get("type").and_then(|v| v.as_str()) {
                Some("custom_message") => Origin::Injected("custom_message"),
                Some("branch_summary") => Origin::Injected("branch_summary"),
                Some("message") => match raw.pointer("/message/role").and_then(|v| v.as_str()) {
                    Some("bashExecution") => raw
                        .pointer("/message/command")
                        .and_then(|v| v.as_str())
                        .map(|command| Origin::ShellCommand {
                            command: command.into(),
                        })
                        .unwrap_or(Origin::Unknown),
                    Some("user") => Origin::Typed,
                    _ => Origin::Unknown,
                },
                _ => Origin::Unknown,
            }
        }
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.pi_agent_dir.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.pi_agent_dir
    }

    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command) {
        let variable = crate::catalog::store_env(self.id());
        super::set_store_env(command, variable, self.store_root(roots));
    }

    /// Pi records a fork in the header of the session it forks into.
    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        let counted = match roots.pi_agent_dir.as_deref() {
            Some(dir) => {
                crate::reader::pi::store_summary(dir).map_err(|error| format!("{error:#}"))
            }
            None => Err(format!(
                "{} is not set: no Pi store to list",
                crate::catalog::store_env(self.id())
            )),
        };
        match counted {
            Ok(summary) => StoreStats {
                sessions: Ok(summary.sessions),
                forks: Some(summary.forks.map_err(|error| error.to_string())),
            },
            Err(error) => StoreStats {
                sessions: Err(error.clone()),
                forks: Some(Err(error)),
            },
        }
    }

    /// Pi forks a session from a file, so it summarizes one from a file too.
    fn summarizes_from_file(&self) -> bool {
        true
    }

    // `--no-session` cannot be combined with `--fork`: the fork goes to this run's folder.
    fn summary_command(
        &self,
        session: &Session,
        opts: &SummarizeOpts,
        scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        let file = session.meta.source_path.clone().ok_or_else(|| {
            HopError::Unsupported(
                "a Pi session is summarized from its own file, and this one was not read from a file"
                    .into(),
            )
        })?;
        let mut args = vec![
            "-p".into(),
            "--fork".into(),
            file,
            "--session-dir".into(),
            scratch.join("sessions").display().to_string(),
            "--no-tools".into(),
        ];
        // The provider goes apart: a model id may hold a slash itself.
        args.extend(summary::model_args(
            "--model",
            opts.model.as_deref(),
            summary::own_model(session),
            |model| match model.provider.as_deref() {
                Some(provider) => vec![
                    "--provider".into(),
                    provider.into(),
                    "--model".into(),
                    model.id.clone(),
                ],
                None => vec!["--model".into(), model.id.clone()],
            },
        ));
        summary::finish_command(session, opts, args, None, Vec::new())
    }

    /// Pi prints the summary on stdout.
    fn parse_summary_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
    ) -> Result<Reply, String> {
        Ok(Reply {
            text: stdout.to_string(),
            usage: None,
            fork: None,
        })
    }

    fn can_ask(&self) -> bool {
        true
    }

    fn can_ask_ephemeral(&self) -> bool {
        true
    }

    // `--no-tools` takes the built-in and the extensions' tools away; `--no-mcp` connects no MCP
    // server, so none of their tools is offered either. `--no-extensions` loads none of the user's
    // extensions: one may rewrite each request (`before_provider_request`) and add tools to it.
    // A model's `samplingParams` in models.json are merged into each request too: with
    // `--no-tools` they may hold only sampling parameters, and `--agent-dir` names the folder whose
    // models.json mukade checked: a Pi rebranded by its package.json (`piConfig`) reads another
    // folder and another variable than `PI_CODING_AGENT_DIR`. `--tools` and `--no-builtin-tools` would
    // name tools again, and an extension, a skill or a project's files the caller loads are code
    // that may register and turn on its own: the caller's arguments are those of the model, the
    // prompt and what Pi leaves out. Pi reads an option by its whole argument (`--model=x` goes to
    // its extensions as a flag of theirs), so each value is the next argument.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Supported {
            how: "--no-tools --no-mcp --no-extensions --agent-dir <the folder checked>, and \
                  models.json's samplingParams only sampling parameters, and no session made with tools",
            allowed_args: const {
                &[
                    super::AllowedArg::value(&["--model"]).without_equals(),
                    super::AllowedArg::value(&["--provider"]).without_equals(),
                    super::AllowedArg::value(&["--api-key"]).without_equals(),
                    super::AllowedArg::value(&["--system-prompt"]).without_equals(),
                    super::AllowedArg::value(&["--append-system-prompt"]).without_equals(),
                    super::AllowedArg::value(&["--thinking"]).without_equals(),
                    super::AllowedArg::value(&["-n", "--name"]).without_equals(),
                    super::AllowedArg::value(&["-xt", "--exclude-tools"]).without_equals(),
                    super::AllowedArg::flag(&["-ne", "--no-extensions"]),
                    super::AllowedArg::flag(&["-ns", "--no-skills"]),
                    super::AllowedArg::flag(&["-np", "--no-prompt-templates"]),
                    super::AllowedArg::flag(&["-nc", "--no-context-files"]),
                    super::AllowedArg::flag(&["-na", "--no-approve"]),
                    super::AllowedArg::flag(&["--no-themes"]),
                    super::AllowedArg::flag(&["--offline"]),
                    super::AllowedArg::flag(&["--verbose"]),
                ]
            },
        }
    }

    // `--append-system-prompt` takes a text or the name of a file, whose content it adds after
    // its own system prompt: a file's name is all a launcher has to pass, whatever the text holds.
    fn system_prompt(&self) -> Option<&'static str> {
        Some("--append-system-prompt <a file of the run>")
    }

    // Print mode reads the prompt on stdin; `--mode json` prints its events. The session continued
    // is named by its file, absolute: given an id, Pi asks on stdin whether to fork a session of
    // another project folder, and would read the prompt as the answer; and it would read a relative
    // path in the folder it runs in. An ephemeral run is `--no-session`, or a fork of the session
    // continued into this run's folder, which goes with it.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(HarnessId::Pi, opts)?;
        ask::system_argument_twice(HarnessId::Pi, opts, &["--append-system-prompt"])?;
        if opts.model.is_none() && opts.provider.is_some() {
            return Err(AskError::invalid(
                "Pi searches a provider for the model named: pass --model too",
            ));
        }
        let mut args: Vec<String> = ["-p", "--mode", "json"].map(String::from).to_vec();
        if let Some(provider) = &opts.provider {
            args.extend(["--provider".into(), provider.clone()]);
        }
        if let Some(model) = &opts.model {
            args.extend(["--model".into(), model.clone()]);
        }
        if let Some(effort) = &opts.effort {
            args.extend(["--thinking".into(), effort.clone()]);
        }
        if opts.no_tools {
            let folder = no_tools_models_json(opts, roots)?;
            args.extend([
                "--no-tools".into(),
                "--no-mcp".into(),
                "--no-extensions".into(),
                "--agent-dir".into(),
                folder.display().to_string(),
            ]);
        }
        let continued = |session: &str| {
            let file = session_file(session, roots)?;
            if opts.no_tools {
                no_tools_session(&file)?;
            }
            Ok::<_, AskError>(file.display().to_string())
        };
        match (&opts.session, opts.ephemeral) {
            (Some(session), true) => args.extend([
                "--fork".into(),
                continued(session)?,
                "--session-dir".into(),
                scratch.join("sessions").display().to_string(),
            ]),
            (Some(session), false) => args.extend(["--session".into(), continued(session)?]),
            (None, true) => args.push("--no-session".into()),
            (None, false) => {}
        }
        let mut files = Vec::new();
        if let Some(system) = opts.system_text() {
            let file = scratch.join(ask::SYSTEM_FILE);
            files.push((file.clone(), system.to_string()));
            args.extend(["--append-system-prompt".into(), file.display().to_string()]);
        }
        args.extend(opts.extra_args.iter().cloned());
        Ok(AskCommand {
            program: ask::program(HarnessId::Pi, opts),
            args,
            stdin: Some(prompt.into()),
            env: Vec::new(),
            output_file: None,
            files,
            counted: ask::Counted::Run,
        })
    }

    /// The `session` event names the session; each assistant `message_end` carries the model,
    /// provider, tokens and cost of one call. The answer is the last assistant message, whose
    /// `stopReason` says whether the run ended in an error.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
        _opts: &AskOpts,
    ) -> Result<Answer, String> {
        let mut answer = Answer::default();
        let mut last: Option<Value> = None;
        for event in ask::json_lines(stdout) {
            match event.get("type").and_then(Value::as_str) {
                Some("session") if answer.session_id.is_none() => {
                    answer.session_id = ask::text_of(&event, "/id").map(str::to_owned);
                }
                Some("message_end")
                    if event.pointer("/message/role").and_then(Value::as_str)
                        == Some("assistant") =>
                {
                    let usage = event.pointer("/message/usage");
                    let field = |name: &str| ask::count(usage.and_then(|usage| usage.get(name)));
                    answer.usage.add(&ask::Usage {
                        input_tokens: field("input"),
                        output_tokens: field("output"),
                        cache_read_tokens: field("cacheRead"),
                        cache_write_tokens: field("cacheWrite"),
                        reasoning_tokens: None,
                        cost_usd: ask::cost(usage.and_then(|usage| usage.pointer("/cost/total"))),
                    });
                    last = event.get("message").cloned();
                }
                _ => {}
            }
        }
        let Some(message) = last else {
            return Ok(answer);
        };
        match message.get("stopReason").and_then(Value::as_str) {
            Some("error") => {
                return Err(format!(
                    "Pi reported an error: {}",
                    ask::text_of(&message, "/errorMessage").unwrap_or("no message")
                ));
            }
            Some("aborted") => return Err("Pi's run was aborted".into()),
            _ => {}
        }
        answer.model = ask::text_of(&message, "/model").map(str::to_owned);
        answer.provider = ask::text_of(&message, "/provider").map(str::to_owned);
        answer.text = message
            .get("content")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|part| part.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_default();
        Ok(answer)
    }

    /// `pi --list-models`: the models of the providers Pi has credentials for, as a table.
    fn models(&self) -> Listing {
        Listing::Command {
            args: vec!["--list-models".into()],
            offline_args: vec!["--offline".into()],
            offline_env: Vec::new(),
            note: Some(
                "the models of the providers Pi has credentials or a models.json entry for".into(),
            ),
        }
    }

    /// `provider  model  context  max-out  thinking  images`, one row per model; any other line
    /// (the header, "No models available") is not a row.
    fn parse_models(&self, stdout: &str) -> Result<Vec<ModelInfo>, String> {
        Ok(stdout
            .lines()
            .filter_map(|line| {
                let cells: Vec<&str> = line.split_whitespace().collect();
                let [provider, id, context, max_out, thinking, images] = cells[..] else {
                    return None;
                };
                let thinking = crate::models::table_flag(thinking)?;
                let images = crate::models::table_flag(images)?;
                Some(ModelInfo {
                    context_window: crate::models::table_size(context),
                    max_output_tokens: crate::models::table_size(max_out),
                    reasoning: Some(thinking),
                    images: Some(images),
                    ..ModelInfo::of_provider(provider, id)
                })
            })
            .collect())
    }
}

impl Destination for Pi {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::pi::Pi
    }

    /// Pi speaks whatever its configured provider speaks.
    fn protocol(&self) -> Option<Protocol> {
        None
    }

    /// A `thinkingSignature` is replayed, and an Anthropic encrypted payload as Pi's own
    /// `redacted: true` block. A Chat envelope is not kept: only one with a scalar conversion fits.
    fn payload_has_place(&self, opaque: &Opaque) -> bool {
        crate::policy::scalar_chat_payload(opaque)
            && (opaque.signature.is_some()
                || (opaque.encrypted.is_some() && opaque.protocol == Protocol::AnthropicMessages))
    }

    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        super::validate_file_write(self, opts)?;
        super::refuse_held_id(opts, "Pi already has a session", |id| {
            Ok(crate::reader::pi::session_file_of(&opts.roots, id)?
                .map(|file| file.display().to_string()))
        })
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        None
    }

    /// Pi's `bash` tool runs `shellPath` when its settings name one, else a POSIX shell (Git Bash
    /// on Windows, `bash` or `sh` elsewhere). A `shellPath` of no known dialect names none.
    fn default_shell(&self, roots: &StoreRoots, cwd: Option<&Path>) -> Option<Shell> {
        match shell_path(roots.pi_agent_dir.as_deref(), cwd) {
            Some(path) => tools::shell_named(&path),
            None => Some(Shell::Posix),
        }
    }

    fn offered(&self) -> ToolSet {
        ToolSet { names: PINNED }
    }

    /// The pinned list, plus `powershell` where the settings' `defaultTools` turn it on.
    fn offered_in(&self, roots: &StoreRoots, cwd: Option<&Path>) -> ToolSet {
        let names = if powershell_tool(roots.pi_agent_dir.as_deref(), cwd) {
            WITH_POWERSHELL
        } else {
            PINNED
        };
        ToolSet { names }
    }

    /// Pi offers `grep`, `find` and `ls` only when it is told to; a caller that knows it widens the
    /// offered set, and the calls take these shapes.
    fn translate(
        &self,
        canonical: &CanonicalTool,
        _source_name: &str,
        input: &Value,
        dest_shell: Option<Shell>,
    ) -> Translation {
        match canonical {
            // `bash` runs a `shellPath` of PowerShell; otherwise a PowerShell call needs Pi's own
            // `powershell` tool, which the offered set has only where it is turned on.
            CanonicalTool::PowerShell if dest_shell != Some(Shell::PowerShell) => {
                shell_call("powershell", input)
            }
            CanonicalTool::Bash | CanonicalTool::PowerShell => shell(canonical, input, dest_shell),
            CanonicalTool::Read => tools::read_by_path(input),
            CanonicalTool::Write => tools::write_by_path(input),
            CanonicalTool::Edit | CanonicalTool::MultiEdit => edit(canonical, input),
            CanonicalTool::Grep => grep(input),
            CanonicalTool::Glob => match tools::glob_input(input) {
                Ok(input) => Translation::Call {
                    name: "find",
                    input,
                },
                Err(text) => text,
            },
            CanonicalTool::Ls => ls(input),
            CanonicalTool::WebFetch => match tools::url_of(input) {
                Ok(_) => Translation::Text {
                    why: "no webfetch tool offered",
                },
                Err(text) => text,
            },
            CanonicalTool::WebSearch => match tools::query_of(input) {
                Ok(_) => Translation::Text {
                    why: "web search is server-side or absent",
                },
                Err(text) => text,
            },
            _ => tools::OTHER_CAPABILITY,
        }
    }

    fn accepted_keys(&self, canonical: &CanonicalTool) -> &'static [&'static str] {
        match canonical {
            CanonicalTool::Glob => &["pattern", "path", "limit"],
            _ => tools::common_keys(canonical),
        }
    }

    /// A step that ended aborted or in error keeps that end as its `stopReason`.
    fn failed_steps_are_replies(&self) -> bool {
        false
    }

    /// A fork's header names its origin's file (`parentSession`), as Pi's `/fork` writes it.
    fn links_forks(&self) -> bool {
        true
    }

    fn image_in_result(&self, image: &Image) -> Value {
        crate::writer::pi::image_block(image)
    }
}

const PINNED: &[&str] = &["read", "bash", "edit", "write"];
const WITH_POWERSHELL: &[&str] = &["read", "bash", "powershell", "edit", "write"];

/// Whether the `defaultTools` Pi's settings name turn on its `powershell` tool: `powershell` or
/// `+powershell` turns it on, `-powershell` off, the last one winning; the project's settings over
/// the agent directory's, as for `shellPath`. Without the setting it is off, as in Pi.
fn powershell_tool(agent_dir: Option<&Path>, cwd: Option<&Path>) -> bool {
    let project = super::project_dir(cwd).map(|cwd| cwd.join(".pi").join("settings.json"));
    let global = agent_dir.map(|dir| dir.join("settings.json"));
    [project, global]
        .into_iter()
        .flatten()
        .find_map(|file| {
            let text = std::fs::read_to_string(file).ok()?;
            let settings: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
            let tools = settings.get("defaultTools")?.as_array()?.clone();
            Some(
                tools
                    .iter()
                    .filter_map(Value::as_str)
                    .fold(false, |on, name| match name.trim() {
                        "powershell" | "+powershell" => true,
                        "-powershell" => false,
                        _ => on,
                    }),
            )
        })
        .unwrap_or(false)
}

/// The `shellPath` Pi's settings name: `<cwd>/.pi/settings.json` (`cwd` an existing absolute
/// folder) over `<agent dir>/settings.json`, as Pi merges them. A file that does not parse, or has
/// no non-empty string there, names none.
fn shell_path(agent_dir: Option<&Path>, cwd: Option<&Path>) -> Option<String> {
    let project = super::project_dir(cwd).map(|cwd| cwd.join(".pi").join("settings.json"));
    let global = agent_dir.map(|dir| dir.join("settings.json"));
    [project, global].into_iter().flatten().find_map(|file| {
        let text = std::fs::read_to_string(file).ok()?;
        let settings: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        settings
            .get("shellPath")?
            .as_str()
            .filter(|path| !path.trim().is_empty())
            .map(str::to_string)
    })
}

// ---------------------------------------------------------------------------------------------
// tools toward Pi

/// A shell call toward `bash`, which runs the dialect `dest_shell` names (L13).
fn shell(canonical: &CanonicalTool, input: &Value, dest_shell: Option<Shell>) -> Translation {
    if let Some(text) = tools::other_dialect(canonical, dest_shell) {
        return text;
    }
    shell_call("bash", input)
}

/// L12: Pi measures the timeout in **seconds**, the canonical form in milliseconds. `bash` and
/// `powershell` take the same input.
fn shell_call(name: &'static str, input: &Value) -> Translation {
    let Some(command) = tools::command_of(input) else {
        return Translation::Text { why: "no command" };
    };
    if tools::in_background(input) {
        return tools::NO_BACKGROUND;
    }
    let mut pairs: Vec<(&str, Value)> = vec![("command", command)];
    if let Some(ms) = tools::arg(input, "timeout").and_then(Value::as_u64) {
        pairs.push(("timeout", Value::from(ms.div_ceil(1000))));
    }
    Translation::Call {
        name,
        input: tools::obj_pairs(pairs),
    }
}

/// Pi's `edit` holds its changes in `edits`. "All occurrences" has no counterpart in it, so it
/// blocks translation (L13).
fn edit(canonical: &CanonicalTool, input: &Value) -> Translation {
    let (path, old, new, replace_all) = match tools::edit_call(canonical, input) {
        Ok(EditCall::One {
            path,
            old,
            new,
            replace_all,
        }) => (path, old, new, replace_all),
        Ok(EditCall::Several { path, entries }) => return multi_edit(path, entries),
        Err(text) => return text,
    };
    if replace_all {
        return Translation::Text {
            why: "replace_all has no counterpart in Pi",
        };
    }
    let edits = Value::Array(vec![tools::obj([("oldText", old), ("newText", new)])]);
    Translation::Call {
        name: "edit",
        input: tools::obj([("path", path), ("edits", edits)]),
    }
}

/// Several changes in one call, which only Pi's `edit` takes.
fn multi_edit(path: Value, entries: &[Value]) -> Translation {
    if entries.is_empty() {
        return Translation::Text { why: "no edits" };
    }
    let mut mapped = Vec::new();
    for entry in entries {
        if tools::flag(entry, "replace_all") || tools::flag(entry, "replaceAll") {
            return Translation::Text {
                why: "replace_all has no counterpart in Pi",
            };
        }
        let Some((old, new)) = tools::change_of(entry) else {
            return Translation::Text {
                why: "an edit without its old and new text",
            };
        };
        mapped.push(tools::obj([("oldText", old), ("newText", new)]));
    }
    Translation::Call {
        name: "edit",
        input: tools::obj([("path", path), ("edits", Value::Array(mapped))]),
    }
}

fn grep(input: &Value) -> Translation {
    let GrepCall {
        mut pairs,
        filter,
        limit,
        context,
        ignore_case,
        literal,
    } = match tools::grep_call(input) {
        Ok(grep) => grep,
        Err(text) => return text,
    };
    if let Some(filter) = filter {
        pairs.push(("glob", filter));
    }
    if let Some(i) = ignore_case {
        pairs.push(("ignoreCase", Value::Bool(i)));
    }
    if let Some(literal) = literal {
        pairs.push(("literal", literal));
    }
    if let Some(context) = context {
        pairs.push(("context", context));
    }
    if let Some(limit) = limit {
        pairs.push(("limit", limit));
    }
    Translation::Call {
        name: "grep",
        input: tools::obj_pairs(pairs),
    }
}

fn ls(input: &Value) -> Translation {
    let mut pairs: Vec<(&str, Value)> = Vec::new();
    for key in ["path", "limit"] {
        if let Some(v) = tools::arg(input, key) {
            pairs.push((key, v.clone()));
        }
    }
    Translation::Call {
        name: "ls",
        input: tools::obj_pairs(pairs),
    }
}

/// A path without Windows's `\\?\` prefix, which Pi's extension loader would not take.
#[cfg(feature = "chat")]
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::shell_path;
    use crate::scratch::Scratch;
    use std::path::Path;

    /// `PI_CODING_AGENT_DIR` as Pi reads it: `~` is the home folder, a relative path is the folder
    /// Pi runs in, and a `file:` URL is not guessed at.
    #[test]
    fn the_agent_folder_is_read_as_pi_reads_it() {
        let home = crate::catalog::Vars::from_env().home.unwrap();
        let cwd = home.join("run-here");
        let opts = crate::ask::AskOpts {
            cwd: Some(cwd.clone()),
            ..Default::default()
        };
        let folder = |path: &Path| super::agent_folder(path, &opts);
        assert_eq!(folder(Path::new("~")), Some(home.clone()));
        assert_eq!(folder(Path::new("~/agent")), Some(home.join("agent")));
        assert_eq!(folder(Path::new("agent")), Some(cwd.join("agent")));
        let absolute = home.join("elsewhere");
        assert_eq!(folder(&absolute), Some(absolute.clone()));
        assert_eq!(folder(Path::new("file:///agent")), None);
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The project's settings are read only in an absolute folder that exists: a relative one
    /// would be read against mukade's own working folder.
    #[test]
    fn a_relative_project_is_not_read() {
        let project = Scratch::in_working_dir("pi-relative");
        put(
            &project.join(".pi/settings.json"),
            r#"{"shellPath":"pwsh"}"#,
        );
        assert_eq!(shell_path(None, Some(&project)).as_deref(), Some("pwsh"));
        assert_eq!(shell_path(None, Some(&project.relative())), None);
    }

    /// A settings file saved with a byte-order mark is read like any other.
    #[test]
    fn a_settings_file_with_a_byte_order_mark_is_read() {
        let agent = Scratch::new("pi-bom");
        put(
            &agent.join("settings.json"),
            "\u{feff}{\"shellPath\":\"pwsh\"}",
        );
        assert_eq!(shell_path(Some(&agent), None).as_deref(), Some("pwsh"));
    }

    /// Pi's `powershell` tool is offered where `defaultTools` turns it on, the last entry
    /// winning; a PowerShell call goes to it there, and to `bash` toward a `shellPath` of
    /// PowerShell.
    #[test]
    fn a_powershell_call_takes_the_powershell_tool_where_it_is_turned_on() {
        use crate::model::{CanonicalTool, HarnessId};
        use crate::tools::{Shell, Translation};
        for (setting, on) in [
            (
                r#"{"defaultTools":["read","powershell","edit","write"]}"#,
                true,
            ),
            (r#"{"defaultTools":["+powershell"]}"#, true),
            (r#"{"defaultTools":["+powershell","-powershell"]}"#, false),
            (r#"{"defaultTools":["+codemode"]}"#, false),
            ("{}", false),
        ] {
            let agent = Scratch::new("pi-powershell");
            put(&agent.join("settings.json"), setting);
            assert_eq!(super::powershell_tool(Some(&agent), None), on, "{setting}");
        }
        let pi = crate::harnesses::get(HarnessId::Pi).destination().unwrap();
        let input = serde_json::json!({"command": "Get-ChildItem", "timeout": 1500});
        let call =
            |shell| match pi.translate(&CanonicalTool::PowerShell, "PowerShell", &input, shell) {
                Translation::Call { name, input } => (name, input["timeout"].clone()),
                other => panic!("{other:?}"),
            };
        assert_eq!(
            call(Some(Shell::Posix)),
            ("powershell", serde_json::json!(2))
        );
        assert_eq!(call(None).0, "powershell");
        assert_eq!(call(Some(Shell::PowerShell)).0, "bash");
        assert!(!pi.offered().contains("powershell"));
    }
}
