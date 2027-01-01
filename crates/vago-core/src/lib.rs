//! Core library for Vago: program identity, embedded harness catalog, executable discovery,
//! portable marker reader, multi-source home resolution, installation finder, and Mukade's data
//! folder.

pub mod catalog;
pub mod data;
pub mod exe;
pub mod finder;
pub mod home;
pub mod launch;
pub mod marker;
pub mod versions;
#[cfg(windows)]
pub mod windows_job;

use serde::Serialize;

/// Canonical program name reported by `vago --identity`.
pub const NAME: &str = "vago";

/// Package version compiled into this build.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Machine-readable identity returned by `vago --identity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Identity {
    /// Program name (`"vago"`).
    pub name: &'static str,
    /// Package version from Cargo metadata.
    pub version: &'static str,
    /// Build target identifier (`"x86_64-pc-windows-msvc"` or `"other"`).
    pub target: &'static str,
}

impl Identity {
    /// Format the identity as a single-line JSON object.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self)
            .unwrap_or_else(|_| r#"{"name":"vago","version":"","target":"other"}"#.to_string())
    }
}

/// Target label reported in `--identity`, matching the other Mukade commands.
#[must_use]
pub const fn build_target() -> &'static str {
    if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
        "x86_64-pc-windows-msvc"
    } else {
        "other"
    }
}

/// Return the compile-time identity of this Vago build.
#[must_use]
pub const fn identity() -> Identity {
    Identity {
        name: NAME,
        version: VERSION,
        target: build_target(),
    }
}

/// Shared by the Vago process and Mukade's plugin writers. The OS releases
/// the lock even if one of the programs is killed during maintenance.
pub fn maintenance_lock(exclusive: bool) -> Result<std::fs::File, String> {
    let path = finder::FinderContext::for_scan()
        .vago_data_dir
        .ok_or("Cannot locate the Vago data folder")?;
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    let file = std::fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.join("maintenance.lock"))
        .map_err(|e| e.to_string())?;
    if exclusive {
        file.try_lock()
    } else {
        file.try_lock_shared()
    }
    .map_err(|_| {
        "A harness or plugin operation is in progress. Try again when it finishes.".to_string()
    })?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_reports_name_version_and_target() {
        let id = identity();
        assert_eq!(id.name, "vago");
        assert_eq!(id.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(id.target, build_target());
        assert_eq!(
            id.to_json(),
            format!(
                "{{\"name\":\"vago\",\"version\":\"{}\",\"target\":\"{}\"}}",
                env!("CARGO_PKG_VERSION"),
                build_target()
            )
        );
    }

    #[test]
    fn json_escaping_handles_quotes_backslashes_and_controls() {
        let id = Identity {
            name: "va\"go\\x",
            version: "1.0\n\t\r",
            target: "\x07",
        };
        assert_eq!(
            id.to_json(),
            "{\"name\":\"va\\\"go\\\\x\",\"version\":\"1.0\\n\\t\\r\",\"target\":\"\\u0007\"}"
        );
    }
}
