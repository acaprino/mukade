//! Hermes Agent: sessions in `HERMES_HOME/state.db`.

use super::{Destination, Harness, InterchangeDocument, StoreStats};
use crate::ask::{self, Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Opaque, Protocol, Session};
use crate::models::Listing;
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, media::Image};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Why `--compaction summary` is refused for a Hermes session.
const NO_SUMMARY: &str = "--compaction summary is not available from a Hermes Agent session: Hermes has no run that saves nothing. `hermes chat --resume <id>` is the only way to put the session in front of its model and it appends the question and the answer to that session; without `--resume` the model cannot see the session, and no flag turns the store off. Use --compaction native or --compaction portable instead";

pub(super) struct Hermes;

/// What session `session` had counted so far, as Hermes keeps it in `state.db` (the counts its
/// `result.tokens` goes on from when the session is resumed). `None` when the row cannot be read.
fn session_usage(session: &str, roots: &StoreRoots) -> Option<ask::Usage> {
    let home = roots
        .hermes_home
        .clone()
        .or_else(|| crate::catalog::store_default(HarnessId::Hermes))?;
    let db = rusqlite::Connection::open_with_flags(
        home.join("state.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    db.busy_timeout(std::time::Duration::from_secs(2)).ok()?;
    db.query_row(
        "SELECT input_tokens, output_tokens, cache_read_tokens, cache_write_tokens \
         FROM sessions WHERE id = ?1",
        [session],
        |row| {
            let count = |at: usize| -> rusqlite::Result<Option<u64>> {
                Ok(row
                    .get::<_, Option<i64>>(at)?
                    .and_then(|count| u64::try_from(count).ok()))
            };
            Ok(ask::Usage {
                input_tokens: count(0)?,
                output_tokens: count(1)?,
                cache_read_tokens: count(2)?,
                cache_write_tokens: count(3)?,
                ..ask::Usage::default()
            })
        },
    )
    .ok()
}

impl Harness for Hermes {
    fn id(&self) -> HarnessId {
        HarnessId::Hermes
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::hermes::Hermes
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::hermes::read_file(path)
    }

    /// The plugin (`kits/hermes.py`) hands the answer over itself: context for the turn, or a
    /// message that starts the next one.
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        crate::chat::adapter::plugin_json(event, delivery)
    }

    /// Hermes runs its tools in a gateway that its sessions share, so the room cannot travel in a
    /// launch file: mukade's plugin, installed once by `mukade chat trust hermes`, reads the room
    /// from each session's own environment. A plugin that is missing, or that another mukade
    /// wrote (it names that mukade's executable), refuses the launch: an instance that never
    /// joined would look like one that had nothing to say.
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let installed = chat_home().is_some_and(|home| {
            let folder = home.join("plugins").join(CHAT_PLUGIN);
            chat_plugin(self.id(), kit).iter().all(|(name, bytes)| {
                std::fs::read(folder.join(name)).is_ok_and(|have| have == *bytes)
            })
        });
        if !installed {
            return Err(chat_refused(
                "not_installed",
                "Hermes Agent joins a room through mukade's plugin in its plugins folder, which is \
                 missing or was written by another mukade: run `mukade chat trust hermes` once, \
                 then launch again"
                    .into(),
            ));
        }
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command.args(&kit.args);
        Ok(Some(command))
    }

    /// Install mukade's plugin in `HERMES_HOME/plugins/mukade_chat` and enable it with Hermes's
    /// own commands: `plugins enable`, a grant for its wake-ups to start a turn in a gateway
    /// session (`plugins.entries.mukade_chat.allow_gateway_injection`), and the names of the
    /// room's variables added to `terminal.client_env_passthrough`, whose other names are kept.
    /// Nothing secret is written: the plugin calls this mukade with the session's data folder.
    #[cfg(feature = "chat")]
    fn chat_trust(
        &self,
        kit: &crate::chat::adapter::Kit,
        dry_run: bool,
    ) -> Result<Option<serde_json::Value>, crate::bus::ChatError> {
        use serde_json::json;
        let home = chat_home().ok_or_else(|| {
            chat_refused(
                "invalid_arguments",
                "Hermes Agent's home cannot be found: set HERMES_HOME".into(),
            )
        })?;
        let folder = home.join("plugins").join(CHAT_PLUGIN);
        let files = chat_plugin(self.id(), kit);
        let stale: Vec<&str> = files
            .iter()
            .filter(|(name, bytes)| {
                std::fs::read(folder.join(name)).ok().as_deref() != Some(bytes.as_slice())
            })
            .map(|(name, _)| *name)
            .collect();
        let exe = crate::exe::resolve(self.id(), None);
        let hermes = |args: &[&str]| hermes_command(&exe, &home, args);
        let listed = |key: &str| -> Result<Vec<String>, crate::bus::ChatError> {
            let (ok, out) = hermes(&["config", "get", key])?;
            if !ok && out.contains("not set") {
                return Ok(Vec::new());
            }
            config_list(&out).filter(|_| ok).ok_or_else(|| {
                chat_refused(
                    "invalid_arguments",
                    format!(
                        "`hermes config get {key}` printed what mukade cannot read as a list of \
                         names, so it changes nothing: {}",
                        out.trim()
                    ),
                )
            })
        };
        let enabled = listed("plugins.enabled")?
            .iter()
            .any(|name| name == CHAT_PLUGIN);
        let passthrough = listed("terminal.client_env_passthrough")?;
        let missing: Vec<&str> = CHAT_ENV
            .iter()
            .copied()
            .filter(|name| !passthrough.iter().any(|have| have == name))
            .collect();
        let report = |status: &str| {
            json!({"status": status, "harness": self.id().as_str(), "plugin": folder,
                   "written": stale, "enabled": enabled, "passthrough_added": missing,
                   "exe": kit.exe})
        };
        if dry_run {
            return Ok(Some(report("dry_run")));
        }
        for (name, bytes) in &files {
            let path = folder.join(name);
            std::fs::create_dir_all(&folder)
                .and_then(|()| std::fs::write(&path, bytes))
                .map_err(|error| {
                    chat_refused(
                        "storage_failure",
                        format!("write {}: {error}", path.display()),
                    )
                })?;
        }
        let set = |args: &[&str]| -> Result<(), crate::bus::ChatError> {
            match hermes(args)? {
                (true, _) => Ok(()),
                (false, out) => Err(chat_refused(
                    "provider_failure",
                    format!("`hermes {}` failed: {}", args.join(" "), out.trim()),
                )),
            }
        };
        if !enabled {
            set(&["plugins", "enable", CHAT_PLUGIN])?;
        }
        set(&[
            "config",
            "set",
            &format!("plugins.entries.{CHAT_PLUGIN}.allow_gateway_injection"),
            "true",
        ])?;
        if !missing.is_empty() {
            let names: Vec<&str> = passthrough
                .iter()
                .map(String::as_str)
                .chain(missing.iter().copied())
                .collect();
            set(&[
                "config",
                "set",
                "terminal.client_env_passthrough",
                &format!("[{}]", names.join(",")),
            ])?;
        }
        Ok(Some(report("trusted")))
    }

    /// A listing names the store's `state.db`, which holds every session: read the bound one by id.
    fn read_bound(&self, path: &Path, id: &str) -> anyhow::Result<Session> {
        crate::reader::hermes::read_bound(path, id)
    }

    /// A `user` row Hermes did not mark as its own scaffolding is what the person typed.
    fn user_origin(&self, raw: Option<&Value>) -> crate::reader::origin::Origin {
        raw.map_or(crate::reader::origin::Origin::Unknown, |row| {
            crate::reader::hermes::user_origin(row)
        })
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.hermes_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.hermes_home
    }

    fn store_database(&self, roots: &StoreRoots) -> Option<PathBuf> {
        roots.hermes_state_db()
    }

    fn apply_store_env(&self, roots: &StoreRoots, command: &mut std::process::Command) {
        let variable = crate::catalog::store_env(self.id());
        super::set_store_env(command, variable, self.store_root(roots));
    }

    /// Hermes records a subagent's and a branch's parent in the child's own row.
    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        let counted = match roots.hermes_state_db() {
            Some(db) => crate::reader::hermes::store_counts(&db),
            None => Err(anyhow::anyhow!("no Hermes state.db to count")),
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

    /// Refused: Hermes has no run that saves nothing. `hermes chat --resume <id>` is the only way
    /// to put the session in front of its model, and the turn is appended to that session; a run
    /// without `--resume` cannot see it, and no flag turns the store off.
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
        Err("Hermes Agent has no summary run".into())
    }

    fn can_ask(&self) -> bool {
        true
    }

    // `--toolsets` with no toolset enables none: the model is offered no tool, the MCP servers'
    // and the plugins' included. Another `-t` would enable some again, and argparse reads an
    // option by any prefix of its name (`--tool`), with its value attached (`-tweb`), or inside a
    // cluster of short ones (`-Qtweb`): the caller's arguments are only those named whole below,
    // and mukade's `--toolsets=` comes after them.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Supported {
            how: "--toolsets= (no toolset)",
            allowed_args: const {
                &[
                    super::AllowedArg::value(&["-m", "--model"]),
                    super::AllowedArg::value(&["--provider"]),
                    super::AllowedArg::value(&["--base-url"]),
                    super::AllowedArg::value(&["--api-key"]),
                    super::AllowedArg::value(&["--reasoning"]),
                    super::AllowedArg::value(&["--image"]),
                    super::AllowedArg::value(&["--max-turns"]),
                    super::AllowedArg::value(&["--run-budget"]),
                    super::AllowedArg::value(&["--source"]),
                    super::AllowedArg::flag(&["-v", "--verbose"]),
                    super::AllowedArg::flag(&["--ignore-rules"]),
                    super::AllowedArg::flag(&["--pass-session-id"]),
                ]
            },
        }
    }

    // One turn that exits (`--oneshot`), the query read from stdin (`--query-file -`), the
    // events as JSON lines. Every run is kept as a session: no flag turns that off.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        _scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(HarnessId::Hermes, opts)?;
        if opts.ephemeral {
            return Err(AskError::unsupported(
                "Hermes keeps every run as a session, and no flag turns that off",
            ));
        }
        let mut args: Vec<String> = [
            "chat",
            "-Q",
            "--oneshot",
            "--query-file",
            "-",
            "--format",
            "stream-json",
        ]
        .map(String::from)
        .to_vec();
        if let Some(model) = &opts.model {
            args.extend(["-m".into(), model.clone()]);
        }
        if let Some(provider) = &opts.provider {
            args.extend(["--provider".into(), provider.clone()]);
        }
        if let Some(effort) = &opts.effort {
            args.extend(["--reasoning".into(), effort.clone()]);
        }
        if let Some(session) = &opts.session {
            args.extend(["--resume".into(), session.clone()]);
        }
        args.extend(opts.extra_args.iter().cloned());
        // No toolset: one word, so no launcher drops an empty argument. After the caller's own,
        // so that the last word on the toolsets is mukade's.
        if opts.no_tools {
            args.push("--toolsets=".into());
        }
        // A resumed session's `result.tokens` counts the whole session: what it counted before
        // the run is taken off.
        let counted = match &opts.session {
            None => ask::Counted::Run,
            Some(session) => {
                session_usage(session, roots).map_or(ask::Counted::Unknown, ask::Counted::Since)
            }
        };
        Ok(AskCommand {
            program: ask::program(HarnessId::Hermes, opts),
            args,
            stdin: Some(prompt.into()),
            env: Vec::new(),
            output_file: None,
            files: Vec::new(),
            counted,
        })
    }

    /// `system/init` names the model; `result` the session, the text, the tokens and whether the
    /// run failed. Lines that are not JSON (`Session: …`) are skipped.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
        _opts: &AskOpts,
    ) -> Result<Answer, String> {
        let mut answer = Answer::default();
        let mut texts = Vec::new();
        let mut result = None;
        for event in ask::json_lines(stdout) {
            match event.get("type").and_then(Value::as_str) {
                Some("system") => {
                    answer.model = ask::text_of(&event, "/model").map(str::to_owned);
                }
                Some("text") => {
                    if let Some(text) = ask::text_of(&event, "/text") {
                        texts.push(text.to_string());
                    }
                }
                Some("result") => result = Some(event),
                _ => {}
            }
        }
        let result = result.ok_or_else(|| "Hermes printed no result".to_string())?;
        if let Some(error) = result
            .get("error")
            .filter(|error| !error.is_null() && error.as_str() != Some(""))
        {
            return Err(format!(
                "Hermes reported an error: {}",
                error
                    .as_str()
                    .map_or_else(|| error.to_string(), str::to_owned)
            ));
        }
        if let Some(code) = result.get("exit_code").and_then(Value::as_i64)
            && code != 0
        {
            return Err(format!("Hermes ended the run with exit code {code}"));
        }
        answer.session_id = ask::text_of(&result, "/session_id").map(str::to_owned);
        answer.text = ask::text_of(&result, "/text")
            .map(str::to_owned)
            .unwrap_or_else(|| texts.join(""));
        let tokens = result.get("tokens");
        let field = |name: &str| ask::count(tokens.and_then(|tokens| tokens.get(name)));
        answer.usage = ask::Usage {
            input_tokens: field("input"),
            output_tokens: field("output"),
            cache_read_tokens: field("cache_read"),
            cache_write_tokens: field("cache_write"),
            reasoning_tokens: None,
            cost_usd: None,
        };
        Ok(answer)
    }

    fn models(&self) -> Listing {
        Listing::Unsupported(
            "Hermes chooses its models in an interactive picker (hermes model) and has no command \
             that prints them; name one with --model and --provider"
                .into(),
        )
    }
}

/// Hermes is written through its own `sessions import`, which reads a conversation as turns of
/// text: nothing it takes is a tool call, a reasoning payload or an image.
impl Destination for Hermes {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::hermes::Hermes
    }

    /// Hermes speaks whatever its configured provider speaks.
    fn protocol(&self) -> Option<Protocol> {
        None
    }

    fn payload_has_place(&self, _opaque: &Opaque) -> bool {
        false
    }

    /// Hermes allocates the id and the project of a session itself, titles it, and has no
    /// agent, metadata or compaction record to take: each is refused, not ignored.
    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        if opts.dest_id.is_some() {
            anyhow::bail!(
                "--dest-id is not supported toward Hermes: Hermes allocates the session id"
            );
        }
        if opts.dest_path.is_some() {
            anyhow::bail!(
                "--dest-path is not supported toward Hermes: its sessions live in state.db"
            );
        }
        if opts.dest_agent.is_some() || opts.metadata.is_some() {
            anyhow::bail!(
                "--dest-agent and --metadata-file are supported only for an OpenCode destination"
            );
        }
        if opts.native_budget.is_some() {
            anyhow::bail!("--compaction native is not supported toward Hermes");
        }
        Ok(())
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        None
    }

    /// No tool: Hermes's import keeps a tool call as `[ran tool: <name>]` and drops its result,
    /// so every call travels as text, with its arguments and its result.
    fn offered(&self) -> ToolSet {
        ToolSet { names: &[] }
    }

    fn translate(
        &self,
        _canonical: &CanonicalTool,
        _source_name: &str,
        _input: &Value,
        _dest_shell: Option<Shell>,
    ) -> Translation {
        Translation::Text {
            why: "Hermes's import keeps no tool call",
        }
    }

    /// An image has no place in what Hermes's import keeps of a turn (it writes `[image]`).
    fn image_in_result(&self, _image: &Image) -> Value {
        Value::Null
    }

    fn flattens_result_blocks(&self) -> bool {
        true
    }
}

/// mukade's plugin, in Hermes's plugins folder and configuration.
#[cfg(feature = "chat")]
const CHAT_PLUGIN: &str = "mukade_chat";

/// The variables of a launch that Hermes hands the plugin from a session's own environment.
#[cfg(feature = "chat")]
const CHAT_ENV: [&str; 5] = [
    "MUKADE_DATA_DIR",
    crate::chat::adapter::ENV_ROOM,
    crate::chat::adapter::ENV_ROLE,
    crate::chat::adapter::ENV_LISTEN,
    crate::chat::adapter::ENV_MAX_WAKES,
];

/// The room tools the plugin offers the model, as `mukade_<tool>`.
#[cfg(feature = "chat")]
const CHAT_TOOLS: [&str; 5] = [
    "chat_send",
    "chat_signal",
    "chat_observe",
    "chat_ack",
    "chat_members",
];

/// How long one tool call may take: what Codex's MCP entry gives mukade's tools.
#[cfg(feature = "chat")]
const CHAT_TOOL_TIMEOUT: u64 = 330;

/// How long one `hermes` command of the trust may take: the first `plugins enable` prepares
/// Hermes's isolated runtime (about 100 s on Windows 11 with Hermes 1.0.0).
#[cfg(feature = "chat")]
const HERMES_COMMAND: std::time::Duration = std::time::Duration::from_secs(600);

/// Hermes's home: `HERMES_HOME`, else its own default.
#[cfg(feature = "chat")]
fn chat_home() -> Option<PathBuf> {
    std::env::var_os(crate::catalog::store_env(HarnessId::Hermes))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| crate::catalog::store_default(HarnessId::Hermes))
}

/// The plugin's files as this mukade writes them: the code, Hermes's manifest, and what the code
/// reads (this executable, the hooks' time, the tools). The same mukade writes the same bytes.
#[cfg(feature = "chat")]
fn chat_plugin(
    harness: HarnessId,
    kit: &crate::chat::adapter::Kit,
) -> [(&'static str, Vec<u8>); 3] {
    use serde_json::json;
    let exe = kit.exe.to_string_lossy();
    let exe = exe.strip_prefix(r"\\?\").unwrap_or(&exe);
    let tools: Vec<Value> = crate::bus::chat_tool_definitions()
        .into_iter()
        .filter(|tool| CHAT_TOOLS.contains(&tool["name"].as_str().unwrap_or_default()))
        .map(|tool| {
            json!({"name": tool["name"], "description": tool["description"],
                   "inputSchema": tool["inputSchema"]})
        })
        .collect();
    let config = json!({"exe": exe, "harness": harness.as_str(), "stop_timeout": kit.stop_timeout,
                        "tool_timeout": CHAT_TOOL_TIMEOUT, "tools": tools});
    [
        (
            "__init__.py",
            include_bytes!("../chat/kits/hermes.py").to_vec(),
        ),
        (
            "plugin.yaml",
            format!(
                "name: {CHAT_PLUGIN}\nversion: {}\ndescription: Joins a Hermes session that mukade \
                 chat launch started to its chat room.\n",
                env!("CARGO_PKG_VERSION")
            )
            .into_bytes(),
        ),
        ("mukade.json", format!("{config:#}\n").into_bytes()),
    ]
}

/// Run one `hermes` command against `home`, with stdin closed: whether it succeeded, and what it
/// printed (standard output, then standard error).
#[cfg(feature = "chat")]
fn hermes_command(
    exe: &str,
    home: &Path,
    args: &[&str],
) -> Result<(bool, String), crate::bus::ChatError> {
    let mut command = std::process::Command::new(crate::exe::spawnable(exe));
    command
        .args(args)
        .env(crate::catalog::store_env(HarnessId::Hermes), home)
        .env("NO_COLOR", "1");
    let done = crate::exe::run_within(&mut command, HERMES_COMMAND).map_err(|error| {
        chat_refused(
            "provider_failure",
            format!("Hermes Agent could not be started ({error})"),
        )
    })?;
    let Some(status) = done.status else {
        return Err(chat_refused(
            "provider_failure",
            format!(
                "`hermes {}` did not end within {} s",
                args.join(" "),
                HERMES_COMMAND.as_secs()
            ),
        ));
    };
    let mut out = String::from_utf8_lossy(&done.stdout).into_owned();
    out.push_str(&String::from_utf8_lossy(&done.stderr));
    Ok((status.success(), out))
}

/// A list of names as `hermes config get` prints it: `[]`, or one `- name` per line. `None` for
/// anything else, which mukade does not rewrite.
#[cfg(feature = "chat")]
fn config_list(out: &str) -> Option<Vec<String>> {
    let out = out.trim();
    if out == "[]" {
        return Some(Vec::new());
    }
    out.lines()
        .map(|line| {
            let name = line.trim().strip_prefix("- ")?.trim();
            let plain = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'));
            plain.then(|| name.to_string())
        })
        .collect()
}

#[cfg(feature = "chat")]
fn chat_refused(code: &str, message: String) -> crate::bus::ChatError {
    crate::bus::ChatError::new(code, message)
}

#[cfg(all(test, feature = "chat"))]
mod chat_tests {
    use super::*;

    #[test]
    fn a_list_is_read_only_as_hermes_prints_one() {
        assert_eq!(config_list("[]\r\n"), Some(vec![]));
        assert_eq!(
            config_list("  - MY_TOOL\r\n  - mukade_chat\r\n"),
            Some(vec!["MY_TOOL".to_string(), "mukade_chat".to_string()])
        );
        for other in [
            "Config key not set: plugins.enabled",
            "{a: 1}",
            "  - two words",
            "  - A\n  B",
            "MY_TOOL",
        ] {
            assert_eq!(config_list(other), None, "{other}");
        }
    }

    #[test]
    fn the_plugin_names_this_mukade_its_tools_and_nothing_secret() {
        let kit = crate::chat::adapter::Kit {
            exe: PathBuf::from(r"\\?\C:\Program Files\Mukade\mukade.exe"),
            folder: PathBuf::new(),
            project: PathBuf::new(),
            server: crate::chat::connect::Server {
                endpoint: "http://127.0.0.1:1/mcp".into(),
                token: "s3cr3t".into(),
                service_id: "service".into(),
            },
            stop_timeout: crate::chat::adapter::STOP_HOOK_TIMEOUT,
            args: Vec::new(),
        };
        let files = chat_plugin(HarnessId::Hermes, &kit);
        let names: Vec<&str> = files.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["__init__.py", "plugin.yaml", "mukade.json"]);
        let config: Value = serde_json::from_slice(&files[2].1).unwrap();
        assert_eq!(config["exe"], r"C:\Program Files\Mukade\mukade.exe");
        assert_eq!(config["harness"], "hermes");
        assert_eq!(
            config["stop_timeout"],
            crate::chat::adapter::STOP_HOOK_TIMEOUT
        );
        let mut tools: Vec<&str> = config["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        tools.sort_unstable();
        let mut wanted = CHAT_TOOLS;
        wanted.sort_unstable();
        assert_eq!(tools, wanted);
        assert!(config["tools"][0]["inputSchema"]["properties"].is_object());
        for (name, bytes) in &files {
            let text = String::from_utf8_lossy(bytes);
            assert!(
                !text.contains("s3cr3t") && !text.contains("127.0.0.1"),
                "{name}"
            );
        }
        assert!(String::from_utf8_lossy(&files[1].1).starts_with("name: mukade_chat\n"));
        // The plugin reads every name the trust passes through.
        let code = String::from_utf8_lossy(&files[0].1);
        for name in CHAT_ENV {
            assert!(code.contains(name), "{name}");
        }
    }
}
