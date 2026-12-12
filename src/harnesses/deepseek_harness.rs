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
    // every plugin the composed profile mounts but those known to offer the model nothing
    // ([`no_tools_patch`]). The caller's patches go into the tree that is read; another profile
    // would be another tree, and the headless app's options name what it may write.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Supported {
            how: "a patch, applied last, that disables every plugin of the headless profile (the \
                  caller's patches included) but those known to offer the model no tool",
            allowed_args: const { &[super::AllowedArg::value(&["--patch"])] },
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
        let mut args: Vec<String> = ["--profile", "headless"].map(String::from).to_vec();
        // The launcher reads its own options only before the app's first one: a caller's patches
        // go first, and mukade's model patch after them, so the model asked for wins.
        let (launcher, app) = launcher_args(&opts.extra_args);
        let launcher_patches = launcher.clone();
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
        if opts.no_tools {
            let patch = scratch.join("no-tools.patch.yml");
            files.push((
                patch.clone(),
                no_tools_patch(opts, roots, &launcher_patches)?,
            ));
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
            stdin: Some(prompt.into()),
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
    "@deepseek-ai/dsh-hmr",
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
/// --profile headless <the caller's patches> --dump-config`, the user's patches included) that
/// is not disabled and whose plugin is not one of [`TOOL_FREE_PLUGINS`], disabled by its id (a
/// group with every plugin it holds: none of those kept is a group). The run is refused where a
/// row could not be disabled so: one with no id.
fn no_tools_patch(
    opts: &AskOpts,
    roots: &StoreRoots,
    launcher: &[String],
) -> Result<String, AskError> {
    use crate::ask::ErrorKind;
    let mut args = vec!["--profile".to_string(), "headless".to_string()];
    args.extend(launcher.iter().cloned());
    args.push("--dump-config".into());
    let what = "read the plugins of DeepSeek Harness's profile";
    let dump = ask::preflight(
        HarnessId::DeepSeekHarness,
        opts,
        roots,
        &args,
        DUMP_TIMEOUT,
        what,
    )?;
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
    let rows = profile_rows(&String::from_utf8_lossy(&dump)).map_err(unread)?;
    if rows.is_empty() {
        return Err(unread("it listed no plugin".into()));
    }
    let mut patch = String::new();
    for (n, row) in rows.iter().enumerate().filter(|(_, row)| !row.disabled) {
        let shown = row
            .id
            .clone()
            .unwrap_or_else(|| format!("number {}", n + 1));
        // A row whose plugin mukade cannot name could be a tool: the dump is not what it reads.
        let Some(name) = row.name.as_deref() else {
            return Err(unread(format!("row {shown} names no plugin")));
        };
        if TOOL_FREE_PLUGINS.contains(&name) {
            continue;
        }
        let Some(id) = row.id.as_deref() else {
            return Err(refused(format!(
                "its profile mounts {name} (row {shown}) with no id, and mukade disables a \
                 plugin by its id"
            )));
        };
        // A JSON string is a YAML double-quoted scalar: no id can break out of it.
        patch.push_str(&format!("- id: {}\n  disabled: true\n", Value::from(id)));
    }
    Ok(patch)
}

/// How long the profile's plugins may take to be listed.
const DUMP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// One row of a composed dsh profile tree.
#[derive(Debug, PartialEq)]
struct ProfileRow {
    id: Option<String>,
    name: Option<String>,
    /// `disabled: true`. A `!!js` expression is taken as enabled: it is decided when dsh runs.
    disabled: bool,
}

/// The rows `--dump-config` prints: a YAML list in block style, one row per `- ` at the start of
/// a line, its keys (`id:`, `name:`, `disabled:`, in any order, the first on the `- ` line)
/// indented by two spaces, and anything deeper the value of the key above it. A line of another
/// shape at the start (a flow-style row, another document) is an error: the rows could not be
/// read whole.
fn profile_rows(dump: &str) -> Result<Vec<ProfileRow>, String> {
    let unquote = |value: &str| {
        let value = value.trim();
        let quoted = value.len() >= 2
            && ((value.starts_with('\'') && value.ends_with('\''))
                || (value.starts_with('"') && value.ends_with('"')));
        if quoted {
            value[1..value.len() - 1].replace("''", "'")
        } else {
            value.to_string()
        }
    };
    let mut rows: Vec<ProfileRow> = Vec::new();
    for line in dump.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let key_line = if let Some(first) = line.strip_prefix("- ") {
            if first.starts_with(['{', '[', '-', ' ']) || !first.contains(':') {
                return Err(format!("a row it cannot read: {line:?}"));
            }
            rows.push(ProfileRow {
                id: None,
                name: None,
                disabled: false,
            });
            first
        } else if !line.starts_with(' ') {
            return Err(format!("a line it cannot read: {line:?}"));
        } else if let Some(key) = line.strip_prefix("  ").filter(|key| !key.starts_with(' ')) {
            key
        } else {
            // Deeper: the value of a row's key (its config, a group's own rows).
            continue;
        };
        let row = rows
            .last_mut()
            .ok_or_else(|| format!("a line before the first row: {line:?}"))?;
        let Some((key, value)) = key_line.split_once(':') else {
            return Err(format!("a line it cannot read: {line:?}"));
        };
        match key {
            "id" => row.id = Some(unquote(value)),
            "name" => row.name = Some(unquote(value)),
            "disabled" => row.disabled = value.trim() == "true",
            _ => {}
        }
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
