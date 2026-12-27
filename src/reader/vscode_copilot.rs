//! The VS Code Copilot Chat reader (`workspaceStorage/<hash>/chatSessions/*.{jsonl,json}` and
//! `globalStorage/emptyWindowChatSessions/*.{jsonl,json}`).
//!
//! VS Code stores Copilot Chat sessions in two formats:
//! - v3 append-only JSONL delta logs: `kind: 0` (initial state `v`), `kind: 1` (set path `k` to
//!   `v`), and `kind: 2` (append/splice array at path `k` with `v`, truncating to `i` first when
//!   `i` is present);
//! - legacy monolithic `.json` snapshots with the same reconstructed top-level shape.
//!
//! Listing (`peek`) reads `.jsonl` files line-by-line without reconstructing full response
//! payloads so multi-megabyte sessions stay cheap to list.

use super::json::title_line;
use super::{Lookup, Reader, SessionInfo};
use crate::model::{
    Entry, HarnessId, Kind, Meta, ModelRef, Reasoning, ResultContent, Session, StepEnd, ToolCall,
    ToolResult,
};
use crate::roots::StoreRoots;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The VS Code Copilot Chat reader.
#[derive(Debug, Clone, Copy, Default)]
pub struct VsCodeCopilot;

/// One discovered chat session file and its workspace folder, if any.
struct Discovered {
    path: PathBuf,
    cwd: Option<String>,
}

/// The store root from `roots`, or a clear refusal when unset.
fn store_root(roots: &StoreRoots, what: &str) -> Result<PathBuf> {
    roots.vscode_copilot_home.clone().ok_or_else(|| {
        Lookup::NoStore(format!(
            "MUKADE_VSCODE_COPILOT_HOME is not set: no VS Code Copilot store to {what}"
        ))
        .into()
    })
}

/// Every session file under `<root>/workspaceStorage/*/chatSessions/` and
/// `<root>/globalStorage/emptyWindowChatSessions/`.
fn discover_files(root: &Path) -> Result<Vec<Discovered>> {
    let mut found = Vec::new();
    let ws_root = root.join("workspaceStorage");
    if let Ok(entries) = std::fs::read_dir(&ws_root) {
        for entry in entries.flatten() {
            let ws_dir = entry.path();
            if !ws_dir.is_dir() {
                continue;
            }
            let chat_dir = ws_dir.join("chatSessions");
            if !chat_dir.is_dir() {
                continue;
            }
            let cwd = workspace_cwd(&ws_dir.join("workspace.json"));
            collect_chat_files(&chat_dir, cwd.as_deref(), &mut found);
        }
    }
    let empty_dir = root.join("globalStorage").join("emptyWindowChatSessions");
    if empty_dir.is_dir() {
        collect_chat_files(&empty_dir, None, &mut found);
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

fn collect_chat_files(dir: &Path, cwd: Option<&str>, out: &mut Vec<Discovered>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if path.is_file() && matches!(ext, Some("jsonl" | "json")) {
            out.push(Discovered {
                path,
                cwd: cwd.map(str::to_owned),
            });
        }
    }
}

/// Decode the `folder` or `workspace` URI from a VS Code `workspace.json` into a local path.
fn workspace_cwd(workspace_json: &Path) -> Option<String> {
    let text = std::fs::read_to_string(workspace_json).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let uri = value
        .get("folder")
        .and_then(Value::as_str)
        .or_else(|| value.get("workspace").and_then(Value::as_str))?;
    path_of_file_uri(uri)
}

/// Decode a `file://` URI into a local path (Windows drive paths normalized with `\`).
fn path_of_file_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if rest.is_empty() {
        return None;
    }
    let decoded = percent_decode(rest);
    // `file:///c%3A/work/repo` -> `/c:/work/repo` -> `C:\work\repo`
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        let drive = (bytes[1] as char).to_ascii_uppercase();
        let tail = decoded[2..].replace('/', "\\");
        return Some(format!("{drive}{tail}"));
    }
    Some(decoded)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn file_id(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn format_millis(ms: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn format_system_time(time: SystemTime) -> String {
    let dur = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let dt = DateTime::<Utc>::from_timestamp(dur.as_secs() as i64, dur.subsec_nanos())
        .unwrap_or_else(Utc::now);
    dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn modified_time(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// Upper bound on sparse array indices in VS Code Copilot JSONL delta patches so a corrupted
/// or untrusted delta log cannot overflow `idx + 1` or allocate gigabytes per patch line.
const MAX_PATCH_ARRAY_LEN: usize = 65_536;

fn checked_patch_index(part: &Value) -> Option<usize> {
    usize::try_from(part.as_u64()?)
        .ok()
        .filter(|&idx| idx < MAX_PATCH_ARRAY_LEN)
}

/// Apply one VS Code JSONL delta patch to `state`.
fn apply_patch(state: &mut Value, patch: Value) {
    let Some(obj) = patch.as_object() else {
        return;
    };
    let Some(kind) = obj.get("kind").and_then(Value::as_u64) else {
        return;
    };
    if kind == 0 {
        if let Some(v) = obj.get("v") {
            *state = v.clone();
        }
        return;
    }
    let Some(path) = obj.get("k").and_then(Value::as_array) else {
        return;
    };
    if path.is_empty() {
        return;
    }
    let v = obj.get("v").cloned().unwrap_or(Value::Null);
    let mut cur = state;
    for part in &path[..path.len() - 1] {
        if let Some(key) = part.as_str() {
            if !cur.is_object() {
                *cur = json!({});
            }
            cur = cur
                .as_object_mut()
                .expect("object")
                .entry(key.to_string())
                .or_insert_with(|| json!({}));
        } else if let Some(idx) = checked_patch_index(part) {
            if !cur.is_array() {
                *cur = json!([]);
            }
            let arr = cur.as_array_mut().expect("array");
            if arr.len() <= idx {
                arr.resize_with(idx + 1, || json!({}));
            }
            cur = &mut arr[idx];
        } else {
            return;
        }
    }
    let last = &path[path.len() - 1];
    match kind {
        1 => {
            if let Some(key) = last.as_str() {
                if !cur.is_object() {
                    *cur = json!({});
                }
                cur.as_object_mut()
                    .expect("object")
                    .insert(key.to_string(), v);
            } else if let Some(idx) = checked_patch_index(last) {
                if !cur.is_array() {
                    *cur = json!([]);
                }
                let arr = cur.as_array_mut().expect("array");
                if arr.len() <= idx {
                    arr.resize_with(idx + 1, || Value::Null);
                }
                arr[idx] = v;
            }
        }
        2 => {
            let splice_at = obj
                .get("i")
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok());
            let target = if let Some(key) = last.as_str() {
                if !cur.is_object() {
                    *cur = json!({});
                }
                cur.as_object_mut()
                    .expect("object")
                    .entry(key.to_string())
                    .or_insert_with(|| json!([]))
            } else if let Some(idx) = checked_patch_index(last) {
                if !cur.is_array() {
                    *cur = json!([]);
                }
                let arr = cur.as_array_mut().expect("array");
                if arr.len() <= idx {
                    arr.resize_with(idx + 1, || json!([]));
                }
                &mut arr[idx]
            } else {
                return;
            };
            if !target.is_array() {
                *target = json!([]);
            }
            let arr = target.as_array_mut().expect("array");
            if let Some(at) = splice_at {
                arr.truncate(at);
            }
            match v {
                Value::Array(items) => {
                    let room = MAX_PATCH_ARRAY_LEN.saturating_sub(arr.len());
                    arr.extend(items.into_iter().take(room));
                }
                other if arr.len() < MAX_PATCH_ARRAY_LEN => arr.push(other),
                _ => {}
            }
        }
        _ => {}
    }
}

/// Reconstruct the session state object from a `.jsonl` delta log or a legacy `.json` snapshot.
fn load_state(path: &Path) -> Result<Value> {
    if path.extension().and_then(|e| e.to_str()) == Some("json") {
        let text =
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        return serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()));
    }
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut state = Value::Null;
    let mut line = String::new();
    let mut saw_any = false;
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .with_context(|| format!("read {}", path.display()))?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let patch: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            // A live session may have a half-written last line: stop cleanly if we already have state.
            Err(error) if saw_any => {
                let _ = error;
                break;
            }
            Err(error) => {
                return Err(error).with_context(|| format!("parse {}", path.display()));
            }
        };
        saw_any = true;
        apply_patch(&mut state, patch);
    }
    if !state.is_object() {
        anyhow::bail!("{}: no valid VS Code Copilot session state", path.display());
    }
    Ok(state)
}

/// Lightweight listing peek: extracts `sessionId`, `customTitle`, first prompt and creation time
/// without holding multi-megabyte response payloads in memory.
fn peek_file(path: &Path, cwd: Option<String>) -> (SessionInfo, Option<SystemTime>) {
    let mtime = modified_time(path);
    let fallback_id = file_id(path);
    let mut info = SessionInfo {
        id: fallback_id.clone(),
        cwd,
        updated: mtime.map(format_system_time),
        path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let result = if path.extension().and_then(|e| e.to_str()) == Some("json") {
        peek_json(path)
    } else {
        peek_jsonl(path, true)
    };
    match result {
        Ok((id, title, created_ms)) => {
            if let Some(id) = id
                && !id.is_empty()
            {
                info.id = id;
            }
            info.title = title;
            if info.updated.is_none() {
                info.updated = created_ms.and_then(format_millis);
            }
        }
        Err(error) => info.unreadable = Some(format!("{error:#}")),
    }
    (info, mtime)
}

fn peek_json(path: &Path) -> Result<(Option<String>, Option<String>, Option<i64>)> {
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let val: Value =
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    let id = val
        .get("sessionId")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let custom_title = val
        .get("customTitle")
        .and_then(Value::as_str)
        .and_then(|s| title_line(Some(s)));
    let first_prompt = val
        .get("requests")
        .and_then(Value::as_array)
        .and_then(|reqs| reqs.first())
        .and_then(request_prompt)
        .and_then(|s| title_line(Some(&s)));
    let created = val.get("creationDate").and_then(Value::as_i64);
    Ok((id, custom_title.or(first_prompt), created))
}

fn peek_jsonl(path: &Path, details: bool) -> Result<(Option<String>, Option<String>, Option<i64>)> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut session_id = None;
    let mut custom_title = None;
    let mut first_prompt = None;
    let mut created_ms = None;
    let mut saw_first = false;
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .with_context(|| format!("read {}", path.display()))?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // The usual append/set patches start with their kind. Always examine snapshots and
        // other layouts: a later snapshot can reopen the chat with a different sessionId.
        if saw_first && (trimmed.starts_with("{\"kind\":1,") || trimmed.starts_with("{\"kind\":2,"))
        {
            let wants_title = details && trimmed.contains("\"customTitle\"");
            let wants_req = details && first_prompt.is_none() && trimmed.contains("\"requests\"");
            if !wants_title && !wants_req && !trimmed.contains("\"sessionId\"") {
                if serde_json::from_str::<serde::de::IgnoredAny>(trimmed).is_err() {
                    break;
                }
                continue;
            }
        }
        let Ok(obj) = serde_json::from_str::<Value>(trimmed) else {
            if !saw_first {
                anyhow::bail!("invalid JSONL header in {}", path.display());
            }
            break;
        };
        let kind = obj.get("kind").and_then(Value::as_u64);
        if kind == Some(0) {
            saw_first = true;
            if let Some(v) = obj.get("v") {
                session_id = v
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if details {
                    created_ms = v.get("creationDate").and_then(Value::as_i64);
                    custom_title = title_line(v.get("customTitle").and_then(Value::as_str));
                    first_prompt = v
                        .get("requests")
                        .and_then(Value::as_array)
                        .and_then(|reqs| reqs.first())
                        .and_then(request_prompt)
                        .and_then(|s| title_line(Some(&s)));
                }
            }
            continue;
        }
        let key_path = obj.get("k").and_then(Value::as_array);
        if kind == Some(1) && key_path.is_some_and(|k| k.len() == 1 && k[0] == "sessionId") {
            session_id = obj["v"].as_str().map(str::to_owned);
        }
        if details && let Some(k) = key_path {
            if k.len() == 1 && k[0].as_str() == Some("customTitle") {
                if let Some(t) = obj.get("v").and_then(Value::as_str) {
                    custom_title = title_line(Some(t));
                }
            } else if first_prompt.is_none()
                && k.len() == 1
                && k[0].as_str() == Some("requests")
                && let Some(reqs) = obj.get("v").and_then(Value::as_array)
            {
                first_prompt = reqs
                    .first()
                    .and_then(request_prompt)
                    .and_then(|s| title_line(Some(&s)));
            }
        }
    }
    if !saw_first {
        anyhow::bail!("empty VS Code Copilot session {}", path.display());
    }
    Ok((session_id, custom_title.or(first_prompt), created_ms))
}

fn request_prompt(req: &Value) -> Option<String> {
    let msg = req.get("message")?;
    msg.get("text")
        .and_then(Value::as_str)
        .or_else(|| msg.get("value").and_then(Value::as_str))
        .map(str::to_owned)
}

fn parse_model(raw: &str) -> ModelRef {
    match raw.split_once('/') {
        Some((provider, id)) if !provider.is_empty() && !id.is_empty() => ModelRef {
            provider: Some(provider.to_string()),
            id: id.to_string(),
        },
        _ => ModelRef {
            provider: None,
            id: raw.to_string(),
        },
    }
}

fn markdown_value(value: Option<&Value>) -> Option<String> {
    let val = value?;
    if let Some(s) = val.as_str() {
        return Some(s.to_string());
    }
    val.get("value").and_then(Value::as_str).map(str::to_owned)
}

fn extract_tool_result(item: &Value) -> String {
    if let Some(rd) = item.get("resultDetails") {
        if let Some(s) = rd.as_str() {
            return s.to_string();
        }
        if let Some(arr) = rd.as_array() {
            let parts: Vec<String> = arr
                .iter()
                .filter_map(|part| {
                    part.as_str()
                        .map(str::to_owned)
                        .or_else(|| part.get("value").and_then(Value::as_str).map(str::to_owned))
                })
                .collect();
            if !parts.is_empty() {
                return parts.join("\n");
            }
        }
        if let Some(obj) = rd.as_object() {
            if let Some(output) = obj.get("output").and_then(Value::as_array) {
                let parts: Vec<String> = output
                    .iter()
                    .filter_map(|p| p.get("value").and_then(Value::as_str).map(str::to_owned))
                    .collect();
                if !parts.is_empty() {
                    return parts.join("\n");
                }
            }
            if let Some(input) = obj.get("input").and_then(Value::as_str) {
                return input.to_string();
            }
        }
    }
    markdown_value(item.get("pastTenseMessage"))
        .or_else(|| markdown_value(item.get("invocationMessage")))
        .unwrap_or_default()
}

/// Read one VS Code Copilot session file directly.
pub fn read_file(path: &Path) -> Result<Session> {
    let cwd = path
        .parent()
        .and_then(|chat_dir| {
            (chat_dir.file_name().and_then(|n| n.to_str()) == Some("chatSessions"))
                .then(|| chat_dir.parent().map(|ws| ws.join("workspace.json")))
                .flatten()
        })
        .and_then(|wsj| workspace_cwd(&wsj));
    read_file_with_cwd(path, cwd)
}

fn read_file_with_cwd(path: &Path, cwd: Option<String>) -> Result<Session> {
    let state = load_state(path)?;
    let version = state
        .get("version")
        .and_then(Value::as_u64)
        .map(|v| format!("v{v}"))
        .unwrap_or_else(|| "unknown".into());
    let id = state
        .get("sessionId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| file_id(path));
    let created = state
        .get("creationDate")
        .and_then(Value::as_i64)
        .and_then(format_millis);
    let mut updated = state
        .get("lastMessageDate")
        .and_then(Value::as_i64)
        .and_then(format_millis);
    let mut entries = Vec::new();
    let mut models = Vec::new();
    let mut seen_models = HashSet::new();
    let mut seq = 0usize;

    let requests = state
        .get("requests")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    for req in requests {
        let req_time = req
            .get("timestamp")
            .and_then(Value::as_i64)
            .and_then(format_millis);
        let resp_time = req
            .get("responseTimestamp")
            .and_then(Value::as_i64)
            .and_then(format_millis);
        if let Some(t) = resp_time.as_ref().or(req_time.as_ref()) {
            updated = Some(t.clone());
        }
        let req_id = req
            .get("requestId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let is_system = req
            .get("isSystemInitiated")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        if let Some(prompt) = request_prompt(req) {
            seq += 1;
            entries.push(Entry {
                id: req_id.clone().unwrap_or_else(|| format!("u-{seq}")),
                kind: Kind::User {
                    text: prompt,
                    attachments: Vec::new(),
                },
                raw: vec![json!({
                    "role": "user",
                    "isSystemInitiated": is_system,
                    "timestamp": req_time,
                })],
            });
        }

        let model = req
            .get("modelId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|m| {
                let mr = parse_model(m);
                if seen_models.insert(m.to_string()) {
                    models.push(mr.clone());
                }
                mr
            });

        let mut text_parts = Vec::new();
        let mut reasoning = Vec::new();
        let mut calls = Vec::new();
        let mut results = Vec::new();

        if let Some(response) = req.get("response").and_then(Value::as_array) {
            for item in response {
                let Some(obj) = item.as_object() else {
                    continue;
                };
                match obj.get("kind").and_then(Value::as_str) {
                    None => {
                        if let Some(val) = obj.get("value").and_then(Value::as_str)
                            && !val.is_empty()
                        {
                            text_parts.push(val.to_string());
                        }
                    }
                    Some("thinking") => {
                        let thought = match obj.get("value") {
                            Some(Value::String(s)) => s.clone(),
                            Some(Value::Array(arr)) => arr
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join("\n"),
                            _ => String::new(),
                        };
                        if !thought.is_empty() {
                            reasoning.push(Reasoning {
                                text: thought,
                                opaque: None,
                            });
                        }
                    }
                    Some("toolInvocationSerialized") => {
                        let call_id = obj
                            .get("toolCallId")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("call-{}", calls.len() + 1));
                        let source_name = obj
                            .get("toolId")
                            .and_then(Value::as_str)
                            .unwrap_or("tool")
                            .to_string();
                        let input = obj.get("toolSpecificData").cloned().unwrap_or_else(|| {
                            let inv =
                                markdown_value(obj.get("invocationMessage")).unwrap_or_default();
                            json!({ "invocation": inv })
                        });
                        calls.push(ToolCall {
                            id: call_id.clone(),
                            source_name,
                            canonical: None,
                            input,
                        });
                        let result_text = extract_tool_result(item);
                        results.push(ToolResult {
                            call_id,
                            content: ResultContent::Text(result_text),
                            is_error: false,
                            truncated_by_source: false,
                        });
                    }
                    _ => {}
                }
            }
        }

        let error_message = req
            .get("result")
            .and_then(|r| r.get("errorDetails"))
            .and_then(|e| e.get("message"))
            .and_then(Value::as_str);
        if let Some(err) = error_message
            && text_parts.is_empty()
        {
            text_parts.push(err.to_string());
        }
        let end = if error_message.is_some() {
            StepEnd::Error
        } else {
            StepEnd::Completed
        };

        let text = text_parts.join("");
        if !text.is_empty() || !reasoning.is_empty() || !calls.is_empty() {
            seq += 1;
            let step_id = req
                .get("responseId")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("a-{seq}"));
            entries.push(Entry {
                id: step_id,
                kind: Kind::Step {
                    text: if text.is_empty() {
                        Vec::new()
                    } else {
                        vec![text]
                    },
                    reasoning,
                    calls,
                    end,
                    model,
                },
                raw: vec![json!({
                    "role": "assistant",
                    "timestamp": resp_time,
                    "promptTokens": req.get("promptTokens"),
                    "completionTokens": req.get("completionTokens"),
                })],
            });
            if !results.is_empty() {
                seq += 1;
                entries.push(Entry {
                    id: format!("r-{seq}"),
                    kind: Kind::Results { results },
                    raw: Vec::new(),
                });
            }
        }
    }

    let first_prompt = entries.iter().find_map(|entry| match &entry.kind {
        Kind::User { text, .. } => title_line(Some(text)),
        _ => None,
    });
    let title = state
        .get("customTitle")
        .and_then(Value::as_str)
        .and_then(|s| title_line(Some(s)))
        .or(first_prompt);
    let updated = updated
        .or_else(|| modified_time(path).map(format_system_time))
        .or_else(|| created.clone());

    Ok(Session {
        meta: Meta {
            harness: HarnessId::VsCodeCopilot,
            harness_version: version,
            id,
            cwd,
            title,
            updated,
            created,
            models,
            git_branch: None,
            parent: None,
            parent_kind: None,
            source_path: Some(path.to_string_lossy().into_owned()),
            source_sha256: None,
        },
        entries,
        branches: Vec::new(),
    })
}

/// Who produced a user entry: `isSystemInitiated: true` is injected; otherwise typed.
pub(crate) fn user_origin(raw: &Value) -> crate::reader::origin::Origin {
    use crate::reader::origin::Origin;
    if raw.get("role").and_then(Value::as_str) != Some("user") {
        return Origin::Unknown;
    }
    match raw.get("isSystemInitiated").and_then(Value::as_bool) {
        Some(true) => Origin::Injected("system_initiated"),
        _ => Origin::Typed,
    }
}

impl Reader for VsCodeCopilot {
    fn harness(&self) -> HarnessId {
        HarnessId::VsCodeCopilot
    }

    fn list(&self, roots: &StoreRoots) -> Result<Vec<SessionInfo>> {
        let root = store_root(roots, "list")?;
        let mut index = IdIndex::open(&root);
        let mut out: Vec<(SessionInfo, Option<SystemTime>)> = discover_files(&root)?
            .into_iter()
            .map(|d| {
                let stamp = index.stamp(&d.path);
                if let Some(cached) = index.cached_listing(&d.path, stamp.as_deref(), &d.cwd) {
                    return cached;
                }
                let (info, time) = peek_file(&d.path, d.cwd);
                if info.unreadable.is_none() {
                    index.remember_listing(&d.path, stamp, &info);
                }
                (info, time)
            })
            .collect();
        index.save();
        out.sort_by(|(a, a_time), (b, b_time)| b_time.cmp(a_time).then_with(|| a.id.cmp(&b.id)));
        Ok(out.into_iter().map(|(info, _)| info).collect())
    }

    fn read(&self, id: &str, roots: &StoreRoots) -> Result<Session> {
        let root = store_root(roots, "read")?;
        let files = discover_files(&root)?;
        let one = find_chat(&root, &files, id)?;
        let session = read_file_with_cwd(&one.path, one.cwd.clone())?;
        if !session.meta.id.starts_with(id) && !file_id(&one.path).starts_with(id) {
            return Err(Lookup::NotFound(format!(
                "VS Code Copilot session {id:?} changed while it was read"
            ))
            .into());
        }
        Ok(session)
    }
}

fn recorded_id(path: &Path) -> Result<Option<String>> {
    if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
        return Ok(peek_jsonl(path, false)?.0);
    }
    #[derive(serde::Deserialize)]
    struct SnapshotId {
        #[serde(rename = "sessionId")]
        id: Option<Value>,
    }
    let snapshot: SnapshotId = serde_json::from_reader(BufReader::new(File::open(path)?))?;
    Ok(snapshot
        .id
        .as_ref()
        .and_then(Value::as_str)
        .map(str::to_owned))
}

// A metadata change, such as a same-length restoration with the old mtime, invalidates the ID.
#[cfg(unix)]
fn change_stamp(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = path.metadata().ok()?;
    Some(format!(
        "{}:{}:{}:{}",
        m.dev(),
        m.ino(),
        m.ctime(),
        m.ctime_nsec()
    ))
}

#[cfg(windows)]
fn change_stamp(path: &Path) -> Option<String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_BASIC_INFO, FileBasicInfo, GetFileInformationByHandleEx,
    };
    let file = File::open(path).ok()?;
    let mut info = FILE_BASIC_INFO::default();
    // SAFETY: the File owns the live handle and info is an aligned output buffer of the size
    // FileBasicInfo requires.
    let found = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileBasicInfo,
            (&raw mut info).cast(),
            std::mem::size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    let (volume, index_high, index_low) = crate::portable::windows_file_identity(&file).ok()?;
    (found != 0).then(|| {
        format!(
            "{volume}:{index_high}:{index_low}:{}:{}",
            info.CreationTime, info.ChangeTime
        )
    })
}

/// A listing seeds the index. Direct lookups only scan logs that have no matching file stamp.
struct IdIndex {
    cache: Option<(PathBuf, String)>,
    saved: serde_json::Map<String, Value>,
    current: serde_json::Map<String, Value>,
}

impl IdIndex {
    fn open(root: &Path) -> Self {
        let cache = crate::cache::dir()
            .zip(std::path::absolute(root).ok())
            .map(|(dir, root)| {
                (
                    dir,
                    crate::cache::table_name("copilot-ids", &root.to_string_lossy()),
                )
            });
        let saved = cache
            .as_ref()
            .map(|(dir, name)| crate::cache::load_table(dir, name))
            .unwrap_or_default();
        Self {
            cache,
            saved,
            current: serde_json::Map::new(),
        }
    }

    fn stamp(&self, path: &Path) -> Option<String> {
        self.cache.as_ref()?;
        Some(format!(
            "{}|{}",
            crate::cache::identity(path)?,
            change_stamp(path)?
        ))
    }

    fn remember(&mut self, path: &Path, stamp: Option<String>, id: &str) {
        if let Some(stamp) = stamp
            && self.stamp(path).as_deref() == Some(stamp.as_str())
        {
            self.current.insert(stamp, json!(id));
        }
    }

    fn remember_listing(&mut self, path: &Path, stamp: Option<String>, info: &SessionInfo) {
        if let Some(stamp) = stamp
            && self.stamp(path).as_deref() == Some(stamp.as_str())
        {
            self.current.insert(
                stamp,
                json!({
                    "listed": true,
                    "id": info.id,
                    "title": info.title,
                    "updated": info.updated,
                }),
            );
        }
    }

    fn cached_listing(
        &mut self,
        path: &Path,
        stamp: Option<&str>,
        cwd: &Option<String>,
    ) -> Option<(SessionInfo, Option<SystemTime>)> {
        let stamp = stamp?;
        let entry = self.saved.get(stamp)?;
        if entry.get("listed").and_then(Value::as_bool) != Some(true) {
            return None;
        }
        let id = entry.get("id").and_then(Value::as_str)?.to_owned();
        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let updated = entry
            .get("updated")
            .and_then(Value::as_str)
            .map(str::to_owned);
        self.current.insert(stamp.to_owned(), entry.clone());
        let info = SessionInfo {
            id,
            title,
            cwd: cwd.clone(),
            updated,
            path: path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        Some((info, modified_time(path)))
    }

    fn id(&mut self, path: &Path) -> String {
        let stamp = self.stamp(path);
        if let Some(stamp) = stamp.as_ref()
            && let Some(entry) = self.saved.get(stamp)
            && let Some(id) = entry
                .as_str()
                .or_else(|| entry.get("id").and_then(Value::as_str))
        {
            let id = id.to_string();
            self.current.insert(stamp.clone(), entry.clone());
            return id;
        }
        let Ok(found) = recorded_id(path) else {
            return file_id(path);
        };
        let id = found
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| file_id(path));
        self.remember(path, stamp, &id);
        id
    }

    fn save(self) {
        if self.current != self.saved
            && let Some((dir, name)) = self.cache
        {
            crate::cache::store_table(&dir, &name, &self.current);
        }
    }
}

/// The chat `id` names, as the listing names it: the `sessionId` the chat records, else its file's
/// name ([`peek_file`]). A file's own name still finds it when no chat records that id; then the
/// start of either, when it is one chat's alone.
fn find_chat<'a>(root: &Path, files: &'a [Discovered], id: &str) -> Result<&'a Discovered> {
    let mut index = IdIndex::open(root);
    let listed: Vec<_> = files
        .iter()
        .map(|file| (file, index.id(&file.path)))
        .collect();
    index.save();
    let exact: Vec<&Discovered> = listed
        .iter()
        .filter(|(_, listed)| listed == id)
        .map(|(d, _)| *d)
        .collect();
    let named: Vec<&Discovered> = files.iter().filter(|d| file_id(&d.path) == id).collect();
    let matching = if !exact.is_empty() {
        exact
    } else if !named.is_empty() {
        named
    } else {
        listed
            .into_iter()
            .filter(|(d, listed)| listed.starts_with(id) || file_id(&d.path).starts_with(id))
            .map(|(d, _)| d)
            .collect()
    };
    match matching.as_slice() {
        [one] => Ok(*one),
        [] => Err(Lookup::NotFound(format!("no VS Code Copilot session {id:?}")).into()),
        several => Err(Lookup::Ambiguous(format!(
            "{id:?} names {} VS Code Copilot sessions",
            several.len()
        ))
        .into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vscode_workspace_uri_becomes_the_local_path() {
        assert_eq!(
            path_of_file_uri("file:///c%3A/work/my%20app").as_deref(),
            Some("C:\\work\\my app")
        );
        assert_eq!(
            path_of_file_uri("file:///home/dev/project").as_deref(),
            Some("/home/dev/project")
        );
        assert_eq!(path_of_file_uri("https://example.com/a"), None);
    }

    #[test]
    fn delta_patches_apply_set_append_and_splice() {
        let mut state = Value::Null;
        apply_patch(
            &mut state,
            json!({"kind": 0, "v": {"version": 3, "requests": ["a", "b"]}}),
        );
        apply_patch(
            &mut state,
            json!({"kind": 1, "k": ["customTitle"], "v": "Hello"}),
        );
        apply_patch(
            &mut state,
            json!({"kind": 2, "k": ["requests"], "v": ["c"]}),
        );
        assert_eq!(state["customTitle"], "Hello");
        assert_eq!(state["requests"], json!(["a", "b", "c"]));
        // Splice at index 1 replaces everything from 1 onward.
        apply_patch(
            &mut state,
            json!({"kind": 2, "k": ["requests"], "i": 1, "v": ["x", "y"]}),
        );
        assert_eq!(state["requests"], json!(["a", "x", "y"]));
    }

    #[test]
    fn delta_patches_ignore_overflowing_or_huge_sparse_indices() {
        let mut state = json!({"requests": ["keep"]});
        for huge in [u64::MAX, u32::MAX as u64, (MAX_PATCH_ARRAY_LEN as u64)] {
            apply_patch(
                &mut state,
                json!({"kind": 1, "k": ["requests", huge, "message"], "v": "drop"}),
            );
            apply_patch(
                &mut state,
                json!({"kind": 1, "k": ["requests", huge], "v": "drop"}),
            );
            apply_patch(
                &mut state,
                json!({"kind": 2, "k": ["requests", huge], "v": ["drop"]}),
            );
        }
        assert_eq!(state["requests"], json!(["keep"]));
    }
}
