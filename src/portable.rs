//! mukade is portable by default: it runs from any folder, a USB stick included, and keeps its
//! own files beside the executable. A host can set an absolute `MUKADE_DATA_DIR` instead.
//!
//! Its cache lives in `cache`, its temporary files in `tmp`, under that selected data folder. The
//! default folder is `mukade-data` beside the executable. The folder is made when something is
//! first written, never at start-up. What mukade writes outside that folder is what it was asked
//! to write: the session in the destination harness's store, and the files named by `--output` and
//! `--manifest`.
//!
//! Where the selected folder cannot be made, mukade does not look for another place: the cache is
//! simply not kept, and the temporary files that must exist, the
//! document OpenCode's `session import` reads, the folder of a summarizing run
//! (`crate::summary`) and the script a macOS resume hands Terminal (`crate::serve`), are an error
//! that says so. The system's
//! temporary folder, the user profile and the application-data folders are never used. A
//! temporary file is removed when its work is done, and one a killed process left behind is
//! removed by the next run once it is an hour old ([`sweep_stale`]).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const DATA_DIR: &str = "mukade-data";

/// A temporary file this old belongs to a process that is gone.
pub const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

/// The host's explicitly selected data folder, or the portable folder beside the executable.
/// An invalid override is refused rather than silently writing to another location.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("MUKADE_DATA_DIR") {
        let path = PathBuf::from(value);
        return path.is_absolute().then_some(path);
    }
    let exe = std::env::current_exe().ok()?;
    data_dir_in(exe.parent())
}

/// [`data_dir`] for a given executable folder.
pub fn data_dir_in(exe_dir: Option<&Path>) -> Option<PathBuf> {
    exe_dir.map(|dir| dir.join(DATA_DIR))
}

/// Where the cache of what harness binaries told us lives: `mukade-data/cache`.
pub fn cache_dir() -> Option<PathBuf> {
    cache_dir_in(data_dir().as_deref())
}

/// Internal storage directory for local chat, under the selected data directory.
pub fn bus_dir() -> Option<PathBuf> {
    bus_dir_in(data_dir().as_deref())
}
pub fn bus_dir_in(data: Option<&Path>) -> Option<PathBuf> {
    data.map(|dir| dir.join("bus"))
}

pub fn cache_dir_in(data: Option<&Path>) -> Option<PathBuf> {
    data.map(|dir| dir.join("cache"))
}

/// Publish a complete file beside its destination, leaving an existing file in place on error.
pub(crate) fn atomic_replace(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    atomic_output(path, write, None)
}

/// Check the resolved target before staging and again before publication. If it was absent,
/// require it to stay absent until the complete file is published.
pub(crate) fn atomic_replace_checked(
    path: &Path,
    check: impl Fn(&Path) -> anyhow::Result<()>,
    write: impl FnOnce(&mut std::fs::File) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    atomic_output(path, write, Some(&check))
}

/// What is asked of the written file before it takes the place of the old one.
type Check<'a> = &'a dyn Fn(&Path) -> anyhow::Result<()>;

fn atomic_output(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> anyhow::Result<()>,
    check: Option<Check<'_>>,
) -> anyhow::Result<()> {
    use anyhow::Context;
    use std::fs::{File, OpenOptions};
    use std::io::ErrorKind;

    let target = resolve_write_path(path).with_context(|| format!("resolve {}", path.display()))?;
    let previous = match target.metadata() {
        Ok(metadata) if metadata.is_file() => Some(metadata.permissions()),
        Ok(_) => anyhow::bail!("{} is not a regular file", path.display()),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    if let Some(check) = check {
        check(&target)?;
    }
    anyhow::ensure!(
        !previous
            .as_ref()
            .is_some_and(std::fs::Permissions::readonly),
        "{} is read-only",
        path.display()
    );
    let temp = target.with_file_name(format!(".mukade-{}.tmp", uuid::Uuid::new_v4().simple()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file: File = options
        .open(&temp)
        .with_context(|| format!("stage {}", path.display()))?;
    let result = (|| {
        let mut file = file;
        write(&mut file)?;
        let creating = previous.is_none();
        if let Some(permissions) = previous {
            file.set_permissions(permissions)
                .with_context(|| format!("preserve permissions of {}", path.display()))?;
        }
        file.sync_all()
            .with_context(|| format!("flush {}", path.display()))?;
        drop(file);
        if let Some(check) = check {
            check(&target)?;
            if creating {
                return publish_new(&temp, &target)
                    .with_context(|| format!("write {}", path.display()));
            }
        }
        std::fs::rename(&temp, target).with_context(|| format!("write {}", path.display()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result
}

/// Publish a staged file from the same directory without replacing an existing entry.
#[cfg(windows)]
pub(crate) fn publish_new(from: &Path, to: &Path) -> std::io::Result<()> {
    rename_new(from, to)
}

#[cfg(unix)]
pub(crate) fn publish_new(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};
        let from = CString::new(from.as_os_str().as_bytes())?;
        let to = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: both paths are live C strings. The kernel refuses an existing destination.
        #[cfg(target_os = "linux")]
        let status = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                from.as_ptr(),
                libc::AT_FDCWD,
                to.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        // SAFETY: both paths are live C strings. RENAME_EXCL makes publication exclusive.
        #[cfg(target_os = "macos")]
        let status = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
        if status == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ENOTSUP)
            && !matches!(
                error.raw_os_error(),
                Some(libc::ENOSYS | libc::EOPNOTSUPP | libc::EINVAL)
            )
        {
            return Err(error);
        }
    }
    // Older kernels and volumes can lack exclusive rename. A hard link is also exclusive.
    std::fs::hard_link(from, to)?;
    let _ = std::fs::remove_file(from);
    Ok(())
}

/// Move a staged file into place on Windows, keeping an existing destination intact.
#[cfg(windows)]
pub(crate) fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};

    fn wide(path: &Path) -> std::io::Result<Vec<u16>> {
        let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
        if name.as_encoded_bytes().contains(&0) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let parent = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        // Canonicalize the directory for Win32 long paths, leaving the last component alone.
        let absolute = parent.canonicalize()?.join(name);
        Ok(absolute.as_os_str().encode_wide().chain([0]).collect())
    }

    let from = wide(from)?;
    let to = wide(to)?;
    // SAFETY: both buffers are live NUL-terminated Win32 paths. The flags permit neither
    // replacement nor a copy across volumes.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
        return Err(Error::last_os_error());
    }
    Ok(())
}

/// Refuse an export that would replace a selected session or one of its database sidecars.
pub(crate) fn protect_export_source(path: &Path, source: &Path) -> anyhow::Result<()> {
    use std::io::ErrorKind;

    let path = resolve_write_path(path)?;
    let source = resolve_write_path(source)?;
    let output = match file_identity(&path) {
        Ok(output) => Some(output),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut candidate = source.as_os_str().to_os_string();
        candidate.push(suffix);
        let candidate = Path::new(&candidate);
        let aliases = if let Some(output) = output {
            match file_identity(candidate) {
                Ok(identity) => identity == output,
                Err(error) if error.kind() == ErrorKind::NotFound => false,
                Err(error) => return Err(error.into()),
            }
        } else {
            false
        };
        let same_path = if cfg!(windows) {
            candidate.as_os_str().eq_ignore_ascii_case(path.as_os_str())
        } else {
            candidate == path.as_path()
        };
        anyhow::ensure!(
            !aliases && !same_path,
            "export would replace the session source {}",
            candidate.display()
        );
    }
    Ok(())
}

pub(crate) fn resolve_write_path(path: &Path) -> std::io::Result<PathBuf> {
    use std::io::ErrorKind;
    match path.canonicalize() {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let Some(name) = path.file_name() else {
                return Ok(path.to_path_buf());
            };
            let parent = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            match parent.canonicalize() {
                Ok(parent) => Ok(parent.join(name)),
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(path.to_path_buf()),
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn file_identity(path: &Path) -> std::io::Result<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let metadata = path.metadata()?;
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
fn file_identity(path: &Path) -> std::io::Result<(u32, u32, u32)> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES,
    };
    let file = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    windows_file_identity(&file)
}

#[cfg(windows)]
pub(crate) fn windows_file_identity(file: &std::fs::File) -> std::io::Result<(u32, u32, u32)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the File owns a valid handle and Win32 initializes the output on success.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

/// Hold an exclusive lock on a persistent file until its handle is dropped.
pub(crate) fn lock_file(path: &Path) -> std::io::Result<std::fs::File> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.lock()?;
    Ok(file)
}

/// Where mukade's temporary files go: `mukade-data/tmp`, made now. An error, naming the folder,
/// when it cannot be made.
pub fn temp_dir() -> std::io::Result<PathBuf> {
    temp_dir_in(data_dir().as_deref())
}

pub fn temp_dir_in(data: Option<&Path>) -> std::io::Result<PathBuf> {
    let Some(data) = data else {
        return Err(std::io::Error::other(
            "mukade cannot determine its data directory: MUKADE_DATA_DIR must be absolute",
        ));
    };
    let dir = data.join("tmp");
    std::fs::create_dir_all(&dir).map_err(|error| {
        std::io::Error::new(
            error.kind(),
            format!(
                "mukade could not create its temporary directory {} ({error}): select a writable MUKADE_DATA_DIR or run from a writable folder",
                dir.display()
            ),
        )
    })?;
    Ok(dir)
}

/// Remove files in `dir` that mukade left behind: names that start with `prefix` and end with
/// `suffix`, last modified more than `older_than` ago. Nothing else is touched, and nothing here
/// can fail the caller.
pub fn sweep_stale(dir: &Path, prefix: &str, suffix: &str, older_than: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(prefix) || !name.ends_with(suffix) {
            continue;
        }
        let stale = entry
            .metadata()
            .ok()
            .filter(|meta| meta.is_file())
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > older_than);
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_publication_keeps_a_file_that_reaches_the_path_first() {
        use std::io::Write;

        let scratch = crate::scratch::Scratch::new("exclusive-publication");
        let path = scratch.join("output.json");
        let result = atomic_replace_checked(
            &path,
            |_| Ok(()),
            |staged| {
                std::fs::write(&path, b"other writer")?;
                staged.write_all(b"manifest")?;
                Ok(())
            },
        );
        assert!(result.is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"other writer");
    }

    #[test]
    fn an_export_cannot_create_a_sidecar_for_its_source() {
        let scratch = crate::scratch::Scratch::new("export-sidecar");
        let source = scratch.join("store.db");
        let sidecar = scratch.join("store.db-wal");
        std::fs::write(&source, "database").unwrap();
        assert!(protect_export_source(&sidecar, &source).is_err());
        assert!(!sidecar.exists());
        assert!(protect_export_source(&scratch.join("export.json"), &source).is_ok());
    }
    use crate::scratch::Scratch;

    fn scratch(tag: &str) -> Scratch {
        Scratch::new(&format!("portable-{tag}"))
    }

    /// There is no mode to switch on: the folder next to the executable is where mukade keeps
    /// what it keeps, whatever else sits there and whatever the environment says.
    #[test]
    fn the_data_folder_is_always_beside_the_executable() {
        let exe = scratch("always");
        assert_eq!(data_dir_in(Some(&exe)), Some(exe.join(DATA_DIR)));
        assert_eq!(data_dir_in(None), None, "an executable with no folder");
        assert!(!exe.join(DATA_DIR).exists(), "looking does not create");
    }

    #[test]
    fn the_cache_is_in_the_data_folder() {
        let data = PathBuf::from("data");
        assert_eq!(cache_dir_in(Some(&data)), Some(data.join("cache")));
        assert_eq!(cache_dir_in(None), None);
    }

    /// Temporary files go beside the executable, in a folder made when they are first needed.
    #[test]
    fn temporary_files_go_to_the_data_folder() {
        let exe = scratch("tmp");
        let data = exe.join(DATA_DIR);
        assert_eq!(temp_dir_in(Some(&data)).unwrap(), data.join("tmp"));
        assert!(data.join("tmp").is_dir(), "made when asked for");
    }

    /// An executable in a place that cannot be written to (a read-only install): the folder cannot
    /// be made, and mukade says so rather than writing somewhere it was not meant to. A plain file
    /// where the folder should be is how this is staged without needing a read-only disk.
    #[test]
    fn an_unwritable_data_folder_is_an_error_not_a_stray_file() {
        let exe = scratch("blocked");
        let data = exe.join(DATA_DIR);
        std::fs::write(&data, "a file, not a folder").unwrap();
        assert!(temp_dir_in(Some(&data)).is_err());
        assert!(temp_dir_in(None).is_err(), "no executable folder either");
    }

    /// Only mukade's own, old temporary files go.
    #[test]
    fn only_old_files_with_mukades_name_are_swept() {
        let dir = scratch("sweep");
        let old = SystemTime::now() - Duration::from_secs(48 * 60 * 60);
        let make = |name: &str, age: Option<SystemTime>| {
            let path = dir.join(name);
            std::fs::write(&path, "x").unwrap();
            if let Some(age) = age {
                std::fs::File::options()
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .set_modified(age)
                    .unwrap();
            }
            path
        };
        let stale = make("mukade-import-old.json", Some(old));
        let fresh = make("mukade-import-new.json", None);
        let other_name = make("notes.json", Some(old));
        let other_suffix = make("mukade-import-old.txt", Some(old));
        sweep_stale(&dir, "mukade-import-", ".json", STALE_AFTER);
        assert!(
            !stale.exists(),
            "a day-old import document of ours is removed"
        );
        assert!(
            fresh.exists(),
            "a recent one may belong to a running mukade"
        );
        assert!(
            other_name.exists() && other_suffix.exists(),
            "files that are not ours stay"
        );
        sweep_stale(&dir.join("missing"), "x", "y", STALE_AFTER);
    }
}
