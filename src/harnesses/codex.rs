//! Codex CLI: rollouts under `CODEX_HOME/sessions/`.

use super::{Destination, Harness, InterchangeDocument, StoreStats};
use crate::ask::{self, Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Opaque, Protocol, Session};
use crate::models::{Listing, ModelInfo};
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{self, Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{self, EditCall, Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, media::Image};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) struct Codex;

impl Harness for Codex {
    fn id(&self) -> HarnessId {
        HarnessId::Codex
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::codex::Codex
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::codex::read_file(path)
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
        let path = folder("CODEX_HOME")
            .or_else(|| vars.home.as_ref().map(|home| home.join(".codex")))?
            .join("config.toml");
        Some(crate::chat::connect::Target {
            path,
            format: crate::chat::connect::Format::Toml,
            tables: vec!["mcp_servers"],
            // A wait may last 300 s: the tool timeout sits above it.
            entry: serde_json::json!({"url": server.endpoint, "http_headers": server.headers(), "tool_timeout_sec": 330}),
        })
    }

    /// Codex reads the same hook output as Claude Code.
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        crate::chat::adapter::hook_json(event, delivery)
    }

    /// `codex -c …` for one run: the MCP entry and the three hooks are configuration overrides,
    /// and the credential travels in the environment (`env_http_headers`), not on the command
    /// line. Codex on Windows runs a hook with PowerShell, which needs the call operator.
    ///
    /// Codex runs a hook only once the user has trusted it (`/hooks`); trust follows the hook's
    /// content, which is the same for every launch, so it is given once.
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        let mcp = [
            ("mcp_servers.mukade.url".to_string(), toml_text(&kit.server.endpoint)),
            (
                "mcp_servers.mukade.env_http_headers".to_string(),
                "{Authorization=\"MUKADE_CHAT_AUTHORIZATION\",\"X-Mukade-Service-Id\"=\"MUKADE_CHAT_SERVICE_ID\"}".into(),
            ),
            ("mcp_servers.mukade.tool_timeout_sec".to_string(), "330".into()),
        ];
        for (key, value) in mcp
            .into_iter()
            .chain(chat_hooks(kit).into_iter().map(|(k, v, _)| (k, v)))
        {
            command.arg("-c").arg(format!("{key}={value}"));
        }
        command
            .env(
                "MUKADE_CHAT_AUTHORIZATION",
                format!("Bearer {}", kit.server.token),
            )
            .env("MUKADE_CHAT_SERVICE_ID", &kit.server.service_id)
            .args(&kit.args);
        eprintln!(
            "mukade: Codex runs mukade's three hooks only once they are trusted: run \
             `mukade chat trust codex` once (or trust them with /hooks in Codex); until then this \
             instance does not join the room."
        );
        Ok(Some(command))
    }

    /// Trust exactly mukade's three hooks, through Codex's own app-server: `hooks/list` names
    /// each hook with its key and content hash, and `config/value/write` records the hash under
    /// `hooks.state` in the user's `config.toml`, as `/hooks` does. No other hook is touched.
    /// Trust follows content, and the content holds this mukade executable's path.
    #[cfg(feature = "chat")]
    fn chat_trust(
        &self,
        kit: &crate::chat::adapter::Kit,
        dry_run: bool,
    ) -> Result<Option<serde_json::Value>, crate::bus::ChatError> {
        use crate::chat::adapter::{Rpc, StdioRpc};
        use serde_json::json;
        let hooks = chat_hooks(kit);
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command.arg("app-server");
        for (key, value, _) in &hooks {
            command.arg("-c").arg(format!("{key}={value}"));
        }
        let mut rpc = StdioRpc::spawn(command)?;
        rpc.call(
            "initialize",
            json!({"clientInfo": {"name": "mukade", "version": env!("CARGO_PKG_VERSION")}}),
        )?;
        rpc.notify("initialized")?;
        let cwd = std::env::current_dir().unwrap_or_default();
        let mut report = trust_hooks(&mut rpc, &hooks, &cwd, dry_run)?;
        report["exe"] = json!(kit.exe);
        Ok(Some(report))
    }

    fn user_origin(&self, raw: Option<&serde_json::Value>) -> crate::reader::origin::Origin {
        use crate::reader::origin::Origin;
        let Some(raw) = raw else {
            return Origin::Unknown;
        };
        {
            let Some(payload) = raw.get("payload") else {
                return Origin::Unknown;
            };
            if payload
                .pointer("/internal_chat_message_metadata_passthrough/content_item_metadata")
                .and_then(|v| v.as_array())
                .is_some_and(|items| {
                    items.iter().any(|item| {
                        item.pointer("/provenance/type").and_then(|v| v.as_str()) == Some("harness")
                    })
                })
            {
                return Origin::Injected("harness_context");
            }
            if payload.get("role").and_then(|v| v.as_str()) == Some("user")
                || payload.get("type").and_then(|v| v.as_str()) == Some("user_message")
            {
                Origin::Typed
            } else {
                Origin::Unknown
            }
        }
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.codex_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.codex_home
    }

    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command) {
        let variable = crate::catalog::store_env(self.id());
        super::set_store_env(command, variable, self.store_root(roots));
    }

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        super::listed_stats(self, roots)
    }

    /// A paginated thread is read whole: its base file, abandoned turns included, then its active
    /// page.
    fn read_all_branches(&self, path: &Path) -> Option<anyhow::Result<Session>> {
        Some(crate::reader::codex::read_file_with(
            path,
            crate::reader::codex::Branches::All,
        ))
    }

    fn read_all_branches_by_id(
        &self,
        id: &str,
        roots: &StoreRoots,
    ) -> Option<anyhow::Result<Session>> {
        Some(crate::reader::codex::read_with(
            id,
            roots,
            crate::reader::codex::Branches::All,
        ))
    }

    fn reads_all_branches(&self) -> bool {
        true
    }

    // `exec resume --ephemeral` still appends to the rollout it resumes; a fork does not.
    fn summary_command(
        &self,
        session: &Session,
        opts: &SummarizeOpts,
        scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        let file = scratch.join("last-message.txt");
        let mut args = vec![
            "exec".into(),
            "fork".into(),
            session.meta.id.clone(),
            "--ephemeral".into(),
            "--skip-git-repo-check".into(),
            "-c".into(),
            "sandbox_mode=\"read-only\"".into(),
            "-o".into(),
            file.display().to_string(),
        ];
        args.extend(summary::model_args(
            "-m",
            opts.model.as_deref(),
            summary::own_model(session),
            |model| vec!["-m".into(), model.id.clone()],
        ));
        summary::finish_command(session, opts, args, Some(file), Vec::new())
    }

    /// The file Codex wrote its last message to.
    fn parse_summary_reply(
        &self,
        _stdout: &str,
        output_file: Option<&str>,
    ) -> Result<Reply, String> {
        Ok(Reply {
            text: output_file.unwrap_or("").to_string(),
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

    // Measured on Codex CLI 0.172.0 against a mock provider (docs/verification/no-tools-live.md):
    // with the switches of `NO_TOOLS`, every feature Codex lists as on and not known to be
    // tool-free disabled, and every MCP server disabled, `gpt-5.1-codex` is offered no tool, but
    // the model catalog still gives `apply_patch` to `gpt-5.5`, and to a model whose catalog entry
    // turns on code mode (GPT-6, GPT-5.6) a JavaScript `exec` (nested `apply_patch` and MCP
    // resource readers), `wait` and the collaboration tools. The owner chose to run it so, marked
    // partial, rather than refuse it. Approvals go to no one (`approval_policy="never"`, the
    // reviewer the user, never the automatic one), so the read-only sandbox has the last word on
    // `apply_patch`. The caller's arguments are those of `NO_TOOLS_ARGS`: a model, a provider, an
    // effort, a feature turned off, an image, an output schema.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Partial {
            how: "-c sandbox_mode=\"read-only\", -c approval_policy=\"never\", -c \
                  approvals_reviewer=\"user\", --disable for every feature `codex features list` \
                  shows on that is not known to be tool-free (shell_tool, unified_exec, \
                  multi_agent, apps, plugins, browser_use, computer_use, ...), web_search and \
                  request_user_input off, every MCP server `codex mcp list` shows disabled",
            allowed_args: NO_TOOLS_ARGS,
            remaining: "apply_patch, which the read-only sandbox refuses to apply and no one may \
                        approve, for models whose catalog entry gives it; and with a model whose \
                        catalog entry turns on code mode (GPT-6, GPT-5.6) a JavaScript exec tool \
                        with nested apply_patch, MCP resource readers and a clock, wait, \
                        send_message_to_user_async and the collaboration tools (spawn_agent, \
                        send_message, wait_agent, list_agents, followup_task, interrupt_agent)",
        }
    }

    // `developer_instructions` is Codex's setting for instructions of the user's own: it sends
    // them to the model as a developer message, after its base instructions. A `-c` override sets
    // it for one run, and takes the place of the one in the user's configuration.
    fn system_prompt(&self) -> Option<&'static str> {
        Some("-c developer_instructions=<the text, a TOML string>")
    }

    // `exec` reads the prompt on stdin when it is `-`. A continued session is `exec resume`; an
    // ephemeral one is `exec fork --ephemeral`, because `exec resume --ephemeral` still appends
    // the turn to the rollout it resumes ("Ephemeral runs").
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(HarnessId::Codex, opts)?;
        let file = scratch.join("last-message.txt");
        let mut args = vec!["exec".to_string()];
        match (&opts.session, opts.ephemeral) {
            (Some(_), true) => args.push("fork".into()),
            (Some(_), false) => args.push("resume".into()),
            (None, _) => {}
        }
        args.extend([
            "--json".into(),
            "--skip-git-repo-check".into(),
            "-o".into(),
            file.display().to_string(),
        ]);
        if let Some(model) = &opts.model {
            args.extend(["-m".into(), model.clone()]);
        }
        if let Some(provider) = &opts.provider {
            args.extend([
                "-c".into(),
                format!("model_provider={}", toml_text(provider)),
            ]);
        }
        if let Some(effort) = &opts.effort {
            args.extend([
                "-c".into(),
                format!("model_reasoning_effort={}", toml_text(effort)),
            ]);
        }
        if opts.ephemeral {
            args.push("--ephemeral".into());
        }
        args.extend(opts.extra_args.iter().cloned());
        // After the caller's own, so that the last word on a setting is mukade's.
        if let Some(system) = opts.system_text() {
            args.extend(["-c".into(), developer_instructions(opts, system)?]);
        }
        if opts.no_tools {
            if let Some(session) = &opts.session {
                check_thread_without_agents(session, roots)?;
            }
            args.extend(NO_TOOLS.iter().map(|arg| arg.to_string()));
            for feature in features_on(opts, roots)? {
                args.extend(["--disable".into(), feature]);
            }
            for server in mcp_servers(opts, roots)? {
                args.extend(["-c".into(), format!("mcp_servers.{server}.enabled=false")]);
            }
        }
        if let Some(session) = &opts.session {
            args.push(session.clone());
        }
        args.push("-".into());
        // A continued thread's `turn.completed` counts the whole thread, the fork's too: what it
        // counted before the run is taken off.
        let counted = match &opts.session {
            None => ask::Counted::Run,
            Some(session) => {
                thread_usage(session, roots).map_or(ask::Counted::Unknown, ask::Counted::Since)
            }
        };
        Ok(AskCommand {
            program: ask::program(HarnessId::Codex, opts),
            args,
            stdin: Some(prompt.into()),
            env: Vec::new(),
            output_file: Some(file),
            files: Vec::new(),
            counted,
        })
    }

    /// The `--json` events: `thread.started` names the session, `turn.completed` counts the
    /// tokens, `turn.failed` says why a turn failed; the text is the file `-o` wrote, else the
    /// last `agent_message`. An `error` item is a warning Codex goes on after.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        output_file: Option<&str>,
        _opts: &AskOpts,
    ) -> Result<Answer, String> {
        let mut answer = Answer::default();
        let mut last_message = None;
        // A failed turn ends the run without an answer; a stream error may have been retried.
        let mut turn_failed = None;
        let mut stream_error = None;
        for event in ask::json_lines(stdout) {
            match event.get("type").and_then(Value::as_str) {
                Some("thread.started") => {
                    answer.session_id = ask::text_of(&event, "/thread_id").map(str::to_owned);
                }
                Some("item.completed")
                    if event.pointer("/item/type").and_then(Value::as_str)
                        == Some("agent_message") =>
                {
                    last_message = ask::text_of(&event, "/item/text").map(str::to_owned);
                }
                // The thread's running total: the last one counts the run.
                Some("turn.completed") => answer.usage = codex_usage(event.get("usage")),
                Some("turn.failed") => {
                    turn_failed = Some(
                        ask::text_of(&event, "/error/message")
                            .unwrap_or("the turn failed")
                            .to_string(),
                    );
                }
                Some("error") => {
                    stream_error = ask::text_of(&event, "/message").map(str::to_owned);
                }
                _ => {}
            }
        }
        if let Some(failure) = turn_failed {
            return Err(format!("Codex reported an error: {failure}"));
        }
        let written = output_file
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned);
        answer.text = match (written.or(last_message), stream_error) {
            (Some(text), _) => text,
            (None, Some(error)) => return Err(format!("Codex reported an error: {error}")),
            (None, None) => String::new(),
        };
        Ok(answer)
    }

    /// `codex debug models`: the catalog Codex itself picks from, refreshed unless offline.
    fn models(&self) -> Listing {
        Listing::Command {
            args: vec!["debug".into(), "models".into()],
            offline_args: vec!["--bundled".into()],
            offline_env: Vec::new(),
            note: Some(
                "the models of Codex's own catalog, for its OpenAI provider; a model_provider of \
                 your own (config.toml) serves the models it names"
                    .into(),
            ),
        }
    }

    /// `{"models": [{"slug", "display_name", "description", "default_reasoning_level",
    /// "supported_reasoning_levels": [{"effort"}], "context_window", "input_modalities",
    /// "visibility"}]}`.
    fn parse_models(&self, stdout: &str) -> Result<Vec<ModelInfo>, String> {
        let value: Value = serde_json::from_str(stdout.trim())
            .map_err(|error| format!("the model catalog is not JSON ({error})"))?;
        let list = value
            .get("models")
            .or(Some(&value))
            .and_then(Value::as_array)
            .ok_or_else(|| "the model catalog has no list of models".to_string())?;
        Ok(list
            .iter()
            .filter_map(|model| {
                let slug = ask::text_of(model, "/slug")?;
                let efforts: Vec<String> = model
                    .get("supported_reasoning_levels")
                    .and_then(Value::as_array)
                    .map(|levels| {
                        levels
                            .iter()
                            .filter_map(|level| ask::text_of(level, "/effort").map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default();
                Some(ModelInfo {
                    name: ask::text_of(model, "/display_name").map(str::to_owned),
                    description: ask::text_of(model, "/description").map(str::to_owned),
                    reasoning: model
                        .get("supported_reasoning_levels")
                        .and_then(Value::as_array)
                        .map(|levels| !levels.is_empty()),
                    default_effort: ask::text_of(model, "/default_reasoning_level")
                        .map(str::to_owned),
                    efforts,
                    context_window: ask::count(model.get("context_window")),
                    images: model
                        .get("input_modalities")
                        .and_then(Value::as_array)
                        .map(|kinds| kinds.iter().any(|kind| kind.as_str() == Some("image"))),
                    hidden: model
                        .get("visibility")
                        .and_then(Value::as_str)
                        .is_some_and(|visibility| visibility != "list"),
                    ..ModelInfo::named(slug)
                })
            })
            .collect())
    }
}

impl Destination for Codex {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::codex::Codex
    }

    fn protocol(&self) -> Option<Protocol> {
        Some(Protocol::OpenaiResponses)
    }

    /// Only `encrypted_content`. A Chat envelope is not kept: only one with a scalar conversion
    /// fits.
    fn payload_has_place(&self, opaque: &Opaque) -> bool {
        crate::policy::scalar_chat_payload(opaque) && opaque.encrypted.is_some()
    }

    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        super::validate_file_write(self, opts)?;
        super::refuse_held_id(opts, "Codex already has a session", |id| {
            crate::reader::codex::thread_held(&opts.roots, id)
        })
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        None
    }

    /// `model_provider` at the top level of `config.toml`. Codex names no model there.
    fn configured_model(&self, roots: &StoreRoots) -> Option<(String, Option<String>)> {
        let home = roots.codex_home.as_deref()?;
        let text = std::fs::read_to_string(home.join("config.toml")).ok()?;
        top_level_string(&text, "model_provider").map(|provider| (provider, None))
    }

    /// Codex runs PowerShell on Windows (`pwsh`, else `powershell`) and the login shell elsewhere,
    /// a POSIX one (`zsh`, `bash`, `sh`); no configuration key changes it.
    fn default_shell(&self, _roots: &StoreRoots, _cwd: Option<&Path>) -> Option<Shell> {
        Some(platform_shell(cfg!(windows)))
    }

    fn offered(&self) -> ToolSet {
        ToolSet {
            names: &[
                "exec_command",
                "write_stdin",
                "request_user_input",
                "view_image",
                "get_goal",
                "create_goal",
                "update_goal",
                "web_search",
            ],
        }
    }

    /// The pinned Codex runs commands and nothing else of the file and search tools; it searches
    /// the web server-side. The reason a call would not translate anywhere comes first.
    fn translate(
        &self,
        canonical: &CanonicalTool,
        _source_name: &str,
        input: &Value,
        dest_shell: Option<Shell>,
    ) -> Translation {
        match canonical {
            CanonicalTool::Bash | CanonicalTool::PowerShell => shell(canonical, input, dest_shell),
            CanonicalTool::Read => Translation::Text {
                why: "Codex offers no read tool",
            },
            CanonicalTool::Write => Translation::Text {
                why: "Codex offers no apply_patch here",
            },
            CanonicalTool::Edit | CanonicalTool::MultiEdit => edit(canonical, input),
            CanonicalTool::Grep => match tools::grep_call(input) {
                Ok(_) => Translation::Text {
                    why: "no grep tool offered",
                },
                Err(text) => text,
            },
            CanonicalTool::Glob => match tools::glob_input(input) {
                Ok(_) => Translation::Text {
                    why: "no glob tool offered",
                },
                Err(text) => text,
            },
            CanonicalTool::Ls => Translation::Text {
                why: "no ls tool offered",
            },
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
            CanonicalTool::Bash | CanonicalTool::PowerShell => tools::SHELL_KEYS_WITH_WORKDIR,
            _ => tools::common_keys(canonical),
        }
    }

    /// The writer writes a result's text: its other blocks are dropped and counted.
    fn flattens_result_blocks(&self) -> bool {
        true
    }

    fn image_in_result(&self, image: &Image) -> Value {
        crate::writer::codex::image_block(image)
    }
}

/// The shell Codex runs on Windows (`windows`) or elsewhere.
fn platform_shell(windows: bool) -> Shell {
    if windows {
        Shell::PowerShell
    } else {
        Shell::Posix
    }
}

/// A top-level `key = "value"` of a TOML file: before any `[table]`, the key exactly (not
/// `model_providers.x`), with a trailing `# comment` left out.
fn top_level_string(text: &str, key: &str) -> Option<String> {
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            return None;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if name.trim() != key {
            continue;
        }
        let value = value.trim();
        let value = match value.strip_prefix('"') {
            Some(quoted) => quoted.split('"').next().unwrap_or_default(),
            None => value.split('#').next().unwrap_or_default().trim(),
        };
        return Some(value.to_string()).filter(|value| !value.is_empty());
    }
    None
}

// ---------------------------------------------------------------------------------------------
// tools toward Codex

fn shell(canonical: &CanonicalTool, input: &Value, dest_shell: Option<Shell>) -> Translation {
    if let Some(text) = tools::other_dialect(canonical, dest_shell) {
        return text;
    }
    let Some(command) = tools::command_of(input) else {
        return Translation::Text { why: "no command" };
    };
    if tools::in_background(input) {
        // Codex has no background flag; it keeps a session with `write_stdin` instead.
        return tools::NO_BACKGROUND;
    }
    let mut pairs: Vec<(&str, Value)> = vec![("cmd", command)];
    if let Some(workdir) = tools::either(input, &["workdir", "cwd"]) {
        pairs.push(("workdir", workdir));
    }
    if let Some(justification) = tools::either(input, &["justification", "description"]) {
        pairs.push(("justification", justification));
    }
    // `timeout` is dropped: Codex has no timeout for exec_command and the recorded result does
    // not depend on it (tables §4.1). `yield_time_ms` is not a timeout and is not emitted.
    Translation::Call {
        name: "exec_command",
        input: tools::obj_pairs(pairs),
    }
}

fn edit(canonical: &CanonicalTool, input: &Value) -> Translation {
    match tools::edit_call(canonical, input) {
        // The patch form (tables §4.3) is not written yet: the pinned Codex of the bench does not
        // offer `apply_patch` at all, and a form no destination has accepted is not worth
        // guessing at. The call travels as text until a fixture proves it.
        Ok(EditCall::One { .. }) => Translation::Text {
            why: "Codex's apply_patch form is not written yet",
        },
        // Codex's patch is one hunk, and one result cannot be split.
        Ok(EditCall::Several { .. }) => tools::NO_MULTI_EDIT,
        Err(text) => text,
    }
}

/// Codex's counts (`turn.completed`'s `usage`, a rollout's `total_token_usage`) in mukade's words.
/// Codex counts the input as OpenAI does, the cached part and the part written to the cache
/// included: `input_tokens` is what is left of it, as every other harness reports it.
fn codex_usage(usage: Option<&Value>) -> ask::Usage {
    let field = |name: &str| ask::count(usage.and_then(|usage| usage.get(name)));
    let read = field("cached_input_tokens");
    let written = field("cache_write_input_tokens");
    ask::Usage {
        input_tokens: field("input_tokens").map(|input| {
            input
                .saturating_sub(read.unwrap_or(0))
                .saturating_sub(written.unwrap_or(0))
        }),
        output_tokens: field("output_tokens"),
        cache_read_tokens: read,
        cache_write_tokens: written,
        reasoning_tokens: field("reasoning_output_tokens"),
        cost_usd: None,
    }
}

/// What thread `session` had counted so far: the `total_token_usage` of the last `token_count` its
/// rollout holds (nothing counted when it holds none). `None` when the rollout cannot be read.
fn thread_usage(session: &str, roots: &StoreRoots) -> Option<ask::Usage> {
    let mut lookup = roots.clone();
    if lookup.codex_home.is_none() {
        lookup.codex_home = crate::catalog::store_default(HarnessId::Codex);
    }
    let rollout = crate::reader::codex::locate(session, &lookup).ok()?;
    let file = std::fs::File::open(rollout).ok()?;
    let mut total = ask::Usage::default();
    for line in std::io::BufRead::lines(std::io::BufReader::new(file)) {
        let line = line.ok()?;
        if !line.contains("\"token_count\"") {
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(usage) = row
            .pointer("/payload/info/total_token_usage")
            .filter(|_| row.pointer("/payload/type").and_then(Value::as_str) == Some("token_count"))
        {
            total = codex_usage(Some(usage));
        }
    }
    Some(total)
}

/// The switches `--no-tools` gives Codex. `exec resume` and `exec fork` take no `--sandbox`: the
/// sandbox is set as a setting, which every form of `exec` reads.
const NO_TOOLS: &[&str] = &[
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
];

/// The caller's arguments `--no-tools` takes for Codex: none of them turns a tool, a sandbox, an
/// approval or another folder on. `-c` sets only the model's own settings.
const NO_TOOLS_ARGS: &[super::AllowedArg] = &[
    super::AllowedArg::keys(
        &["-c", "--config"],
        &[
            "model",
            "model_provider",
            "model_reasoning_effort",
            "model_reasoning_summary",
            "model_verbosity",
            "model_context_window",
            "model_auto_compact_token_limit",
            "service_tier",
            "hide_agent_reasoning",
            "show_raw_agent_reasoning",
        ],
    ),
    super::AllowedArg::value(&["-m", "--model"]),
    super::AllowedArg::value(&["--disable"]),
    super::AllowedArg::value(&["-i", "--image"]),
    super::AllowedArg::value(&["--output-schema"]),
    super::AllowedArg::value(&["--local-provider"]),
    super::AllowedArg::value(&["--color"]),
    super::AllowedArg::flag(&["--oss"]),
    super::AllowedArg::flag(&["--strict-config"]),
];

/// The features `codex features list` may show on that give the model no tool: what a request is
/// made of (its content, its compression, its images), how Codex reaches the model, and what it
/// does with what a tool returns. Every other feature on is disabled for `--no-tools`, a new one
/// too, until it is known.
const TOOL_FREE_FEATURES: &[&str] = &[
    "api_key_cyber_access_programs",
    "api_key_model_discovery",
    "auth_elicitation",
    "compaction_image_budget",
    "content_item_kinds",
    "enable_request_compression",
    "fast_mode",
    "reasoning_effort_override",
    "system_proxy_fallback",
    "ultrafast_mode",
    "unbounded_connection_retries",
    "unified_image_budget",
    "untrusted_as_tool_output",
];

/// How long Codex may take to list its features.
const FEATURES_LIST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// The features `codex features list` shows on, for a run in `opts.cwd` with the stores of
/// `roots`, but those of [`TOOL_FREE_FEATURES`]: each is disabled with `--disable`. A row it
/// cannot read refuses the run, as does a name `--disable` could not take.
fn features_on(opts: &AskOpts, roots: &StoreRoots) -> Result<Vec<String>, AskError> {
    let args = ["features", "list"].map(String::from);
    let what = "list Codex's features";
    let listed = ask::preflight(
        HarnessId::Codex,
        opts,
        roots,
        &args,
        FEATURES_LIST_TIMEOUT,
        what,
    )?;
    let listed = String::from_utf8_lossy(&listed);
    let unread = |why: String| {
        AskError::new(
            ask::ErrorKind::Answer,
            format!("--no-tools could not {what} (codex features list): {why}"),
        )
    };
    let mut on = Vec::new();
    let mut rows = 0;
    for line in listed.lines().filter(|line| !line.trim().is_empty()) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (Some(name), Some(state)) = (words.first(), words.last()) else {
            continue;
        };
        if words.len() < 3 || !matches!(*state, "true" | "false") {
            return Err(unread(format!("a row it cannot read: {line:?}")));
        }
        rows += 1;
        let stage = words[1..words.len() - 1].join(" ");
        if *state == "false" || stage == "removed" || TOOL_FREE_FEATURES.contains(name) {
            continue;
        }
        let plain = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !plain {
            return Err(AskError::unsupported(format!(
                "--no-tools is refused for Codex CLI (codex): its feature {name:?} is on, and has \
                 a name mukade cannot disable with --disable"
            )));
        }
        on.push((*name).to_string());
    }
    if rows == 0 {
        return Err(unread("it listed no feature".into()));
    }
    Ok(on)
}

/// How long Codex may take to list its MCP servers.
const MCP_LIST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// The MCP servers Codex would start for a run in `opts.cwd` with the stores of `roots`, enabled
/// or not (`codex mcp list --json`): each is disabled with `-c mcp_servers.<name>.enabled=false`,
/// as no switch turns them all off (`-c mcp_servers={}` leaves them on, seen live). A name that
/// could not be written as one key of that setting is refused.
fn mcp_servers(opts: &AskOpts, roots: &StoreRoots) -> Result<Vec<String>, AskError> {
    use crate::ask::ErrorKind;
    let args = ["mcp", "list", "--json"].map(String::from);
    let stdout = ask::preflight(
        HarnessId::Codex,
        opts,
        roots,
        &args,
        MCP_LIST_TIMEOUT,
        "list Codex's MCP servers",
    )?;
    let failed = |kind, why: String| {
        AskError::new(
            kind,
            format!("--no-tools could not list Codex's MCP servers (codex mcp list --json): {why}"),
        )
    };
    let listed: Value = serde_json::from_slice(&stdout)
        .map_err(|error| failed(ErrorKind::Answer, format!("not JSON: {error}")))?;
    let Some(servers) = listed.as_array() else {
        return Err(failed(ErrorKind::Answer, "not a list".into()));
    };
    let mut names = Vec::new();
    for server in servers {
        let Some(name) = server.get("name").and_then(Value::as_str) else {
            return Err(failed(ErrorKind::Answer, "a server without a name".into()));
        };
        let plain = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !plain {
            return Err(AskError::unsupported(format!(
                "--no-tools is refused for Codex CLI (codex): its MCP server {name:?} has a name \
                 mukade cannot disable with -c mcp_servers.<name>.enabled=false"
            )));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

/// The thread `session` keeps the sub-agent tools it was started with (`multi_agent_version` in
/// its turn context, seen live: `--disable multi_agent` leaves them on in a continued thread), so
/// `--no-tools` continues only a thread whose turn contexts say `disabled`. A thread mukade cannot
/// read, or one whose turn contexts say nothing of it (another Codex), is refused too: it could
/// not say.
fn check_thread_without_agents(session: &str, roots: &StoreRoots) -> Result<(), AskError> {
    let mut lookup = roots.clone();
    if lookup.codex_home.is_none() {
        lookup.codex_home = crate::catalog::store_default(HarnessId::Codex);
    }
    let refused = |why: String| {
        AskError::unsupported(format!(
            "--no-tools is refused for Codex CLI (codex) with --session {session}: {why}"
        ))
    };
    let rollout = crate::reader::codex::locate(session, &lookup)
        .map_err(|error| refused(format!("its thread could not be read ({error})")))?;
    let file = std::fs::File::open(&rollout)
        .map_err(|error| refused(format!("{} could not be read ({error})", rollout.display())))?;
    let mut said = false;
    for line in std::io::BufRead::lines(std::io::BufReader::new(file)) {
        let line =
            line.map_err(|error| refused(format!("its thread could not be read ({error})")))?;
        if !line.contains("\"multi_agent_version\"") {
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match row
            .pointer("/payload/multi_agent_version")
            .and_then(Value::as_str)
        {
            Some("disabled") => said = true,
            Some(version) => {
                return Err(refused(format!(
                    "the thread was started with Codex's sub-agent tools ({version}), which it \
                     keeps for the whole thread; continue it without --no-tools, or ask in a new \
                     thread"
                )));
            }
            None => {}
        }
    }
    if !said {
        return Err(refused(
            "its thread does not say whether it was started without Codex's sub-agent tools, \
             which a thread keeps; continue it without --no-tools, or ask in a new thread"
                .into(),
        ));
    }
    Ok(())
}

/// The `-c` override that gives a run its system prompt. The text travels as one argument: one
/// line, whatever it holds ([`toml_line`]), no longer than a command line takes, and through a
/// batch launcher only a text the launcher passes intact.
fn developer_instructions(opts: &AskOpts, system: &str) -> Result<String, AskError> {
    let system = ask::system_inline(HarnessId::Codex, "a -c argument", system)?;
    let program = ask::program(HarnessId::Codex, opts);
    if crate::exe::is_batch(&program) && !crate::summary::batch_safe(system) {
        return Err(AskError::unsupported(format!(
            "Codex takes the system prompt as an argument, and the batch launcher {program} cannot \
             pass it intact: it must be one line of ASCII letters, digits, spaces and .,;:() ; name \
             Codex's native executable (--codex-exe)"
        )));
    }
    Ok(format!("developer_instructions={}", toml_line(system)))
}

/// A TOML basic string on one line: a line break and every other control character escaped, so
/// that the text is one argument a shell or a launcher cannot split.
fn toml_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len() + 2);
    line.push('"');
    for c in text.chars() {
        match c {
            '"' => line.push_str("\\\""),
            '\\' => line.push_str("\\\\"),
            '\n' => line.push_str("\\n"),
            '\r' => line.push_str("\\r"),
            '\t' => line.push_str("\\t"),
            c if c.is_control() => line.push_str(&format!("\\u{:04X}", c as u32)),
            c => line.push(c),
        }
    }
    line.push('"');
    line
}

/// A TOML string, quoted and escaped, for a `-c key=value` override.
fn toml_text(text: &str) -> String {
    toml_edit::Value::from(text).to_string().trim().to_string()
}

/// mukade's three chat hooks as Codex `-c` overrides: (key, TOML value, the command line). They
/// are the same for every launch, so trust given once holds. Codex on Windows runs a hook with
/// PowerShell, which needs the call operator.
#[cfg(feature = "chat")]
fn chat_hooks(kit: &crate::chat::adapter::Kit) -> Vec<(String, String, String)> {
    [
        ("hooks.SessionStart", "session-start", 30),
        ("hooks.UserPromptSubmit", "prompt", 30),
        ("hooks.Stop", "stop", kit.stop_timeout),
    ]
    .into_iter()
    .map(|(key, event, timeout)| {
        let line = if cfg!(windows) {
            kit.powershell_hook_command("codex", event)
        } else {
            kit.hook_command("codex", event)
        };
        let value = format!(
            "[{{hooks=[{{type=\"command\",command={},timeout={timeout}}}]}}]",
            toml_text(&line)
        );
        (key.to_string(), value, line)
    })
    .collect()
}

/// Trust, through Codex's own server, the hooks of `hooks` that Codex lists as session flags.
/// Every one of them must be listed, or nothing is written; one already trusted is left as it is;
/// any other hook, of the user or of a plugin, is neither read nor written.
#[cfg(feature = "chat")]
fn trust_hooks(
    rpc: &mut dyn crate::chat::adapter::Rpc,
    hooks: &[(String, String, String)],
    cwd: &std::path::Path,
    dry_run: bool,
) -> Result<Value, crate::bus::ChatError> {
    use serde_json::json;
    let ours =
        |rpc: &mut dyn crate::chat::adapter::Rpc| -> Result<Vec<Value>, crate::bus::ChatError> {
            let listed = rpc.call("hooks/list", json!({"cwds": [cwd]}))?;
            Ok(listed["data"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|entry| entry["hooks"].as_array().cloned().unwrap_or_default())
                .filter(|hook| {
                    hook["source"] == "sessionFlags"
                        && hooks
                            .iter()
                            .any(|(_, _, line)| hook["command"].as_str() == Some(line.as_str()))
                })
                .collect())
        };
    let before = ours(rpc)?;
    if before.len() != hooks.len() {
        return Err(crate::bus::ChatError {
            code: "unsupported".into(),
            message: format!(
                "Codex listed {} of mukade's {} hooks; nothing was trusted",
                before.len(),
                hooks.len()
            ),
            retryable: false,
            ack_batch_id: None,
        });
    }
    let mut wrote = false;
    for hook in &before {
        if dry_run || hook["trustStatus"] == "trusted" {
            continue;
        }
        let key = hook["key"].as_str().unwrap_or_default();
        rpc.call(
            "config/value/write",
            json!({"keyPath": "hooks.state", "mergeStrategy": "upsert",
                   "value": {key: {"trusted_hash": hook["currentHash"]}}}),
        )?;
        wrote = true;
    }
    let after = if wrote { ours(rpc)? } else { before.clone() };
    let report: Vec<Value> = before
        .iter()
        .zip(&after)
        .map(|(was, now)| {
            json!({"event": was["eventName"], "key": was["key"],
                   "before": was["trustStatus"], "after": now["trustStatus"]})
        })
        .collect();
    let trusted =
        after.len() == hooks.len() && after.iter().all(|hook| hook["trustStatus"] == "trusted");
    Ok(json!({
        "status": if dry_run { "dry_run" } else if trusted { "trusted" } else { "not_trusted" },
        "hooks": report,
    }))
}

#[cfg(all(test, feature = "chat"))]
mod trust_tests {
    use super::trust_hooks;
    use crate::bus::ChatError;
    use serde_json::{Value, json};

    /// Codex's server as far as trust goes: listed hooks, and the writes it was sent.
    struct FakeCodex {
        hooks: Vec<Value>,
        writes: Vec<Value>,
    }

    impl crate::chat::adapter::Rpc for FakeCodex {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, ChatError> {
            match method {
                "hooks/list" => Ok(json!({"data": [{"hooks": self.hooks.clone()}]})),
                "config/value/write" => {
                    for (key, state) in params["value"].as_object().unwrap() {
                        for hook in &mut self.hooks {
                            if hook["key"] == key.as_str()
                                && hook["currentHash"] == state["trusted_hash"]
                            {
                                hook["trustStatus"] = json!("trusted");
                            }
                        }
                    }
                    self.writes.push(params);
                    Ok(json!({}))
                }
                other => panic!("unexpected call {other}"),
            }
        }
    }

    fn ours() -> Vec<(String, String, String)> {
        ["start", "prompt", "stop"]
            .iter()
            .map(|event| {
                (
                    format!("hooks.{event}"),
                    String::new(),
                    format!("mukade {event}"),
                )
            })
            .collect()
    }

    fn listed(command: &str, source: &str, trust: &str, n: usize) -> Value {
        json!({"key": format!("flags:{n}"), "source": source, "command": command,
               "trustStatus": trust, "currentHash": format!("sha256:{n}"), "eventName": command})
    }

    fn codex(trust: &str) -> FakeCodex {
        let mut hooks: Vec<Value> = ["start", "prompt", "stop"]
            .iter()
            .enumerate()
            .map(|(n, event)| listed(&format!("mukade {event}"), "sessionFlags", trust, n))
            .collect();
        // A user's own hook, untrusted, and a plugin hook with mukade's command line.
        hooks.push(listed("their own", "sessionFlags", "untrusted", 7));
        hooks.push(listed("mukade stop", "plugin", "untrusted", 8));
        FakeCodex {
            hooks,
            writes: Vec::new(),
        }
    }

    #[test]
    fn trusts_each_untrusted_hook_of_mukade_with_its_listed_hash() {
        let mut fake = codex("untrusted");
        let report = trust_hooks(&mut fake, &ours(), std::path::Path::new("."), false).unwrap();
        assert_eq!(report["status"], "trusted", "{report}");
        let keys: Vec<Value> = fake.writes.iter().map(|w| w["value"].clone()).collect();
        assert_eq!(
            keys,
            vec![
                json!({"flags:0": {"trusted_hash": "sha256:0"}}),
                json!({"flags:1": {"trusted_hash": "sha256:1"}}),
                json!({"flags:2": {"trusted_hash": "sha256:2"}}),
            ]
        );
        assert!(
            fake.writes
                .iter()
                .all(|w| w["keyPath"] == "hooks.state" && w["mergeStrategy"] == "upsert")
        );
        assert_eq!(
            fake.hooks[3]["trustStatus"], "untrusted",
            "the user's own hook stays"
        );
        assert_eq!(
            fake.hooks[4]["trustStatus"], "untrusted",
            "a plugin's hook stays"
        );
        assert!(
            report["hooks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|h| h["before"] == "untrusted" && h["after"] == "trusted")
        );
    }

    #[test]
    fn a_dry_run_writes_nothing() {
        let mut fake = codex("untrusted");
        let report = trust_hooks(&mut fake, &ours(), std::path::Path::new("."), true).unwrap();
        assert_eq!(report["status"], "dry_run");
        assert!(fake.writes.is_empty());
    }

    #[test]
    fn hooks_already_trusted_are_not_written_again() {
        let mut fake = codex("trusted");
        let report = trust_hooks(&mut fake, &ours(), std::path::Path::new("."), false).unwrap();
        assert_eq!(report["status"], "trusted");
        assert!(fake.writes.is_empty());
    }

    #[test]
    fn a_hook_that_codex_does_not_list_writes_nothing() {
        let mut fake = codex("untrusted");
        fake.hooks.remove(2);
        let error = trust_hooks(&mut fake, &ours(), std::path::Path::new("."), false).unwrap_err();
        assert_eq!(error.code, "unsupported");
        assert!(fake.writes.is_empty());
    }

    #[test]
    fn a_hash_codex_refuses_reports_not_trusted() {
        let mut fake = codex("modified");
        // Codex keeps the hook as it was: the hash written is not the one it holds.
        for hook in &mut fake.hooks {
            hook["currentHash"] = json!("sha256:other");
        }
        let mut stubborn = Stubborn(fake);
        let report = trust_hooks(&mut stubborn, &ours(), std::path::Path::new("."), false).unwrap();
        assert_eq!(report["status"], "not_trusted", "{report}");
    }

    /// A Codex that accepts the writes but never changes its answer.
    struct Stubborn(FakeCodex);

    impl crate::chat::adapter::Rpc for Stubborn {
        fn call(&mut self, method: &str, params: Value) -> Result<Value, ChatError> {
            if method == "config/value/write" {
                self.0.writes.push(params);
                return Ok(json!({}));
            }
            self.0.call(method, params)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Shell, platform_shell, toml_line, top_level_string};

    /// The system prompt of a run is one line Codex reads back whole as a TOML string.
    #[test]
    fn a_text_is_one_toml_line_read_back_whole() {
        for text in [
            "plain",
            "two\nlines\r\n\tand a tab",
            "a \"quoted\" word, a back\\slash and 'single' quotes",
            "a bell \u{7}, a delete \u{7f}, a C1 \u{85} and \u{e9}\u{4e2d}",
        ] {
            let line = toml_line(text);
            assert!(!line.contains(['\n', '\r']), "{line:?}");
            let read: toml_edit::DocumentMut = format!("x = {line}").parse().unwrap();
            assert_eq!(read["x"].as_str(), Some(text), "{line:?}");
        }
    }

    #[test]
    fn codex_runs_powershell_on_windows_only() {
        assert_eq!(platform_shell(true), Shell::PowerShell);
        assert_eq!(platform_shell(false), Shell::Posix);
    }

    /// Codex's own provider is the top-level key: not a provider table's field, not a profile's,
    /// and not the comment after it.
    #[test]
    fn the_codex_provider_is_the_top_level_key_only() {
        let config = "model = \"gpt\"\nmodel_provider = \"azure\" # the work account\n\n[model_providers.azure]\nname = \"Azure\"\n";
        assert_eq!(
            top_level_string(config, "model_provider").as_deref(),
            Some("azure")
        );
        let nested = "[profiles.fast]\nmodel_provider = \"openai\"\n";
        assert_eq!(top_level_string(nested, "model_provider"), None);
        let dotted = "model_providers.azure.name = \"Azure\"\n";
        assert_eq!(top_level_string(dotted, "model_provider"), None);
    }
}
