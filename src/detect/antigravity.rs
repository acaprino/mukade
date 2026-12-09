//! Antigravity CLI's store: `conversations/<conversation-id>.db` and `conversation_summaries.db`.
//!
//! Antigravity IDE's store (`~/.gemini/antigravity`) has this very layout: the same seven tables,
//! schema 1, step format 0, and a `conversation_summaries.db` (observed 2026-11-30,
//! `docs/superpowers/specs/2026-11-30-antigravity-ide-design.md`). Only the folder's name differs,
//! and a name is no evidence, so an IDE store is reported as Antigravity CLI's and the IDE is named
//! by hand (`antigravity_ide`); the adapter says so (`Harness::detected_as`).

use super::folder::{Folder, is_sqlite};
use super::layout::StoreLayout;
use crate::model::HarnessId;
use std::path::Path;

const SUMMARIES: &str = "conversation_summaries.db";

pub(crate) struct AntigravityLayout;

impl StoreLayout for AntigravityLayout {
    fn harness(&self) -> HarnessId {
        HarnessId::Antigravity
    }

    fn evidence(&self, folder: &Folder) -> Vec<String> {
        let mut evidence = Vec::new();
        if let Some(conversations) = folder.folder("conversations") {
            let databases = conversation_databases(&conversations);
            if databases > 0 {
                evidence.push(format!(
                    "conversations/ holds {databases} Antigravity conversation database(s)"
                ));
            }
        }
        if let Some(summaries) = folder.file(SUMMARIES)
            && is_sqlite(&summaries)
            && has_table(&summaries, "conversation_summaries")
        {
            evidence.push("conversation_summaries.db is Antigravity's index of titles".into());
        }
        evidence
    }

    fn session_folders(&self) -> &'static [&'static str] {
        &["conversations", "brain"]
    }
}

/// The SQLite files of `dir` that hold agy's `trajectory_meta` and `steps` tables. Only the first
/// one is opened: recognition stays cheap on a large store.
fn conversation_databases(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let databases: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "db") && path.is_file())
        .collect();
    let first_is_agys = databases.first().is_some_and(|db| {
        is_sqlite(db) && has_table(db, "trajectory_meta") && has_table(db, "steps")
    });
    if first_is_agys { databases.len() } else { 0 }
}

/// Whether the database holds `table`, read without writing anything.
fn has_table(db: &Path, table: &str) -> bool {
    use rusqlite::{Connection, OpenFlags};
    Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .is_ok_and(|connection| {
        connection
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |_| Ok(()),
            )
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use crate::detect::detect_store;
    use crate::detect::tests::{scratch, touch};
    use crate::model::HarnessId;

    fn database(path: &std::path::Path, tables: &[&str]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let db = rusqlite::Connection::open(path).unwrap();
        for table in tables {
            db.execute_batch(&format!("CREATE TABLE {table} (id TEXT);"))
                .unwrap();
        }
    }

    #[test]
    fn an_antigravity_store_is_recognized_by_its_conversations() {
        let dir = scratch("antigravity");
        database(
            &dir.join("conversations/3f72cf51-666b-4a7c-a08f-1ade2eaafa0f.db"),
            &["trajectory_meta", "steps"],
        );
        database(
            &dir.join("conversation_summaries.db"),
            &["conversation_summaries"],
        );
        let found = detect_store(&dir);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].harness, HarnessId::Antigravity);
        assert_eq!(found[0].evidence.len(), 2, "{:?}", found[0].evidence);
    }

    #[test]
    fn other_databases_are_not_antigravitys() {
        let dir = scratch("not-antigravity");
        database(&dir.join("conversations/x.db"), &["sessions"]);
        touch(&dir.join("conversation_summaries.db"), b"not a database");
        assert!(detect_store(&dir).is_empty());
    }
}
