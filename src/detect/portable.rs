//! Recognize Vago portable folders (`vago-portable.json`) and legacy Mukade sandboxes via
//! `vago-core`, mapping their marker metadata to a Mukade [`Installation`].

use super::scan::Installation;
use crate::model::HarnessId;
use std::path::{Path, PathBuf};
use vago_core::marker::{MARKER_FILE, PortableCopy, read_any_portable};

/// How many ancestor directories above a store to inspect for an enclosing portable folder
/// (matching `engine::SEARCH_LEVELS` for layouts like `<portable>/home/.pi/agent` and
/// `<portable>/home/share/opencode/opencode.db`).
const PORTABLE_ANCESTOR_LEVELS: usize = 3;

/// If `dir` is a Vago portable folder (`vago-portable.json`) or a legacy Mukade sandbox recognized
/// by `vago-core`, return the [`Installation`] it describes: its store path from the marker's
/// environment variables (or home) and its launcher as `exe`.
pub(super) fn portable_installation(dir: &Path) -> Option<Installation> {
    let copy = read_any_portable(dir, crate::catalog::platform())?;
    installation_from_portable(copy)
}

/// When `store` sits inside an enclosing Vago portable folder or legacy Mukade sandbox for
/// `harness`, return that copy's launcher executable if present on disk.
pub(super) fn portable_engine_for_store(harness: HarnessId, store: &Path) -> Option<PathBuf> {
    let start = if store.is_file() || crate::catalog::store_is_file(harness) {
        store.parent()?
    } else {
        store
    };
    start
        .ancestors()
        .take(PORTABLE_ANCESTOR_LEVELS + 1)
        .find_map(|dir| {
            let found = portable_installation(dir)?;
            (found.harness == harness).then_some(found.exe).flatten()
        })
}

fn installation_from_portable(copy: PortableCopy) -> Option<Installation> {
    let harness: HarnessId = copy.harness.parse().ok()?;
    let store = store_for_portable(harness, &copy);
    let exe = copy.launcher.is_file().then_some(copy.launcher);
    let evidence = if copy.origin == "vago_portable" {
        vec![format!("{MARKER_FILE} (Vago portable copy: {})", copy.name)]
    } else {
        vec![format!("Mukade sandbox ({})", copy.name)]
    };
    Some(Installation {
        harness,
        store,
        exe,
        evidence,
    })
}

/// Resolve the harness's session store path inside a portable copy:
/// 1. the harness's own store variable from the marker's resolved environment (when the variable
///    belongs to the harness rather than Mukade);
/// 2. the catalog's store default expanded against the marker's resolved `XDG_*` / `HOME`
///    variables (handles OpenCode's `XDG_DATA_HOME` -> `<dir>/opencode/opencode.db` and
///    Antigravity's `HOME` -> `<dir>/.gemini/antigravity-cli`);
/// 3. otherwise the marker's `home`, appending the catalog's database filename for file-backed
///    stores (such as an OpenCode legacy sandbox whose database does not exist yet).
fn store_for_portable(harness: HarnessId, copy: &PortableCopy) -> PathBuf {
    let entry = crate::catalog::entry(harness);
    if !entry.store.env_is_mukades_own
        && let Some(explicit) = copy.env.get(entry.store.env.as_str())
        && !explicit.is_empty()
    {
        return PathBuf::from(explicit);
    }
    let vars = crate::catalog::Vars {
        home: copy
            .env
            .get("USERPROFILE")
            .or_else(|| copy.env.get("HOME"))
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
        app_data: copy
            .env
            .get("APPDATA")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
        local_app_data: copy
            .env
            .get("LOCALAPPDATA")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
        xdg_data_home: copy
            .env
            .get("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
        xdg_config_home: copy
            .env
            .get("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
    };
    if let Some(store) = crate::catalog::store_default_with(harness, &vars) {
        return store;
    }
    if entry.store.root_is_a_file
        && !copy.home.is_file()
        && let Some(file_name) = Path::new(&entry.store.default).file_name()
    {
        return copy.home.join(file_name);
    }
    copy.home.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::tests::{scratch, touch};
    use vago_core::marker::canonicalize_clean;

    fn write_claude_portable(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir.join("home")).unwrap();
        let launcher_name = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        let launcher = dir.join(launcher_name);
        std::fs::write(&launcher, b"launcher").unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env", "unset", "guards"],
            "harness": "claude_code",
            "name": "claude-work",
            "home": "home",
            "program": {
                "source": "npm",
                "package": "@anthropic-ai/claude-code",
                "current": "2.1.340",
                "versions": {
                    "2.1.340": { "argv": ["versions/2.1.340/claude"] }
                }
            },
            "env": {
                "CLAUDE_CONFIG_DIR": { "home": "." }
            }
        });
        std::fs::write(dir.join(MARKER_FILE), marker.to_string()).unwrap();
        launcher
    }

    #[test]
    fn vago_portable_marker_resolves_store_and_launcher_without_sessions() {
        let dir = scratch("portable-claude");
        let box_dir = dir.join("claude-work");
        let launcher = write_claude_portable(&box_dir);
        let canonical = canonicalize_clean(&box_dir);

        let found = portable_installation(&box_dir).expect("portable copy is recognized");
        assert_eq!(found.harness, HarnessId::ClaudeCode);
        assert_eq!(found.store, canonical.join("home"));
        assert_eq!(found.exe, Some(canonicalize_clean(&launcher)));
        assert!(
            found
                .evidence
                .iter()
                .any(|item| item.contains("vago-portable.json"))
        );
    }

    #[test]
    fn vago_portable_opencode_resolves_opencode_db_from_xdg_data_home() {
        let dir = scratch("portable-opencode");
        let box_dir = dir.join("oc-box");
        std::fs::create_dir_all(box_dir.join("home").join("share").join("opencode")).unwrap();
        let launcher_name = if cfg!(windows) {
            "opencode.exe"
        } else {
            "opencode"
        };
        let launcher = box_dir.join(launcher_name);
        std::fs::write(&launcher, b"launcher").unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env"],
            "harness": "opencode",
            "name": "oc-box",
            "home": "home",
            "program": {
                "source": "npm",
                "package": "@opencode/cli",
                "current": "2.4.2"
            },
            "env": {
                "XDG_DATA_HOME": { "home": "share" },
                "XDG_CONFIG_HOME": { "home": "config" }
            }
        });
        std::fs::write(box_dir.join(MARKER_FILE), marker.to_string()).unwrap();

        let canonical = canonicalize_clean(&box_dir);
        let found = portable_installation(&box_dir).expect("opencode portable is recognized");
        assert_eq!(found.harness, HarnessId::OpenCode);
        assert_eq!(
            found.store,
            canonical
                .join("home")
                .join("share")
                .join("opencode")
                .join("opencode.db")
        );
        assert_eq!(found.exe, Some(canonicalize_clean(&launcher)));
    }

    #[test]
    fn legacy_mukade_sandbox_is_recognized_even_before_first_session() {
        let dir = scratch("portable-legacy-sandbox");
        let box_dir = dir.join("claude_code-try");
        touch(
            &box_dir.join("app/node_modules/@anthropic-ai/claude-code/package.json"),
            br#"{"name":"@anthropic-ai/claude-code","version":"2.1.332"}"#,
        );
        std::fs::create_dir_all(box_dir.join("home/.claude/projects")).unwrap();
        let launcher = box_dir.join(if cfg!(windows) {
            "claude.cmd"
        } else {
            "claude"
        });
        std::fs::write(
            &launcher,
            "# A sandboxed Claude Code, installed by Mukade\nCLAUDE_CONFIG_DIR=home/.claude\n",
        )
        .unwrap();

        let canonical = canonicalize_clean(&box_dir);
        let found = portable_installation(&box_dir).expect("legacy sandbox is recognized");
        assert_eq!(found.harness, HarnessId::ClaudeCode);
        assert_eq!(found.store, canonical.join("home").join(".claude"));
        assert_eq!(found.exe, Some(canonicalize_clean(&launcher)));
    }

    #[test]
    fn portable_engine_is_found_when_pointing_directly_at_store_inside_portable() {
        let dir = scratch("portable-engine");
        let box_dir = dir.join("claude-work");
        let launcher = write_claude_portable(&box_dir);

        let found = portable_engine_for_store(HarnessId::ClaudeCode, &box_dir.join("home"));
        assert_eq!(found, Some(canonicalize_clean(&launcher)));
        assert_eq!(
            portable_engine_for_store(HarnessId::Codex, &box_dir.join("home")),
            None
        );
    }

    #[test]
    fn corrupt_or_unsupported_marker_is_ignored_cleanly() {
        let dir = scratch("portable-bad-marker");
        std::fs::write(
            dir.join(MARKER_FILE),
            r#"{"schema":"vago.portable/1","requires":["future_cap"],"harness":"claude_code","name":"x","home":"home","program":{"source":"npm","current":"1.0.0"}}"#,
        )
        .unwrap();
        assert!(portable_installation(&dir).is_none());
    }
}
