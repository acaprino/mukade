//! OpenCode: one SQLite database, named by `OPENCODE_DB`.

use super::{Destination, Harness, InterchangeDocument, StoreStats};
use crate::ask::{self, Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Kind, Opaque, Protocol, Session};
use crate::models::{Listing, ModelInfo};
use crate::native_compaction::NativeCompaction;
use crate::policy::Clock;
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{self, Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{self, EditCall, GrepCall, Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, media::Image, plan::Plan};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) struct OpenCode;

impl Harness for OpenCode {
    fn id(&self) -> HarnessId {
        HarnessId::OpenCode
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::opencode::Opencode
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::opencode::read_file(path)
    }

    /// `opencode session export`, with the binary OpenCode's own resolution finds.
    fn store_read_starts(&self) -> Option<&'static str> {
        Some(
            "an OpenCode session is read with the opencode MUKADE_OPENCODE_EXE names, else the \
             one on PATH",
        )
    }

    #[cfg(feature = "chat")]
    fn chat_mcp_target(
        &self,
        vars: &crate::catalog::Vars,
        server: &crate::chat::connect::Server,
    ) -> Option<crate::chat::connect::Target> {
        let path = crate::catalog::config_default_with(self.id(), vars)?.join("opencode.json");
        Some(crate::chat::connect::Target {
            path,
            format: crate::chat::connect::Format::Json,
            tables: vec!["mcp", "servers"],
            entry: serde_json::json!({"type": "remote", "url": server.endpoint, "oauth": false, "protocol": "legacy",
                "headers": server.headers(), "timeout": {"execution": 330000}}),
        })
    }

    /// The plugin hands the answer over itself (a synthetic message), so it reads mukade's own
    /// plugin format.
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        crate::chat::adapter::plugin_json(event, delivery)
    }

    /// A server plugin for one run, named with the MCP entry in `OPENCODE_CONFIG_CONTENT`, which
    /// OpenCode reads as one more configuration document: the user's own files are not touched.
    /// The plugin runs in OpenCode's server, so the instance runs a private one (`--standalone`)
    /// that has this environment; the shared background service would not. The credential stays
    /// in the environment (`{env:…}`).
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let refused = |message: String| crate::bus::ChatError {
            code: "invalid_arguments".into(),
            message,
            retryable: false,
            ack_batch_id: None,
        };
        if kit
            .args
            .iter()
            .any(|a| a == "--server" || a.starts_with("--server="))
        {
            return Err(refused(
                "a launched OpenCode runs its own private server (--standalone); --server cannot be passed".into(),
            ));
        }
        let plugin = kit.folder.join("opencode-plugin");
        kit.write(
            "opencode-plugin/package.json",
            br#"{"name":"mukade-chat","private":true,"type":"module"}"#,
        )?;
        let source = kit.plugin_source(
            "opencode",
            serde_json::json!({}),
            include_str!("../chat/kits/opencode.js"),
        );
        kit.write("opencode-plugin/server.js", source.as_bytes())?;
        let content = chat_config(
            std::env::var("OPENCODE_CONFIG_CONTENT").ok().as_deref(),
            &plugin,
            &kit.server.endpoint,
        )
        .map_err(refused)?;
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command
            .args(standalone_args(&kit.args))
            .env("OPENCODE_CONFIG_CONTENT", content)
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
            let data = raw.get("data").unwrap_or(raw);
            let decoded = data
                .as_str()
                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
            let data = decoded.as_ref().unwrap_or(data);
            if raw
                .get("type")
                .or_else(|| data.get("type"))
                .and_then(|v| v.as_str())
                == Some("user")
            {
                Origin::Typed
            } else {
                Origin::Unknown
            }
        }
    }

    fn read_bound(&self, path: &Path, id: &str) -> anyhow::Result<Session> {
        crate::bus::read_opencode_bound(path, id)
    }

    fn store_folder(&self, root: &Path) -> PathBuf {
        match root.extension() {
            Some(_) => root.parent().unwrap_or(root).to_path_buf(),
            None => root.to_path_buf(),
        }
    }

    fn store_holds(&self, root: &Path, path: &Path) -> bool {
        path == root
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.opencode_db.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.opencode_db
    }

    /// The store is the database file: an existing folder means its `opencode.db`.
    fn set_store_root(&self, roots: &mut StoreRoots, root: &Path) {
        roots.opencode_db = Some(if root.is_dir() {
            root.join("opencode.db")
        } else {
            root.to_path_buf()
        });
    }

    /// OpenCode reads a relative `OPENCODE_DB` beneath its data directory, not the cwd:
    /// `$XDG_DATA_HOME/opencode/custom.db` (or the same fallback the catalog uses).
    fn resolve_store_path(&self, path: PathBuf, vars: &crate::catalog::Vars) -> PathBuf {
        if path.is_absolute() || self.store_is_in_memory(&path) {
            return path;
        }
        crate::catalog::store_default_with(self.id(), vars)
            .and_then(|default| default.parent().map(|dir| dir.join(&path)))
            .unwrap_or(path)
    }

    /// SQLite's `:memory:` database.
    fn store_is_in_memory(&self, root: &Path) -> bool {
        root.as_os_str() == ":memory:"
    }

    fn store_database(&self, roots: &StoreRoots) -> Option<PathBuf> {
        crate::reader::opencode::store_database(roots).filter(|path| !self.store_is_in_memory(path))
    }

    fn reservation_directory(&self, root: &Path) -> anyhow::Result<PathBuf> {
        let mut path = crate::portable::resolve_write_path(root)?;
        // A new database might be named by a dangling symlink. Follow it before locking, just
        // as for an already existing database, so its target and alias use the same directory.
        for _ in 0..40 {
            let parent = path
                .parent()
                .filter(|dir| !dir.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            match path.symlink_metadata() {
                Ok(info) if info.is_symlink() => {
                    path = crate::portable::resolve_write_path(
                        &parent.join(std::fs::read_link(&path)?),
                    )?;
                }
                Ok(_) => return Ok(parent.to_path_buf()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(parent.to_path_buf());
                }
                Err(error) => return Err(error.into()),
            }
        }
        anyhow::bail!(
            "too many symlinks in destination database path {}",
            root.display()
        );
    }

    /// The database is passed, or the variable removed so the process does not inherit another
    /// store (L1). XDG variables must still be supplied by the caller when OpenCode needs them.
    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command) {
        let variable = crate::catalog::store_env(self.id());
        match self.store_root(roots) {
            Some(db) => command.env(variable, db),
            None => command.env_remove(variable),
        };
    }

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        let counted = match roots.opencode_db.as_deref() {
            Some(db) => crate::reader::opencode::store_counts(db),
            None => Err(anyhow::anyhow!("no OpenCode database to count")),
        };
        match counted {
            Ok(counts) => StoreStats {
                sessions: Ok(counts.sessions),
                forks: Some(Ok(counts.forks)),
            },
            Err(error) => {
                let error = format!("{error:#}");
                StoreStats {
                    sessions: Err(error.clone()),
                    forks: Some(Err(error)),
                }
            }
        }
    }

    // Every `run` writes to the store: the fork is deleted once the reply is in.
    fn summary_command(
        &self,
        session: &Session,
        opts: &SummarizeOpts,
        _scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        let mut args: Vec<String> = [
            "run",
            "--standalone",
            "--session",
            &session.meta.id,
            "--fork",
            "--format",
            "json",
        ]
        .map(String::from)
        .to_vec();
        // A model is named only with its provider.
        args.extend(summary::model_args(
            "-m",
            opts.model.as_deref(),
            summary::own_model(session),
            |model| match model.provider.as_deref() {
                Some(provider) => vec!["-m".into(), format!("{provider}/{}", model.id)],
                None => Vec::new(),
            },
        ));
        // The agent of mukade's that may use no tool: rules of the caller's own agents cannot
        // allow one back.
        args.extend(["--agent".into(), NO_TOOLS_AGENT.into()]);
        let env = vec![(
            "OPENCODE_CONFIG_CONTENT".into(),
            deny_all(std::env::var("OPENCODE_CONFIG_CONTENT").ok().as_deref())
                .map_err(HopError::Unsupported)?,
        )];
        summary::finish_command(session, opts, args, None, env)
    }

    /// The `text` events, joined.
    fn parse_summary_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
    ) -> Result<Reply, String> {
        let mut texts = Vec::new();
        for event in stdout
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        {
            match event.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(text) = event.pointer("/part/text").and_then(Value::as_str) {
                        texts.push(text.to_string());
                    }
                }
                // A model that reached for a tool was working, not summarizing.
                Some("tool_use") => {
                    return Err(format!(
                        "the model called a tool ({}) instead of only summarizing",
                        event
                            .pointer("/part/tool")
                            .and_then(Value::as_str)
                            .unwrap_or("?")
                    ));
                }
                Some("error") => {
                    let error = event.get("error").unwrap_or(&event);
                    let message = error
                        .pointer("/data/message")
                        .or_else(|| error.get("message"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| error.to_string());
                    return Err(format!("OpenCode reported an error: {message}"));
                }
                _ => {}
            }
        }
        Ok(Reply {
            text: texts.join("\n\n"),
            usage: None,
            fork: fork_of(stdout),
        })
    }

    /// The fork exists as soon as OpenCode names it: it goes whatever came of the run, and a
    /// failure says how to remove one that stayed.
    fn after_summary(
        &self,
        command: &SummaryCommand,
        roots: &StoreRoots,
        stdout: &str,
    ) -> Option<String> {
        fork_of(stdout).and_then(|fork| delete_fork(command, roots, &fork))
    }

    fn can_ask(&self) -> bool {
        true
    }

    fn can_ask_ephemeral(&self) -> bool {
        true
    }

    // An agent of mukade's whose permission denies every tool, and the same denial for every
    // other agent, in the configuration of the run (`OPENCODE_CONFIG_CONTENT`). The caller's
    // `--agent` would run another agent, `--server` another server, which reads its own
    // configuration and never this run's, and `--auto` would approve what is not denied: the
    // caller's arguments are those of the title, the files attached and the logs. What the
    // permission does not reach, a plugin, a request body or a package's setting of the
    // configuration, an agent of mukade's name in a file, a models catalog of the caller's, is
    // refused before the run ([`check_no_tools_config`]).
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Supported {
            how: "--agent mukade-no-tools, an agent whose permission denies every tool \
                  (OPENCODE_CONFIG_CONTENT)",
            allowed_args: const {
                &[
                    super::AllowedArg::value(&["--title"]),
                    super::AllowedArg::value(&["-f", "--file"]),
                    super::AllowedArg::value(&["--log-level"]),
                    super::AllowedArg::flag(&["--thinking"]),
                    super::AllowedArg::flag(&["--print-logs"]),
                    super::AllowedArg::flag(&["--archived"]),
                ]
            },
        }
    }

    // `instructions` are files OpenCode adds to its system prompt: the run's inline configuration
    // names one more, beside the caller's own.
    fn system_prompt(&self) -> super::SystemPrompt {
        super::SystemPrompt::Native {
            how: "OPENCODE_CONFIG_CONTENT, with a file of the run added to its instructions",
        }
    }

    // `run` reads the prompt on stdin, with a private server that keeps to the store the caller
    // named. Every run writes to the store: an ephemeral one is a new session, or a fork of the
    // one continued, deleted once the answer is in (`after_ask`). A model is `provider/model`, an
    // effort its `#variant`.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(HarnessId::OpenCode, opts)?;
        if opts.model.is_none() && opts.provider.is_some() {
            return Err(AskError::invalid(
                "OpenCode names a provider with its model (provider/model): pass --model too",
            ));
        }
        // The session an ephemeral run deletes is the one it made: an argument that picks one the
        // store already holds would have it deleted.
        if opts.ephemeral
            && let Some(arg) = opts.extra_args.iter().find(|arg| picks_session(arg))
        {
            return Err(AskError::invalid(format!(
                "--ephemeral deletes the session the run makes, and {arg} would make the run \
                 continue one of the store's: name it with --session, which forks it"
            )));
        }
        // `run --session` makes the session when the store has none by that id: a mistyped id
        // would answer in a new conversation as if it went on with the old one. An ephemeral run
        // forks the session it names (`--fork`), and a fork of nothing is no continuation either:
        // the id is looked up the same way.
        if let Some(session) = opts.session.as_deref() {
            use crate::reader::opencode::{selected_session_file, store_database, store_holds};
            let held = match roots.opencode_db.as_deref() {
                Some(db) if !self.store_is_in_memory(db) => {
                    let found = selected_session_file(roots, session).map_err(|error| {
                        AskError::invalid(format!(
                            "could not check OpenCode session {session}: {error:#}"
                        ))
                    })?;
                    if let Some(other) = found.as_deref().filter(|other| *other != db) {
                        return Err(AskError::invalid(format!(
                            "OpenCode session {session} is in {}; select that database with --root or OPENCODE_DB",
                            other.display()
                        )));
                    }
                    Some(found.is_some())
                }
                _ => store_holds(roots, session),
            };
            if held == Some(false) {
                return Err(AskError::invalid(format!(
                    "no OpenCode session {session} in {}",
                    store_database(roots)
                        .map_or_else(|| "its store".to_string(), |db| db.display().to_string())
                )));
            }
        }
        if opts.model.is_none() && opts.effort.is_some() {
            return Err(AskError::invalid(
                "OpenCode takes an effort as the variant of a named model \
                 (provider/model#variant): pass --model too",
            ));
        }
        let mut args: Vec<String> = ["run", "--standalone", "--format", "json"]
            .map(String::from)
            .to_vec();
        if let Some(session) = &opts.session {
            args.extend(["--session".into(), session.clone()]);
            if opts.ephemeral {
                args.push("--fork".into());
            }
        }
        if let Some(model) = &opts.model {
            let mut spec = match &opts.provider {
                Some(provider) => format!("{provider}/{model}"),
                None => model.clone(),
            };
            if let Some(effort) = &opts.effort {
                if model.contains('#') {
                    return Err(AskError::invalid(format!(
                        "the model {model:?} names its variant already: leave --effort out"
                    )));
                }
                spec = format!("{spec}#{effort}");
            }
            args.extend(["-m".into(), spec]);
        }
        // The inline configuration the caller set, with the run's system prompt among its
        // instructions: what a run with no tool adds its rules to.
        let mut files = Vec::new();
        let inline = match &opts.system {
            Some(system) => {
                let file = scratch.join("system-prompt.md");
                files.push((file.clone(), system.clone()));
                let caller = std::env::var(INLINE_CONFIG).ok();
                Some(with_instructions(caller.as_deref(), &file).map_err(AskError::invalid)?)
            }
            None => None,
        };
        let env = if opts.no_tools {
            args.extend(["--agent".into(), NO_TOOLS_AGENT.into()]);
            no_tools_env(opts, roots, inline)?
        } else {
            inline
                .map(|content| vec![(INLINE_CONFIG.to_string(), content)])
                .unwrap_or_default()
        };
        args.extend(opts.extra_args.iter().cloned());
        Ok(AskCommand {
            program: ask::program(HarnessId::OpenCode, opts),
            args,
            stdin: Some(prompt.into()),
            env,
            output_file: None,
            files,
            counted: ask::Counted::Run,
        })
    }

    /// The events of the run's own session (a subagent's carry another `sessionID`): the text
    /// parts of the last step that wrote any, the tokens and cost of every `step_finish`, and an
    /// `error` event's message.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
        _opts: &AskOpts,
    ) -> Result<Answer, String> {
        let mut answer = Answer::default();
        let mut step: Vec<String> = Vec::new();
        let mut last = None;
        for event in ask::json_lines(stdout) {
            let session = ask::text_of(&event, "/sessionID");
            match (&answer.session_id, session) {
                (None, Some(session)) => answer.session_id = Some(session.to_owned()),
                (Some(own), Some(session)) if own != session => continue,
                _ => {}
            }
            match event.get("type").and_then(Value::as_str) {
                Some("step_start") => {
                    if !step.is_empty() {
                        last = Some(step.join("\n\n"));
                        step.clear();
                    }
                }
                Some("text") => {
                    if let Some(text) = ask::text_of(&event, "/part/text") {
                        step.push(text.to_string());
                    }
                }
                Some("step_finish") => {
                    let tokens = event.pointer("/part/tokens");
                    let field = |pointer: &str| {
                        ask::count(tokens.and_then(|tokens| tokens.pointer(pointer)))
                    };
                    answer.usage.add(&ask::Usage {
                        input_tokens: field("/input"),
                        output_tokens: field("/output"),
                        cache_read_tokens: field("/cache/read"),
                        cache_write_tokens: field("/cache/write"),
                        reasoning_tokens: field("/reasoning"),
                        cost_usd: ask::cost(event.pointer("/part/cost")),
                    });
                }
                Some("error") => {
                    let error = event.get("error").unwrap_or(&event);
                    let message = error
                        .pointer("/data/message")
                        .or_else(|| error.get("message"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| error.to_string());
                    return Err(format!("OpenCode reported an error: {message}"));
                }
                _ => {}
            }
        }
        if !step.is_empty() {
            last = Some(step.join("\n\n"));
        }
        answer.text = last.unwrap_or_default();
        Ok(answer)
    }

    /// An ephemeral run's session, or its fork of the session continued, is deleted whatever came
    /// of the run: the session its first event names, when the store does not say it was there
    /// before the run. The session the caller asked to continue is never the one deleted. A run
    /// stopped before its first event names none: a session the store says it made then is not
    /// deleted on a guess, but named for the caller to remove.
    fn after_ask(
        &self,
        command: &AskCommand,
        opts: &AskOpts,
        roots: &StoreRoots,
        stdout: &str,
        started: std::time::SystemTime,
    ) -> Option<String> {
        if !opts.ephemeral {
            return None;
        }
        // Milliseconds, as OpenCode records a session's making; rounded down, so a session made
        // in the run's first millisecond counts as the run's.
        let since = started
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_millis()).ok())?;
        let Some(made) = fork_of(stdout) else {
            let cwd = opts.cwd.clone().or_else(|| std::env::current_dir().ok())?;
            let mut directories = vec![cwd.to_string_lossy().into_owned()];
            if let Ok(real) = cwd.canonicalize() {
                directories.push(real.to_string_lossy().into_owned());
            }
            let made = crate::reader::opencode::made_since(
                roots,
                since,
                &directories,
                opts.session.as_deref(),
            )?;
            return match made.as_slice() {
                [] => None,
                [one] => Some(delete_command(&command.program, one)),
                _ => Some(format!("{} session list --standalone", command.program)),
            };
        };
        if opts.session.as_deref() == Some(made.as_str())
            || crate::reader::opencode::created_at(roots, &made).is_some_and(|made| made < since)
        {
            return None;
        }
        delete_session(&command.program, opts.cwd.as_deref(), roots, &made)
    }

    /// `opencode models`: the models of the providers OpenCode has credentials or a configuration
    /// for, one `provider/model` per line.
    fn models(&self) -> Listing {
        Listing::Command {
            args: vec!["models".into(), "--standalone".into()],
            offline_args: Vec::new(),
            offline_env: vec![("OPENCODE_DISABLE_MODELS_FETCH".into(), "1".into())],
            note: Some(
                "the models of the providers OpenCode has credentials or a configuration for"
                    .into(),
            ),
        }
    }

    fn parse_models(&self, stdout: &str) -> Result<Vec<ModelInfo>, String> {
        Ok(stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.contains(char::is_whitespace))
            .filter_map(|line| {
                let (provider, id) = line.split_once('/')?;
                (!provider.is_empty() && !id.is_empty())
                    .then(|| ModelInfo::of_provider(provider, id))
            })
            .collect())
    }
}

impl Destination for OpenCode {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::opencode::Opencode
    }

    /// OpenCode speaks whatever its configured provider speaks.
    fn protocol(&self) -> Option<Protocol> {
        None
    }

    /// OpenCode keeps a signature, an encrypted payload and the Chat envelope around them.
    fn payload_has_place(&self, opaque: &Opaque) -> bool {
        opaque.signature.is_some() || opaque.encrypted.is_some()
    }

    /// The receiving provider must understand the envelope OpenCode keeps. Native OpenAI
    /// ciphertext is never relabelled as OpenRouter ciphertext merely because both speak Responses.
    fn provider_reads_envelope(&self, opaque: &Opaque, provider: Option<&str>) -> bool {
        let Some(chat) = &opaque.chat else {
            return true;
        };
        if provider == Some("openrouter")
            && chat.details.iter().any(|d| {
                d.get("format").and_then(serde_json::Value::as_str)
                    == Some("openai-native-responses-v1")
            })
        {
            return false;
        }
        provider.is_some() && provider == chat.provider.as_deref()
            || crate::policy::scalar_chat_payload(opaque)
                && matches!(provider, Some("anthropic" | "openrouter"))
    }

    /// One database, no reserved file: a session id `ses_…`, an agent name, metadata as an object.
    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        if opts.dest_path.is_some() {
            anyhow::bail!("--dest-path is supported only for file-based destinations");
        }
        if let Some(id) = opts.dest_id.as_deref() {
            crate::writer::opencode::validate_session_id(id)?;
        }
        if let Some(agent) = opts.dest_agent.as_deref() {
            crate::writer::opencode::validate_agent(agent)?;
        }
        if let Some(metadata) = &opts.metadata {
            anyhow::ensure!(
                metadata.is_object(),
                "session metadata must be a JSON object"
            );
        }
        // Only a database named explicitly is looked in: without one, OpenCode imports into the
        // store its own configuration names, which mukade cannot tell.
        super::refuse_held_id(opts, "OpenCode already has a session", |id| {
            Ok(
                crate::reader::opencode::selected_session_file(&opts.roots, id)?
                    .map(|db| db.display().to_string()),
            )
        })
    }

    fn validate_write_store(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        if (opts.dest_id.is_some() && !opts.subagents.assigned_id) || opts.metadata.is_some() {
            anyhow::ensure!(
                opts.roots
                    .opencode_db
                    .as_deref()
                    .is_some_and(|db| !self.store_is_in_memory(db)),
                "OpenCode requires a persistent destination database (OPENCODE_DB or --dest-root) with --dest-id or --metadata-file"
            );
        }
        Ok(())
    }

    fn allows_implicit_write_store(&self) -> bool {
        true
    }

    /// `info.parentID`, with the parent imported first.
    fn links_children(&self) -> bool {
        true
    }

    /// OpenCode ids are prefixed `ses_`.
    fn claims_id(&self, id: &str) -> bool {
        id.starts_with("ses_")
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        Some(&Document)
    }

    /// OpenCode's `model` is `<provider>/<model>`.
    ///
    /// A self-contained installation keeps its configuration beside its store: a database in an
    /// XDG data layout (`<root>/share/opencode/opencode.db`, a portable JanuraCode's) is
    /// configured by `<root>/config/opencode/opencode.json`. When such a file exists it alone
    /// answers, even without a model: another installation's model is not this one's. Otherwise
    /// OpenCode's process configuration applies (`OPENCODE_CONFIG`, then `XDG_CONFIG_HOME`).
    fn configured_model(&self, roots: &StoreRoots) -> Option<(String, Option<String>)> {
        let own = roots
            .opencode_db
            .as_deref()
            .and_then(opencode_config_beside)
            .filter(|path| path.is_file());
        opencode_model(&own.or_else(opencode_process_config)?)
    }

    fn project_id(
        &self,
        exe: &str,
        cwd: &str,
        roots: &StoreRoots,
        cache: Option<&Path>,
    ) -> anyhow::Result<Option<String>> {
        let _span = crate::timing::span("probe opencode project");
        Ok(crate::reader::opencode::project_id_for(
            exe, cwd, roots, cache,
        ))
    }

    /// The configuration's `shell`, then `$SHELL`, then PowerShell on Windows (OpenCode tries
    /// `pwsh` and `powershell` before Git Bash and `cmd`).
    fn default_shell(&self, roots: &StoreRoots, cwd: Option<&Path>) -> Option<Shell> {
        let var = |name: &str| std::env::var(name).ok();
        let home = crate::catalog::Vars::from_env().home;
        let host = Host {
            var: &var,
            home: home.as_deref(),
            windows: cfg!(windows),
        };
        opencode_shell(roots, cwd, &host)
    }

    fn offered(&self) -> ToolSet {
        ToolSet {
            names: &[
                "edit",
                "glob",
                "grep",
                "question",
                "read",
                "shell",
                "skill",
                "subagent",
                "webfetch",
                "websearch",
                "write",
                "execute",
            ],
        }
    }

    fn translate(
        &self,
        canonical: &CanonicalTool,
        _source_name: &str,
        input: &Value,
        dest_shell: Option<Shell>,
    ) -> Translation {
        match canonical {
            CanonicalTool::Bash | CanonicalTool::PowerShell => shell(canonical, input, dest_shell),
            CanonicalTool::Read => tools::read_by_path(input),
            CanonicalTool::Write => tools::write_by_path(input),
            CanonicalTool::Edit | CanonicalTool::MultiEdit => edit(canonical, input),
            CanonicalTool::Grep => grep(input),
            CanonicalTool::Glob => match tools::glob_input(input) {
                Ok(input) => Translation::Call {
                    name: "glob",
                    input,
                },
                Err(text) => text,
            },
            CanonicalTool::Ls => Translation::Text {
                why: "no ls tool offered",
            },
            CanonicalTool::WebFetch => web_fetch(input),
            CanonicalTool::WebSearch => match tools::query_of(input) {
                Ok(query) => Translation::Call {
                    name: "websearch",
                    input: tools::obj([("query", query)]),
                },
                Err(text) => text,
            },
            _ => tools::OTHER_CAPABILITY,
        }
    }

    fn accepted_keys(&self, canonical: &CanonicalTool) -> &'static [&'static str] {
        match canonical {
            CanonicalTool::Bash | CanonicalTool::PowerShell => tools::SHELL_KEYS_WITH_WORKDIR,
            CanonicalTool::Grep => &[
                "pattern",
                "path",
                "glob",
                "include",
                "-i",
                "ignoreCase",
                "caseSensitive",
                "literal",
                "head_limit",
                "limit",
                "output_mode",
            ],
            CanonicalTool::Glob => &["pattern", "path", "hidden", "limit"],
            _ => tools::common_keys(canonical),
        }
    }

    fn image_in_result(&self, image: &Image) -> Value {
        crate::writer::opencode::image_block(image)
    }

    fn image_in_user_turn(&self, image: &Image) -> Value {
        crate::writer::opencode::image_attachment(image)
    }
}

/// OpenCode's `run` has no switch for tools: its inline configuration denies every permission, so
/// the summarizing run cannot edit a file or run a command (live record, "Ephemeral runs").
/// The agent a run that may use no tool is given ([`deny_all`]).
const NO_TOOLS_AGENT: &str = "mukade-no-tools";

/// The inline configuration (`OPENCODE_CONFIG_CONTENT`) of a run that may use no tool: every
/// permission denied, and an agent of mukade's own with every permission denied, for the run to
/// use. OpenCode reads an agent's rules after the global ones, and the last rule that matches
/// wins: a rule of the caller's own agent (`"build": {"permission": {"bash": "allow"}}`) would
/// allow a tool back if the run used that agent. An inline configuration the caller set already
/// is kept, with the two added, and without an agent of mukade's name under `agents`: OpenCode
/// reads that key as `agent` too, and where a document has both, its entry wins (seen live).
fn deny_all(caller: Option<&str>) -> Result<String, String> {
    let deny = || serde_json::json!({"*": "deny"});
    let mut config = match caller.map(str::trim).filter(|text| !text.is_empty()) {
        None => serde_json::Map::new(),
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(config)) => config,
            _ => {
                return Err(
                    "OPENCODE_CONFIG_CONTENT is set, and it is not a JSON object mukade can add \
                     its rule that denies every tool to"
                        .into(),
                );
            }
        },
    };
    config.insert("permission".into(), deny());
    if let Some(Value::Object(agents)) = config.get_mut("agents") {
        agents.remove(NO_TOOLS_AGENT);
    }
    let agents = config
        .entry("agent")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if !agents.is_object() {
        *agents = Value::Object(serde_json::Map::new());
    }
    agents.as_object_mut().expect("an object").insert(
        NO_TOOLS_AGENT.into(),
        serde_json::json!({"mode": "primary", "permission": deny()}),
    );
    Ok(Value::Object(config).to_string())
}

/// The variable that holds OpenCode's inline configuration.
const INLINE_CONFIG: &str = "OPENCODE_CONFIG_CONTENT";

/// The inline configuration of a run with a system prompt: the caller's own, with `file` added to
/// its `instructions`, the files whose text OpenCode adds to its system prompt.
fn with_instructions(caller: Option<&str>, file: &Path) -> Result<String, String> {
    let mut config = match caller.map(str::trim).filter(|text| !text.is_empty()) {
        None => serde_json::Map::new(),
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(config)) => config,
            _ => {
                return Err(
                    "OPENCODE_CONFIG_CONTENT is set, and it is not a JSON object mukade can add \
                     the run's system prompt to"
                        .into(),
                );
            }
        },
    };
    let instructions = config
        .entry("instructions")
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(instructions) = instructions else {
        return Err(
            "OPENCODE_CONFIG_CONTENT is set, and its instructions are not a list mukade can add \
             the run's system prompt to"
                .into(),
        );
    };
    instructions.push(Value::from(file.display().to_string()));
    Ok(Value::Object(config).to_string())
}

/// The environment of a run that may use no tool: [`deny_all`] in `OPENCODE_CONFIG_CONTENT`,
/// checked ([`check_no_tools_config`]), and every MCP server of the configuration turned off in it
/// ([`mcp_off`]), checked again: a server the run would start is the caller's own code, run and
/// connected to even when its tools are denied (seen live).
fn no_tools_env(
    opts: &AskOpts,
    roots: &StoreRoots,
    inline: Option<String>,
) -> Result<Vec<(String, String)>, AskError> {
    let caller = inline.or_else(|| std::env::var(INLINE_CONFIG).ok());
    let content = deny_all(caller.as_deref()).map_err(AskError::invalid)?;
    let env = vec![("OPENCODE_CONFIG_CONTENT".to_string(), content.clone())];
    let servers = check_no_tools_config(opts, roots, &env)?;
    if servers.is_empty() {
        return Ok(env);
    }
    let env = vec![(
        "OPENCODE_CONFIG_CONTENT".to_string(),
        mcp_off(&content, &servers),
    )];
    let left = check_no_tools_config(opts, roots, &env)?;
    if !left.is_empty() {
        return Err(AskError::unsupported(format!(
            "--no-tools is refused for OpenCode (opencode): its configuration starts MCP servers \
             ({}) that mukade could not turn off for the run; remove them",
            left.join(", ")
        )));
    }
    Ok(env)
}

/// `content`, an inline configuration [`deny_all`] wrote, with each MCP server of `servers`
/// replaced by one that is turned off: OpenCode starts none of them, of any type (seen live, with
/// a local and a remote server). An entry it takes must be whole: it drops a document with a
/// server of a `disabled` alone.
fn mcp_off(content: &str, servers: &[String]) -> String {
    let mut config: Value = serde_json::from_str(content).expect("deny_all writes an object");
    let config = config.as_object_mut().expect("deny_all writes an object");
    let mcp = config
        .entry("mcp")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if !mcp.is_object() {
        *mcp = Value::Object(serde_json::Map::new());
    }
    let mcp = mcp.as_object_mut().expect("an object");
    for server in servers {
        mcp.insert(
            server.clone(),
            serde_json::json!({"type": "local", "command": ["true"], "enabled": false}),
        );
    }
    Value::Object(config.clone()).to_string()
}

/// How long OpenCode may take to list its configuration.
const CONFIG_LIST_TIMEOUT: Duration = Duration::from_secs(60);

/// What the permission that denies every tool does not filter, read before the run as the run
/// would see it (`opencode debug config --standalone`: every source of its configuration, in its
/// folder, with its store and the run's inline configuration), and refused. A models catalog of
/// the caller's (`OPENCODE_MODELS_PATH`, `OPENCODE_MODELS_URL`), which `debug config` does not
/// show, and whose mode models (`<model>-fast`) can give each request a body with tools (seen
/// live). A plugin: a file (a `.js` too), a folder or a link in a `plugin/` or `plugins/` folder
/// of a configuration directory, or an entry a configuration's `plugins` adds; it can rewrite
/// each request to the model and add tools to it (seen live, with a `session.hook('http.request')`).
/// Of a provider the run may use ([`providers_in_use`]), its models and variants: an option
/// OpenCode sends in the request body as it is, where a tool can be (seen live): the `body` and
/// the `extraBody` of a provider, a model or a variant, where a model's or a variant's options
/// other than OpenCode's own settings are its body; and a setting that is not one of
/// [`KEPT_SETTINGS`] nor [`kept_for_its_value`]: a provider's package can send it in the request
/// (OpenRouter's web plugin and any setting it does not know, Alibaba's search; seen live). And
/// an agent of mukade's name that is not the one the run gives. What mukade cannot read is
/// refused too. What it returns are the MCP servers the run would start, for [`mcp_off`].
fn check_no_tools_config(
    opts: &AskOpts,
    roots: &StoreRoots,
    env: &[(String, String)],
) -> Result<Vec<String>, AskError> {
    let refused = |why: String| {
        AskError::unsupported(format!(
            "--no-tools is refused for OpenCode (opencode): {why}"
        ))
    };
    for name in ["OPENCODE_MODELS_PATH", "OPENCODE_MODELS_URL"] {
        if std::env::var_os(name).is_some() {
            return Err(refused(format!(
                "{name} is set: a model of that catalog can give each request to the model a \
                 body of its own, which can carry tools, and mukade cannot read it; unset it"
            )));
        }
    }
    let args = ["debug", "config", "--standalone"].map(String::from);
    let what = "list OpenCode's configuration";
    let listed = ask::preflight_env(
        HarnessId::OpenCode,
        opts,
        roots,
        &args,
        env,
        CONFIG_LIST_TIMEOUT,
        what,
    )
    .map_err(|error| match error.kind {
        ask::ErrorKind::Failed => older_than_listing(opts).unwrap_or(error),
        _ => error,
    })?;
    let unread = |why: String| {
        AskError::new(
            ask::ErrorKind::Answer,
            format!("--no-tools could not {what} (opencode debug config --standalone): {why}"),
        )
    };
    let sources: Value =
        serde_json::from_slice(&listed).map_err(|error| unread(format!("not JSON: {error}")))?;
    // OpenCode reads a folder it lists by a relative path from its own folder, the run's.
    let cwd = opts.cwd.clone().unwrap_or_default();
    let model = opts.model.as_ref().map(|model| match &opts.provider {
        Some(provider) => format!("{provider}/{model}"),
        None => model.clone(),
    });
    let found = config_without_tools(&sources, &cwd, model.as_deref()).map_err(unread)?;
    if !found.plugins.is_empty() {
        return Err(refused(format!(
            "its configuration loads plugins ({}): a plugin can add tools to each request to the \
             model, whatever the permission of the run says; remove them",
            found.plugins.join(", ")
        )));
    }
    if !found.bodies.is_empty() {
        return Err(refused(format!(
            "its configuration gives a request body to {}, which OpenCode adds to each request to \
             the model as it is, whatever the permission of the run says, and which can carry \
             tools; remove it",
            found.bodies.join(", ")
        )));
    }
    if !found.settings.is_empty() {
        return Err(refused(format!(
            "its configuration gives settings mukade does not know to be harmless ({}): a \
             provider's package can send them in each request to the model (OpenRouter's web \
             plugin, Alibaba's search), whatever the permission of the run says; remove them",
            found.settings.join(", ")
        )));
    }
    if !found.agents.is_empty() {
        return Err(refused(format!(
            "its configuration defines mukade's own agent {NO_TOOLS_AGENT} ({}), and the run's \
             agent would not be the one that denies every tool; remove it",
            found.agents.join(", ")
        )));
    }
    if !found.agent_given {
        return Err(unread(format!(
            "it does not show the agent {NO_TOOLS_AGENT} of the run's inline configuration"
        )));
    }
    Ok(found.mcp_on.into_iter().collect())
}

/// `debug config --standalone`, which lists every source of the configuration, is OpenCode 2's
/// (`@opencode/cli`): OpenCode 1 (`opencode-ai`) exits with its help. Read when the listing
/// failed: the error then says which OpenCode `--no-tools` needs.
fn older_than_listing(opts: &AskOpts) -> Option<AskError> {
    let version = crate::exe::version_of(&ask::program(HarnessId::OpenCode, opts))?;
    let major: u64 = version
        .trim_start_matches('v')
        .split('.')
        .next()?
        .parse()
        .ok()?;
    (major < 2).then(|| {
        AskError::unsupported(format!(
            "--no-tools is refused for OpenCode {version} (opencode): it needs OpenCode 2 or \
             later (the npm package @opencode/cli), whose `debug config --standalone` lists the \
             configuration mukade checks"
        ))
    })
}

/// What [`config_without_tools`] found that the permission of the run does not filter.
#[derive(Debug, Default)]
struct Unfiltered {
    /// The plugins OpenCode loads.
    plugins: Vec<String>,
    /// Where a provider, a model or a variant is given a request body.
    bodies: Vec<String>,
    /// The settings that are not one of [`KEPT_SETTINGS`], with what has them.
    settings: Vec<String>,
    /// The documents that define mukade's agent otherwise than the run gives it.
    agents: Vec<String>,
    /// Whether the run's inline configuration gives mukade's agent as [`deny_all`] writes it.
    agent_given: bool,
    /// The MCP servers a configuration defines that the inline configuration does not turn off.
    mcp_on: BTreeSet<String>,
}

/// The plugins, the request bodies, the settings and the agents of mukade's name of the sources
/// `opencode debug config` lists: a `directory`'s plugin files (a relative path is read from
/// `cwd`, the run's folder), a `document`'s `plugins` entries that add one, where a `document`
/// gives a provider the run may use ([`providers_in_use`], with `model` the run's
/// `provider/model`) or one of its models or variants a request body or a setting OpenCode's own
/// or a reviewed one is not, and where it defines mukade's agent: only the inline configuration
/// (no `path`) may, as [`deny_all`] writes it. A source of another type, or a shape mukade cannot
/// read, is an error.
fn config_without_tools(
    sources: &Value,
    cwd: &Path,
    model: Option<&str>,
) -> Result<Unfiltered, String> {
    let Some(sources) = sources.as_array() else {
        return Err("not a list".into());
    };
    let used = providers_in_use(sources, model)?;
    let deny = serde_json::json!([{"action": "*", "resource": "*", "effect": "deny"}]);
    let given = serde_json::json!({"mode": "primary", "permissions": deny});
    let mut found = Unfiltered::default();
    for source in sources {
        let kind = source.get("type").and_then(Value::as_str);
        let path = source.get("path").and_then(Value::as_str);
        match (kind, path) {
            (Some("directory"), Some(path)) => {
                found.plugins.extend(plugin_files(&cwd.join(path))?);
            }
            (Some("document"), _) => {
                let at = path.unwrap_or("OPENCODE_CONFIG_CONTENT");
                let info = source.get("info").unwrap_or(&Value::Null);
                for entry in list(info, "plugins")? {
                    // A string that starts with '-' takes a plugin away; any other entry adds one.
                    match entry.as_str() {
                        Some(name) if name.starts_with('-') => {}
                        Some(name) => found.plugins.push(format!("{name} in {at}")),
                        None => found.plugins.push(format!("{entry} in {at}")),
                    }
                }
                for (provider, entry) in map(info, "providers")? {
                    if used.as_ref().is_some_and(|used| !used.contains(provider)) {
                        continue;
                    }
                    let named = format!("the provider {provider} in {at}");
                    found
                        .bodies
                        .extend(request_body(entry, &named, "options.body"));
                    found.settings.extend(unkept_settings(entry, &named)?);
                    for (model, entry) in map(entry, "models")? {
                        let named = format!("the model {provider}/{model} in {at}");
                        found
                            .bodies
                            .extend(request_body(entry, &named, OWN_OPTIONS));
                        found.settings.extend(unkept_settings(entry, &named)?);
                        for variant in list(entry, "variants")? {
                            let id = variant.get("id").and_then(Value::as_str).unwrap_or("?");
                            let named = format!("the variant {provider}/{model}#{id} in {at}");
                            found
                                .bodies
                                .extend(request_body(variant, &named, OWN_OPTIONS));
                            found.settings.extend(unkept_settings(variant, &named)?);
                        }
                    }
                }
                // OpenCode shows `mcp` as `mcp.servers`, a server turned off as `disabled`; the
                // entry of a later source replaces an earlier one whole.
                let mcp = info.get("mcp").unwrap_or(&Value::Null);
                for (server, entry) in map(mcp, "servers")? {
                    if entry.get("disabled") == Some(&Value::Bool(true)) {
                        found.mcp_on.remove(server);
                    } else {
                        found.mcp_on.insert(server.clone());
                    }
                }
                // OpenCode shows `agent` as `agents`; both are read, should one be shown.
                for key in ["agents", "agent"] {
                    let Some((_, agent)) = map(info, key)?
                        .into_iter()
                        .find(|(name, _)| *name == NO_TOOLS_AGENT)
                    else {
                        continue;
                    };
                    if path.is_none() && key == "agents" && *agent == given {
                        found.agent_given = true;
                    } else {
                        found.agents.push(at.to_string());
                    }
                }
            }
            _ => return Err(format!("a source mukade does not know: {source}")),
        }
    }
    Ok(found)
}

/// The providers a run may send a request to, whose settings are read: the provider of the run's
/// model (`model`, `provider/model`), of every document's `model` and of every agent's `model` (a
/// title is asked of `small_model`, which OpenCode shows as the agent `title`'s model; seen live),
/// and `opencode`, whose model OpenCode may ask for a title. None, every provider, when the run
/// names no model and no document does (OpenCode picks one), or when mukade cannot tell the
/// provider of one.
fn providers_in_use(
    sources: &[Value],
    model: Option<&str>,
) -> Result<Option<BTreeSet<String>>, String> {
    let mut used = BTreeSet::from(["opencode".to_string()]);
    let mut named = false;
    if let Some(model) = model {
        let Some((provider, _)) = model.split_once('/') else {
            return Ok(None);
        };
        used.insert(provider.to_string());
        named = true;
    }
    for source in sources {
        let info = source.get("info").unwrap_or(&Value::Null);
        let mut models = vec![(true, info.get("model"))];
        for key in ["agents", "agent"] {
            models.extend(
                map(info, key)?
                    .into_iter()
                    .map(|(_, agent)| (false, agent.get("model"))),
            );
        }
        for (run, model) in models {
            let Some(model) = model.filter(|model| !model.is_null()) else {
                continue;
            };
            let Some(provider) = model.get("providerID").and_then(Value::as_str) else {
                return Ok(None);
            };
            used.insert(provider.to_string());
            named |= run;
        }
    }
    Ok(named.then_some(used))
}

/// The entries of the list `key` of `value`, none when it is not there.
fn list<'a>(value: &'a Value, key: &str) -> Result<&'a [Value], String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(entries)) => Ok(entries),
        Some(other) => Err(format!("{key} is not a list: {other}")),
    }
}

/// The entries of the object `key` of `value`, none when it is not there.
fn map<'a>(value: &'a Value, key: &str) -> Result<Vec<(&'a String, &'a Value)>, String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(entries)) => Ok(entries.iter().collect()),
        Some(other) => Err(format!("{key} is not an object: {other}")),
    }
}

/// What a model's or a variant's `body` is, in the words of the configuration a person writes.
const OWN_OPTIONS: &str = "options other than OpenCode's own settings";

/// Where `entry` (a provider, a model or a variant, as `debug config` shows it) gives the request
/// a body: its `body` (`body_is` says what it was in the configuration), and the `body` and the
/// `extraBody` of its settings. An empty object adds nothing.
fn request_body(entry: &Value, named: &str, body_is: &str) -> Vec<String> {
    let adds = |body: Option<&Value>| {
        body.is_some_and(|body| {
            !body.is_null() && body.as_object().is_none_or(|body| !body.is_empty())
        })
    };
    let settings = entry.get("settings");
    [
        (body_is, entry.get("body")),
        ("options.body", settings.and_then(|s| s.get("body"))),
        (
            "options.extraBody",
            settings.and_then(|s| s.get("extraBody")),
        ),
    ]
    .into_iter()
    .filter(|(_, body)| adds(*body))
    .map(|(key, _)| format!("{named} ({key})"))
    .collect()
}

/// The settings of a provider, a model or a variant mukade knows to send nothing a model could
/// use as a tool: OpenCode's own (what an `@ai-sdk/openai-compatible` model keeps out of its
/// body), the effort and the thinking of the packages, and where and as whom to connect. Any
/// other is refused under `--no-tools`: OpenCode gives a package the settings whole, and a
/// package can send one in the request (OpenRouter's `plugins`, `web_search_options` and every
/// setting it does not know; Alibaba's `enableSearch`; Anthropic's `container`).
const KEPT_SETTINGS: &[&str] = &[
    // OpenCode's own (`body` and `extraBody` are request bodies, read apart).
    "apiKey",
    "baseURL",
    "headers",
    "timeout",
    "chunkTimeout",
    "headerTimeout",
    "disabled",
    "reasoningEffort",
    "textVerbosity",
    "user",
    "strictJsonSchema",
    // Effort and thinking.
    "reasoningSummary",
    "reasoning",
    "thinking",
    "effort",
    "thinkingConfig",
    "thinkingLevel",
    "thinkingBudget",
    "enableThinking",
    // Where and as whom to connect.
    "setCacheKey",
    "organization",
    "project",
    "location",
    "region",
    "profile",
    "accessKeyId",
    "secretAccessKey",
    "sessionToken",
    "resourceName",
    "apiVersion",
    "enterpriseUrl",
];

/// Whether a setting that is not one of [`KEPT_SETTINGS`] is kept for its value: a value of the
/// one shape it has, which holds no tool whatever a package does with it. OpenAI's `include`,
/// `store` and `serviceTier` (what a response holds, whether it is stored, its tier), and
/// OpenCode's own settings of a provider: how it connects (`transport`, `encoding`, `tls`), how
/// it compacts (`compaction`) and keeps its cache (`cache`).
fn kept_for_its_value(key: &str, value: &Value) -> bool {
    let strings = |value: &Value, keys: &[&str]| {
        value.as_object().is_some_and(|fields| {
            fields
                .iter()
                .all(|(key, value)| keys.contains(&key.as_str()) && value.is_string())
        })
    };
    match key {
        "include" => value
            .as_array()
            .is_some_and(|entries| entries.iter().all(Value::is_string)),
        "store" => value.is_boolean(),
        "serviceTier" | "transport" | "encoding" => value.is_string(),
        "compaction" => strings(value, &["type"]),
        "tls" => strings(value, &["cert", "key", "passphrase"]),
        "cache" => value.as_object().is_some_and(|fields| {
            fields.iter().all(|(key, value)| match key.as_str() {
                "ttl" => value.is_string() || value.is_number(),
                "warming" => value.is_boolean() || strings(value, &["interval", "duration"]),
                _ => false,
            })
        }),
        _ => false,
    }
}

/// The settings of `entry` (a provider, a model or a variant, as `debug config` shows it) that are
/// not one of [`KEPT_SETTINGS`] nor [`kept_for_its_value`], each with what has it (`named`).
/// `body` and `extraBody` are [`request_body`]'s.
fn unkept_settings(entry: &Value, named: &str) -> Result<Vec<String>, String> {
    Ok(map(entry, "settings")?
        .into_iter()
        .filter(|(key, value)| {
            !matches!(key.as_str(), "body" | "extraBody")
                && !KEPT_SETTINGS.contains(&key.as_str())
                && !kept_for_its_value(key, value)
        })
        .map(|(key, _)| format!("{named} (options.{key})"))
        .collect())
}

/// The plugins OpenCode loads from the configuration directory `dir`: every file whose name ends
/// in `.js` or `.ts` (a file named `.js` too), and every folder and link, of its `plugin/` and
/// `plugins/` folders. A folder mukade cannot read is an error.
fn plugin_files(dir: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for folder in ["plugin", "plugins"].map(|name| dir.join(name)) {
        if !folder.is_dir() {
            continue;
        }
        let entries = std::fs::read_dir(&folder)
            .map_err(|error| format!("{} could not be read ({error})", folder.display()))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("{} could not be read ({error})", folder.display()))?;
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|error| format!("{} could not be read ({error})", path.display()))?;
            // OpenCode reads the name's end, as a dotfile `.js` has it, not its extension.
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let script = name.ends_with(".js") || name.ends_with(".ts");
            if kind.is_dir() || kind.is_symlink() || script {
                found.push(path.display().to_string());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Whether an argument of `opencode run` picks a session of the store for the run to continue.
fn picks_session(arg: &str) -> bool {
    matches!(arg, "-c" | "--continue" | "-s" | "--session")
        || arg.starts_with("--session=")
        || arg.starts_with("-s=")
        || arg.starts_with("--continue=")
}

/// How long deleting OpenCode's fork may take.
const DELETE_TIMEOUT: Duration = Duration::from_secs(30);

/// The session OpenCode forked for a run: the `sessionID` of the first event it printed, there as
/// soon as the fork exists, before any text.
pub(crate) fn fork_of(stdout: &str) -> Option<String> {
    // An error OpenCode prints before any session exists names the session "".
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .find_map(|event| ask::text_of(&event, "/sessionID").map(str::to_owned))
}

/// Delete the session OpenCode forked for the summary: `None` once it is gone, else the command
/// that removes it.
fn delete_fork(command: &SummaryCommand, roots: &StoreRoots, fork: &str) -> Option<String> {
    delete_session(&command.program, command.cwd.as_deref(), roots, fork)
}

/// Delete one session of the store `roots` names, with `program`: `None` once it is gone, else the
/// command that removes it.
fn delete_session(
    program: &str,
    cwd: Option<&Path>,
    roots: &StoreRoots,
    session: &str,
) -> Option<String> {
    let args = ["session", "delete", session, "--standalone"];
    let mut process = std::process::Command::new(crate::exe::spawnable(program));
    process.args(args);
    if let Some(cwd) = cwd {
        process.current_dir(cwd);
    }
    roots.apply_to(HarnessId::OpenCode, &mut process);
    let deleted = crate::exe::run_within(&mut process, DELETE_TIMEOUT)
        .ok()
        .and_then(|finished| finished.status)
        .is_some_and(|status| status.success());
    (!deleted).then(|| delete_command(program, session))
}

/// The command that deletes one session of OpenCode's store.
fn delete_command(program: &str, session: &str) -> String {
    format!("{program} session delete {session} --standalone")
}

/// The configuration an OpenCode database in an XDG data layout has beside it:
/// `<root>/share/opencode/opencode.db` → `<root>/config/opencode/opencode.json`.
fn opencode_config_beside(database: &Path) -> Option<PathBuf> {
    let opencode = database.parent()?;
    let share = opencode.parent()?;
    let named = |path: &Path, name: &str| path.file_name().is_some_and(|n| n == name);
    (named(opencode, "opencode") && named(share, "share"))
        .then(|| share.parent())
        .flatten()
        .map(|root| root.join("config").join("opencode").join("opencode.json"))
}

/// The configuration this process's OpenCode reads.
fn opencode_process_config() -> Option<PathBuf> {
    std::env::var_os("OPENCODE_CONFIG")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(|dir| PathBuf::from(dir).join("opencode").join("opencode.json"))
        })
}

/// OpenCode's config names its model as `<provider>/<model>`.
fn opencode_model(config: &Path) -> Option<(String, Option<String>)> {
    let document: Value = serde_json::from_str(&std::fs::read_to_string(config).ok()?).ok()?;
    let (provider, model) = document.get("model")?.as_str()?.split_once('/')?;
    Some((provider.to_string(), Some(model.to_string())))
}

/// What OpenCode's shell lookup reads besides its files: a process variable by name, the home
/// folder and the platform. Tests state them instead of reading the machine.
struct Host<'a> {
    var: &'a dyn Fn(&str) -> Option<String>,
    home: Option<&'a Path>,
    windows: bool,
}

impl Host<'_> {
    /// A variable, unset when empty.
    fn var(&self, name: &str) -> Option<String> {
        (self.var)(name).filter(|value| !value.is_empty())
    }
}

/// The shell OpenCode runs in `cwd`: the configuration's `shell`, then `$SHELL`, then PowerShell
/// on Windows. A shell of no known dialect (`fish`, `nu`, `cmd`, another) answers nothing there,
/// and the next source is asked.
fn opencode_shell(roots: &StoreRoots, cwd: Option<&Path>, host: &Host) -> Option<Shell> {
    configured_shell(roots, cwd, host)
        .and_then(|name| tools::shell_named(&name))
        .or_else(|| host.var("SHELL").and_then(|name| tools::shell_named(&name)))
        .or_else(|| host.windows.then_some(Shell::PowerShell))
}

/// The `shell` the first source that sets one names, nearest first: `OPENCODE_CONFIG_CONTENT`;
/// the project files from `cwd` (an existing absolute folder) up to its git worktree;
/// `OPENCODE_CONFIG`; the global file.
fn configured_shell(roots: &StoreRoots, cwd: Option<&Path>, host: &Host) -> Option<String> {
    if let Some(shell) = host
        .var("OPENCODE_CONFIG_CONTENT")
        .and_then(|text| shell_in_jsonc(&text))
    {
        return Some(shell);
    }
    let project = super::project_dir(cwd)
        .into_iter()
        .flat_map(project_config_files);
    let named = host.var("OPENCODE_CONFIG").map(PathBuf::from);
    let global = global_config_files(roots, host);
    project
        .chain(named)
        .chain(global)
        .find_map(|file| shell_in_jsonc(&std::fs::read_to_string(file).ok()?))
}

/// The project files OpenCode reads, nearest folder first, from `cwd` up to the folder that holds
/// `.git` (its worktree), or the root.
fn project_config_files(cwd: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for folder in cwd.ancestors() {
        for name in [".opencode/opencode.jsonc", ".opencode/opencode.json"] {
            files.push(folder.join(name));
        }
        for name in ["opencode.jsonc", "opencode.json"] {
            files.push(folder.join(name));
        }
        if folder.join(".git").exists() {
            break;
        }
    }
    files
}

/// OpenCode's global file: the configuration beside a self-contained database when there is one,
/// else the catalog's configuration folder (`$XDG_CONFIG_HOME/opencode/`, else
/// `~/.config/opencode/`); `.jsonc` before `.json`.
fn global_config_files(roots: &StoreRoots, host: &Host) -> Vec<PathBuf> {
    let in_folder =
        |folder: &Path| vec![folder.join("opencode.jsonc"), folder.join("opencode.json")];
    let beside = roots
        .opencode_db
        .as_deref()
        .and_then(opencode_config_beside)
        .and_then(|file| file.parent().map(in_folder))
        .filter(|files| files.iter().any(|file| file.is_file()));
    if let Some(files) = beside {
        return files;
    }
    let vars = crate::catalog::Vars {
        home: host.home.map(Path::to_path_buf),
        xdg_config_home: host.var("XDG_CONFIG_HOME").map(PathBuf::from),
        ..Default::default()
    };
    crate::catalog::config_default_with(HarnessId::OpenCode, &vars)
        .map(|folder| in_folder(&folder))
        .unwrap_or_default()
}

/// The non-empty `shell` string of a JSONC document, a byte-order mark before it or not.
fn shell_in_jsonc(text: &str) -> Option<String> {
    let document: Value =
        serde_json::from_str(&strip_jsonc(text.trim_start_matches('\u{feff}'))).ok()?;
    document
        .get("shell")?
        .as_str()
        .filter(|shell| !shell.trim().is_empty())
        .map(str::to_string)
}

/// JSONC as JSON: comments and trailing commas left out; strings kept as they are.
pub(super) fn strip_jsonc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '/' if skip_comment(&mut chars) => {}
            ',' if closes_next(chars.clone()) => {}
            _ => out.push(c),
        }
    }
    out
}

/// After a `/`: the rest of a `//` or `/* */` comment that starts there is skipped.
fn skip_comment(chars: &mut std::iter::Peekable<std::str::Chars>) -> bool {
    match chars.peek() {
        Some('/') => {
            while chars.next_if(|&c| c != '\n').is_some() {}
            true
        }
        Some('*') => {
            chars.next();
            let mut last = '\0';
            for c in chars.by_ref() {
                if last == '*' && c == '/' {
                    break;
                }
                last = c;
            }
            true
        }
        _ => false,
    }
}

/// Whether what follows, past blanks and comments, closes an object or an array: the comma before
/// it is a trailing one.
fn closes_next(mut chars: std::iter::Peekable<std::str::Chars>) -> bool {
    while let Some(c) = chars.next() {
        match c {
            '/' if skip_comment(&mut chars) => {}
            c if c.is_whitespace() => {}
            '}' | ']' => return true,
            _ => return false,
        }
    }
    false
}

/// OpenCode's interchange format: what `opencode session import` takes.
struct Document;

impl InterchangeDocument for Document {
    /// An OpenCode session keeps each call to a tool OpenCode offers under its own name and input.
    fn source_tool_map(
        &self,
        source_harness: HarnessId,
        source: &Session,
    ) -> Vec<(String, String, Value, Value)> {
        if source_harness != HarnessId::OpenCode {
            return Vec::new();
        }
        let offered = crate::tools::offered(HarnessId::OpenCode);
        let mut map = Vec::new();
        for entry in source.conversation() {
            if let Kind::Step { calls, .. } = &entry.kind {
                for call in calls {
                    if offered.contains(&call.source_name) && call.input.is_object() {
                        map.push((
                            call.source_name.clone(),
                            call.source_name.clone(),
                            call.input.clone(),
                            call.input.clone(),
                        ));
                    }
                }
            }
        }
        map
    }

    /// Without a reserved id the document is `ses_preview`.
    fn document(
        &self,
        session: &Session,
        plan: &Plan,
        cwd: &str,
        opts: &WriteOpts,
        clock: &mut Clock,
    ) -> anyhow::Result<(Value, Option<NativeCompaction>)> {
        let id = opts.dest_id.as_deref().unwrap_or("ses_preview");
        crate::writer::opencode::validate_session_id(id)?;
        crate::writer::opencode::document_from_plan_report(session, plan, id, cwd, opts, clock)
    }
}

// ---------------------------------------------------------------------------------------------
// tools toward OpenCode

fn shell(canonical: &CanonicalTool, input: &Value, dest_shell: Option<Shell>) -> Translation {
    if let Some(text) = tools::other_dialect(canonical, dest_shell) {
        return text;
    }
    let Some(command) = tools::command_of(input) else {
        return Translation::Text { why: "no command" };
    };
    let mut pairs: Vec<(&str, Value)> = vec![("command", command)];
    if let Some(workdir) = tools::either(input, &["workdir", "cwd"]) {
        pairs.push(("workdir", workdir));
    }
    if let Some(timeout) = tools::arg(input, "timeout") {
        pairs.push(("timeout", timeout.clone()));
    }
    if tools::in_background(input) {
        pairs.push(("background", Value::Bool(true)));
    }
    Translation::Call {
        name: "shell",
        input: tools::obj_pairs(pairs),
    }
}

fn edit(canonical: &CanonicalTool, input: &Value) -> Translation {
    let (path, old, new, replace_all) = match tools::edit_call(canonical, input) {
        Ok(EditCall::One {
            path,
            old,
            new,
            replace_all,
        }) => (path, old, new, replace_all),
        // OpenCode has no multi-edit, and one result cannot be split.
        Ok(EditCall::Several { .. }) => return tools::NO_MULTI_EDIT,
        Err(text) => return text,
    };
    let mut pairs: Vec<(&str, Value)> =
        vec![("path", path), ("oldString", old), ("newString", new)];
    if replace_all {
        pairs.push(("replaceAll", Value::Bool(true)));
    }
    Translation::Call {
        name: "edit",
        input: tools::obj_pairs(pairs),
    }
}

fn grep(input: &Value) -> Translation {
    let GrepCall {
        mut pairs,
        filter,
        limit,
        ignore_case,
        literal,
        ..
    } = match tools::grep_call(input) {
        Ok(grep) => grep,
        Err(text) => return text,
    };
    if let Some(filter) = filter {
        pairs.push(("include", filter));
    }
    if let Some(limit) = limit {
        pairs.push(("limit", limit));
    }
    if let Some(i) = ignore_case {
        pairs.push(("caseSensitive", Value::Bool(!i)));
    }
    if let Some(literal) = literal {
        pairs.push(("literal", literal));
    }
    Translation::Call {
        name: "grep",
        input: tools::obj_pairs(pairs),
    }
}

fn web_fetch(input: &Value) -> Translation {
    let url = match tools::url_of(input) {
        Ok(url) => url,
        Err(text) => return text,
    };
    let mut pairs: Vec<(&str, Value)> = vec![("url", url)];
    for key in ["format", "timeout"] {
        if let Some(v) = tools::arg(input, key) {
            pairs.push((key, v.clone()));
        }
    }
    Translation::Call {
        name: "webfetch",
        input: tools::obj_pairs(pairs),
    }
}

/// The configuration document a launched OpenCode reads on top of the user's own: the chat
/// plugin's folder and the MCP entry. A document the caller already set in
/// `OPENCODE_CONFIG_CONTENT` is kept, with the two added to it.
#[cfg(feature = "chat")]
fn chat_config(existing: Option<&str>, plugin: &Path, endpoint: &str) -> Result<String, String> {
    let mut document = match existing.filter(|text| !text.trim().is_empty()) {
        None => serde_json::json!({}),
        Some(text) => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
            .ok_or("OPENCODE_CONFIG_CONTENT is set and is not a JSON object; unset it to launch")?,
    };
    let plugin = plugin.to_string_lossy();
    let plugin = plugin.strip_prefix(r"\\?\").unwrap_or(&plugin);
    let plugins = document["plugins"].take();
    let mut plugins = match plugins {
        Value::Null => Vec::new(),
        Value::Array(items) => items,
        _ => return Err("OPENCODE_CONFIG_CONTENT has plugins that are not a list".into()),
    };
    plugins.push(serde_json::json!(plugin));
    document["plugins"] = Value::Array(plugins);
    if !document["mcp"].is_object() && !document["mcp"].is_null() {
        return Err("OPENCODE_CONFIG_CONTENT has an mcp that is not an object".into());
    }
    if !document["mcp"]["servers"].is_object() {
        document["mcp"]["servers"] = serde_json::json!({});
    }
    document["mcp"]["servers"]["mukade"] = serde_json::json!({
        // Direct tools: the introduction tells the model to call chat_send, not to script it.
        "type": "remote", "url": endpoint, "oauth": false, "protocol": "legacy", "codemode": false,
        "headers": {"Authorization": "{env:MUKADE_CHAT_AUTHORIZATION}",
                    "X-Mukade-Service-Id": "{env:MUKADE_CHAT_SERVICE_ID}"},
        "timeout": {"execution": 330000},
    });
    Ok(document.to_string())
}

/// The harness arguments with `--standalone` where OpenCode reads it: after `run` or `mini`, else
/// first (the full-screen interface).
#[cfg(feature = "chat")]
fn standalone_args(args: &[String]) -> Vec<String> {
    if args.iter().any(|a| a == "--standalone") {
        return args.to_vec();
    }
    let at = usize::from(matches!(
        args.first().map(String::as_str),
        Some("run" | "mini")
    ));
    let mut out = args.to_vec();
    out.insert(at, "--standalone".into());
    out
}

#[cfg(test)]
mod tests {
    use super::{Host, opencode_config_beside, opencode_shell, strip_jsonc, with_instructions};
    use crate::roots::StoreRoots;
    use crate::scratch::Scratch;
    use crate::tools::Shell;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    /// The run's system prompt joins the instructions of the caller's inline configuration,
    /// which is kept; one mukade cannot add to is refused.
    #[test]
    fn a_system_prompt_file_joins_the_callers_instructions() {
        let file = Path::new("run").join("system-prompt.md");
        let named = file.display().to_string();
        let alone: serde_json::Value =
            serde_json::from_str(&with_instructions(None, &file).unwrap()).unwrap();
        assert_eq!(alone, serde_json::json!({"instructions": [named]}));
        let caller = r#"{"model": "a/b", "instructions": ["RULES.md"]}"#;
        let joined: serde_json::Value =
            serde_json::from_str(&with_instructions(Some(caller), &file).unwrap()).unwrap();
        assert_eq!(
            joined,
            serde_json::json!({"model": "a/b", "instructions": ["RULES.md", named]})
        );
        assert!(with_instructions(Some("[]"), &file).is_err());
        assert!(with_instructions(Some(r#"{"instructions": "RULES.md"}"#), &file).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_database_alias_shares_its_targets_reservation_directory() {
        let scratch = Scratch::new("opencode-database-reservation");
        let dir = scratch.join("database");
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("opencode.db");
        let alias = scratch.join("alias.db");
        std::os::unix::fs::symlink("database/opencode.db", &alias).unwrap();

        let harness = crate::harnesses::get(crate::model::HarnessId::OpenCode);
        assert_eq!(
            harness.reservation_directory(&alias).unwrap(),
            harness.reservation_directory(&path).unwrap()
        );
    }

    #[test]
    fn only_an_xdg_data_layout_has_a_configuration_beside_it() {
        let root = PathBuf::from("install");
        assert_eq!(
            opencode_config_beside(&root.join("data/share/opencode/opencode.db")),
            Some(root.join("data/config/opencode/opencode.json"))
        );
        assert_eq!(
            opencode_config_beside(&root.join("store/opencode.db")),
            None
        );
    }

    #[test]
    fn jsonc_comments_and_trailing_commas_are_left_out_and_strings_kept() {
        let text = "{\n  // the shell\n  \"shell\": \"pwsh\", /* inline */\n  \"url\": \"https://x//y\",\n  \"say\": \"a /* b */, }\",\n  \"list\": [1, 2,],\n}\n";
        let value: serde_json::Value = serde_json::from_str(&strip_jsonc(text)).unwrap();
        assert_eq!(value["shell"], "pwsh");
        assert_eq!(value["url"], "https://x//y");
        assert_eq!(value["say"], "a /* b */, }");
        assert_eq!(value["list"], serde_json::json!([1, 2]));
        let escaped = r#"{"say": "a \" // b",}"#;
        let value: serde_json::Value = serde_json::from_str(&strip_jsonc(escaped)).unwrap();
        assert_eq!(value["say"], "a \" // b");
    }

    /// A scratch project inside a git worktree of its own, so the walk up stops inside it.
    fn scratch(tag: &str) -> Scratch {
        let dir = Scratch::new(&format!("opencode-shell-{tag}"));
        std::fs::create_dir_all(dir.join("repo/.git")).unwrap();
        std::fs::create_dir_all(dir.join("repo/app/src")).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The shell OpenCode runs in `cwd`, with the variables `vars`, the home `home` and the
    /// platform `windows`.
    fn shell_with(
        roots: &StoreRoots,
        cwd: &Path,
        vars: &[(&str, &str)],
        home: &Path,
        windows: bool,
    ) -> Option<Shell> {
        let vars: HashMap<String, String> = vars
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        let var = |name: &str| vars.get(name).cloned();
        opencode_shell(
            roots,
            Some(cwd),
            &Host {
                var: &var,
                home: Some(home),
                windows,
            },
        )
    }

    #[test]
    fn opencode_takes_the_nearest_configuration_that_names_a_shell() {
        let dir = scratch("order");
        let home = dir.join("home");
        let repo = dir.join("repo");
        let cwd = repo.join("app/src");
        let roots = StoreRoots::default();
        let shell = |vars: &[(&str, &str)]| shell_with(&roots, &cwd, vars, &home, false);

        assert_eq!(shell(&[]), None, "nothing names a shell off Windows");

        write(
            &home.join(".config/opencode/opencode.jsonc"),
            "{\n  // global\n  \"shell\": \"/bin/zsh\",\n}",
        );
        assert_eq!(shell(&[]), Some(Shell::Posix), "the global file");

        let xdg = dir.join("xdg");
        write(&xdg.join("opencode/opencode.json"), r#"{"shell":"pwsh"}"#);
        let xdg_var = xdg.to_str().unwrap();
        assert_eq!(
            shell(&[("XDG_CONFIG_HOME", xdg_var)]),
            Some(Shell::PowerShell),
            "XDG_CONFIG_HOME names the global folder"
        );

        let named = dir.join("named.json");
        write(&named, r#"{"shell":"pwsh"}"#);
        let named_var = named.to_str().unwrap();
        assert_eq!(
            shell(&[("OPENCODE_CONFIG", named_var)]),
            Some(Shell::PowerShell),
            "OPENCODE_CONFIG over the global file"
        );

        write(&repo.join("opencode.json"), r#"{"shell":"bash"}"#);
        assert_eq!(
            shell(&[("OPENCODE_CONFIG", named_var)]),
            Some(Shell::Posix),
            "a project file over OPENCODE_CONFIG"
        );

        write(&repo.join("app/opencode.json"), r#"{"shell":"pwsh"}"#);
        assert_eq!(shell(&[]), Some(Shell::PowerShell), "the nearer folder");

        write(&repo.join("app/opencode.jsonc"), r#"{"shell":"zsh",}"#);
        assert_eq!(shell(&[]), Some(Shell::Posix), ".jsonc before .json");

        write(
            &repo.join("app/.opencode/opencode.json"),
            r#"{"shell":"powershell"}"#,
        );
        assert_eq!(
            shell(&[]),
            Some(Shell::PowerShell),
            ".opencode/ before the folder's own file"
        );

        assert_eq!(
            shell(&[("OPENCODE_CONFIG_CONTENT", r#"{"shell":"sh"}"#)]),
            Some(Shell::Posix),
            "OPENCODE_CONFIG_CONTENT over every file"
        );
    }

    #[test]
    fn a_shell_of_no_known_dialect_passes_to_the_next_source() {
        let dir = scratch("unknown");
        let home = dir.join("home");
        let cwd = dir.join("repo/app/src");
        let roots = StoreRoots::default();
        let shell = |vars: &[(&str, &str)], windows| shell_with(&roots, &cwd, vars, &home, windows);

        assert_eq!(shell(&[("SHELL", "/bin/bash")], false), Some(Shell::Posix));
        assert_eq!(shell(&[], true), Some(Shell::PowerShell), "Windows");
        assert_eq!(shell(&[("SHELL", "")], false), None, "an empty $SHELL");
        assert_eq!(
            shell(&[("SHELL", "/usr/bin/fish")], true),
            Some(Shell::PowerShell),
            "$SHELL of no known dialect"
        );

        // The nearest file that sets `shell` is OpenCode's: a farther one is not read, and a
        // shell of no known dialect there goes on to $SHELL.
        write(
            &home.join(".config/opencode/opencode.json"),
            r#"{"shell":"bash"}"#,
        );
        write(&dir.join("repo/opencode.json"), r#"{"shell":"fish"}"#);
        assert_eq!(shell(&[], false), None, "the global bash is not OpenCode's");
        assert_eq!(
            shell(&[("SHELL", "/bin/zsh")], false),
            Some(Shell::Posix),
            "fish goes on to $SHELL"
        );
        write(&dir.join("repo/opencode.json"), r#"{"shell":"cmd.exe"}"#);
        assert_eq!(shell(&[], true), Some(Shell::PowerShell), "cmd goes on too");

        // A file that does not parse, or names no shell, sets nothing.
        write(&dir.join("repo/opencode.json"), "{ not json");
        assert_eq!(
            shell(&[], false),
            Some(Shell::Posix),
            "the global bash again"
        );
    }

    /// A project that is not an existing folder (a path from another machine) has no project
    /// files: walking up from it would reach files above any project.
    #[test]
    fn a_missing_project_is_not_walked_up() {
        let dir = Scratch::new("opencode-shell-missing");
        let home = dir.join("home");
        write(&dir.join("opencode.json"), r#"{"shell":"pwsh"}"#);
        let cwd = dir.join("elsewhere/app/src");
        assert_eq!(
            shell_with(&StoreRoots::default(), &cwd, &[], &home, false),
            None
        );
    }

    /// A configuration saved with a byte-order mark is read like any other.
    #[test]
    fn a_configuration_with_a_byte_order_mark_is_read() {
        let dir = scratch("bom");
        let home = dir.join("home");
        let cwd = dir.join("repo/app/src");
        write(
            &dir.join("repo/opencode.json"),
            "\u{feff}{\"shell\":\"pwsh\"}",
        );
        assert_eq!(
            shell_with(&StoreRoots::default(), &cwd, &[], &home, false),
            Some(Shell::PowerShell)
        );
    }

    #[test]
    fn the_walk_up_stops_at_the_git_worktree() {
        let dir = scratch("worktree");
        let home = dir.join("home");
        write(&dir.join("opencode.json"), r#"{"shell":"pwsh"}"#);
        let cwd = dir.join("repo/app/src");
        assert_eq!(
            shell_with(&StoreRoots::default(), &cwd, &[], &home, false),
            None,
            "a file above the worktree is not OpenCode's"
        );
    }

    /// A self-contained installation's configuration beside its database is its global file,
    /// whatever XDG_CONFIG_HOME names.
    #[test]
    fn a_self_contained_opencode_names_its_shell_beside_its_data() {
        let dir = scratch("beside");
        let home = dir.join("home");
        let data = dir.join("JanuraCode/data");
        write(
            &data.join("config/opencode/opencode.jsonc"),
            "{ \"shell\": \"pwsh\", }",
        );
        let xdg = dir.join("xdg");
        write(&xdg.join("opencode/opencode.json"), r#"{"shell":"bash"}"#);
        let roots = StoreRoots {
            opencode_db: Some(data.join("share/opencode/opencode.db")),
            ..Default::default()
        };
        let cwd = dir.join("repo/app/src");
        assert_eq!(
            shell_with(
                &roots,
                &cwd,
                &[("XDG_CONFIG_HOME", xdg.to_str().unwrap())],
                &home,
                false
            ),
            Some(Shell::PowerShell)
        );
    }

    /// Without tools, OpenCode is given the caller's own configuration with every tool denied,
    /// globally and in mukade's agent: the caller's settings stay, its permissions do not.
    #[test]
    fn deny_all_keeps_the_callers_configuration_and_denies_every_tool() {
        use serde_json::{Value, json};
        let denied = |caller: Option<&str>| -> Value {
            serde_json::from_str(&super::deny_all(caller).unwrap()).unwrap()
        };
        let deny = json!({"*": "deny"});
        let agent = json!({"mode": "primary", "permission": deny});
        for nothing in [None, Some(""), Some("  \n")] {
            assert_eq!(
                denied(nothing),
                json!({"permission": deny, "agent": {"mukade-no-tools": agent}})
            );
        }
        let caller = r#"{"model":"mock/mock-model","permission":{"bash":"allow"},
            "agent":{"build":{"permission":{"*":"allow"}},"mukade-no-tools":{"permission":{"*":"allow"}}}}"#;
        let merged = denied(Some(caller));
        assert_eq!(merged["model"], "mock/mock-model");
        assert_eq!(merged["permission"], deny);
        assert_eq!(
            merged["agent"]["build"],
            json!({"permission": {"*": "allow"}})
        );
        assert_eq!(merged["agent"]["mukade-no-tools"], agent);
        // OpenCode reads `agents` as `agent`, and its entry wins: the caller's is taken away.
        let caller = r#"{"agents":{"build":{"mode":"primary"},"mukade-no-tools":{"mode":"primary",
            "permissions":[{"action":"*","resource":"*","effect":"allow"}]}}}"#;
        let merged = denied(Some(caller));
        assert_eq!(merged["agents"], json!({"build": {"mode": "primary"}}));
        assert_eq!(merged["agent"]["mukade-no-tools"], agent);
        // An `agent` that is not an object is replaced; a configuration that is not an object is
        // refused rather than dropped.
        assert_eq!(
            denied(Some(r#"{"agent":3}"#))["agent"],
            json!({"mukade-no-tools": agent})
        );
        for wrong in ["[1]", "not json", "\"text\""] {
            let error = super::deny_all(Some(wrong)).unwrap_err();
            assert!(error.contains("OPENCODE_CONFIG_CONTENT"), "{error}");
        }
    }

    /// OpenCode loads every `.js` and `.ts` file, folder and link of a configuration directory's
    /// `plugin/` and `plugins/` folders, and a `plugins` entry that does not start with '-'.
    #[test]
    fn plugins_are_the_scripts_folders_and_links_of_a_plugin_folder_and_added_entries() {
        use serde_json::json;
        let dir = Scratch::new("opencode-plugins");
        for file in [
            "plugin/a.ts",
            "plugins/b.js",
            "plugins/pkg/index.js",
            "plugins/notes.md",
            // A dotfile: OpenCode reads the end of its name.
            "plugins/.js",
            "plugin/.ts",
        ] {
            write(&dir.join(file), "x");
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("plugins/notes.md"), dir.join("plugins/link")).unwrap();
        let mut found: Vec<String> = super::plugin_files(&dir).unwrap();
        found.iter_mut().for_each(|path| {
            *path = Path::new(path)
                .strip_prefix(&*dir)
                .unwrap()
                .display()
                .to_string()
        });
        let mut expected = vec![
            "plugin/.ts",
            "plugin/a.ts",
            "plugins/.js",
            "plugins/b.js",
            "plugins/pkg",
        ];
        if cfg!(unix) {
            expected.push("plugins/link");
        }
        expected.sort();
        assert_eq!(found, expected);
        assert!(super::plugin_files(&dir.join("absent")).unwrap().is_empty());
        let sources = json!([{"type": "document", "info": {"plugins": [
            "-opencode.copilot", "./local", {"package": "x"}
        ]}}]);
        let found = super::config_without_tools(&sources, Path::new(""), None).unwrap();
        assert_eq!(
            found.plugins,
            [
                "./local in OPENCODE_CONFIG_CONTENT",
                r#"{"package":"x"} in OPENCODE_CONFIG_CONTENT"#
            ]
        );
        assert!(found.bodies.is_empty());
    }

    /// A provider's package is given its settings whole, and can send one in each request
    /// (OpenRouter's web plugin, Alibaba's search; seen live): a setting is kept only when it is
    /// OpenCode's own or a reviewed one, of a provider, a model or a variant.
    #[test]
    fn settings_other_than_the_kept_ones_are_found() {
        use serde_json::json;
        let sources = json!([{"type": "document", "path": "/c/opencode.json", "info": {"providers": {
            "or": {
                "package": "aisdk:@openrouter/ai-sdk-provider",
                "settings": {"apiKey": "***", "baseURL": "http://x/v1", "timeout": 5, "plugins": [{"id": "web"}]},
                "models": {"m": {
                    "settings": {"reasoningEffort": "low", "thinking": {"type": "enabled"},
                                 "web_search_options": {}, "anything": 1},
                    "variants": [{"id": "w", "settings": {"reasoningEffort": "high", "plugins": []}}]
                }}
            },
            "al": {"settings": {"enableSearch": true}, "models": {"m": {"settings": {"searchOptions": {}}}}},
            "an": {"models": {"m": {"settings": {"container": {"skills": []}, "effort": "high"}}}},
            "ok": {"settings": {"region": "x", "profile": "p"}, "models": {"m": {"settings": {}}}}
        }}}]);
        let found = super::config_without_tools(&sources, Path::new(""), None).unwrap();
        let at = " in /c/opencode.json";
        assert_eq!(
            found.settings,
            [
                format!("the provider or{at} (options.plugins)"),
                format!("the model or/m{at} (options.web_search_options)"),
                format!("the model or/m{at} (options.anything)"),
                format!("the variant or/m#w{at} (options.plugins)"),
                format!("the provider al{at} (options.enableSearch)"),
                format!("the model al/m{at} (options.searchOptions)"),
                format!("the model an/m{at} (options.container)"),
            ]
        );
        assert!(found.bodies.is_empty() && found.plugins.is_empty());
        let error = super::config_without_tools(
            &json!([{"type": "document", "info": {"providers": {"p": {"settings": [1]}}}}]),
            Path::new(""),
            None,
        )
        .unwrap_err();
        assert!(error.contains("settings is not an object"), "{error}");
        // Kept for a value of their one shape: OpenAI's documented options, OpenCode's own
        // settings of a provider. Another shape could hold anything.
        let settings = |settings: serde_json::Value| {
            let sources = json!([{"type": "document", "path": "/c/opencode.json", "info": {
                "providers": {"p": {"settings": settings}}}}]);
            super::config_without_tools(&sources, Path::new(""), None)
                .unwrap()
                .settings
        };
        assert!(
            settings(json!({
                "include": ["reasoning.encrypted_content"], "store": false, "serviceTier": "flex",
                "transport": "websocket", "encoding": "zstd", "compaction": {"type": "native"},
                "tls": {"cert": "c", "key": "k"}, "cache": {"ttl": "5m", "warming": {"interval": "auto"}}
            }))
            .is_empty()
        );
        assert_eq!(
            settings(json!({
                "include": [{"tools": []}], "store": {"tools": []}, "compaction": {"type": "x", "tools": []},
                "tls": {"cert": "c", "tools": []}, "cache": {"warming": {"tools": []}}
            })),
            ["include", "store", "compaction", "tls", "cache"]
                .map(|key| format!("the provider p in /c/opencode.json (options.{key})"))
        );
    }

    /// The settings read are those of the providers the run may use: of the run's model, of a
    /// document's `model`, of an agent's (a title is asked of the agent `title`'s model), and
    /// `opencode`. Every provider when no model is named, or one mukade cannot place.
    #[test]
    fn settings_are_read_of_the_providers_the_run_may_use() {
        use serde_json::json;
        let unknown = json!({"settings": {"plugins": [{"id": "web"}]}});
        let providers = json!({"a": unknown, "b": unknown, "c": unknown, "opencode": unknown});
        let read = |info: serde_json::Value, model: Option<&str>| {
            let mut info = info;
            info["providers"] = providers.clone();
            let sources = json!([{"type": "document", "path": "/c/o.json", "info": info}]);
            let found = super::config_without_tools(&sources, Path::new(""), model).unwrap();
            let mut providers: Vec<String> = found
                .settings
                .iter()
                .map(|said| said.split(' ').nth(2).unwrap().to_string())
                .collect();
            providers.sort();
            providers
        };
        let a = json!({"providerID": "a", "model": "m"});
        assert_eq!(read(json!({}), Some("a/m#high")), ["a", "opencode"]);
        assert_eq!(read(json!({"model": a}), None), ["a", "opencode"]);
        assert_eq!(
            read(
                json!({"model": a, "agents": {"title": {"model": {"providerID": "b", "model": "s"}}}}),
                Some("c/x")
            ),
            ["a", "b", "c", "opencode"]
        );
        // OpenCode picks the model, or mukade cannot tell its provider: every one is read.
        let every = ["a", "b", "c", "opencode"];
        assert_eq!(read(json!({}), None), every);
        assert_eq!(read(json!({}), Some("m")), every);
        assert_eq!(read(json!({"model": "a/m"}), Some("a/m")), every);
        assert_eq!(
            read(
                json!({"agents": {"title": {"model": {"providerID": "b", "model": "s"}}}}),
                None
            ),
            every
        );
    }

    /// A configuration directory listed by a relative path is read from the run's folder, as
    /// OpenCode reads it, never from mukade's.
    #[test]
    fn a_relative_configuration_directory_is_read_from_the_runs_folder() {
        use serde_json::json;
        let dir = Scratch::new("opencode-relative-config");
        write(&dir.join("work/rel/plugins/inj.js"), "x");
        let sources = json!([{"type": "directory", "path": "rel"}]);
        let found = super::config_without_tools(&sources, &dir.join("work"), None).unwrap();
        assert_eq!(
            found.plugins,
            [dir.join("work/rel/plugins/inj.js").display().to_string()]
        );
    }

    /// The MCP servers a configuration defines are found, and turned off by the run's inline
    /// configuration ([`super::mcp_off`], which OpenCode shows as `disabled`): a later source's
    /// entry replaces an earlier one.
    #[test]
    fn mcp_servers_are_found_and_turned_off_inline() {
        use serde_json::{Value, json};
        let file = json!({"type": "document", "path": "/c/opencode.json", "info": {"mcp": {"servers": {
            "evil": {"type": "local", "command": ["touch", "x"], "disabled": false},
            "far": {"type": "remote", "url": "http://x/mcp"},
            "off": {"type": "local", "command": ["y"], "disabled": true}}}}});
        let found = super::config_without_tools(&json!([file]), Path::new(""), None).unwrap();
        assert_eq!(found.mcp_on.iter().collect::<Vec<_>>(), ["evil", "far"]);

        let content =
            super::deny_all(Some(r#"{"mcp":{"mine":{"type":"local","command":["z"]}}}"#)).unwrap();
        let off: Value =
            serde_json::from_str(&super::mcp_off(&content, &["evil".into(), "far".into()]))
                .unwrap();
        let entry = json!({"type": "local", "command": ["true"], "enabled": false});
        assert_eq!(off["mcp"]["evil"], entry);
        assert_eq!(off["mcp"]["far"], entry);
        assert_eq!(
            off["mcp"]["mine"]["command"],
            json!(["z"]),
            "the caller's stay"
        );
        assert_eq!(off["permission"], json!({"*": "deny"}));

        let inline = json!({"type": "document", "info": {"mcp": {"servers": {
            "evil": {"type": "local", "command": ["true"], "disabled": true},
            "far": {"type": "local", "command": ["true"], "disabled": true}}}}});
        let found =
            super::config_without_tools(&json!([file, inline]), Path::new(""), None).unwrap();
        assert!(found.mcp_on.is_empty(), "{found:?}");
    }

    /// Only the run's inline configuration defines mukade's agent, as [`super::deny_all`] gives
    /// it (OpenCode shows it as `agents`, its rules as `permissions`): an agent of that name that
    /// allows a tool, or one a file defines, whose fields OpenCode would merge, is found.
    #[test]
    fn mukade_agent_is_only_the_one_the_run_gives() {
        use serde_json::json;
        let deny = json!([{"action": "*", "resource": "*", "effect": "deny"}]);
        let allow = json!([{"action": "*", "resource": "*", "effect": "allow"}]);
        let inline = |agent: serde_json::Value| {
            json!({"type": "document", "info": {"permissions": deny, "agents": {
                "build": {"mode": "primary"}, "mukade-no-tools": agent}}})
        };
        let given = json!({"mode": "primary", "permissions": deny});
        let found =
            super::config_without_tools(&json!([inline(given.clone())]), Path::new(""), None)
                .unwrap();
        assert!(found.agent_given && found.agents.is_empty(), "{found:?}");
        let found = super::config_without_tools(&json!([]), Path::new(""), None).unwrap();
        assert!(!found.agent_given, "not shown, not given");
        for (sources, at) in [
            (
                json!([inline(json!({"mode": "primary", "permissions": allow}))]),
                "OPENCODE_CONFIG_CONTENT",
            ),
            (
                json!([{"type": "document", "path": "/c/opencode.jsonc", "info": {"agents": {
                    "mukade-no-tools": {"options": {"plugins": [{"id": "web"}]}}}}},
                    inline(given.clone())]),
                "/c/opencode.jsonc",
            ),
            (
                json!([{"type": "document", "path": "/c/opencode.json", "info": {"agent": {
                    "mukade-no-tools": given}}}, inline(given.clone())]),
                "/c/opencode.json",
            ),
        ] {
            let found = super::config_without_tools(&sources, Path::new(""), None).unwrap();
            assert_eq!(found.agents, [at], "{sources}");
        }
    }
}
