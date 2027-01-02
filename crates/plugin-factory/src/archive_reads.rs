//! Reuse successful factory reads for the lifetime of the desktop sidecar.
//! An archive may move between Git revisions. Key by the bytes, never by mtime,
//! version or checkout path. Nothing persisted by a previous process is trusted.
use crate::factory::Factory;
use anyhow::Result;
use mukade_plugin_registry::projects::{VerifiedBuild, file_digest, release_fingerprint};
use serde_json::Value;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(PartialEq)]
struct Key {
    factory: PathBuf,
    python: String,
    folder: PathBuf,
}

impl Key {
    fn new(factory: &Factory, cache: &Path, digest: &str) -> Self {
        Self {
            factory: factory.root().to_owned(),
            python: factory.python().to_owned(),
            folder: cache.join(digest),
        }
    }
}

// One row per listed project at the registry limit. Keep the lock only for
// lookup/insertion, so simultaneous list, inspect and check calls can do I/O.
struct Recent<T>(Mutex<VecDeque<(Key, T)>>);

impl<T: Clone> Recent<T> {
    const fn new() -> Self {
        Self(Mutex::new(VecDeque::new()))
    }

    fn lookup(&self, factory: &Factory, file: &Path, cache: &Path) -> Option<(Key, T)> {
        if self.0.lock().ok()?.is_empty() {
            return None;
        }
        let digest = file_digest(file).ok()?;
        let key = Key::new(factory, cache, &digest);
        let mut rows = self.0.lock().ok()?;
        let index = rows.iter().position(|(k, _)| k == &key)?;
        let entry = rows.remove(index)?;
        let value = entry.1.clone();
        rows.push_back(entry);
        Some((key, value))
    }

    fn remember(&self, key: Key, value: T) {
        if let Ok(mut rows) = self.0.lock() {
            rows.retain(|(k, _)| k != &key);
            if rows.len() >= 500 {
                rows.pop_front();
            }
            rows.push_back((key, value));
        }
    }
}

static SUMMARIES: Recent<(Value, String)> = Recent::new();
static BUILDS: Recent<(VerifiedBuild, String)> = Recent::new();

fn manifest_digest(key: &Key) -> Option<String> {
    let path = key.folder.join("sources.json");
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    file_digest(&path).ok()
}

/// Lists and input checks share the archive summary, never a remote answer.
/// Re-read a changed manifest through the factory before querying its remotes.
/// No full graph, failure, job result, path or native warnings are cached.
pub fn summary(factory: &Factory, file: &Path, cache: &Path) -> Result<Value> {
    if let Some((key, (row, expected))) = SUMMARIES.lookup(factory, file, cache)
        && manifest_digest(&key).is_some_and(|actual| actual == expected)
    {
        return Ok(row);
    }
    factory.project_info(file, cache, true)
}

pub fn remember_summary(factory: &Factory, cache: &Path, row: &Value) {
    if let Some(digest) = row["digest"].as_str()
        && digest.len() == 64
        && digest.bytes().all(|b| b.is_ascii_hexdigit())
        && row.get("error").is_none()
        && row["plugin"]["version"].is_string()
        && serde_json::to_vec(row).is_ok_and(|bytes| bytes.len() <= 65536)
    {
        let key = Key::new(factory, cache, digest);
        if let Some(manifest) = manifest_digest(&key) {
            SUMMARIES.remember(key, (row.clone(), manifest));
        }
    }
}

/// A changed, removed or unreadable unpack goes back through the factory so it
/// can repair the files from the original archive. Apply and export keep their
/// independent currency and artifact checks.
pub fn build(factory: &Factory, file: &Path, cache: &Path) -> Result<VerifiedBuild> {
    if let Some((key, (build, expected))) = BUILDS.lookup(factory, file, cache)
        && release_fingerprint(&key.folder).is_ok_and(|actual| actual == expected)
    {
        return Ok(build);
    }
    let build = factory.verified_build(file, cache)?;
    let key = Key::new(factory, cache, &build.digest);
    if let Ok(fingerprint) = release_fingerprint(&key.folder) {
        BUILDS.remember(key, (build.clone(), fingerprint));
    }
    Ok(build)
}

/// Verify the archives of a full check side by side before the registry asks for them one by one:
/// each is a Python process that reads the whole file. Only a head start: a file that fails here
/// fails again, and is reported, where the check reads it.
pub fn warm(data: &Path, payload: &Value) {
    // A local poll resolves only the files that changed.
    if payload.get("local_before").is_some() {
        return;
    }
    let Ok(registry) = mukade_plugin_registry::service::read_registry(data) else {
        return;
    };
    let Ok(factory) = Factory::from_settings(&registry["settings"]) else {
        return;
    };
    let wanted = |plugin: &Value| {
        payload["plugin_ids"]
            .as_array()
            .is_none_or(|ids| ids.contains(&plugin["id"]))
            && payload["target_id"].as_str().is_none_or(|target| {
                plugin["targets"]
                    .as_array()
                    .is_some_and(|all| all.iter().any(|id| id == target))
            })
    };
    let files: std::collections::BTreeSet<PathBuf> = registry["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|plugin| plugin["native_project"].is_null() && wanted(plugin))
        .filter_map(|plugin| {
            let path = match plugin["project"].as_str() {
                Some(id) => mukade_plugin_registry::projects::listed_path(&registry, id)?,
                None => plugin["source"].as_str()?,
            };
            let path = Path::new(path);
            (path.is_absolute()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mp"))
                && path.is_file())
            .then(|| path.to_owned())
        })
        .collect();
    let files: Vec<_> = files.into_iter().collect();
    let cache = crate::projects::cache_dir(data);
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    if files.len() < 2 || workers < 2 {
        return;
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                let _seen = mukade_plugin_registry::seen_hashes(data);
                while let Some(file) =
                    files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let _ = build(&factory, file, &cache);
                }
            });
        }
    });
}
