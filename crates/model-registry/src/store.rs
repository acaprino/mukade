use crate::{Outcome, Reference, Snapshot, Status, Variant, ingest};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use std::path::Path;
use std::time::Duration;

pub struct Registry(Connection);

// The indexed identity and search text are separate from the small, typed metadata
// document. Never store the upstream body or arbitrary upstream extension fields.
const SCHEMA: &str = "
CREATE TABLE snapshot (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  state TEXT NOT NULL CHECK(state IN ('current','previous','rejected')),
  fetched_at TEXT NOT NULL, checked_at TEXT NOT NULL, source_url TEXT NOT NULL,
  etag TEXT, sha256 TEXT NOT NULL, bytes INTEGER NOT NULL, providers INTEGER NOT NULL,
  variants INTEGER NOT NULL, skipped INTEGER NOT NULL, reason TEXT
);
CREATE UNIQUE INDEX live ON snapshot(state) WHERE state != 'rejected';
CREATE TABLE variant (
  snapshot_id INTEGER NOT NULL REFERENCES snapshot(id) ON DELETE CASCADE,
  provider TEXT NOT NULL, model TEXT NOT NULL, searchable TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(snapshot_id,provider,model)
) WITHOUT ROWID;
PRAGMA user_version=1;";

impl Registry {
    /// Caller prepares a private file and holds the sync lock across download and commit.
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(2))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match tx.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? {
            0 => tx.execute_batch(SCHEMA)?,
            1 => (),
            _ => anyhow::bail!("unsupported model registry version"),
        }
        tx.commit()?;
        Ok(Self(db))
    }

    pub fn open_read_only(path: &Path) -> Result<Self> {
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_millis(100))?;
        // Keep status and all lookups on this short-lived reader in the same snapshot.
        db.execute_batch("PRAGMA trusted_schema=OFF; BEGIN DEFERRED;")?;
        ensure!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 1,
            "unsupported model registry version"
        );
        Ok(Self(db))
    }

    pub fn status(&self) -> Result<Status> {
        let mut result = Status::default();
        let mut stmt = self.0.prepare(
            "SELECT state,id,fetched_at,checked_at,source_url,etag,sha256,bytes,
                    providers,variants,skipped,reason
             FROM snapshot ORDER BY id DESC",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let item = Snapshot {
                id: row.get(1)?,
                fetched_at: row.get(2)?,
                checked_at: row.get(3)?,
                source_url: row.get(4)?,
                etag: row.get(5)?,
                sha256: row.get(6)?,
                bytes: row.get(7)?,
                providers: row.get(8)?,
                variants: row.get(9)?,
                skipped: row.get(10)?,
                reason: row.get(11)?,
            };
            match row.get::<_, String>(0)?.as_str() {
                "current" => result.current = Some(item),
                "previous" => result.previous = Some(item),
                "rejected" if result.rejected.is_none() => result.rejected = Some(item),
                _ => (),
            }
        }
        Ok(result)
    }

    pub fn variant(&self, id: &Reference) -> Result<Option<Variant>> {
        let data = self
            .0
            .query_row(
                "SELECT data FROM variant
             WHERE snapshot_id=(SELECT id FROM snapshot WHERE state='current')
               AND provider=? AND model=?",
                params![id.provider, id.model],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        data.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
    }

    pub fn search(&self, text: &str, provider: Option<&str>) -> Result<Vec<Variant>> {
        let mut stmt = self.0.prepare(
            "SELECT data FROM variant
             WHERE snapshot_id=(SELECT id FROM snapshot WHERE state='current')
               AND (?1 IS NULL OR provider=?1) AND instr(searchable,?2)>0
             ORDER BY provider,model",
        )?;
        let rows = stmt.query_map(params![provider, text.to_lowercase()], |r| {
            r.get::<_, String>(0)
        })?;
        rows.map(|s| Ok(serde_json::from_str(&s?)?)).collect()
    }

    pub fn touch(&self, id: i64, now: &str) -> Result<()> {
        ensure!(
            self.0.execute(
                "UPDATE snapshot SET checked_at=? WHERE id=? AND state='current'",
                params![now, id]
            )? == 1,
            "the current snapshot changed"
        );
        Ok(())
    }

    pub fn swap_previous(&mut self, now: &str) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Reuse a non-live state within this transaction only, protecting the unique index.
        tx.execute(
            "UPDATE snapshot SET state='rejected' WHERE state='current'",
            [],
        )?;
        ensure!(
            tx.execute(
                "UPDATE snapshot SET state='current',checked_at=? WHERE state='previous'",
                [now]
            )? == 1,
            "no previous snapshot"
        );
        tx.execute(
            "UPDATE snapshot SET state='previous' WHERE state='rejected' AND reason IS NULL",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn apply(
        &mut self,
        body: &[u8],
        sha256: &str,
        etag: Option<&str>,
        source: &str,
        now: &str,
    ) -> Result<Outcome> {
        let current = self.status()?.current;
        if let Some(old) = &current
            && old.sha256 == sha256
            && old.source_url == source
        {
            self.0.execute(
                "UPDATE snapshot SET checked_at=?,etag=? WHERE id=?",
                params![now, etag, old.id],
            )?;
            return Ok(Outcome::Unchanged);
        }
        let (import, reason) = match ingest::parse(body) {
            Err(why) => (ingest::Import::default(), Some(why)),
            Ok(rows) => {
                let count = rows.variants.len();
                let reason = if count == 0 {
                    Some("no usable chat models")
                } else if rows.skipped * 20 > count + rows.skipped {
                    Some("more than 5% of chat rows are invalid")
                } else if current.is_some_and(|s| {
                    count * 2 < s.variants as usize || rows.providers * 2 < s.providers as usize
                }) {
                    Some("less than half the previous providers or chat models")
                } else {
                    None
                };
                (rows, reason)
            }
        };
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if reason.is_none() {
            tx.execute_batch(
                "DELETE FROM snapshot WHERE state='previous';
                UPDATE snapshot SET state='previous' WHERE state='current';",
            )?;
        }
        let state = if reason.is_some() {
            "rejected"
        } else {
            "current"
        };
        tx.execute(
            "INSERT INTO snapshot(state,fetched_at,checked_at,source_url,etag,sha256,
                                  bytes,providers,variants,skipped,reason)
             VALUES(?1,?2,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                state,
                now,
                source,
                etag,
                sha256,
                body.len() as i64,
                import.providers as i64,
                import.variants.len() as i64,
                import.skipped as i64,
                reason
            ],
        )?;
        if let Some(why) = reason {
            tx.execute(
                "DELETE FROM snapshot WHERE state='rejected' AND id NOT IN
                    (SELECT id FROM snapshot WHERE state='rejected' ORDER BY id DESC LIMIT 20)",
                [],
            )?;
            tx.commit()?;
            return Ok(Outcome::Rejected(why));
        }
        let id = tx.last_insert_rowid();
        {
            let mut stmt = tx.prepare(
                "INSERT INTO variant(snapshot_id,provider,model,searchable,data) VALUES(?,?,?,?,?)",
            )?;
            for row in import.variants {
                let key = [
                    row.reference.spec(),
                    row.name.clone().unwrap_or_default(),
                    row.canonical.clone().unwrap_or_default(),
                    row.family.clone().unwrap_or_default(),
                ]
                .join("\n")
                .to_lowercase();
                stmt.execute(params![
                    id,
                    row.reference.provider,
                    row.reference.model,
                    key,
                    serde_json::to_string(&row)?
                ])?;
            }
        }
        tx.commit()?;
        Ok(Outcome::Applied)
    }
}
