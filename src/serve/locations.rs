//! Where the app finds sessions: each harness's standard store, and the installations a scan found
//! (portable or custom ones, with the engine kept beside each store).
//!
//! A location only carries what the library reported: recognizing an installation is
//! `crate::detect`'s job, never this module's (ADR-0001).

use crate::catalog;
use crate::detect::Installation;
use crate::exe;
use crate::model::HarnessId;
use crate::roots::StoreRoots;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// One place sessions live, with everything needed to read, resume and write there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub harness: HarnessId,
    /// What the installation column shows.
    pub label: String,
    /// The stores this location reads and writes: its own for its harness, the standard ones for
    /// the others.
    pub roots: StoreRoots,
    /// The installation's own executable; `None` means the harness's standard resolution.
    pub exe: Option<String>,
    /// The store a scan found; `None` for the harness's standard store.
    pub store: Option<PathBuf>,
}

impl Location {
    /// The executable that opens and writes this location's sessions.
    pub fn engine(&self) -> String {
        self.exe
            .clone()
            .unwrap_or_else(|| exe::resolve(self.harness, None))
    }

    /// What names this location to the interface: the harness for its standard store, the harness
    /// and the store for a scanned one.
    pub fn key(&self) -> String {
        match &self.store {
            None => self.harness.as_str().to_string(),
            Some(store) => format!("{}@{}", self.harness.as_str(), store.display()),
        }
    }

    pub fn is_destination(&self) -> bool {
        crate::harnesses::get(self.harness).destination().is_some()
    }
}

/// How an installation reaches the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstallationView {
    pub key: String,
    pub harness: &'static str,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
    /// Shown for a scanned installation, which names its own engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    pub scanned: bool,
    /// Whether mukade writes this harness: a hop or an import can land here.
    pub destination: bool,
    /// How many sessions its reader listed, when the list was read with the installations.
    pub count: usize,
    /// Recent project paths from the same inventory pass, without opening any transcripts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_folders: Vec<RecentFolder>,
    /// Why its store could not be listed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl From<&Location> for InstallationView {
    fn from(location: &Location) -> Self {
        Self {
            key: location.key(),
            harness: location.harness.as_str(),
            label: location.label.clone(),
            store: location
                .store
                .as_ref()
                .map(|store| store.display().to_string()),
            engine: location.store.as_ref().map(|_| {
                location
                    .exe
                    .clone()
                    .unwrap_or_else(|| "(standard resolution)".into())
            }),
            scanned: location.store.is_some(),
            destination: location.is_destination(),
            count: 0,
            recent_folders: Vec::new(),
            error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentFolder {
    pub cwd: String,
    pub at: i64,
    pub session: Option<RecentSession>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentSession {
    pub id: String,
    pub title: Option<String>,
    pub at: i64,
}

/// One entry per project, newest first. A store can have thousands of sessions in one folder.
pub fn recent_folders(listed: &[crate::reader::SessionInfo]) -> Vec<RecentFolder> {
    let mut latest = std::collections::HashMap::new();
    for row in listed {
        let Some(cwd) = row.cwd.as_deref().filter(|s| Path::new(s).is_absolute()) else {
            continue;
        };
        let at = row
            .updated
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map_or(0, |time| time.timestamp_millis());
        // An unavailable or hosted conversation can still identify a project. Keep the
        // latest readable session separately and never read a transcript to populate the grid.
        let (last_use, session) = latest.entry(cwd).or_insert((at, None));
        *last_use = at.max(*last_use);
        if row.unreadable.is_none()
            && !row.id.is_empty()
            && session.is_none_or(|(time, _)| at > time)
        {
            *session = Some((at, row));
        }
    }
    let mut sorted: Vec<_> = latest.into_iter().collect();
    sorted.sort_unstable_by_key(|&(cwd, (at, _))| (std::cmp::Reverse(at), cwd));
    sorted
        .into_iter()
        .take(20)
        .map(|(cwd, (at, session))| RecentFolder {
            cwd: cwd.to_owned(),
            at,
            session: session.map(|(at, row)| RecentSession {
                id: row.id.clone(),
                title: row.title.clone(),
                at,
            }),
        })
        .collect()
}

/// Every harness's standard store, in the catalog's order.
pub fn standard_locations(roots: &StoreRoots) -> Vec<Location> {
    HarnessId::ALL
        .into_iter()
        .map(|harness| Location {
            harness,
            label: catalog::entry(harness).display.clone(),
            roots: roots.clone(),
            exe: None,
            store: None,
        })
        .collect()
}

/// Append a location for each installation whose store is not already listed. Answers how many
/// were added.
pub fn add_installations(
    locations: &mut Vec<Location>,
    found: &[Installation],
    standard: &StoreRoots,
) -> usize {
    let mut added = 0;
    for installation in found {
        let listed = locations.iter().any(|location| {
            location.harness == installation.harness
                && location
                    .roots
                    .root(installation.harness)
                    .is_some_and(|existing| crate::detect::same_path(existing, &installation.store))
        });
        if listed {
            continue;
        }
        let mut roots = standard.clone();
        roots.set_root(installation.harness, &installation.store);
        locations.push(Location {
            harness: installation.harness,
            label: format!(
                "{} · {}",
                catalog::entry(installation.harness).display,
                installation_name(installation)
            ),
            roots,
            exe: installation
                .exe
                .as_ref()
                .map(|exe| exe.to_string_lossy().into_owned()),
            store: Some(installation.store.clone()),
        });
        added += 1;
    }
    added
}

/// What scanning one folder came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanNote {
    pub dir: String,
    pub added: usize,
    /// The scan hit its depth or folder budget before it had looked everywhere.
    pub stopped_early: bool,
}

/// Scan each folder (through `crate::detect`) and add the installations found.
pub fn scan_folders(
    locations: &mut Vec<Location>,
    folders: &[PathBuf],
    standard: &StoreRoots,
) -> Vec<ScanNote> {
    folders
        .iter()
        .map(|folder| {
            let scan = crate::detect::scan_installations(folder, crate::detect::DEFAULT_SCAN_DEPTH);
            ScanNote {
                dir: folder.display().to_string(),
                added: add_installations(locations, &scan.installations, standard),
                stopped_early: scan.truncated,
            }
        })
        .collect()
}

/// A short name for an installation: the folder that holds both its store and its engine (a
/// portable app's own folder), else the store's folder.
fn installation_name(installation: &Installation) -> String {
    let store_folder = if catalog::store_is_file(installation.harness) {
        installation.store.parent()
    } else {
        Some(installation.store.as_path())
    };
    let shared = installation.exe.as_deref().and_then(|exe| {
        exe.ancestors()
            .skip(1)
            .find(|ancestor| installation.store.starts_with(ancestor))
    });
    shared
        .or(store_folder)
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| installation.store.display().to_string())
}

/// Where a session at `source` can hop: every other location whose harness mukade writes, the same
/// harness elsewhere included (a Claude Code session into a portable JanuraCode, an OpenCode one
/// into another).
pub fn destinations<'a>(locations: &'a [Location], source: &Location) -> Vec<&'a Location> {
    locations
        .iter()
        .filter(|location| location.key() != source.key() && location.is_destination())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_history_keeps_the_latest_use_even_when_rows_are_out_of_order() {
        let project = std::env::temp_dir();
        let other = project.join("another");
        let row = |cwd: &Path, time: &str| crate::reader::SessionInfo {
            cwd: Some(cwd.to_string_lossy().into_owned()),
            updated: Some(time.to_owned()),
            ..Default::default()
        };
        let folders = recent_folders(&[
            crate::reader::SessionInfo {
                id: "hosted".into(),
                unreadable: Some("hosted".into()),
                ..row(&project, "2026-01-01T10:00:00Z")
            },
            row(&other, "2026-01-01T12:00:00+03:00"),
            crate::reader::SessionInfo {
                id: "readable".into(),
                ..row(&project, "2026-01-01T08:00:00Z")
            },
            row(Path::new("relative"), "2026-01-02T10:00:00Z"),
            Default::default(),
        ]);
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].cwd, project.to_string_lossy());
        assert_eq!(folders[1].cwd, other.to_string_lossy());
        let session = folders[0].session.as_ref().unwrap();
        assert_eq!(session.id, "readable");
        assert!(session.at < folders[0].at);
        assert!(folders[1].session.is_none());
    }

    fn standard() -> StoreRoots {
        StoreRoots {
            claude_config_dir: Some(PathBuf::from("home/.claude")),
            codex_home: Some(PathBuf::from("home/.codex")),
            opencode_db: Some(PathBuf::from("home/share/opencode/opencode.db")),
            pi_agent_dir: Some(PathBuf::from("home/.pi/agent")),
            hermes_home: Some(PathBuf::from("home/.hermes")),
            dsh_home: Some(PathBuf::from("home/.dsh")),
            agy_home: Some(PathBuf::from("home/.gemini/antigravity-cli")),
            agy_ide_home: Some(PathBuf::from("home/.gemini/antigravity")),
            vscode_copilot_home: Some(PathBuf::from("home/Code/User")),
        }
    }

    fn januracode() -> Installation {
        Installation {
            harness: HarnessId::OpenCode,
            store: PathBuf::from("apps/JanuraCode/data/share/opencode/opencode.db"),
            root: None,
            exe: Some(PathBuf::from(
                "apps/JanuraCode/resources/opencode-cli/opencode.exe",
            )),
            evidence: vec!["opencode.db is a SQLite database".into()],
        }
    }

    #[test]
    fn every_harness_has_a_standard_location_keyed_by_its_name() {
        let locations = standard_locations(&standard());
        let harnesses: Vec<HarnessId> = locations.iter().map(|l| l.harness).collect();
        assert_eq!(harnesses, HarnessId::ALL.to_vec());
        assert!(
            locations
                .iter()
                .all(|l| l.store.is_none() && l.exe.is_none())
        );
        assert_eq!(locations[0].key(), HarnessId::ALL[0].as_str());
        let keys: std::collections::HashSet<String> = locations.iter().map(Location::key).collect();
        assert_eq!(keys.len(), locations.len(), "keys are unique");
    }

    #[test]
    fn a_scanned_installation_keeps_its_own_store_and_engine_and_the_standard_other_stores() {
        let roots = standard();
        let mut locations = standard_locations(&roots);
        assert_eq!(
            add_installations(&mut locations, &[januracode()], &roots),
            1
        );
        let found = locations.last().unwrap();
        assert_eq!(found.harness, HarnessId::OpenCode);
        assert_eq!(
            found.roots.root(HarnessId::OpenCode),
            Some(januracode().store.as_path())
        );
        assert_eq!(found.roots.root(HarnessId::Pi), roots.root(HarnessId::Pi));
        assert!(found.label.contains("JanuraCode"), "{}", found.label);
        assert!(found.key().contains('@'), "{}", found.key());
        let view = InstallationView::from(found);
        assert!(view.scanned);
        assert!(view.engine.as_deref().unwrap().contains("opencode.exe"));
        assert!(InstallationView::from(&locations[0]).engine.is_none());
    }

    #[test]
    fn an_installation_already_listed_is_not_added_twice() {
        let roots = standard();
        let mut locations = standard_locations(&roots);
        let same_as_standard = Installation {
            harness: HarnessId::Pi,
            store: roots.root(HarnessId::Pi).unwrap().to_path_buf(),
            root: None,
            exe: None,
            evidence: Vec::new(),
        };
        assert_eq!(
            add_installations(
                &mut locations,
                &[same_as_standard, januracode(), januracode()],
                &roots
            ),
            1
        );
        assert_eq!(locations.len(), HarnessId::ALL.len() + 1);
    }

    #[test]
    fn canonical_and_non_canonical_paths_for_the_same_store_are_not_added_twice() {
        let scratch = crate::scratch::Scratch::new("locations-dedup");
        let store = scratch.join("box").join("home");
        std::fs::create_dir_all(&store).unwrap();
        let mut roots = standard();
        roots.claude_config_dir = Some(store.join("."));
        let mut locations = standard_locations(&roots);
        let canonical = Installation {
            harness: HarnessId::ClaudeCode,
            store: vago_core::marker::canonicalize_clean(&store),
            root: Some(vago_core::marker::canonicalize_clean(&scratch.join("box"))),
            exe: None,
            evidence: Vec::new(),
        };
        assert_eq!(add_installations(&mut locations, &[canonical], &roots), 0);
        assert_eq!(locations.len(), HarnessId::ALL.len());
    }

    #[test]
    fn destinations_are_every_other_location_of_a_harness_mukade_writes() {
        let roots = standard();
        let mut locations = standard_locations(&roots);
        add_installations(&mut locations, &[januracode()], &roots);
        let claude = &locations[0];
        let found = destinations(&locations, claude);
        assert!(found.iter().all(|l| l.key() != claude.key()));
        assert!(found.iter().all(|l| l.is_destination()));
        // The same harness elsewhere is a destination: a hop from the standard OpenCode into the
        // portable one.
        let standard_opencode = locations
            .iter()
            .find(|l| l.harness == HarnessId::OpenCode && l.store.is_none())
            .unwrap();
        assert!(
            destinations(&locations, standard_opencode)
                .iter()
                .any(|l| l.store.is_some())
        );
        // A source-only harness is never offered.
        assert!(
            found
                .iter()
                .all(|l| crate::harnesses::get(l.harness).destination().is_some())
        );
    }
}
