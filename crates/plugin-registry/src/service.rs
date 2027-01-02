mod migration;
pub(crate) mod native_projects;
pub use native_projects::{native_project_current, native_project_failure, save_native_project};
mod orchestration;
use crate::fleet;
use crate::watch::Fingerprint;
use crate::{ai, holds, instructions, native, projects, sources, storage::*, sync_status};
use anyhow::{Context, Result, bail, ensure};
use fs2::FileExt;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use std::{fs, path::Path};

/// How a request that met another writer starts its error: the text a client looks for to try
/// again. The refusal comes before the request did anything, so trying again is safe.
pub const BUSY: &str = "Registry is busy";

/// The events of the activity log that are kept: the oldest go first.
const ACTIVITY_LIMIT: usize = 500;
const DISPLAY_SNAPSHOT: &str = "display-snapshot.json";

fn ensure_registry_folder(data_dir: &Path) -> Result<()> {
    fs::create_dir_all(data_dir)?;
    ensure!(
        !data_dir.is_symlink(),
        "Registry directory must not be a symbolic link"
    );
    Ok(())
}

// Unlock when the operation finishes, even if a concurrent process spawn
// briefly holds a duplicate file descriptor between fork and exec.
struct WriterLock(fs::File);

impl Drop for WriterLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

fn locked_registry(data_dir: &Path) -> Result<(WriterLock, Value)> {
    lock_registry_with_wait(data_dir, Duration::ZERO)
}

fn contended(error: &std::io::Error) -> bool {
    error.raw_os_error() == fs2::lock_contended_error().raw_os_error()
}

// Another process (including a sync finishing after a window closed) may
// still own the file. Only retry the lock, never an action or a stale edit.
fn lock_registry_with_wait(data_dir: &Path, wait: Duration) -> Result<(WriterLock, Value)> {
    ensure_registry_folder(data_dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(data_dir.join("writer.lock"))?;
    let deadline = Instant::now() + wait;
    loop {
        match lock.try_lock_exclusive() {
            Ok(()) => break,
            Err(error) if contended(&error) => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    if wait.is_zero() {
                        return Err(error)
                            .context(format!("{BUSY}; wait for the running operation"));
                    }
                    bail!(
                        "{BUSY}. Another process is still updating the plugin list. Try again when it finishes."
                    );
                }
                std::thread::sleep(left.min(Duration::from_millis(100)));
            }
            Err(error) => return Err(error).context("Cannot lock the plugin registry"),
        }
    }
    Ok((WriterLock(lock), load_registry(data_dir)?))
}

/// The registry as it is now, read without the writer lock: `registry.json` is only ever replaced
/// whole (`storage::write`), so a reader sees one revision or the next, never half of one. For a
/// caller that only reads it (the projects of the desktop window, each of which then waits for a
/// Python process): a check or a save that holds the lock for minutes does not hold it back.
pub fn read_registry(data_dir: &Path) -> Result<Value> {
    ensure_registry_folder(data_dir)?;
    load_registry(data_dir)
}

/// Run a cache operation while the registry and the set of builds it refers to are stable.
pub fn with_registry<T>(data_dir: &Path, read: impl FnOnce(&Value) -> Result<T>) -> Result<T> {
    let (_lock, registry) = locked_registry(data_dir)?;
    read(&registry)
}

pub fn request(data_dir: &Path, action: &str, payload: Value) -> Result<Value> {
    request_with_projects(data_dir, action, payload, &projects::no_factory)
}

pub fn request_with_projects(
    data_dir: &Path,
    action: &str,
    payload: Value,
    reader: &projects::ProjectReader<'_>,
) -> Result<Value> {
    request_with_factory(data_dir, action, payload, reader, None)
}

pub fn request_with_factory(
    data_dir: &Path,
    action: &str,
    payload: Value,
    reader: &projects::ProjectReader<'_>,
    writer: Option<&projects::NativeWriter<'_>>,
) -> Result<Value> {
    // Display reads can use the last complete observation while a writer is active.
    if action == "watch_status" {
        let reg = read_registry(data_dir)?;
        if reg["settings"]["auto_sync"] != true
            || reg["settings"]["watch_local"] != true
            || reg["plugins"].as_array().is_none_or(Vec::is_empty)
        {
            return Ok(Value::Null);
        }
        return Ok(json!(Fingerprint::from_registry(&reg)));
    }
    if action == "status" {
        ensure_registry_folder(data_dir)?;
        return status(data_dir);
    }
    if action == "snapshot" {
        return display_snapshot(data_dir);
    }
    let (_lock, mut registry) = match action {
        "save_plugin"
        | "select_plugin_target"
        | "remove_plugin"
        | "save_target"
        | "remove_target"
        | "settings"
        | "set_removal_policy"
        | "save_orchestration"
        | "plan"
        | "scan"
        | "check"
        | "sync_now"
        | "apply"
        | "resolve" => lock_registry_with_wait(data_dir, Duration::from_secs(30))?,
        _ => locked_registry(data_dir)?,
    };
    // Comparing a list with what is installed reads no file twice that did not change. An apply
    // reads every byte of what it installs (`apply`).
    let _seen =
        matches!(action, "plan" | "check" | "sync_now" | "resolve").then(|| seen_hashes(data_dir));
    let watching = action == "sync_now" && payload.get("local_before").is_some();
    ensure!(
        !watching || payload["automatic"] == true,
        "Local monitoring requires automatic sync"
    );
    let auto_disabled = action == "sync_now"
        && payload["automatic"] == true
        && (registry["settings"]["auto_sync"] != true
            || (watching && registry["settings"]["watch_local"] != true)
            || (payload["background"] == true && registry["settings"]["background_sync"] != true));
    if matches!(action, "scan" | "check" | "sync_now")
        && !auto_disabled
        && follow_moved_copies(&mut registry)?
    {
        sync_status::invalidate_plan(data_dir, true)?;
        save_registry(data_dir, &mut registry)?;
    }
    let mut receipts = load_receipts(data_dir, &registry)?;
    match action {
        "registry" => Ok(registry),
        "orchestration" | "dispatch" | "session_start" | "post_tool_use" => {
            orchestration::read(action, &registry, &receipts, &payload)
        }
        "import_registry" | "import_muro" => migration::import(data_dir, &registry, &payload),
        "scan" => {
            let recovery = recover_sync(data_dir, &registry, &mut receipts)?;
            ensure!(
                recovery["errors"] == json!([]),
                "Recovery failed: {}",
                recovery["errors"]
            );
            sync_status::invalidate_plan(data_dir, true)?;
            snapshot(data_dir, &registry, &mut receipts, true)
        }
        "custom_instructions" => {
            let key = str_field(&payload, "id")?;
            let plugin = registry["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .find(|p| p["id"] == key)
                .context("Plugin not found")?;
            instructions::info(data_dir, plugin, payload["create"] == true)
        }
        "inspect_plugin_source" => {
            // Only the source and its revision policy determine what the source offers.
            // A manual build or a target in the unfinished form is not a variant of the source.
            let draft = &payload["plugin"];
            let input = json!({"id":draft["id"], "name":"Source preview", "source":draft["source"],
                "policy":draft["policy"], "pinned_version":draft["pinned_version"],
                "store_plugin": draft["store_plugin"], "targets":[], "distributions":[]});
            validate_plugin(&input, &registry)?;
            sources::inspect(
                &mut sources::Checkouts::default(),
                data_dir,
                &input,
                true,
                &registry["settings"],
                reader,
                writer,
            )
        }
        "save_plugin"
        | "save_orchestration"
        | "select_plugin_target"
        | "remove_plugin"
        | "save_target"
        | "remove_target"
        | "set_removal_policy"
        | "save_projects"
        | "relocate_project"
        | "remove_project"
        | "settings" => {
            revision(&registry, &payload)?;
            // The receipt written for an adopted installation, until the registry is saved.
            let mut adopted = None;
            let mut retired_target = None;
            let mut cleared_receipts = false;
            match action {
                "save_plugin" => {
                    let mut p = payload["plugin"].clone();
                    // Adopting a copy on another profile is additive. A draft
                    // for that copy cannot replace the row's source or policy.
                    if let Some(adopt) = payload.get("adopt").filter(|a| !a.is_null())
                        && let Some(old) = registry["plugins"]
                            .as_array()
                            .context("plugins")?
                            .iter()
                            .find(|row| row["id"] == p["id"])
                    {
                        let tid = str_field(adopt, "target_id")?;
                        p = old.clone();
                        let selected = p["targets"].as_array_mut().context("targets")?;
                        if !selected.contains(&json!(tid)) {
                            selected.push(json!(tid));
                        }
                    }
                    validate_plugin(&p, &registry)?;
                    instructions::directory(data_dir, &p)?;
                    if let Some(expected) = payload.get("expected_custom_instructions_digest") {
                        instructions_unchanged(data_dir, &p, expected)?;
                    }
                    p["source"] = json!(sources::normalized_source(str_field(&p, "source")?)?);
                    if let Some(old) = registry["plugins"]
                        .as_array()
                        .and_then(|all| all.iter().find(|old| old["id"] == p["id"]))
                    {
                        if sources::normalized_source(str_field(old, "source")?)
                            .as_deref()
                            .ok()
                            != p["source"].as_str()
                            || old["store_plugin"] != p["store_plugin"]
                        {
                            if let Some(fields) = p.as_object_mut() {
                                for field in [
                                    "project",
                                    "resolved_project",
                                    "project_source_error",
                                    "portable",
                                    "native_project",
                                    "native_source",
                                    "native_original",
                                    "native_profiles",
                                    "native_repository",
                                    "native_commit",
                                    "native_skills",
                                ] {
                                    fields.remove(field);
                                }
                                fields.remove("selection");
                                fields.remove("pin_lock");
                                if old["store_plugin"].is_string()
                                    && fields.get("store_plugin").is_none_or(Value::is_null)
                                    && fields.get("source") == old.get("source")
                                {
                                    fields.insert("selection".to_owned(), json!("direct"));
                                }
                            }
                            ensure!(
                                p["distributions"].as_array().is_some_and(|d| d.is_empty()),
                                "Changing source requires clearing previous distributions"
                            );
                            ensure!(
                                [
                                    "resolved_source",
                                    "upstream_revision",
                                    "upstream_version",
                                    "last_checked"
                                ]
                                .iter()
                                .all(|key| p.get(*key).is_none_or(Value::is_null)),
                                "Changing source requires clearing resolved upstream metadata"
                            );
                        } else {
                            // Edits from older clients may omit the source binding.
                            for field in [
                                "selection",
                                "pin_lock",
                                "project",
                                "resolved_project",
                                "project_source_error",
                            ] {
                                if let Some(value) = old.get(field) {
                                    p[field] = value.clone();
                                }
                            }
                            if let Some(reason) = old.get("source_error") {
                                p["source_error"] = reason.clone();
                            }
                            if old["policy"] != p["policy"]
                                || old["pinned_version"] != p["pinned_version"]
                            {
                                p.as_object_mut().unwrap().remove("pin_lock");
                                p["source_error"] =
                                    json!("Check for updates to use the new policy.");
                            }
                        }
                    }
                    if let Some(adopt) = payload.get("adopt").filter(|a| !a.is_null()) {
                        adopted = Some(adopt_installation(
                            data_dir,
                            &registry,
                            &mut receipts,
                            &p,
                            adopt,
                        )?);
                    }
                    upsert(&mut registry["plugins"], p)?;
                }
                "select_plugin_target" => {
                    let pid = str_field(&payload, "id")?;
                    let tid = str_field(&payload, "target_id")?;
                    let harness = str_field(enabled_target(&registry, tid)?, "harness")?;
                    let index = registry["plugins"]
                        .as_array()
                        .context("plugins")?
                        .iter()
                        .position(|p| p["id"] == pid)
                        .context("Plugin not found")?;
                    let plugin = &registry["plugins"][index];
                    if plugin["targets"]
                        .as_array()
                        .context("plugin targets")?
                        .iter()
                        .any(|id| id == tid)
                    {
                        return snapshot(data_dir, &registry, &mut receipts, false);
                    }
                    ensure!(
                        plugin["distributions"]
                            .as_array()
                            .context("distributions")?
                            .iter()
                            .any(|d| d["harness"] == harness),
                        "{}",
                        sources::missing(plugin, harness)
                    );
                    registry["plugins"][index]["targets"]
                        .as_array_mut()
                        .context("plugin targets")?
                        .push(json!(tid));
                }
                "save_orchestration" => orchestration::save(&mut registry, &receipts, &payload)?,
                "save_target" => {
                    let mut t = payload["target"].clone();
                    if let Some(fields) = t.as_object_mut() {
                        // A new or moved profile never inherits a cleanup policy.
                        fields.remove("exclusive");
                        fields.remove("orchestration");
                        if registry["targets"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .any(|old| {
                                old["id"] == fields["id"]
                                    && old["root"] == fields["root"]
                                    && old["harness"] == fields["harness"]
                                    && old["exclusive"] == true
                            })
                        {
                            fields.insert("exclusive".into(), json!(true));
                        }
                        fields.remove("portable_id");
                        fields.remove("receipt_profile");
                        fields.remove("receipt_folder");
                    }
                    let tid = str_field(&payload["target"], "id")?;
                    let previous = registry["targets"]
                        .as_array()
                        .context("targets")?
                        .iter()
                        .find(|old| old["id"] == tid);
                    match (validate_target(&t, &registry), previous) {
                        // Its folder or its program may be gone: it can still be renamed or turned off.
                        (Err(_), Some(old)) if same_place(old, &t) => {
                            let mut kept = old.clone();
                            kept["name"] = t["name"].take();
                            kept["enabled"] = t["enabled"].take();
                            t = kept;
                        }
                        (canonical, _) => {
                            let canonical = canonical?;
                            let exe = native::target_program(&t)?;
                            let managed = marker::canonicalize_clean(&exe)
                                .parent()
                                .and_then(managed_at);
                            if let Some((_, proof)) = &managed {
                                t["portable_id"] = json!(proof.id);
                            }
                            t["root"] = json!(canonical);
                            if let Some(old) = previous {
                                if let Some((copy, proof)) = &managed
                                    && matches_copy(old, copy, proof)
                                {
                                    preserve_ownership(old, &mut t);
                                }
                                if profile_identity(old) != profile_identity(&t)
                                    || (old["portable_id"].is_string()
                                        && old["portable_id"] != t["portable_id"])
                                {
                                    retired_target = Some(tid);
                                } else if let Some(routes) = old.get("orchestration") {
                                    t["orchestration"] = routes.clone();
                                }
                            }
                        }
                    }
                    upsert(&mut registry["targets"], t)?;
                }
                "remove_plugin" => {
                    let key = str_field(&payload, "id")?;
                    id(key)?;
                    registry["plugins"]
                        .as_array_mut()
                        .context("plugins")?
                        .retain(|p| p["id"] != key);
                    // Its receipts go with it: left behind they keep its copies managed, out of
                    // "Installed, not in your list" and out of reach of an adoption.
                    if let Some(all) = receipts.as_object_mut() {
                        let before = all.len();
                        all.retain(|_, r| r["plugin_id"] != key);
                        cleared_receipts = all.len() != before;
                    }
                }
                "remove_target" => {
                    let key = str_field(&payload, "id")?;
                    id(key)?;
                    ensure!(
                        !registry["plugins"]
                            .as_array()
                            .context("plugins")?
                            .iter()
                            .any(|p| p["targets"]
                                .as_array()
                                .is_some_and(|a| a.contains(&json!(key)))),
                        "Remove this target from its plugins first"
                    );
                    registry["targets"]
                        .as_array_mut()
                        .context("targets")?
                        .retain(|t| t["id"] != key);
                    retired_target = Some(key);
                }
                "set_removal_policy" => {
                    let mode = str_field(&payload, "mode")?;
                    ensure!(
                        matches!(mode, "keep" | "remove" | "immediate"),
                        "Unknown removal policy"
                    );
                    registry["settings"]["removal_policy"] = json!(mode);
                    // Opt in only the profiles reviewed with this revision.
                    for target in registry["targets"].as_array_mut().context("targets")? {
                        target["exclusive"] = json!(mode != "keep" && target["enabled"] == true);
                    }
                }
                "save_projects" => {
                    registry["projects"] = projects::validate_list(&payload["projects"])?;
                }
                "relocate_project" => {
                    let key = str_field(&payload, "id")?;
                    let path = str_field(&payload, "path")?;
                    let digest = str_field(&payload, "digest")?;
                    projects::relocate(&mut registry, key, path, digest)?;
                }
                "remove_project" => {
                    let key = str_field(&payload, "id")?;
                    id(key)?;
                    registry["projects"] = projects::remove(&registry["projects"], key)?;
                }
                "settings" => {
                    if let Some(change) = payload.get("settings") {
                        ensure!(change.is_object(), "Expected settings object");
                        let mut settings = change.clone();
                        ai::apply(&mut settings, &registry["settings"])?;
                        for key in ["agent", "ai"] {
                            registry["settings"][key] = settings[key].clone();
                        }
                        // Integration fixtures use a stand-in launcher. The public CLI never accepts paths.
                        #[cfg(debug_assertions)]
                        for key in ["python", "factory_path", "test_agent_script"] {
                            if let Some(value) = settings.get(key) {
                                registry["settings"][key] = value.clone();
                            }
                        }
                    } else {
                        for option in ["auto_install_update", "auto_restore", "watch_local"] {
                            if let Some(value) = payload.get(option) {
                                registry["settings"][option] =
                                    json!(value.as_bool().context("Expected a sync switch")?);
                            }
                        }
                        if let Some(tray) = payload.get("background_sync") {
                            registry["settings"]["background_sync"] =
                                json!(tray.as_bool().context("Expected background_sync")?);
                        }
                        registry["settings"]["auto_sync"] = json!(
                            payload["auto_sync"]
                                .as_bool()
                                .context("Expected auto_sync")?
                        );
                    }
                }
                _ => unreachable!(),
            }
            if let Some(tid) = retired_target {
                let all = receipts.as_object_mut().context("receipts")?;
                let before = all.len();
                all.retain(|_, r| r["target_id"] != tid);
                if all.len() != before {
                    // Retire ownership first. A crash must never assign the previous
                    // folder's installations to the new profile.
                    write(&data_dir.join("receipts.json"), &receipts)?;
                }
            }
            let from = registry["revision"].as_u64().context("revision")?;
            if let Err(error) = save_registry(data_dir, &mut registry) {
                // The plugin was not saved: the installation is not its own.
                if let Some(key) = adopted {
                    if let Some(all) = receipts.as_object_mut() {
                        all.remove(&key);
                    }
                    let _ = write(&data_dir.join("receipts.json"), &receipts);
                }
                return Err(error);
            }
            if cleared_receipts {
                write(&data_dir.join("receipts.json"), &receipts)?;
            }
            if let Some(key) = retired_target {
                sync_status::forget_target(data_dir, key)?;
                holds::forget_target(data_dir, key)?;
                forget_inventories(data_dir, [key])?;
            }
            if action == "settings" {
                // Settings do not change what a sync would do: the last plan stays current, so a
                // switch does not cost a new inventory scan and the shell does not read "not checked".
                let to = registry["revision"].as_u64().context("revision")?;
                sync_status::carry_revision(data_dir, from, to)?;
            }
            log(data_dir, action, "complete", "The change is saved.")?;
            snapshot(data_dir, &registry, &mut receipts, false)
        }
        "plan" => check_plan(
            data_dir,
            &registry,
            &mut receipts,
            (
                only_target(&payload)?,
                payload
                    .get("plugin_id")
                    .filter(|id| !id.is_null())
                    .map(|id| id.as_str().context("plugin_id must be a string"))
                    .transpose()?,
                payload["reinstall"].as_str(),
            ),
            None,
        ),
        "check" | "sync_now" => {
            let sync = action == "sync_now";
            if sync {
                if auto_disabled
                    || (payload["automatic"] == true
                        && registry["plugins"].as_array().is_none_or(Vec::is_empty))
                {
                    return snapshot(data_dir, &registry, &mut receipts, false);
                }
                ensure!(
                    payload["plugin_ids"].is_null() && payload["target_id"].is_null(),
                    "sync_now only accepts the full list"
                );
            }
            let recovery = recover_sync(data_dir, &registry, &mut receipts)?;
            ensure!(
                recovery["errors"] == json!([]),
                "Recovery failed: {}",
                recovery["errors"]
            );
            let only = only_target(&payload)?;
            // Refuse an unknown or disabled target before resolving anything.
            planned_targets(&registry, only)?;
            // A local poll can only resolve tracked archives that changed. Never refresh
            // Git sources or remove unrelated plugins between the hourly full checks.
            let observations = if watching {
                let previous: Fingerprint =
                    serde_json::from_value(payload["local_before"].clone())?;
                Some((previous, Fingerprint::from_registry(&registry)))
            } else {
                None
            };
            let selected = if let Some((previous, now)) = &observations {
                Some(
                    now.changed_projects(previous)
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                )
            } else {
                checked_plugin_ids(&registry, &payload)?
            };
            let before = registry["plugins"].clone();
            let mut errors = vec![];
            let plugins: Vec<_> = before
                .as_array()
                .context("plugins")?
                .iter()
                .enumerate()
                .filter(|(_, plugin)| {
                    only.is_none_or(|target| {
                        plugin["targets"]
                            .as_array()
                            .is_some_and(|targets| targets.iter().any(|id| id == target))
                    }) && selected
                        .as_ref()
                        .is_none_or(|ids| plugin["id"].as_str().is_some_and(|id| ids.contains(id)))
                })
                .collect();
            let mut checkouts = sources::Checkouts::default();
            for (index, plugin) in plugins {
                match resolve_plugin(&mut checkouts, data_dir, &registry, plugin, reader, writer) {
                    Ok(mut resolved) => {
                        // Stable tracks a release version. A repack may change exports, but
                        // must not replace verified bytes already running under that version.
                        if plugin["policy"] == "stable"
                            && plugin["resolved_project"].is_object()
                            && plugin["resolved_project"]["version"]
                                == resolved["resolved_project"]["version"]
                            && plugin["resolved_project"]["digest"]
                                != resolved["resolved_project"]["digest"]
                            && plugin["resolved_project"]["path"]
                                == resolved["resolved_project"]["path"]
                            && plugin["source_error"].is_null()
                            && plugin["targets"].as_array().is_some_and(|targets| {
                                !targets.is_empty()
                                    && targets.iter().all(|target| {
                                        receipt_for(
                                            &receipts,
                                            target.as_str().unwrap_or(""),
                                            plugin["id"].as_str().unwrap_or(""),
                                            None,
                                        )
                                        .is_some_and(|r| {
                                            r["version"] == plugin["resolved_project"]["version"]
                                                && r["unverified"] != true
                                                && r["adopted"] != true
                                        })
                                    })
                            })
                        {
                            let latest = resolved["resolved_project"]["digest"].clone();
                            resolved = plugin.clone();
                            resolved["resolved_project"]["observed_digest"] = latest;
                        }
                        native_projects::bind_portable(data_dir, &mut registry, &mut resolved)?;
                        registry["plugins"][index] = resolved;
                    }
                    Err(e) => {
                        if plugin["resolved_project"].is_object() {
                            registry["plugins"][index]["project_source_error"] =
                                json!(format!("{e:#}"));
                        }
                        registry["plugins"][index]["source_error"] = json!(format!("{e:#}"));
                        errors.push(json!({"plugin_id":plugin["id"],"message":format!("{e:#}")}))
                    }
                }
            }
            // A check that found nothing new keeps the revision, or every interval of the
            // background worker would make open forms and held plans stale.
            if without_check_times(&registry["plugins"]) == without_check_times(&before) {
                registry["plugins"] = before;
            } else {
                save_registry(data_dir, &mut registry)?;
            }
            let unanswered: Vec<_> = errors
                .iter()
                .filter_map(|error| error["plugin_id"].as_str().map(str::to_owned))
                .collect();
            let plan = check_plan(
                data_dir,
                &registry,
                &mut receipts,
                (only, None, None),
                Some((selected.as_ref(), &unanswered)),
            )?;
            if errors.is_empty() {
                log(
                    data_dir,
                    "check",
                    "complete",
                    if watching {
                        "Checked local changes and installed plugins."
                    } else {
                        "Every source answered. Your list was compared with what is installed."
                    },
                )?;
            } else {
                // The names a person reads, as Activity shows them; an id only for a plugin gone from the list.
                let failed: Vec<_> = errors
                    .iter()
                    .filter_map(|e| e["plugin_id"].as_str())
                    .map(|id| {
                        registry["plugins"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .find(|p| p["id"] == id)
                            .and_then(|p| p["name"].as_str())
                            .unwrap_or(id)
                    })
                    .collect();
                log(
                    data_dir,
                    "check",
                    "failed",
                    &format!(
                        "No answer from the source of {}. The rest of your list was compared with what is installed.",
                        failed.join(", ")
                    ),
                )?;
            }
            if sync {
                // A removal needs explicit opt-in on the target and an error-free full check.
                let mut result = if plan["operations"]
                    .as_array()
                    .is_some_and(|ops| !ops.is_empty())
                    && plan["warnings"].as_array().is_none_or(Vec::is_empty)
                {
                    let removals = plan["operations"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|op| uninstalls(op))
                        .count();
                    let cleanup = !watching
                        && registry["settings"]["removal_policy"] == "immediate"
                        && (payload["automatic"] != true
                            || (registry["settings"]["auto_install_update"] != false
                                && registry["settings"]["auto_restore"] != false))
                        && errors.is_empty()
                        && plan["blockers"].as_array().is_some_and(Vec::is_empty)
                        && !registry["plugins"].as_array().is_none_or(Vec::is_empty);
                    apply(
                        data_dir,
                        &registry,
                        &mut receipts,
                        &json!({
                            "plan_id": plan["id"], "allow_blocked": true,
                            "skip_install_update":payload["automatic"] == true && registry["settings"]["auto_install_update"] == false,
                            "skip_restore":payload["automatic"] == true && registry["settings"]["auto_restore"] == false,
                            "skip_removals": !cleanup, "confirm_removals":if cleanup {removals}else{0}, "skip_replacements": true
                        }),
                    )?
                } else {
                    snapshot(data_dir, &registry, &mut receipts, false)?
                };
                if let Some((previous, mut observed)) = observations {
                    // Ignore our own writes, but notice edits to a project made during this run.
                    observed.harnesses = Fingerprint::from_registry(&registry).harnesses;
                    result["watch_retry"] =
                        json!(observed.acknowledge(Some(&previous), &json!(errors)));
                    result["watch_ack"] = json!(observed);
                }
                return Ok(result);
            }
            Ok(
                json!({"snapshot":snapshot(data_dir, &registry, &mut receipts, false)?,"plan":plan,"errors":errors}),
            )
        }
        "apply" => apply(data_dir, &registry, &mut receipts, &payload),
        "recover_sync" => recover_sync(data_dir, &registry, &mut receipts),
        "resolve" => {
            let key = str_field(&payload, "id")?;
            id(key)?;
            let index = registry["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .position(|p| p["id"] == key)
                .context("Plugin not found")?;
            let plugin = registry["plugins"][index].clone();
            let mut resolved = match resolve_plugin(
                &mut sources::Checkouts::default(),
                data_dir,
                &registry,
                &plugin,
                reader,
                writer,
            ) {
                Ok(found) => found,
                Err(error) => {
                    let message = json!(format!("{error:#}"));
                    if plugin["source_error"] != message {
                        registry["plugins"][index]["source_error"] = message;
                        save_registry(data_dir, &mut registry)?;
                    }
                    return Err(error);
                }
            };
            native_projects::bind_portable(data_dir, &mut registry, &mut resolved)?;
            if plugin != resolved {
                registry["plugins"][index] = resolved;
                save_registry(data_dir, &mut registry)?;
            }
            log(
                data_dir,
                "resolve",
                "complete",
                "The source answered and Mukade checked its available versions.",
            )?;
            snapshot(data_dir, &registry, &mut receipts, false)
        }
        // The result of an AI adaptation is merged into the plugin as it is now, so a registry
        // that changed while the job ran (a setting, a rename) does not discard the run. The
        // caller carries no revision: only the plugin's source and revision must still be the ones
        // the job started from.
        "register_distributions" => {
            let key = str_field(&payload, "id")?;
            id(key)?;
            let index = registry["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .position(|p| p["id"] == key)
                .context("Plugin not found")?;
            let plugin = registry["plugins"][index].clone();
            ensure!(
                plugin["source"] == payload["source"]
                    && plugin["upstream_revision"] == payload["upstream_revision"],
                "The plugin's source changed during adaptation; adapt again"
            );
            instructions_unchanged(
                data_dir,
                &plugin,
                &payload["expected_custom_instructions_digest"],
            )?;
            let digest = str_field(&payload, "expected_custom_instructions_digest")?;
            let asked = str_field(&payload, "asked")?;
            let version = str_field(&payload, "version")?;
            let adapters = payload["adapters"]
                .as_array()
                .context("adapters must be an array")?;
            let current = plugin["distributions"]
                .as_array()
                .context("distributions")?;
            let mut merged = merged_distributions(
                current,
                adapters,
                asked,
                version,
                &plugin["upstream_revision"],
                digest,
            );
            if let Some(expected) = payload["adaptation_digest"].as_str() {
                ensure!(
                    tree_hash(Path::new(str_field(&plugin, "resolved_source")?))? == expected,
                    "Local source changed during adaptation"
                );
                for build in &mut merged {
                    if crate::sources::is_adapted(build)
                        && adapters.iter().any(|a| a["path"] == build["path"])
                    {
                        build["adaptation_digest"] = json!(expected);
                    }
                }
            }
            let mut updated = plugin;
            updated["distributions"] = json!(merged);
            validate_plugin(&updated, &registry)?;
            registry["plugins"][index] = updated;
            save_registry(data_dir, &mut registry)?;
            log(
                data_dir,
                action,
                "complete",
                "The adapted build is saved with the plugin.",
            )?;
            snapshot(data_dir, &registry, &mut receipts, false)
        }
        _ => bail!("Unknown registry action: {action}"),
    }
}

fn resolve_plugin(
    checkouts: &mut sources::Checkouts,
    data: &Path,
    registry: &Value,
    plugin: &Value,
    reader: &projects::ProjectReader<'_>,
    writer: Option<&projects::NativeWriter<'_>>,
) -> Result<Value> {
    if let Some(project) = plugin["native_project"].as_str() {
        ensure!(
            registry["native_projects"][project]["revision"].is_object(),
            "Reopen {project} to refresh its native packages"
        );
        return Ok(plugin.clone());
    }
    let mut rebound;
    let input = if let Some(id) = plugin["project"].as_str() {
        let path =
            projects::listed_path(registry, id).context("The project is no longer in your list")?;
        projects::validate_path(path)?;
        ensure!(
            Path::new(path).is_file(),
            "The project file is missing: {path}"
        );
        rebound = plugin.clone();
        rebound["source"] = json!(path);
        &rebound
    } else {
        plugin
    };
    sources::inspect(
        checkouts,
        data,
        input,
        false,
        &registry["settings"],
        reader,
        writer,
    )
}

/// Publish the verified archive and the user's target selection in one registry revision.
/// Every embedded variant is discoverable, including those without a selected target.
pub fn save_project_install(
    data: &Path,
    id: &str,
    name: &str,
    file: &Path,
    build: &projects::VerifiedBuild,
    selected: &[(&str, &str)],
) -> Result<Value> {
    let (_lock, mut registry) = locked_registry(data)?;
    ensure!(
        projects::listed_path(&registry, id).map(Path::new) == Some(file),
        "The listed project changed. Open the project again."
    );
    ensure!(
        projects::file_digest(file)? == build.digest,
        "The project file changed. Open the project again."
    );
    let old = registry["plugins"]
        .as_array()
        .context("plugins")?
        .iter()
        .find(|p| p["id"] == id);
    ensure!(
        old.is_none_or(|plugin| plugin["project"] == id),
        "A plugin named {id} is already in your list and is not this project's; remove it first"
    );
    let draft = old.cloned().unwrap_or_else(|| {
        json!({
            "id":id,"project":id,"name":name,"source":file,"policy":"head","pinned_version":"",
            "targets":[],"distributions":[]
        })
    });
    let mut plugin = resolve_plugin(
        &mut sources::Checkouts::default(),
        data,
        &registry,
        &draft,
        &|_, _| Ok(build.clone()),
        None,
    )?;
    let offered = plugin["resolved_project"]["harnesses"]
        .as_array()
        .context("Missing archive variants")?;
    let managed = registry["targets"].as_array().context("targets")?;
    let mut targets = vec![];
    for &(target, harness) in selected {
        ensure!(
            managed
                .iter()
                .any(|t| t["id"] == target && t["harness"] == harness && t["enabled"] == true),
            "The selected harness {target} changed. Open the project again."
        );
        ensure!(
            offered.iter().any(|h| h == harness),
            "This project's build has no adapter for {harness}"
        );
        targets.push(json!(target));
    }
    for held in draft["targets"].as_array().into_iter().flatten() {
        if managed
            .iter()
            .any(|t| t["id"] == *held && t["enabled"] != true)
        {
            targets.push(held.clone());
        }
    }
    plugin["targets"] = json!(targets);
    validate_plugin(&plugin, &registry)?;
    upsert(&mut registry["plugins"], plugin.clone())?;
    save_registry(data, &mut registry)?;
    log(
        data,
        "save_plugin",
        "complete",
        "The project's builds and the harnesses it installs on are saved.",
    )?;
    Ok(plugin)
}

fn load_registry(root: &Path) -> Result<Value> {
    let path = root.join("registry.json");
    let mut v = if path.exists() {
        let mut v = read(&path)?;
        ensure!(
            v["schema"] == 1
                && v["revision"].is_u64()
                && v["plugins"].is_array()
                && v["targets"].is_array()
                && v["settings"].is_object(),
            "Unsupported or corrupt registry schema"
        );
        // Older versions accepted relative local paths such as owner/repo.
        // Preserve a previously resolved folder when upgrading those rows.
        for plugin in v["plugins"].as_array_mut().context("plugins")? {
            if plugin["upstream_version"] == "local"
                && plugin["source"]
                    .as_str()
                    .is_some_and(|s| !Path::new(s).is_absolute())
                && plugin["resolved_source"]
                    .as_str()
                    .is_some_and(|s| Path::new(s).is_absolute())
            {
                plugin["source"] = plugin["resolved_source"].clone();
            }
        }
        v
    } else {
        json!({"schema":1,"revision":0,"plugins":[],"targets":[],"settings":{"auto_sync":false}})
    };
    if v.get("projects").is_none() {
        v["projects"] = json!([]);
    }
    projects::validate_list(&v["projects"])?;
    ai::migrate(&mut v["settings"]);
    v["settings"]["agent"] = v["settings"]["ai"]["harness"].clone();
    Ok(v)
}

fn checked_plugin_ids(registry: &Value, payload: &Value) -> Result<Option<BTreeSet<String>>> {
    let Some(value) = payload.get("plugin_ids") else {
        return Ok(None);
    };
    let plugins = registry["plugins"].as_array().context("plugins")?;
    let mut selected = BTreeSet::new();
    for wanted in value.as_array().context("plugin_ids must be an array")? {
        let wanted = wanted.as_str().context("A plugin id must be a string")?;
        id(wanted)?;
        ensure!(
            plugins.iter().any(|plugin| plugin["id"] == wanted),
            "Plugin not found: {wanted}"
        );
        selected.insert(wanted.to_owned());
    }
    Ok(Some(selected))
}

fn revision(reg: &Value, payload: &Value) -> Result<()> {
    ensure!(
        payload["revision"].as_u64() == reg["revision"].as_u64(),
        "Registry revision changed; refresh before saving"
    );
    Ok(())
}
use vago_core::marker::{self, ManagedCopy, PortableCopy};

fn managed_at(dir: &Path) -> Option<(PortableCopy, ManagedCopy)> {
    let ctx = vago_core::finder::FinderContext::for_scan();
    let copy = marker::read_portable(dir, &ctx.platform).ok()?;
    let proof = marker::managed_copy(&ctx.vago_data_dir?, &copy)?;
    Some((copy, proof))
}

// A legacy profile has no id. Both its launcher and its profile must
// correspond to the same installation in the local management receipt.
fn matches_copy(old: &Value, copy: &PortableCopy, proof: &ManagedCopy) -> bool {
    if let Some(id) = old["portable_id"].as_str() {
        return id == proof.id;
    }
    let Some(exe) = old["executable"].as_str().map(Path::new) else {
        return false;
    };
    let Some(folder) = exe.parent() else {
        return false;
    };
    let profile = copy.config.as_deref().unwrap_or(&copy.home);
    let Ok(relative) = profile.strip_prefix(&copy.folder) else {
        return false;
    };
    let Some(root) = old["root"].as_str() else {
        return false;
    };
    let same = |a: &Path, b: &Path| marker::canonicalize_clean(a) == marker::canonicalize_clean(b);
    exe.file_name() == copy.launcher.file_name()
        && (same(folder, &proof.folder)
            || proof
                .original
                .as_deref()
                .is_some_and(|dir| same(folder, dir)))
        && same(Path::new(root), &folder.join(relative))
}

// Keep the original receipt key stable on upgrade. The registry is published
// atomically, so a crash cannot leave receipts half converted. The caller
// never accepts either of these internal fields from the form.
fn preserve_ownership(old: &Value, next: &mut Value) {
    if old["harness"] != next["harness"] || !next["portable_id"].is_string() {
        return;
    }
    next["receipt_profile"] = json!(profile_identity(old));
    if let Some(dir) = old["receipt_folder"]
        .as_str()
        .map(Path::new)
        .or_else(|| Path::new(old["executable"].as_str()?).parent())
    {
        next["receipt_folder"] = json!(dir);
    }
}

fn follow_moved_copies(registry: &mut Value) -> Result<bool> {
    let ctx = vago_core::finder::FinderContext::for_scan();
    let Some(path) = ctx.portables_path else {
        return Ok(false);
    };
    let mut folders = BTreeSet::new();
    let mut missing = false;
    for target in registry["targets"].as_array().context("targets")? {
        if let Some(dir) = target["executable"]
            .as_str()
            .and_then(|s| Path::new(s).parent())
            && dir.is_absolute()
        {
            if dir.join(marker::MARKER_FILE).is_file() {
                folders.insert(marker::canonicalize_clean(dir));
            } else if target["portable_id"].is_string()
                || target["executable"]
                    .as_str()
                    .is_some_and(|s| !Path::new(s).is_file())
            {
                missing = true;
            }
        }
    }
    if folders.is_empty() && !missing {
        return Ok(false);
    }
    let registered =
        marker::load_registry_carried_over(&path, ctx.legacy_portables_path.as_deref())?;
    for entry in registered.portables {
        folders.insert(marker::canonicalize_clean(Path::new(&entry.folder)));
    }
    let copies: Vec<_> = folders.iter().filter_map(|dir| managed_at(dir)).collect();
    let mut changed = false;
    for index in 0..registry["targets"].as_array().unwrap().len() {
        let old = &registry["targets"][index];
        let mut matches = copies
            .iter()
            .filter(|(copy, proof)| matches_copy(old, copy, proof));
        let Some((copy, proof)) = matches.next() else {
            continue;
        };
        if matches.next().is_some()
            || copy.moved
            || !copy.launcher.is_file()
            || marker::needs_repair(copy, proof)
        {
            continue;
        }
        let mut next = old.clone();
        next["root"] = json!(copy.config.as_ref().unwrap_or(&copy.home));
        next["executable"] = json!(copy.launcher);
        next["portable_id"] = json!(proof.id);
        if let Ok(canonical) = validate_target(&next, registry) {
            next["root"] = json!(canonical);
            if next != *old {
                preserve_ownership(old, &mut next);
                registry["targets"][index] = next;
                changed = true;
            }
        }
    }
    Ok(changed)
}
pub(crate) fn profile_identity(target: &Value) -> String {
    if let Some(id) = target["portable_id"].as_str() {
        if let Some(profile) = target["receipt_profile"].as_str() {
            return profile.to_owned();
        }
        return hash(&json!([target["id"], target["harness"], "portable", id]));
    }
    hash(&json!([target["id"], target["harness"], target["root"]]))
}

fn load_receipts(root: &Path, registry: &Value) -> Result<Value> {
    let mut receipts = optional(&root.join("receipts.json"))?;
    let profiles: BTreeMap<_, _> = registry["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .map(|target| Ok((str_field(target, "id")?, profile_identity(target))))
        .collect::<Result<_>>()?;
    receipts
        .as_object_mut()
        .context("receipts")?
        .retain(|_, r| {
            r["target_id"]
                .as_str()
                .and_then(|id| profiles.get(id))
                .is_some_and(|identity| r["profile"].is_null() || r["profile"] == *identity)
        });
    // A Pi/OpenCode installation can itself be a local path. Mirror the
    // launcher's component-wise relocation before binding the inventory.
    for target in registry["targets"].as_array().unwrap() {
        let Some(from) = target["receipt_folder"].as_str() else {
            continue;
        };
        let Some(to) = target["executable"]
            .as_str()
            .and_then(|s| Path::new(s).parent())
        else {
            continue;
        };
        if Path::new(from) == to {
            continue;
        }
        for receipt in receipts
            .as_object_mut()
            .unwrap()
            .values_mut()
            .filter(|r| r["target_id"] == target["id"])
        {
            for field in ["native_id", "path"] {
                if let Some(value) = receipt[field].as_str()
                    && let Ok(suffix) = Path::new(value).strip_prefix(from)
                    && suffix
                        .components()
                        .all(|c| matches!(c, std::path::Component::Normal(_)))
                {
                    receipt[field] = json!(to.join(suffix));
                }
            }
        }
    }
    Ok(receipts)
}

/// The key of a plugin's receipt on a target, or of the separate package (`component`) it installs there.
fn receipt_key(target_id: &str, plugin_id: &str, component: Option<&str>) -> String {
    let mut parts = vec![target_id, plugin_id];
    parts.extend(component);
    serde_json::to_string(&parts).expect("IDs serialize to JSON")
}
fn receipt_for<'a>(
    receipts: &'a Value,
    target_id: &str,
    plugin_id: &str,
    component: Option<&str>,
) -> Option<&'a Value> {
    receipts.as_object()?.values().find(|r| {
        r["target_id"] == target_id
            && r["plugin_id"] == plugin_id
            && r["component"].as_str() == component
    })
}
/// The digest of the copy a person already has: its folder, hashed as Mukade hashes the build it
/// installs. An entry with no folder (a Codex copy outside the cache Mukade reads) gives none, and the
/// plan then takes the copy for an older one and updates it.
fn installed_digest(entry: &Value) -> String {
    entry["path"]
        .as_str()
        .map(Path::new)
        .filter(|path| path.is_dir())
        .and_then(|path| tree_hash(path).ok())
        .unwrap_or_default()
}
/// The installation a plugin of the list takes over (`adopt`: `target_id` and `native_id`):
/// the receipt that binds the plugin to it, written as an install by Mukade leaves it, with the
/// version and digest of the copy that is there. The next plan then finds the plugin installed:
/// nothing to do when the copy is the build, an update when it is not, never a second copy.
/// Refused when the target is not in the registry or cannot be read, when nothing with that id
/// is installed there, when it belongs to a plugin of the list already, when the harness records
/// it without its files, or when the plugin does not list the target. Returns the
/// receipt's key; the caller saves the plugin.
fn adopt_installation(
    root: &Path,
    registry: &Value,
    receipts: &mut Value,
    plugin: &Value,
    adopt: &Value,
) -> Result<String> {
    ensure!(
        adopt.is_object(),
        "adopt must be an object with target_id and native_id"
    );
    let target_id = str_field(adopt, "target_id")?;
    let native_id = str_field(adopt, "native_id")?;
    let plugin_id = str_field(plugin, "id")?;
    ensure!(
        receipt_for(receipts, target_id, plugin_id, None).is_none(),
        "{plugin_id} already has a managed installation on {target_id}"
    );
    let target = registry["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .find(|t| t["id"] == target_id)
        .context("Target not found")?;
    let name = text(&target["name"]);
    ensure!(
        plugin["targets"]
            .as_array()
            .context("targets")?
            .contains(&json!(target_id)),
        "The plugin must list {name} to adopt an installation there"
    );
    // Reuse only a complete observation of this exact profile, rebound
    // against today's receipts. A missing or changed copy needs a live list.
    let inventory = match confirmed_inventory(root, target, receipts, native_id) {
        Some(inventory) => inventory,
        None => scan_inventories(root, &[target], receipts)?[0].take(),
    };
    ensure!(
        inventory["complete"] == true,
        "{name} could not be read: {}",
        text(&inventory["error"])
    );
    let entry = inventory["plugins"]
        .as_array()
        .context("inventory plugins")?
        .iter()
        .find(|i| i["id"] == native_id)
        .with_context(|| format!("{native_id} is not installed on {name}"))?;
    ensure!(
        entry["managed"] != true,
        "{native_id} already belongs to {} on {name}",
        text(&entry["registry_id"])
    );
    // A harness that records a copy whose files are gone cannot hand it to the list: the receipt
    // would describe a folder that is not there.
    ensure!(
        entry["present"] != false,
        "{native_id} has no files on {name}; reinstall it there or remove it"
    );
    // Older clients name only the native ID. The desktop also tells us
    // which copy it showed, so a rescan cannot silently adopt a different one.
    ensure!(
        ["path", "version"]
            .iter()
            .all(|field| adopt.get(*field).is_none_or(|v| v == &entry[*field])),
        "{native_id} changed on {name}. Check again before adding it."
    );
    let mut receipt = adopted_receipt(target_id, plugin, entry)?;
    record_pi_filters(&mut receipt, entry);
    receipt["profile"] = json!(profile_identity(target));
    let key = receipt_key(target_id, plugin_id, None);
    let all = receipts.as_object_mut().context("receipts")?;
    // A legacy delimiter key for this pair goes, as at an install.
    all.retain(|_, r| {
        r["target_id"] != target_id || r["plugin_id"] != plugin_id || !r["component"].is_null()
    });
    all.insert(key.clone(), receipt);
    write(&root.join("receipts.json"), receipts)?;
    Ok(key)
}
/// The receipt that binds `plugin` to `entry`, a copy on `target_id` that Mukade did not install for
/// it: written as an install by Mukade leaves it, with the version and digest of the copy that is there,
/// and marked adopted (a copy the person switched off is not switched on again).
fn adopted_receipt(target_id: &str, plugin: &Value, entry: &Value) -> Result<Value> {
    Ok(
        json!({"target_id":target_id,"plugin_id":plugin["id"],"native_id":entry["id"],
        "version":entry["version"],"digest":installed_digest(entry),"path":entry["path"],
        "adopted":true}),
    )
}
/// Plugin entries as a check compares them: the time of the check itself is not a change.
fn instructions_unchanged(root: &Path, plugin: &Value, expected: &Value) -> Result<()> {
    ensure!(
        expected.as_str() == Some(instructions::read(root, plugin)?.digest().as_str()),
        "custom-instructions changed during adaptation; regenerate before recording"
    );
    Ok(())
}
/// The distributions of a plugin once an adaptation for the harness `asked` has built `adapters`
/// (`harness`, `path`), in the order given. A harness takes the adapter when it is the one asked
/// for, when the plugin has no distribution for it, or when its distribution is an earlier
/// adaptation (`origin` `mukade`); any other distribution, one found in the source or entered by a
/// person, is left as it is. The adapter replaces a distribution in its place and is added at the
/// end otherwise. `revision` is the upstream revision the adaptation was made from and `digest` the
/// custom instructions it read.
pub fn merged_distributions(
    current: &[Value],
    adapters: &[Value],
    asked: &str,
    version: &str,
    revision: &Value,
    digest: &str,
) -> Vec<Value> {
    let mut all = current.to_vec();
    for adapter in adapters {
        let harness = &adapter["harness"];
        let existing = all.iter().position(|d| d["harness"] == *harness);
        let takes = harness.as_str() == Some(asked)
            || existing.is_none_or(|at| crate::sources::is_adapted(&all[at]));
        if !takes {
            continue;
        }
        let built = json!({"harness":harness,"path":adapter["path"],"version":version,"origin":"mukade",
            "source_revision":revision,"custom_instructions_digest":digest});
        match existing {
            Some(at) => all[at] = built,
            None => all.push(built),
        }
    }
    all
}
fn without_check_times(plugins: &Value) -> Value {
    let mut plugins = plugins.clone();
    for plugin in plugins.as_array_mut().into_iter().flatten() {
        if let Some(entry) = plugin.as_object_mut() {
            entry.remove("last_checked");
        }
    }
    plugins
}
fn save_registry(root: &Path, reg: &mut Value) -> Result<()> {
    reg["revision"] = json!(reg["revision"].as_u64().context("revision")? + 1);
    write(&root.join("registry.json"), reg)
}
fn upsert(list: &mut Value, item: Value) -> Result<()> {
    let list = list.as_array_mut().context("Expected array")?;
    if let Some(i) = list.iter().position(|v| v["id"] == item["id"]) {
        list[i] = item
    } else {
        list.push(item)
    }
    Ok(())
}
fn validate_plugin(p: &Value, reg: &Value) -> Result<()> {
    id(str_field(p, "id")?)?;
    for k in ["name", "source"] {
        str_field(p, k)?;
    }
    ensure!(
        !str_field(p, "name")?.trim().is_empty(),
        "Plugin name is required"
    );
    ensure!(
        !str_field(p, "source")?.trim().is_empty(),
        "Source is required"
    );
    ensure!(
        matches!(str_field(p, "policy")?, "pinned" | "stable" | "head"),
        "Invalid update policy"
    );
    if p["policy"] == "pinned" {
        ensure!(
            !str_field(p, "pinned_version")?.is_empty(),
            "Pinned version is required"
        );
    }
    let targets = p["targets"]
        .as_array()
        .context("targets must be an array")?;
    for t in targets {
        ensure!(
            reg["targets"]
                .as_array()
                .context("targets")?
                .iter()
                .any(|r| r["id"] == *t),
            "Unknown target {t}"
        );
    }
    let ds = p["distributions"]
        .as_array()
        .context("distributions must be an array")?;
    let mut seen = std::collections::HashSet::new();
    for d in ds {
        let h = str_field(d, "harness")?;
        ensure!(seen.insert(h), "Duplicate distribution for {h}");
        str_field(d, "version")?;
        let path = Path::new(str_field(d, "path")?);
        ensure!(path.is_absolute(), "Distribution path must be absolute");
    }
    Ok(())
}
/// Whether `t` is the saved profile `old` with another name or switch.
fn same_place(old: &Value, t: &Value) -> bool {
    let root = |v: &Value| Some(marker::canonicalize_clean(Path::new(v["root"].as_str()?)));
    old["harness"] == t["harness"]
        && old["executable"] == t["executable"]
        && root(old) == root(t)
        && t["name"].is_string()
        && t["enabled"].is_boolean()
}
fn validate_target(t: &Value, reg: &Value) -> Result<std::path::PathBuf> {
    id(str_field(t, "id")?)?;
    for k in ["name", "harness", "executable"] {
        str_field(t, k)?;
    }
    let harness = str_field(t, "harness")?;
    ensure!(native::supported(harness), "Unknown harness");
    ensure!(
        t["enabled"].is_boolean(),
        "Target enabled must be a boolean"
    );
    let root = Path::new(str_field(t, "root")?);
    ensure!(
        root.is_absolute() && root.is_dir(),
        "Choose an existing absolute configuration directory"
    );
    ensure!(
        !root.is_symlink(),
        "Linked configuration roots are not supported"
    );
    if harness == "antigravity" {
        native::antigravity_home(root)?;
    }
    let exe = native::target_program(t)?;
    // A Microsoft Store alias cannot be followed: `is_file` would deny it.
    ensure!(
        !exe.is_absolute() || (exe.symlink_metadata().is_ok() && !exe.is_dir()),
        "There is no program at {}. Choose an existing executable.",
        exe.display()
    );
    let canonical = root.canonicalize()?;
    for other in reg["targets"].as_array().context("targets")? {
        if other["id"] == t["id"] {
            continue;
        }
        // Saved roots are canonical. Keep checking overlap against the last
        // known location even when another profile is temporarily offline.
        let saved = Path::new(str_field(other, "root")?);
        let p = match saved.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => saved.to_owned(),
            Err(error) => return Err(error.into()),
        };
        ensure!(
            !(canonical.starts_with(&p) || p.starts_with(&canonical)),
            "Target configuration directories overlap"
        );
    }
    Ok(canonical)
}
/// Native commands read different profiles. Keep the number of child processes bounded
/// and the result in registry order, since the plan fingerprints this array.
fn scan_inventories(root: &Path, targets: &[&Value], receipts: &Value) -> Result<Value> {
    const PARALLEL_TARGETS: usize = 4;
    let mut inventories = Vec::with_capacity(targets.len());
    for batch in targets.chunks(PARALLEL_TARGETS) {
        if let [target] = batch {
            inventories.push(native::inventory(target, receipts));
            continue;
        }
        std::thread::scope(|scope| -> Result<()> {
            let workers: Vec<_> = batch
                .iter()
                .map(|&target| scope.spawn(move || native::inventory(target, receipts)))
                .collect();
            for worker in workers {
                let observed = worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("Inventory worker stopped"))?;
                inventories.push(observed);
            }
            Ok(())
        })?;
    }
    cache_inventories(root, targets.iter().copied().zip(&inventories))?;
    Ok(Value::Array(inventories))
}

fn cache_inventories<'a>(
    root: &Path,
    inventories: impl IntoIterator<Item = (&'a Value, &'a Value)>,
) -> Result<()> {
    let mut inventories = inventories.into_iter().peekable();
    if inventories.peek().is_none() {
        return Ok(());
    }
    let mut cache = inventory_cache(root);
    let entries = cache.as_object_mut().context("inventory cache")?;
    for (target, inventory) in inventories {
        let mut entry = inventory.clone();
        entry["target_hash"] = json!(hash(target));
        entries.insert(str_field(target, "id")?.to_owned(), entry);
    }
    write(&root.join("inventory.json"), &cache)
}

// Observations are rebuildable. A damaged cache is an unscanned inventory, not a corrupt
// harness configuration. The next fresh scan rewrites it under the registry writer lock.
fn inventory_cache(root: &Path) -> Value {
    optional(&root.join("inventory.json"))
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// Until an apply is verified, a snapshot must not claim that the pre-apply state
/// still exists. The registry writer lock serializes every inventory cache update.
fn forget_inventories<'a>(root: &Path, ids: impl IntoIterator<Item = &'a str>) -> Result<()> {
    let path = root.join("inventory.json");
    let mut cache = inventory_cache(root);
    let entries = cache.as_object_mut().context("inventory cache")?;
    let before = entries.len();
    for id in ids {
        entries.remove(id);
    }
    if entries.len() < before {
        write(&path, &cache)?;
    }
    Ok(())
}

fn cached_inventory(cache: &Value, target: &Value, receipts: &Value) -> Option<Value> {
    let tid = target["id"].as_str()?;
    let cached = cache.get(tid)?;
    if cached["target_id"] != tid || cached["target_hash"] != hash(target) {
        return None;
    }
    let mut inventory = cached.clone();
    native::bind_receipts(&mut inventory, tid, receipts);
    Some(inventory)
}

fn confirmed_inventory(
    root: &Path,
    target: &Value,
    receipts: &Value,
    native_id: &str,
) -> Option<Value> {
    if !matches!(target["harness"].as_str(), Some("codex" | "claude-code")) {
        return None;
    }
    let inventory = cached_inventory(&inventory_cache(root), target, receipts)?;
    if inventory["complete"] != true {
        return None;
    }
    let mut entries = inventory["plugins"]
        .as_array()?
        .iter()
        .filter(|entry| entry["id"] == native_id);
    let entry = entries.next()?;
    (entries.next().is_none() && native::confirms_installation(target, &inventory, entry))
        .then_some(inventory)
}

fn inventories(root: &Path, reg: &Value, receipts: &Value, fresh: bool) -> Result<Value> {
    let targets = reg["targets"].as_array().context("targets")?;
    if fresh {
        return scan_inventories(root, &targets.iter().collect::<Vec<_>>(), receipts);
    }
    let cache = inventory_cache(root);
    let mut results = Vec::with_capacity(targets.len());
    for target in targets {
        let tid = str_field(target, "id")?;
        let inventory = if matches!(
            target["harness"].as_str(),
            Some("claude-code" | "codex" | "hermes" | "antigravity" | "deepseek")
        ) {
            match cached_inventory(&cache, target, receipts) {
                Some(inventory) => inventory,
                None => json!({"target_id":tid,"complete":false,"supported":true,"unscanned":true,
                    "error":format!("Check now to inspect plugins on {}", text(&target["name"])),
                    "plugins":[],"fingerprint":""}),
            }
        } else {
            // OpenCode and Pi read the local configuration, including external edits, without a subprocess.
            native::inventory(target, receipts)
        };
        results.push(inventory);
    }
    Ok(Value::Array(results))
}
fn display_snapshot(root: &Path) -> Result<Value> {
    match locked_registry(root) {
        Ok((_lock, registry)) => {
            let mut receipts = load_receipts(root, &registry)?;
            snapshot(root, &registry, &mut receipts, false)
        }
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(contended) =>
        {
            let location = root.canonicalize()?;
            if let Ok(cache) = read(&root.join(DISPLAY_SNAPSHOT))
                && cache["location"] == json!(location)
                && cache["snapshot"]["registry"]["revision"].is_u64()
            {
                return Ok(cache["snapshot"].clone());
            }
            // A new data directory can open while its first check is already running.
            // Its registry is atomic on its own. Ownership and the plan wait for a complete read.
            Ok(
                json!({"registry":load_registry(root)?,"inventory":[],"activity":[],
                "sync":sync_status::unrecorded()}),
            )
        }
        Err(error) => Err(error),
    }
}

/// Assemble and publish the display state while the registry writer lock is held.
fn snapshot(root: &Path, reg: &Value, receipts: &mut Value, fresh: bool) -> Result<Value> {
    let path = root.join("activity.json");
    let activity = if path.exists() {
        read(&path)?
    } else {
        json!([])
    };
    let inventory = inventories(root, reg, receipts, fresh)?;
    remember_pi_filters(root, receipts, &inventory)?;
    let mut sync = sync_status::load(root)?;
    let mut plan = sync_status::current_plan(root, &sync, &reg["revision"]).unwrap_or(Value::Null);
    if !plan.is_null()
        || (sync["revision"] == reg["revision"] && sync["inventory_hash"].is_string())
    {
        let inventory_hash = hash(&enabled_observations(reg, &inventory)?);
        let expected = plan
            .get("inventory_hash")
            .unwrap_or(&sync["inventory_hash"]);
        if *expected != inventory_hash {
            sync["observation"] = json!(format!("{}:{inventory_hash}", text(&sync["observation"])));
            sync_status::clear_observation(&mut sync);
            plan = Value::Null;
        }
    }
    sync["plan"] = plan;
    let result = json!({"registry":reg,"inventory":inventory,"activity":activity,"custom_instructions":instructions::states(root,reg),
                "sync":sync});
    let cache_path = root.join(DISPLAY_SNAPSHOT);
    if let Err(error) = (|| -> Result<()> {
        let cached = json!({"location":root.canonicalize()?,"snapshot":&result});
        if read(&cache_path).ok().as_ref() != Some(&cached) {
            write(&cache_path, &cached)?;
        }
        Ok(())
    })() {
        eprintln!("Could not cache the registry display snapshot: {error:#}");
    }
    Ok(result)
}

fn enabled_observations(reg: &Value, inventory: &Value) -> Result<Value> {
    let enabled = planned_targets(reg, None)?;
    let observed: Vec<Value> = inventory
        .as_array()
        .context("inventory")?
        .iter()
        .filter(|entry| {
            enabled
                .iter()
                .any(|target| target["id"] == entry["target_id"])
        })
        .map(|entry| {
            let mut entry = entry.clone();
            if let Some(fields) = entry.as_object_mut() {
                fields.remove("target_hash");
            }
            entry
        })
        .collect();
    Ok(json!(observed))
}
/// The revision, settings and sync state, without a new inventory scan, and
/// nothing a full `snapshot` scans for.
fn status(root: &Path) -> Result<Value> {
    let registry = load_registry(root)?;
    Ok(
        json!({"revision":registry["revision"],"settings":registry["settings"],"sync":sync_status::load(root)?}),
    )
}
fn log(root: &Path, action: &str, status: &str, message: &str) -> Result<()> {
    let path = root.join("activity.json");
    let mut events = if path.exists() {
        read(&path)?
    } else {
        json!([])
    };
    let list = events.as_array_mut().context("Invalid activity log")?;
    list.push(event(action, status, message));
    if list.len() > ACTIVITY_LIMIT {
        list.drain(..list.len() - ACTIVITY_LIMIT);
    }
    write(&path, &events)
}
fn excluded_paths(build: &Value) -> Result<Vec<std::path::PathBuf>> {
    build
        .get("excluded")
        .map(|paths| serde_json::from_value(paths.clone()))
        .transpose()
        .map(Option::unwrap_or_default)
        .context("Invalid distribution exclusions")
}

fn prepare(root: &Path, plugin: &Value, h: &str, tid: &str) -> Result<Value> {
    let ds = plugin["distributions"]
        .as_array()
        .context("distributions")?;
    let d = ds
        .iter()
        .find(|d| d["harness"] == h)
        .with_context(|| sources::missing(plugin, h))?;
    let mut selected;
    let d = if plugin["native_source"] == "_coordinator" && d["profiles"][tid].is_object() {
        selected = d.clone();
        selected["path"] = d["profiles"][tid]["path"].clone();
        selected["source_digest"] = d["profiles"][tid]["source_digest"].clone();
        &selected
    } else {
        d
    };
    let custom = instructions::ensure_distribution(root, plugin, d)?;
    if crate::sources::is_adapted(d) {
        if let Some(expected) = d["adaptation_digest"].as_str() {
            ensure!(
                tree_hash(Path::new(str_field(plugin, "resolved_source")?))? == expected,
                "The local source changed. Adapt this plugin again."
            );
        }
        ensure!(
            d["source_revision"] == plugin["upstream_revision"],
            "AI adaptation is stale; regenerate for the current source revision"
        );
    }
    let source = Path::new(str_field(d, "path")?);
    if !source.is_dir() {
        bail!("Distribution not found: {}", source.display());
    }
    let canonical_source = source.canonicalize()?;
    ensure!(
        !root.canonicalize()?.starts_with(&canonical_source),
        "Distribution cannot contain the registry data directory"
    );
    let (name, version) = native::distribution_identity(h, source, d)?;
    if plugin["policy"] == "pinned" {
        if plugin["upstream_revision"].is_string() && plugin["upstream_version"] != "local" {
            ensure!(
                plugin["upstream_version"] == plugin["pinned_version"],
                "Resolved upstream does not match its pin"
            );
            ensure!(
                d["source_revision"] == plugin["upstream_revision"],
                "Distribution belongs to a different upstream revision; check for updates again"
            );
        } else {
            ensure!(
                plugin["pinned_version"] == version,
                "Local distribution does not match pinned version"
            );
        }
    }
    let excluded = excluded_paths(d)?;
    let digest = tree_hash_except(source, &excluded)?;
    if let Some(expected) = d["project_artifact_digest"].as_str() {
        ensure!(
            digest == expected,
            "Project adapter differs from its verified archive. Check for updates before applying"
        );
    }
    if d["origin"] == "native" && d["source_digest"].is_string() {
        ensure!(
            d["source_digest"] == digest,
            "The resolved build changed. Check its source again."
        );
    }
    let pi_source = if h == "pi" {
        sources::pi::binding(root, plugin, d, &name, &digest)?
    } else {
        None
    };
    let artifact = verified_slot(&root.join("artifacts").join(&digest), &digest)?;
    publish_copy(source, &artifact, &digest, &excluded)?;
    let native_id = native::native_id(h, str_field(plugin, "id")?, &name, &artifact)?;
    let mut prepared = json!({"source":source,"path":artifact,"digest":digest,"name":name,
        "version":version,"native_id":native_id,"excluded":excluded,"custom_instructions_digest":custom});
    if let Some(binding) = pi_source {
        prepared["pi_source"] = binding;
    }
    Ok(prepared)
}

/// Never patch a live directory during planning. A damaged copy stays in
/// place for its current readers until a new path is applied and verified.
fn verified_slot(parent: &Path, digest: &str) -> Result<std::path::PathBuf> {
    ensure!(!parent.is_symlink(), "Linked plugin directory");
    let mut slot = parent.join("plugin");
    let mut generation = 0;
    while fs::symlink_metadata(&slot).is_ok() {
        if tree_hash(&slot).is_ok_and(|actual| actual == digest) {
            break;
        }
        generation += 1;
        slot = parent.join(format!("plugin-{generation}"));
    }
    Ok(slot)
}

fn publish_copy(
    source: &Path,
    destination: &Path,
    digest: &str,
    excluded: &[std::path::PathBuf],
) -> Result<()> {
    if destination.try_exists()? {
        ensure!(
            tree_hash(destination)? == digest,
            "Prepared plugin changed. Check again."
        );
        return Ok(());
    }
    let parent = destination.parent().context("Plugin directory missing")?;
    fs::create_dir_all(parent)?;
    ensure!(
        !parent.is_symlink() && !destination.is_symlink(),
        "Linked plugin directory"
    );
    let staging = tempfile::tempdir_in(parent)?;
    copy_tree_except(source, staging.path(), excluded)?;
    ensure!(
        tree_hash(staging.path())? == digest,
        "Source changed during preparation"
    );
    fs::rename(staging.path(), destination)?;
    Ok(())
}

fn set_profile_destination(
    root: &Path,
    target: &Value,
    h: &str,
    pid: &str,
    artifact: &mut Value,
) -> Result<()> {
    if matches!(h, "pi" | "opencode") {
        // These harnesses run the configured directory directly. Keep each
        // profile's mutable files separate from the verified repair copy.
        let digest = str_field(artifact, "digest")?;
        let parent = root
            .join("installed")
            .join(profile_identity(target))
            .join(digest);
        let destination = verified_slot(&parent, digest)?;
        let name = str_field(artifact, "name")?;
        let id = native::native_id(h, pid, name, &destination)?;
        artifact["native_id"] = json!(id);
        artifact["destination"] = json!(destination);
    }
    Ok(())
}
fn install_artifacts(
    root: &Path,
    plugin: &Value,
    target: &Value,
    receipts: &Value,
    reinstall: bool,
) -> Result<Vec<Value>> {
    let h = str_field(target, "harness")?;
    let tid = str_field(target, "id")?;
    let pid = str_field(plugin, "id")?;
    let mut artifact = if let Some(main) = receipt_for(receipts, tid, pid, None)
        .filter(|r| reinstall && r["adopted"] != true && r["unverified"] != true)
    {
        retained_artifact(root, main, h).or_else(|error| {
            // Rebuild a lost cache only from the exact bytes that were installed.
            let restored = prepare(root, plugin, h, tid)?;
            if restored["digest"] != main["digest"] {
                return Err(error);
            }
            Ok(restored)
        })?
    } else {
        prepare(root, plugin, h, tid)?
    };
    set_profile_destination(root, target, h, pid, &mut artifact)?;
    let mut artifacts = vec![artifact];
    if h == "hermes" {
        if reinstall && artifacts[0]["retained"] == true {
            if let Some(server) = receipt_for(receipts, tid, pid, Some(native::HERMES_MCP)) {
                artifacts.push(retained_artifact(root, server, h)?);
            }
        } else if let Some(build) = plugin["distributions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["harness"] == h && d["project_digest"].is_string())
        {
            let main = &artifacts[0];
            let source = Path::new(str_field(main, "source")?)
                .parent()
                .context("Hermes adapter parent")?
                .join(native::HERMES_MCP);
            let expected = build["project_companion_digest"].as_str();
            ensure!(
                source.try_exists()? == expected.is_some(),
                "Hermes MCP package changed"
            );
            if let Some(expected) = expected {
                let digest = tree_hash(&source)?;
                ensure!(digest == expected, "Hermes MCP package changed");
                let (name, version) = native::distribution_identity(
                    h,
                    &source,
                    &json!({"component":native::HERMES_MCP,"version":main["version"]}),
                )?;
                ensure!(
                    name == format!("{}-mcp", str_field(main, "name")?),
                    "The Hermes MCP package belongs to another plugin"
                );
                let path = verified_slot(&root.join("artifacts").join(&digest), &digest)?;
                publish_copy(&source, &path, &digest, &[])?;
                let native_id = native::native_id(h, pid, &name, &path)?;
                let server = json!({"name":name,"version":version,"native_id":native_id,"component":native::HERMES_MCP,
                    "source":source,"path":path,"digest":digest,"custom_instructions_digest":main["custom_instructions_digest"]});
                artifacts.push(server);
            }
        }
    }
    Ok(artifacts)
}

fn installed_files_match(entry: &Value, artifact: &Value) -> bool {
    let Some(path) = entry["path"].as_str().filter(|p| !p.is_empty()) else {
        return false;
    };
    tree_hash(Path::new(path)).is_ok_and(|digest| artifact["digest"] == digest)
}
fn retained_artifact(root: &Path, receipt: &Value, harness: &str) -> Result<Value> {
    let path = Path::new(str_field(receipt, "path")?);
    let owned = root.join("artifacts").canonicalize()?;
    ensure!(
        path.canonicalize()?.starts_with(&owned),
        "Recorded artifact is outside the registry cache"
    );
    let digest = str_field(receipt, "digest")?;
    ensure!(
        tree_hash(path)? == digest,
        "Recorded artifact is missing or changed"
    );
    // A receipt written before receipts kept the name has a plugin whose manifest names it.
    let (name, version) = native::distribution_identity(harness, path, receipt)
        .context("Recorded artifact version changed")?;
    let (source_path, source_digest) =
        if receipt.get("source_path").is_none() && receipt.get("source_digest").is_none() {
            (path, digest)
        } else {
            let sp = Path::new(str_field(receipt, "source_path")?);
            let sd = str_field(receipt, "source_digest")?;
            ensure!(
                sp.is_dir()
                    && sp
                        .canonicalize()
                        .ok()
                        .is_some_and(|c| c.starts_with(&owned))
                    && tree_hash(sp)? == sd,
                "Recorded base artifact is missing or changed"
            );
            (sp, sd)
        };
    let mut saved = json!({"source":source_path,"source_path":source_path,"source_digest":source_digest,"path":path,"digest":digest,"name":name,"version":version,
         "native_id":str_field(receipt,"native_id")?,"retained":true,
         "component":receipt["component"],"custom_instructions_digest":receipt["custom_instructions_digest"]});
    if let Some(source) = receipt.get("pi_source") {
        ensure!(
            source["digest"] == digest,
            "Recorded Pi source does not match the retained build"
        );
        saved["pi_source"] = source.clone();
    }
    Ok(saved)
}
/// The optional `target_id` of a `plan` or `check` payload.
fn only_target(payload: &Value) -> Result<Option<&str>> {
    match &payload["target_id"] {
        Value::Null => Ok(None),
        v => Ok(Some(v.as_str().context("target_id must be a string")?)),
    }
}
/// The targets a plan compares: every enabled target, or only the one named.
fn planned_targets<'a>(reg: &'a Value, only: Option<&str>) -> Result<Vec<&'a Value>> {
    if let Some(tid) = only {
        return Ok(vec![enabled_target(reg, tid)?]);
    }
    Ok(reg["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .filter(|t| t["enabled"] == true)
        .collect())
}
fn enabled_target<'a>(reg: &'a Value, tid: &str) -> Result<&'a Value> {
    let target = reg["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .find(|t| t["id"] == tid)
        .context("Target not found")?;
    ensure!(target["enabled"] == true, "Target is disabled");
    Ok(target)
}
// Older receipts dropped autoload even when it was false. Only a fresh observation
// or verified installation makes an empty selection safe to restore automatically.
fn recorded_pi_filters(receipt: &Value) -> &Value {
    if receipt["pi_autoload_known"] == true {
        &receipt["pi_filters"]
    } else {
        &Value::Null
    }
}

fn record_pi_filters(receipt: &mut Value, entry: &Value) {
    if let Some(filters) = entry.get("pi_filters") {
        receipt["pi_filters"] = filters.clone();
        receipt["pi_autoload_known"] = json!(true);
    }
}

// Capture edits made through Pi even when the check has no work to apply.
// Absence is not evidence that the person removed all filters.
fn remember_pi_filters(root: &Path, receipts: &mut Value, inventories: &Value) -> Result<()> {
    let mut changed = false;
    for inv in inventories
        .as_array()
        .context("inventories")?
        .iter()
        .filter(|inv| inv["complete"] == true)
    {
        for item in inv["plugins"].as_array().context("installed plugins")? {
            if let (Some(key), Some(filters)) =
                (item["receipt_id"].as_str(), item.get("pi_filters"))
                && let Some(receipt) = receipts.get_mut(key)
                && recorded_pi_filters(receipt) != filters
            {
                record_pi_filters(receipt, item);
                changed = true;
            }
        }
    }
    if changed {
        write(&root.join("receipts.json"), receipts)?;
    }
    Ok(())
}

/// Calculates a plan, stores it for `apply` and records the check.
fn check_plan(
    root: &Path,
    reg: &Value,
    receipts: &mut Value,
    (only, plugin_id, reinstall): (Option<&str>, Option<&str>, Option<&str>),
    sources: Option<(Option<&BTreeSet<String>>, &[String])>,
) -> Result<Value> {
    if let Some(pid) = plugin_id {
        // A reinstall of one plugin may name no harness: it covers every harness the plugin is on.
        let tid = match only {
            Some(tid) => Some(tid),
            None if reinstall == Some(pid) => None,
            None => anyhow::bail!("A plugin install needs a target_id"),
        };
        let plugin = reg["plugins"]
            .as_array()
            .context("plugins")?
            .iter()
            .find(|p| p["id"] == pid)
            .context("Plugin not found")?;
        if let Some(tid) = tid {
            ensure!(
                plugin["targets"]
                    .as_array()
                    .context("plugin targets")?
                    .iter()
                    .any(|id| id == tid),
                "Select this harness for the plugin before installing it"
            );
        }
        ensure!(
            reinstall.is_none_or(|requested| requested == pid),
            "Reinstall must name the selected plugin"
        );
    }
    // Compare all desired native identities on this harness before narrowing the saved operations.
    // Otherwise two plugins that claim the same installation could both pass the scoped check.
    let observed = scan_inventories(root, &planned_targets(reg, only)?, receipts)?;
    remember_pi_filters(root, receipts, &observed)?;
    let mut plan = plan(
        root,
        reg,
        receipts,
        (only, plugin_id, reinstall),
        Some(observed),
    )?;
    if let Some(pid) = plugin_id {
        plan["operations"]
            .as_array_mut()
            .context("operations")?
            .retain(|op| {
                (op["plugin_id"] == pid || op["fleet_reconcile"] == true)
                    && matches!(
                        op["kind"].as_str(),
                        Some("install" | "activate" | "update" | "reinstall")
                    )
            });
        plan["plugin_id"] = json!(pid);
    }
    persist_plan(root, reg, &plan, (only, plugin_id, reinstall), sources)?;
    Ok(plan)
}

fn persist_plan(
    root: &Path,
    reg: &Value,
    plan: &Value,
    (only, plugin_id, reinstall): (Option<&str>, Option<&str>, Option<&str>),
    sources: Option<(Option<&BTreeSet<String>>, &[String])>,
) -> Result<()> {
    write(
        &root
            .join("plans")
            .join(format!("{}.json", str_field(plan, "id")?)),
        plan,
    )?;
    if plugin_id.is_none() {
        let checked = planned_targets(reg, only)?
            .into_iter()
            .map(|t| str_field(t, "id"))
            .collect::<Result<Vec<_>>>()?;
        sync_status::record_check(
            root,
            plan,
            &checked,
            only.is_none() && reinstall.is_none(),
            sources,
        )?;
    }
    prune_saved_plans(root, str_field(plan, "id")?);
    Ok(())
}

const PLAN_HISTORY_LIMIT: usize = 128;

fn prune_saved_plans(root: &Path, newest: &str) {
    let current = sync_status::load(root).unwrap_or_default();
    let published = current["plan_id"].as_str().unwrap_or("");
    let Ok(entries) = fs::read_dir(root.join("plans")) else {
        return;
    };
    let mut prior = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if path.extension().and_then(|ext| ext.to_str()) != Some("json")
            || uuid::Uuid::parse_str(stem).is_err()
            || !entry.file_type().is_ok_and(|ty| ty.is_file())
            || stem == newest
            || stem == published
        {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        prior.push((modified, path));
    }
    let protected = if newest == published || published.is_empty() {
        1
    } else {
        2
    };
    let excess = prior.len().saturating_sub(PLAN_HISTORY_LIMIT - protected);
    if excess == 0 {
        return;
    }
    prior.sort_unstable();
    for (_, path) in prior.into_iter().take(excess) {
        let _ = fs::remove_file(path);
    }
}
/// A value as a person reads it in a message: a string without its JSON quotes.
fn text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// Soft skill-exposure budget per harness: a sync that raises a harness's count above it emits a non-blocking surface warning.
/// Grounded in empirical skill dilution findings (6 -> 25 skills drops compliance by 11.7 pp).
const SKILL_SURFACE_WARNING_THRESHOLD: usize = 15;

/// Names as a sentence holds them: "A", "A and B", "A, B and C".
fn name_list<S: AsRef<str>>(names: &[S]) -> String {
    let names: Vec<&str> = names.iter().map(|name| name.as_ref()).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((only, _)) => (*only).to_owned(),
        None => String::new(),
    }
}

/// What a plan does to the skills one harness exposes: its name, the count now and after, and which plugins add how many.
struct SurfaceLine {
    target_name: String,
    installed: usize,
    total: usize,
    adds: String,
}

/// The surface warnings in words, one for the harnesses that go from the same count to the same count through the
/// same plugins (a list synced to three harnesses is one fact, not three), in the order the harnesses were read:
/// the change, which plugins bring it (the ones to decide about, not the whole list), what it costs and what lowers it.
fn surface_messages(lines: &[SurfaceLine]) -> Vec<String> {
    let mut groups: Vec<(usize, usize, &str, Vec<&str>)> = vec![];
    for line in lines {
        match groups.iter_mut().find(|(installed, total, adds, _)| {
            *installed == line.installed && *total == line.total && *adds == line.adds.as_str()
        }) {
            Some((_, _, _, names)) => names.push(line.target_name.as_str()),
            None => groups.push((
                line.installed,
                line.total,
                line.adds.as_str(),
                vec![line.target_name.as_str()],
            )),
        }
    }
    groups
        .into_iter()
        .map(|(installed, total, adds, names)| {
            let who = if names.len() > 1 { format!("{} each go", name_list(&names)) } else { format!("{} goes", name_list(&names)) };
            let adds = if adds.is_empty() { String::new() } else { format!(": {adds}") };
            format!(
                "{who} from {installed} to {total} skills{adds}. Above {SKILL_SURFACE_WARNING_THRESHOLD} a host picks the right skill less often. Sync fewer plugins to this harness."
            )
        })
        .collect()
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_dir())
}

fn read_replaces_file(path: &Path, out: &mut BTreeSet<String>) {
    if !is_regular_file(path) {
        return;
    }
    let Ok(bytes) = fs::read(path) else { return };
    let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else {
        return;
    };
    for entry in doc["plugin"]["replaces"].as_array().into_iter().flatten() {
        if let Some(name) = entry.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            out.insert(name.to_ascii_lowercase());
        }
    }
}

fn artifact_replaces(artifact_dir: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    read_replaces_file(&artifact_dir.join("sources.json"), &mut found);
    let skills_dir = artifact_dir.join("skills");
    if is_real_dir(&skills_dir)
        && let Ok(entries) = fs::read_dir(&skills_dir)
    {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                read_replaces_file(&entry.path().join("sources.json"), &mut found);
            }
        }
    }
    found
}

fn skill_frontmatter(dir: &Path) -> Option<serde_yaml::Value> {
    let text = fs::read_to_string(dir.join("SKILL.md")).ok()?;
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next()? != "---" {
        return None;
    }
    let mut yaml = String::new();
    for line in lines {
        if line.trim_end() == "---" {
            return serde_yaml::from_str(&yaml).ok();
        }
        yaml.push_str(line);
        yaml.push('\n');
    }
    None
}

/// A skill the selected harness keeps out of the model's choices is outside its skill budget (ADR-0044).
fn user_only_skill(harness: &str, dir: &Path) -> bool {
    match harness {
        "codex" => {
            let agents = dir.join("agents");
            let policy = agents.join("openai.yaml");
            if agents.is_symlink() || policy.is_symlink() {
                return true;
            }
            if matches!(policy.try_exists(), Ok(false)) {
                return false;
            }
            // A present, unreadable invocation policy is never an implicit opt-in.
            orchestration::read_text(&policy)
                .and_then(|yaml| serde_yaml::from_str::<serde_yaml::Value>(&yaml).ok())
                .is_none_or(|doc| {
                    let flag = &doc["policy"]["allow_implicit_invocation"];
                    !flag.is_null() && flag.as_bool() != Some(true)
                })
        }
        "claude-code" | "vscode-copilot" | "pi" | "antigravity" => skill_frontmatter(dir)
            .is_some_and(|front| {
                let flag = &front["disable-model-invocation"];
                flag.as_bool() == Some(true)
                    || (harness == "claude-code"
                        && (flag.as_u64() == Some(1)
                            || flag.as_str().is_some_and(|value| {
                                matches!(
                                    value.to_ascii_lowercase().as_str(),
                                    "true" | "yes" | "on" | "1"
                                )
                            })))
            }),
        _ => false,
    }
}

fn artifact_skills(harness: &str, artifact_dir: &Path) -> Option<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    let skills_dir = artifact_dir.join("skills");
    if !is_real_dir(&skills_dir) {
        return None;
    }
    let entries = fs::read_dir(&skills_dir).ok()?;
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir())
            && is_regular_file(&entry.path().join("SKILL.md"))
            && !user_only_skill(harness, &entry.path())
            && let Some(name) = entry.file_name().to_str()
        {
            found.insert(name.to_ascii_lowercase());
        }
    }
    Some(found)
}

fn installed_candidates(h: &str, old: &Value) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = [old["name"].as_str(), old["plugin_name"].as_str()]
        .into_iter()
        .flatten()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if h == "pi" || h == "opencode" {
        if let Some(raw) = old["name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let stripped = raw
                .strip_prefix("file://")
                .unwrap_or(raw)
                .trim_end_matches(['/', '\\']);
            if let Some(leaf) = stripped
                .rsplit(['/', '\\'])
                .next()
                .filter(|s| !s.is_empty())
            {
                out.insert(leaf.to_ascii_lowercase());
            }
        }
        if let Some(pkg_dir) = old["path"].as_str().filter(|s| !s.is_empty()) {
            let pkg_json = Path::new(pkg_dir).join("package.json");
            if is_regular_file(&pkg_json)
                && let Ok(bytes) = fs::read(&pkg_json)
                && let Ok(doc) = serde_json::from_slice::<Value>(&bytes)
                && let Some(name) = doc["name"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            {
                let lower = name.to_ascii_lowercase();
                if let Some((_, short)) = lower.split_once('/')
                    && !short.is_empty()
                {
                    out.insert(short.to_owned());
                }
                out.insert(lower);
            }
        }
    }
    out
}

fn active_copy(entry: &Value) -> bool {
    entry["present"] != false && entry["enabled"] != false
}

#[allow(clippy::too_many_arguments)]
fn record_target_surface(
    target: &Value,
    tid: &str,
    h: &str,
    selected_plugin: Option<&str>,
    skills_by_plugin: &BTreeMap<&str, (String, BTreeSet<String>)>,
    blocked_plugins: &BTreeSet<&str>,
    installed: &[Value],
    desired_native: &[Value],
    removed_native: &BTreeSet<&str>,
    surface_lines: &mut Vec<SurfaceLine>,
    surface_warnings: &mut Vec<Value>,
) {
    if selected_plugin
        .is_some_and(|sel| blocked_plugins.contains(sel) || !skills_by_plugin.contains_key(sel))
    {
        return;
    }
    let active: Vec<(&str, &str, usize)> = skills_by_plugin
        .iter()
        .filter(|(pid, (_, skills))| !blocked_plugins.contains(**pid) && !skills.is_empty())
        .map(|(pid, (name, skills))| (*pid, name.as_str(), skills.len()))
        .collect();
    // What the harness exposes now (`installed_skills`) beside what it will after this plan (`total`): a count
    // the person already synced is a fact of their list, and only a plan that raises it is a warning.
    let mut installed_skills = 0usize;
    let mut unmanaged_skills = 0usize;
    let desired_keys: BTreeSet<String> = desired_native
        .iter()
        .filter_map(Value::as_str)
        .map(|id| native::id_key(h, id))
        .collect();
    let removed_keys: BTreeSet<String> = removed_native
        .iter()
        .map(|id| native::id_key(h, id))
        .collect();
    for old in installed.iter().filter(|old| active_copy(old)) {
        let Some(oid) = old["id"].as_str() else {
            continue;
        };
        let key = native::id_key(h, oid);
        let removed = removed_keys.contains(&key);
        if desired_keys.contains(&key) {
            continue;
        }
        if let Some(pkg_dir) = old["path"].as_str().filter(|s| !s.is_empty()) {
            let skills = artifact_skills(h, Path::new(pkg_dir)).map_or(0, |found| found.len());
            installed_skills += skills;
            if !removed {
                unmanaged_skills += skills;
            }
        }
    }
    // What each listed plugin exposes there now, in the order of `active`: nothing while it is not installed or is switched off.
    let installed_of: Vec<usize> = active
        .iter()
        .map(|(pid, _, count)| {
            let mut copies = installed
                .iter()
                .filter(|old| old["registry_id"] == *pid && active_copy(old))
                .peekable();
            if copies.peek().is_none() {
                return 0;
            }
            let mut inventories = copies
                .filter_map(|old| old["path"].as_str().filter(|s| !s.is_empty()))
                .filter_map(|dir| artifact_skills(h, Path::new(dir)));
            // Fall back only if the installed skills cannot be read. A readable folder can expose zero skills.
            let Some(mut found) = inventories.next() else {
                return *count;
            };
            for inventory in inventories {
                found.extend(inventory);
            }
            found.len()
        })
        .collect();
    installed_skills += installed_of.iter().sum::<usize>();
    let active_total: usize = active.iter().map(|(_, _, count)| *count).sum();
    let total = active_total + unmanaged_skills;
    if total <= SKILL_SURFACE_WARNING_THRESHOLD || total <= installed_skills {
        return;
    }
    let target_name = text(&target["name"]);
    let adds: Vec<String> = active
        .iter()
        .zip(&installed_of)
        .filter(|((_, _, count), before)| count > *before)
        .map(|((_, name, count), before)| format!("{name} adds {}", count - before))
        .collect();
    let by_plugin: Vec<Value> = active
        .iter()
        .zip(&installed_of)
        .map(|((pid, name, count), before)| json!({"plugin_id": pid, "name": name, "installed_skills": before, "skills": count}))
        .collect();
    surface_lines.push(SurfaceLine {
        target_name,
        installed: installed_skills,
        total,
        adds: name_list(&adds),
    });
    let mut entry = json!({
        "target_id": tid,
        "installed_skills": installed_skills,
        "exposed_skills": total,
        "threshold": SKILL_SURFACE_WARNING_THRESHOLD,
        "by_plugin": by_plugin,
    });
    if unmanaged_skills > 0 {
        entry["unmanaged_skills"] = json!(unmanaged_skills);
    }
    surface_warnings.push(entry);
}

/// The plugin an installed copy holds: a Codex or Claude Code id has it before the marketplace, while
/// a Pi or OpenCode id is only a path, so the package there says it.
fn copy_name(h: &str, id: &str, path: &Value) -> Option<String> {
    match h {
        "codex" | "claude-code" => {
            let (name, market) = id.split_once('@')?;
            (!name.is_empty() && !market.is_empty()).then(|| name.to_owned())
        }
        "opencode" | "pi" => {
            let path = path.as_str().filter(|path| !path.is_empty())?;
            let (name, _) = native::identity(h, Path::new(path)).ok()?;
            Some(name)
        }
        _ => None,
    }
}

/// A copy of this plugin that Mukade made for an earlier row or profile folder, which no receipt owns
/// here. The harness would go on using it beside a new one, so the person adopts it first.
fn left_copy<'a>(
    root: &Path,
    h: &str,
    installed: &'a [Value],
    artifact: &Value,
) -> Option<&'a Value> {
    installed.iter().find(|entry| {
        let id = entry["id"].as_str().unwrap_or("");
        let ours = if matches!(h, "opencode" | "pi") {
            entry["path"].as_str().is_some_and(|path| {
                marker::canonicalize_clean(Path::new(path))
                    .starts_with(marker::canonicalize_clean(root))
            })
        } else {
            id.contains("@mukade-")
        };
        ours && entry["managed"] != true
            && active_copy(entry)
            && copy_name(h, id, &entry["path"])
                .is_some_and(|name| artifact["name"] == name.as_str())
    })
}

/// What Claude Code still records under this plugin's own id when the files are gone, as after its
/// profile was moved: nothing to adopt, and nothing an install could overwrite.
fn stale_record<'a>(installed: &'a [Value], native_id: &str) -> Option<&'a Value> {
    installed.iter().find(|entry| {
        entry["id"] == native_id && entry["managed"] != true && entry["present"] == false
    })
}

// Copies from different places have different ids, yet the harness uses only one of them, or registers
// the same MCP server twice.
#[allow(clippy::too_many_arguments)]
fn record_duplicates(
    reg: &Value,
    target: &Value,
    h: &str,
    selected_plugin: Option<&str>,
    installed: &[Value],
    operations: &[Value],
    removed_native: &BTreeSet<&str>,
    warnings: &mut Vec<String>,
    overlaps: &mut Vec<Value>,
) {
    let mut active = BTreeMap::new();
    for entry in installed {
        if active_copy(entry)
            && let Some(id) = entry["id"].as_str()
            && !removed_native.contains(id)
        {
            let name = copy_name(h, id, &entry["path"]);
            active.insert(id, (entry["registry_id"].as_str(), name));
        }
    }
    for op in operations
        .iter()
        .filter(|op| op["target_id"] == target["id"])
    {
        if let Some(id) = op["artifact"]["native_id"].as_str() {
            if let Some(previous) = op["previous_id"].as_str() {
                active.remove(previous);
            }
            let name = copy_name(h, id, &op["artifact"]["path"]);
            active.insert(id, (op["plugin_id"].as_str(), name));
        }
    }

    let mut copies = BTreeMap::<_, Vec<_>>::new();
    for (id, (owner, name)) in active {
        if let Some(name) = name {
            copies.entry(name).or_default().push((id, owner));
        }
    }
    for (name, entries) in copies {
        if entries.len() < 2 {
            continue;
        }
        let owners: BTreeSet<_> = entries.iter().filter_map(|(_, owner)| *owner).collect();
        if owners.is_empty() || selected_plugin.is_some_and(|pid| !owners.contains(pid)) {
            continue;
        }
        // A collection's coordinator and the source it is named after are two parts of one
        // plugin, which Mukade installs side by side: removing either would break it.
        let projects: BTreeSet<_> = owners
            .iter()
            .map(|owner| {
                reg["plugins"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|plugin| plugin["id"] == *owner)
                    .and_then(|plugin| plugin["native_project"].as_str())
            })
            .collect();
        if entries.iter().all(|(_, owner)| owner.is_some())
            && projects.len() == 1
            && projects.iter().all(Option::is_some)
        {
            continue;
        }
        let ids: Vec<_> = entries.iter().map(|(id, _)| *id).collect();
        warnings.push(format!(
            "On {}, {} provide the same plugin. Keep one copy of {name} enabled to avoid duplicate skills or MCP servers.",
            text(&target["name"]), name_list(&ids)
        ));
        overlaps.push(json!({
            "target_id": target["id"], "kind": "duplicate_plugin", "plugin_name": name,
            "plugin_ids": owners, "native_ids": ids
        }));
    }
}

#[allow(clippy::too_many_arguments)]
fn record_target_overlaps(
    target: &Value,
    tid: &str,
    h: &str,
    selected_plugin: Option<&str>,
    replaces_by_plugin: &BTreeMap<&str, (String, BTreeSet<String>)>,
    blocked_plugins: &BTreeSet<&str>,
    installed: &[Value],
    desired_native: &[Value],
    removed_native: &BTreeSet<&str>,
    warnings: &mut Vec<String>,
    overlaps: &mut Vec<Value>,
) {
    let mut claimers: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
    for (&pid, (pname, names)) in replaces_by_plugin {
        if !blocked_plugins.contains(pid) {
            for name in names {
                claimers
                    .entry(name.clone())
                    .or_default()
                    .push((pid, pname.as_str()));
            }
        }
    }
    let target_name = text(&target["name"]);
    for (replaced, owners) in &claimers {
        if owners.len() > 1
            && selected_plugin.is_none_or(|sel| owners.iter().any(|(pid, _)| *pid == sel))
        {
            let ids: Vec<&str> = owners.iter().map(|(pid, _)| *pid).collect();
            let names: Vec<&str> = owners.iter().map(|(_, name)| *name).collect();
            let all = if names.len() == 2 { "both" } else { "all" };
            warnings.push(format!(
                "{target_name}: {} {all} replace {replaced}, so a host has more than one answer for the same request. Keep one of them on this harness.",
                name_list(&names)
            ));
            overlaps.push(json!({"target_id":tid,"replaced":replaced,"plugin_ids":ids,"kind":"shared_replacement"}));
        }
    }
    let desired_keys: BTreeSet<String> = desired_native
        .iter()
        .filter_map(Value::as_str)
        .map(|id| native::id_key(h, id))
        .collect();
    let removed_keys: BTreeSet<String> = removed_native
        .iter()
        .map(|id| native::id_key(h, id))
        .collect();
    for old in installed {
        let old_key = old["id"].as_str().map(|id| native::id_key(h, id));
        if !active_copy(old)
            || old_key
                .as_ref()
                .is_some_and(|key| desired_keys.contains(key) || removed_keys.contains(key))
        {
            continue;
        }
        for candidate in installed_candidates(h, old) {
            if let Some(owners) = claimers.get(&candidate) {
                if selected_plugin.is_some_and(|sel| !owners.iter().any(|(pid, _)| *pid == sel)) {
                    continue;
                }
                let ids: Vec<&str> = owners.iter().map(|(pid, _)| *pid).collect();
                let names: Vec<&str> = owners.iter().map(|(_, name)| *name).collect();
                let verb = if names.len() == 1 {
                    "replaces"
                } else {
                    "replace"
                };
                warnings.push(format!(
                    "{target_name}: {candidate} is still installed beside {}, which {verb} it, so a host has more than one answer for the same request. Uninstall {candidate} there, or switch it off.",
                    name_list(&names)
                ));
                overlaps.push(json!({"target_id":tid,"replaced":candidate,"plugin_ids":ids,"installed_id":old["id"],"kind":"installed_original"}));
            }
        }
    }
}

/// A single unowned Antigravity copy may be replaced after review. Keep other
/// owners, protected copies and ambiguous native names out of this path.
fn antigravity_replacement<'a>(
    installed: &'a [Value],
    native_id: &str,
    key: &str,
) -> Option<&'a Value> {
    let mut matching = installed.iter().filter(|entry| {
        entry["id"]
            .as_str()
            .is_some_and(|id| native::id_key("antigravity", id) == key)
    });
    let copy = matching.next()?;
    (matching.next().is_none()
        && (cfg!(windows) || copy["id"] == native_id)
        && copy["registry_id"].is_null()
        && copy["managed"] != true
        && copy["removal_protected"] != true
        && copy["present"] != false)
        .then_some(copy)
}

struct PreparedCandidate<'a> {
    plugin: &'a Value,
    pid: &'a str,
    repairing: bool,
    artifacts: Vec<Value>,
    version_is_current: bool,
    mukade_meta: Option<fleet::MukadePackageMeta>,
}

fn count_unmanaged_skills(
    target: &Value,
    h: &str,
    installed: &[Value],
    desired_native: &[Value],
    removed_native: &BTreeSet<&str>,
) -> usize {
    let desired_keys: BTreeSet<String> = desired_native
        .iter()
        .filter_map(Value::as_str)
        .map(|id| native::id_key(h, id))
        .collect();
    let removed_keys: BTreeSet<String> = removed_native
        .iter()
        .map(|id| native::id_key(h, id))
        .collect();
    let mut unmanaged = 0usize;
    for old in installed.iter().filter(|old| active_copy(old)) {
        let Some(oid) = old["id"].as_str() else {
            continue;
        };
        let key = native::id_key(h, oid);
        let removed = removed_keys.contains(&key);
        if desired_keys.contains(&key) || (target["exclusive"] == true && !removed) || removed {
            continue;
        }
        if let Some(pkg_dir) = old["path"].as_str().filter(|s| !s.is_empty()) {
            unmanaged += artifact_skills(h, Path::new(pkg_dir)).map_or(0, |found| found.len());
        }
    }
    unmanaged
}

fn collect_removal_operations(
    reg: &Value,
    target: &Value,
    tid: &str,
    installed: &[Value],
    desired_native: &[Value],
    target_clear: bool,
) -> Vec<Value> {
    let mut removal_ops = Vec::new();
    if target_clear {
        for old in installed {
            if old["removal_protected"] == true {
                continue;
            }
            let retired = old["component"] == native::HERMES_MCP
                && reg["plugins"].as_array().into_iter().flatten().any(|p| {
                    p["id"] == old["registry_id"]
                        && p["targets"]
                            .as_array()
                            .is_some_and(|ids| ids.contains(&target["id"]))
                });
            let exclusive = target["exclusive"] == true
                && matches!(
                    reg["settings"]["removal_policy"].as_str(),
                    Some("remove" | "immediate")
                );
            if (retired || exclusive) && !desired_native.contains(&old["id"]) {
                let mut removal = json!({"target_id":tid,"plugin_id":old["registry_id"].as_str().unwrap_or(""),"name":old["name"],"kind":"remove","from_version":old["version"],"to_version":"","reason":"The plugin no longer includes its Hermes MCP package","native_id":old["id"]});
                if !retired {
                    removal["reason"] = json!("Not in the list for this harness");
                }
                if old["present"] == false {
                    removal["present"] = json!(false);
                }
                removal_ops.push(removal);
            }
        }
    }
    removal_ops
}

fn plan(
    root: &Path,
    reg: &Value,
    receipts: &Value,
    selection: (Option<&str>, Option<&str>, Option<&str>),
    observed: Option<Value>,
) -> Result<Value> {
    plan_scoped(root, reg, receipts, selection, observed, None)
}

fn plan_scoped(
    root: &Path,
    reg: &Value,
    receipts: &Value,
    (only_target, selected_plugin, reinstall): (Option<&str>, Option<&str>, Option<&str>),
    observed: Option<Value>,
    project_plugins: Option<&BTreeSet<String>>,
) -> Result<Value> {
    let currency = projects::Currency::new(reg);
    let bindings = instructions::bindings(root, reg)?;
    let targets = planned_targets(reg, only_target)?;
    let targets_for_review: BTreeMap<_, _> = targets
        .iter()
        .map(|t| {
            Ok((
                str_field(t, "id")?,
                json!({"name":t["name"],"root":t["root"],"harness":t["harness"]}),
            ))
        })
        .collect::<Result<_>>()?;
    let invs = match observed {
        Some(observed) => observed,
        None => scan_inventories(root, &targets, receipts)?,
    };
    // A record that cannot be read holds nothing back: the plan tries again.
    let held = holds::read(root).unwrap_or_default();
    let mut ops: Vec<Value> = vec![];
    let mut blockers = vec![];
    // The same blockers, by the pair they hold back (`target_id`, `plugin_id`, `reason`), so a cell can say
    // it is not ready instead of what the snapshot shows. A harness that cannot be read has none: its column says so.
    let mut blocked: Vec<Value> = vec![];
    let mut warnings: Vec<String> = vec![];
    let mut overlaps: Vec<Value> = vec![];
    let mut surface_warnings: Vec<Value> = vec![];
    let mut surface_lines: Vec<SurfaceLine> = vec![];
    let mut fleet_folding = serde_json::Map::new();
    let mut codex_agents = serde_json::Map::new();
    let mut fleet_requires_removals: Vec<Value> = vec![];
    for target in targets {
        let tid = str_field(target, "id")?;
        let h = str_field(target, "harness")?;
        let inv = invs
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["target_id"] == tid)
            .unwrap();
        if inv["complete"] != true {
            blockers.push(format!(
                "{}: {}",
                text(&target["name"]),
                text(&inv["error"])
            ));
            continue;
        }
        let installed = inv["plugins"].as_array().context("inventory plugins")?;
        let blocked_before = blockers.len();
        let mut desired_native = vec![];
        let mut owners: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
        let mut protected_installs = BTreeSet::new();
        let mut replaces_by_plugin: BTreeMap<&str, (String, BTreeSet<String>)> = BTreeMap::new();
        let mut skills_by_plugin: BTreeMap<&str, (String, BTreeSet<String>)> = BTreeMap::new();
        let mut prepare_failed_pids = BTreeSet::new();
        let mut candidates: Vec<PreparedCandidate<'_>> = Vec::new();
        for plugin in reg["plugins"]
            .as_array()
            .context("plugins")?
            .iter()
            .filter(|p| {
                p["targets"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!(tid)))
            })
        {
            let pid = str_field(plugin, "id")?;
            for old in installed.iter().filter(|i| i["registry_id"] == pid) {
                owners
                    .entry(native::id_key(h, str_field(old, "id")?))
                    .or_default()
                    .insert(pid);
            }
            // Without a build this plugin has no additional native identity to claim here.
            // Its installed identities above still protect it from another plugin's install.
            if selected_plugin.is_some_and(|selected| selected != pid)
                && plugin["distributions"]
                    .as_array()
                    .is_some_and(|builds| builds.iter().all(|d| d["harness"] != h))
            {
                desired_native.extend(
                    installed
                        .iter()
                        .filter(|i| i["registry_id"] == pid)
                        .map(|i| i["id"].clone()),
                );
                continue;
            }
            let repairing = reinstall == Some(pid);
            let prepared =
                if let Some(reason) = plugin["source_error"].as_str().filter(|_| !repairing) {
                    Err(anyhow::anyhow!("{reason}"))
                } else {
                    currency
                        .check(plugin, h)
                        .and_then(|_| install_artifacts(root, plugin, target, receipts, repairing))
                };
            let artifacts = match prepared.and_then(|artifacts| {
                if h == "pi"
                    && artifacts.iter().any(|a| a["pi_source"].is_object())
                    && let Some(error) = installed
                        .iter()
                        .filter(|item| item["registry_id"] != pid)
                        .find_map(|item| item["pi_manifest_error"].as_str())
                {
                    bail!("{error}. Repair the package or remove its registration before syncing.");
                }
                Ok(artifacts)
            }) {
                Ok(artifacts) => artifacts,
                Err(e) => {
                    if selected_plugin.is_none_or(|selected| selected == pid) {
                        blockers.push(format!(
                            "{} / {}: {e:#}",
                            text(&target["name"]),
                            text(&plugin["name"])
                        ));
                    }
                    blocked
                        .push(json!({"target_id":tid,"plugin_id":pid,"reason":format!("{e:#}")}));
                    desired_native.extend(
                        installed
                            .iter()
                            .filter(|i| i["registry_id"] == pid)
                            .map(|i| i["id"].clone()),
                    );
                    prepare_failed_pids.insert(pid);
                    continue;
                }
            };
            let mut mukade_meta = None;
            for artifact in &artifacts {
                if artifact["component"].is_null() {
                    let base_path = artifact["source_path"]
                        .as_str()
                        .or_else(|| artifact["path"].as_str());
                    if let Some(bp) = base_path {
                        mukade_meta = fleet::read_mukade_package(Path::new(bp))?;
                    }
                }
            }
            let version_is_current = !repairing
                && receipt_for(receipts, tid, pid, None).is_some_and(|receipt| {
                    receipt["unverified"] != true
                        && artifacts.first().is_some_and(|a| {
                            a["digest"]
                                == *receipt.get("source_digest").unwrap_or(&receipt["digest"])
                        })
                });
            for artifact in &artifacts {
                let native_id = str_field(artifact, "native_id")?;
                let key = native::id_key(h, native_id);
                owners.entry(key.clone()).or_default().insert(pid);
                let owned = installed
                    .iter()
                    .find(|i| i["registry_id"] == pid && i["component"] == artifact["component"]);
                if h == "pi"
                    && let Some(source) = artifact["pi_source"]["source"].as_str()
                {
                    // A local copy has a different native ID from Pi's own npm or Git entry.
                    owners
                        .entry(format!("Pi package {}", text(&artifact["name"])))
                        .or_default()
                        .insert(pid);
                    for entry in installed.iter().filter(|item| item["registry_id"] != pid) {
                        let other = str_field(entry, "id")?;
                        if sources::pi::matches_entry(source, other)
                            || entry["pi_package_name"] == artifact["name"]
                        {
                            owners.entry(other.to_owned()).or_default().insert(pid);
                            protected_installs.insert(other.to_owned());
                        }
                    }
                }
                let replacement = if h == "antigravity" && owned.is_none() {
                    antigravity_replacement(installed, native_id, &key)
                } else {
                    None
                };
                if owned.is_none()
                    && let Some(copy) = left_copy(root, h, installed, artifact)
                {
                    let key = native::id_key(h, str_field(copy, "id")?);
                    owners.entry(key.clone()).or_default().insert(pid);
                    protected_installs.insert(key);
                }
                if replacement.is_none()
                    && stale_record(installed, native_id).is_none()
                    && installed.iter().any(|i| {
                        i["id"]
                            .as_str()
                            .is_some_and(|id| native::id_key(h, id) == key)
                            && (i["registry_id"] != pid || i["component"] != artifact["component"])
                    })
                {
                    protected_installs.insert(key);
                }
                desired_native.push(artifact["native_id"].clone());
                if let Some(old) = owned.or(replacement) {
                    desired_native.push(old["id"].clone());
                }
            }
            candidates.push(PreparedCandidate {
                plugin,
                pid,
                repairing,
                version_is_current,
                mukade_meta,
                artifacts,
            });
        }
        // A pair can collide with two separate plugins. Collect every claim first, even from
        // already installed or blocked plugins, then drop every operation of each competing owner.
        let mut blocked_plugins: BTreeSet<&str> = BTreeSet::new();
        for (native_id, plugins) in owners {
            if plugins.len() > 1 || protected_installs.contains(&native_id) {
                let reason = if plugins.len() == 1
                    && installed.iter().any(|entry| {
                        entry["managed"] != true
                            && entry["id"]
                                .as_str()
                                .is_some_and(|id| native::id_key(h, id) == native_id)
                    }) {
                    format!(
                        "Installation {native_id} is already here. Adopt it on this profile before syncing."
                    )
                } else {
                    format!(
                        "Native installation {native_id} is claimed by another plugin or component."
                    )
                };
                if selected_plugin.is_none_or(|pid| plugins.contains(pid)) {
                    blockers.push(format!("{}: {reason}", text(&target["name"])));
                }
                for pid in &plugins {
                    if !blocked
                        .iter()
                        .any(|b| b["target_id"] == tid && b["plugin_id"] == *pid)
                    {
                        blocked.push(json!({"target_id":tid,"plugin_id":pid,"reason":reason,"native_id":native_id}));
                    }
                }
                blocked_plugins.extend(plugins);
            }
        }

        let prelim_removals = if selected_plugin.is_none() && project_plugins.is_none() {
            collect_removal_operations(
                reg,
                target,
                tid,
                installed,
                &desired_native,
                blockers.len() == blocked_before && broken_markets(inv).next().is_none(),
            )
        } else {
            Vec::new()
        };
        let prelim_removed_native = prelim_removals
            .iter()
            .filter_map(|op| op["native_id"].as_str())
            .collect();
        let mut unmanaged_skills = count_unmanaged_skills(
            target,
            h,
            installed,
            &desired_native,
            &prelim_removed_native,
        );

        let live_holds: BTreeMap<String, String> = holds::live(&held, tid).into_iter().collect();
        let is_active_updatable_candidate = |cand: &PreparedCandidate<'_>| -> bool {
            if blocked_plugins.contains(cand.pid) || live_holds.contains_key(cand.pid) {
                return false;
            }
            let installed_main = installed
                .iter()
                .find(|old| old["registry_id"] == cand.pid && old["component"].is_null());
            let currently_active = installed_main.is_some_and(active_copy);
            if let Some(sel) = selected_plugin
                && cand.pid != sel
                && !currently_active
            {
                return false;
            }
            if let Some(old) = installed_main
                && old["enabled"] == false
            {
                if h == "antigravity" {
                    return false;
                }
                let rec = receipt_for(receipts, tid, cand.pid, None).unwrap_or(&Value::Null);
                if h == "claude-code" && !rec.is_null() && rec["adopted"] != true {
                    return true;
                }
                let market_broken = old["id"]
                    .as_str()
                    .and_then(|id| id.split_once('@'))
                    .is_some_and(|(_, market)| broken_markets(inv).any(|b| b["name"] == market));
                return cand.repairing
                    || !cand.version_is_current
                    || old["present"] == false
                    || rec["unverified"] == true
                    || market_broken;
            }
            true
        };

        let desired_keys: BTreeSet<String> = desired_native
            .iter()
            .filter_map(Value::as_str)
            .map(|id| native::id_key(h, id))
            .collect();
        let prelim_removed_keys: BTreeSet<String> = prelim_removed_native
            .iter()
            .map(|id| native::id_key(h, id))
            .collect();
        let mut retained_mukade: Vec<fleet::MukadePackageMeta> = Vec::new();
        let mut retained_non_mukade_skills = 0usize;
        let mut retained_carrier_exists = false;
        for old in installed
            .iter()
            .filter(|old| active_copy(old) && old["component"].is_null())
        {
            if let Some(pid) = old["registry_id"].as_str().filter(|pid| {
                prepare_failed_pids.contains(*pid)
                    || blocked_plugins.contains(*pid)
                    || live_holds.contains_key(*pid)
            }) {
                let installed_dir = old["path"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(Path::new);
                let base_dir = receipt_for(receipts, tid, pid, None)
                    .and_then(|r| r["source_path"].as_str().or_else(|| r["path"].as_str()))
                    .map(Path::new)
                    .or(installed_dir);
                if let (Some(bdir), Some(idir)) = (base_dir, installed_dir)
                    && let Some(disk_meta) = fleet::installed_meta_reflecting_disk(bdir, idir)?
                {
                    if h != "codex" && fleet::installed_has_system_block(idir) {
                        retained_carrier_exists = true;
                    }
                    retained_mukade.push(disk_meta);
                } else if let Some(idir) = installed_dir {
                    retained_non_mukade_skills += artifact_skills(h, idir).map_or(0, |s| s.len());
                }
                continue;
            }
            if h == "codex"
                && let Some(oid) = old["id"].as_str()
            {
                let key = native::id_key(h, oid);
                if !desired_keys.contains(&key)
                    && !prelim_removed_keys.contains(&key)
                    && !(target["exclusive"] == true && selected_plugin.is_none())
                    && let Some(idir) = old["path"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(Path::new)
                    && !fleet::has_codex_session_context_hook(idir)
                    && let Some(disk_meta) = fleet::installed_meta_reflecting_disk(idir, idir)?
                {
                    let counted = artifact_skills("codex", idir).map_or(0, |s| s.len());
                    unmanaged_skills = unmanaged_skills.saturating_sub(counted);
                    retained_mukade.push(disk_meta);
                }
            }
        }

        let mut updatable_mukade: Vec<fleet::MukadePackageMeta> = candidates
            .iter()
            .filter(|cand| is_active_updatable_candidate(cand))
            .filter_map(|cand| cand.mukade_meta.clone())
            .collect();
        updatable_mukade.sort_by(|a, b| a.slug.cmp(&b.slug));
        let updatable_mukade_slugs: BTreeSet<String> =
            updatable_mukade.iter().map(|m| m.slug.clone()).collect();

        let mut active_mukade = updatable_mukade.clone();
        for disk_meta in &retained_mukade {
            if !active_mukade.iter().any(|m| m.slug == disk_meta.slug) {
                active_mukade.push(disk_meta.clone());
            }
        }
        active_mukade.sort_by(|a, b| a.slug.cmp(&b.slug));

        let non_mukade_managed_skills: usize = candidates
            .iter()
            .filter(|cand| is_active_updatable_candidate(cand) && cand.mukade_meta.is_none())
            .flat_map(|cand| cand.artifacts.iter())
            .filter_map(|a| a["path"].as_str())
            .map(|p| artifact_skills(h, Path::new(p)).map_or(0, |s| s.len()))
            .sum::<usize>()
            + retained_non_mukade_skills;
        let unfolded_mukade_skills: usize =
            active_mukade.iter().map(|m| m.unfolded_skill_count()).sum();
        let folded = !active_mukade.is_empty()
            && (unfolded_mukade_skills + non_mukade_managed_skills + unmanaged_skills)
                > SKILL_SURFACE_WARNING_THRESHOLD;

        let mut effective_mukade: Vec<fleet::MukadePackageMeta> = updatable_mukade
            .into_iter()
            .map(|mut meta| {
                if folded {
                    meta.entries.clear();
                }
                meta
            })
            .collect();
        for disk_meta in retained_mukade {
            if !effective_mukade.iter().any(|m| m.slug == disk_meta.slug) {
                effective_mukade.push(disk_meta);
            }
        }
        effective_mukade.sort_by(|a, b| a.slug.cmp(&b.slug));
        let exposed_mukade_skills: usize = effective_mukade
            .iter()
            .map(|m| m.exposed_skill_count(false))
            .sum();
        if !active_mukade.is_empty() {
            fleet_folding.insert(
                tid.to_owned(),
                json!({
                    "folded": folded,
                    "unfolded_mukade_skills": unfolded_mukade_skills,
                    "exposed_mukade_skills": exposed_mukade_skills,
                    "unmanaged_skills": unmanaged_skills + non_mukade_managed_skills,
                    "threshold": SKILL_SURFACE_WARNING_THRESHOLD,
                }),
            );
        }

        let system_block = fleet::fleet_system_block(&effective_mukade, false);
        let first_mukade_slug = if retained_carrier_exists {
            None
        } else {
            active_mukade
                .iter()
                .find(|m| updatable_mukade_slugs.contains(&m.slug))
                .map(|m| m.slug.clone())
        };

        for cand in &mut candidates {
            let active_cand = is_active_updatable_candidate(cand);
            let updating_inactive_cand = !active_cand
                && !blocked_plugins.contains(cand.pid)
                && !live_holds.contains_key(cand.pid)
                && selected_plugin.is_none_or(|sel| sel == cand.pid)
                && (!cand.version_is_current || cand.repairing);
            if (active_cand || updating_inactive_cand)
                && let Some(meta) = &cand.mukade_meta
            {
                let is_carrier =
                    active_cand && first_mukade_slug.as_deref() == Some(meta.slug.as_str());
                let desired_policy = if h == "codex" {
                    String::new()
                } else {
                    fleet::non_codex_plugin_policy(&system_block, meta, is_carrier)
                };
                for artifact in &mut cand.artifacts {
                    if artifact["component"].is_null() {
                        let re_derived_stable = artifact["retained"] == true;
                        *artifact = fleet::derive_mukade_artifact(
                            root,
                            h,
                            cand.pid,
                            artifact,
                            meta,
                            &desired_policy,
                            folded,
                            re_derived_stable,
                            user_only_skill,
                        )?;
                        if matches!(h, "pi" | "opencode") {
                            set_profile_destination(root, target, h, cand.pid, artifact)?;
                        }
                        desired_native.push(artifact["native_id"].clone());
                    }
                }
            }
        }

        let mut codex_carrier_op: Option<Value> = None;
        for cand in &candidates {
            for artifact in &cand.artifacts {
                if let Some(artifact_path) = artifact["path"].as_str() {
                    let path = Path::new(artifact_path);
                    let found = artifact_replaces(path);
                    if !found.is_empty() {
                        replaces_by_plugin
                            .entry(cand.pid)
                            .or_insert_with(|| (text(&cand.plugin["name"]), BTreeSet::new()))
                            .1
                            .extend(found);
                    }
                    if let Some(skills) = artifact_skills(h, path)
                        && !skills.is_empty()
                    {
                        skills_by_plugin
                            .entry(cand.pid)
                            .or_insert_with(|| (text(&cand.plugin["name"]), BTreeSet::new()))
                            .1
                            .extend(skills);
                    }
                }
                if blocked_plugins.contains(cand.pid) {
                    continue;
                }
                let native_id = str_field(artifact, "native_id")?;
                let key = native::id_key(h, native_id);
                let owned = installed.iter().find(|i| {
                    i["registry_id"] == cand.pid && i["component"] == artifact["component"]
                });
                let replacement = if h == "antigravity" && owned.is_none() {
                    antigravity_replacement(installed, native_id, &key)
                } else {
                    None
                };
                let previous = owned
                    .or(replacement)
                    .or_else(|| stale_record(installed, native_id));
                let receipt = if replacement.is_some() {
                    &Value::Null
                } else {
                    receipt_for(receipts, tid, cand.pid, artifact["component"].as_str())
                        .unwrap_or(&Value::Null)
                };
                if h == "codex"
                    && codex_carrier_op.is_none()
                    && (cand.mukade_meta.is_some() || cand.plugin["native_project"].is_string())
                    && project_plugins.is_none_or(|ids| ids.contains(cand.pid))
                    && artifact["component"].is_null()
                    && let Some(prev) = owned
                    && active_copy(prev)
                    && !live_holds.contains_key(cand.pid)
                    && selected_plugin.is_none_or(|sel| sel == cand.pid)
                {
                    codex_carrier_op = Some(json!({
                        "target_id": target["id"],
                        "plugin_id": cand.plugin["id"],
                        "name": cand.plugin["name"],
                        "kind": "update",
                        "from_version": prev["version"],
                        "to_version": artifact["version"],
                        "reason": "Files missing",
                        "artifact": artifact,
                        "previous_id": prev["id"],
                        "codex_agents_only": true,
                    }));
                }

                let is_sibling_in_scoped_plan = selected_plugin.is_some_and(|sel| sel != cand.pid);
                if is_sibling_in_scoped_plan {
                    let needs_fleet_reconcile = cand.mukade_meta.is_some()
                        && owned.is_some()
                        && receipt["digest"].is_string()
                        && receipt["digest"] != artifact["digest"];
                    if !needs_fleet_reconcile {
                        continue;
                    }
                }
                if let Some(mut op) = install_operation(
                    target,
                    cand.plugin,
                    inv,
                    artifact,
                    previous,
                    receipt,
                    cand.repairing,
                ) {
                    if replacement.is_some() {
                        op["replaces_existing"] = json!(true);
                        op["reason"] =
                            json!("An installed copy already uses this name on Antigravity CLI");
                    }
                    if is_sibling_in_scoped_plan {
                        op["fleet_reconcile"] = json!(true);
                    }
                    ops.push(op);
                }
            }
        }

        // A plugin that a running session of the harness had in use at the last try waits for that
        // session instead of being tried again (`holds`); the rest of the plan goes on.
        for (pid, reason) in holds::live(&held, tid) {
            if !ops
                .iter()
                .any(|op| op["target_id"] == tid && op["plugin_id"] == pid.as_str())
            {
                continue;
            }
            let name = reg["plugins"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| p["id"] == pid.as_str())
                .map_or_else(|| pid.clone(), |p| text(&p["name"]));
            if selected_plugin.is_none_or(|selected| selected == pid) {
                blockers.push(format!("{} / {name}: {reason}", text(&target["name"])));
            }
            blocked.push(json!({"target_id":tid,"plugin_id":pid,"reason":reason}));
            ops.retain(|op| op["target_id"] != tid || op["plugin_id"] != pid.as_str());
        }

        // Installing one plugin never cleans up the harness.
        if let Some(ids) = project_plugins {
            // Narrow before projecting Codex's future catalog, after checking ownership across the full list.
            ops.retain(|op| {
                op["plugin_id"].as_str().is_some_and(|id| ids.contains(id))
                    && !uninstalls(op)
                    && op["replaces_existing"] != true
            });
        } else if selected_plugin.is_none() {
            ops.extend(collect_removal_operations(
                reg,
                target,
                tid,
                installed,
                &desired_native,
                blockers.len() == blocked_before && broken_markets(inv).next().is_none(),
            ));
        }

        if h == "codex" {
            let planned = orchestration::planned_codex(target, installed, &ops).and_then(
                |(catalog, native_inputs)| {
                    let prompt = orchestration::codex_prompt(
                        reg,
                        target,
                        &catalog,
                        effective_mukade,
                        &mut warnings,
                    )?;
                    let plan =
                        fleet::plan_codex_agents(Path::new(str_field(target, "root")?), &prompt)?;
                    Ok((plan, prompt.is_empty(), native_inputs))
                },
            );
            match planned {
                Ok((codex_plan, remove_block, native_inputs)) => {
                    if codex_plan.needs_change && !ops.iter().any(|op| op["target_id"] == tid) {
                        if let Some(carrier) = codex_carrier_op {
                            ops.push(carrier);
                        } else if selected_plugin.is_none()
                            && project_plugins.is_none()
                            && blockers.len() == blocked_before
                        {
                            ops.push(json!({
                                "target_id": tid,
                                "plugin_id": "",
                                "name": "Codex AGENTS.md",
                                "kind": "update",
                                "from_version": "",
                                "to_version": "",
                                "reason": if remove_block {"Remove Mukade system block from Codex AGENTS.md"} else {"Update Mukade session instructions in Codex AGENTS.md"},
                                "codex_agents_cleanup": true,
                            }));
                        }
                    }
                    codex_agents.insert(
                        tid.to_owned(),
                        json!({
                            "expected_sha256": codex_plan.before_sha256,
                            "native_inputs": native_inputs,
                            "desired_content": codex_plan.desired_content,
                            "needs_change": codex_plan.needs_change,
                        }),
                    );
                }
                Err(err) => {
                    blockers.push(format!("{}: {err:#}", text(&target["name"])));
                    ops.retain(|op| op["target_id"] != tid);
                }
            }
        }

        let removed_native: BTreeSet<&str> = ops
            .iter()
            .filter(|op| op["target_id"] == tid)
            .filter(|op| op["kind"] == "remove")
            .filter_map(|op| op["native_id"].as_str())
            .collect();
        if !active_mukade.is_empty() && !removed_native.is_empty() {
            let removed_keys: BTreeSet<String> = removed_native
                .iter()
                .map(|id| native::id_key(h, id))
                .collect();
            let removed_enabled: Vec<&Value> = installed
                .iter()
                .filter(|old| {
                    active_copy(old)
                        && old["id"]
                            .as_str()
                            .is_some_and(|oid| removed_keys.contains(&native::id_key(h, oid)))
                })
                .collect();
            let removed_has_system_block = h != "codex"
                && removed_enabled
                    .iter()
                    .filter_map(|old| old["path"].as_str().filter(|s| !s.is_empty()))
                    .any(|dir| fleet::installed_has_system_block(Path::new(dir)));
            let removed_skills: usize = removed_enabled
                .iter()
                .filter_map(|old| old["path"].as_str().filter(|s| !s.is_empty()))
                .map(|dir| artifact_skills(h, Path::new(dir)).map_or(0, |s| s.len()))
                .sum();
            let skipping_removals_breaks_budget = !folded
                && (unfolded_mukade_skills
                    + non_mukade_managed_skills
                    + unmanaged_skills
                    + removed_skills)
                    > SKILL_SURFACE_WARNING_THRESHOLD;
            if removed_has_system_block || skipping_removals_breaks_budget {
                fleet_requires_removals.push(json!(tid));
            }
        }
        record_duplicates(
            reg,
            target,
            h,
            selected_plugin,
            installed,
            &ops,
            &removed_native,
            &mut warnings,
            &mut overlaps,
        );
        record_target_overlaps(
            target,
            tid,
            h,
            selected_plugin,
            &replaces_by_plugin,
            &blocked_plugins,
            installed,
            &desired_native,
            &removed_native,
            &mut warnings,
            &mut overlaps,
        );
        record_target_surface(
            target,
            tid,
            h,
            selected_plugin,
            &skills_by_plugin,
            &blocked_plugins,
            installed,
            &desired_native,
            &removed_native,
            &mut surface_lines,
            &mut surface_warnings,
        );
    }
    ensure!(
        bindings == instructions::bindings(root, reg)?,
        "Custom instructions changed while planning"
    );
    warnings.extend(surface_messages(&surface_lines));
    ops.sort_by_key(uninstalls);
    let inventory_hashes: BTreeMap<_, _> = invs
        .as_array()
        .context("inventories")?
        .iter()
        .map(|inv| Ok((str_field(inv, "target_id")?, hash(inv))))
        .collect::<Result<_>>()?;
    Ok(json!({
        "id": uuid::Uuid::new_v4().to_string(),
        "revision": reg["revision"],
        "operations": ops,
        "blockers": blockers,
        "blocked": blocked,
        "warnings": warnings,
        "overlaps": overlaps,
        "surface_warnings": surface_warnings,
        "fleet_folding": fleet_folding,
        "fleet_requires_removals": fleet_requires_removals,
        "codex_agents": codex_agents,
        "profiles": targets_for_review, "custom_instructions_hash":hash(&bindings),
        "inventory_scope": only_target,
        "inventory_hash": hash(&invs),
        "inventory_hashes": inventory_hashes,
        "created": event("plan", "ready", "")["time"],
    }))
}
/// One native package is one operation, including the optional Hermes MCP package.
fn install_operation(
    target: &Value,
    plugin: &Value,
    inv: &Value,
    artifact: &Value,
    previous: Option<&Value>,
    receipt: &Value,
    reinstall: bool,
) -> Option<Value> {
    let h = target["harness"].as_str().unwrap_or("");
    // An entry that reports no `present` has its files, as a harness that cannot tell does.
    let files_missing = previous.is_some_and(|old| old["present"] == false);
    // The copy comes from a marketplace the harness cannot load (`broken` of the inventory):
    // installing it again from Mukade's own source writes Mukade's marketplace anew.
    let market_broken = previous.is_some_and(|old| {
        let market = old["id"]
            .as_str()
            .and_then(|id| id.split_once('@'))
            .map(|(_, market)| market);
        market.is_some_and(|market| broken_markets(inv).any(|b| b["name"] == market))
    });
    let mut reason = if h == "pi" && previous.is_none() && !receipt.is_null() {
        "Restore missing Pi registration"
    } else if previous.is_none() {
        "Missing desired distribution"
    } else {
        "Reconcile desired artifact"
    };
    // Only a copy Mukade installed is switched on again: a person who adopted a copy and
    // disabled it chose that.
    let kind = if previous.is_none() {
        Some("install")
    } else if reinstall {
        Some("reinstall")
    } else if receipt["adopted"] == true
        && !matches!(h, "antigravity" | "deepseek")
        && previous.is_some_and(|p| p["enabled"] == false)
    {
        // These harnesses switch a plugin on when they update it.
        None
    } else if receipt["unverified"] == true
        || receipt["digest"] != artifact["digest"]
        || previous.is_some_and(|p| p["version"] != artifact["version"])
    {
        Some("update")
    } else if artifact["destination"].is_string()
        && receipt["adopted"] != true
        && previous.is_some_and(|p| p["id"] != artifact["native_id"])
    {
        // Migrate old Pi/OpenCode entries that still run the shared cache.
        reason = "Move the installed copy to this profile";
        Some("update")
    } else if files_missing {
        reason = "Files missing";
        Some("update")
    } else if previous.is_some_and(|p| !installed_files_match(p, artifact)) {
        reason = "Installed files differ from the selected build";
        Some("update")
    } else if previous.is_some_and(|p| p["enabled"] == false)
        && (h == "claude-code" || artifact["component"] == native::HERMES_MCP)
        && !receipt.is_null()
        && receipt["adopted"] != true
    {
        if h == "hermes" {
            reason = "Installed but switched off";
            Some("update")
        } else {
            Some("activate")
        }
    } else if market_broken {
        reason = "Its marketplace cannot be loaded";
        Some("reinstall")
    } else {
        None
    };
    kind.map(|kind| {
        let name = if artifact["component"].is_string() { &artifact["name"] } else { &plugin["name"] };
        let mut op = json!({"target_id":target["id"],"plugin_id":plugin["id"],"name":name,"kind":kind,
               "from_version":previous.map(|i|i["version"].clone()).unwrap_or(json!("")),"to_version":artifact["version"],
               "reason":reason,"artifact":artifact,"previous_id":previous.map(|i|i["id"].clone())});
        if h == "pi" {
            op["pi_filters"] = previous.map(|p| p["pi_filters"].clone()).unwrap_or_else(||json!({}));
            if let Some(source)=artifact.get("pi_source") {
                op["pi_source"]=source.clone();
                op["pi_source"]["digest"]=artifact["digest"].clone();
            }
            if previous.is_none() && !receipt.is_null() && *recorded_pi_filters(receipt) != json!({}) {
                op["replaces_existing"] = json!(true);
                op["pi_review"] = json!({"filters":recorded_pi_filters(receipt)});
                op["reason"] = json!("Review Pi resources before restoring the missing registration");
            }
        }
        // agy keeps a plugin that is turned off turned off after an install (agy 1.5.19): that is the person's choice,
        // so the check after the install does not ask for it to be on.
        if matches!(h, "antigravity" | "deepseek") && previous.is_some_and(|old| old["enabled"] == false) {
            op["keeps_off"] = json!(true);
        }
        op
    })
}
/// The marketplaces of an inventory that its harness cannot load (`broken`, from `native::inventory`).
fn broken_markets(inventory: &Value) -> impl Iterator<Item = &Value> {
    inventory["broken"].as_array().into_iter().flatten()
}
/// The inventory read right after an operation must be complete, or nothing can be verified.
fn observed_complete(observed: &Value) -> Result<()> {
    ensure!(
        observed["complete"] == true,
        "Replacement verification failed: {}",
        text(&observed["error"])
    );
    Ok(())
}
/// The inventory read right after an install, an update or an activation must hold the plugin at
/// the version the operation set out to leave, switched on.
fn installed_as_planned(observed: &Value, op: &Value) -> Result<()> {
    observed_complete(observed)?;
    let entry = observed["plugins"]
        .as_array()
        .context("plugins")?
        .iter()
        .find(|p| {
            p["registry_id"] == op["plugin_id"]
                && p["component"] == op["artifact"]["component"]
                && p["version"] == op["to_version"]
                && (p["enabled"] != false || op["keeps_off"] == true)
        })
        .context("Replacement version or activation did not match")?;
    ensure!(
        op["kind"] == "activate" || installed_files_match(entry, &op["artifact"]),
        "Installed plugin files could not be verified against the prepared artifact"
    );
    ensure!(
        op.get("pi_filters")
            .is_none_or(|filters| *filters == entry["pi_filters"]),
        "Pi resource filters changed during installation"
    );
    Ok(())
}
/// What `apply` answers: the snapshot, the verified count, and any changes left out.
fn applied_snapshot(
    root: &Path,
    reg: &Value,
    receipts: &mut Value,
    left_out: Option<&[Value]>,
    skipped_removals: usize,
    skipped_replacements: usize,
    applied: usize,
) -> Result<Value> {
    let mut result = snapshot(root, reg, receipts, false)?;
    if let Some(left_out) = left_out {
        result["left_out"] = json!(left_out);
    }
    result["skipped_removals"] = json!(skipped_removals);
    result["skipped_replacements"] = json!(skipped_replacements);
    result["applied"] = json!(applied);
    Ok(result)
}
/// Which automatic-sync toggle governs a planned operation, or whether it needs review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoCategory {
    /// Installing a newly selected plugin, updating to a newer version/build, or reinstalling.
    InstallUpdate,
    /// Re-enabling a switched-off plugin, restoring missing files, or repairing a broken marketplace.
    Restore,
    /// Retiring a component of a listed plugin requires review.
    Remove,
    /// Replacing an unowned copy requires explicit confirmation.
    Replacement,
}

/// Classifies a planned operation for granular automatic-sync filtering.
pub fn auto_category(op: &Value) -> AutoCategory {
    if op["replaces_existing"] == true {
        AutoCategory::Replacement
    } else if uninstalls(op) {
        AutoCategory::Remove
    } else if op["kind"] == "activate"
        || (op["kind"] == "install" && op["reason"] == "Restore missing Pi registration")
        || (op["kind"] == "update"
            && matches!(
                op["reason"].as_str(),
                Some("Files missing" | "Installed but switched off")
            ))
        || (op["kind"] == "reinstall" && op["reason"] == "Its marketplace cannot be loaded")
    {
        AutoCategory::Restore
    } else {
        AutoCategory::InstallUpdate
    }
}

fn uninstalls(op: &Value) -> bool {
    op["kind"] == "remove"
}

fn lock_target(target: &Value) -> Result<WriterLock> {
    let lock_path = Path::new(str_field(target, "root")?).join(".mukade-plugin-writer.lock");
    ensure!(!lock_path.is_symlink(), "Linked target lock is not allowed");
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock_path)
        .with_context(|| format!("Cannot lock target {}", target["name"]))?;
    lock.try_lock_exclusive()
        .context("Another Mukade instance is updating this target")?;
    Ok(WriterLock(lock))
}

fn rollback_path(root: &Path, target: &Value) -> Result<std::path::PathBuf> {
    let target_id = str_field(target, "id")?;
    id(target_id)?;
    Ok(root
        .join("recovery")
        .join(format!("rollback-{target_id}.json")))
}

fn target_identity(target: &Value) -> String {
    hash(&json!([
        target["id"],
        target["harness"],
        target["root"],
        target["executable"]
    ]))
}

/// The files of the copy `op` replaces, kept as a build of Mukade's cache. None when the harness
/// records that copy without its files: there is nothing to put back.
fn keep_installed(root: &Path, observed: &Value, op: &Value) -> Result<Option<Value>> {
    let Some(entry) = observed
        .as_array()
        .into_iter()
        .flatten()
        .filter(|inventory| inventory["target_id"] == op["target_id"])
        .filter_map(|inventory| inventory["plugins"].as_array())
        .flatten()
        .find(|entry| entry["id"] == op["previous_id"] && entry["present"] != false)
    else {
        return Ok(None);
    };
    let source = Path::new(str_field(entry, "path")?);
    let digest = tree_hash(source)?;
    let copy = verified_slot(&root.join("artifacts").join(&digest), &digest)?;
    publish_copy(source, &copy, &digest, &[])?;
    Ok(Some(
        json!({"plugin_id":op["plugin_id"],"native_id":entry["id"],"name":op["artifact"]["name"],
        "version":entry["version"],"digest":digest,"path":copy}),
    ))
}

/// Claude uninstalls a same-ID copy before replacing it. Keep the verified old copy in
/// a separate durable record before that step so a crash cannot lose the rollback.
fn set_replacement_rollback(
    root: &Path,
    target: &Value,
    receipts: &Value,
    op: &Value,
    observed: &Value,
) -> Result<bool> {
    if target["harness"] != "claude-code"
        || !matches!(op["kind"].as_str(), Some("update" | "reinstall"))
        || op["previous_id"] != op["artifact"]["native_id"]
        || !op["previous_id"].is_string()
    {
        return Ok(false);
    }
    let target_id = str_field(target, "id")?;
    let plugin_id = str_field(op, "plugin_id")?;
    let receipt = receipt_for(receipts, target_id, plugin_id, None);
    // A failed first install has no previous verified copy to protect. Reattempting the
    // same Mukade-owned identity must still work when its next command is healthy.
    if receipt.is_some_and(|receipt| receipt["unverified"] == true) {
        return Ok(false);
    }
    let kept = match receipt.filter(|receipt| receipt["adopted"] != true) {
        Some(receipt) => receipt.clone(),
        // Mukade has no build of a copy it did not install: keep the files that are there now.
        None => match keep_installed(root, observed, op)
            .context("Cannot protect the existing Claude plugin")?
        {
            Some(kept) => kept,
            None => return Ok(false),
        },
    };
    retained_artifact(root, &kept, "claude-code")
        .context("Cannot protect the existing Claude plugin")?;
    write(
        &rollback_path(root, target)?,
        &json!({
            "target_hash": target_identity(target), "receipt": receipt, "kept": kept, "next_digest": op["artifact"]["digest"]
        }),
    )?;
    Ok(true)
}

fn recover_replacement(root: &Path, target: &Value, receipts: &Value) -> Result<()> {
    let path = rollback_path(root, target)?;
    let saved = read(&path)?;
    ensure!(
        saved["target_hash"] == target_identity(target),
        "The target changed since the interrupted update"
    );
    let old = &saved["receipt"];
    // A record of 0.1.9 has no `kept`: it was written only for Mukade's own builds, which the receipt names.
    let kept = saved.get("kept").unwrap_or(old);
    let plugin_id = str_field(kept, "plugin_id")?;
    let target_id = str_field(target, "id")?;
    let native_id = str_field(kept, "native_id")?;
    let observed = native::inventory(target, receipts);
    observed_complete(&observed)?;
    let installed = observed["plugins"]
        .as_array()
        .context("plugins")?
        .iter()
        .find(|plugin| plugin["id"] == native_id && plugin["present"] != false);
    // The receipt is written only after verification. A crash between that write and deleting
    // the rollback file must not undo the committed version.
    let current = receipt_for(receipts, target_id, plugin_id, None);
    let committed = installed.is_some_and(|entry| {
        current.is_some_and(|receipt| {
            receipt["digest"] == saved["next_digest"]
                && entry["version"] == receipt["version"]
                && installed_files_match(entry, receipt)
        })
    });
    if committed {
        cache_inventories(root, [(target, &observed)])?;
        fs::remove_file(path)?;
        return Ok(());
    }
    let artifact = retained_artifact(root, kept, "claude-code")?;
    let copy = Path::new(str_field(&artifact, "path")?);
    let identity = (
        str_field(&artifact, "name")?,
        str_field(&artifact, "version")?,
    );
    if installed.is_some_and(|entry| {
        entry["version"] == kept["version"] && installed_files_match(entry, kept)
    }) {
        // The old copy was not touched, but Claude Code runs the plugin from the marketplace, which may
        // already offer the new one.
        native::publish_market(target, plugin_id, copy, identity)?;
        cache_inventories(root, [(target, &observed)])?;
        fs::remove_file(path)?;
        return Ok(());
    }
    ensure!(
        current == Some(old),
        "Installed plugin ownership changed since the interrupted update"
    );
    let changed = native::install(
        target,
        plugin_id,
        copy,
        identity,
        installed.map(|_| native_id),
        "reinstall",
        None,
    )?;
    ensure!(
        changed == native_id,
        "Restored Claude plugin identity changed"
    );
    let observed = native::inventory(target, receipts);
    installed_as_planned(
        &observed,
        &json!({
            "kind":"reinstall", "plugin_id":plugin_id, "to_version":kept["version"], "artifact":artifact
        }),
    )?;
    cache_inventories(root, [(target, &observed)])?;
    fs::remove_file(path)?;
    Ok(())
}

fn recover_sync(root: &Path, reg: &Value, receipts: &mut Value) -> Result<Value> {
    let mut recovered = vec![];
    let mut errors = vec![];
    for target in reg["targets"].as_array().context("targets")? {
        if !rollback_path(root, target)?.try_exists()? {
            continue;
        }
        let result =
            lock_target(target).and_then(|_lock| recover_replacement(root, target, receipts));
        match result {
            Ok(()) => recovered.push(text(&target["name"])),
            Err(error) => errors.push(format!("{}: {error:#}", text(&target["name"]))),
        }
    }
    let path = root.join("journal.json");
    if path.exists() {
        let mut journal = read(&path)?;
        if journal["status"] == "running" {
            // Incomplete commands are never replayed. A fresh inventory supplies the next plan.
            if let Some(in_flight) = journal.get("in_flight") {
                match reconcile_interrupted_install(root, reg, receipts, in_flight) {
                    Ok(Some(target)) => recovered.push(target),
                    Ok(None) => {}
                    Err(error) => errors.push(format!("{error:#}")),
                }
            }
            sync_status::invalidate_plan(root, true)?;
            forget_inventories(
                root,
                reg["targets"]
                    .as_array()
                    .context("targets")?
                    .iter()
                    .filter_map(|target| target["id"].as_str()),
            )?;
            journal["status"] = json!("interrupted");
            write(&path, &journal)?;
            log(
                root,
                "sync",
                "interrupted",
                "Mukade stopped during sync. Check the current harness state before retrying.",
            )?;
        }
    }
    if !recovered.is_empty() || !errors.is_empty() {
        sync_status::invalidate_plan(root, true)?;
        let message = if errors.is_empty() {
            format!(
                "Verified the previous plugin installation on {}",
                recovered.join(", ")
            )
        } else {
            format!("Plugin recovery still needed on {}", errors.join(". "))
        };
        log(
            root,
            "sync recovery",
            if errors.is_empty() {
                "complete"
            } else {
                "failed"
            },
            &message,
        )?;
    }
    Ok(json!({"recovered":recovered,"errors":errors}))
}

fn reconcile_interrupted_install(
    root: &Path,
    reg: &Value,
    receipts: &mut Value,
    in_flight: &Value,
) -> Result<Option<String>> {
    let op = &in_flight["operation"];
    if !op["artifact"].is_object()
        || !matches!(
            op["kind"].as_str(),
            Some("install" | "update" | "reinstall")
        )
        || in_flight["registry_revision"] != reg["revision"]
    {
        return Ok(None);
    }
    let target_id = str_field(op, "target_id")?;
    let target = reg["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .find(|target| target["id"] == target_id)
        .context("Interrupted target was removed")?;
    if in_flight["target_hash"] != target_identity(target)
        || rollback_path(root, target)?.try_exists()?
    {
        return Ok(None);
    }
    let artifact = &op["artifact"];
    let native_id = str_field(artifact, "native_id")?;
    let _lock = lock_target(target)?;
    let observed = native::inventory(target, receipts);
    observed_complete(&observed)?;
    let entries = observed["plugins"].as_array().context("plugins")?;
    // If a rename was interrupted before the old copy went away, let a normal plan see
    // both copies. Do not mark the replacement as complete and orphan the old receipt.
    if op["previous_id"].as_str().is_some_and(|previous| {
        previous != native_id && entries.iter().any(|entry| entry["id"] == previous)
    }) || !entries.iter().any(|entry| {
        entry["id"] == native_id
            && entry["version"] == op["to_version"]
            && (entry["enabled"] != false || op["keeps_off"] == true)
            && installed_files_match(entry, artifact)
    }) {
        return Ok(None);
    }
    let name = match artifact["name"].as_str() {
        Some(name) => name.to_owned(),
        None => {
            native::identity(
                str_field(target, "harness")?,
                Path::new(str_field(artifact, "path")?),
            )?
            .0
        }
    };
    let mut next = receipts.clone();
    put_install_receipt(&mut next, target, op, native_id, &name)?;
    write(&root.join("receipts.json"), &next)?;
    *receipts = next;
    Ok(Some(text(&target["name"])))
}

fn verify_operation_inputs(op: &Value) -> Result<()> {
    if op["codex_agents_cleanup"] == true || uninstalls(op) {
        return Ok(());
    }
    let a = &op["artifact"];
    let path = Path::new(str_field(a, "path")?);
    let base_digest = a["source_digest"]
        .as_str()
        .unwrap_or(str_field(a, "digest")?);
    ensure!(
        tree_hash_except(Path::new(str_field(a, "source")?), &excluded_paths(a)?)? == base_digest
            && tree_hash(path)? == a["digest"],
        "Artifact changed since plan; prepare again"
    );
    // A retained pin may have been cached before dependency checks were introduced.
    if a["pi_source"].is_object() {
        sources::pi::validate(path)?;
    }
    Ok(())
}

fn execute_operation(root: &Path, target: &Value, receipts: &mut Value, op: &Value) -> Result<()> {
    if op["codex_agents_cleanup"] == true || op["codex_agents_only"] == true {
        return Ok(());
    }
    native::target_program(target)?;
    let mut next = receipts.clone();
    let mut install = None;
    match str_field(op, "kind")? {
        "remove" => {
            native::remove(target, str_field(op, "native_id")?)?;
            next.as_object_mut()
                .context("receipts")?
                .retain(|_, receipt| {
                    receipt["target_id"] != op["target_id"]
                        || receipt["native_id"] != op["native_id"]
                });
        }
        "activate" => native::activate(target, str_field(op, "previous_id")?)?,
        kind @ ("install" | "update" | "reinstall") => {
            let artifact = &op["artifact"];
            let path = Path::new(str_field(artifact, "path")?);
            let name = match artifact["name"].as_str() {
                Some(name) => name.to_owned(),
                None => native::identity(str_field(target, "harness")?, path)?.0,
            };
            let target_id = str_field(op, "target_id")?;
            let plugin_id = str_field(op, "plugin_id")?;
            let install_path = if let Some(destination) = artifact["destination"].as_str() {
                let destination = Path::new(destination);
                let digest = str_field(artifact, "digest")?;
                let parent = root
                    .join("installed")
                    .join(profile_identity(target))
                    .join(digest);
                ensure!(
                    destination == verified_slot(&parent, digest)?,
                    "Installation changed. Check again."
                );
                publish_copy(path, destination, digest, &[])?;
                destination
            } else {
                path
            };
            let native_id = native::install(
                target,
                plugin_id,
                install_path,
                (&name, str_field(artifact, "version")?),
                op["previous_id"].as_str(),
                kind,
                op.get("pi_review").map(|_| &op["pi_filters"]),
            )?;
            let component = artifact["component"].as_str();
            let key = put_install_receipt(&mut next, target, op, &native_id, &name)?;
            if receipt_for(receipts, target_id, plugin_id, component).is_none() {
                install = Some(key);
            }
        }
        kind => bail!("Unknown planned operation: {kind}"),
    }
    let observed = native::inventory(target, &next);
    let verification = match op["kind"].as_str() {
        Some("remove") => observed_complete(&observed).and_then(|()| {
            ensure!(
                !observed["plugins"]
                    .as_array()
                    .context("plugins")?
                    .iter()
                    .any(|entry| entry["id"] == op["native_id"]),
                "Uninstall did not remove {}",
                op["name"]
            );
            Ok(())
        }),
        _ => installed_as_planned(&observed, op),
    };
    if let Err(error) = verification {
        if let Some(key) = install {
            // Keep ownership discoverable after a first install, but keep the work pending
            // until the host proves the bytes and state actually installed.
            next[&key]["unverified"] = json!(true);
            write(&root.join("receipts.json"), &next)?;
            *receipts = next;
        }
        return Err(error);
    }
    write(&root.join("receipts.json"), &next)?;
    *receipts = next;
    cache_inventories(root, [(target, &observed)])
}

fn put_install_receipt(
    receipts: &mut Value,
    target: &Value,
    op: &Value,
    native_id: &str,
    name: &str,
) -> Result<String> {
    let target_id = str_field(op, "target_id")?;
    let plugin_id = str_field(op, "plugin_id")?;
    let artifact = &op["artifact"];
    let component = artifact["component"].as_str();
    let key = receipt_key(target_id, plugin_id, component);
    receipts
        .as_object_mut()
        .context("receipts")?
        .retain(|_, receipt| {
            receipt["target_id"] != target_id
                || receipt["plugin_id"] != plugin_id
                || receipt["component"].as_str() != component
        });
    let mut record = json!({"profile":profile_identity(target),"target_id":target_id,"plugin_id":plugin_id,"native_id":native_id,
        "name":name,"version":op["to_version"],"digest":artifact["digest"],"path":artifact["path"],"custom_instructions_digest":artifact["custom_instructions_digest"]});
    record_pi_filters(&mut record, op);
    if let Some(source) = op.get("pi_source") {
        record["pi_source"] = source.clone();
    }
    if artifact["source_digest"].is_string() {
        record["source_digest"] = artifact["source_digest"].clone();
    }
    if artifact["source_path"].is_string() {
        record["source_path"] = artifact["source_path"].clone();
    }
    if let Some(part) = component {
        record["component"] = json!(part);
    }
    receipts[&key] = record;
    Ok(key)
}

fn reconcile_codex_agents_from_installed(
    reg: &Value,
    target: &Value,
    receipts: &Value,
) -> Result<()> {
    let tid = str_field(target, "id")?;
    let codex_root = Path::new(str_field(target, "root")?);
    let observed = native::inventory(target, receipts);
    observed_complete(&observed)?;
    let installed = observed["plugins"].as_array().context("plugins")?;

    let mut active_mukade: Vec<fleet::MukadePackageMeta> = Vec::new();
    for entry in installed.iter().filter(|old| active_copy(old)) {
        let installed_dir = entry["path"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(Path::new);
        let managed_pid = entry["registry_id"].as_str().filter(|pid| {
            reg["plugins"].as_array().into_iter().flatten().any(|p| {
                p["id"].as_str() == Some(*pid)
                    && p["targets"]
                        .as_array()
                        .is_some_and(|ids| ids.contains(&json!(tid)))
            })
        });
        if let Some(pid) = managed_pid {
            let base_dir = receipt_for(receipts, tid, pid, None)
                .and_then(|r| r["source_path"].as_str().or_else(|| r["path"].as_str()))
                .map(Path::new)
                .or(installed_dir);
            if let Some(bdir) = base_dir {
                let idir = installed_dir.unwrap_or(bdir);
                if let Some(disk_meta) = fleet::installed_meta_reflecting_disk(bdir, idir)?
                    && !active_mukade.iter().any(|m| m.slug == disk_meta.slug)
                {
                    active_mukade.push(disk_meta);
                }
            }
            continue;
        }
        if let Some(idir) = installed_dir
            && !fleet::has_codex_session_context_hook(idir)
            && let Some(disk_meta) = fleet::installed_meta_reflecting_disk(idir, idir)?
            && !active_mukade.iter().any(|m| m.slug == disk_meta.slug)
        {
            active_mukade.push(disk_meta);
        }
    }
    active_mukade.sort_by(|a, b| a.slug.cmp(&b.slug));
    let catalog = if target.get("orchestration").is_some() {
        orchestration::Catalog::installed("codex", installed)
    } else {
        orchestration::Catalog::default()
    };
    let prompt =
        orchestration::codex_prompt(reg, target, &catalog, active_mukade, &mut Vec::new())?;
    let codex_plan = fleet::plan_codex_agents(codex_root, &prompt)?;
    if codex_plan.needs_change {
        fleet::write_codex_agents_atomic(codex_root, codex_plan.desired_content.as_deref())?;
    }
    Ok(())
}

fn apply_failure_summary(in_use: &BTreeSet<String>) -> String {
    let details = "See Activity for details.";
    let Some(first) = in_use.first() else {
        return details.to_owned();
    };
    let harnesses = match in_use.len() {
        1 => first.to_owned(),
        2 => format!("{first} and {}", in_use.last().unwrap()),
        n => format!("{first} and {} more harnesses", n - 1),
    };
    format!(
        "Plugin files are in use on {harnesses}. Close the apps using them, then review and retry. {details}"
    )
}

fn confirm_pi_restores(
    ops: &mut [Value],
    reg: &Value,
    receipts: &Value,
    payload: &Value,
    skip: bool,
) -> Result<()> {
    for op in ops {
        if op["previous_id"].is_string()
            || op["kind"] != "install"
            || (skip && op["replaces_existing"] == true)
        {
            continue;
        }
        let tid = str_field(op, "target_id")?;
        if enabled_target(reg, tid)?["harness"] != "pi" {
            continue;
        }
        let Some(receipt) = receipt_for(receipts, tid, str_field(op, "plugin_id")?, None) else {
            ensure!(
                op.get("pi_review").is_none(),
                "Pi receipt changed. Check again."
            );
            continue;
        };
        let recorded = recorded_pi_filters(receipt);
        if *recorded == json!({}) && op.get("pi_review").is_none() {
            op["pi_restore_needs_update"] = json!(
                receipt["unverified"] == true
                    || !receipt["digest"].is_string()
                    || receipt["digest"] != op["artifact"]["digest"]
            );
            continue;
        }
        ensure!(
            op["pi_review"].is_object() && *recorded == op["pi_review"]["filters"],
            "Pi registration changed. Review the resource filters again."
        );
        let mut choices = payload["pi_restores"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|choice| {
                choice["target_id"] == op["target_id"] && choice["plugin_id"] == op["plugin_id"]
            });
        let filters = &choices
            .next()
            .context("Review the resources to restore in Pi")?["filters"];
        ensure!(
            choices.next().is_none()
                && filters.is_object()
                && native::pi_filters(filters)? == *filters
                && (recorded.is_null() || filters == recorded),
            "Invalid or changed Pi resource filters. Check again."
        );
        op["pi_filters"] = filters.clone();
    }
    Ok(())
}

fn apply(root: &Path, reg: &Value, receipts: &mut Value, payload: &Value) -> Result<Value> {
    let _strict = strict_hashes();
    let pid = str_field(payload, "plan_id")?;
    id(pid)?;
    // With `allow_blocked` the operations that are ready run and the blockers are reported
    // as left out; `plan` gives a harness with a blocker no removal.
    let allow_blocked = match &payload["allow_blocked"] {
        Value::Null => false,
        v => v.as_bool().context("allow_blocked must be a boolean")?,
    };
    // With `skip_removals` the removals of the plan are left alone and counted in the answer.
    let skip_removals = match &payload["skip_removals"] {
        Value::Null => false,
        v => v.as_bool().context("skip_removals must be a boolean")?,
    };
    let skip_replacements = match &payload["skip_replacements"] {
        Value::Null => false,
        v => v.as_bool().context("skip_replacements must be a boolean")?,
    };
    let skip_install_update = match &payload["skip_install_update"] {
        Value::Null => false,
        v => v
            .as_bool()
            .context("skip_install_update must be a boolean")?,
    };
    let skip_restore = match &payload["skip_restore"] {
        Value::Null => false,
        v => v.as_bool().context("skip_restore must be a boolean")?,
    };
    let path = root.join("plans").join(format!("{pid}.json"));
    let plan =
        read(&path).context("The saved plan is unavailable. Check again before applying.")?;
    ensure!(
        plan["revision"] == reg["revision"],
        "Registry revision changed; calculate a new plan"
    );
    if let Some(expected) = plan.get("custom_instructions_hash") {
        ensure!(
            expected == &hash(&instructions::bindings(root, reg)?),
            "Custom instructions changed; calculate a new plan"
        );
    }
    let left_out = plan["blockers"].as_array().context("blockers")?;
    ensure!(
        allow_blocked || left_out.is_empty(),
        "Plan has blockers; resolve them before applying"
    );
    let mut operations = plan["operations"].clone();
    confirm_pi_restores(
        operations.as_array_mut().context("operations")?,
        reg,
        receipts,
        payload,
        skip_replacements,
    )?;
    let ops = operations.as_array().context("operations")?;
    for op in ops {
        if op["codex_agents_cleanup"] == true
            && !plan["plugin_id"].is_string()
            && plan["codex_agents"]
                .get(str_field(op, "target_id")?)
                .is_some_and(|v| v["needs_change"] == true)
        {
            continue;
        }
        if uninstalls(op)
            && !plan["plugin_id"].is_string()
            && matches!(
                reg["settings"]["removal_policy"].as_str(),
                Some("remove" | "immediate")
            )
            && reg["targets"]
                .as_array()
                .context("targets")?
                .iter()
                .any(|target| {
                    target["id"] == op["target_id"]
                        && target["exclusive"] == true
                        && target["enabled"] == true
                })
        {
            continue;
        }
        ensure!(
            reg["plugins"]
                .as_array()
                .context("plugins")?
                .iter()
                .any(|plugin| plugin["id"] == op["plugin_id"]
                    && plugin["targets"]
                        .as_array()
                        .is_some_and(|targets| targets.contains(&op["target_id"]))),
            "Operation outside the selected plugin list"
        );
    }
    let replacements = ops
        .iter()
        .filter(|op| auto_category(op) == AutoCategory::Replacement)
        .count();
    ensure!(
        skip_replacements
            || replacements == 0
            || payload["confirm_replacements"].as_u64() == Some(replacements as u64),
        "Review and confirm {replacements} installation replacements or Pi restorations"
    );
    // A plan that uninstalls runs only when the request names how many plugins it uninstalls:
    // a caller that has not read the plan, or does not know the field, removes nothing.
    // `confirm_removals` counts the operations; the refusal says how many plugins they take away.
    let removals = ops.iter().filter(|o| uninstalls(o)).count();
    let plugins = removals;
    let noun = if plugins == 1 { "plugin" } else { "plugins" };
    ensure!(
        skip_removals
            || removals == 0
            || payload["confirm_removals"].as_u64() == Some(removals as u64),
        "This plan uninstalls {plugins} {noun}; review it and confirm the removals"
    );
    let skipped = if skip_removals { removals } else { 0 };
    let skipped_replacements = if skip_replacements { replacements } else { 0 };
    let executed: Vec<&Value> = ops
        .iter()
        .filter(|o| match auto_category(o) {
            AutoCategory::InstallUpdate => !skip_install_update,
            AutoCategory::Restore => {
                !skip_restore && (!skip_install_update || o["pi_restore_needs_update"] != true)
            }
            AutoCategory::Remove => !skip_removals,
            AutoCategory::Replacement => !skip_replacements,
        })
        .collect();
    if executed.is_empty() {
        return applied_snapshot(
            root,
            reg,
            receipts,
            allow_blocked.then_some(left_out.as_slice()),
            skipped,
            skipped_replacements,
            0,
        );
    }
    let changed: Vec<&Value> = reg["targets"]
        .as_array()
        .context("targets")?
        .iter()
        .filter(|target| executed.iter().any(|op| op["target_id"] == target["id"]))
        .collect();
    let mut locks = BTreeMap::new();
    let mut blocked_targets = BTreeMap::new();
    for target in &changed {
        let target_id = str_field(target, "id")?;
        match lock_target(target) {
            Ok(lock) => {
                locks.insert(target_id, lock);
            }
            Err(error) => {
                blocked_targets.insert(target_id, format!("{error:#}"));
            }
        }
    }

    let invs = if plan["inventory_hashes"].is_object() {
        let locked: Vec<_> = changed
            .iter()
            .copied()
            .filter(|target| {
                target["id"]
                    .as_str()
                    .is_some_and(|id| locks.contains_key(id))
            })
            .collect();
        scan_inventories(root, &locked, receipts)?
    } else if let Some(scope) = plan.get("inventory_scope") {
        let targets = planned_targets(reg, scope.as_str())?;
        scan_inventories(root, &targets, receipts)?
    } else {
        inventories(root, reg, receipts, true)?
    };
    remember_pi_filters(root, receipts, &invs)?;
    let has_per_target_hashes = plan["inventory_hashes"].is_object();
    if !has_per_target_hashes {
        for target in &changed {
            let target_id = str_field(target, "id")?;
            if let Some(inventory) = invs
                .as_array()
                .context("inventory")?
                .iter()
                .find(|inventory| inventory["target_id"] == target_id)
                && inventory["complete"] != true
            {
                let reason = inventory["error"]
                    .as_str()
                    .filter(|message| !message.is_empty())
                    .unwrap_or("Target inventory could not be read");
                sync_status::invalidate_plan(root, true)?;
                let message = format!("{}: {reason}", text(&target["name"]));
                log(root, "sync", "failed", &message)?;
                bail!("{message}");
            }
        }
        ensure!(
            hash(&invs) == str_field(&plan, "inventory_hash")?,
            "Installed inventory changed; calculate a new plan"
        );
    }
    let mut scan_failed = false;
    for target in &changed {
        let target_id = str_field(target, "id")?;
        if blocked_targets.contains_key(target_id) {
            continue;
        }
        let operations: Vec<_> = executed
            .iter()
            .copied()
            .filter(|op| op["target_id"] == target_id)
            .collect();
        let checked = (|| -> Result<()> {
            let Some(inventory) = invs
                .as_array()
                .context("inventory")?
                .iter()
                .find(|inventory| inventory["target_id"] == target_id)
            else {
                bail!("Target inventory missing; calculate a new plan")
            };
            if inventory["complete"] != true {
                scan_failed = true;
                bail!(
                    "{}",
                    inventory["error"]
                        .as_str()
                        .filter(|message| !message.is_empty())
                        .unwrap_or("Target inventory could not be read")
                );
            }
            if has_per_target_hashes {
                let expected = plan["inventory_hashes"][target_id]
                    .as_str()
                    .context("Target inventory hash missing; calculate a new plan")?;
                ensure!(
                    hash(inventory) == expected,
                    "Installed inventory changed; calculate a new plan"
                );
            }
            ensure!(
                !rollback_path(root, target)?.try_exists()?,
                "An interrupted update on this target still needs recovery"
            );
            if skip_removals
                && plan["fleet_requires_removals"]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|id| id == target_id))
            {
                bail!(
                    "Confirm plugin removals on this harness so its Fleet Surface stays within the 15-skill budget and free of duplicate Mukade system policies"
                );
            }
            if target["harness"] == "codex"
                && let Some(codex_state) = plan["codex_agents"].get(target_id)
                && codex_state.is_object()
            {
                if target.get("orchestration").is_some() {
                    let installed = inventory["plugins"]
                        .as_array()
                        .context("Inventory plugins")?;
                    let (_, inputs) = orchestration::planned_codex(target, installed, ops)?;
                    ensure!(
                        codex_state["native_inputs"].as_str() == inputs.as_deref(),
                        "Native skills changed. Check the profile again before applying"
                    );
                }
                fleet::verify_codex_agents_unchanged(
                    Path::new(str_field(target, "root")?),
                    codex_state["expected_sha256"].as_str(),
                )?;
            }
            if operations.iter().any(|op| uninstalls(op)) {
                ensure!(
                    !plan["blocked"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|entry| entry["target_id"] == target_id),
                    "A wanted plugin is blocked; calculate a new plan before uninstalling"
                );
            }
            let currency = projects::Currency::new(reg);
            for op in operations {
                for plugin in reg["plugins"].as_array().context("plugins")? {
                    if plugin["id"] == op["plugin_id"]
                        || (uninstalls(op)
                            && plugin["targets"]
                                .as_array()
                                .is_some_and(|ids| ids.contains(&target["id"])))
                    {
                        currency.check(plugin, str_field(target, "harness")?)?;
                        if !uninstalls(op) {
                            instructions::ensure_distribution(root, plugin, &op["artifact"])?;
                        }
                    }
                }
                verify_operation_inputs(op)?;
            }
            // The JSON adapters atomically replace a single file. They never
            // restore a full profile, so keep no portable copy of its secrets.
            Ok(())
        })();
        if let Err(error) = checked {
            blocked_targets.insert(target_id, format!("{error:#}"));
        }
    }

    if !changed.is_empty()
        && changed.iter().all(|target| {
            target["id"]
                .as_str()
                .is_some_and(|id| blocked_targets.contains_key(id))
        })
    {
        sync_status::invalidate_plan(root, scan_failed)?;
        let reasons = changed
            .iter()
            .filter_map(|target| {
                let reason = blocked_targets.get(target["id"].as_str()?)?;
                Some(format!("{}: {reason}", text(&target["name"])))
            })
            .collect::<Vec<_>>()
            .join(". ");
        if scan_failed {
            log(root, "sync", "failed", &reasons)?;
        }
        bail!("{reasons}");
    }
    sync_status::invalidate_plan(root, false)?;
    let changed_ids: Vec<_> = changed
        .iter()
        .filter_map(|target| target["id"].as_str())
        .filter(|id| !blocked_targets.contains_key(*id))
        .collect();
    let plugin_install = plan["plugin_id"].is_string();
    if plugin_install {
        sync_status::invalidate_counts(root)?;
    }
    forget_inventories(root, changed_ids)?;
    let journal = root.join("journal.json");
    let mut done = vec![];
    let mut deferred = vec![];
    let mut in_use = BTreeSet::new();
    let mut busy_targets = BTreeSet::new();
    let mut refresh = BTreeSet::new();
    for &op in &executed {
        let target_id = str_field(op, "target_id")?;
        let target = changed
            .iter()
            .copied()
            .find(|target| target["id"] == target_id)
            .context("Target disappeared")?;
        let subject = format!("{} / {}", text(&target["name"]), text(&op["name"]));
        if let Some(reason) = blocked_targets.get(target_id) {
            deferred.push(json!(format!("{subject}: {reason}")));
            continue;
        }
        if uninstalls(op) && busy_targets.contains(target_id) {
            deferred.push(json!(format!(
                "{subject}: removal waits until the blocked update can run"
            )));
            continue;
        }
        write(
            &journal,
            &json!({"plan_id":pid,"status":"running","completed":done,"blockers":left_out,
            "in_flight":{"operation":op,"target_hash":target_identity(target),"registry_revision":reg["revision"]}}),
        )?;
        let rollback = set_replacement_rollback(root, target, receipts, op, &invs);
        let result =
            rollback.and_then(
                |rollback| match execute_operation(root, target, receipts, op) {
                    Ok(()) => {
                        if rollback {
                            fs::remove_file(rollback_path(root, target)?)?;
                        }
                        Ok(())
                    }
                    Err(error) if rollback => match recover_replacement(root, target, receipts) {
                        Ok(()) => Err(error.context("The previous Claude plugin was restored")),
                        Err(recovery) => Err(error
                            .context(format!("Automatic rollback needs recovery: {recovery:#}"))),
                    },
                    Err(error) => Err(error),
                },
            );
        if let Err(error) = result {
            refresh.insert(target_id);
            let reason = format!("{error:#}");
            deferred.push(json!(format!("{subject}: {reason}")));
            let files_in_use = native::files_in_use(&error);
            if files_in_use {
                in_use.insert(text(&target["name"]));
            }
            if let Some(busy) = error.downcast_ref::<native::InUse>() {
                let _ = holds::record(root, op, busy);
                busy_targets.insert(target_id);
            } else if !(files_in_use && target["harness"] == "codex" && op["kind"] == "remove") {
                // A Codex cache removal affects a single native ID. Sharing violations can
                // leave that copy pending while the remaining reviewed removals run.
                blocked_targets.insert(
                    target_id,
                    format!("An earlier change on this target failed. {reason}"),
                );
            }
            write(
                &journal,
                &json!({"plan_id":pid,"status":"running","completed":done,"blockers":left_out,"left_out":deferred}),
            )?;
            continue;
        }
        done.push(op.clone());
        let _ = holds::release(root, op);
        write(
            &journal,
            &json!({"plan_id":pid,"status":"running","completed":done,"blockers":left_out,"left_out":deferred}),
        )?;
    }
    for &target in &changed {
        let target_id = str_field(target, "id")?;
        if target["harness"] != "codex"
            || blocked_targets.contains_key(target_id)
            || !done.iter().any(|op| op["target_id"] == target_id)
        {
            continue;
        }
        let planned_count = ops.iter().filter(|op| op["target_id"] == target_id).count();
        let done_count = done
            .iter()
            .filter(|op| op["target_id"] == target_id)
            .count();
        let codex_update = if planned_count == done_count
            && let Some(codex_state) = plan["codex_agents"].get(target_id)
            && codex_state.is_object()
        {
            if codex_state["needs_change"] == true {
                fleet::verify_codex_agents_unchanged(
                    Path::new(str_field(target, "root")?),
                    codex_state["expected_sha256"].as_str(),
                )
                .and_then(|_| {
                    fleet::write_codex_agents_atomic(
                        Path::new(str_field(target, "root")?),
                        codex_state["desired_content"].as_str(),
                    )
                })
            } else {
                Ok(())
            }
        } else {
            reconcile_codex_agents_from_installed(reg, target, receipts)
        };
        if let Err(error) = codex_update {
            deferred.push(json!(format!(
                "{} / Codex AGENTS.md: {error:#}",
                text(&target["name"])
            )));
        }
    }
    let refresh: Vec<_> = changed
        .iter()
        .copied()
        .filter(|target| target["id"].as_str().is_some_and(|id| refresh.contains(id)))
        .collect();
    if !refresh.is_empty()
        && let Err(error) = scan_inventories(root, &refresh, receipts)
    {
        deferred.push(json!(format!(
            "Could not refresh the affected harnesses: {error:#}"
        )));
    }
    let status = if deferred.is_empty() && left_out.is_empty() {
        "complete"
    } else if done.is_empty() {
        "failed"
    } else {
        "partial"
    };
    let all_left_out: Vec<_> = left_out.iter().chain(&deferred).cloned().collect();
    write(
        &journal,
        &json!({"plan_id":pid,"status":status,"completed":done,"left_out":all_left_out}),
    )?;

    let mut message = format!(
        "{} {} applied and checked",
        done.len(),
        if done.len() == 1 { "change" } else { "changes" }
    );
    if !deferred.is_empty() || !left_out.is_empty() {
        let reasons = left_out
            .iter()
            .chain(&deferred)
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(". ");
        message.push_str(&format!(". Left out: {reasons}"));
    }
    log(root, "sync", status, &message)?;
    if !plugin_install && !done.is_empty() {
        let mut synced = done
            .iter()
            .map(|op| str_field(op, "target_id"))
            .collect::<Result<Vec<_>>>()?;
        synced.sort_unstable();
        synced.dedup();
        sync_status::record_sync(root, &synced, done.len())?;
    }
    if !plugin_install && plan["inventory_scope"].is_null() {
        // The per-operation checks already observed the changed targets; the others were
        // read during preflight. Reuse those observations when publishing remaining work.
        let publish = (|| {
            let observed = enabled_observations(reg, &inventories(root, reg, receipts, false)?)?;
            let remaining = self::plan(root, reg, receipts, (None, None, None), Some(observed))?;
            persist_plan(root, reg, &remaining, (None, None, None), None)
        })();
        if let Err(error) = publish {
            log(
                root,
                "plan",
                "failed",
                &format!("The harnesses could not be read again after the sync: {error:#}"),
            )?;
        }
    }
    if done.is_empty() && !allow_blocked {
        let recovery = apply_failure_summary(&in_use);
        let summary = format!(
            "0 changes applied. {} left out. {recovery}",
            all_left_out.len()
        );
        bail!("{summary} {message}");
    }
    let mut result = applied_snapshot(
        root,
        reg,
        receipts,
        (allow_blocked || !all_left_out.is_empty()).then_some(all_left_out.as_slice()),
        skipped,
        skipped_replacements,
        done.len(),
    )?;
    result["status"] = json!(status);
    result["failures"] = json!(deferred);
    if !deferred.is_empty() {
        result["failure_summary"] = json!(apply_failure_summary(&in_use));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duplicate_warnings(reg: &Value) -> Vec<String> {
        let copy = |owner: &str| json!({"id": format!("builder@mukade-{owner}"), "registry_id": owner, "managed": true});
        let (mut warnings, mut overlaps) = (Vec::new(), Vec::new());
        record_duplicates(
            reg,
            &json!({"id": "claude", "name": "Claude Code"}),
            "claude-code",
            None,
            &[copy("native-a"), copy("native-b")],
            &[],
            &BTreeSet::new(),
            &mut warnings,
            &mut overlaps,
        );
        assert_eq!(warnings.len(), overlaps.len());
        warnings
    }

    #[test]
    fn the_coordinator_and_a_source_of_one_collection_are_not_two_copies() {
        let rows = |second: Value| {
            json!({"plugins": [
                {"id": "native-a", "native_project": "builder"},
                {"id": "native-b", "native_project": second},
            ]})
        };
        assert!(duplicate_warnings(&rows(json!("builder"))).is_empty());
        // The same name from another collection, or from a plain row, is still a second copy.
        assert_eq!(duplicate_warnings(&rows(json!("other"))).len(), 1);
        assert_eq!(duplicate_warnings(&rows(Value::Null)).len(), 1);
    }

    #[test]
    fn a_matching_digest_cannot_clear_a_broken_cached_pi_dependency() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let package = tmp.path();
        write(
            &package.join("package.json"),
            &json!({"name":"qa","version":"1.0.0","pi":{},"dependencies":{"a":"2.0.0"}}),
        )?;
        write(
            &package.join("node_modules/a/package.json"),
            &json!({"name":"a","version":"2.0.0","main":"dist/index.js"}),
        )?;
        let op = json!({"kind":"reinstall","artifact":{"path":package,"source":package,
            "digest":tree_hash(package)?,"pi_source":{"source":"npm:qa@1.0.0"}}});
        assert!(
            verify_operation_inputs(&op)
                .unwrap_err()
                .to_string()
                .contains("dist/index.js")
        );
        Ok(())
    }

    #[test]
    fn edits_wait_for_the_writer_but_check_the_revision_after_it_finishes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let (writer, mut registry) = locked_registry(root).unwrap();
        let change = || request(root, "settings", json!({"revision":0, "auto_sync":true}));
        std::thread::scope(|scope| {
            let waiting = scope.spawn(change);
            let display = request(root, "snapshot", json!({})).unwrap();
            assert_eq!(display["registry"]["revision"], 0);
            // Hold the real file lock across at least one acquisition attempt.
            let error = lock_registry_with_wait(root, Duration::from_millis(120))
                .err()
                .unwrap();
            assert!(error.to_string().starts_with(BUSY));
            assert!(!waiting.is_finished());
            save_registry(root, &mut registry).unwrap();
            drop(writer);
            let stale = waiting.join().unwrap().unwrap_err();
            assert!(stale.to_string().contains("revision changed"));
        });
        assert_eq!(read_registry(root).unwrap()["settings"]["auto_sync"], false);
    }

    #[test]
    fn a_brief_lock_does_not_drop_or_duplicate_an_addition() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let (writer, _) = locked_registry(root).unwrap();
        let source = tmp.path().join("pdf");
        fs::create_dir(&source).unwrap();
        let plugin = json!({"id":"pdf","name":"pdf","source":source,"policy":"head","targets":[],"distributions":[]});
        std::thread::scope(|scope| {
            scope.spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                drop(writer);
            });
            let saved =
                request(root, "save_plugin", json!({"revision":0,"plugin":plugin})).unwrap();
            assert_eq!(saved["registry"]["revision"], 1);
        });
        let saved = read_registry(root).unwrap();
        assert_eq!(saved["plugins"].as_array().unwrap().len(), 1);
        assert_eq!(saved["plugins"][0]["id"], "pdf");
    }

    #[test]
    fn writer_is_released_at_the_end_of_the_request_even_with_a_duplicate_handle() {
        let tmp = tempfile::tempdir().unwrap();
        let (writer, _) = locked_registry(tmp.path()).unwrap();
        let duplicate = writer.0.try_clone().unwrap();
        assert!(locked_registry(tmp.path()).is_err());
        drop(writer);
        assert!(locked_registry(tmp.path()).is_ok());
        drop(duplicate);
    }
}
