//! DeepSeek Harness (`dsh`): session logs under `DSH_HOME/sessions/`.

use super::{Destination, Harness, InterchangeDocument, StoreStats};
use crate::ask::{self, Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Opaque, Protocol, Session};
use crate::models::Listing;
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{self, EditCall, GrepCall, Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, media::Image};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Why `--compaction summary` is refused for a DeepSeek Harness session.
const NO_SUMMARY: &str = "--compaction summary is not available from a DeepSeek Harness session: dsh has no run that saves nothing. `dsh --profile headless --session-id <id>` adopts the session and appends the question and the answer to its log; without `--session-id` the model cannot see the session, and no flag turns the log off or the tools away. Use --compaction native or --compaction portable instead";

pub(super) struct DeepSeekHarness;

impl Harness for DeepSeekHarness {
    fn id(&self) -> HarnessId {
        HarnessId::DeepSeekHarness
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::deepseek_harness::DeepSeekHarness
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::deepseek_harness::read_file(path)
    }

    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        crate::chat::adapter::plugin_json(event, delivery)
    }

    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let source = kit.plugin_source(
            "deepseek_harness",
            serde_json::json!({}),
            include_str!("../chat/kits/deepseek.js"),
        );
        kit.write("member.mjs", source.as_bytes())?;
        let patch = serde_json::json!([{"insert":[
            {"id":"mukade-member","name":"./member.mjs"},
            {"id":"mukade-room","name":"@deepseek-ai/dsh-mcp-client","config":{
                "serverName":"mukade", "transport":"streamable-http", "url":kit.server.endpoint,
                "headers":kit.server.headers(), "failOnStartupError":true
            }}
        ]}]);
        let path = kit.write("room.patch.yml", patch.to_string().as_bytes())?;
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command.arg("--patch").arg(path).args(&kit.args);
        Ok(Some(command))
    }

    /// DSH keeps `config.yaml` in its home (`DSH_HOME`).
    fn config_in_home(&self) -> bool {
        true
    }

    /// A `user/message` whose `source.kind` is `user` is what the person typed.
    fn user_origin(&self, raw: Option<&Value>) -> crate::reader::origin::Origin {
        raw.map_or(crate::reader::origin::Origin::Unknown, |event| {
            crate::reader::deepseek_harness::user_origin(event)
        })
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.dsh_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.dsh_home
    }

    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command) {
        let variable = crate::catalog::store_env(self.id());
        super::set_store_env(command, variable, self.store_root(roots));
    }

    /// A subagent's or a fork's log names its parent in its own header.
    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        let counted = match roots.dsh_sessions() {
            Some(sessions) => crate::reader::deepseek_harness::store_counts(&sessions),
            None => Err(anyhow::anyhow!(
                "no DeepSeek Harness sessions folder to count"
            )),
        };
        match counted {
            Ok((sessions, forks)) => StoreStats {
                sessions: Ok(sessions),
                forks: Some(Ok(forks)),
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

    /// dsh 0.2.2 ships the profiles `headless`, `web`, `acp` and `sdk`: none is a terminal UI that
    /// opens a session. The headless profile continues one with a task.
    fn resume_refusal(&self, info: &crate::reader::SessionInfo) -> Option<String> {
        Some(format!(
            "DeepSeek Harness has no terminal UI to open a session in; continue it with a task: dsh --profile headless --session-id {} \"<task>\"",
            info.id
        ))
    }

    /// Refused: dsh has no run that saves nothing. `--session-id <id>` adopts the session and
    /// appends to its log; a run without it cannot see the session; the shipped profiles all keep
    /// their log, and `dsh` has no flag that turns the tools off or the log away.
    fn summary_command(
        &self,
        _session: &Session,
        _opts: &SummarizeOpts,
        _scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        Err(HopError::Unsupported(NO_SUMMARY.into()))
    }

    fn parse_summary_reply(
        &self,
        _stdout: &str,
        _output_file: Option<&str>,
    ) -> Result<Reply, String> {
        Err("DeepSeek Harness has no summary run".into())
    }

    fn can_ask(&self) -> bool {
        true
    }

    // dsh's tools are plugins of its profile: a patch of the run's own, applied last, disables
    // every plugin the composed profile mounts but those known to offer the model nothing, and the
    // profile composed with it is read again ([`no_tools_patch`]). The caller's patches go into
    // the tree that is read; another profile would be another tree, and the headless app's
    // options name what it may write.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Supported {
            how: "a patch, applied last, that disables every plugin of the headless profile (the \
                  caller's patches included) but those known to offer the model no tool",
            allowed_args: const { &[super::AllowedArg::value(&["--patch"])] },
        }
    }

    // The profile's `system-prompt` plugin puts its `personaSuffix` after dsh's own guidance: a
    // patch of the run's own sets it, in place of one the user's profile sets.
    fn system_prompt(&self) -> super::SystemPrompt {
        super::SystemPrompt::Native {
            how: "a patch that sets the personaSuffix of the system-prompt plugin; ahead of the \
                  prompt where the text holds {{",
        }
    }

    // The headless profile answers one task, read from stdin when it is `-`; `--json` prints its
    // events. dsh has no model switch: a model and its provider go in a patch of this run's own
    // (`agent-default-model`), applied after the profile. Every run is kept as a session.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(HarnessId::DeepSeekHarness, opts)?;
        if opts.ephemeral {
            return Err(AskError::unsupported(
                "DeepSeek Harness keeps every headless run as a session, and no flag turns that off",
            ));
        }
        if opts.effort.is_some() {
            return Err(AskError::unsupported(
                "DeepSeek Harness has no effort switch: set it in a profile patch",
            ));
        }
        // dsh reads `{{name}}` in a persona as a variable of its own, and stops when it knows none
        // by that name: such a text goes ahead of the prompt.
        let (system, stdin) = match &opts.system {
            Some(system) if system.contains("{{") => (None, ask::prepend_system(system, prompt)),
            system => (system.as_deref(), prompt.to_string()),
        };
        let mut args: Vec<String> = ["--profile", "headless"].map(String::from).to_vec();
        // The launcher reads its own options only before the app's first one: a caller's patches
        // go first, and mukade's model patch after them, so the model asked for wins.
        let (launcher, app) = launcher_args(&opts.extra_args);
        args.extend(launcher);
        let mut files = Vec::new();
        match (&opts.model, &opts.provider) {
            (Some(model), Some(provider)) => {
                let patch = scratch.join("model.patch.yml");
                // A JSON string is a YAML double-quoted scalar: no value can break out of it.
                let quote = |text: &str| Value::from(text).to_string();
                files.push((
                    patch.clone(),
                    format!(
                        "- id: agent-default-model\n  config:\n    provider: {}\n    model: {}\n",
                        quote(provider),
                        quote(model)
                    ),
                ));
                args.extend(["--patch".into(), patch.display().to_string()]);
            }
            (Some(_), None) => {
                return Err(AskError::invalid(
                    "DeepSeek Harness names a model with its provider: pass --provider too",
                ));
            }
            (None, Some(_)) => {
                return Err(AskError::invalid(
                    "DeepSeek Harness names a provider with its model: pass --model too",
                ));
            }
            (None, None) => {}
        }
        if let Some(system) = system {
            let patch = scratch.join("system-prompt.patch.yml");
            // A JSON string is a YAML double-quoted scalar: no text can break out of it.
            files.push((
                patch.clone(),
                format!(
                    "- id: system-prompt\n  config:\n    personaSuffix: {}\n",
                    Value::from(system)
                ),
            ));
            args.extend(["--patch".into(), patch.display().to_string()]);
        }
        if opts.no_tools {
            let patch = scratch.join("no-tools.patch.yml");
            let content = no_tools_patch(opts, roots, &args, &files, &patch)?;
            files.push((patch.clone(), content));
            args.extend(["--patch".into(), patch.display().to_string()]);
        }
        args.push("--json".into());
        if let Some(session) = &opts.session {
            args.extend(["--session-id".into(), session.clone()]);
        }
        args.extend(app);
        args.push("-".into());
        Ok(AskCommand {
            program: ask::program(HarnessId::DeepSeekHarness, opts),
            args,
            stdin: Some(stdin),
            env: Vec::new(),
            output_file: None,
            files,
            counted: ask::Counted::Run,
        })
    }

    /// The `session` event names the session, each `step_end` status counts the tokens of one
    /// call, and `final` carries the answer and how the run ended.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
        _opts: &AskOpts,
    ) -> Result<Answer, String> {
        let mut answer = Answer::default();
        let mut texts = Vec::new();
        let mut last = None;
        for event in ask::json_lines(stdout) {
            match event.get("type").and_then(Value::as_str) {
                Some("session") if answer.session_id.is_none() => {
                    answer.session_id = ask::text_of(&event, "/sessionId").map(str::to_owned);
                }
                Some("text") => {
                    if let Some(text) = ask::text_of(&event, "/text") {
                        texts.push(text.to_string());
                    }
                }
                Some("status")
                    if event.get("phase").and_then(Value::as_str) == Some("step_end") =>
                {
                    let usage = event.get("usage");
                    let field = |name: &str| ask::count(usage.and_then(|usage| usage.get(name)));
                    answer.usage.add(&ask::Usage {
                        input_tokens: field("inputTokens"),
                        output_tokens: field("outputTokens"),
                        cache_read_tokens: field("cacheReadTokens"),
                        cache_write_tokens: field("cacheWriteTokens"),
                        reasoning_tokens: field("reasoningTokens"),
                        cost_usd: None,
                    });
                }
                Some("final") => last = Some(event),
                Some("error") if last.is_none() => {
                    return Err(format!(
                        "DeepSeek Harness reported an error: {}",
                        ask::text_of(&event, "/message").unwrap_or("no message")
                    ));
                }
                _ => {}
            }
        }
        let last = last.ok_or_else(|| "DeepSeek Harness printed no final event".to_string())?;
        let kind = ask::text_of(&last, "/reason/kind").unwrap_or("unknown");
        if kind != "completed" {
            // `{"kind": "error", "error": {"message", "code"}}`, seen live for a provider that
            // could not be reached.
            let said = ask::text_of(&last, "/reason/error/message")
                .or_else(|| ask::text_of(&last, "/reason/message"))
                .or_else(|| ask::text_of(&last, "/error/message"))
                .or_else(|| ask::text_of(&last, "/error"))
                .map(|message| format!(": {message}"))
                .unwrap_or_default();
            return Err(format!("DeepSeek Harness ended the run as {kind}{said}"));
        }
        if let Some(session) = ask::text_of(&last, "/sessionId") {
            answer.session_id = Some(session.to_owned());
        }
        answer.text = ask::text_of(&last, "/text")
            .map(str::to_owned)
            .unwrap_or_else(|| texts.join(""));
        Ok(answer)
    }

    fn models(&self) -> Listing {
        Listing::Unsupported(
            "DeepSeek Harness has no command that lists its models: its providers and default \
             model are in its profile (dsh --profile headless --dump-config); name one with \
             --model and --provider"
                .into(),
        )
    }
}

impl Destination for DeepSeekHarness {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::deepseek_harness::DeepSeekHarness
    }

    /// dsh speaks whatever its configured provider speaks.
    fn protocol(&self) -> Option<Protocol> {
        None
    }

    /// An assistant message in dsh's log keeps no signature or encrypted payload of its own: its
    /// provider's replay state is the adapter's, and a message without one is read as another
    /// provider's.
    fn payload_has_place(&self, _opaque: &Opaque) -> bool {
        false
    }

    /// A session is found by its id and its project folder, so the id is dsh's own shape
    /// (`session-<uuid>`) or a UUID, which is written in that shape, and a path inside the store is
    /// not asked for. An id the store already holds, in any project folder and in either shape, is
    /// refused. Native compaction is not written, and the agent and metadata are OpenCode's.
    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        if opts.dest_agent.is_some() || opts.metadata.is_some() {
            anyhow::bail!(
                "--dest-agent and --metadata-file are supported only for an OpenCode destination"
            );
        }
        if opts.dest_path.is_some() {
            anyhow::bail!(
                "--dest-path is not supported toward DeepSeek Harness: dsh finds a session by its \
                 id and its project folder"
            );
        }
        if opts.native_budget.is_some() {
            anyhow::bail!("--compaction native is not supported toward DeepSeek Harness");
        }
        if let Some(id) = opts.dest_id.as_deref() {
            let uuid = id.strip_prefix("session-").unwrap_or(id);
            uuid::Uuid::parse_str(uuid)
                .map_err(|_| anyhow::anyhow!("invalid destination session ID"))?;
        }
        super::refuse_held_id(opts, "DeepSeek Harness already has a session", |id| {
            use crate::reader::deepseek_harness::session_folder_of;
            let uuid = id.strip_prefix("session-").unwrap_or(id);
            Ok(
                session_folder_of(&opts.roots, &[&format!("session-{uuid}"), uuid])?
                    .map(|folder| folder.display().to_string()),
            )
        })
    }

    fn claims_id(&self, id: &str) -> bool {
        id.strip_prefix("session-")
            .is_some_and(|rest| uuid::Uuid::parse_str(rest).is_ok())
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        None
    }

    /// The tools the headless profile of dsh 0.2.2-rc.1 offers that a call can be translated
    /// into: the files, search and fetch tools, and the shell dsh runs where it is installed
    /// (`bash` away from Windows, `pwsh` on it).
    fn offered(&self) -> ToolSet {
        ToolSet {
            names: if cfg!(windows) { WINDOWS } else { POSIX },
        }
    }

    /// dsh's shell tool is the one of its platform.
    fn default_shell(&self, _roots: &StoreRoots, _cwd: Option<&Path>) -> Option<Shell> {
        Some(if cfg!(windows) {
            Shell::PowerShell
        } else {
            Shell::Posix
        })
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
            CanonicalTool::Read => read(input),
            CanonicalTool::Write => write(input),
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
            CanonicalTool::WebFetch => match tools::url_of(input) {
                Ok(url) => Translation::Call {
                    name: "web_fetch",
                    input: tools::obj([("url", url)]),
                },
                Err(text) => text,
            },
            CanonicalTool::WebSearch => Translation::Text {
                why: "no web search tool offered",
            },
            _ => tools::OTHER_CAPABILITY,
        }
    }

    /// Only the arguments dsh's own tool takes: any other changes what the call did.
    fn accepted_keys(&self, canonical: &CanonicalTool) -> &'static [&'static str] {
        match canonical {
            CanonicalTool::Bash | CanonicalTool::PowerShell => {
                &["command", "cmd", "timeout", "description", "workdir"]
            }
            CanonicalTool::Read => &["file_path", "path", "offset", "limit"],
            CanonicalTool::Grep => &["pattern", "path", "glob", "include"],
            CanonicalTool::Glob => &["pattern", "path"],
            CanonicalTool::WebFetch => &["url"],
            _ => tools::common_keys(canonical),
        }
    }

    /// dsh's tool results hold text and its own attachment parts: the writer keeps those and
    /// drops the rest.
    fn flattens_result_blocks(&self) -> bool {
        true
    }

    /// An image in dsh's log is a reference to a file in its attachment store, which mukade does
    /// not write: no image of another harness is carried.
    fn image_in_result(&self, _image: &Image) -> Value {
        Value::Null
    }
}

/// The tools of the headless profile, with the shell of the platform.
const WINDOWS: &[&str] = &["read", "write", "edit", "glob", "grep", "web_fetch", "pwsh"];
const POSIX: &[&str] = &["read", "write", "edit", "glob", "grep", "web_fetch", "bash"];

// ---------------------------------------------------------------------------------------------
// tools toward DeepSeek Harness

/// dsh's shell tools: `command` and a required `description`, `timeoutMs` in milliseconds (the
/// canonical unit) and `workdir`. A call without a description is not one dsh's tool accepts.
fn shell(canonical: &CanonicalTool, input: &Value, dest_shell: Option<Shell>) -> Translation {
    if let Some(text) = tools::other_dialect(canonical, dest_shell) {
        return text;
    }
    let Some(command) = tools::command_of(input) else {
        return Translation::Text { why: "no command" };
    };
    if tools::in_background(input) {
        return tools::NO_BACKGROUND;
    }
    let Some(description) = tools::required(input, "description") else {
        return Translation::Text {
            why: "dsh's shell tool requires a description",
        };
    };
    let mut pairs: Vec<(&str, Value)> = vec![("description", description), ("command", command)];
    if let Some(timeout) = tools::arg(input, "timeout") {
        pairs.push(("timeoutMs", timeout.clone()));
    }
    if let Some(workdir) = tools::arg(input, "workdir") {
        pairs.push(("workdir", workdir.clone()));
    }
    Translation::Call {
        name: if *canonical == CanonicalTool::PowerShell {
            "pwsh"
        } else {
            "bash"
        },
        input: tools::obj_pairs(pairs),
    }
}

/// dsh's `read`: `file_path`, `offset` (1-based) and `limit`.
fn read(input: &Value) -> Translation {
    if tools::arg(input, "pages").is_some() || tools::arg(input, "allow_large").is_some() {
        return Translation::Text {
            why: "pages/allow_large has no counterpart",
        };
    }
    let Some(path) = tools::path_of(input) else {
        return Translation::Text { why: "no path" };
    };
    let mut pairs: Vec<(&str, Value)> = vec![("file_path", path)];
    for key in ["offset", "limit"] {
        if let Some(value) = tools::arg(input, key) {
            pairs.push((key, value.clone()));
        }
    }
    Translation::Call {
        name: "read",
        input: tools::obj_pairs(pairs),
    }
}

fn write(input: &Value) -> Translation {
    match tools::path_of(input) {
        Some(path) => Translation::Call {
            name: "write",
            input: tools::obj([
                ("file_path", path),
                ("content", tools::required_content(input)),
            ]),
        },
        None => Translation::Text { why: "no path" },
    }
}

/// dsh's `edit` makes one change and has `replace_all`.
fn edit(canonical: &CanonicalTool, input: &Value) -> Translation {
    let (path, old, new, replace_all) = match tools::edit_call(canonical, input) {
        Ok(EditCall::One {
            path,
            old,
            new,
            replace_all,
        }) => (path, old, new, replace_all),
        Ok(EditCall::Several { .. }) => return tools::NO_MULTI_EDIT,
        Err(text) => return text,
    };
    let mut pairs: Vec<(&str, Value)> = vec![
        ("file_path", path),
        ("old_string", old),
        ("new_string", new),
    ];
    if replace_all {
        pairs.push(("replace_all", Value::Bool(true)));
    }
    Translation::Call {
        name: "edit",
        input: tools::obj_pairs(pairs),
    }
}

/// dsh's `grep`: `pattern`, `path` and `include`; it prints the matching lines with their numbers.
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
    if limit.is_some() || context.is_some() || ignore_case.is_some() || literal.is_some() {
        return Translation::Text {
            why: "an argument has no counterpart",
        };
    }
    if let Some(filter) = filter {
        pairs.push(("include", filter));
    }
    Translation::Call {
        name: "grep",
        input: tools::obj_pairs(pairs),
    }
}

/// The plugins of dsh's headless profile that offer the model no tool, nor serve one that does:
/// the model and its providers, the session and its store, the sandbox, the agent loop, the tool
/// registry and its native executor (with no tool registered, it runs none). Every other plugin
/// the composed profile mounts is disabled for `--no-tools`: a tool's, an MCP client's, a
/// sub-agent's, a skill's, a command's, a group of plugins, one that is not dsh's own, one dsh
/// adds later.
const TOOL_FREE_PLUGINS: &[&str] = &[
    "@deepseek-ai/cordis-plugin-timer",
    "@deepseek-ai/dsh-agent",
    "@deepseek-ai/dsh-agent-default-model",
    "@deepseek-ai/dsh-agent-instructions",
    "@deepseek-ai/dsh-agent-loop",
    "@deepseek-ai/dsh-api-gateway",
    "@deepseek-ai/dsh-api-remote-access",
    "@deepseek-ai/dsh-attachment-local",
    "@deepseek-ai/dsh-authorization",
    "@deepseek-ai/dsh-compaction-basic",
    "@deepseek-ai/dsh-compaction-image-offload",
    "@deepseek-ai/dsh-credentials-local",
    "@deepseek-ai/dsh-deepseek-account",
    "@deepseek-ai/dsh-deepseek-llm-api-extensions",
    "@deepseek-ai/dsh-fs-sandbox",
    "@deepseek-ai/dsh-headless",
    "@deepseek-ai/dsh-headless/startup",
    "@deepseek-ai/dsh-llm",
    "@deepseek-ai/dsh-llm-deepseek-account",
    "@deepseek-ai/dsh-llm-deepseek-api-key",
    "@deepseek-ai/dsh-llm-pi-ai",
    "@deepseek-ai/dsh-llm-retry",
    "@deepseek-ai/dsh-otel",
    "@deepseek-ai/dsh-permission-presets",
    "@deepseek-ai/dsh-plugin-package-inventory-deepseek",
    "@deepseek-ai/dsh-sandbox-local",
    "@deepseek-ai/dsh-sandbox-policy",
    "@deepseek-ai/dsh-session",
    "@deepseek-ai/dsh-session-checkpoint-policy",
    "@deepseek-ai/dsh-session-log-deepseek",
    "@deepseek-ai/dsh-session-persistence-jsonl",
    "@deepseek-ai/dsh-session-projection",
    "@deepseek-ai/dsh-session-projection-cache",
    "@deepseek-ai/dsh-session-query-sqlite",
    "@deepseek-ai/dsh-session-telemetry-otel",
    "@deepseek-ai/dsh-session-title",
    "@deepseek-ai/dsh-session-title-first-prompt-llm",
    "@deepseek-ai/dsh-shell-env",
    "@deepseek-ai/dsh-spill-local",
    "@deepseek-ai/dsh-spill-policy",
    "@deepseek-ai/dsh-storage",
    "@deepseek-ai/dsh-storage-domain",
    "@deepseek-ai/dsh-storage-json",
    "@deepseek-ai/dsh-system-prompt",
    "@deepseek-ai/dsh-token-meter",
    "@deepseek-ai/dsh-tool-executor-native",
    "@deepseek-ai/dsh-tools",
    "@deepseek-ai/dsh-typert-loader",
    "@deepseek-ai/dsh-typert-registry",
    "@deepseek-ai/dsh-user-approval",
    "@deepseek-ai/dsh-working-directory",
];

/// A patch that leaves the headless profile no tool: every row of the composed tree (`dsh
/// --profile headless <the run's patches> --dump-config`, the user's patches included) that is
/// not disabled and whose plugin is not one of [`TOOL_FREE_PLUGINS`], disabled by its id (a group
/// with every plugin it holds: none of those kept is a group). The run is refused where a row
/// could not be disabled so: one with no id, one whose id mukade cannot write as dsh matches it,
/// one marked as a group (the loader mounts it even when it is disabled). The tree is then
/// composed again with the patch applied last (written to `patch`, after the run's other `files`),
/// and the run is refused unless every row dsh would mount is one of those kept, and every `!!js`
/// expression on those rows is one the profile as dsh ships it (`--dump-default-config`) holds at
/// the same place: dsh runs them when it starts, and neither dump does.
fn no_tools_patch(
    opts: &AskOpts,
    roots: &StoreRoots,
    run_args: &[String],
    files: &[(PathBuf, String)],
    patch: &Path,
) -> Result<String, AskError> {
    use crate::ask::ErrorKind;
    let what = "read the plugins of DeepSeek Harness's profile";
    let unread = |why: String| {
        AskError::new(
            ErrorKind::Answer,
            format!("--no-tools could not {what} (dsh --dump-config): {why}"),
        )
    };
    let refused = |why: String| {
        AskError::unsupported(format!(
            "--no-tools is refused for DeepSeek Harness (deepseek_harness): {why}"
        ))
    };
    if let Some(label) = control_label(opts, roots, run_args, patch) {
        return Err(refused(format!(
            "{label} holds a control character, and dsh prints it as it is in the list of \
             plugins mukade reads"
        )));
    }
    let write = |file: &Path, content: &str| {
        std::fs::write(file, content).map_err(|error| {
            AskError::new(
                ErrorKind::Spawn,
                format!("could not write {}: {error}", file.display()),
            )
        })
    };
    for (file, content) in files {
        write(file, content)?;
    }
    // The rows of the tree composed with `patches` after the run's: each names its plugin, and
    // none is a group.
    let dump = |patches: &[String]| {
        let mut args = run_args.to_vec();
        args.extend(patches.iter().cloned());
        args.push("--dump-config".into());
        let dump = ask::preflight(
            HarnessId::DeepSeekHarness,
            opts,
            roots,
            &args,
            DUMP_TIMEOUT,
            what,
        )?;
        let rows = profile_rows(&String::from_utf8_lossy(&dump)).map_err(unread)?;
        if rows.is_empty() {
            return Err(unread("it listed no plugin".into()));
        }
        for (n, row) in rows.iter().enumerate() {
            // A row whose plugin mukade cannot name could be a tool: the dump is not what it reads.
            let Some(name) = row.name.as_deref() else {
                return Err(unread(format!("row {} names no plugin", row.shown(n))));
            };
            if row.group {
                return Err(refused(format!(
                    "its profile marks {name} (row {}), or a row it holds, as a group, and dsh \
                     mounts a group even when it is disabled",
                    row.shown(n)
                )));
            }
        }
        Ok(rows)
    };
    fn mounted(rows: &[ProfileRow]) -> impl Iterator<Item = (usize, &ProfileRow, String)> {
        rows.iter().enumerate().filter_map(|(n, row)| {
            let name = row.name.clone().unwrap_or_default();
            (!row.disabled && !TOOL_FREE_PLUGINS.contains(&name.as_str())).then_some((n, row, name))
        })
    }
    let mut content = String::new();
    for (n, row, name) in mounted(&dump(&[])?) {
        let Some(raw) = row.id.as_deref() else {
            return Err(refused(format!(
                "its profile mounts {name} (row {}) with no id, and mukade disables a plugin by \
                 its id",
                row.shown(n)
            )));
        };
        let Some(id) = patch_id(raw) else {
            return Err(refused(format!(
                "its profile mounts {name} (row number {}) with the id {raw}, which is not a \
                 string mukade can name in a patch as dsh matches it",
                n + 1
            )));
        };
        // A JSON string is a YAML double-quoted scalar: no id can break out of it.
        content.push_str(&format!("- id: {}\n  disabled: true\n", Value::from(id)));
    }
    write(patch, &content)?;
    // What dsh composes with the patch is what it mounts: no plugin but those kept.
    let applied = ["--patch".to_string(), patch.display().to_string()];
    let composed = dump(&applied)?;
    if let Some((n, row, name)) = mounted(&composed).next() {
        return Err(refused(format!(
            "with mukade's patch applied, its profile still mounts {name} (row {})",
            row.shown(n)
        )));
    }
    // dsh runs the `!!js` expressions of what it mounts when it starts (one can mount plugins
    // that neither dump shows), and the dumps print them as they are: each must be one the
    // profile holds at the same place as dsh ships it, with no patch of the user's, the caller's
    // or mukade's.
    let running: Vec<_> = composed
        .iter()
        .enumerate()
        .filter(|(_, row)| !row.disabled)
        .flat_map(|(n, row)| row.js.iter().map(move |text| (n, row, text)))
        .collect();
    if running.is_empty() {
        return Ok(content);
    }
    let what = "read the profile of DeepSeek Harness as dsh ships it";
    let args = ["--profile", "headless", "--dump-default-config"].map(String::from);
    let shipped = ask::preflight(
        HarnessId::DeepSeekHarness,
        opts,
        roots,
        &args,
        DUMP_TIMEOUT,
        what,
    )?;
    let shipped = profile_rows(&String::from_utf8_lossy(&shipped)).map_err(|why| {
        AskError::new(
            ErrorKind::Answer,
            format!("--no-tools could not {what} (dsh --dump-default-config): {why}"),
        )
    })?;
    let known: std::collections::HashSet<_> = shipped
        .iter()
        .flat_map(|row| row.js.iter().map(move |text| (&row.id, &row.name, text)))
        .collect();
    if let Some((n, row, text)) = running
        .into_iter()
        .find(|(_, row, text)| !known.contains(&(&row.id, &row.name, *text)))
    {
        let whole = text
            .lines()
            .find(|line| line.contains("!!js"))
            .unwrap_or(text)
            .trim();
        let mut line: String = whole.chars().take(80).collect();
        if line.len() < whole.len() {
            line.push_str("...");
        }
        return Err(refused(format!(
            "its profile mounts {} (row {}) with a !!js expression that the profile as dsh \
             ships it does not hold there ({line}), and dsh runs it when it starts",
            row.name.as_deref().unwrap_or_default(),
            row.shown(n)
        )));
    }
    Ok(content)
}

/// The first of the paths dsh prints in the comments of `--dump-config` (each patch's, its home's,
/// the folder a relative one is read from) that holds a control character, named: a line break
/// there would add lines to the tree mukade reads.
fn control_label(
    opts: &AskOpts,
    roots: &StoreRoots,
    run_args: &[String],
    patch: &Path,
) -> Option<String> {
    let mut labels: Vec<(String, std::ffi::OsString)> = Vec::new();
    let mut args = run_args.iter();
    while let Some(arg) = args.next() {
        let value = match arg.strip_prefix("--patch=") {
            Some(value) => Some(value.to_string()),
            None if arg == "--patch" => args.next().cloned(),
            None => None,
        };
        if let Some(value) = value {
            labels.push(("the patch path".into(), value.into()));
        }
    }
    labels.push(("mukade's patch path".into(), patch.as_os_str().into()));
    // dsh's home is `DSH_HOME`, else `.dsh` in the home of the user (`HOME`, `USERPROFILE`).
    let home = roots
        .dsh_home
        .as_ref()
        .map(|home| home.as_os_str().to_os_string())
        .or_else(|| std::env::var_os("DSH_HOME"));
    labels.extend(home.map(|home| ("DSH_HOME".to_string(), home)));
    for variable in ["HOME", "USERPROFILE"] {
        labels.extend(std::env::var_os(variable).map(|value| (variable.to_string(), value)));
    }
    // dsh resolves a relative path (a `--patch`, a relative `DSH_HOME`) against the real path of
    // the folder it runs in (`process.cwd()`), its symlinks resolved: both are checked.
    if let Some(cwd) = opts.cwd.clone().or_else(|| std::env::current_dir().ok()) {
        let real = std::fs::canonicalize(&cwd).ok();
        labels.push(("the folder dsh runs in".into(), cwd.into_os_string()));
        labels.extend(real.map(|real| {
            (
                "the real path of the folder dsh runs in".to_string(),
                real.into_os_string(),
            )
        }));
    }
    labels
        .into_iter()
        .find(|(_, value)| value.to_string_lossy().chars().any(char::is_control))
        .map(|(what, value)| format!("{what} {:?}", value.to_string_lossy()))
}

/// How long the profile's plugins may take to be listed.
const DUMP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// One row of a composed dsh profile tree.
#[derive(Debug, PartialEq)]
struct ProfileRow {
    /// The scalar of its `id` as the dump prints it: [`patch_id`] reads it.
    id: Option<String>,
    name: Option<String>,
    /// `disabled: true`, exactly. A `!!js` expression is taken as enabled: it is decided when dsh
    /// runs (and is one of [`Self::js`]).
    disabled: bool,
    /// A `group` key that is not `false` or `null`, on the row or at any depth inside it: the
    /// loader mounts a row marked so even when it, or the group it is in, is disabled.
    group: bool,
    /// Each line that holds a `!!js` expression (in its `disabled`, its `config` at any depth, any
    /// key), with the lines of the keys and list items it is under (the row's first among them)
    /// and the text of its block, as the dump prints them: where it is, and what dsh runs.
    js: Vec<String>,
}

impl ProfileRow {
    /// The row named in a message: its id as printed, else its place.
    fn shown(&self, index: usize) -> String {
        self.id
            .clone()
            .unwrap_or_else(|| format!("number {}", index + 1))
    }
}

/// The id a patch can name a row by, from the scalar the dump prints for it: a plain or a
/// single-quoted one, over letters, digits and `_.:/@-`, that js-yaml reads as a string (a plain
/// one starts with a letter or `_` and is not a word YAML reads as a boolean or null). Any other
/// (a number, a boolean, null, a date, a `!!js` expression, a string in double quotes, with
/// escapes, or in a block) is not one mukade writes back as dsh matches it.
fn patch_id(raw: &str) -> Option<&str> {
    let safe = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.:/@-".contains(c))
    };
    if let Some(quoted) = raw
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return safe(quoted).then_some(quoted);
    }
    let word = raw.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    let other = ["true", "false", "null", "yes", "no", "on", "off", "y", "n"]
        .iter()
        .any(|other| raw.eq_ignore_ascii_case(other));
    (safe(raw) && word && !other).then_some(raw)
}

/// The rows `--dump-config` prints (js-yaml's block style): a source comment (`# == <label>`)
/// before each run of rows, one row per `- ` at the start of a line, its keys (`id:`, `name:`,
/// `disabled:`, in any order, the first on the `- ` line) indented by two spaces, and anything
/// deeper the value of the key above it, where a `group` key is looked for too. The lines of a
/// block scalar (`|`, `>`, tagged or not) are its text. Each line that holds a `!!js` expression
/// is kept with the lines it is under and its block's text. A line of another shape at the start
/// (a flow-style row, another document, a comment that is not followed by a row) is an error: the
/// rows could not be read whole.
fn profile_rows(dump: &str) -> Result<Vec<ProfileRow>, String> {
    let unquote = |value: &str| {
        let value = value.trim();
        match value
            .strip_prefix('\'')
            .and_then(|rest| rest.strip_suffix('\''))
        {
            Some(quoted) => quoted.replace("''", "'"),
            None => value.to_string(),
        }
    };
    let mut rows: Vec<ProfileRow> = Vec::new();
    // The block scalar being read: deeper lines are its text, and that of the row's last `!!js`
    // expression when it is one.
    let mut block: Option<(usize, bool)> = None;
    // The lines of the keys and list items the current line is under, with their indent.
    let mut under: Vec<(usize, &str)> = Vec::new();
    let mut after_comment = false;
    for line in dump.lines() {
        if std::mem::take(&mut after_comment) && !line.starts_with("- ") {
            return Err(format!("a source comment that no row follows: {line:?}"));
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if let Some((column, js)) = block
            && (line.trim().is_empty() || indent > column)
        {
            if let Some(text) = rows
                .last_mut()
                .and_then(|row| row.js.last_mut())
                .filter(|_| js)
            {
                text.push('\n');
                text.push_str(line);
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        block = None;
        if line.starts_with('#') {
            // dsh's own comment: what follows it is a row, whatever its label holds.
            if !line.starts_with("# == ") {
                return Err(format!("a line it cannot read: {line:?}"));
            }
            after_comment = true;
            continue;
        }
        if let Some(first) = line.strip_prefix("- ") {
            if first.starts_with(['{', '[', '-', ' ']) || !first.contains(':') {
                return Err(format!("a row it cannot read: {line:?}"));
            }
            rows.push(ProfileRow {
                id: None,
                name: None,
                disabled: false,
                group: false,
                js: Vec::new(),
            });
            under.clear();
        } else if !line.starts_with(' ') {
            return Err(format!("a line it cannot read: {line:?}"));
        }
        let row = rows
            .last_mut()
            .ok_or_else(|| format!("a line before the first row: {line:?}"))?;
        while under.last().is_some_and(|(above, _)| *above >= indent) {
            under.pop();
        }
        let js = line.contains("!!js");
        if js {
            let lines = under.iter().map(|(_, above)| *above).chain([line]);
            row.js.push(lines.collect::<Vec<_>>().join("\n"));
        }
        under.push((indent, line));
        // The key of the line, at any depth, past the `- ` of the lists it opens.
        let mut key_line = line.trim_start_matches(' ');
        while let Some(rest) = key_line.strip_prefix("- ") {
            key_line = rest.trim_start_matches(' ');
        }
        let column = line.len() - key_line.len();
        // A block scalar's text is deeper than its key, or as deep as the item it is.
        let words: Vec<&str> = key_line.split_whitespace().collect();
        if words.last().is_some_and(|last| {
            last.starts_with(['|', '>'])
                && last[1..]
                    .chars()
                    .all(|c| c == '-' || c == '+' || c.is_ascii_digit())
        }) {
            let item = words.len() == 1 || (words.len() == 2 && words[0].starts_with('!'));
            block = Some((
                if item {
                    column.saturating_sub(2)
                } else {
                    column
                },
                js,
            ));
        }
        let Some((key, value)) = key_line.split_once(':') else {
            if column == 2 {
                return Err(format!("a line it cannot read: {line:?}"));
            }
            // Deeper: an item of a list.
            continue;
        };
        let value = value.trim();
        if key == "group" && value != "false" && value != "null" {
            row.group = true;
        }
        if column != 2 {
            // Deeper: the value of a row's key (its config, a group's own rows).
            continue;
        }
        match key {
            "id" => row.id = Some(value.to_string()),
            "name" => row.name = Some(unquote(value)),
            "disabled" => row.disabled = value == "true",
            _ => {}
        }
    }
    if after_comment {
        return Err("a source comment that no row follows, at the end".into());
    }
    Ok(rows)
}

/// A caller's arguments for dsh, split into the launcher's (`--patch <file>`, which it reads only
/// before the app's first option) and the headless app's (everything else, in order).
fn launcher_args(extra: &[String]) -> (Vec<String>, Vec<String>) {
    let mut launcher = Vec::new();
    let mut app = Vec::new();
    let mut i = 0;
    while i < extra.len() {
        let arg = &extra[i];
        if arg == "--patch" && i + 1 < extra.len() {
            launcher.extend([arg.clone(), extra[i + 1].clone()]);
            i += 2;
            continue;
        }
        if arg.starts_with("--patch=") {
            launcher.push(arg.clone());
        } else {
            app.push(arg.clone());
        }
        i += 1;
    }
    (launcher, app)
}
