//! Claude Code: sessions under `CLAUDE_CONFIG_DIR/projects/`.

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
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub(super) struct ClaudeCode;

/// What `--no-tools` sets, in mukade's own settings and in the run's environment: no
/// `CLAUDE_CODE_EXTRA_BODY` (a JSON object merged into every request, whose `tools` would reach the
/// model) and no advisor (a server tool Claude Code adds when `advisorModel` is set).
const NO_TOOLS_ENV: [(&str, &str); 2] = [
    ("CLAUDE_CODE_EXTRA_BODY", "{}"),
    ("CLAUDE_CODE_DISABLE_ADVISOR_TOOL", "1"),
];

/// What `--no-tools` denies in mukade's own settings. `--tools ""` takes the tools from the model,
/// but Claude Code still expands an `@path` in the prompt before the request, reading a file with
/// its Read tool and a folder with Bash (`ls`): the denial stops that, so `@~/.ssh/id_rsa` stays text.
const NO_TOOLS_DENY: [&str; 4] = ["Read", "Bash", "Glob", "Grep"];

/// Claude Code's managed (policy) settings outrank mukade's `--settings`: their `env` can give
/// the model a tool again (`CLAUDE_CODE_EXTRA_BODY`, the advisor), and a policy helper computes
/// more of them at start. With `--no-tools`, the sources mukade can read are checked, and a run
/// is refused where one of them could offer the model a tool, or where mukade cannot read one:
/// the managed settings files and their drop-ins, the registry's policy on Windows (and under
/// WSL, which reads it too), the last server-managed settings Claude Code kept, and on macOS a
/// configuration profile, which is refused whenever there is one. `config` is Claude Code's
/// folder, where it keeps the server-managed settings.
fn no_tools_policy(config: Option<&Path>) -> Result<(), AskError> {
    let refused = |why: String| {
        AskError::unsupported(format!(
            "--no-tools is refused for Claude Code (claude_code): {why}"
        ))
    };
    let mut files: Vec<PathBuf> = Vec::new();
    for folder in MANAGED_FOLDERS {
        let folder = Path::new(folder);
        files.push(folder.join("managed-settings.json"));
        let drop_ins = folder.join("managed-settings.d");
        match std::fs::read_dir(&drop_ins) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry.map_err(|error| {
                        refused(format!(
                            "its managed settings folder ({}) could not be read: {error}",
                            drop_ins.display()
                        ))
                    })?;
                    let file = entry.path();
                    if file
                        .extension()
                        .is_some_and(|extension| extension == "json")
                    {
                        files.push(file);
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(refused(format!(
                    "its managed settings folder ({}) could not be read: {error}",
                    drop_ins.display()
                )));
            }
        }
    }
    if let Some(config) = config {
        files.push(config.join("remote-settings.json"));
    }
    for file in &files {
        let text = match super::read_setup_file(file) {
            Ok(Some(text)) => text,
            Ok(None) => continue,
            Err(error) => {
                return Err(refused(format!(
                    "its policy settings ({}) could not be read: {error}",
                    file.display()
                )));
            }
        };
        let document: Value =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|error| {
                refused(format!(
                    "its policy settings ({}) are not JSON mukade can read: {error}",
                    file.display()
                ))
            })?;
        if let Some(why) = policy_tool(&document) {
            return Err(refused(format!(
                "its policy settings ({}) {why}, and outrank mukade's own",
                file.display()
            )));
        }
    }
    for profile in MANAGED_PROFILES {
        let profile = Path::new(profile);
        if std::fs::symlink_metadata(profile).is_ok() {
            return Err(refused(format!(
                "a configuration profile sets its policy ({}), which mukade does not read",
                profile.display()
            )));
        }
    }
    for key in ["HKLM", "HKCU"] {
        if let Some(why) = registry_policy(key) {
            return Err(refused(why));
        }
    }
    Ok(())
}

/// The folders of Claude Code's managed settings files. Under WSL, Claude Code reads Windows's
/// too.
const MANAGED_FOLDERS: &[&str] = if cfg!(windows) {
    &["C:\\Program Files\\ClaudeCode"]
} else if cfg!(target_os = "macos") {
    &["/Library/Application Support/ClaudeCode"]
} else {
    &["/etc/claude-code", "/mnt/c/Program Files/ClaudeCode"]
};

/// Claude Code's macOS configuration profiles (MDM), which mukade does not read.
const MANAGED_PROFILES: &[&str] = if cfg!(target_os = "macos") {
    &["/Library/Managed Preferences/com.anthropic.claudecode.plist"]
} else {
    &[]
};

/// What in a policy document could offer the model a tool, in words: an `env` (anywhere in it)
/// whose `CLAUDE_CODE_EXTRA_BODY` is more than an empty object or whose
/// `CLAUDE_CODE_DISABLE_ADVISOR_TOOL` is not on, or a policy helper. `None` for a document that
/// does neither.
fn policy_tool(value: &Value) -> Option<String> {
    match value {
        Value::Object(fields) => fields.iter().find_map(|(name, field)| match name.as_str() {
            "policyHelper" | "policyHelpers" if !field.is_null() => Some(format!(
                "start a policy helper ({name}), whose settings mukade cannot see before the run"
            )),
            "env" if field.is_object() => field.as_object()?.iter().find_map(|(name, value)| {
                let text = value.as_str();
                match name.to_ascii_uppercase().as_str() {
                    "CLAUDE_CODE_EXTRA_BODY"
                        if text
                            .and_then(|text| serde_json::from_str::<Value>(text).ok())
                            .and_then(|body| body.as_object().map(serde_json::Map::is_empty))
                            != Some(true) =>
                    {
                        Some(format!(
                            "set {name} in env, which is merged into each request and could \
                             offer the model a tool"
                        ))
                    }
                    "CLAUDE_CODE_DISABLE_ADVISOR_TOOL"
                        if !text.is_some_and(|text| {
                            ["1", "true", "yes", "on"]
                                .contains(&text.trim().to_ascii_lowercase().as_str())
                        }) =>
                    {
                        Some(format!(
                            "set {name} in env to {value}, which lets Claude Code offer the \
                             model its advisor tool"
                        ))
                    }
                    _ => None,
                }
            }),
            _ => policy_tool(field),
        }),
        Value::Array(items) => items.iter().find_map(policy_tool),
        _ => None,
    }
}

/// Why the registry's policy for Claude Code under `key` (`HKLM` or `HKCU`) refuses `--no-tools`,
/// read as Claude Code reads it: `reg query <key>\SOFTWARE\Policies\ClaudeCode /v Settings`, on
/// Windows and under WSL. `None` where it is not set, or where there is no registry.
fn registry_policy(key: &str) -> Option<String> {
    let program = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("System32").join("reg.exe")
    } else {
        let wsl = PathBuf::from("/mnt/c/Windows/System32/reg.exe");
        if !wsl.is_file() {
            return None;
        }
        wsl
    };
    let path = format!("{key}\\SOFTWARE\\Policies\\ClaudeCode");
    let mut command = std::process::Command::new(&program);
    command.args(["query", &path, "/v", "Settings"]);
    let shown = format!("{} query {path} /v Settings", program.display());
    let finished =
        match crate::exe::run_stoppable(&mut command, None, std::time::Duration::from_secs(10)) {
            Ok(finished) => finished,
            Err(error) => {
                return Some(format!(
                    "its registry policy could not be read ({shown}): {error}"
                ));
            }
        };
    match finished.status.and_then(|status| status.code()) {
        // Not set, or not readable by this user: Claude Code, run by the same user, reads nothing
        // there either.
        Some(1) => None,
        Some(0) => {
            let document = registry_settings(&String::from_utf8_lossy(&finished.stdout));
            match document.as_ref().map(policy_tool) {
                Some(None) => None,
                Some(Some(why)) => Some(format!(
                    "its registry policy ({path}) {why}, and outranks mukade's own"
                )),
                None => Some(format!(
                    "its registry policy ({path}) is not JSON mukade can read"
                )),
            }
        }
        _ => Some(format!(
            "its registry policy could not be read ({shown}): {}",
            if finished.status.is_none() {
                "it did not finish".to_string()
            } else {
                String::from_utf8_lossy(&finished.stderr).trim().to_string()
            }
        )),
    }
}

/// The JSON document of the `Settings` value in what `reg query ... /v Settings` prints: the
/// rest of its line after the type (`    Settings    REG_SZ    {...}`).
fn registry_settings(output: &str) -> Option<Value> {
    output.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("Settings")?;
        let rest = rest.trim_start().strip_prefix("REG_")?;
        let (_, data) = rest.split_once(char::is_whitespace)?;
        serde_json::from_str(data.trim()).ok()
    })
}

impl Harness for ClaudeCode {
    fn id(&self) -> HarnessId {
        HarnessId::ClaudeCode
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::claude_code::ClaudeCode
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    /// Claude Code's models are Anthropic's: its rows carry `message.model` and no provider.
    fn sole_provider(&self) -> Option<&'static str> {
        Some("anthropic")
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::claude_code::read_file(path)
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
        // With `CLAUDE_CONFIG_DIR` the user file moves into that folder.
        let path = folder("CLAUDE_CONFIG_DIR")
            .or_else(|| vars.home.clone())?
            .join(".claude.json");
        Some(crate::chat::connect::Target {
            path,
            format: crate::chat::connect::Format::Json,
            tables: vec!["mcpServers"],
            entry: serde_json::json!({"type": "http", "url": server.endpoint, "headers": server.headers()}),
        })
    }

    /// Claude Code's hook output: extra context at session start and at each prompt; at a stop,
    /// `decision: block` with the reason, which Claude Code takes as what to do next.
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        crate::chat::adapter::hook_json(event, delivery)
    }

    /// A plugin for one session (`claude --plugin-dir`): its hooks call `mukade chat hook` and
    /// its MCP entry names the running service. The user's own settings are not touched.
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let hook = |event: &str, timeout: u64| {
            serde_json::json!([{"hooks": [{"type": "command", "timeout": timeout,
                "command": kit.hook_command("claude_code", event)}]}])
        };
        let hooks = serde_json::json!({"hooks": {
            "SessionStart": hook("session-start", 30),
            "UserPromptSubmit": hook("prompt", 30),
            "Stop": hook("stop", kit.stop_timeout),
        }});
        let manifest = serde_json::json!({"name": "mukade", "version": env!("CARGO_PKG_VERSION"),
            "description": "Membership of a mukade chat room for this session"});
        let mcp = serde_json::json!({"mcpServers": {"mukade": {"type": "http",
            "url": kit.server.endpoint, "headers": kit.server.headers()}}});
        kit.write(
            ".claude-plugin/plugin.json",
            manifest.to_string().as_bytes(),
        )?;
        kit.write("hooks/hooks.json", hooks.to_string().as_bytes())?;
        kit.write(".mcp.json", mcp.to_string().as_bytes())?;
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command.arg("--plugin-dir").arg(&kit.folder).args(&kit.args);
        Ok(Some(command))
    }

    fn user_origin(&self, raw: Option<&serde_json::Value>) -> crate::reader::origin::Origin {
        use crate::reader::origin::Origin;
        let Some(raw) = raw else {
            return Origin::Typed;
        };
        {
            if raw.get("isMeta").and_then(|v| v.as_bool()) == Some(true) {
                Origin::Injected("expanded_command")
            } else if raw.get("type").and_then(|v| v.as_str()) == Some("user") {
                Origin::Typed
            } else {
                Origin::Unknown
            }
        }
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.claude_config_dir.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.claude_config_dir
    }

    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command) {
        let variable = crate::catalog::store_env(self.id());
        super::set_store_env(command, variable, self.store_root(roots));
    }

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        super::listed_stats(self, roots)
    }

    /// `claude --resume` takes a session's own id; a subagent's is `<parent-id>.<agentId>`.
    fn resume_refusal(&self, info: &crate::reader::SessionInfo) -> Option<String> {
        info.parent_kind
            .as_ref()
            .map(|_| subagent_not_resumed(&info.id, info.parent.as_deref()))
    }

    /// A subagent is reached through the session that holds it: `<parent-id>.<agentId>` is no id
    /// `claude --resume` takes.
    fn refused_resume_command(&self, info: &crate::reader::SessionInfo, exe: &str) -> Vec<String> {
        use crate::model::ParentKind;
        match (&info.parent_kind, info.parent.as_deref()) {
            (Some(ParentKind::Spawn { .. }), Some(parent)) => {
                crate::catalog::interactive_resume(self.id(), exe, parent, None)
            }
            (Some(ParentKind::Spawn { .. }), None) => Vec::new(),
            _ => crate::catalog::resume(
                self.id(),
                exe,
                &info.id,
                Some(std::path::Path::new(&info.path)),
            ),
        }
    }

    // `--tools` takes several values: before `--resume`, so it cannot swallow the prompt.
    fn summary_command(
        &self,
        session: &Session,
        opts: &SummarizeOpts,
        _scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        if session.meta.parent_kind.is_some() {
            return Err(HopError::Unsupported(format!(
                "--compaction summary of {}",
                subagent_not_resumed(&session.meta.id, session.meta.parent.as_deref())
            )));
        }
        let mut args: Vec<String> = [
            "-p",
            "--tools",
            "",
            "--resume",
            &session.meta.id,
            "--no-session-persistence",
            "--output-format",
            "json",
        ]
        .map(String::from)
        .to_vec();
        args.extend(summary::model_args(
            "--model",
            opts.model.as_deref(),
            summary::own_model(session),
            |model| vec!["--model".into(), model.id.clone()],
        ));
        summary::finish_command(session, opts, args, None, Vec::new())
    }

    /// The JSON `result`, read from the last line that parses.
    fn parse_summary_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
    ) -> Result<Reply, String> {
        let result: Value = stdout
            .lines()
            .rev()
            .find_map(|line| serde_json::from_str(line.trim()).ok())
            .or_else(|| serde_json::from_str(stdout.trim()).ok())
            .ok_or_else(|| "Claude Code printed no JSON result".to_string())?;
        let subtype = result.get("subtype").and_then(Value::as_str).unwrap_or("");
        let text = result.get("result").and_then(Value::as_str).unwrap_or("");
        if result.get("is_error").and_then(Value::as_bool) == Some(true) || subtype != "success" {
            return Err(format!(
                "Claude Code answered with an error ({}): {}",
                if subtype.is_empty() {
                    "no subtype"
                } else {
                    subtype
                },
                text.trim()
            ));
        }
        let usage = json!({
            "total_cost_usd": result.get("total_cost_usd"),
            "usage": result.get("usage"),
            "modelUsage": result.get("modelUsage"),
        });
        Ok(Reply {
            text: text.to_string(),
            usage: Some(usage.to_string()),
            fork: None,
        })
    }

    fn can_ask(&self) -> bool {
        true
    }

    fn can_ask_ephemeral(&self) -> bool {
        true
    }

    // `--tools ""` takes every built-in tool away, and `--strict-mcp-config` with no
    // `--mcp-config` every MCP server's (the user's, a project's, a plugin's). Two variables add
    // tools that `--tools ""` leaves: `CLAUDE_CODE_EXTRA_BODY` is merged into every request (its
    // `tools` go to the model, a server-side web search among them), and the advisor is a server
    // tool. Settings `env` sets either, from the user's or a project's settings, over the
    // environment: mukade's own `--settings` outranks both and sets them to nothing. Managed
    // settings outrank mukade's: those it can read are checked before the run
    // (`no_tools_policy`). The caller's
    // arguments are those of the prompt, the model and the budget: an agent of its own
    // (`--agents`), a settings file or a stream of input could each start an MCP server, and
    // `--json-schema` offers the model a StructuredOutput tool.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Supported {
            how: "--strict-mcp-config --tools \"\" --settings <CLAUDE_CODE_EXTRA_BODY={}, \
                  CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1>, and no managed settings that give a tool back",
            allowed_args: const {
                &[
                    super::AllowedArg::value(&["--append-system-prompt"]),
                    super::AllowedArg::value(&["--system-prompt"]),
                    super::AllowedArg::value(&["--fallback-model"]),
                    super::AllowedArg::value(&["--max-budget-usd"]),
                    super::AllowedArg::value(&["--effort"]),
                    super::AllowedArg::value(&["-n", "--name"]),
                    super::AllowedArg::flag(&["--exclude-dynamic-system-prompt-sections"]),
                    super::AllowedArg::flag(&["--disable-slash-commands"]),
                    super::AllowedArg::flag(&["--no-session-persistence"]),
                ]
            },
        }
    }

    // Print mode adds a file of instructions after its own system prompt: a file's name is all
    // a launcher has to pass, whatever the text holds.
    fn system_prompt(&self) -> Option<&'static str> {
        Some("--append-system-prompt-file <a file of the run>")
    }

    // Print mode reads the prompt on stdin. `--tools` takes several values: it goes first, so it
    // cannot swallow an option that follows.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(HarnessId::ClaudeCode, opts)?;
        ask::system_argument_twice(
            HarnessId::ClaudeCode,
            opts,
            &["--append-system-prompt", "--append-system-prompt-file"],
        )?;
        if opts.provider.is_some() {
            return Err(AskError::unsupported(
                "Claude Code takes no provider on its command line: it chooses one from its \
                 environment (CLAUDE_CODE_USE_BEDROCK, CLAUDE_CODE_USE_VERTEX, \
                 CLAUDE_CODE_USE_FOUNDRY, ANTHROPIC_BASE_URL); set it there",
            ));
        }
        let mut args = vec!["-p".to_string()];
        let mut env = Vec::new();
        let mut files = Vec::new();
        // `--tools ""` takes the built-in tools away; the tools of MCP servers (the user's, a
        // project's, a plugin's) go with `--strict-mcp-config` and no `--mcp-config`. The
        // variables that add tools of their own are emptied in mukade's settings, which outrank
        // the user's and a project's, and in the environment. Before `--tools`, which takes every
        // word after it. The settings are a file: no launcher can mangle a file's name.
        if opts.no_tools {
            // Claude Code's folder, where it keeps the server-managed settings; a relative one is
            // the folder it runs in.
            let config = roots
                .claude_config_dir
                .clone()
                .or_else(|| {
                    crate::catalog::config_root(HarnessId::ClaudeCode).map(|(path, _)| path)
                })
                .map(|config| match &opts.cwd {
                    Some(cwd) if config.is_relative() => cwd.join(config),
                    _ => config,
                });
            no_tools_policy(config.as_deref())?;
            let settings = scratch.join("no-tools.settings.json");
            let variables: serde_json::Map<String, Value> = NO_TOOLS_ENV
                .iter()
                .map(|(name, value)| (name.to_string(), Value::from(*value)))
                .collect();
            files.push((
                settings.clone(),
                json!({"env": variables, "permissions": {"deny": NO_TOOLS_DENY}}).to_string(),
            ));
            env.extend(NO_TOOLS_ENV.map(|(name, value)| (name.into(), value.into())));
            args.extend([
                "--strict-mcp-config".into(),
                "--settings".into(),
                settings.display().to_string(),
                "--tools".into(),
                String::new(),
            ]);
        }
        args.extend(["--output-format".into(), "json".into()]);
        if let Some(model) = &opts.model {
            args.extend(["--model".into(), model.clone()]);
        }
        if let Some(effort) = &opts.effort {
            args.extend(["--effort".into(), effort.clone()]);
        }
        if let Some(session) = &opts.session {
            args.extend(["--resume".into(), session.clone()]);
        }
        // With `--resume`, the transcript it continues stays byte-identical too.
        if opts.ephemeral {
            args.push("--no-session-persistence".into());
        }
        if let Some(system) = opts.system_text() {
            let file = scratch.join(ask::SYSTEM_FILE);
            files.push((file.clone(), system.to_string()));
            args.extend([
                "--append-system-prompt-file".into(),
                file.display().to_string(),
            ]);
        }
        args.extend(opts.extra_args.iter().cloned());
        Ok(AskCommand {
            program: ask::program(HarnessId::ClaudeCode, opts),
            args,
            stdin: Some(prompt.into()),
            env,
            output_file: None,
            files,
            counted: ask::Counted::Run,
        })
    }

    /// The JSON result: `result`, `session_id`, `usage`, `total_cost_usd`, and `modelUsage`,
    /// whose model with the most output tokens is the one that answered.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
        opts: &AskOpts,
    ) -> Result<Answer, String> {
        let result = stdout
            .lines()
            .rev()
            .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
            .find(|value| value.get("type").and_then(Value::as_str) == Some("result"))
            .or_else(|| serde_json::from_str::<Value>(stdout.trim()).ok())
            .ok_or_else(|| "Claude Code printed no JSON result".to_string())?;
        let subtype = result.get("subtype").and_then(Value::as_str).unwrap_or("");
        if result.get("is_error").and_then(Value::as_bool) == Some(true) || subtype != "success" {
            let errors = result
                .get("errors")
                .and_then(Value::as_array)
                .map(|errors| {
                    errors
                        .iter()
                        .map(|error| {
                            error
                                .as_str()
                                .map_or_else(|| error.to_string(), str::to_owned)
                        })
                        .collect::<Vec<_>>()
                        .join("; ")
                })
                .filter(|errors| !errors.is_empty());
            let said = ask::text_of(&result, "/result")
                .map(str::to_owned)
                .or(errors)
                .unwrap_or_else(|| "no message".into());
            // An API error is `is_error` with the subtype `success` (seen live): the subtype is
            // named only when it says more.
            return Err(match subtype {
                "" | "success" => format!("Claude Code answered with an error: {said}"),
                subtype => format!("Claude Code answered with an error ({subtype}): {said}"),
            });
        }
        let usage = result.get("usage");
        let field = |name: &str| ask::count(usage.and_then(|usage| usage.get(name)));
        // `usage` is the run's; `total_cost_usd` and `modelUsage` count the whole session when
        // Claude Code resumes one (it restores them, seen live on 2.1.332): for a continued session
        // the cost is left out, and the model is named only when the session has known one.
        let continued = opts.session.is_some();
        let models = result.get("modelUsage").and_then(Value::as_object);
        let model = models
            .filter(|models| !continued || models.len() == 1)
            .and_then(|models| {
                // A side model (a small one for a background step) can read more; the answer's
                // model wrote the most.
                models
                    .iter()
                    .max_by_key(|(_, counts)| {
                        counts
                            .get("outputTokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    })
                    .map(|(name, _)| name.clone())
            });
        Ok(Answer {
            text: ask::text_of(&result, "/result").unwrap_or("").to_string(),
            session_id: ask::text_of(&result, "/session_id").map(str::to_owned),
            model,
            provider: None,
            usage: ask::Usage {
                input_tokens: field("input_tokens"),
                output_tokens: field("output_tokens"),
                cache_read_tokens: field("cache_read_input_tokens"),
                cache_write_tokens: field("cache_creation_input_tokens"),
                reasoning_tokens: ask::count(
                    usage.and_then(|usage| usage.pointer("/output_tokens_details/thinking_tokens")),
                ),
                cost_usd: ask::cost(result.get("total_cost_usd")).filter(|_| !continued),
            },
        })
    }

    /// Claude Code has no command that lists models: the aliases it documents, from the catalog.
    fn models(&self) -> Listing {
        const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
        let alias = |id: &str, description: &str| ModelInfo {
            description: Some(description.into()),
            efforts: EFFORTS.map(String::from).to_vec(),
            alias: true,
            ..ModelInfo::named(id)
        };
        Listing::Catalog {
            models: vec![
                alias(
                    "default",
                    "the model the account or the settings make the default",
                ),
                alias("best", "the most capable model the account can use"),
                alias("fable", "the latest Fable model"),
                alias("opus", "the latest Opus model"),
                alias("sonnet", "the latest Sonnet model"),
                alias("haiku", "the latest Haiku model"),
                alias(
                    "opus[1m]",
                    "the latest Opus model with a one-million-token context",
                ),
                alias(
                    "sonnet[1m]",
                    "the latest Sonnet model with a one-million-token context",
                ),
                alias(
                    "opusplan",
                    "Opus while planning, Sonnet while carrying the plan out",
                ),
            ],
            note: "Claude Code has no command that lists models: these are the aliases it \
                   documents, each mapped to a model by Claude Code itself. A full model name \
                   (claude-sonnet-5-5) is taken too. The efforts are those of --effort."
                .into(),
        }
    }
}

impl Destination for ClaudeCode {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::claude_code::ClaudeCode
    }

    fn protocol(&self) -> Option<Protocol> {
        Some(Protocol::AnthropicMessages)
    }

    /// A signature is written as `thinking`, an encrypted payload as `redacted_thinking`. A Chat
    /// envelope is not kept: only one with a scalar conversion fits.
    fn payload_has_place(&self, opaque: &Opaque) -> bool {
        crate::policy::scalar_chat_payload(opaque)
            && (opaque.signature.is_some() || opaque.encrypted.is_some())
    }

    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        if opts.subagents.of.is_none() {
            super::validate_file_write(self, opts)?;
            return super::refuse_held_id(opts, "Claude Code already has a session", |id| {
                Ok(crate::reader::claude_code::transcript_of(&opts.roots, id)?
                    .map(|file| file.display().to_string()))
            });
        }
        // A subagent's id is `<parent uuid>.<agent id>`; the rest of the rules are a session's.
        let id = opts.dest_id.as_deref().unwrap_or_default();
        let (root, _) = id
            .split_once('.')
            .filter(|(_, agent)| {
                !agent.is_empty()
                    && agent
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            })
            .ok_or_else(|| anyhow::anyhow!("invalid destination subagent ID"))?;
        let mut plain = opts.clone();
        plain.dest_id = Some(root.to_string());
        plain.dest_path = None;
        super::validate_file_write(self, &plain)
    }

    /// `<parent>/subagents/agent-<agentId>.jsonl` and its meta.json.
    fn links_children(&self) -> bool {
        true
    }

    /// A fork's copied rows carry `forkedFrom`, as `/branch` writes them.
    fn links_forks(&self) -> bool {
        true
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        None
    }

    fn offered(&self) -> ToolSet {
        ToolSet { names: PINNED }
    }

    /// The pinned list, plus `PowerShell` where this installation runs it.
    fn offered_in(&self, roots: &StoreRoots, cwd: Option<&Path>) -> ToolSet {
        let var = std::env::var(POWERSHELL_VAR).ok();
        offered_for(var.as_deref(), roots, cwd)
    }

    /// Claude offers both shells and runs either, whatever the session's shell.
    fn translate(
        &self,
        canonical: &CanonicalTool,
        source_name: &str,
        input: &Value,
        _dest_shell: Option<Shell>,
    ) -> Translation {
        match canonical {
            // A PowerShell call needs the PowerShell tool.
            CanonicalTool::Bash => shell(input, "Bash"),
            CanonicalTool::PowerShell => shell(input, "PowerShell"),
            CanonicalTool::Read => read(input),
            CanonicalTool::Write => write(input),
            CanonicalTool::Edit | CanonicalTool::MultiEdit => edit(canonical, input),
            CanonicalTool::Grep => grep(source_name, input),
            CanonicalTool::Glob => match tools::glob_input(input) {
                Ok(input) => Translation::Call {
                    name: "Glob",
                    input,
                },
                Err(text) => text,
            },
            CanonicalTool::Ls => Translation::Text {
                why: "no ls tool offered",
            },
            CanonicalTool::WebFetch => web_fetch(input),
            CanonicalTool::WebSearch => web_search(input),
            _ => tools::OTHER_CAPABILITY,
        }
    }

    fn accepted_keys(&self, canonical: &CanonicalTool) -> &'static [&'static str] {
        match canonical {
            CanonicalTool::Read => &[
                "file_path",
                "path",
                "offset",
                "limit",
                "pages",
                "allow_large",
            ],
            CanonicalTool::Grep => &[
                "pattern",
                "path",
                "glob",
                "include",
                "type",
                "output_mode",
                "-i",
                "ignoreCase",
                "caseSensitive",
                "-n",
                "-A",
                "-B",
                "-C",
                "context",
                "head_limit",
                "limit",
                "offset",
                "multiline",
            ],
            CanonicalTool::WebFetch => &["url", "prompt"],
            CanonicalTool::WebSearch => &["query", "allowed_domains", "blocked_domains"],
            _ => tools::common_keys(canonical),
        }
    }

    /// The writer writes a result's text: its other blocks are dropped and counted.
    fn flattens_result_blocks(&self) -> bool {
        true
    }

    fn image_in_result(&self, image: &Image) -> Value {
        crate::writer::claude_code::image_block(image)
    }
}

// ---------------------------------------------------------------------------------------------
// the offered set

/// The tools of the pinned version, followed by `extra`.
macro_rules! claude_tools {
    ($($extra:literal),*) => {
        &[
            "Agent",
            "Bash",
            "CronCreate",
            "CronDelete",
            "CronList",
            "Edit",
            "EnterWorktree",
            "ExitWorktree",
            "Glob",
            "Grep",
            "ListAgents",
            "Monitor",
            "NotebookEdit",
            "Read",
            "ReportFindings",
            "ScheduleWakeup",
            "SendMessage",
            "Skill",
            "TaskStop",
            "WebFetch",
            "WebSearch",
            "Workflow",
            "Write",
            $($extra),*
        ]
    };
}

/// The tools the pinned Claude Code offers in the bench.
const PINNED: &[&str] = claude_tools!();

/// The same, where the installation runs its `PowerShell` tool.
const WITH_POWERSHELL: &[&str] = claude_tools!("PowerShell");

/// The variable that turns the `PowerShell` tool on (`1`) or off (`0`).
const POWERSHELL_VAR: &str = "CLAUDE_CODE_USE_POWERSHELL_TOOL";

/// The bounds of the search for an environment snapshot in the newest transcripts.
#[derive(Debug, Clone, Copy)]
struct Search {
    /// How many of the newest transcripts are examined.
    files: usize,
    /// How much of a transcript's start is read.
    head: u64,
    /// How much of a transcript's end is read.
    tail: u64,
    /// How many bytes every read of one search takes together.
    budget: u64,
    /// The `platform` a snapshot must name: this machine's.
    platform: &'static str,
}

impl Search {
    /// 20 files, their first and last 1 MiB, 40 MiB in all, this machine's platform.
    fn standard() -> Self {
        Search {
            files: 20,
            head: 1 << 20,
            tail: 1 << 20,
            budget: 40 << 20,
            platform: platform(),
        }
    }
}

/// The `platform` Claude Code records for this operating system (Node's name for it).
fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        os => os,
    }
}

/// The offered set, with `var` the process's value of [`POWERSHELL_VAR`].
fn offered_for(var: Option<&str>, roots: &StoreRoots, cwd: Option<&Path>) -> ToolSet {
    let config = roots.claude_config_dir.as_deref();
    let names = if powershell_enabled(var, config, cwd) {
        WITH_POWERSHELL
    } else {
        PINNED
    };
    ToolSet { names }
}

/// Whether the installation configured in `config` runs its `PowerShell` tool in the project
/// `cwd`; the first answer wins: the process variable `var`; the same variable under `env` in the
/// settings, nearest first; the environment snapshot of its newest transcripts. Else off.
fn powershell_enabled(var: Option<&str>, config: Option<&Path>, cwd: Option<&Path>) -> bool {
    let cwd = super::project_dir(cwd);
    let settings = [
        cwd.map(|cwd| cwd.join(".claude").join("settings.local.json")),
        cwd.map(|cwd| cwd.join(".claude").join("settings.json")),
        config.map(|config| config.join("settings.json")),
    ];
    switch(var)
        .or_else(|| {
            settings
                .into_iter()
                .flatten()
                .find_map(|file| settings_switch(&file))
        })
        .or_else(|| config.and_then(|config| transcript_evidence(config, &Search::standard())))
        .unwrap_or(false)
}

/// The variable's value read as on (`1`) or off (`0`); anything else is no answer.
fn switch(value: Option<&str>) -> Option<bool> {
    match value?.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// The variable under `env` in a settings file, as a string or a number.
fn settings_switch(file: &Path) -> Option<bool> {
    let text = std::fs::read_to_string(file).ok()?;
    let settings: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let value = settings.get("env")?.get(POWERSHELL_VAR)?;
    match value {
        Value::String(text) => switch(Some(text)),
        Value::Number(number) => switch(Some(&number.to_string())),
        _ => None,
    }
}

/// What the newest transcripts under `<config>/projects/*/` say: newest first, the first file
/// with a snapshot of this platform answers, its tail's last one over its head's; on when its
/// shell starts with `PowerShell`. A file without one passes to the next, within `search`.
fn transcript_evidence(config: &Path, search: &Search) -> Option<bool> {
    let mut left = search.budget;
    for file in newest_transcripts(&config.join("projects"), search.files) {
        let Ok(length) = std::fs::metadata(&file).map(|metadata| metadata.len()) else {
            continue;
        };
        // A file that fits in its head and its tail is read once, whole.
        let ranges = if length <= search.head + search.tail {
            vec![(0, length)]
        } else {
            vec![(length - search.tail, search.tail), (0, search.head)]
        };
        for (start, size) in ranges {
            if size > left {
                return None;
            }
            left -= size;
            let shell = read_lines(&file, start, size, length)
                .and_then(|text| snapshot_shell(&text, search.platform));
            if let Some(shell) = shell {
                return Some(shell.starts_with("PowerShell"));
            }
        }
    }
    None
}

/// The `limit` newest `.jsonl` files directly inside the project folders of `projects`, newest
/// first, kept in a heap of `limit` while the folders are listed.
fn newest_transcripts(projects: &Path, limit: usize) -> Vec<PathBuf> {
    use std::cmp::Reverse;
    let mut newest = std::collections::BinaryHeap::with_capacity(limit + 1);
    let entries = std::fs::read_dir(projects)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|project| {
            std::fs::read_dir(project.path())
                .into_iter()
                .flatten()
                .flatten()
        })
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "jsonl"));
    for entry in entries {
        let Some(modified) = entry
            .metadata()
            .ok()
            .filter(|metadata| metadata.is_file())
            .and_then(|metadata| metadata.modified().ok())
        else {
            continue;
        };
        // The heap's top is the oldest kept: it goes when one more is kept than asked.
        newest.push(Reverse((modified, entry.path())));
        if newest.len() > limit {
            newest.pop();
        }
    }
    newest
        .into_sorted_vec()
        .into_iter()
        .map(|Reverse((_, path))| path)
        .collect()
}

/// The whole lines among the `size` bytes from `start` of a file of `length` bytes: a line cut at
/// either end is left out.
fn read_lines(file: &Path, start: u64, size: u64, length: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut handle = std::fs::File::open(file).ok()?;
    handle.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    handle.take(size).read_to_end(&mut bytes).ok()?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if start + size < length {
        text.truncate(text.rfind('\n').map_or(0, |end| end + 1));
    }
    if start > 0 {
        text = text
            .split_once('\n')
            .map_or_else(String::new, |(_, rest)| rest.to_string());
    }
    Some(text)
}

/// The shell the last environment snapshot of `platform` in `text` names: a line
/// `{"type":"attachment","attachment":{"type":"environment","snapshot":{"platform":…,"shell":…}}}`.
fn snapshot_shell(text: &str, platform: &str) -> Option<String> {
    text.lines()
        .rev()
        .filter(|line| line.contains("\"environment\""))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find_map(|record| {
            let attachment = record.get("attachment")?;
            let snapshot = attachment.get("snapshot")?;
            (record.get("type")?.as_str()? == "attachment"
                && attachment.get("type")?.as_str()? == "environment"
                && snapshot.get("platform")?.as_str()? == platform)
                .then(|| snapshot.get("shell")?.as_str().map(str::to_string))
                .flatten()
        })
}

// ---------------------------------------------------------------------------------------------
// tools toward Claude Code

fn shell(input: &Value, tool: &'static str) -> Translation {
    let Some(command) = tools::command_of(input) else {
        return Translation::Text { why: "no command" };
    };
    let mut pairs: Vec<(&str, Value)> = vec![("command", command)];
    if let Some(t) = tools::arg(input, "timeout") {
        pairs.push(("timeout", t.clone()));
    }
    if let Some(d) = tools::either(input, &["description", "justification"]) {
        pairs.push(("description", d));
    }
    if tools::in_background(input) {
        pairs.push(("run_in_background", Value::Bool(true)));
    }
    if let Some(unsandboxed) = tools::arg(input, "dangerouslyDisableSandbox") {
        pairs.push(("dangerouslyDisableSandbox", unsandboxed.clone()));
    }
    Translation::Call {
        name: tool,
        input: tools::obj_pairs(pairs),
    }
}

/// Claude's own `Read`: `file_path`, not `path`.
fn read(input: &Value) -> Translation {
    let Some(path) = tools::path_of(input) else {
        return Translation::Text { why: "no path" };
    };
    let mut pairs: Vec<(&str, Value)> = vec![("file_path", path)];
    for key in ["offset", "limit", "pages", "allow_large"] {
        if let Some(v) = tools::arg(input, key) {
            pairs.push((key, v.clone()));
        }
    }
    Translation::Call {
        name: "Read",
        input: tools::obj_pairs(pairs),
    }
}

fn write(input: &Value) -> Translation {
    match tools::path_of(input) {
        Some(path) => Translation::Call {
            name: "Write",
            input: tools::obj([
                ("file_path", path),
                ("content", tools::required_content(input)),
            ]),
        },
        None => Translation::Text { why: "no path" },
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
        // Claude 2.1.311 has no MultiEdit, and one result cannot be split.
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
        name: "Edit",
        input: tools::obj_pairs(pairs),
    }
}

fn grep(source_name: &str, input: &Value) -> Translation {
    // A Claude source keeps its own call: every argument is Claude's.
    if source_name == "Grep" {
        return Translation::Call {
            name: "Grep",
            input: input.clone(),
        };
    }
    // The accepted keys are Claude's own; a translated call carries only what is written below,
    // so line context, an offset, multiline and unnumbered lines have no counterpart (tables §1.2).
    let dropped = ["-A", "-B", "offset"]
        .iter()
        .any(|key| tools::arg(input, key).is_some())
        || tools::arg(input, "multiline").and_then(Value::as_bool) == Some(true)
        || tools::arg(input, "-n").and_then(Value::as_bool) == Some(false);
    if dropped {
        return Translation::Text {
            why: "an argument has no counterpart",
        };
    }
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
    // OpenCode and Pi print the matching lines with their numbers.
    if literal.is_some() {
        return Translation::Text {
            why: "Claude's Grep has no literal search",
        };
    }
    if let Some(filter) = filter {
        pairs.push(("glob", filter));
    }
    if let Some(i) = ignore_case {
        pairs.push(("-i", Value::Bool(i)));
    }
    if let Some(context) = context {
        pairs.push(("-C", context));
    }
    if let Some(limit) = limit {
        pairs.push(("head_limit", limit));
    }
    pairs.push(("output_mode", Value::String("content".into())));
    pairs.push(("-n", Value::Bool(true)));
    Translation::Call {
        name: "Grep",
        input: tools::obj_pairs(pairs),
    }
}

/// Claude's WebFetch needs the prompt it answers.
fn web_fetch(input: &Value) -> Translation {
    let url = match tools::url_of(input) {
        Ok(url) => url,
        Err(text) => return text,
    };
    match tools::required(input, "prompt") {
        Some(prompt) => Translation::Call {
            name: "WebFetch",
            input: tools::obj([("url", url), ("prompt", prompt)]),
        },
        None => Translation::Text { why: "no prompt" },
    }
}

fn web_search(input: &Value) -> Translation {
    let query = match tools::query_of(input) {
        Ok(query) => query,
        Err(text) => return text,
    };
    let mut pairs: Vec<(&str, Value)> = vec![("query", query)];
    for key in ["allowed_domains", "blocked_domains"] {
        if let Some(v) = tools::arg(input, key) {
            pairs.push((key, v.clone()));
        }
    }
    Translation::Call {
        name: "WebSearch",
        input: tools::obj_pairs(pairs),
    }
}

/// The refusal for a Claude Code subagent: Claude Code resumes sessions, not their subagents.
fn subagent_not_resumed(id: &str, parent: Option<&str>) -> String {
    let refusal = format!(
        "Claude Code subagent session {id}: Claude Code resumes sessions, not their subagents"
    );
    match parent {
        Some(parent) => format!("{refusal}; resume {parent}"),
        None => refusal,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        PINNED, Search, WITH_POWERSHELL, offered_for, powershell_enabled, snapshot_shell,
        transcript_evidence,
    };
    use crate::roots::StoreRoots;
    use crate::scratch::Scratch;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    /// What in a policy document can give the model a tool under `--no-tools`: a request body
    /// that is more than an empty object, an advisor that is not turned off (a variable's name in
    /// any case, as Windows reads it), a policy helper; nested anywhere in the document.
    #[test]
    fn policy_settings_that_add_tools_are_found() {
        use serde_json::json;
        let found = |document: serde_json::Value| super::policy_tool(&document);
        for leaking in [
            json!({"env": {"CLAUDE_CODE_EXTRA_BODY": "{\"tools\":[]}"}}),
            json!({"env": {"CLAUDE_CODE_EXTRA_BODY": "not json"}}),
            json!({"env": {"claude_code_extra_body": "{\"x\":1}"}}),
            json!({"env": {"CLAUDE_CODE_EXTRA_BODY": 1}}),
            json!({"env": {"CLAUDE_CODE_DISABLE_ADVISOR_TOOL": "0"}}),
            json!({"env": {"CLAUDE_CODE_DISABLE_ADVISOR_TOOL": ""}}),
            json!({"env": {"CLAUDE_CODE_DISABLE_ADVISOR_TOOL": "foo"}}),
            json!({"env": {"CLAUDE_CODE_DISABLE_ADVISOR_TOOL": 1}}),
            json!({"policyHelper": {"path": "/x"}}),
            json!({"policyHelpers": {"linux": {"path": "/x"}}}),
            json!({"settings": [{"env": {"CLAUDE_CODE_EXTRA_BODY": "{\"a\":1}"}}]}),
        ] {
            assert!(found(leaking.clone()).is_some(), "{leaking}");
        }
        for quiet in [
            json!({}),
            json!({"env": {"CLAUDE_CODE_EXTRA_BODY": " {} ", "CLAUDE_CODE_DISABLE_ADVISOR_TOOL": "TRUE"}}),
            json!({"env": {"CLAUDE_CODE_DISABLE_ADVISOR_TOOL": "on", "OTHER": "1"}}),
            json!({"advisorModel": "opus", "permissions": {"deny": ["Bash"]}, "policyHelper": null}),
        ] {
            assert_eq!(found(quiet.clone()), None, "{quiet}");
        }
    }

    /// The `Settings` value of the registry's policy, as `reg query` prints it.
    #[test]
    fn the_registry_policy_is_read_from_reg_query() {
        let printed = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Policies\\ClaudeCode\r\n    Settings    REG_SZ    \
                       {\"env\": {\"CLAUDE_CODE_EXTRA_BODY\": \"{}\"}}\r\n\r\n";
        assert_eq!(
            super::registry_settings(printed),
            Some(serde_json::json!({"env": {"CLAUDE_CODE_EXTRA_BODY": "{}"}}))
        );
        assert_eq!(
            super::registry_settings("    Settings    REG_SZ    {broken\r\n"),
            None
        );
        assert_eq!(super::registry_settings(""), None);
    }

    const POWERSHELL_SHELL: &str = "PowerShell (primary); Bash tool also available for POSIX scripts — each takes its own syntax.";

    /// A scratch folder holding `config` and `work`.
    fn scratch(tag: &str) -> Scratch {
        let dir = Scratch::new(&format!("claude-powershell-{tag}"));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::create_dir_all(dir.join("work")).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A settings file whose `env` sets the variable to `value`.
    fn settings(value: &str) -> String {
        serde_json::json!({"env": {"CLAUDE_CODE_USE_POWERSHELL_TOOL": value}}).to_string()
    }

    /// The `platform` Claude Code records on the machine the tests run on.
    fn this_platform() -> &'static str {
        match std::env::consts::OS {
            "windows" => "win32",
            "macos" => "darwin",
            os => os,
        }
    }

    /// One transcript line as Claude Code records its environment snapshot on `platform`.
    fn snapshot_on(platform: &str, shell: &str) -> String {
        serde_json::json!({
            "parentUuid": "p",
            "isSidechain": false,
            "attachment": {
                "type": "environment",
                "snapshot": {"platform": platform, "shell": shell, "isGitRepo": false}
            },
            "type": "attachment",
            "uuid": "u"
        })
        .to_string()
    }

    /// [`snapshot_on`] this machine's platform.
    fn snapshot(shell: &str) -> String {
        snapshot_on(this_platform(), shell)
    }

    /// `n` lines of about 1 KB each, none a snapshot.
    fn fillers(n: usize) -> Vec<String> {
        let line = serde_json::json!({"type": "user", "message": {"content": "x".repeat(1000)}})
            .to_string();
        std::iter::repeat_n(line, n).collect()
    }

    fn user_line() -> String {
        serde_json::json!({"type": "user", "message": {"role": "user", "content": "hi"}})
            .to_string()
    }

    /// A transcript of `lines` under `<config>/projects/<project>/`, modified `age` seconds after
    /// the epoch: a larger age is a newer file.
    fn transcript(config: &Path, project: &str, name: &str, lines: &[String], age: u64) {
        let path = config.join("projects").join(project).join(name);
        put(&path, &(lines.join("\n") + "\n"));
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(age))
            .unwrap();
    }

    #[test]
    fn the_extended_list_is_the_pinned_one_plus_powershell() {
        let mut extended: Vec<&str> = WITH_POWERSHELL.to_vec();
        extended.retain(|name| *name != "PowerShell");
        assert_eq!(extended, PINNED);
        assert!(!PINNED.contains(&"PowerShell"));
        assert_eq!(WITH_POWERSHELL.len(), PINNED.len() + 1);
    }

    #[test]
    fn the_process_variable_decides_first() {
        let dir = scratch("variable");
        let (config, work) = (dir.join("config"), dir.join("work"));
        put(&work.join(".claude/settings.local.json"), &settings("1"));
        assert!(!powershell_enabled(Some("0"), Some(&config), Some(&work)));
        put(&work.join(".claude/settings.local.json"), &settings("0"));
        assert!(powershell_enabled(Some("1"), Some(&config), Some(&work)));
        // Empty, or a value other than 1 and 0, is no answer: the settings decide.
        assert!(!powershell_enabled(Some(""), Some(&config), Some(&work)));
        assert!(!powershell_enabled(Some("yes"), Some(&config), Some(&work)));
        assert!(powershell_enabled(Some("1"), None, None));
    }

    #[test]
    fn the_settings_nearest_the_project_decide_next() {
        let dir = scratch("settings");
        let (config, work) = (dir.join("config"), dir.join("work"));
        let enabled = || powershell_enabled(None, Some(&config), Some(&work));

        assert!(!enabled(), "no settings and no transcript");
        put(&config.join("settings.json"), &settings("1"));
        assert!(enabled(), "the configuration folder's settings");
        put(&work.join(".claude/settings.json"), &settings("0"));
        assert!(
            !enabled(),
            "the project's settings over the configuration's"
        );
        put(&work.join(".claude/settings.local.json"), r#"{"env":{}}"#);
        assert!(
            !enabled(),
            "a local file without the key leaves the project's"
        );
        put(&work.join(".claude/settings.local.json"), &settings("1"));
        assert!(enabled(), "the local settings over the project's");
        put(&work.join(".claude/settings.local.json"), "{ not json");
        assert!(!enabled(), "a file that does not parse says nothing");
    }

    /// A settings file saved with a byte-order mark is read like any other.
    #[test]
    fn a_settings_file_with_a_byte_order_mark_is_read() {
        let dir = scratch("bom");
        let (config, work) = (dir.join("config"), dir.join("work"));
        put(
            &config.join("settings.json"),
            &format!("\u{feff}{}", settings("1")),
        );
        assert!(powershell_enabled(None, Some(&config), Some(&work)));
    }

    /// The project's settings are read only in an absolute folder that exists: a relative one
    /// would be read against mukade's own working folder.
    #[test]
    fn a_relative_project_is_not_read() {
        let project = Scratch::in_working_dir("claude-relative");
        put(&project.join(".claude/settings.local.json"), &settings("1"));
        assert!(powershell_enabled(None, None, Some(&project)), "absolute");
        assert!(
            !powershell_enabled(None, None, Some(&project.relative())),
            "relative"
        );
    }

    #[test]
    fn the_settings_decide_before_the_transcripts() {
        let dir = scratch("settings-first");
        let (config, work) = (dir.join("config"), dir.join("work"));
        transcript(&config, "p", "a.jsonl", &[snapshot(POWERSHELL_SHELL)], 100);
        assert!(powershell_enabled(None, Some(&config), Some(&work)));
        put(&config.join("settings.json"), &settings("0"));
        assert!(!powershell_enabled(None, Some(&config), Some(&work)));
    }

    #[test]
    fn the_newest_transcript_with_a_snapshot_is_the_evidence() {
        let dir = scratch("transcripts");
        let config = dir.join("config");
        let enabled = || powershell_enabled(None, Some(&config), None);

        transcript(
            &config,
            "p1",
            "old.jsonl",
            &[snapshot(POWERSHELL_SHELL)],
            100,
        );
        assert!(enabled(), "PowerShell (primary)");
        transcript(&config, "p2", "newer.jsonl", &[snapshot("bash")], 200);
        assert!(!enabled(), "the newest transcript names bash");
        // The last snapshot of a file wins.
        transcript(
            &config,
            "p2",
            "newest.jsonl",
            &[snapshot("bash"), user_line(), snapshot("PowerShell")],
            300,
        );
        assert!(enabled(), "the newest file's last snapshot");
        // A newer file without a snapshot passes to the next one; a subagent's file below a
        // project folder is not a transcript of its own.
        transcript(&config, "p3", "plain.jsonl", &[user_line()], 400);
        transcript(
            &config,
            "p3/subagents",
            "agent.jsonl",
            &[snapshot("zsh (login shell: bash)")],
            500,
        );
        assert!(enabled(), "skipped to the newest file with a snapshot");
    }

    /// A file without a snapshot (one mukade wrote, one too short) is no answer: the newest files
    /// are examined until one answers, at most 20.
    #[test]
    fn files_without_a_snapshot_pass_to_older_ones_up_to_twenty() {
        let dir = scratch("twenty");
        let config = dir.join("config");
        transcript(
            &config,
            "p",
            "evidence.jsonl",
            &[snapshot("PowerShell")],
            100,
        );
        for age in 0..19 {
            let name = format!("plain-{age}.jsonl");
            transcript(&config, "p", &name, &[user_line()], 200 + age);
            if age == 5 {
                assert!(powershell_enabled(None, Some(&config), None), "past 6");
            }
        }
        assert!(
            powershell_enabled(None, Some(&config), None),
            "the twentieth"
        );
        transcript(&config, "p", "plain-19.jsonl", &[user_line()], 300);
        assert!(
            !powershell_enabled(None, Some(&config), None),
            "a twenty-first"
        );
    }

    /// A long session records its snapshot near its start: the head of the file is read too.
    #[test]
    fn a_snapshot_near_the_start_of_a_big_transcript_is_found() {
        let dir = scratch("head");
        let config = dir.join("config");
        transcript(&config, "p", "older.jsonl", &[snapshot("bash")], 100);
        let mut lines = vec![user_line(), snapshot(POWERSHELL_SHELL)];
        lines.extend(fillers(3000));
        transcript(&config, "p", "long.jsonl", &lines, 200);
        assert!(powershell_enabled(None, Some(&config), None));
    }

    /// The last snapshot in the last 1 MiB wins over one in the first 1 MiB; one in neither is not
    /// read.
    #[test]
    fn the_tail_is_preferred_and_the_middle_is_not_read() {
        let dir = scratch("head-tail");
        let config = dir.join("config");
        let enabled = || powershell_enabled(None, Some(&config), None);
        transcript(&config, "p", "older.jsonl", &[snapshot("PowerShell")], 100);

        let mut head_only = vec![snapshot("bash")];
        head_only.extend(fillers(2500));
        transcript(&config, "p", "newer.jsonl", &head_only, 200);
        assert!(
            !enabled(),
            "the head's bash answers; the older file is not asked"
        );

        let mut both = head_only.clone();
        both.push(snapshot("PowerShell"));
        transcript(&config, "p", "newer.jsonl", &both, 200);
        assert!(enabled(), "the tail's PowerShell over the head's bash");

        let mut middle = fillers(1200);
        middle.push(snapshot("bash"));
        middle.extend(fillers(1200));
        transcript(&config, "p", "newer.jsonl", &middle, 200);
        assert!(enabled(), "the middle is not read: the older file decides");
    }

    /// A snapshot recorded on another operating system (a configuration folder shared with WSL)
    /// is not this installation's.
    #[test]
    fn a_snapshot_of_another_platform_is_ignored() {
        let dir = scratch("platform");
        let config = dir.join("config");
        let enabled = || powershell_enabled(None, Some(&config), None);
        let other = if this_platform() == "linux" {
            "win32"
        } else {
            "linux"
        };
        transcript(&config, "p", "older.jsonl", &[snapshot("PowerShell")], 100);
        transcript(
            &config,
            "p",
            "newer.jsonl",
            &[snapshot_on(other, "bash")],
            200,
        );
        assert!(
            enabled(),
            "the newer file holds another platform's snapshot only"
        );
        let lines = [snapshot("bash"), snapshot_on(other, "PowerShell")];
        transcript(&config, "p", "newer.jsonl", &lines, 200);
        assert!(!enabled(), "the last snapshot of this platform");
    }

    /// Every byte read counts toward one budget for the whole search: a file that fits in its head
    /// and tail is read once, whole; a longer one costs its tail, then its head.
    #[test]
    fn the_read_budget_bounds_the_search() {
        let dir = scratch("budget");
        let config = dir.join("config");
        transcript(
            &config,
            "p",
            "evidence.jsonl",
            &[snapshot("PowerShell")],
            100,
        );
        for age in 0..2 {
            let name = format!("plain-{age}.jsonl");
            transcript(&config, "p", &name, &fillers(10), 200 + age);
        }
        let evidence = std::fs::metadata(config.join("projects/p/evidence.jsonl"))
            .unwrap()
            .len();
        let search = |budget| Search {
            files: 20,
            head: 1000,
            tail: 1000,
            budget,
            platform: this_platform(),
        };
        let spent = 2 * (1000 + 1000) + evidence;
        assert_eq!(transcript_evidence(&config, &search(spent)), Some(true));
        assert_eq!(transcript_evidence(&config, &search(spent - 1)), None);
    }

    #[test]
    fn a_snapshot_names_its_shell() {
        let here = this_platform();
        let text = [snapshot("bash"), user_line(), snapshot(POWERSHELL_SHELL)].join("\n");
        assert_eq!(
            snapshot_shell(&text, here).as_deref(),
            Some(POWERSHELL_SHELL)
        );
        assert_eq!(snapshot_shell(&user_line(), here), None);
        assert_eq!(snapshot_shell(&snapshot("bash"), "elsewhere"), None);
        // A partial line, as a cut read holds, is skipped.
        assert_eq!(snapshot_shell("ell\":\"x\"}}}\n", here), None);
    }

    #[test]
    fn powershell_joins_the_offered_set_when_enabled() {
        let roots = StoreRoots::default();
        assert_eq!(offered_for(Some("1"), &roots, None).names, WITH_POWERSHELL);
        assert_eq!(offered_for(None, &roots, None).names, PINNED);
    }
}
