//! The hop registry: what mukade wrote where (docs/superpowers/specs/2026-11-12-hop-registry-design.md).
//!
//! Each written session is one record under the session it came from: `mukade-data/registry/
//! <source harness>/<hash of the source id>.json`, a JSON array, newest last. A record names the
//! source (harness, id, fingerprint), the destination (harness, store, id, location), and, for each
//! block of the plan that was written, a fingerprint of the block and the ids of the records the
//! writer wrote for it. A later hop of a fork finds its origin's copy there and links to it; a hop
//! of the same unchanged session says it was written before.
//!
//! Like the cache it is best effort: a registry that cannot be read is empty, one that cannot be
//! written is a warning, never a failed hop. A file that is not a registry (cut short, edited by
//! hand) is set aside as `<name>.corrupt` and a new one started, so it does not stop every later
//! record of that session. `MUKADE_REGISTRY=off` turns it off. A record is used
//! only while its destination session is still where it was written.

use crate::model::HarnessId;
use crate::writer::plan::Plan;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The variable that turns the registry off (`off`, `0` or `false`).
pub const ENV: &str = "MUKADE_REGISTRY";
/// Past this many records for one source session, the oldest go.
const MAX_RECORDS: usize = 32;

/// One written session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// When it was written (RFC 3339).
    pub time: String,
    pub source: Source,
    pub dest: Dest,
    /// `session`, or `child` for a subagent session written with its parent.
    #[serde(rename = "as")]
    pub written_as: String,
    /// The planned blocks of the active path, in order.
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub harness: String,
    pub id: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dest {
    pub harness: String,
    /// The destination store the hop wrote to (its root), empty when the destination's own
    /// default was used.
    pub store: String,
    pub id: String,
    pub location: String,
}

/// One planned block: its fingerprint, and the ids of the records written for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    #[serde(rename = "h")]
    pub hash: String,
    #[serde(rename = "r", default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<String>,
}

/// Whether the registry is on: it is, unless `MUKADE_REGISTRY` says `off`, `0` or `false`.
pub fn enabled() -> bool {
    !is_off(&std::env::var(ENV).unwrap_or_default())
}

fn is_off(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "off" | "0" | "false"
    )
}

/// Where the registry lives: `mukade-data/registry`. `None` where there is no data folder.
pub fn dir() -> Option<PathBuf> {
    crate::portable::data_dir().map(|data| data.join("registry"))
}

/// The fingerprint of each planned block of the active path. Two plans share a block when its
/// fingerprint is the same: the same text, calls, results, in the same place.
pub fn block_hashes(plan: &Plan) -> Vec<String> {
    plan.blocks
        .iter()
        .map(|block| crate::sha256::sha256_hex(format!("{block:?}").as_bytes()))
        .collect()
}

/// How many blocks, from the first, two fingerprint lists share.
pub fn shared_prefix(a: &[String], b: &[Block]) -> usize {
    a.iter()
        .zip(b)
        .take_while(|(hash, block)| **hash == block.hash)
        .count()
}

fn file_of(dir: &Path, harness: &str, id: &str) -> PathBuf {
    dir.join(harness)
        .join(crate::cache::table_name("source", id))
}

fn load(file: &Path) -> anyhow::Result<Vec<Record>> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    Ok(serde_json::from_str(&text)?)
}

/// Remember `record` in `dir`. The error says why it could not be written.
pub fn add(dir: &Path, record: Record) -> Result<(), String> {
    let file = file_of(dir, &record.source.harness, &record.source.id);
    let folder = file.parent().unwrap_or(dir);
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    // Keep the lock on a separate file so publishing a new registry cannot replace the lock.
    let lock = file.with_extension("lock");
    let _locked = crate::portable::lock_file(&lock)
        .map_err(|error| format!("cannot lock {}: {error}", lock.display()))?;
    let mut records = match load(&file) {
        Ok(records) => records,
        Err(error) if error.downcast_ref::<serde_json::Error>().is_some() => {
            let aside = file.with_extension("corrupt");
            std::fs::rename(&file, &aside).map_err(|error| {
                format!(
                    "cannot set aside {} (not a registry): {error}",
                    file.display()
                )
            })?;
            Vec::new()
        }
        Err(error) => return Err(format!("cannot read {}: {error}", file.display())),
    };
    records.push(record);
    let excess = records.len().saturating_sub(MAX_RECORDS);
    records.drain(..excess);
    crate::portable::atomic_replace(&file, |out| Ok(serde_json::to_writer(out, &records)?))
        .map_err(|error| format!("cannot write {}: {error:#}", file.display()))
}

/// The records of the source session `id` of `harness` written to `dest` in the store `store`,
/// newest first, keeping only those whose destination session is still where it was written.
pub fn written_to(
    dir: &Path,
    harness: HarnessId,
    id: &str,
    dest: HarnessId,
    store: &str,
) -> Vec<Record> {
    let mut records: Vec<Record> = load(&file_of(dir, harness.as_str(), id))
        .unwrap_or_default()
        .into_iter()
        .filter(|record| {
            record.source.id == id
                && record.dest.harness == dest.as_str()
                && record.dest.store == store
                && still_there(&record.dest)
        })
        .collect();
    records.reverse();
    records
}

/// Whether a written session is still where it was written: its file, for the destinations that
/// write one. A destination whose sessions live in a database (OpenCode) names the database: it
/// is taken as there while the database is.
fn still_there(dest: &Dest) -> bool {
    Path::new(&dest.location).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, location: &Path, hashes: &[&str]) -> Record {
        Record {
            time: "2026-11-12T12:00:00Z".into(),
            source: Source {
                harness: "claude_code".into(),
                id: id.into(),
                sha256: "s".into(),
            },
            dest: Dest {
                harness: "pi".into(),
                store: "/store".into(),
                id: format!("dest-{id}"),
                location: location.to_string_lossy().into_owned(),
            },
            written_as: "session".into(),
            blocks: hashes
                .iter()
                .map(|h| Block {
                    hash: h.to_string(),
                    records: vec![format!("r-{h}")],
                })
                .collect(),
        }
    }

    /// A record is found by its source, destination and store, newest first, while its
    /// destination file is there; a deleted copy is not found.
    #[test]
    fn a_record_is_found_while_its_copy_is_there() {
        let dir = crate::scratch::Scratch::new("registry");
        let kept = dir.join("kept.jsonl");
        let gone = dir.join("gone.jsonl");
        std::fs::write(&kept, "{}").unwrap();
        add(&dir.join("reg"), record("s1", &gone, &["a"])).unwrap();
        add(&dir.join("reg"), record("s1", &kept, &["a", "b"])).unwrap();
        let found = written_to(
            &dir.join("reg"),
            HarnessId::ClaudeCode,
            "s1",
            HarnessId::Pi,
            "/store",
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].dest.location, kept.to_string_lossy());
        assert!(
            written_to(
                &dir.join("reg"),
                HarnessId::ClaudeCode,
                "s1",
                HarnessId::Pi,
                "/other"
            )
            .is_empty()
        );
        assert!(
            written_to(
                &dir.join("reg"),
                HarnessId::ClaudeCode,
                "s1",
                HarnessId::Codex,
                "/store"
            )
            .is_empty()
        );
        assert!(
            written_to(
                &dir.join("reg"),
                HarnessId::ClaudeCode,
                "s2",
                HarnessId::Pi,
                "/store"
            )
            .is_empty()
        );
    }

    #[test]
    fn simultaneous_appends_keep_every_record() {
        let scratch = crate::scratch::Scratch::new("registry-concurrent");
        let dir = scratch.join("reg");
        let destination = scratch.join("kept.jsonl");
        std::fs::write(&destination, "{}").unwrap();
        let writers = 8;
        let ready = std::sync::Barrier::new(writers);
        std::thread::scope(|scope| {
            for index in 0..writers {
                let mut next = record("source", &destination, &["a"]);
                next.dest.id = index.to_string();
                let ready = &ready;
                let dir = &dir;
                scope.spawn(move || {
                    ready.wait();
                    add(dir, next).unwrap();
                });
            }
        });
        let found = written_to(
            &dir,
            HarnessId::ClaudeCode,
            "source",
            HarnessId::Pi,
            "/store",
        );
        assert_eq!(found.len(), writers);
    }

    /// A damaged registry is kept for recovery beside a new one, and the hop's record is written:
    /// one bad file does not stop the registry of that session for good.
    #[test]
    fn an_unreadable_registry_is_kept_aside_and_a_new_one_started() {
        let scratch = crate::scratch::Scratch::new("registry-damaged");
        let file = file_of(&scratch, "claude_code", "source");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "[partial").unwrap();
        let kept = scratch.join("kept.jsonl");
        std::fs::write(&kept, "{}").unwrap();
        add(&scratch, record("source", &kept, &["a"])).unwrap();
        assert_eq!(
            std::fs::read_to_string(file.with_extension("corrupt")).unwrap(),
            "[partial"
        );
        let found = written_to(
            &scratch,
            HarnessId::ClaudeCode,
            "source",
            HarnessId::Pi,
            "/store",
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn a_registry_that_cannot_be_read_is_an_error() {
        let scratch = crate::scratch::Scratch::new("registry-unreadable");
        let file = file_of(&scratch, "claude_code", "source");
        // A folder where the file should be: it cannot be read, and nothing is set aside.
        std::fs::create_dir_all(&file).unwrap();
        let error = add(&scratch, record("source", &file, &["a"])).unwrap_err();
        assert!(error.contains("cannot read"), "{error}");
        assert!(file.is_dir());
    }

    #[test]
    fn the_shared_prefix_stops_at_the_first_different_block() {
        let origin = record("s", Path::new("x"), &["a", "b", "c"]).blocks;
        let hashes = |list: &[&str]| list.iter().map(|h| h.to_string()).collect::<Vec<_>>();
        assert_eq!(shared_prefix(&hashes(&["a", "b", "x", "c"]), &origin), 2);
        assert_eq!(shared_prefix(&hashes(&["x"]), &origin), 0);
        assert_eq!(shared_prefix(&hashes(&["a", "b", "c", "d"]), &origin), 3);
    }

    #[test]
    fn the_variable_turns_it_off() {
        for (value, off) in [
            ("off", true),
            ("0", true),
            (" FALSE ", true),
            ("", false),
            ("on", false),
        ] {
            assert_eq!(is_off(value), off, "{value:?}");
        }
    }
}
