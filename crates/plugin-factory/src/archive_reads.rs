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
