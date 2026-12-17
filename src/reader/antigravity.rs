//! The Antigravity CLI reader (`agy` 1.2.0 to 1.5.20: conversation databases of schema 1).
//!
//! Facts this reader depends on (docs/superpowers/specs/2026-11-28-antigravity-cli-design.md):
//!
//! - the store is `~/.gemini/antigravity-cli`; agy has no variable that moves it, so mukade reads
//!   it from its own `MUKADE_AGY_HOME`;
//! - one SQLite database per conversation, `conversations/<conversation-id>.db`, in WAL mode while
//!   agy writes it: it is opened read-only, never `immutable` and never checkpointed;
//! - `PRAGMA user_version` is 1, with seven tables; a step is a row of `steps` in `idx` order, its
//!   `step_payload` an unencrypted protobuf message of `step_format` 0;
//! - `conversation_summaries.db` beside `conversations/` names titles, and is stale both ways: it
//!   is asked for a title only;
//! - a `<id>.pb` without a `<id>.db` is a legacy conversation, encrypted with a key that is
//!   agy's own.
//!
//! A step is read as what it is: a `USER_INPUT` step as the user's prompt; a `PLANNER_RESPONSE`
//! as one model response (its text, its reasoning text and its tool calls, with the model of the
//! generation that produced it); a `GENERIC` tool step as the result of the call its metadata
//! names, an error when it failed. Consecutive results are one entry, as the model received them.
//! Gemini's reasoning signatures are dropped: no destination speaks Gemini. Token usage and an
//! error's two texts have no place in the session model: they are in `raw`, under `decoded`. The
//! other step types (a subagent's message, an ephemeral notice) are [`MetaKind::Internal`] entries
//! with their payload.
//!
//! Lineage: a subagent names its parent conversation in its trajectory metadata; a fork names its
//! origin and the step it was taken at in `parent_references`. A reference to the conversation
//! itself is a rewind, not lineage.

use super::json::title_line;
use super::{Lookup, Reader, SessionInfo};
use crate::model::{
    CanonicalTool, Entry, HarnessId, Kind, Meta, MetaKind, ModelRef, ParentKind, Reasoning,
    ResultContent, Session, StepEnd, ToolCall, ToolResult,
};
use crate::protobuf::Message;
use crate::roots::StoreRoots;
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The Antigravity CLI reader.
#[derive(Debug, Clone, Copy, Default)]
pub struct Antigravity;

/// The Antigravity IDE reader: same schema-1 SQLite format under `~/.gemini/antigravity`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AntigravityIde;

/// The `user_version` of a conversation database this reader reads.
const SCHEMA_VERSION: i64 = 1;

/// The tables of a conversation database of schema 1.
const TABLES: [&str; 7] = [
    "trajectory_meta",
    "steps",
    "gen_metadata",
    "executor_metadata",
    "parent_references",
    "trajectory_metadata_blob",
    "battle_mode_infos",
];

/// The `step_format` of a step whose payload this reader decodes.
const STEP_FORMAT: i64 = 0;

/// `steps.step_type` values.
const USER_INPUT: i64 = 14;
const PLANNER_RESPONSE: i64 = 15;
/// A tool's step: its call in the metadata, its arguments and result in field 140.
const GENERIC: i64 = 132;

/// `steps.status` of a step that failed.
const STATUS_ERROR: i64 = 7;

/// The `parent_references` kinds that record a fork of another conversation: `/fork` (2) and a
/// subagent forked from its parent (6), as pond's agy 1.2.0 adapter names them.
const FORK_REFERENCE_TYPES: [u64; 2] = [2, 6];

/// The index of titles beside the conversations.
const SUMMARIES: &str = "conversation_summaries.db";

/// Why a legacy conversation is listed but not read.
const LEGACY: &str = "a legacy Antigravity conversation (.pb): it is encrypted with a key that is \
                      agy's own, and mukade cannot read it";

/// Step payload fields (`gemini_coder.Step`).
mod field {
    pub const METADATA: u32 = 5;
    pub const METADATA_CREATED_AT: u32 = 1;
    pub const USER_INPUT: u32 = 19;
    pub const USER_RESPONSE: u32 = 2;
    pub const USER_ITEMS: u32 = 3;
    pub const ITEM_TEXT: u32 = 1;
    pub const PLANNER_RESPONSE: u32 = 20;
    pub const RESPONSE_TEXT: u32 = 1;
    pub const RESPONSE_THINKING: u32 = 3;
    /// The id of the generation that produced the response, also named in its usage.
    pub const RESPONSE_GENERATION: u32 = 6;
    pub const TOOL_CALLS: u32 = 7;
    /// The response text again, as agy shows it (the same as field 1 in agy 1.2.0).
    pub const RESPONSE_SHOWN: u32 = 8;
    /// A tool call: in a response's field 7 and a tool step's metadata field 4.
    pub const CALL_ID: u32 = 1;
    pub const CALL_NAME: u32 = 2;
    pub const CALL_ARGUMENTS: u32 = 3;
    pub const METADATA_TOOL_CALL: u32 = 4;
    /// The model usage of a response, in its step metadata and its generation metadata.
    pub const METADATA_USAGE: u32 = 9;
    pub const USAGE_INPUT: u32 = 2;
    /// Every output token: the thinking (9) and the response (10) together.
    pub const USAGE_OUTPUT: u32 = 3;
    pub const USAGE_GENERATION: u32 = 7;
    pub const USAGE_THINKING: u32 = 9;
    pub const USAGE_RESPONSE: u32 = 10;
    /// A failed step's error: two texts, the same in every fixture (which one is the short one
    /// is not verified).
    pub const ERROR: u32 = 31;
    pub const ERROR_SHORT: u32 = 2;
    pub const ERROR_FULL: u32 = 3;
    /// A generic tool step: its arguments (1) and its result (2, its text in 1).
    pub const GENERIC: u32 = 140;
    pub const GENERIC_RESULT: u32 = 2;
    pub const GENERIC_RESULT_TEXT: u32 = 1;
    /// Trajectory metadata: the workspaces (`workspace_folder_absolute_uri` in each), the creation
    /// time and the workspace URIs.
    pub const WORKSPACES: u32 = 1;
    pub const WORKSPACE_FOLDER: u32 = 1;
    pub const CREATED_AT: u32 = 2;
    pub const WORKSPACE_URIS: u32 = 7;
    /// Trajectory metadata of a subagent: its parent conversation, and what it was started as
    /// (its type name, such as `research`).
    pub const PARENT_CONVERSATION: u32 = 5;
    pub const SUBAGENT: u32 = 8;
    pub const SUBAGENT_TYPE: u32 = 1;
    /// A row of `parent_references`: the step it was taken at, its kind and the conversation it
    /// names.
    pub const REFERENCE_STEP: u32 = 2;
    pub const REFERENCE_TYPE: u32 = 5;
    pub const REFERENCE_CONVERSATION: u32 = 6;
    /// Generation metadata: the chat model, and the model that answered in it.
    pub const CHAT_MODEL: u32 = 1;
    pub const CHAT_USAGE: u32 = 4;
    pub const RESPONSE_MODEL: u32 = 19;
}

fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("open {} read-only", path.display()))?;
    db.busy_timeout(std::time::Duration::from_secs(2))?;
    Ok(db)
}

/// Run `work`, once more when it failed the way a reader of a WAL database fails while agy
/// checkpoints it (`SQLITE_IOERR`, `SQLITE_BUSY`).
fn with_retry<T>(work: impl Fn() -> Result<T>) -> Result<T> {
    use rusqlite::ErrorCode::{DatabaseBusy, SystemIoFailure};
    match work() {
        Err(error)
            if error.chain().any(|cause| {
                cause
                    .downcast_ref::<rusqlite::Error>()
                    .and_then(|e| e.sqlite_error_code())
                    .is_some_and(|code| matches!(code, DatabaseBusy | SystemIoFailure))
            }) =>
        {
            std::thread::sleep(std::time::Duration::from_millis(200));
            work()
        }
        other => other,
    }
}

/// Open a conversation database and check it is one this reader reads: schema 1, its seven
/// tables, every step of format 0. Anything else is refused with what was found.
fn open_checked(path: &Path) -> Result<Connection> {
    let db = open(path)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version != SCHEMA_VERSION {
        bail!(
            "{} is an Antigravity conversation database of schema {version}; mukade reads schema \
             {SCHEMA_VERSION} (agy 1.2.0 to 1.5.20)",
            path.display()
        );
    }
    let mut query = db.prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?;
    let have: Vec<String> = query
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    drop(query);
    let missing: Vec<&str> = TABLES
        .into_iter()
        .filter(|table| !have.iter().any(|h| h == table))
        .collect();
    if !missing.is_empty() {
        bail!(
            "{} (schema {version}) lacks the tables {}: this reader needs them",
            path.display(),
            missing.join(", ")
        );
    }
    let mut query =
        db.prepare("SELECT DISTINCT step_format FROM steps WHERE step_format IS NOT ?1")?;
    let formats: Vec<Option<i64>> = query
        .query_map([STEP_FORMAT], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    drop(query);
    if !formats.is_empty() {
        let found: Vec<String> = formats
            .iter()
            .map(|f| f.map_or("NULL".into(), |f| f.to_string()))
            .collect();
        bail!(
            "{} holds steps of format {}; mukade reads format {STEP_FORMAT}",
            path.display(),
            found.join(", ")
        );
    }
    Ok(db)
}

/// One row of `steps`.
struct StepRow {
    idx: i64,
    step_type: i64,
    status: i64,
    format: i64,
    payload: Vec<u8>,
}

fn steps(db: &Connection) -> Result<Vec<StepRow>> {
    let mut query = db.prepare(
        "SELECT idx, step_type, status, step_format, step_payload FROM steps ORDER BY idx",
    )?;
    let rows = query.query_map([], |row| {
        Ok(StepRow {
            idx: row.get(0)?,
            step_type: row.get::<_, Option<i64>>(1)?.unwrap_or_default(),
            status: row.get::<_, Option<i64>>(2)?.unwrap_or_default(),
            format: row.get::<_, Option<i64>>(3)?.unwrap_or_default(),
            payload: row.get::<_, Option<Vec<u8>>>(4)?.unwrap_or_default(),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The trajectory metadata blob, decoded later by the caller.
fn trajectory_metadata(db: &Connection) -> Result<Option<Vec<u8>>> {
    match db.query_row(
        "SELECT data FROM trajectory_metadata_blob LIMIT 1",
        [],
        |row| row.get::<_, Option<Vec<u8>>>(0),
    ) {
        Ok(data) => Ok(data),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The conversation id the database names (`trajectory_meta.cascade_id`).
fn cascade_id(db: &Connection) -> Option<String> {
    db.query_row(
        "SELECT cascade_id FROM trajectory_meta LIMIT 1",
        [],
        |row| row.get::<_, Option<String>>(0),
    )
    .ok()
    .flatten()
    .filter(|id| !id.is_empty())
}

/// Every model the conversation's generations name, in first-seen order, and the model of each
/// generation by its id (what a planner response names in its field 6).
fn generations(db: &Connection) -> Result<(Vec<ModelRef>, HashMap<String, String>)> {
    let mut query = db.prepare("SELECT data FROM gen_metadata ORDER BY idx")?;
    let blobs: Vec<Option<Vec<u8>>> = query
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut models: Vec<ModelRef> = Vec::new();
    let mut by_generation = HashMap::new();
    for blob in blobs.into_iter().flatten() {
        let Some(chat) = Message::decode(&blob)
            .ok()
            .and_then(|m| m.message(field::CHAT_MODEL))
        else {
            continue;
        };
        let Some(model) = chat.string(field::RESPONSE_MODEL).filter(|m| !m.is_empty()) else {
            continue;
        };
        if let Some(generation) = chat
            .message(field::CHAT_USAGE)
            .and_then(|usage| usage.string(field::USAGE_GENERATION).map(str::to_owned))
        {
            by_generation.insert(generation, model.to_string());
        }
        if !models.iter().any(|known| known.id == model) {
            models.push(ModelRef {
                provider: None,
                id: model.to_string(),
            });
        }
    }
    Ok((models, by_generation))
}

/// A `google.protobuf.Timestamp` as RFC 3339 with milliseconds.
fn timestamp(time: &Message<'_>) -> Option<String> {
    let seconds = i64::try_from(time.varint(1)?).ok()?;
    let nanos = u32::try_from(time.varint(2).unwrap_or(0)).ok()?;
    chrono::DateTime::from_timestamp(seconds, nanos)
        .map(|time| time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn system_time(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// A workspace folder as agy records it, `file:///home/x` or `file:///C:/work`, as a path.
fn path_of_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && let (Some(Some(high)), Some(Some(low))) = (
                bytes.get(i + 1).map(|b| hex(*b)),
                bytes.get(i + 2).map(|b| hex(*b)),
            )
        {
            decoded.push((high * 16 + low) as u8);
            i += 3;
            continue;
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    let path = String::from_utf8(decoded).ok()?;
    let drive = path.as_bytes();
    // `/C:/work` is a Windows drive path.
    if drive.len() >= 3 && drive[0] == b'/' && drive[1].is_ascii_alphabetic() && drive[2] == b':' {
        return Some(path[1..].replace('/', "\\"));
    }
    (!path.is_empty()).then_some(path)
}

/// The folder and the creation time the trajectory metadata names.
fn folder_and_created(blob: Option<&[u8]>) -> (Option<String>, Option<String>) {
    let Some(metadata) = blob.and_then(|blob| Message::decode(blob).ok()) else {
        return (None, None);
    };
    let folder = metadata
        .messages(field::WORKSPACES)
        .iter()
        .filter_map(|workspace| workspace.string(field::WORKSPACE_FOLDER))
        .chain(metadata.strings(field::WORKSPACE_URIS))
        .find(|uri| !uri.is_empty())
        .and_then(path_of_uri);
    let created = metadata
        .message(field::CREATED_AT)
        .and_then(|time| timestamp(&time));
    (folder, created)
}

/// Where a conversation came from. A subagent names its parent in its trajectory metadata. A
/// fork names its origin and step in `parent_references`, whose newest row naming another
/// conversation is the fork itself: older ones came with the copied history, and a rewind names
/// the conversation's own.
fn lineage(
    db: &Connection,
    id: &str,
    metadata: Option<&[u8]>,
) -> Result<(Option<String>, Option<ParentKind>)> {
    let other = |parent: &str| !parent.is_empty() && parent != id;
    if let Some(metadata) = metadata.and_then(|blob| Message::decode(blob).ok())
        && let Some(parent) = metadata
            .string(field::PARENT_CONVERSATION)
            .filter(|parent| other(parent))
    {
        let agent = metadata
            .message(field::SUBAGENT)
            .and_then(|subagent| subagent.string(field::SUBAGENT_TYPE))
            .filter(|agent| !agent.is_empty())
            .map(str::to_string);
        return Ok((
            Some(parent.to_string()),
            Some(ParentKind::Spawn {
                call_id: None,
                agent,
                inherits_context: false,
            }),
        ));
    }
    let mut query = db.prepare("SELECT data FROM parent_references ORDER BY idx DESC")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let Some(blob) = row.get::<_, Option<Vec<u8>>>(0)? else {
            continue;
        };
        let Ok(reference) = Message::decode(&blob) else {
            continue;
        };
        if let Some(parent) = reference
            .string(field::REFERENCE_CONVERSATION)
            .filter(|parent| other(parent))
            && reference
                .varint(field::REFERENCE_TYPE)
                .is_some_and(|kind| FORK_REFERENCE_TYPES.contains(&kind))
        {
            // proto3 leaves a zero step out.
            let step = reference.varint(field::REFERENCE_STEP).unwrap_or(0);
            return Ok((
                Some(parent.to_string()),
                Some(ParentKind::Fork {
                    at: Some(format!("step-{step}")),
                }),
            ));
        }
    }
    Ok((None, None))
}

/// What the user typed, without the tags agy may wrap a request in.
fn user_text(input: &Message<'_>) -> Option<String> {
    let text = input
        .string(field::USER_RESPONSE)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            let items: Vec<&str> = input
                .messages(field::USER_ITEMS)
                .iter()
                .filter_map(|item| item.string(field::ITEM_TEXT))
                .collect();
            (!items.is_empty()).then(|| items.concat())
        })?;
    // shortcut: only the `<USER_REQUEST>` wrapper is known; agy 1.2.0's fixtures carry none.
    let trimmed = text.trim();
    Some(
        trimmed
            .strip_prefix("<USER_REQUEST>")
            .and_then(|rest| rest.strip_suffix("</USER_REQUEST>"))
            .map_or(text.clone(), |inner| inner.trim().to_string()),
    )
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// A tool call as agy records it: its id, its name and its arguments as JSON text.
fn tool_call(call: &Message<'_>) -> Option<ToolCall> {
    let id = call.string(field::CALL_ID).filter(|id| !id.is_empty())?;
    let name = call.string(field::CALL_NAME).unwrap_or_default();
    let arguments = call.string(field::CALL_ARGUMENTS).unwrap_or_default();
    Some(ToolCall {
        id: id.to_string(),
        source_name: name.to_string(),
        canonical: Some(CanonicalTool::from_agy(name)),
        // Arguments that are not JSON are kept as the text agy recorded.
        input: serde_json::from_str(arguments)
            .unwrap_or_else(|_| Value::String(arguments.to_string())),
    })
}

/// A failed step's two error texts, as `(short, full)`.
fn error_of(payload: &Message<'_>) -> Option<(String, String)> {
    let error = payload.message(field::ERROR)?;
    let short = error.string(field::ERROR_SHORT).unwrap_or_default();
    let full = error.string(field::ERROR_FULL).unwrap_or_default();
    (!short.is_empty() || !full.is_empty()).then(|| (short.to_string(), full.to_string()))
}

/// One planner response: its text, reasoning text and tool calls, and the model that wrote it.
fn response_of(
    step: &StepRow,
    payload: &Message<'_>,
    models: &HashMap<String, String>,
) -> Option<Kind> {
    let response = payload.message(field::PLANNER_RESPONSE)?;
    let calls: Vec<ToolCall> = response
        .messages(field::TOOL_CALLS)
        .iter()
        .filter_map(tool_call)
        .collect();
    let text: Vec<String> = [field::RESPONSE_TEXT, field::RESPONSE_SHOWN]
        .into_iter()
        .find_map(|number| response.string(number).filter(|t| !t.is_empty()))
        .map(|text| vec![text.to_string()])
        .unwrap_or_default();
    let reasoning: Vec<Reasoning> = response
        .string(field::RESPONSE_THINKING)
        .filter(|thinking| !thinking.is_empty())
        .map(|thinking| Reasoning {
            text: thinking.to_string(),
            opaque: None,
        })
        .into_iter()
        .collect();
    if text.is_empty() && calls.is_empty() && reasoning.is_empty() {
        return None;
    }
    let model = response
        .string(field::RESPONSE_GENERATION)
        .and_then(|generation| models.get(generation))
        .map(|model| ModelRef {
            provider: None,
            id: model.clone(),
        });
    let end = if step.status == STATUS_ERROR {
        StepEnd::Error
    } else if calls.is_empty() {
        StepEnd::Completed
    } else {
        StepEnd::ToolUse
    };
    Some(Kind::Step {
        model,
        reasoning,
        text,
        calls,
        end,
    })
}

/// A generic tool step: the result of the call its metadata names, or the error it failed with.
fn result_of(step: &StepRow, payload: &Message<'_>) -> Option<Kind> {
    let call = payload
        .message(field::METADATA)?
        .message(field::METADATA_TOOL_CALL)?;
    let call_id = call.string(field::CALL_ID).filter(|id| !id.is_empty())?;
    let error = error_of(payload);
    let is_error = step.status == STATUS_ERROR || error.is_some();
    let text = match error {
        Some((short, full)) => {
            if full.is_empty() {
                short
            } else {
                full
            }
        }
        // A step with neither (a tool still running) has no result yet: none is made up.
        None => payload
            .message(field::GENERIC)?
            .message(field::GENERIC_RESULT)?
            .string(field::GENERIC_RESULT_TEXT)
            .unwrap_or_default()
            .to_string(),
    };
    Some(Kind::Results {
        results: vec![ToolResult {
            call_id: call_id.to_string(),
            content: ResultContent::Text(text),
            is_error,
            truncated_by_source: false,
        }],
    })
}

/// The semantic kind of one step, or `None` for what this reader keeps as internal.
fn kind_of(
    step: &StepRow,
    payload: &Message<'_>,
    models: &HashMap<String, String>,
) -> Option<Kind> {
    match step.step_type {
        USER_INPUT => Some(Kind::User {
            text: user_text(&payload.message(field::USER_INPUT)?)?,
            attachments: Vec::new(),
        }),
        PLANNER_RESPONSE => response_of(step, payload, models),
        GENERIC => result_of(step, payload),
        // shortcut: an error step that is not a tool's stays internal, its error in `decoded`;
        // read it as a failed turn once a capture shows one.
        _ => None,
    }
}

/// What mukade read from a step that the session model has no place for: the response's token
/// usage and a failed step's two error texts. `None` when the step has neither.
fn decoded(payload: &Message<'_>) -> Option<Value> {
    let mut out = serde_json::Map::new();
    if let Some(usage) = payload
        .message(field::METADATA)
        .and_then(|metadata| metadata.message(field::METADATA_USAGE))
    {
        let mut tokens = serde_json::Map::new();
        for (key, number) in [
            ("input_tokens", field::USAGE_INPUT),
            ("output_tokens", field::USAGE_OUTPUT),
            ("thinking_tokens", field::USAGE_THINKING),
            ("response_tokens", field::USAGE_RESPONSE),
        ] {
            if let Some(count) = usage.varint(number) {
                tokens.insert(key.into(), json!(count));
            }
        }
        if !tokens.is_empty() {
            out.insert("usage".into(), Value::Object(tokens));
        }
    }
    if let Some((short, full)) = error_of(payload) {
        out.insert("error".into(), json!({"short": short, "full": full}));
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// One step as an entry, its row kept verbatim (the payload as hex) in `raw`, with what mukade
/// decoded from it that has no place in the session model under `decoded`.
fn entry(step: &StepRow, models: &HashMap<String, String>) -> (Entry, Option<String>) {
    let payload = Message::decode(&step.payload).ok();
    let kind = payload
        .as_ref()
        .and_then(|payload| kind_of(step, payload, models))
        .unwrap_or(Kind::Meta {
            kind: MetaKind::Internal,
        });
    let created = payload
        .as_ref()
        .and_then(|payload| payload.message(field::METADATA))
        .and_then(|metadata| metadata.message(field::METADATA_CREATED_AT))
        .and_then(|time| timestamp(&time));
    let mut raw = json!({
        "idx": step.idx,
        "step_type": step.step_type,
        "status": step.status,
        "step_format": step.format,
        "step_payload": hex(&step.payload),
    });
    if let Some(decoded) = payload.as_ref().and_then(decoded) {
        raw["decoded"] = decoded;
    }
    (
        Entry {
            id: format!("step-{}", step.idx),
            kind,
            raw: vec![raw],
        },
        created,
    )
}

/// The store folder a conversation database lives in: the parent of `conversations/`.
fn store_of(path: &Path) -> Option<&Path> {
    path.parent()?.parent()
}

/// The titles `conversation_summaries.db` gives, by conversation id; empty when it is absent or
/// unreadable.
fn titles(store: Option<&Path>) -> HashMap<String, String> {
    let read = || -> Result<HashMap<String, String>> {
        let Some(path) = store
            .map(|store| store.join(SUMMARIES))
            .filter(|p| p.is_file())
        else {
            return Ok(HashMap::new());
        };
        let db = open(&path)?;
        let mut query = db.prepare("SELECT conversation_id, title FROM conversation_summaries")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
            ))
        })?;
        Ok(rows
            .filter_map(|row| match row {
                Ok((Some(id), Some(title))) if !title.trim().is_empty() => Some((id, title)),
                _ => None,
            })
            .collect())
    };
    read().unwrap_or_default()
}

/// The newer of the database's and its non-empty WAL's modification time: agy appends to the WAL
/// while a conversation runs.
fn last_activity(db: &Path) -> Option<SystemTime> {
    let modified = |path: &Path| {
        std::fs::metadata(path)
            .ok()
            .filter(|meta| meta.len() > 0)
            .and_then(|meta| meta.modified().ok())
    };
    let mut wal = db.as_os_str().to_owned();
    wal.push("-wal");
    modified(db).max(modified(Path::new(&wal)))
}

/// Read the conversation database at `path` as an Antigravity CLI session.
pub fn read_file(path: &Path) -> Result<Session> {
    read_file_for(path, HarnessId::Antigravity)
}

/// Read the conversation database at `path`, tagged with `harness` (CLI or IDE).
pub fn read_file_for(path: &Path, harness: HarnessId) -> Result<Session> {
    with_retry(|| read_conversation(path, harness))
}

fn read_conversation(path: &Path, harness: HarnessId) -> Result<Session> {
    let db = open_checked(path)?;
    let id = cascade_id(&db)
        .or_else(|| file_id(path))
        .context("a conversation database names its conversation")?;
    let metadata = trajectory_metadata(&db)?;
    let (cwd, created) = folder_and_created(metadata.as_deref());
    let (parent, parent_kind) = lineage(&db, &id, metadata.as_deref())?;
    let (models, by_generation) = generations(&db)?;
    let mut entries: Vec<Entry> = Vec::new();
    let mut updated = None;
    for step in steps(&db)? {
        let (entry, time) = entry(&step, &by_generation);
        updated = time.or(updated);
        // The results of one response's calls are one entry, as the model received them.
        if let (Kind::Results { results }, Some(last)) = (&entry.kind, entries.last_mut())
            && let Kind::Results { results: before } = &mut last.kind
        {
            before.extend(results.iter().cloned());
            last.raw.extend(entry.raw);
            continue;
        }
        entries.push(entry);
    }
    drop(db);
    let first_prompt = entries.iter().find_map(|entry| match &entry.kind {
        Kind::User { text, .. } => title_line(Some(text)),
        _ => None,
    });
    let title = titles(store_of(path)).remove(&id).or(first_prompt);
    Ok(Session {
        meta: Meta {
            harness,
            harness_version: format!("schema {SCHEMA_VERSION}"),
            id,
            cwd,
            title,
            updated: updated.or_else(|| created.clone()),
            created,
            models,
            git_branch: None,
            parent,
            parent_kind,
            source_path: Some(path.to_string_lossy().into_owned()),
            // None: the fingerprint is taken of the records read, the WAL's included.
            source_sha256: None,
        },
        entries,
        branches: Vec::new(),
    })
}

/// The id a conversation file is named by: `<id>.db` or `<id>.pb`.
fn file_id(path: &Path) -> Option<String> {
    Some(path.file_stem()?.to_string_lossy().into_owned())
}

/// The first prompt of a conversation, for a title the index does not give.
fn first_prompt(db: &Connection) -> Option<String> {
    db.query_row(
        "SELECT step_payload FROM steps WHERE step_type = ?1 ORDER BY idx LIMIT 1",
        [USER_INPUT],
        |row| row.get::<_, Option<Vec<u8>>>(0),
    )
    .ok()
    .flatten()
    .and_then(|payload| {
        let payload = Message::decode(&payload).ok()?;
        user_text(&payload.message(field::USER_INPUT)?)
    })
}

/// The conversations folder of the store `roots` names, or the refusal that none is set.
fn conversations(roots: &StoreRoots, harness: HarnessId, what: &str) -> Result<PathBuf> {
    let (dir, env, label) = match harness {
        HarnessId::AntigravityIde => (
            roots.agy_ide_conversations(),
            "MUKADE_AGY_IDE_HOME",
            "Antigravity IDE",
        ),
        _ => (
            roots.agy_conversations(),
            "MUKADE_AGY_HOME",
            "Antigravity CLI",
        ),
    };
    dir.ok_or_else(|| {
        Lookup::NoStore(format!("{env} is not set: no {label} store to {what}")).into()
    })
}

/// The conversation files of `dir`: each database, and each legacy `.pb` with no database.
fn conversation_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let read = match std::fs::read_dir(dir) {
        Ok(read) => read,
        // agy has not run here yet.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("list {}", dir.display())),
    };
    let mut files = Vec::new();
    for entry in read {
        let path = entry?.path();
        let extension = path.extension().and_then(|e| e.to_str());
        let legacy_alone = extension == Some("pb") && !path.with_extension("db").exists();
        if path.is_file() && (extension == Some("db") || legacy_alone) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// What the listing says about one conversation file.
fn listed(path: &Path, titles: &HashMap<String, String>) -> (SessionInfo, Option<SystemTime>) {
    let activity = last_activity(path);
    let id = file_id(path).unwrap_or_default();
    let mut info = SessionInfo {
        title: titles.get(&id).cloned(),
        updated: activity.map(system_time),
        path: path.to_string_lossy().into_owned(),
        id,
        ..Default::default()
    };
    if path.extension().is_some_and(|e| e == "pb") {
        info.unreadable = Some(LEGACY.into());
        return (info, activity);
    }
    let peeked = with_retry(|| {
        let db = open_checked(path)?;
        let metadata = trajectory_metadata(&db)?;
        let (cwd, _) = folder_and_created(metadata.as_deref());
        let cascade = cascade_id(&db);
        let id = cascade.as_deref().unwrap_or(&info.id);
        let origin = lineage(&db, id, metadata.as_deref())?;
        Ok((cascade, cwd, first_prompt(&db), origin))
    });
    match peeked {
        Ok((cascade, cwd, prompt, (parent, parent_kind))) => {
            if let Some(cascade) = cascade {
                info.id = cascade;
            }
            info.cwd = cwd;
            info.parent = parent;
            info.parent_kind = parent_kind;
            if info.title.is_none() {
                info.title = title_line(prompt.as_deref());
            }
        }
        Err(error) => info.unreadable = Some(format!("{error:#}")),
    }
    (info, activity)
}

/// The conversations of the store, newest activity first. `roots_only` leaves out subagent
/// conversations, which a picker never shows; a fork is a conversation of its own and stays.
// shortcut: no listing cache yet (Claude Code's stamp-keyed one); add it when a store of
// hundreds of conversations lists slowly.
fn list_in(roots: &StoreRoots, harness: HarnessId, roots_only: bool) -> Result<Vec<SessionInfo>> {
    let dir = conversations(roots, harness, "list")?;
    let titles = titles(dir.parent());
    let mut out: Vec<(SessionInfo, Option<SystemTime>)> = conversation_files(&dir)?
        .iter()
        .map(|path| listed(path, &titles))
        .collect();
    out.sort_by(|(a, a_time), (b, b_time)| b_time.cmp(a_time).then_with(|| a.id.cmp(&b.id)));
    Ok(out
        .into_iter()
        .map(|(info, _)| info)
        .filter(|info| !roots_only || !matches!(info.parent_kind, Some(ParentKind::Spawn { .. })))
        .collect())
}

/// The database of the conversation a user typed: its whole id, or the only one it starts.
fn resolve(dir: &Path, typed: &str, label: &str) -> Result<PathBuf> {
    let files = conversation_files(dir)?;
    let matching: Vec<&PathBuf> = match files
        .iter()
        .find(|path| file_id(path).as_deref() == Some(typed))
    {
        Some(exact) => vec![exact],
        None => files
            .iter()
            .filter(|path| file_id(path).is_some_and(|id| id.starts_with(typed)))
            .collect(),
    };
    match matching.as_slice() {
        // The listing's reason, refused (exit 2): no read can open it.
        [one] if one.extension().is_some_and(|e| e == "pb") => {
            Err(Lookup::Unsupported(format!("{}: {LEGACY}", one.display())).into())
        }
        [one] => Ok((*one).clone()),
        [] => Err(Lookup::NotFound(format!("no {label} conversation {typed:?}")).into()),
        several => Err(Lookup::Ambiguous(format!(
            "{typed:?} starts {} {label} conversations",
            several.len()
        ))
        .into()),
    }
}

/// Who produced a user entry: a `USER_INPUT` step is what the person typed.
pub(crate) fn user_origin(raw: &Value) -> crate::reader::origin::Origin {
    use crate::reader::origin::Origin;
    match raw.get("step_type").and_then(Value::as_i64) {
        Some(USER_INPUT) => Origin::Typed,
        _ => Origin::Unknown,
    }
}

impl Reader for Antigravity {
    fn harness(&self) -> HarnessId {
        HarnessId::Antigravity
    }

    fn list(&self, roots: &StoreRoots) -> Result<Vec<SessionInfo>> {
        list_in(roots, HarnessId::Antigravity, true)
    }

    fn list_all(&self, roots: &StoreRoots) -> Result<Vec<SessionInfo>> {
        list_in(roots, HarnessId::Antigravity, false)
    }

    fn read(&self, id: &str, roots: &StoreRoots) -> Result<Session> {
        let dir = conversations(roots, HarnessId::Antigravity, "read")?;
        read_file_for(
            &resolve(&dir, id, "Antigravity CLI")?,
            HarnessId::Antigravity,
        )
    }
}

impl Reader for AntigravityIde {
    fn harness(&self) -> HarnessId {
        HarnessId::AntigravityIde
    }

    fn list(&self, roots: &StoreRoots) -> Result<Vec<SessionInfo>> {
        list_in(roots, HarnessId::AntigravityIde, true)
    }

    fn list_all(&self, roots: &StoreRoots) -> Result<Vec<SessionInfo>> {
        list_in(roots, HarnessId::AntigravityIde, false)
    }

    fn read(&self, id: &str, roots: &StoreRoots) -> Result<Session> {
        let dir = conversations(roots, HarnessId::AntigravityIde, "read")?;
        read_file_for(
            &resolve(&dir, id, "Antigravity IDE")?,
            HarnessId::AntigravityIde,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_uri_becomes_the_path_it_names() {
        assert_eq!(
            path_of_uri("file:///tmp/agy-fixture/project").as_deref(),
            Some("/tmp/agy-fixture/project")
        );
        assert_eq!(
            path_of_uri("file:///C:/work/my%20app").as_deref(),
            Some("C:\\work\\my app")
        );
        assert_eq!(path_of_uri("https://example.com/x"), None);
        assert_eq!(path_of_uri("file://"), None);
    }

    #[test]
    fn a_wrapped_request_is_read_as_what_the_user_typed() {
        let mut encoder = crate::protobuf::Encoder::new();
        encoder.string(
            field::USER_RESPONSE,
            "<USER_REQUEST>\nfix it\n</USER_REQUEST>",
        );
        let bytes = encoder.finish();
        let input = Message::decode(&bytes).unwrap();
        assert_eq!(user_text(&input).as_deref(), Some("fix it"));
        let mut encoder = crate::protobuf::Encoder::new();
        encoder.message(field::USER_ITEMS, |item| {
            item.string(field::ITEM_TEXT, "from ");
        });
        encoder.message(field::USER_ITEMS, |item| {
            item.string(field::ITEM_TEXT, "items");
        });
        let bytes = encoder.finish();
        let input = Message::decode(&bytes).unwrap();
        assert_eq!(user_text(&input).as_deref(), Some("from items"));
    }
}
