//! Use the same Node and npm on machines with and without a system
//! installation. Cache only the official archive. Verify it on every use
//! before extracting the tools into a private, short-lived directory.
use super::*;

const VERSION: &str = "24.24.0";

// https://nodejs.org/dist/v24.24.0/SHASUMS256.txt
fn archive() -> Result<(String, &'static str)> {
    let (platform, digest) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => (
            "linux-x64",
            "dde10a3a9dc4b3a942ecd0aef322dd9ed3ad869eebe7988cfba8101efd6ea937",
        ),
        ("linux", "aarch64") => (
            "linux-arm64",
            "b6f6681e3560e4d61ffbcd6686e25640624276f4b6b28015647bbeee0fb9a5a8",
        ),
        ("macos", "x86_64") => (
            "darwin-x64",
            "584e8ea7a28ae61bd74d550c23883026b6febf7c0def35588a0ff62128875272",
        ),
        ("macos", "aarch64") => (
            "darwin-arm64",
            "a729e07b7a04780eaf657544ab0a6d6c25a64a06f835cbc4caf50d9fe4126e14",
        ),
        ("windows", "x86_64") => (
            "win-x64",
            "97cde0e6f2bfc44422cdb37ea507ca06f257b8bd70852ee532d44684e46561fc",
        ),
        ("windows", "aarch64") => (
            "win-arm64",
            "e182bd1026a6811c5ef22d8380dcc0bbb78006f752ee911f830f9b418e0da22f",
        ),
        _ => bail!(
            "No pinned Node release for this platform. Set VAGO_USE_SYSTEM_NODE=1 to use node and npm on PATH."
        ),
    };
    Ok((format!("node-v{VERSION}-{platform}"), digest))
}

fn use_system() -> bool {
    std::env::var_os("VAGO_USE_SYSTEM_NODE").as_deref() == Some(std::ffi::OsStr::new("1"))
}

pub fn plan(p: &mut Plan) -> Result<()> {
    if use_system() {
        let node = system::tool("node")?;
        let npm = system::tool("npm")?;
        p.tools.extend([node.clone(), npm.clone()]);
        p.steps.push(format!(
            "Use local tools {} and {}",
            node.display(),
            npm.display()
        ));
    } else {
        let (name, _) = archive()?;
        p.steps.push(format!(
            "Use {name} from nodejs.org. Download once and verify SHA-256 before extraction."
        ));
    }
    Ok(())
}

pub struct Runtime {
    pub node: PathBuf,
    pub npm: Command,
    _tools: Option<tempfile::TempDir>,
}

fn check(file: &Path, expected: &str) -> Result<()> {
    guard::plain(file)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut File::open(file)?, &mut hash)?;
    ensure!(
        format!("{:x}", hash.finalize()) == expected,
        "Node archive checksum mismatch at {}",
        file.display()
    );
    Ok(())
}

pub fn get(j: &mut Journal) -> Result<Runtime> {
    if use_system() {
        return Ok(Runtime {
            node: system::tool("node")?,
            npm: Command::new(system::tool("npm")?),
            _tools: None,
        });
    }
    let (name, digest) = archive()?;
    let extension = if cfg!(windows) { "zip" } else { "tar.gz" };
    let file = format!("{name}.{extension}");
    let cache = data(&FinderContext::for_scan())?.join("tools");
    fs::create_dir_all(&cache)?;
    guard::plain(&cache)?;
    let path = cache.join(&file);
    if !path.try_exists()? {
        let url = format!("https://nodejs.org/dist/v{VERSION}/{file}");
        j.note("step", &format!("Fetch {url}"))?;
        let tmp = tempfile::NamedTempFile::new_in(&cache)?;
        let status = Command::new(system::tool(if cfg!(windows) {
            "curl.exe"
        } else {
            "curl"
        })?)
        .args([
            "-q",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-fsSL",
            "--max-time",
            "180",
            "--max-filesize",
            "134217728",
            "-o",
        ])
        .arg(tmp.path())
        .arg(url)
        .status()?;
        ensure!(
            status.success(),
            "Failed to fetch the official Node archive"
        );
        check(tmp.path(), digest)?;
        tmp.persist_noclobber(&path)?;
    } else {
        check(&path, digest)?;
    }
    j.note("step", "Verified Node archive. Extract temporary tools")?;
    let dir = tempfile::tempdir()?;
    let status = Command::new(system::tool(if cfg!(windows) { "tar.exe" } else { "tar" })?)
        .arg("-xf")
        .arg(&path)
        .arg("-C")
        .arg(dir.path())
        .status()?;
    ensure!(status.success(), "Cannot extract Node");
    let base = dir.path().join(name);
    let node = base.join(if cfg!(windows) {
        "node.exe"
    } else {
        "bin/node"
    });
    let npm = base
        .join(if cfg!(windows) {
            "node_modules"
        } else {
            "lib/node_modules"
        })
        .join("npm/bin/npm-cli.js");
    guard::contained(&base, &node)?;
    guard::contained(&base, &npm)?;
    let mut cmd = Command::new(&node);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths =
        std::iter::once(node.parent().unwrap().to_owned()).chain(std::env::split_paths(&path));
    cmd.arg(npm).env("PATH", std::env::join_paths(paths)?);
    Ok(Runtime {
        node,
        npm: cmd,
        _tools: Some(dir),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_a_corrupted_cached_archive() {
        let file = tempfile::NamedTempFile::new().unwrap();
        fs::write(file.path(), b"test").unwrap();
        let digest = format!("{:x}", Sha256::digest(b"test"));
        check(file.path(), &digest).unwrap();
        fs::write(file.path(), b"edit").unwrap();
        assert!(check(file.path(), &digest).is_err());
    }
}
