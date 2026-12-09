//! Resolve a path a command was handed (`--root`, `--dest-root`) to one installation.

use super::scan::{DEFAULT_SCAN_DEPTH, Installation, scan_installations};
use crate::model::HarnessId;
use std::path::Path;

/// What a path handed to a command names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    /// A store, or a folder that holds exactly one installation.
    One(Installation),
    /// Nothing recognized: the path itself, nor anything below it.
    Nothing,
    /// More than one candidate: the caller must name the harness or one of the stores.
    Several(Vec<Installation>),
    /// The path is a Vago portable copy (or legacy Mukade sandbox) that cannot be used as
    /// requested: its marker is incompatible/corrupt, or it belongs to another harness.
    Refused(String),
}

/// The installation `path` names, of `harness` when one is given. A Vago portable marker at `path`
/// wins first (and refuses a mismatched harness or incompatible marker rather than falling back to
/// the folder as a raw store); otherwise the path itself as a store wins, even when other
/// installations sit below it. Otherwise the path is scanned and must hold exactly one
/// installation.
pub fn locate_installation(path: &Path, harness: Option<HarnessId>) -> Located {
    match super::portable::probe_portable(path) {
        super::portable::PortableProbe::Found(portable) => {
            return match harness {
                Some(wanted) if portable.harness != wanted => Located::Refused(format!(
                    "{} is a {} portable copy, not {}",
                    path.display(),
                    portable.harness.as_str(),
                    wanted.as_str(),
                )),
                _ => Located::One(portable),
            };
        }
        super::portable::PortableProbe::Incompatible(reason) => {
            return Located::Refused(format!("cannot use portable copy: {reason}"));
        }
        super::portable::PortableProbe::Absent => {}
    }
    let of_harness = |depth: usize| -> Vec<Installation> {
        scan_installations(path, depth)
            .installations
            .into_iter()
            .filter(|found| harness.is_none_or(|harness| found.harness == harness))
            .collect()
    };
    let mut found = of_harness(0);
    if found.is_empty() {
        found = of_harness(DEFAULT_SCAN_DEPTH);
    }
    match found.len() {
        0 => Located::Nothing,
        1 => Located::One(found.remove(0)),
        _ => Located::Several(found),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::tests::{scratch, touch};

    fn claude_store(dir: &Path) {
        touch(
            &dir.join("projects/C--work/0c1d2e3f-0000-4000-8000-000000000003.jsonl"),
            b"{}\n",
        );
    }

    #[test]
    fn a_store_names_itself_even_with_installations_below_it() {
        let root = scratch("locate-self");
        claude_store(&root);
        claude_store(&root.join("nested/.claude"));
        match locate_installation(&root, None) {
            Located::One(found) => assert_eq!(found.store, root.to_path_buf()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_folder_names_the_only_installation_below_it() {
        let root = scratch("locate-below");
        claude_store(&root.join("home/.claude"));
        match locate_installation(&root, Some(HarnessId::ClaudeCode)) {
            Located::One(found) => assert_eq!(found.store, root.join("home/.claude")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn several_installations_are_reported_and_a_harness_narrows_them() {
        let root = scratch("locate-several");
        claude_store(&root.join("a/.claude"));
        claude_store(&root.join("b/.claude"));
        touch(
            &root.join("c/.pi/agent/models.json"),
            br#"{"providers":{}}"#,
        );
        assert!(matches!(
            locate_installation(&root, Some(HarnessId::ClaudeCode)),
            Located::Several(found) if found.len() == 2
        ));
        assert!(matches!(
            locate_installation(&root, Some(HarnessId::Pi)),
            Located::One(_)
        ));
        assert_eq!(
            locate_installation(&root, Some(HarnessId::Codex)),
            Located::Nothing
        );
    }

    #[test]
    fn a_vago_portable_folder_locates_its_store_and_launcher() {
        let root = scratch("locate-portable");
        std::fs::create_dir_all(root.join("home")).unwrap();
        let launcher_name = if cfg!(windows) {
            "claude.exe"
        } else {
            "claude"
        };
        let launcher = root.join(launcher_name);
        std::fs::write(&launcher, b"launcher").unwrap();
        let marker = serde_json::json!({
            "schema": "vago.portable/1",
            "requires": ["env"],
            "harness": "claude_code",
            "name": "claude-box",
            "home": "home",
            "program": { "source": "npm", "current": "2.1.340" },
            "env": { "CLAUDE_CONFIG_DIR": { "home": "." } }
        });
        std::fs::write(
            root.join(vago_core::marker::MARKER_FILE),
            marker.to_string(),
        )
        .unwrap();

        let canonical = vago_core::marker::canonicalize_clean(&root);
        match locate_installation(&root, None) {
            Located::One(found) => {
                assert_eq!(found.harness, HarnessId::ClaudeCode);
                assert_eq!(found.store, canonical.join("home"));
                assert_eq!(
                    found.exe,
                    Some(vago_core::marker::canonicalize_clean(&launcher))
                );
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            locate_installation(&root, Some(HarnessId::Codex)),
            Located::Refused(msg) if msg.contains("claude_code") && msg.contains("codex")
        ));
    }

    #[test]
    fn a_future_requires_portable_marker_is_refused_without_descending() {
        let root = scratch("locate-future-portable");
        claude_store(&root.join("home"));
        std::fs::write(
            root.join(vago_core::marker::MARKER_FILE),
            r#"{"schema":"vago.portable/1","requires":["future_cap"],"harness":"claude_code","name":"future","home":"home","program":{"source":"npm","current":"3.0.0"}}"#,
        )
        .unwrap();

        assert!(matches!(
            locate_installation(&root, None),
            Located::Refused(msg) if msg.contains("future_cap")
        ));
        assert!(matches!(
            locate_installation(&root, Some(HarnessId::ClaudeCode)),
            Located::Refused(msg) if msg.contains("future_cap")
        ));
    }
}
