//! Recognize Vago portable folders (`vago-portable.json`) and legacy Mukade sandboxes via
//! `vago-core`, mapping their marker metadata to a Mukade [`Installation`].

use super::scan::Installation;
use crate::model::HarnessId;
use std::path::{Path, PathBuf};
use vago_core::marker::{MARKER_FILE, PortableCopy, canonicalize_clean, inspect_any_portable};

/// How many ancestor directories above a store to inspect for an enclosing portable folder
/// (matching `engine::SEARCH_LEVELS` for layouts like `<portable>/home/.pi/agent` and
/// `<portable>/home/share/opencode/opencode.db`).
const PORTABLE_ANCESTOR_LEVELS: usize = 3;

/// Result of inspecting a folder for a Vago portable marker (`vago-portable.json`) or legacy
/// Mukade sandbox.
pub(super) enum PortableProbe {
    /// A valid Vago portable copy or legacy Mukade sandbox.
    Found(Installation),
    /// A `vago-portable.json` is present but corrupt, unsupported (`requires` / schema), or names
    /// an unknown harness: callers must not descend into its `home/` or attach its launcher.
    Incompatible(String),
    /// Neither a Vago portable marker nor a legacy Mukade sandbox.
    Absent,
}

/// Result of looking up an enclosing portable copy's launcher for a store path.
pub(super) enum PortableEngine {
    /// An enclosing portable copy claimed `store` (or rejected it as incompatible): use the
    /// resolved launcher (`None` when missing or incompatible) without falling back to
    /// `beside_store`.
    Resolved(Option<PathBuf>),
    /// No enclosing portable copy claimed `store`: fall back to `beside_store`.
    Absent,
}

/// Compare two paths after canonicalizing their existing ancestors (and ignoring ASCII case and
/// slash direction on Windows), so canonicalized `vago-core` paths match raw user or env paths.
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    fn key(path: &Path) -> String {
        let clean = canonicalize_clean(path);
        let text = clean.to_string_lossy();
        if cfg!(windows) {
            text.replace('/', "\\")
                .trim_end_matches('\\')
                .to_ascii_lowercase()
        } else if text == "/" {
            "/".to_string()
        } else {
            text.trim_end_matches('/').to_string()
        }
    }
    key(a) == key(b)
}

/// Inspect `dir` as a Vago portable folder (`vago-portable.json`) or a legacy Mukade sandbox
/// recognized by `vago-core`, preserving marker errors so callers never bypass `requires` guards.
pub(super) fn probe_portable(dir: &Path) -> PortableProbe {
    match inspect_any_portable(dir, crate::catalog::platform()) {
        Some(Ok(copy)) => {
            let harness: HarnessId = match copy.harness.parse() {
                Ok(harness) => harness,
                Err(_) => {
                    return PortableProbe::Incompatible(format!(
                        "{}: unknown harness {:?}",
                        dir.join(MARKER_FILE).display(),
                        copy.harness
                    ));
                }
            };
            PortableProbe::Found(installation_from_portable(harness, copy))
        }
        Some(Err(err)) => {
            PortableProbe::Incompatible(format!("{}: {err}", dir.join(MARKER_FILE).display()))
        }
        None => PortableProbe::Absent,
    }
}

/// When `store` is the store of an enclosing Vago portable folder or legacy Mukade sandbox for
/// `harness`, return that copy's launcher executable (or `Resolved(None)` when missing or when an
/// enclosing portable marker is incompatible).
pub(super) fn portable_engine_for_store(harness: HarnessId, store: &Path) -> PortableEngine {
    let start = if store.is_file() || crate::catalog::store_is_file(harness) {
        match store.parent() {
            Some(parent) => parent,
            None => return PortableEngine::Absent,
        }
    } else {
        store
    };
    for dir in start.ancestors().take(PORTABLE_ANCESTOR_LEVELS + 1) {
        match probe_portable(dir) {
            PortableProbe::Found(found) => {
                if found.harness == harness && same_path(&found.store, store) {
                    return PortableEngine::Resolved(found.exe);
                }
            }
            PortableProbe::Incompatible(_) => return PortableEngine::Resolved(None),
            PortableProbe::Absent => {}
        }
    }
    PortableEngine::Absent
}

fn installation_from_portable(harness: HarnessId, copy: PortableCopy) -> Installation {
    let store = store_for_portable(harness, &copy);
    let root = copy.folder;
    let launcher = copy.launcher;
    let exe = launcher.is_file().then(|| launcher.clone());
    let mut evidence = if copy.origin == "vago_portable" {
        vec![format!("{MARKER_FILE} (Vago portable copy: {})", copy.name)]
    } else {
        vec![format!("Mukade sandbox ({})", copy.name)]
    };
    if exe.is_none() {
        evidence.push(format!("portable launcher missing: {}", launcher.display()));
    }
    Installation {
        harness,
        store,
        root: Some(root),
        exe,
        evidence,
    }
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

    fn portable_installation(dir: &Path) -> Option<Installation> {
        match probe_portable(dir) {
            PortableProbe::Found(found) => Some(found),
            PortableProbe::Incompatible(_) | PortableProbe::Absent => None,
        }
    }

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

    fn write_opencode_portable(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir.join("home").join("share").join("opencode")).unwrap();
        let launcher_name = if cfg!(windows) {
            "opencode.exe"
        } else {
            "opencode"
        };
        let launcher = dir.join(launcher_name);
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
        assert_eq!(found.root, Some(canonical));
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
        let launcher = write_opencode_portable(&box_dir);

        let canonical = canonicalize_clean(&box_dir);
        let found = portable_installation(&box_dir).expect("opencode portable is recognized");
        assert_eq!(found.harness, HarnessId::OpenCode);
        assert_eq!(found.root, Some(canonical.clone()));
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
    fn vago_portable_antigravity_resolves_store_from_home_env() {
        let dir = scratch("portable-agy");
        let box_dir = dir.join("agy-box");
        std::fs::create_dir_all(box_dir.join("home")).unwrap();
        let launcher_name = if cfg!(windows) { "agy.exe" } else { "agy" };
        let launcher = box_dir.join(launcher_name);
        std::fs::write(&launcher, b"launcher").unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env"],
            "harness": "antigravity",
            "name": "agy-box",
            "home": "home",
            "program": { "source": "manifest", "current": "1.6.0" },
            "env": {
                "HOME": { "home": "." },
                "USERPROFILE": { "home": "." }
            }
        });
        std::fs::write(box_dir.join(MARKER_FILE), marker.to_string()).unwrap();

        let canonical = canonicalize_clean(&box_dir);
        let found = portable_installation(&box_dir).expect("antigravity portable is recognized");
        assert_eq!(found.harness, HarnessId::Antigravity);
        assert_eq!(
            found.store,
            canonical
                .join("home")
                .join(".gemini")
                .join("antigravity-cli")
        );
        assert_eq!(found.exe, Some(canonicalize_clean(&launcher)));
    }

    #[test]
    fn a_marker_of_a_harness_only_mukade_knows_is_recognized() {
        // vago's catalog has no IDE store; its scan refuses such a marker, Mukade reads it.
        let box_dir = scratch("portable-copilot").join("copilot-box");
        std::fs::create_dir_all(box_dir.join("home")).unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "harness": "vscode_copilot",
            "name": "copilot-box",
            "home": "home",
            "program": { "source": "manifest", "current": "1.0.0" }
        });
        std::fs::write(box_dir.join(MARKER_FILE), marker.to_string()).unwrap();

        let found = portable_installation(&box_dir).expect("the copy is recognized");
        assert_eq!(found.harness, HarnessId::VsCodeCopilot);
        assert_eq!(found.root, Some(canonicalize_clean(&box_dir)));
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
        assert_eq!(found.root, Some(canonical));
        assert_eq!(found.exe, Some(canonicalize_clean(&launcher)));
    }

    #[test]
    fn legacy_mukade_opencode_sandbox_appends_opencode_db() {
        let dir = scratch("portable-legacy-opencode");
        let box_dir = dir.join("opencode-try");
        touch(
            &box_dir.join("app/node_modules/@opencode/cli/package.json"),
            br#"{"name":"@opencode/cli","version":"2.4.2"}"#,
        );
        std::fs::create_dir_all(box_dir.join("home/share/opencode")).unwrap();
        let launcher = box_dir.join(if cfg!(windows) {
            "opencode.cmd"
        } else {
            "opencode"
        });
        std::fs::write(
            &launcher,
            "# A sandboxed OpenCode, installed by Mukade\nXDG_DATA_HOME=home/share\n",
        )
        .unwrap();

        let canonical = canonicalize_clean(&box_dir);
        let found = portable_installation(&box_dir).expect("legacy opencode sandbox is recognized");
        assert_eq!(found.harness, HarnessId::OpenCode);
        assert_eq!(
            found.store,
            canonical
                .join("home")
                .join("share")
                .join("opencode")
                .join("opencode.db")
        );
        assert_eq!(found.root, Some(canonical));
        assert_eq!(found.exe, Some(canonicalize_clean(&launcher)));
    }

    #[test]
    fn missing_portable_launcher_sets_exe_none_and_records_evidence() {
        let dir = scratch("portable-missing-launcher");
        let box_dir = dir.join("claude-no-exe");
        std::fs::create_dir_all(box_dir.join("home")).unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env"],
            "harness": "claude_code",
            "name": "claude-no-exe",
            "home": "home",
            "program": { "source": "npm", "current": "2.1.340" },
            "env": { "CLAUDE_CONFIG_DIR": { "home": "." } }
        });
        std::fs::write(box_dir.join(MARKER_FILE), marker.to_string()).unwrap();

        let found = portable_installation(&box_dir).expect("marker is recognized");
        assert_eq!(found.exe, None);
        assert!(
            found
                .evidence
                .iter()
                .any(|item| item.contains("portable launcher missing"))
        );
    }

    #[test]
    fn portable_engine_is_found_when_pointing_directly_at_store_inside_portable() {
        let dir = scratch("portable-engine");
        let box_dir = dir.join("claude-work");
        let launcher = write_claude_portable(&box_dir);

        assert!(matches!(
            portable_engine_for_store(HarnessId::ClaudeCode, &box_dir.join("home")),
            PortableEngine::Resolved(Some(path)) if path == canonicalize_clean(&launcher)
        ));
        assert!(matches!(
            portable_engine_for_store(HarnessId::Codex, &box_dir.join("home")),
            PortableEngine::Absent
        ));
        // A separate nested store inside the portable folder must not inherit the portable launcher.
        assert!(matches!(
            portable_engine_for_store(HarnessId::ClaudeCode, &box_dir.join("backup/.claude")),
            PortableEngine::Absent
        ));
    }

    #[test]
    fn portable_engine_finds_opencode_three_levels_up_and_blocks_incompatible_markers() {
        let dir = scratch("portable-engine-opencode");
        let oc_box = dir.join("oc-box");
        let launcher = write_opencode_portable(&oc_box);
        let db = oc_box.join("home/share/opencode/opencode.db");
        assert_eq!(
            crate::detect::engine_beside_store(HarnessId::OpenCode, &db),
            Some(canonicalize_clean(&launcher))
        );

        let bad_box = dir.join("future-claude");
        std::fs::create_dir_all(bad_box.join("home")).unwrap();
        let bad_launcher = bad_box.join(if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        });
        std::fs::write(&bad_launcher, b"launcher").unwrap();
        std::fs::write(
            bad_box.join(MARKER_FILE),
            r#"{"schema":"vago.portable/1","requires":["future_cap"],"harness":"claude_code","name":"x","home":"home","program":{"source":"npm","current":"1.0.0"}}"#,
        )
        .unwrap();
        assert_eq!(
            crate::detect::engine_beside_store(HarnessId::ClaudeCode, &bad_box.join("home")),
            None
        );
    }

    #[test]
    fn corrupt_or_unsupported_marker_is_reported_as_incompatible() {
        let dir = scratch("portable-bad-marker");
        std::fs::write(
            dir.join(MARKER_FILE),
            r#"{"schema":"vago.portable/1","requires":["future_cap"],"harness":"claude_code","name":"x","home":"home","program":{"source":"npm","current":"1.0.0"}}"#,
        )
        .unwrap();
        assert!(matches!(
            probe_portable(&dir),
            PortableProbe::Incompatible(msg) if msg.contains("future_cap")
        ));
    }
}
