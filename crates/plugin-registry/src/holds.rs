//! Retry delays for Antigravity replacements refused because the folder was in use. Process
//! names help explain the refusal, but do not prove which process holds the folder.
use crate::{native, storage::*};
use anyhow::Result;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const FILE: &str = "holds.json";
const RETRY_DELAY_SECONDS: u64 = 60;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn retry_at(hold: &Value) -> u64 {
    hold["retry_at"].as_u64().unwrap_or_default()
}

fn waiting_until(hold: &Value, time: u64) -> bool {
    let remaining = retry_at(hold).saturating_sub(time);
    (1..=RETRY_DELAY_SECONDS).contains(&remaining)
}

fn key(target_id: &str, plugin_id: &str) -> String {
    format!("{target_id}/{plugin_id}")
}

/// Every hold recorded; none when the file is missing.
pub fn read(root: &Path) -> Result<Value> {
    optional(&root.join(FILE))
}

/// Records a bounded delay, including when Windows did not identify a candidate session.
pub fn record(root: &Path, op: &Value, busy: &native::InUse) -> Result<()> {
    let (tid, pid) = (str_field(op, "target_id")?, str_field(op, "plugin_id")?);
    let mut holds = read(root)?;
    if !holds.is_object() {
        holds = json!({});
    }
    let sessions: Vec<Value> = busy
        .sessions
        .iter()
        .map(|s| json!({"pid":s.pid,"projects":s.projects}))
        .collect();
    holds[key(tid, pid)] = json!({"target_id":tid,"plugin_id":pid,"plugin":busy.plugin,
        "image":busy.image,"sessions":sessions,"retry_at":now().saturating_add(RETRY_DELAY_SECONDS)});
    write(&root.join(FILE), &holds)
}

/// Forgets the hold of `op`'s plugin on its target once an operation of it went through.
pub fn release(root: &Path, op: &Value) -> Result<()> {
    let path = root.join(FILE);
    let (Some(tid), Some(pid)) = (op["target_id"].as_str(), op["plugin_id"].as_str()) else {
        return Ok(());
    };
    if !path.exists() {
        return Ok(());
    }
    let mut holds = read(root)?;
    if holds
        .as_object_mut()
        .and_then(|h| h.remove(&key(tid, pid)))
        .is_some()
    {
        write(&path, &holds)?;
    }
    Ok(())
}

pub fn forget_target(root: &Path, id: &str) -> Result<()> {
    let mut holds = read(root)?;
    if let Some(entries) = holds.as_object_mut() {
        let before = entries.len();
        entries.retain(|_, hold| hold["target_id"] != id);
        if before != entries.len() {
            write(&root.join(FILE), &holds)?;
        }
    }
    Ok(())
}

/// Holds expire even if a candidate session remains open. If all named candidates closed
/// already, an explicit plan can retry immediately.
pub fn live(holds: &Value, target_id: &str) -> Vec<(String, String)> {
    let time = now();
    let mut running: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    let mut held = vec![];
    for hold in holds.as_object().into_iter().flat_map(|h| h.values()) {
        let (Some(plugin_id), Some(plugin), Some(image)) = (
            hold["plugin_id"].as_str(),
            hold["plugin"].as_str(),
            hold["image"].as_str(),
        ) else {
            continue;
        };
        if hold["target_id"] != target_id || !waiting_until(hold, time) {
            continue;
        }
        let recorded = hold["sessions"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if recorded.is_empty() {
            held.push((plugin_id.to_owned(), native::held(plugin, &[])));
            continue;
        }
        let alive = running
            .entry(image.to_owned())
            .or_insert_with(|| native::running(image));
        let sessions: Vec<native::Session> = recorded
            .iter()
            .filter_map(|s| {
                let pid = u32::try_from(s["pid"].as_u64()?).ok()?;
                let projects = s["projects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect();
                alive
                    .contains(&pid)
                    .then_some(native::Session { pid, projects })
            })
            .collect();
        if !sessions.is_empty() {
            held.push((plugin_id.to_owned(), native::held(plugin, &sessions)));
        }
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hold_expires_even_if_a_candidate_session_is_still_open() {
        let hold = json!({"retry_at":100,"sessions":[{"pid":1,"projects":["another"]}]});
        assert!(waiting_until(&hold, 99));
        assert!(!waiting_until(&hold, 100));
        assert!(
            !waiting_until(&hold, 30),
            "a backwards clock cannot extend the delay indefinitely"
        );
    }
}
