//! Projects in the desktop runtime (ADR-0028): the `.mp` files the registry lists, read through the
//! bundled factory (`mukade factory project info`), opened from anywhere and put on the harnesses as a registry
//! plugin. The factory owns the format; the registry owns the list and the plugins; this module
//! connects them and decides nothing about what a project means.
use crate::factory::{Factory, READ_LIMIT};
use anyhow::{Context, Result, bail, ensure};
use mukade_plugin_registry::projects::{self as list, same_file};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// The harness kinds the factory builds an adapter for: the registry's list.
pub use mukade_plugin_registry::HARNESSES;

/// Where the factory unpacks each project file once, named by the file's digest. Inside the data
/// directory, so a portable Mukade keeps it with its data.
pub fn cache_dir(data: &Path) -> PathBuf {
    data.join("project-cache")
}

fn registry(data: &Path) -> Result<Value> {
    mukade_plugin_registry::service::request(data, "registry", json!({}))
}

fn missing(path: &str) -> String {
    format!("The project file is missing: {path}")
}

fn listed(registry: &Value) -> &[Value] {
    registry["projects"].as_array().map_or(&[], Vec::as_slice)
}

/// The file of a listed project, checked again as it enters the factory: a path the registry holds is
/// absolute, goes up no folder, ends in `.mp`; and the file is there.
pub fn listed_file(registry: &Value, id: &str) -> Result<PathBuf> {
    let project = listed(registry)
        .iter()
        .find(|project| project["id"] == id)
        .with_context(|| "That project is not in your list")?;
    let path = project["path"].as_str().context("A project needs a path")?;
    list::validate_path(path)?;
    ensure!(Path::new(path).is_file(), "{}", missing(path));
    Ok(PathBuf::from(path))
}

/// Reads the registry, lets `step` say what to save from it, saves that, and starts again from a fresh
/// read when another writer moved the revision in between (three times at most). `None` from `step`
/// is nothing to save. Returns the snapshot the save answered.
fn update(
    data: &Path,
    mut step: impl FnMut(&Value) -> Result<Option<(&'static str, Value)>>,
) -> Result<Option<Value>> {
    for attempt in 0..3 {
        let current = registry(data)?;
        let Some((action, mut payload)) = step(&current)? else {
            return Ok(None);
        };
        payload["revision"] = current["revision"].clone();
        match mukade_plugin_registry::service::request(data, action, payload) {
            Err(error) if attempt < 2 && format!("{error:#}").contains("revision changed") => {}
            saved => return saved.map(Some),
        }
    }
    unreachable!("the last attempt returns")
}

/// A listed project that cannot be read, as the page shows it: its id and path, and the reason.
fn failed(id: &str, path: &str, error: &str) -> Value {
    json!({"id":id,"path":path,"error":error})
}

/// The summary of one listed file as the page shows it: its id and path, and what `info --summary` says,
/// or the reason it cannot be read. A file that is gone is not worth a factory run.
fn summary(factory: &Factory, data: &Path, id: &str, path: &str) -> Result<Value> {
    if !Path::new(path).is_file() {
        let mut shown = failed(id, path, &missing(path));
        shown["missing"] = json!(!Path::new(path).try_exists()?);
        return Ok(shown);
    }
    let read = crate::archive_reads::summary(factory, Path::new(path), &cache_dir(data))?;
    if let Some(error) = read["error"].as_str() {
        return Ok(failed(id, path, error));
    }
    let mut shown = read;
    shown["id"] = json!(id);
    shown["path"] = json!(path);
    Ok(shown)
}

/// `projects`: a summary for each listed project, in list order. One bad file is an `error` in its own
/// entry; a factory that cannot run at all is an error of the action.
pub fn projects(data: &Path) -> Result<Value> {
    // Read without the writer lock: a check or a save that holds it does not hold back the list,
    // and the window sends this outside its queue.
    let current = mukade_plugin_registry::service::read_registry(data)?;
    let items = listed(&current);
    if items.is_empty() {
        return Ok(json!([]));
    }
    let factory = Factory::from_settings(&current["settings"])?;
    // Archive inspection starts a Python process. Keep at most three reading at once, even for a
    // large list. Each worker owns its output slots, so completion order never moves a row.
    let chunk_size = items.len().div_ceil(3);
    let mut shown = vec![Value::Null; items.len()];
    std::thread::scope(|scope| {
        for (entries, rows) in items.chunks(chunk_size).zip(shown.chunks_mut(chunk_size)) {
            let factory = &factory;
            scope.spawn(move || {
                for (item, row) in entries.iter().zip(rows) {
                    let id = item["id"].as_str().unwrap_or("");
                    let path = item["path"].as_str().unwrap_or("");
                    *row = summary(factory, data, id, path)
                        .unwrap_or_else(|error| failed(id, path, &format!("{error:#}")));
                }
            });
        }
    });
    for row in &mut shown {
        if let Some(id) = row["id"].as_str()
            && let Some(warnings) = current["native_projects"][id].get("warnings")
        {
            row["native_warnings"] = warnings.clone();
        }
    }
    Ok(json!(shown))
}

/// `project {id}`: the full `info` of a listed project, for its page. A file the factory refuses leaves
/// no unpack of it in the cache.
pub fn project(data: &Path, payload: &Value) -> Result<Value> {
    let id = payload["id"].as_str().unwrap_or("");
    // As `projects`: the registry is only read, so the writer lock is not taken.
    let current = mukade_plugin_registry::service::read_registry(data)?;
    let file = listed_file(&current, id)?;
    let mut info = Factory::from_settings(&current["settings"])?
        .project_info(&file, &cache_dir(data), false)
        .inspect_err(|_| {
            discard_unpack(data, &current, &file);
        })?;
    info.as_object_mut()
        .context("The factory returned invalid project information")?
        .insert("file".to_owned(), json!(file));
    Ok(info)
}

/// The unpack of a file the factory refused is deleted: a hostile file is no reason for the cache to hold
/// what it unpacked. Kept when a plugin made from those very bytes is installed from it: that build is
/// what the harnesses were given, whatever the factory says of the file now.
fn discard_unpack(data: &Path, registry: &Value, file: &Path) {
    let Ok(digest) = list::file_digest(file) else {
        return;
    };
    if distribution_digests(registry).contains(&digest) {
        return;
    }
    let _ = std::fs::remove_dir_all(cache_dir(data).join(digest));
}

/// `open_project {path}`: a project file from anywhere. The factory reads it first; a file that is not a
/// project is refused with its reason and listed nowhere. The project is listed under its plugin's slug,
/// where it is. Opening the same slug from a new path rebinds a missing file.
/// Two present files of the same slug still conflict.
pub fn open(data: &Path, payload: &Value) -> Result<Value> {
    let mut shown = open_with_registry_wait(data, payload, Duration::ZERO)?;
    let file = PathBuf::from(shown["path"].as_str().context("Project path")?);
    if needs_native(&shown, &file) {
        let result = (|| {
            let revision = list::native_revision(&file)?;
            ensure!(
                revision["digest"] == shown["digest"],
                "Project changed while opening"
            );
            if payload["defer_native"] == true {
                // Let the desktop show the document before starting the host installers.
                // Include companion manifests in the identity of the reviewed snapshot.
                shown["native_pending"] = json!({"id":shown["id"], "revision":revision});
                return Ok(None);
            }
            sync_project(data, &json!({"id":shown["id"], "revision":revision})).map(Some)
        })();
        match result {
            Ok(None) => {}
            Ok(Some(native)) => shown["native"] = native,
            Err(error) => shown["native"] = json!({"error":format!("{error:#}")}),
        }
    }
    Ok(shown)
}

fn needs_native(summary: &Value, file: &Path) -> bool {
    summary["inputs"].as_u64().unwrap_or_default() > 1
        || summary["native_project"] == true
        || file.with_file_name("native-sources.json").is_file()
}

/// Complete a desktop open after the document is visible. A queued operation
/// must never apply a file, map or workflow that replaced the one just opened.
pub fn sync_project(data: &Path, payload: &Value) -> Result<Value> {
    let _guard = vago_core::maintenance_lock(false).map_err(anyhow::Error::msg)?;
    let reg = mukade_plugin_registry::service::read_registry(data)?;
    let file = listed_file(&reg, payload["id"].as_str().context("Missing project id")?)?;
    let revision = list::native_revision(&file)?;
    ensure!(
        revision == payload["revision"],
        "The native project changed. Open it again."
    );
    let factory = Factory::from_settings(&reg["settings"])?;
    let summary = crate::archive_reads::summary(&factory, &file, &cache_dir(data))?;
    ensure!(
        summary["digest"] == revision["digest"] && needs_native(&summary, &file),
        "The archive does not contain a native project to sync."
    );
    enroll(data, &reg, &file, &revision, true)
}

fn enroll(data: &Path, reg: &Value, file: &Path, revision: &Value, install: bool) -> Result<Value> {
    let temp = tempfile::tempdir_in(data)?;
    let stage = temp.path().join("packages");
    let mut args = vec![
        "project".into(),
        "native".into(),
        file.to_string_lossy().into_owned(),
        "--out".into(),
        stage.to_string_lossy().into_owned(),
        "--expect-digest".into(),
        revision["digest"]
            .as_str()
            .context("Missing project digest")?
            .to_owned(),
    ];
    let owner = listed(reg)
        .iter()
        .find(|p| p["path"].as_str().map(Path::new) == Some(file))
        .context("The archive is no longer listed")?;
    for row in reg["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["native_project"].is_string())
    {
        let Some(source) = row["native_source"].as_str() else {
            continue;
        };
        if source == "_coordinator" {
            if row["native_project"] != owner["id"] {
                args.extend([
                    "--reserved-name".into(),
                    row["name"]
                        .as_str()
                        .context("Project coordinator")?
                        .to_owned(),
                ]);
            }
            continue;
        }
        let owns_short_name = row["distributions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|d| {
                matches!(d["harness"].as_str(), Some("hermes" | "antigravity"))
                    && d["name"] == source
            });
        // Keep the first installation's identity stable, even when the collections are reopened out of order.
        let reserve = (row["native_project"] == owner["id"]) != owns_short_name;
        if reserve {
            args.extend(["--reserved-name".into(), source.to_owned()]);
        }
    }
    let factory = Factory::from_settings(&reg["settings"])?;
    let doc = factory.json(
        &args,
        "Preparing native project skills",
        &|| false,
        Duration::from_secs(600),
    )?;
    mukade_plugin_registry::service::save_native_project(
        data,
        file,
        revision,
        &stage,
        &doc,
        install,
        |spec, out, host| {
            factory.json(
                &[
                    "project".into(),
                    "native".into(),
                    spec.to_string_lossy().into_owned(),
                    "--coordinator-for".into(),
                    host.to_owned(),
                    "--out".into(),
                    out.to_string_lossy().into_owned(),
                ],
                "Preparing profile workflows",
                &|| false,
                Duration::from_secs(60),
            )?;
            Ok(())
        },
    )
}

/// Refresh inputs before the normal check. Installation still goes through its usual
/// inventory, automatic-sync switches and apply checks.
pub fn refresh_native(data: &Path, action: &str, payload: &Value) -> Result<()> {
    let mut reg = mukade_plugin_registry::service::read_registry(data)?;
    let settings = &reg["settings"];
    if action == "sync_now"
        && payload["automatic"] == true
        && (settings["auto_sync"] != true
            || (payload.get("local_before").is_some() && settings["watch_local"] != true)
            || (payload["background"] == true && settings["background_sync"] != true))
    {
        return Ok(());
    }
    let slugs: Vec<String> = reg["native_projects"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(slug, _)| slug.clone())
        .collect();
    for slug in slugs {
        let state = reg["native_projects"][&slug].clone();
        if state.is_null() {
            continue;
        }
        if let Some(selected) = payload["plugin_ids"].as_array()
            && !state["sources"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .any(|id| selected.contains(id))
        {
            continue;
        }
        let Some(path) = list::listed_path(&reg, &slug).map(str::to_owned) else {
            continue;
        };
        let file = Path::new(&path);
        if !file.is_file() {
            continue; // Currency reports the missing project against its own rows.
        }
        let refresh = list::native_revision(file).and_then(|revision| {
            if !mukade_plugin_registry::service::native_project_current(&reg, &slug, &revision) {
                enroll(data, &reg, file, &revision, false)?;
                reg = mukade_plugin_registry::service::read_registry(data)?;
            }
            Ok(())
        });
        if let Err(error) = refresh {
            mukade_plugin_registry::service::native_project_failure(
                data,
                &slug,
                &state,
                &format!("Refreshing native project {slug}: {error:#}"),
            )?;
            reg = mukade_plugin_registry::service::read_registry(data)?;
        }
    }
    Ok(())
}

pub(crate) fn open_with_registry_wait(
    data: &Path,
    payload: &Value,
    wait: Duration,
) -> Result<Value> {
    let path = payload["path"].as_str().context("Choose a project file")?;
    list::validate_path(path)?;
    ensure!(Path::new(path).is_file(), "{}", missing(path));
    let current = mukade_plugin_registry::service::read_registry(data)?;
    let factory = Factory::from_settings(&current["settings"])?;
    let read = match crate::archive_reads::summary(&factory, Path::new(path), &cache_dir(data)) {
        Ok(read) => read,
        Err(error) => {
            discard_unpack(data, &current, Path::new(path));
            return Err(error);
        }
    };
    if let Some(error) = read["error"].as_str() {
        discard_unpack(data, &current, Path::new(path));
        bail!("{error}");
    }
    let slug = read["plugin"]["slug"]
        .as_str()
        .context("The project names no plugin")?
        .to_owned();
    if let Some(expected) = payload.get("expected_id") {
        let expected = expected
            .as_str()
            .context("Choose the id of the project to locate")?;
        ensure!(
            expected == slug,
            "This file contains {slug}. Choose the project file for {expected}."
        );
    }
    let mut shown = read;
    // Opening a listed path in the desktop is a read. No registry lock and no
    // full cache sweep while a native installer owns the writer.
    if payload["defer_native"] == true
        && let Some(same) = listed(&current).iter().find(|p| p["path"] == path)
    {
        shown["id"] = same["id"].clone();
        shown["path"] = same["path"].clone();
        return Ok(shown);
    }
    crate::cli::retry_while_busy(wait, Duration::from_millis(250), || {
        update(data, |current| {
            let items = listed(current);
            if let Some(same) = items.iter().find(|p| {
                p["path"]
                    .as_str()
                    .is_some_and(|p| same_file(p) == same_file(path))
            }) {
                shown["id"] = same["id"].clone();
                shown["path"] = same["path"].clone();
                return Ok(None);
            }
            if let Some(taken) = items.iter().find(|p| p["id"] == slug.as_str()) {
                let old = taken["path"].as_str().context("A project needs a path")?;
                ensure!(
                    !Path::new(old).try_exists()?,
                    "A project for {slug} is already listed: remove it from the list first, or open that one ({old})"
                );
                let digest = shown["digest"]
                    .as_str()
                    .context("The factory gave no project digest")?
                    .to_owned();
                shown["id"] = json!(slug);
                shown["path"] = json!(path);
                shown["relocated"] = json!(true);
                return Ok(Some((
                    "relocate_project",
                    json!({"id":slug,"path":path,"digest":digest}),
                )));
            }
            shown["id"] = json!(slug);
            shown["path"] = json!(path);
            let mut next = items.to_vec();
            next.push(json!({"id":slug,"path":path}));
            Ok(Some(("save_projects", json!({"projects":next}))))
        })
    })?;
    // Desktop startup already sweeps this cache. Opening a single document
    // must not hash every other listed archive before the window can show it.
    if payload["defer_native"] != true {
        sweep_cache(data);
    }
    Ok(shown)
}

/// The requested enabled targets, in selection order, paired with their harness kind.
fn named_targets<'a>(registry: &'a Value, payload: &'a Value) -> Result<Vec<(&'a str, &'a str)>> {
    let named = payload["targets"]
        .as_array()
        .context("Name the targets to install on")?;
    let mut selected = vec![];
    for item in named {
        let id = item.as_str().context("A target is its id")?;
        let target = registry["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|target| target["id"] == id)
            .with_context(|| format!("No harness is managed under the id {id}"))?;
        let name = target["name"].as_str().unwrap_or(id);
        ensure!(
            target["enabled"] == true,
            "{name} is paused: switch it on in Sync first"
        );
        let kind = target["harness"].as_str().unwrap_or("");
        ensure!(
            HARNESSES.contains(&kind),
            "No Mukade adapter for the harness {kind}"
        );
        if !selected.contains(&(id, kind)) {
            selected.push((id, kind));
        }
    }
    ensure!(
        !selected.is_empty(),
        "Name at least one target to install on"
    );
    Ok(selected)
}

fn plugin_of<'a>(registry: &'a Value, id: &str) -> Option<&'a Value> {
    registry["plugins"]
        .as_array()?
        .iter()
        .find(|p| p["id"] == id)
}

/// `extract_project {id, harness, folder}`: the plugin the project's file carries for one harness, written by the
/// factory into `folder/<harness>/` (`mukade factory project extract`, ADR-0035). The file is read and never written, and
/// nothing already in `folder` is overwritten. Answers what the command printed, `{harness, folders}`; what it
/// refused is its sentence, without the command's own prefix.
pub fn extract(data: &Path, payload: &Value) -> Result<Value> {
    let current = mukade_plugin_registry::service::read_registry(data)?;
    let file = listed_file(&current, payload["id"].as_str().unwrap_or(""))?;
    let result = extract_file(
        data,
        &current["settings"],
        &file,
        payload,
        payload["digest"].as_str(),
    );
    sweep_cache(data);
    result
}

/// Exports one of the archive variants shown in Sync, including for repositories pinned to a Git revision.
pub fn extract_plugin(data: &Path, payload: &Value) -> Result<Value> {
    mukade_plugin_registry::service::with_registry(data, |current| {
        let id = payload["id"].as_str().context("Choose a plugin")?;
        let plugin = plugin_of(current, id).context("That plugin is no longer in your list")?;
        if let Some(reason) = plugin["source_error"]
            .as_str()
            .or(plugin["project_source_error"].as_str())
        {
            bail!("Check the plugin source again before exporting. {reason}");
        }
        let archive = &plugin["resolved_project"];
        let path = archive["path"]
            .as_str()
            .context("Check for updates to find a Mukade project file to export")?;
        let digest = archive["digest"]
            .as_str()
            .context("Check for updates to verify this project file")?;
        ensure!(
            payload
                .get("digest")
                .is_none_or(|expected| expected == digest),
            "The checked plugin changed. Reopen Export to choose its current version."
        );
        ensure!(
            archive["harnesses"]
                .as_array()
                .is_some_and(|kinds| kinds.contains(&payload["harness"])),
            "This project file has no export for the selected harness"
        );
        let path = Path::new(path);
        // Stable Sync checks remember the last verified build when only the archive bytes change.
        let refreshed;
        let digest = if plugin["policy"] == "stable" && list::file_digest(path)? != digest {
            let verified = Factory::from_settings(&current["settings"])?
                .verified_build(path, &cache_dir(data))?;
            ensure!(
                verified.matches_checked_version(plugin),
                "The project file changed. Check for updates in Sync before exporting it."
            );
            refreshed = verified.digest;
            refreshed.as_str()
        } else {
            digest
        };
        extract_file(data, &current["settings"], path, payload, Some(digest))
    })
}

fn extract_file(
    data: &Path,
    settings: &Value,
    file: &Path,
    payload: &Value,
    digest: Option<&str>,
) -> Result<Value> {
    let harness = payload["harness"].as_str().unwrap_or("");
    ensure!(
        HARNESSES.contains(&harness) || harness == "vscode-copilot",
        "No Mukade adapter for the harness {harness}"
    );
    let folder = payload["folder"].as_str().unwrap_or("").trim();
    ensure!(
        Path::new(folder).is_absolute(),
        "Name the folder to extract into by its full path"
    );
    let mut args = vec![
        "project".to_owned(),
        "extract".into(),
        file.to_string_lossy().into_owned(),
        "--harness".into(),
        harness.to_owned(),
        "--out".into(),
        folder.to_owned(),
        "--cache".into(),
        cache_dir(data).to_string_lossy().into_owned(),
    ];
    if let Some(digest) = digest {
        args.extend(["--expect-digest".into(), digest.to_owned()]);
    }
    let done = Factory::from_settings(settings)?.json(
        &args,
        "Extracting the plugin",
        &|| false,
        READ_LIMIT,
    );
    done.map_err(|error| {
        let reason = format!("{error:#}");
        anyhow::anyhow!(
            "{}",
            reason
                .strip_prefix("Project extract failed: ")
                .unwrap_or(&reason)
                .to_owned()
        )
    })
}

/// `install_project {id, targets}`: puts the project's built plugin on the targets named (ids of the
/// registry's managed harnesses), from the release inside the file as it is now. In one place it saves the
/// registry plugin `<slug>` (its field `project` is the project's id) with all variants of the
/// verified archive, taken from its cached unpack and recording the file's digest,
/// and sets the plugin's targets to exactly those ids. A target not named is not made a target, and
/// stays what it was: switching one harness on never turns on another of its kind. (A target that is
/// paused and already the plugin's stays: the page shows no switch for it, so a request cannot speak for it.)
/// The plugin inside the file is first checked against the package beside it (`mukade factory project verify`): a
/// file whose plugin was not built from its own package is refused. The next plan installs it, and a plan
/// finds the builds stale when the file changes (`Project file changed: open the project again`). A plugin
/// of that name that is not this project's is never touched. Existing copies still require review in Mukade.
pub fn install(data: &Path, payload: &Value) -> Result<Value> {
    let id = payload["id"].as_str().unwrap_or("");
    let current = registry(data)?;
    let selected = named_targets(&current, payload)?;
    let file = listed_file(&current, id)?;
    let factory = Factory::from_settings(&current["settings"])?;
    let read = factory.project_info(&file, &cache_dir(data), true)?;
    if let Some(error) = read["error"].as_str() {
        bail!("{error}");
    }
    let slug = read["plugin"]["slug"]
        .as_str()
        .context("The project names no plugin")?;
    ensure!(
        slug == id,
        "The project file now holds the plugin {slug}, not {id}; open the project again"
    );
    let (name, digest) = (
        read["plugin"]["name"].as_str().unwrap_or(slug),
        read["digest"]
            .as_str()
            .context("The factory gave no digest")?,
    );
    let build = factory.verified_build(&file, &cache_dir(data))?;
    ensure!(
        build.digest == digest,
        "The project file changed. Open the project again."
    );
    let mut kinds = vec![];

    for &(_, kind) in &selected {
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
        let adapter = build.release.join("adapters").join(kind);
        ensure!(
            adapter.is_dir(),
            "This project's build has no adapter for {kind}"
        );
        list::build_identity(kind, &adapter)
            .with_context(|| format!("The {kind} build of this project cannot be read"))?;
    }
    let plugin = mukade_plugin_registry::service::save_project_install(
        data, id, name, &file, &build, &selected,
    )?;
    sweep_cache(data);
    let target_ids: Vec<_> = selected.iter().map(|(target, _)| *target).collect();
    Ok(json!({"id":id,"plugin":plugin,"digest":digest,"harnesses":kinds,"targets":target_ids}))
}

// --- removing a project, and keeping the cache to what is used ----------------------------------------

/// `remove_project {id}`: the project leaves the list (never its file) and the cache folders nothing
/// needs any more are removed.
pub fn remove(data: &Path, payload: &Value) -> Result<Value> {
    let result = mukade_plugin_registry::service::request(data, "remove_project", payload.clone())?;
    sweep_cache(data);
    Ok(result)
}

/// How old a leftover must be before a start removes it: an unpack or a simulation of a day ago did not
/// outlive its process.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// The digests of the builds the registry's plugins carry: the unpack that holds one is what the
/// harnesses were given, so it stays however its project file has changed since.
fn distribution_digests(registry: &Value) -> HashSet<String> {
    registry["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|plugin| {
            plugin["resolved_project"]["digest"]
                .as_str()
                .into_iter()
                .chain(
                    plugin["distributions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|d| d["project_digest"].as_str()),
                )
        })
        .map(str::to_owned)
        .collect()
}

/// The name of a cache folder the factory made for a file: the SHA-256 of its bytes. Any other name is
/// not this module's to remove.
fn is_digest(name: &str) -> bool {
    name.len() == 64
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Removes the cache folders named by a digest that is neither a listed project's current file nor an
/// installed build's. Best effort: a folder that cannot be removed now is tried at the next sweep, and a
/// registry that cannot be read leaves the cache as it is.
pub fn sweep_cache(data: &Path) {
    let _ = mukade_plugin_registry::service::with_registry(data, |current| {
        let cache = cache_dir(data);
        let installed = distribution_digests(current);
        let mut candidates = HashSet::new();
        for entry in std::fs::read_dir(&cache)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_digest(&name) && !installed.contains(&name) && entry.path().is_dir() {
                candidates.insert(name);
            }
        }
        // Startup and file-open call this under the registry lock. Only read archive bytes while
        // there is a cached unpack that could actually be removed.
        for project in listed(current) {
            if candidates.is_empty() {
                break;
            }
            if let Some(digest) = project["path"]
                .as_str()
                .and_then(|path| list::file_digest(Path::new(path)).ok())
            {
                candidates.remove(&digest);
            }
        }
        for digest in candidates {
            let _ = std::fs::remove_dir_all(cache.join(digest));
        }
        Ok(())
    });
}

/// Removes what in `folder` is older than a day at `now` and whose name `named` accepts.
fn remove_stale(folder: &Path, named: impl Fn(&str) -> bool, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| now.duration_since(time).is_ok_and(|age| age > STALE));
        if named(&name) && old {
            let path = entry.path();
            let _ = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
        }
    }
}

/// At start: the unpack staging folders the factory left (`.mukade-unpack-*`, a process that ended in the
/// middle of an unpack) and the simulations' work folders (`simulations/<run>`) older than a day are
/// removed, and so is every cache folder no project and no build needs (`sweep_cache`).
pub fn sweep(data: &Path) {
    sweep_at(data, SystemTime::now());
}

/// `sweep` as of `now`.
pub fn sweep_at(data: &Path, now: SystemTime) {
    remove_stale(
        &cache_dir(data),
        |name| name.starts_with(".mukade-unpack-") || name.starts_with(".muro-unpack-"),
        now,
    );
    remove_stale(&data.join("simulations"), |_| true, now);
    sweep_cache(data);
}

// --- small actions -----------------------------------------------------------------------------

/// The filter a page asks the file dialog for, as it writes it for a person: `Mukade project (*.mp)`.
/// The name before the parentheses, and the extensions of the `*.ext` patterns inside them, separated by
/// `;`, `,` or a space. An empty filter is no filter. Anything else is refused, so the dialog is never
/// built from text it was not meant to take.
pub fn dialog_filter(filter: &str) -> Result<Option<(String, Vec<String>)>> {
    let filter = filter.trim();
    if filter.is_empty() {
        return Ok(None);
    }
    const SHAPE: &str = "The file filter must look like: Name (*.ext)";
    let (name, rest) = filter.rsplit_once('(').context(SHAPE)?;
    let patterns = rest.strip_suffix(')').context(SHAPE)?;
    let name = name.trim();
    ensure!(
        (1..=60).contains(&name.chars().count()) && !name.chars().any(char::is_control),
        "{SHAPE}"
    );
    let mut extensions = vec![];
    for pattern in patterns.split([';', ',', ' ']).filter(|p| !p.is_empty()) {
        let extension = pattern.strip_prefix("*.").context(SHAPE)?;
        ensure!(
            (1..=10).contains(&extension.len())
                && extension.chars().all(|c| c.is_ascii_alphanumeric()),
            "{SHAPE}"
        );
        extensions.push(extension.to_owned());
    }
    ensure!((1..=8).contains(&extensions.len()), "{SHAPE}");
    Ok(Some((name.to_owned(), extensions)))
}

/// `env_present {name}`: whether the environment variable named is set (and not empty) for Mukade, which
/// is where the factory reads the AI key. The value is never read into the answer.
pub fn env_present(payload: &Value) -> Result<Value> {
    let name = payload["name"].as_str().unwrap_or("");
    mukade_plugin_registry::ai::validate_key_env(name)?;
    Ok(json!({"set":std::env::var_os(name).is_some_and(|value| !value.is_empty())}))
}

/// The folder `open_folder` may open for `path`: the folder of a listed project's file, named by the
/// file or by the folder. Anything else is refused.
pub fn folder_to_open(registry: &Value, path: &str) -> Result<PathBuf> {
    let wanted = same_file(path);
    for project in listed(registry) {
        let Some(file) = project["path"].as_str() else {
            continue;
        };
        let Some(folder) = Path::new(file).parent() else {
            continue;
        };
        if same_file(file) == wanted || same_file(&folder.to_string_lossy()) == wanted {
            return Ok(folder.to_path_buf());
        }
    }
    bail!("Only the folder of a project in your list can be opened")
}

/// `open_folder {path}`: the file manager on the folder of a listed project.
pub fn open_folder(data: &Path, payload: &Value) -> Result<Value> {
    let current = mukade_plugin_registry::service::read_registry(data)?;
    let folder = folder_to_open(&current, payload["path"].as_str().unwrap_or(""))?;
    ensure!(
        folder.is_dir(),
        "The folder is missing: {}",
        folder.display()
    );
    crate::open_in_file_manager(&folder)?;
    Ok(json!({"path":folder}))
}
