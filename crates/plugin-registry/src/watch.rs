//! Lightweight stdlib filesystem watcher for continuous realtime sync: hashes metadata of
//! enabled harness configuration roots and tracked `.mp` project files without extra crate
//! dependencies or registry writer locks.
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, hash_map::DefaultHasher},
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Subdirectories inside a harness configuration root whose entries reflect plugin changes.
const WATCHED_SUBDIRS: [&str; 5] = ["plugins", "skills", "extensions", "marketplaces", "cache"];

// Claude and Codex write history, session state and model caches inside their roots during chats.
// Codex also keeps runtime plugin data and remote staging inside `plugins/`, so watch `plugins/cache`
// directly alongside `skills`, `config.toml`, and Fleet-managed `AGENTS.md`.
const CLAUDE_PLUGIN_PATHS: &[&str] = &["plugins", "skills", "settings.json", "settings.local.json"];
const CODEX_PLUGIN_PATHS: &[&str] = &["plugins/cache", "skills", "config.toml", "AGENTS.md"];

fn watched_paths(harness: Option<&str>) -> Option<&'static [&'static str]> {
    match harness {
        Some("claude-code") => Some(CLAUDE_PLUGIN_PATHS),
        Some("codex") => Some(CODEX_PLUGIN_PATHS),
        // A new conversation creates sessions/ and the first database transaction
        // changes state.db. None of these are plugin installation state.
        Some("pi") => Some(&[
            "settings.json",
            "skills",
            "extensions",
            "plugins",
            "AGENTS.md",
        ]),
        Some("deepseek") => Some(&[
            "profiles/tui/package.json",
            "profiles/tui/pnpm-lock.yaml",
            "profiles/tui/node_modules",
            "plugins",
            "skills",
            "AGENTS.md",
        ]),
        Some("hermes") => Some(&["config.yaml", "plugins", "skills", "AGENTS.md"]),
        _ => None,
    }
}

fn fingerprint_harnesses(registry: &Value) -> u64 {
    let roots: BTreeSet<_> = registry["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|target| target["enabled"] == true)
        .filter_map(|target| {
            let root = target["root"].as_str().filter(|path| !path.is_empty())?;
            Some((Path::new(root), target["harness"].as_str()))
        })
        .collect();
    let mut hasher = DefaultHasher::new();
    for (root, harness) in roots {
        root.hash(&mut hasher);
        hash_root(root, &mut hasher, watched_paths(harness));
    }
    hasher.finish()
}

fn archive_path(plugin: &Value, registry: &Value) -> Option<PathBuf> {
    if let Some(project_id) = plugin["project"].as_str()
        && let Some(path) = crate::projects::listed_path(registry, project_id)
    {
        return Some(PathBuf::from(path));
    }
    if let Some(source) = plugin["source"].as_str() {
        let path = Path::new(source);
        if (path.is_absolute() || (!source.contains("://") && !source.contains('#')))
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mp"))
        {
            if let Some(rest) = source
                .strip_prefix("~/")
                .or_else(|| source.strip_prefix("~\\"))
            {
                let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
                if let Some(home) = home.filter(|home| !home.is_empty()) {
                    return Some(PathBuf::from(home).join(rest.trim_start_matches(['/', '\\'])));
                }
            }
            return Some(path.to_path_buf());
        }
    }
    // The local archive's revision is its digest. Remote archive paths point into Mukade's checkout.
    let resolved = &plugin["resolved_project"];
    if resolved["digest"].is_string() && plugin["upstream_revision"] == resolved["digest"] {
        return resolved["path"].as_str().map(PathBuf::from);
    }
    None
}

/// Computes a lightweight metadata fingerprint over the watched files and directories.
fn fingerprint_paths<'a>(paths: impl IntoIterator<Item = &'a Path>) -> u64 {
    let mut hasher = DefaultHasher::new();
    for path in paths {
        path.hash(&mut hasher);
        hash_root(path, &mut hasher, None);
    }
    hasher.finish()
}

/// Tracks changes from the owner's projects separately from writes a sync makes to harnesses.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Fingerprint {
    projects: BTreeMap<String, u64>,
    pub harnesses: u64,
}

impl Fingerprint {
    /// Plugins whose tracked local archive needs to be resolved again.
    pub fn changed_projects(&self, before: &Self) -> Vec<&str> {
        self.projects
            .iter()
            .filter(|(id, stamp)| before.projects.get(*id) != Some(*stamp))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// Keep a failed archive dirty for the next retry. Changes during the check are
    /// observed separately because this is the fingerprint sampled before the check.
    pub fn acknowledge(&mut self, before: Option<&Self>, errors: &Value) -> bool {
        let mut retry = false;
        for id in errors
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["plugin_id"].as_str())
        {
            if self.projects.contains_key(id) {
                retry = true;
                if let Some(stamp) = before.and_then(|old| old.projects.get(id))
                    && self.projects.get(id) != Some(stamp)
                {
                    self.projects.insert(id.to_owned(), *stamp);
                    continue;
                }
                // A failed full check should retry even if this file's metadata was unchanged.
                self.projects.remove(id);
            }
        }
        retry
    }

    /// Reads the metadata of the local paths selected by the registry.
    pub fn from_registry(registry: &Value) -> Self {
        let projects = registry["plugins"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|plugin| {
                let path = archive_path(plugin, registry)?;
                let stamp = if plugin["native_project"].is_string() {
                    fingerprint_paths([
                        path.as_path(),
                        &path.with_file_name("native-sources.json"),
                        &path.with_file_name("native-workflows.json"),
                    ])
                } else {
                    fingerprint_paths([path.as_path()])
                };
                Some((plugin["id"].as_str()?.to_owned(), stamp))
            })
            .collect();
        Self {
            projects,
            harnesses: fingerprint_harnesses(registry),
        }
    }
}

fn name_eq(left: &str, right: &str) -> bool {
    if cfg!(windows) {
        left.eq_ignore_ascii_case(right)
    } else {
        left == right
    }
}

fn name_starts_with(name: &str, prefix: &str) -> bool {
    if cfg!(windows) {
        name.len() >= prefix.len()
            && name.is_char_boundary(prefix.len())
            && name[..prefix.len()].eq_ignore_ascii_case(prefix)
    } else {
        name.starts_with(prefix)
    }
}

fn should_skip(name: &str) -> bool {
    name_eq(name, ".mukade-plugin-writer.lock")
        || name_eq(name, ".muro-plugin-writer.lock")
        || name_eq(name, ".remote-plugin-install-staging")
        || name_eq(name, ".git")
        || name_starts_with(name, ".tmp")
        || name_starts_with(name, ".install-")
}

fn is_watched_subdir(name: &str) -> bool {
    WATCHED_SUBDIRS.iter().any(|subdir| name_eq(name, subdir))
}

fn subdir_depth(name: &str) -> u8 {
    if name_eq(name, "plugins") {
        // plugins -> cache -> <marketplace> -> <plugin> -> <version> -> direct files
        5
    } else if name_eq(name, "cache") {
        // cache -> <marketplace> -> <plugin> -> <version> -> direct files
        4
    } else if name_eq(name, "marketplaces") {
        // marketplaces -> <marketplace> -> direct files
        2
    } else if name_eq(name, "skills")
        || name_eq(name, "extensions")
        || name_eq(name, "node_modules")
    {
        // skills/extensions/node_modules -> <pkg or @scope/pkg> -> direct files
        2
    } else {
        0
    }
}

fn session_database(name: &str) -> bool {
    matches!(
        Path::new(name).extension().and_then(|ext| ext.to_str()),
        Some("sqlite" | "sqlite-wal" | "sqlite-shm" | "sqlite-journal")
    )
}

fn hash_meta(meta: &fs::Metadata, hasher: &mut DefaultHasher) {
    meta.is_dir().hash(hasher);
    meta.len().hash(hasher);
    let nanos = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0_u128, |d| d.as_nanos());
    nanos.hash(hasher);
    if let Ok(created) = meta.created() {
        created.hash(hasher);
    }
}

/// Hashes a harness root or tracked project file. When `only` is provided, probes those exact
/// relative paths directly instead of scanning all root session files every poll cycle.
fn hash_root(path: &Path, hasher: &mut DefaultHasher, only: Option<&[&str]>) {
    let Ok(meta) = fs::metadata(path) else {
        0_u8.hash(hasher);
        return;
    };
    if !meta.is_dir() {
        1_u8.hash(hasher);
        hash_meta(&meta, hasher);
        return;
    }
    2_u8.hash(hasher);
    if let Some(entries) = only {
        let mut sorted: Vec<&str> = entries.to_vec();
        sorted.sort_unstable();
        for rel in sorted {
            rel.hash(hasher);
            let child = path.join(rel);
            let Ok(child_meta) = fs::symlink_metadata(&child) else {
                0_u8.hash(hasher);
                continue;
            };
            if child_meta.file_type().is_symlink() || !child_meta.is_dir() {
                hash_meta(&child_meta, hasher);
                continue;
            }
            let leaf = Path::new(rel)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(rel);
            let depth = subdir_depth(leaf);
            if depth > 0 {
                hash_dir(&child, hasher, depth, false, name_eq(leaf, "plugins"));
            } else {
                hash_meta(&child_meta, hasher);
            }
        }
        return;
    }
    hash_dir(path, hasher, 1, true, false);
}

fn hash_dir(
    path: &Path,
    hasher: &mut DefaultHasher,
    depth: u8,
    root_level: bool,
    plugins_dir: bool,
) {
    // Hash filtered children so lock files, staging directories, and session databases do not trigger rescans.
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut names: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (!should_skip(&name) && !(root_level && session_database(&name)))
                .then(|| (name, entry.path()))
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, child) in names {
        name.hash(hasher);
        let Ok(child_meta) = fs::symlink_metadata(&child) else {
            continue;
        };
        if child_meta.file_type().is_symlink() || !child_meta.is_dir() {
            hash_meta(&child_meta, hasher);
            continue;
        }
        let next_depth = if root_level && is_watched_subdir(&name) {
            subdir_depth(&name)
        } else if plugins_dir {
            // Inside `plugins/`, descend into `cache`, `marketplaces`, and direct plugin directories
            // (Pi, OpenCode, Hermes, DeepSeek, Antigravity), never runtime `data/`.
            if name_eq(&name, "cache") || name_eq(&name, "marketplaces") {
                depth.saturating_sub(1)
            } else if !name_eq(&name, "data") {
                depth.saturating_sub(1).min(2)
            } else {
                0
            }
        } else {
            depth.saturating_sub(1)
        };
        if next_depth > 0 {
            hash_dir(&child, hasher, next_depth, false, name_eq(&name, "plugins"));
        } else {
            hash_meta(&child_meta, hasher);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fingerprint_tracks_direct_plugin_subdirs_and_node_modules_but_ignores_plugins_data() {
        let pi_root = tempfile::tempdir().unwrap();
        let plugin_skill = pi_root.path().join("plugins/alpha/SKILL.md");
        let runtime_data = pi_root.path().join("plugins/data/state.json");
        fs::create_dir_all(plugin_skill.parent().unwrap()).unwrap();
        fs::create_dir_all(runtime_data.parent().unwrap()).unwrap();
        fs::write(&plugin_skill, "v1").unwrap();
        fs::write(&runtime_data, "{\"turn\":1}").unwrap();

        let pi_reg = json!({
            "targets": [{
                "enabled": true,
                "harness": "pi",
                "root": pi_root.path().to_str().unwrap(),
            }]
        });
        let base = fingerprint_harnesses(&pi_reg);

        fs::write(&runtime_data, "{\"turn\":2,\"extra\":\"ignored\"}").unwrap();
        assert_eq!(fingerprint_harnesses(&pi_reg), base);

        fs::write(&plugin_skill, "version-two-longer").unwrap();
        assert_ne!(fingerprint_harnesses(&pi_reg), base);

        let dsh_root = tempfile::tempdir().unwrap();
        let dsh_mod = dsh_root
            .path()
            .join("profiles/tui/node_modules/demo-plugin/index.js");
        fs::create_dir_all(dsh_mod.parent().unwrap()).unwrap();
        fs::write(&dsh_mod, "export default 1;").unwrap();
        let dsh_reg = json!({
            "targets": [{
                "enabled": true,
                "harness": "deepseek",
                "root": dsh_root.path().to_str().unwrap(),
            }]
        });
        let dsh_before = fingerprint_harnesses(&dsh_reg);
        fs::write(&dsh_mod, "export default 2222;").unwrap();
        assert_ne!(fingerprint_harnesses(&dsh_reg), dsh_before);
    }
}
