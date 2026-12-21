//! When the registry last compared the installed plugins with the desired ones, and when it last
//! brought a target in line: `<data>/sync-status.json`, read into every snapshot as `sync`.
//! The overall fields describe the last full plan; a plan for one target moves only that
//! target's `checked`. `errors` counts the sources the last full check could not resolve.
use crate::storage::{event, id, read, write};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

const FILE: &str = "sync-status.json";

fn invalidate(state: &mut Value) {
    state["plan_id"] = Value::Null;
    state["observation"] = json!(uuid::Uuid::new_v4().to_string());
}

/// A full plan stays applicable until its inputs or observation change.
pub fn current_plan(root: &Path, state: &Value, revision: &Value) -> Option<Value> {
    let plan_id = state["plan_id"].as_str()?;
    id(plan_id).ok()?;
    let plan = read(&root.join("plans").join(format!("{plan_id}.json"))).ok()?;
    (plan["id"] == plan_id && plan["revision"] == *revision).then_some(plan)
}

/// The desktop can still read the last full plan's warnings when its plan ID is gone.
/// They expire with the counts that relied on the same inventory.
pub(crate) fn clear_observation(state: &mut Value) {
    state["pending"] = Value::Null;
    state["blockers"] = Value::Null;
    clear_plan_details(state);
}

fn clear_plan_details(state: &mut Value) {
    if let Some(entry) = state.as_object_mut() {
        for field in ["inventory_hash", "warnings", "overlaps", "surface_warnings"] {
            entry.remove(field);
        }
    }
}

/// A scan or a writer can supersede an observation even with no published plan.
pub fn invalidate_plan(root: &Path, counts: bool) -> Result<()> {
    let mut state = load(root)?;
    invalidate(&mut state);
    if counts {
        clear_observation(&mut state);
    }
    write(&root.join(FILE), &state)
}

/// The state before any check, and what a record that cannot be read stands for.
pub(crate) fn unrecorded() -> Value {
    json!({"last_check":null,"last_sync":null,"revision":null,"pending":null,"blockers":null,"errors":null,"targets":{}})
}

/// The recorded state, or the state before any check when nothing was recorded yet. The record
/// is derived state: a file that cannot be read or does not have the shape is no record at all,
/// never an error that stops every action, and the next check or sync writes it again.
pub fn load(root: &Path) -> Result<Value> {
    let Ok(mut state) = read(&root.join(FILE)) else {
        return Ok(unrecorded());
    };
    if !state["targets"].is_object() {
        return Ok(unrecorded());
    }
    // A record written before `errors` existed has none: that is not a count of zero.
    if state.get("errors").is_none() {
        state["errors"] = Value::Null;
    }
    Ok(state)
}

/// Records a calculated plan: the targets it compared get its time as `checked`; a full plan
/// (`full`, every enabled target) also sets the overall time, revision, and operation and
/// blocker counts. `errors` is the number of sources a `check` could not resolve; a plan
/// resolves none, so it passes `None` and the count stays as the last check left it.
pub fn record_check(
    root: &Path,
    plan: &Value,
    checked: &[&str],
    full: bool,
    sources: Option<(Option<&std::collections::BTreeSet<String>>, &[String])>,
) -> Result<()> {
    let mut state = load(root)?;
    let time = plan["created"].clone();
    ensure!(time.is_string(), "Plan has no creation time");
    if full {
        if let Some(entry) = state.as_object_mut() {
            entry.remove("installed_since");
        }
        state["last_check"] = time.clone();
        state["revision"] = plan["revision"].clone();
        state["plan_id"] = plan["id"].clone();
        state["observation"] = plan["id"].clone();
        // A settings change retires the applicable plan but keeps its counts and warnings.
        state["inventory_hash"] = plan["inventory_hash"].clone();
        state["pending"] = json!(plan["operations"].as_array().context("operations")?.len());
        state["blockers"] = json!(plan["blockers"].as_array().context("blockers")?.len());
        state["warnings"] = plan.get("warnings").cloned().unwrap_or_else(|| json!([]));
        state["overlaps"] = plan.get("overlaps").cloned().unwrap_or_else(|| json!([]));
        state["surface_warnings"] = plan
            .get("surface_warnings")
            .cloned()
            .unwrap_or_else(|| json!([]));
        if let Some((selected, failed)) = sources {
            let mut unresolved: std::collections::BTreeSet<String> = match selected {
                Some(selected) => state["unresolved_sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|name| !selected.contains(*name))
                    .map(str::to_owned)
                    .collect(),
                None => std::collections::BTreeSet::new(),
            };
            unresolved.extend(failed.iter().cloned());
            state["errors"] = json!(unresolved.len());
            state["unresolved_sources"] = json!(unresolved);
        }
    }
    for id in checked {
        target(&mut state, id)["checked"] = time.clone();
    }
    write(&root.join(FILE), &state)
}

/// The registry revision moved from `from` to `to` by a change that does not alter what a sync
/// would do (a setting): the last full plan describes the registry as well as before, so its
/// recorded revision follows. It does nothing when the recorded revision is not `from` (no plan
/// yet, or the plan was already out of date for another change) and then writes no file.
pub fn carry_revision(root: &Path, from: u64, to: u64) -> Result<()> {
    let mut state = load(root)?;
    if state["revision"].as_u64() != Some(from) {
        return Ok(());
    }
    state["revision"] = json!(to);
    invalidate(&mut state);
    write(&root.join(FILE), &state)
}

/// A target left the registry: its times go with it, or a new target given the same id would
/// start with the removed one's `synced` and `checked`. It writes no file when it had none.
pub fn forget_target(root: &Path, id: &str) -> Result<()> {
    let mut state = load(root)?;
    let removed = state["targets"]
        .as_object_mut()
        .and_then(|all| all.remove(id));
    if removed.is_none() {
        return Ok(());
    }
    write(&root.join(FILE), &state)
}

/// A single-plugin install changes the inventory without calculating the remaining full plan.
/// Preserve the timestamps of actual harness checks and syncs until the next one runs.
/// `installed_since` says why the counts are gone (a plugin was installed, the list did not change),
/// until the next full check.
pub fn invalidate_counts(root: &Path) -> Result<()> {
    let mut state = load(root)?;
    if state["revision"].is_null() {
        return Ok(());
    }
    state["revision"] = Value::Null;
    invalidate(&mut state);
    clear_observation(&mut state);
    state["installed_since"] = json!(true);
    write(&root.join(FILE), &state)
}

/// Records an applied plan: the targets it changed are synced, and the operations it applied
/// are no longer pending. `blockers` stays as the check counted it: an apply that left
/// blockers out did not resolve them.
pub fn record_sync(root: &Path, synced: &[&str], applied: usize) -> Result<()> {
    let mut state = load(root)?;
    invalidate(&mut state);
    // A scoped apply can subtract completed operations, but its inventory has changed.
    clear_plan_details(&mut state);
    let time = event("sync", "complete", "")["time"].clone();
    state["last_sync"] = time.clone();
    if let Some(pending) = state["pending"].as_u64() {
        state["pending"] = json!(pending.saturating_sub(applied as u64));
    }
    for id in synced {
        target(&mut state, id)["synced"] = time.clone();
    }
    write(&root.join(FILE), &state)
}

fn target<'a>(state: &'a mut Value, id: &str) -> &'a mut Value {
    let entry = &mut state["targets"][id];
    if entry.is_null() {
        *entry = json!({"checked":null,"synced":null});
    }
    entry
}
