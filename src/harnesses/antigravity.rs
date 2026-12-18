//! Antigravity CLI (`agy`): one SQLite database per conversation under
//! `~/.gemini/antigravity-cli/conversations`. A source, and a destination whose tool calls travel
//! as text (ADR-0006).

use super::{Destination, Harness, InterchangeDocument, StoreStats};
use crate::ask::{self, Answer, AskCommand, AskError, AskOpts};
use crate::hop::HopError;
use crate::model::{CanonicalTool, HarnessId, Opaque, Protocol, Session};
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{Reply, SummarizeOpts, SummaryCommand};
use crate::tools::{Shell, ToolSet, Translation};
use crate::writer::{WriteOpts, Writer, media::Image};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Why `--compaction summary` is refused for an Antigravity CLI conversation.
const NO_SUMMARY: &str = "--compaction summary is not available from an Antigravity CLI \
                          conversation: agy has no run that saves nothing (`agy -p` always records \
                          a conversation). Keep the whole conversation by omitting the compaction options";

/// Why `--compaction summary` is refused for an Antigravity IDE conversation.
const NO_IDE_SUMMARY: &str = "--compaction summary is not available from an Antigravity IDE \
                              conversation: Antigravity IDE has no headless summary runner. Keep \
                              the whole conversation by omitting the compaction options";

pub(super) struct Antigravity;

/// Google's Antigravity IDE (`~/.gemini/antigravity`): source-only, sharing the schema-1 reader.
pub(super) struct AntigravityIde;

impl Harness for AntigravityIde {
    fn id(&self) -> HarnessId {
        HarnessId::AntigravityIde
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::antigravity::AntigravityIde
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::antigravity::read_file_for(path, HarnessId::AntigravityIde)
    }

    fn user_origin(&self, raw: Option<&Value>) -> crate::reader::origin::Origin {
        raw.map_or(crate::reader::origin::Origin::Unknown, |row| {
            crate::reader::antigravity::user_origin(row)
        })
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.agy_ide_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.agy_ide_home
    }

    /// Antigravity CLI: the IDE's store has the CLI's layout (the same conversation databases,
    /// schema and `conversation_summaries.db`), and only its folder's name differs, which is no
    /// evidence. Detection reports it as `antigravity`; `antigravity_ide` is named by hand.
    fn detected_as(&self) -> HarnessId {
        HarnessId::Antigravity
    }

    /// Nothing: Antigravity IDE has no variable that moves its store; `MUKADE_AGY_IDE_HOME` is
    /// mukade's own.
    fn apply_store_env(&self, _roots: &StoreRoots, _command: &mut std::process::Command) {}

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        super::listed_stats(self, roots)
    }

    fn resume_refusal(&self, _info: &crate::reader::SessionInfo) -> Option<String> {
        Some(
            "Antigravity IDE has no terminal resume command: open the conversation in Antigravity IDE"
                .into(),
        )
    }

    fn summary_command(
        &self,
        _session: &Session,
        _opts: &SummarizeOpts,
        _scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        Err(HopError::Unsupported(NO_IDE_SUMMARY.into()))
    }

    fn parse_summary_reply(
        &self,
        _stdout: &str,
        _output_file: Option<&str>,
    ) -> Result<Reply, String> {
        Err("Antigravity IDE has no summary run".into())
    }
}

impl Harness for Antigravity {
    fn id(&self) -> HarnessId {
        HarnessId::Antigravity
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::antigravity::Antigravity
    }

    fn destination(&self) -> Option<&dyn Destination> {
        Some(self)
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::antigravity::read_file(path)
    }

    /// agy's user MCP file, which the Antigravity App reads too. agy has no variable that moves
    /// it.
    #[cfg(feature = "chat")]
    fn chat_mcp_target(
        &self,
        vars: &crate::catalog::Vars,
        server: &crate::chat::connect::Server,
    ) -> Option<crate::chat::connect::Target> {
        let path = vars
            .home
            .as_ref()?
            .join(".gemini")
            .join("config")
            .join("mcp_config.json");
        Some(crate::chat::connect::Target {
            path,
            format: crate::chat::connect::Format::Json,
            tables: vec!["mcpServers"],
            entry: serde_json::json!({"url": server.endpoint, "headers": server.headers()}),
        })
    }

    /// agy's hook output (its `hooks.md`, checked on 1.5.19): `injectSteps` with a system message
    /// at session start and before a model call, `decision: continue` at a stop.
    #[cfg(feature = "chat")]
    fn chat_hook_output(
        &self,
        event: crate::chat::adapter::Event,
        delivery: &crate::chat::adapter::Delivery,
    ) -> Option<String> {
        use crate::chat::adapter::{Delivery, Event};
        let value = match (event, delivery) {
            (Event::Stop, Delivery::Continue(text)) => {
                serde_json::json!({"decision": "continue", "reason": text})
            }
            (Event::SessionStart | Event::Prompt, Delivery::Context(text)) => {
                serde_json::json!({"injectSteps": [{"systemMessage": {"systemMessage": text}}]})
            }
            _ => return None,
        };
        Some(value.to_string())
    }

    /// agy with its hooks in the project's own `.agents/hooks.json`, beside the project's, under
    /// mukade's name: they call `mukade chat hook` and do nothing outside a room. agy runs its
    /// commands in the first of its workspace folders by name, so no folder of mukade's is added
    /// to them. The MCP entry is the user's own (`mukade chat connect antigravity`): a
    /// credential never goes into a project.
    #[cfg(feature = "chat")]
    fn chat_launch(
        &self,
        kit: &crate::chat::adapter::Kit,
    ) -> Result<Option<std::process::Command>, crate::bus::ChatError> {
        let hook = |event: &str, timeout: u64| {
            serde_json::json!([{"type": "command", "timeout": timeout,
                "command": kit.hook_command("antigravity", event)}])
        };
        // agy has no hook at a prompt: it runs `PreInvocation` before every model call.
        let file = add_hooks(
            &kit.project,
            serde_json::json!({
                "SessionStart": hook("session-start", 30),
                "PreInvocation": hook("prompt", 30),
                "Stop": hook("stop", kit.stop_timeout),
            }),
        )?;
        eprintln!(
            "mukade: agy's hooks are in {}; for the room's tools run `mukade chat connect \
             antigravity` (again when the service's address changes)",
            file.display()
        );
        let exe = crate::exe::resolve(self.id(), None);
        let mut command = std::process::Command::new(crate::exe::spawnable(&exe));
        command.args(&kit.args);
        Ok(Some(command))
    }

    fn user_origin(&self, raw: Option<&Value>) -> crate::reader::origin::Origin {
        raw.map_or(crate::reader::origin::Origin::Unknown, |row| {
            crate::reader::antigravity::user_origin(row)
        })
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.agy_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.agy_home
    }

    /// Nothing: agy has no variable that moves its store (it ignores `HOME` and `USERPROFILE` on
    /// Windows), and `MUKADE_AGY_HOME` is mukade's own.
    fn apply_store_env(&self, _roots: &StoreRoots, _command: &mut std::process::Command) {}

    /// agy keeps its conversations in its own store and has no variable that moves it: a store
    /// named elsewhere is one agy cannot read, ask or resume in.
    fn foreign_store(&self, roots: &StoreRoots) -> Option<String> {
        let named = roots.agy_home.as_deref()?;
        let same = |path: &Path| {
            path.canonicalize()
                .or_else(|_| std::path::absolute(path))
                .ok()
        };
        let own = crate::catalog::store_default(HarnessId::Antigravity);
        if own.is_some() && own.as_deref().and_then(same) == same(named) {
            return None;
        }
        Some(format!(
            "agy keeps its conversations in its own store{} and no variable moves it, so it \
             cannot be pointed at {}",
            own.map(|own| format!(" ({})", own.display()))
                .unwrap_or_default(),
            named.display()
        ))
    }

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        super::listed_stats(self, roots)
    }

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
        Err("Antigravity CLI has no summary run".into())
    }

    fn can_ask(&self) -> bool {
        true
    }

    // The headless reference (antigravity.google/docs/cli/headless) lists no switch that removes
    // a tool: a tool action it cannot approve is denied one call at a time, with the tool still
    // offered, and its `init` event lists the tools.
    fn no_tools(&self) -> super::NoTools {
        super::NoTools::Refused(
            "Antigravity CLI has no switch that removes its tools: in headless mode it still \
             offers them and only denies, one call at a time, an action it cannot approve",
        )
    }

    // Print mode takes the prompt as the argument of `-p` and answers one JSON object (the
    // receipt's resume command, seen live). Its model switch is not known to mukade, and every
    // run records a conversation.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        _scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        ask::no_tools_guard(self.id(), opts)?;
        ask::system_guard(self.id(), opts)?;
        if opts.model.is_some() || opts.provider.is_some() || opts.effort.is_some() {
            return Err(AskError::unsupported(
                "mukade knows no Antigravity CLI switch for a model, provider or effort: pass \
                 agy's own after --",
            ));
        }
        if opts.ephemeral {
            return Err(AskError::unsupported(
                "agy -p always records a conversation, and no flag turns that off",
            ));
        }
        // A store named elsewhere would be passed over, and the run written to agy's own.
        if let Some(why) = self.foreign_store(roots) {
            return Err(AskError::unsupported(why));
        }
        let program = ask::program(HarnessId::Antigravity, opts);
        let mut args = Vec::new();
        if let Some(session) = &opts.session {
            args.extend(["--conversation".into(), session.clone()]);
        }
        args.extend(["--output-format".into(), "json".into()]);
        args.extend(opts.extra_args.iter().cloned());
        args.extend(["-p".into(), ask::prompt_argument(&program, prompt)?]);
        Ok(AskCommand {
            program,
            args,
            stdin: None,
            env: Vec::new(),
            output_file: None,
            files: Vec::new(),
            counted: ask::Counted::Run,
        })
    }

    /// `{"conversation_id", "status", "response"}`. agy starts a new conversation for an id it
    /// does not find: an answer in another conversation than the one asked for is an error.
    fn parse_ask_reply(
        &self,
        stdout: &str,
        _output_file: Option<&str>,
        opts: &AskOpts,
    ) -> Result<Answer, String> {
        let reply = ask::json_lines(stdout)
            .last()
            .or_else(|| serde_json::from_str::<Value>(stdout.trim()).ok())
            .ok_or_else(|| format!("agy did not print its JSON reply: {}", stdout.trim()))?;
        let conversation = ask::text_of(&reply, "/conversation_id").map(str::to_owned);
        if let Some(asked) = &opts.session
            && conversation.as_deref() != Some(asked.as_str())
        {
            return Err(format!(
                "agy answered in conversation {:?}, not {asked}: it starts a new one for an id it \
                 does not find in ~/.gemini/antigravity-cli",
                conversation.unwrap_or_default()
            ));
        }
        let status = ask::text_of(&reply, "/status").unwrap_or("");
        if !status.is_empty() && status != "SUCCESS" {
            return Err(format!(
                "agy answered with status {status}: {}",
                ask::text_of(&reply, "/response").unwrap_or("no message")
            ));
        }
        Ok(Answer {
            text: ask::text_of(&reply, "/response").unwrap_or("").to_string(),
            session_id: conversation,
            ..Answer::default()
        })
    }
}

/// Put mukade's hooks into `project`'s `.agents/hooks.json` under the name `mukade`, keeping the
/// file's other hooks. A file that is not a JSON object is refused and left as it is.
#[cfg(feature = "chat")]
fn add_hooks(project: &Path, hooks: Value) -> Result<PathBuf, crate::bus::ChatError> {
    let folder = project.join(".agents");
    let file = folder.join("hooks.json");
    let failed = |message: String| crate::bus::ChatError {
        code: "storage_failure".into(),
        message,
        retryable: false,
        ack_batch_id: None,
    };
    let mut all = match std::fs::read_to_string(&file) {
        Ok(text) if text.trim().is_empty() => serde_json::Map::new(),
        Ok(text) => serde_json::from_str(&text).map_err(|error| {
            failed(format!(
                "{} is not a JSON object ({error}): mukade adds its hooks there and leaves it \
                 as it is",
                file.display()
            ))
        })?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(error) => return Err(failed(format!("read {}: {error}", file.display()))),
    };
    all.insert("mukade".into(), hooks);
    let text = format!("{:#}\n", Value::Object(all));
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&folder)?;
        let temporary = file.with_extension("json.mukade-tmp");
        std::fs::write(&temporary, &text)?;
        std::fs::rename(&temporary, &file)
    };
    write().map_err(|error| failed(format!("write {}: {error}", file.display())))?;
    Ok(file)
}

impl Destination for Antigravity {
    fn writer(&self) -> &'static dyn Writer {
        &crate::writer::antigravity::Antigravity
    }

    /// agy speaks to its own provider; no other harness's payload fits it.
    fn protocol(&self) -> Option<Protocol> {
        None
    }

    fn payload_has_place(&self, _opaque: &Opaque) -> bool {
        false
    }

    /// A new conversation only: agy names its files by their id, so no path is reserved, and an id
    /// the store already holds is refused. Native compaction is not shown to work.
    fn validate_write(&self, opts: &WriteOpts) -> anyhow::Result<()> {
        if opts.dest_path.is_some() {
            anyhow::bail!(
                "--dest-path is not supported toward Antigravity: agy names a conversation file \
                 by its id"
            );
        }
        if opts.dest_agent.is_some() || opts.metadata.is_some() {
            anyhow::bail!(
                "--dest-agent and --metadata-file are supported only for an OpenCode destination"
            );
        }
        if opts.native_budget.is_some() {
            anyhow::bail!("--compaction native is not supported toward Antigravity");
        }
        if let Some(id) = opts.dest_id.as_deref() {
            uuid::Uuid::parse_str(id)
                .map_err(|_| anyhow::anyhow!("invalid destination session ID"))?;
        }
        super::refuse_held_id(opts, "Antigravity already has a conversation", |id| {
            let Some(dir) = opts.roots.agy_conversations() else {
                return Ok(None);
            };
            for extension in ["db", "pb"] {
                let file = dir.join(format!("{id}.{extension}"));
                if file.try_exists()? {
                    return Ok(Some(file.display().to_string()));
                }
            }
            Ok(None)
        })
    }

    fn interchange_document(&self) -> Option<&'static dyn InterchangeDocument> {
        None
    }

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
            why: "tool calls travel into Antigravity as text",
        }
    }

    fn image_in_result(&self, _image: &Image) -> Value {
        Value::Null
    }

    fn flattens_result_blocks(&self) -> bool {
        true
    }

    /// agy runs a new conversation for an id it does not know and still exits 0: the reply's
    /// `conversation_id` has to be the one asked for.
    fn resume_reply(&self, output: String, id: &str) -> Result<String, String> {
        let reply: Value = serde_json::from_str(&output)
            .map_err(|error| format!("agy did not print its JSON reply ({error}): {output}"))?;
        let continued = reply["conversation_id"].as_str().unwrap_or_default();
        if continued != id {
            return Err(format!(
                "agy answered in conversation {continued:?}, not {id}: it starts a new one for an \
                 id it does not find in ~/.gemini/antigravity-cli"
            ));
        }
        Ok(reply["response"]
            .as_str()
            .map_or_else(|| output.clone(), |text| text.trim_end().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resume_that_answers_in_another_conversation_is_an_error() {
        let reply = r#"{"conversation_id":"a","status":"SUCCESS","response":"PLUM\n"}"#;
        assert_eq!(
            Antigravity.resume_reply(reply.into(), "a"),
            Ok("PLUM".to_string())
        );
        let other = Antigravity.resume_reply(reply.into(), "b").unwrap_err();
        assert!(other.contains("not b"), "{other}");
        assert!(Antigravity.resume_reply("hello".into(), "a").is_err());
    }
}
