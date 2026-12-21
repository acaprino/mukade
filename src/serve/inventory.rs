//! The harnesses page: each harness's binary as the window would run it (and where it came from),
//! its version and its standard store; and the folders a system scan reads. Read only: finding an
//! installation is `crate::detect`'s job (ADR-0001), the scan itself is `locations::scan_folders`.

use crate::catalog;
use crate::exe::{self, Source};
use crate::model::HarnessId;
use crate::roots::StoreRoots;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HarnessView {
    pub id: &'static str,
    pub display: String,
    /// `configured` (a variable or a flag names it), `unusable` (a variable or a flag names a file
    /// that is not there), `installed` (on PATH or at the catalog's location) or `missing`.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary: Option<String>,
    /// `binary` with its links followed, as the finder names a copy's program (`vago list`), when
    /// that is another path: a PATH entry is often a link (Claude's installer, npm, Homebrew).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_binary: Option<String>,
    /// Where the binary came from: `PATH`, the catalog's location, the variable or flag naming it.
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The standard store, as this process's variables or the catalog name it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
    pub store_exists: bool,
    /// The variable that names a custom binary.
    pub binary_env: String,
    /// The variable that names the store.
    pub store_env: String,
    /// Whether mukade writes it: a hop or an import can land there.
    pub destination: bool,
    /// Can answer a reviewed excerpt without tools or continuing the original session.
    pub ask_session: bool,
}

/// Only adapters with ephemeral runs and complete tool exclusion qualify for the reader.
pub fn can_ask_session(harness: HarnessId) -> bool {
    let adapter = crate::harnesses::get(harness);
    adapter.can_ask()
        && adapter.can_ask_ephemeral()
        && matches!(
            adapter.no_tools(),
            crate::harnesses::NoTools::Supported { .. }
        )
}

/// Every harness, in the catalog's order. A version costs a `--version` the first time a binary
/// is seen; the library keeps it after that.
pub fn inventory(standard: &StoreRoots) -> Vec<HarnessView> {
    let cache = crate::cache::dir();
    HarnessId::ALL
        .into_iter()
        .map(|harness| {
            let entry = catalog::entry(harness);
            let adapter = crate::harnesses::get(harness);
            let (binary, source) = exe::resolve_source(harness, None);
            let absent = exe::named_but_absent(&binary, source);
            let found = source != Source::Name && !absent;
            let store = standard.root(harness).map(Path::to_path_buf);
            HarnessView {
                id: harness.as_str(),
                display: entry.display.clone(),
                status: status(source, absent),
                version: if found {
                    exe::version_of_in(&binary, cache.as_deref())
                } else {
                    None
                },
                source: match source {
                    Source::Override => entry.binary.flag.clone(),
                    Source::Env => entry.binary.env.clone(),
                    Source::Path => "PATH".to_string(),
                    Source::WellKnown => "the catalog's location".to_string(),
                    Source::Name => String::new(),
                },
                resolved_binary: found.then(|| resolved(&binary)).flatten(),
                binary: (found || absent).then_some(binary),
                store_exists: store.as_ref().is_some_and(|path| path.exists()),
                store: store.map(|path| path.display().to_string()),
                binary_env: entry.binary.env.clone(),
                store_env: catalog::store_env(harness).to_string(),
                destination: adapter.destination().is_some(),
                ask_session: found && can_ask_session(harness),
            }
        })
        .collect()
}

/// `binary` with its links followed, the way `vago` writes a copy's program; `None` when it is the
/// same path.
fn resolved(binary: &str) -> Option<String> {
    let real = vago_core::marker::canonicalize_clean(Path::new(binary))
        .to_string_lossy()
        .into_owned();
    (real != binary).then_some(real)
}

/// What the card says of a binary found by `source`; `absent` when a flag or a variable names a
/// file that is not there.
fn status(source: Source, absent: bool) -> &'static str {
    match source {
        _ if absent => "unusable",
        Source::Override | Source::Env => "configured",
        Source::Path | Source::WellKnown => "installed",
        Source::Name => "missing",
    }
}

/// Folders a system scan does not read: the system's own, and the recycle bin.
const SYSTEM_FOLDERS: [&str; 8] = [
    "windows",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "perflogs",
    "$windows.~bt",
    "$windows.~ws",
    "msocache",
];

/// The folders a system scan reads: the user's home, then every top-level folder of every drive
/// (the system's own left out). Each is walked by `crate::detect` with its depth and folder
/// budget, so a scan is bounded however large the disk.
pub fn system_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        roots.push(PathBuf::from(home));
    }
    for drive in drives() {
        let Ok(entries) = std::fs::read_dir(&drive) else {
            continue;
        };
        let mut folders: Vec<PathBuf> = entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .filter(|path| !skipped(path, &roots))
            .collect();
        folders.sort();
        roots.extend(folders);
    }
    roots
}

/// Whether a store found by a system scan sits inside a git checkout, below `root`: test homes and
/// fixtures live there, never a harness's own store.
pub fn in_checkout(store: &Path, root: &Path) -> bool {
    let store = vago_core::marker::canonicalize_clean(store);
    let root = vago_core::marker::canonicalize_clean(root);
    store
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(&root))
        .any(|dir| dir.join(".git").exists())
}

/// A drive's system folder, a folder already read through another root, or the home's parent
/// (`C:\Users` holds other people's homes).
fn skipped(path: &Path, roots: &[PathBuf]) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    SYSTEM_FOLDERS.contains(&name.as_str())
        || roots
            .iter()
            .any(|root| root.starts_with(path) || path.starts_with(root))
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDriveTypeW(root_path_name: *const u16) -> u32;
}

/// The fixed drives only. The type is asked without touching the drive: an empty card reader or
/// optical drive would otherwise answer with the system's "no disk" dialog.
#[cfg(windows)]
fn drives() -> Vec<PathBuf> {
    const DRIVE_FIXED: u32 = 3;
    (b'A'..=b'Z')
        .map(|letter| format!("{}:\\", letter as char))
        .filter(|root| {
            let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
            // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
            unsafe { GetDriveTypeW(wide.as_ptr()) == DRIVE_FIXED }
        })
        .map(PathBuf::from)
        .collect()
}

#[cfg(not(windows))]
fn drives() -> Vec<PathBuf> {
    // The root, and what is mounted under the usual places.
    let mut drives = vec![PathBuf::from("/")];
    for mounts in ["/mnt", "/media", "/Volumes"] {
        if let Ok(entries) = std::fs::read_dir(mounts) {
            drives.extend(entries.flatten().map(|entry| entry.path()));
        }
    }
    drives
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_harness_is_listed_once_with_its_variables() {
        let standard = StoreRoots::default();
        let list = inventory(&standard);
        assert_eq!(list.len(), HarnessId::ALL.len());
        for (view, harness) in list.iter().zip(HarnessId::ALL) {
            assert_eq!(view.id, harness.as_str());
            assert!(!view.binary_env.is_empty());
            assert!(!view.store_env.is_empty());
            assert_eq!(view.binary.is_some(), view.status != "missing");
        }
    }

    #[test]
    fn a_named_binary_that_is_not_there_is_unusable_not_configured() {
        assert_eq!(status(Source::Env, true), "unusable");
        assert_eq!(status(Source::Override, true), "unusable");
        assert_eq!(status(Source::Env, false), "configured");
        assert_eq!(status(Source::Path, false), "installed");
        assert_eq!(status(Source::WellKnown, false), "installed");
        assert_eq!(status(Source::Name, false), "missing");
    }

    #[cfg(unix)]
    #[test]
    fn a_binary_on_path_through_a_link_is_named_as_the_finder_names_it() {
        let scratch = crate::scratch::Scratch::new("resolved-binary");
        let real = scratch.join("versions").join("claude");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "").unwrap();
        let link = scratch.join("bin").join("claude");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let canonical = vago_core::marker::canonicalize_clean(&real)
            .to_string_lossy()
            .into_owned();
        assert_eq!(resolved(&link.to_string_lossy()), Some(canonical.clone()));
        assert_eq!(resolved(&canonical), None);
    }

    #[test]
    fn a_store_inside_a_git_checkout_is_not_an_installation() {
        let scratch = crate::scratch::Scratch::new("checkout");
        let repo = scratch.join("work").join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let store = repo.join("fixtures").join(".claude");
        std::fs::create_dir_all(&store).unwrap();
        assert!(in_checkout(&store, &scratch.join("work")));
        let portable = scratch.join("work").join("apps").join(".claude");
        std::fs::create_dir_all(&portable).unwrap();
        assert!(!in_checkout(&portable, &scratch.join("work")));
    }

    #[test]
    fn in_checkout_matches_canonical_store_against_non_canonical_root() {
        let scratch = crate::scratch::Scratch::new("checkout-canon");
        let work = scratch.join("work");
        let repo = work.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let store = repo.join("fixtures").join(".claude");
        std::fs::create_dir_all(&store).unwrap();
        let canonical_store = vago_core::marker::canonicalize_clean(&store);
        assert!(in_checkout(&canonical_store, &work.join(".")));
        #[cfg(unix)]
        {
            let link = scratch.join("work-link");
            std::os::unix::fs::symlink(&work, &link).unwrap();
            assert!(in_checkout(&canonical_store, &link));
        }
    }

    #[test]
    fn a_system_folder_and_a_folder_read_through_another_root_are_skipped() {
        let home = PathBuf::from("C:/Users/me");
        assert!(skipped(
            Path::new("C:/Windows"),
            std::slice::from_ref(&home)
        ));
        assert!(skipped(Path::new("C:/Users"), std::slice::from_ref(&home)));
        assert!(!skipped(
            Path::new("D:/Software"),
            std::slice::from_ref(&home)
        ));
    }
}
