//! Rebase only structured, internal paths. Do not edit transcripts, prompts,
//! commands or binary database pages. Every change is repeatable if the
//! process exits between files, before the location marker is committed.
use super::*;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use toml_edit::{DocumentMut, Item, Table, Value as Toml};

// OpenCode stores slash-separated paths even on Windows.
fn database_path(table: &str, path: String) -> String {
    if matches!(table, "session" | "session_v2" | "project") {
        path.replace('\\', "/")
    } else {
        path
    }
}

struct Move<'a> {
    old: &'a Path,
    root: &'a Path,
}
impl Move<'_> {
    fn path(&self, value: &str) -> Option<String> {
        use std::path::Component;
        #[cfg(windows)]
        let value = value.strip_prefix(r"\\?\").unwrap_or(value);
        let path = Path::new(value);
        let mut pieces = path.components();
        for part in self.old.components() {
            let found = pieces.next()?;
            if part != found
                && !(cfg!(windows)
                    && part.as_os_str().to_string_lossy().to_lowercase()
                        == found.as_os_str().to_string_lossy().to_lowercase())
            {
                return None;
            }
        }
        let relative = pieces.as_path();
        if relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return None;
        }
        Some(self.root.join(relative).to_string_lossy().into_owned())
    }
    fn json(&self, value: &mut Value, key: &str) -> bool {
        let mut changed = false;
        match value {
            Value::Object(map) => {
                for (k, v) in map {
                    changed |= self.json(v, k);
                }
            }
            Value::Array(items) => {
                for v in items {
                    changed |= self.json(v, key);
                }
            }
            Value::String(s)
                if matches!(
                    key,
                    "path"
                        | "installPath"
                        | "installLocation"
                        | "projectPath"
                        | "source"
                        | "directory"
                        | "cwd"
                        | "packages"
                        | "plugin"
                        | "plugins"
                        | "file"
                        | "root"
                        | "additionalDirectories"
                ) =>
            {
                if let Some(new) = self.path(s) {
                    *s = new;
                    changed = true;
                }
            }
            _ => {}
        }
        changed
    }
    fn toml(&self, table: &mut Table) -> Result<bool> {
        let mut changed = false;
        let mut names = vec![];
        for (name, item) in table.iter_mut() {
            if let Some(new) = self.path(name.get()) {
                names.push((name.get().to_owned(), new));
            }
            match item {
                Item::Table(t) => changed |= self.toml(t)?,
                Item::ArrayOfTables(a) => {
                    for t in a.iter_mut() {
                        changed |= self.toml(t)?;
                    }
                }
                Item::Value(v)
                    if matches!(
                        name.get(),
                        "source"
                            | "path"
                            | "cwd"
                            | "model_instructions_file"
                            | "sqlite_home"
                            | "log_dir"
                            | "notify_path"
                            | "history_file"
                            | "shell"
                    ) =>
                {
                    if let Some(new) = v.as_str().and_then(|s| self.path(s)) {
                        let decor = v.decor().clone();
                        *v = Toml::from(new);
                        *v.decor_mut() = decor;
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        for (name, new) in names {
            ensure!(
                !table.contains_key(&new),
                "Conflicting project paths after portable move"
            );
            let item = table.remove(&name).context("Project entry disappeared")?;
            table.insert(&new, item);
            changed = true;
        }
        Ok(changed)
    }
    fn config(&self, file: &Path) -> Result<()> {
        if !file.try_exists()? {
            return Ok(());
        }
        guard::contained(self.root, file)?;
        let text = fs::read_to_string(file)?;
        if text.trim().is_empty() {
            return Ok(());
        }
        let output = if file.extension().is_some_and(|s| s == "toml") {
            let mut doc = text.parse::<DocumentMut>()?;
            if !self.toml(doc.as_table_mut())? {
                return Ok(());
            }
            doc.to_string()
        } else {
            let mut doc: Value = serde_json::from_str(&text)?;
            if !self.json(&mut doc, "") {
                return Ok(());
            }
            serde_json::to_string_pretty(&doc)?
        };
        let mut temp = tempfile::NamedTempFile::new_in(file.parent().unwrap())?;
        temp.write_all(output.as_bytes())?;
        temp.as_file()
            .set_permissions(fs::metadata(file)?.permissions())?;
        temp.as_file().sync_all()?;
        temp.persist(file)?;
        Ok(())
    }
    fn database(&self, file: &Path, columns: &[(&str, &str)]) -> Result<()> {
        guard::contained(self.root, file)?;
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut name = file.as_os_str().to_owned();
            name.push(suffix);
            let sidecar = Path::new(&name);
            if sidecar.try_exists()? || sidecar.is_symlink() {
                guard::contained(self.root, sidecar)?;
            }
        }
        if fs::metadata(file)?.len() == 0 {
            return Ok(());
        }
        let mut db = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.pragma_update(None, "trusted_schema", false)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Identifiers come exclusively from the constants below.
        for &(table, column) in columns {
            let present: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
                [table, column],
                |r| r.get(0),
            )?;
            if !present {
                continue;
            }
            let mut select = tx.prepare(&format!(
                "SELECT rowid, {column} FROM {table} WHERE typeof({column})='text'"
            ))?;
            let mut update =
                tx.prepare(&format!("UPDATE {table} SET {column}=?1 WHERE rowid=?2"))?;
            let rows =
                select.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            let mut changes = vec![];
            for row in rows {
                let (id, value) = row?;
                if let Some(new) = self.path(&value) {
                    changes.push((database_path(table, new), id));
                }
            }
            for pair in changes {
                update.execute(pair)?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

pub fn migrate(root: &Path, old: &Path, m: &marker::PortableMarker) -> Result<()> {
    ensure!(
        old.is_absolute()
            && old.parent().is_some()
            && !root.starts_with(old)
            && !old.starts_with(root),
        "Ambiguous portable folder move. Restore the original folder."
    );
    let change = Move { old, root };
    let home = root.join(&m.home);
    guard::contained(root, &home)?;
    let names: &[&str] = match m.harness.as_str() {
        "claude_code" => &[
            "settings.json",
            "settings.local.json",
            "plugins/installed_plugins.json",
            "plugins/known_marketplaces.json",
        ],
        "pi" => &["settings.json"],
        "codex" => &[
            "config.toml",
            "plugins/installed_plugins.json",
            "plugins/known_marketplaces.json",
        ],
        _ => &[],
    };
    for name in names {
        change.config(&home.join(name))?;
    }
    if m.harness == "opencode" {
        change.config(&root.join("home/config/opencode/opencode.json"))?;
        let file = home.join("opencode.db");
        if file.try_exists()? {
            change.database(
                &file,
                &[
                    ("session", "directory"),
                    ("session_v2", "directory"),
                    ("project", "worktree"),
                ],
            )?;
        }
    }
    if m.harness == "codex" {
        for entry in fs::read_dir(&home)? {
            let entry = entry?;
            let name = entry.file_name();
            if name
                .to_str()
                .and_then(|n| n.strip_prefix("state_"))
                .and_then(|n| n.strip_suffix(".sqlite"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            {
                change.database(
                    &entry.path(),
                    &[("threads", "rollout_path"), ("threads", "cwd")],
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opencode_v2_moves_only_internal_projects_and_keeps_forward_slashes() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("first");
        let new = dir.path().join("second");
        fs::create_dir_all(new.join("home")).unwrap();
        let file = new.join("home/opencode.db");
        let db = Connection::open(&file).unwrap();
        let project = old.join("Project A");
        let outside = dir.path().join("first-other");
        db.execute_batch(
            "CREATE TABLE session_v2(directory TEXT); CREATE TABLE project(worktree TEXT);",
        )
        .unwrap();
        db.execute(
            "INSERT INTO session_v2 VALUES (?1), (?2)",
            [project.to_str(), outside.to_str()],
        )
        .unwrap();
        db.execute("INSERT INTO project VALUES (?1)", [project.to_str()])
            .unwrap();
        let marker = marker::parse_marker(&json!({"schema":"vago.portable/1","harness":"opencode","name":"demo","home":"home","program":{"source":"npm","current":"2.6.0"}}).to_string()).unwrap();
        migrate(&new, &old, &marker).unwrap();
        let get = |sql| db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap();
        let expected = new
            .join("Project A")
            .display()
            .to_string()
            .replace('\\', "/");
        assert_eq!(
            get("SELECT directory FROM session_v2 WHERE rowid=1"),
            expected
        );
        assert_eq!(get("SELECT worktree FROM project"), expected);
        assert_eq!(
            get("SELECT directory FROM session_v2 WHERE rowid=2"),
            outside.to_str().unwrap()
        );
        assert_eq!(
            database_path("session_v2", r"D:\Moved Folder\name".into()),
            "D:/Moved Folder/name"
        );
    }
}
