use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub fn read(path: &Path) -> Result<Value> {
    serde_json::from_slice(
        &fs::read(path).with_context(|| format!("Cannot read {}", path.display()))?,
    )
    .with_context(|| format!("Invalid JSON: {}", path.display()))
}
pub fn optional(path: &Path) -> Result<Value> {
    if path.exists() {
        read(path)
    } else {
        Ok(json!({}))
    }
}
pub fn write(path: &Path, value: &Value) -> Result<()> {
    let parent = path.parent().context("Missing parent")?;
    fs::create_dir_all(parent)?;
    ensure!(
        !path.is_symlink(),
        "Refusing symbolic link {}",
        path.display()
    );
    let mut f = tempfile::NamedTempFile::new_in(parent)?;
    f.write_all(&serde_json::to_vec_pretty(value)?)?;
    f.as_file().sync_all()?;
    f.persist(path).map_err(|e| e.error)?;
    Ok(())
}
pub fn hash(v: &Value) -> String {
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(v).unwrap_or_default())
    )
}
pub fn id(value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value.len() <= 100
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        "Invalid ID: {value}"
    );
    Ok(())
}
pub fn str_field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().with_context(|| format!("Missing string {k}"))
}
pub fn tree_hash(path: &Path) -> Result<String> {
    tree_hash_except(path, &[])
}

pub fn tree_hash_except(path: &Path, excluded: &[PathBuf]) -> Result<String> {
    seen::digest("tree", &[path], Some(excluded), || {
        let mut digest = Sha256::new();
        walk_hash(path, path, &mut digest, Some(excluded))?;
        Ok(format!("{:x}", digest.finalize()))
    })
}

/// The SHA-256 of one file as lowercase hex.
pub(crate) fn file_hash(path: &Path) -> Result<String> {
    seen::digest("file", &[path], None, || {
        let mut file = fs::File::open(path)?;
        let mut digest = Sha256::new();
        let mut buffer = [0; 65536];
        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                return Ok(format!("{:x}", digest.finalize()));
            }
            digest.update(&buffer[..read]);
        }
    })
}

/// Fingerprint all extracted inputs that the factory uses to validate a build,
/// including otherwise ignored .git entries. Never follow a link or a junction.
pub(crate) fn release_inputs(folder: &Path) -> Result<String> {
    let md = fs::symlink_metadata(folder)?;
    ensure!(
        md.is_dir() && !reparse(&md),
        "Expected a plain project directory"
    );
    let inputs = ["sources.json", "capabilities", "release"].map(|name| folder.join(name));
    let roots: Vec<&Path> = inputs.iter().map(PathBuf::as_path).collect();
    seen::digest("release", &roots, None, || {
        let mut digest = Sha256::new();
        for path in &inputs {
            if path.ends_with("capabilities")
                && fs::symlink_metadata(path)
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            {
                continue;
            }
            walk_hash(folder, path, &mut digest, None)?;
        }
        Ok(format!("{:x}", digest.finalize()))
    })
}

#[cfg(windows)]
fn reparse(md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn reparse(md: &fs::Metadata) -> bool {
    md.is_symlink()
}

fn walk_hash(
    root: &Path,
    path: &Path,
    digest: &mut Sha256,
    excluded: Option<&[PathBuf]>,
) -> Result<()> {
    let md = fs::symlink_metadata(path)?;
    ensure!(
        !md.file_type().is_symlink(),
        "Symbolic links are not supported in plugin artifacts: {}",
        path.display()
    );
    if excluded.is_none() {
        ensure!(
            !reparse(&md) && path.to_str().is_some(),
            "Invalid project cache path"
        );
    }
    if md.is_dir() {
        if path != root {
            let name = path.strip_prefix(root)?.to_string_lossy();
            digest.update(b"D");
            digest.update((name.len() as u64).to_be_bytes());
            digest.update(name.as_bytes());
        }
        let mut entries = fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            if excluded.is_some_and(|paths| e.file_name() == ".git" || paths.contains(&e.path())) {
                continue;
            }
            walk_hash(root, &e.path(), digest, excluded)?;
        }
    } else {
        ensure!(md.is_file(), "Unsupported file type");
        let name = path.strip_prefix(root)?.to_string_lossy();
        let mut file_digest = Sha256::new();
        let mut file = fs::File::open(path)?;
        let mut buf = [0; 65536];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file_digest.update(&buf[..n]);
        }
        digest.update(b"F");
        digest.update((name.len() as u64).to_be_bytes());
        digest.update(name.as_bytes());
        // Preserve the digest of ordinary files while distinguishing a
        // script that a Unix harness can execute from one it cannot.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let executable = md.permissions().mode() & 0o111;
            if executable != 0 {
                digest.update(b"X");
                digest.update(executable.to_be_bytes());
            }
        }
        digest.update(md.len().to_be_bytes());
        digest.update(file_digest.finalize());
    }
    Ok(())
}
pub use seen::{seen_hashes, strict_hashes};

/// Digests a check has already computed, kept by what the file system says of the files (`hash-memo.json`).
///
/// A check with nothing new used to read every file of every plugin several times to say so. Inside
/// `seen_hashes` a digest is reused while each file it covers keeps its name, size and times; anything
/// else is read again. Everywhere else, and inside `strict_hashes` (an apply, which installs what it
/// has just read), every byte is read as before.
mod seen {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    const FILE: &str = "hash-memo.json";
    /// A digest is kept only when its newest file is older than this: a later write inside the
    /// same tick of the file system's clock would leave the same times (as Git's index does).
    const SETTLED: Duration = Duration::from_secs(3);
    /// The most digests one data folder keeps: beyond it only the ones this process read stay.
    const LIMIT: usize = 4096;

    #[derive(Default)]
    struct Memo {
        /// key -> [stamp, digest]
        entries: BTreeMap<String, (String, String)>,
        used: std::collections::BTreeSet<String>,
        dirty: bool,
    }
    static MEMOS: Mutex<BTreeMap<PathBuf, Memo>> = Mutex::new(BTreeMap::new());

    struct Scope {
        file: PathBuf,
    }
    thread_local! {
        static SCOPE: RefCell<Option<Scope>> = const { RefCell::new(None) };
    }

    /// Restores the previous way of hashing of this thread when it goes.
    pub struct Hashing(Option<Scope>);

    impl Drop for Hashing {
        fn drop(&mut self) {
            if let Some(scope) = SCOPE.with(|scope| scope.replace(self.0.take())) {
                save(&scope.file);
            }
        }
    }

    /// Until the guard goes, this thread reuses the digests of files that did not change.
    pub fn seen_hashes(data: &Path) -> Hashing {
        let file = data.join(FILE);
        let mut memos = MEMOS.lock().unwrap_or_else(|e| e.into_inner());
        memos.entry(file.clone()).or_insert_with(|| {
            let entries = read(&file)
                .ok()
                .and_then(|saved| serde_json::from_value(saved["digests"].clone()).ok())
                .unwrap_or_default();
            Memo {
                entries,
                ..Memo::default()
            }
        });
        drop(memos);
        Hashing(SCOPE.with(|scope| scope.replace(Some(Scope { file }))))
    }

    /// Until the guard goes, this thread reads every byte again, whatever an outer scope allows.
    pub fn strict_hashes() -> Hashing {
        Hashing(SCOPE.with(|scope| scope.replace(None)))
    }

    fn save(file: &Path) {
        let mut memos = MEMOS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(memo) = memos.get_mut(file).filter(|memo| memo.dirty) else {
            return;
        };
        if memo.entries.len() > LIMIT {
            let used = std::mem::take(&mut memo.used);
            memo.entries.retain(|key, _| used.contains(key));
        }
        memo.dirty = false;
        let saved = json!({"schema":1,"digests":memo.entries});
        drop(memos);
        // Only a speed-up: without the file the next check reads everything once.
        if file.parent().is_some_and(Path::is_dir)
            && let Err(error) = write(file, &saved)
        {
            eprintln!("Could not keep the digests of this check: {error:#}");
        }
    }

    fn stamp_meta(name: &str, meta: &fs::Metadata, stamp: &mut Sha256, newest: &mut SystemTime) {
        let kind = if meta.file_type().is_symlink() {
            b'L'
        } else if meta.is_dir() {
            b'D'
        } else {
            b'F'
        };
        stamp.update([kind]);
        stamp.update((name.len() as u64).to_be_bytes());
        stamp.update(name.as_bytes());
        if kind == b'D' {
            return;
        }
        stamp.update(meta.len().to_be_bytes());
        let mut time = |time: std::io::Result<SystemTime>| {
            let time = time.unwrap_or(UNIX_EPOCH);
            *newest = (*newest).max(time);
            let nanos = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            stamp.update(nanos.to_be_bytes());
        };
        time(meta.modified());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            // The change time also moves when a tool sets the modification time back.
            let changed = Duration::new(meta.ctime().max(0) as u64, meta.ctime_nsec() as u32);
            time(Ok(UNIX_EPOCH + changed));
            stamp.update((meta.mode() & 0o111).to_be_bytes());
        }
        #[cfg(not(unix))]
        time(meta.created());
    }

    fn stamp_tree(
        root: &Path,
        path: &Path,
        meta: &fs::Metadata,
        excluded: Option<&[PathBuf]>,
        stamp: &mut Sha256,
        newest: &mut SystemTime,
    ) -> std::io::Result<()> {
        let name = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
        stamp_meta(&name, meta, stamp, newest);
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Ok(());
        }
        let mut entries = fs::read_dir(path)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let child = entry.path();
            if excluded.is_some_and(|paths| entry.file_name() == ".git" || paths.contains(&child)) {
                continue;
            }
            // The entry's own metadata: no second look at the file where the listing carries it.
            stamp_tree(root, &child, &entry.metadata()?, excluded, stamp, newest)?;
        }
        Ok(())
    }

    /// What the file system says of everything under `roots`, and whether it has settled.
    fn stamp(roots: &[&Path], excluded: Option<&[PathBuf]>) -> Option<(String, bool)> {
        let mut stamp = Sha256::new();
        let mut newest = UNIX_EPOCH;
        for root in roots {
            match fs::symlink_metadata(root) {
                Ok(meta) => {
                    stamp_tree(root, root, &meta, excluded, &mut stamp, &mut newest).ok()?
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => stamp.update(b"-"),
                Err(_) => return None,
            }
        }
        let settled = SystemTime::now()
            .duration_since(newest)
            .is_ok_and(|age| age > SETTLED);
        Some((format!("{:x}", stamp.finalize()), settled))
    }

    pub(super) fn digest(
        kind: &str,
        roots: &[&Path],
        excluded: Option<&[PathBuf]>,
        read_all: impl FnOnce() -> Result<String>,
    ) -> Result<String> {
        let Some(file) = SCOPE.with(|scope| scope.borrow().as_ref().map(|s| s.file.clone())) else {
            return read_all();
        };
        let key = json!([kind, roots, excluded]).to_string();
        let Some((stamp, settled)) = stamp(roots, excluded) else {
            return read_all();
        };
        let kept = {
            let mut memos = MEMOS.lock().unwrap_or_else(|e| e.into_inner());
            memos.get_mut(&file).and_then(|memo| {
                let (was, digest) = memo.entries.get(&key)?;
                (*was == stamp).then(|| digest.clone()).inspect(|_| {
                    memo.used.insert(key.clone());
                })
            })
        };
        let digest = match kept {
            Some(digest) => digest,
            None => {
                let digest = read_all()?;
                if settled {
                    let mut memos = MEMOS.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(memo) = memos.get_mut(&file) {
                        memo.entries.insert(key.clone(), (stamp, digest.clone()));
                        memo.used.insert(key.clone());
                        memo.dirty = true;
                    }
                }
                digest
            }
        };
        Ok(digest)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_digest_is_reused_only_while_nothing_under_it_changed() {
            let tmp = tempfile::tempdir().unwrap();
            let tree = tmp.path().join("tree");
            fs::create_dir_all(tree.join("sub")).unwrap();
            fs::write(tree.join("sub/a"), "one").unwrap();
            let reads = std::cell::Cell::new(0);
            let hash = || {
                reads.set(reads.get() + 1);
                super::super::tree_hash(&tree)
            };
            let first = hash().unwrap();
            assert_eq!(reads.get(), 1, "outside a scope every call reads the files");

            let seen = seen_hashes(tmp.path());
            let fresh = || super::super::tree_hash(&tree).unwrap();
            let counted = || digest("tree", &[&tree], Some(&[]), hash).unwrap();
            // Files written a moment ago may still change without a new time: they are read.
            assert_eq!(
                (counted(), counted(), reads.get()),
                (first.clone(), first.clone(), 3)
            );
            std::thread::sleep(SETTLED + Duration::from_millis(200));
            assert_eq!(
                (counted(), counted(), reads.get()),
                (first.clone(), first.clone(), 4)
            );

            // Same size, other words.
            fs::write(tree.join("sub/a"), "two").unwrap();
            let second = fresh();
            assert_ne!(second, first);
            fs::write(tree.join("sub/b"), "").unwrap();
            let third = fresh();
            assert_ne!(third, second);
            fs::remove_file(tree.join("sub/b")).unwrap();
            assert_eq!(fresh(), second);

            {
                let _strict = strict_hashes();
                let before = reads.get();
                hash().unwrap();
                hash().unwrap();
                assert_eq!(reads.get(), before + 2);
            }
            drop(seen);
            assert!(tmp.path().join(FILE).is_file());
        }
    }
}

pub fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    copy_tree_except(from, to, &[])
}

pub fn copy_tree_except(from: &Path, to: &Path, excluded: &[PathBuf]) -> Result<()> {
    ensure!(!from.is_symlink(), "Refusing linked artifact");
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        if e.file_name() == ".git" || excluded.contains(&e.path()) {
            continue;
        }
        let ty = e.file_type()?;
        ensure!(
            !ty.is_symlink(),
            "Refusing linked artifact {}",
            e.path().display()
        );
        if ty.is_dir() {
            copy_tree_except(&e.path(), &to.join(e.file_name()), excluded)?;
        } else {
            ensure!(ty.is_file(), "Unsupported file type");
            fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}
pub fn event(action: &str, status: &str, message: &str) -> Value {
    json!({"id":uuid::Uuid::new_v4().to_string(),"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs().to_string(),"action":action,"status":status,"message":message})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn different_trees_cannot_share_boundary_encoding() {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        fs::write(first.join("a"), b"x\0b\0y").unwrap();
        fs::write(second.join("a"), b"x").unwrap();
        fs::write(second.join("b"), b"y").unwrap();
        assert_ne!(tree_hash(&first).unwrap(), tree_hash(&second).unwrap());
    }
    #[test]
    fn empty_directory_affects_artifact_identity() {
        let tmp = tempfile::tempdir().unwrap();
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        fs::create_dir(first.join("empty")).unwrap();
        assert_ne!(tree_hash(&first).unwrap(), tree_hash(&second).unwrap());
    }
}
