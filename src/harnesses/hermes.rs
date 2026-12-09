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

    // One turn that exits (`--oneshot`), the query read from stdin (`--query-file -`), the
    // events as JSON lines. Every run is kept as a session: no flag turns that off.
    fn ask_command(
        &self,
        prompt: &str,
        opts: &AskOpts,
        roots: &StoreRoots,
        _scratch: &Path,
    ) -> Result<AskCommand, AskError> {
        if opts.ephemeral {
            return Err(AskError::unsupported(
                "Hermes keeps every run as a session, and no flag turns that off",
            ));
        }
        if opts.no_tools {
            return Err(AskError::unsupported(
                "Hermes has no switch that removes every tool: choose its toolsets with \
                 `-- -t <toolsets>`",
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
