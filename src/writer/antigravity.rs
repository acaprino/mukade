//! The Antigravity CLI writer: one new conversation database in `conversations/`, holding what agy
//! needs to continue it (docs/verification/2026-11-29-agy-writer-question.md): the seven tables,
//! `trajectory_meta`, the trajectory metadata with the folder, and one step per turn. agy writes
//! the summary row, the `brain` folder and the generation metadata itself when it resumes.
//!
//! Tool calls and their results travel as text in this round: a user turn is a `USER_INPUT` step,
//! a model step a `PLANNER_RESPONSE`, and the text form of a result a `USER_INPUT` step after the
//! response that made the call.

use super::{WriteOpts, Writer, Written, plan};
use crate::model::{HarnessId, Session};
use crate::policy::{Clock, ReasoningPlan};
use crate::protobuf::Encoder;
use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use std::path::Path;

/// The Antigravity CLI writer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Antigravity;

/// agy's own tables, as its databases of schema 1 declare them.
const SCHEMA: &str = "
CREATE TABLE `trajectory_meta` (`trajectory_id` text,`cascade_id` text,`trajectory_type` integer,`source` integer,PRIMARY KEY (`trajectory_id`));
CREATE TABLE `steps` (`idx` integer,`step_type` integer NOT NULL DEFAULT 0,`status` integer NOT NULL DEFAULT 0,`has_subtrajectory` numeric NOT NULL DEFAULT false,`metadata` blob,`error_details` blob,`permissions` blob,`task_details` blob,`render_info` blob,`step_payload` blob,`step_format` integer NOT NULL DEFAULT 0,PRIMARY KEY (`idx`));
CREATE INDEX `idx_steps_step_type` ON `steps`(`step_type`);
CREATE INDEX `idx_steps_status` ON `steps`(`status`);
CREATE TABLE `gen_metadata` (`idx` integer,`data` blob,`size` integer NOT NULL DEFAULT 0,PRIMARY KEY (`idx`));
CREATE TABLE `executor_metadata` (`idx` integer,`data` blob,PRIMARY KEY (`idx`));
CREATE TABLE `parent_references` (`idx` integer,`data` blob,PRIMARY KEY (`idx`));
CREATE TABLE `trajectory_metadata_blob` (`id` text DEFAULT \"main\",`data` blob,PRIMARY KEY (`id`));
CREATE TABLE `battle_mode_infos` (`idx` integer,`data` blob,PRIMARY KEY (`idx`));
PRAGMA user_version = 1;
";

/// `steps.step_type`, and the metadata's source of each.
const USER_INPUT: (u64, u64) = (14, 4);
const PLANNER_RESPONSE: (u64, u64) = (15, 2);
/// `steps.status` of a finished step.
const DONE: u64 = 3;

/// One step to write: what the user said, or what the model answered.
enum Turn {
    User(String),
    Model(String),
}

/// The turns of the plan's active path. Reasoning travels only as the labelled text the plan made
/// of it: Gemini signs its own, and no other harness's payload fits agy.
fn turns(plan: &plan::Plan) -> Vec<Turn> {
    let mut out = Vec::new();
    for block in &plan.blocks {
        match block {
            plan::PlannedBlock::User { text, .. } => {
                // A prompt of attachments only has no text: the plan counted them as dropped.
                if !text.is_empty() {
                    out.push(Turn::User(text.clone()));
                }
            }
            plan::PlannedBlock::Compaction { summary } => out.push(Turn::User(summary.clone())),
            plan::PlannedBlock::Step(step) => {
                let text: Vec<&str> = step
                    .reasoning
                    .iter()
                    .filter_map(|reasoning| match reasoning {
                        ReasoningPlan::Text(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .chain(step.text.iter().map(String::as_str))
                    .filter(|text| !text.is_empty())
                    .collect();
                if !text.is_empty() {
                    out.push(Turn::Model(text.join("\n\n")));
                }
            }
            plan::PlannedBlock::Results { results } => {
                for result in results {
                    // No tool is offered, so every result is in its text form.
                    if let plan::PlannedResult::Text(text) = result {
                        out.push(Turn::User(text.clone()));
                    }
                }
            }
        }
    }
    out
}

/// A `google.protobuf.Timestamp` of `millis` since the epoch.
fn time(message: &mut Encoder, millis: i64) {
    message
        .varint(1, millis.div_euclid(1000).max(0) as u64)
        .varint(2, millis.rem_euclid(1000) as u64 * 1_000_000);
}

/// A folder as agy records it, `file:///D:/work` or `file:///home/x`.
fn folder_uri(folder: &str) -> String {
    let path = folder.replace('\\', "/");
    let mut uri = String::from(if path.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:@!$&'()*+,;=".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// Fill the empty database at `file` with the conversation `id`.
fn fill(file: &Path, id: &str, folder: &str, turns: &[Turn], clock: &mut Clock) -> Result<()> {
    let mut db = Connection::open(file)?;
    let _mode: String = db.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    let trajectory = uuid::Uuid::new_v4().to_string();
    let write = db.transaction()?;
    write.execute_batch(SCHEMA)?;
    write.execute(
        "INSERT INTO trajectory_meta VALUES (?1, ?2, 4, 17)",
        params![trajectory, id],
    )?;

    let uri = folder_uri(folder);
    let mut metadata = Encoder::new();
    let created = clock.next_millis();
    metadata
        .message(1, |workspace| {
            workspace.string(1, &uri).string(3, "");
        })
        .message(2, |stamp| time(stamp, created))
        .string(3, &uuid::Uuid::new_v4().to_string())
        .string(6, id)
        .string(7, &uri)
        .string(18, "default-cli-project");
    write.execute(
        "INSERT INTO trajectory_metadata_blob VALUES ('main', ?1)",
        params![metadata.finish()],
    )?;

    // The steps of one prompt and its answers share an execution id.
    let mut execution = uuid::Uuid::new_v4().to_string();
    for (idx, turn) in turns.iter().enumerate() {
        let idx = idx as u64;
        let (step_type, source) = match turn {
            Turn::User(_) => {
                execution = uuid::Uuid::new_v4().to_string();
                USER_INPUT
            }
            Turn::Model(_) => PLANNER_RESPONSE,
        };
        let now = clock.next_millis();
        let mut meta = Encoder::new();
        meta.message(1, |stamp| time(stamp, now))
            .varint(3, source)
            .string(12, &execution)
            .message(20, |link| {
                link.string(1, &trajectory);
                if idx > 0 {
                    link.varint(2, idx);
                }
                link.string(4, id);
            });
        let meta = meta.finish();
        let mut payload = Encoder::new();
        payload.varint(1, step_type).varint(4, DONE).bytes(5, &meta);
        match turn {
            Turn::User(text) => {
                payload.message(19, |input| {
                    input.string(2, text).message(3, |item| {
                        item.string(1, text);
                    });
                });
            }
            Turn::Model(text) => {
                let generation = format!("bot-{}", uuid::Uuid::new_v4());
                payload.message(20, |response| {
                    response
                        .string(1, text)
                        .string(6, &generation)
                        .string(8, text)
                        .varint(12, 2);
                });
            }
        }
        write.execute(
            "INSERT INTO steps (idx, step_type, status, has_subtrajectory, metadata, step_payload, \
             step_format) VALUES (?1, ?2, ?3, 0, ?4, ?5, 0)",
            params![
                idx as i64,
                step_type as i64,
                DONE as i64,
                meta,
                payload.finish()
            ],
        )?;
    }
    write.commit()?;
    db.close().map_err(|(_, error)| error)?;
    Ok(())
}

impl Writer for Antigravity {
    fn harness(&self) -> HarnessId {
        HarnessId::Antigravity
    }

    fn write_planned(
        &self,
        session: &Session,
        plan: &plan::Plan,
        opts: &WriteOpts,
    ) -> Result<Written> {
        let _reservation = super::lock_reserved_write(HarnessId::Antigravity, opts)?;
        let dir = opts.roots.agy_conversations().ok_or_else(|| {
            super::StoreNotSet(
                "MUKADE_AGY_HOME is not set: nowhere to write the Antigravity conversation".into(),
            )
        })?;
        let cwd = opts
            .cwd
            .clone()
            .or_else(|| session.meta.cwd.clone())
            .context("a working directory is required")?;
        let id = opts
            .dest_id
            .clone()
            .unwrap_or_else(crate::policy::new_session_id);
        let turns = turns(plan);
        anyhow::ensure!(!turns.is_empty(), "the session has no turn to write");

        std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        let file = dir.join(format!("{id}.db"));
        // Claimed first and only if absent: a retry with the same id never makes a second
        // conversation, and never touches the one that is there.
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .with_context(|| format!("create {}", file.display()))?;
        let mut clock = Clock::new(opts.now.as_deref());
        if let Err(error) = fill(&file, &id, &cwd, &turns, &mut clock) {
            for suffix in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(dir.join(format!("{id}.db{suffix}")));
            }
            return Err(error).with_context(|| format!("write {}", file.display()));
        }

        Ok(Written {
            records: Vec::new(),
            location: file.to_string_lossy().into_owned(),
            resume: crate::catalog::resume(
                HarnessId::Antigravity,
                opts.exe.as_deref().unwrap_or("agy"),
                &id,
                None,
            ),
            id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::folder_uri;

    #[test]
    fn a_folder_is_written_as_the_uri_agy_records() {
        assert_eq!(folder_uri("D:\\my work\\a#1"), "file:///D:/my%20work/a%231");
        assert_eq!(folder_uri("/home/u/è"), "file:///home/u/%C3%A8");
    }
}
