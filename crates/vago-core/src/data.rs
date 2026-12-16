//! Mukade's data folder, the one `mukade` and `vago` share: an absolute `MUKADE_DATA_DIR`, else
//! `mukade-data` beside the running program. A relative `MUKADE_DATA_DIR` is refused (no folder)
//! rather than silently replaced by another place.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The name of the portable data folder beside the program.
pub const DATA_DIR: &str = "mukade-data";

/// Mukade's data folder for this process: `MUKADE_DATA_DIR`, else `mukade-data` beside it.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    data_dir_from(
        std::env::var_os("MUKADE_DATA_DIR"),
        exe.as_deref().and_then(Path::parent),
    )
}

/// [`data_dir`] for a given `MUKADE_DATA_DIR` value and executable folder.
#[must_use]
pub fn data_dir_from(variable: Option<OsString>, exe_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(value) = variable {
        let path = PathBuf::from(value);
        return path.is_absolute().then_some(path);
    }
    exe_dir.map(|dir| dir.join(DATA_DIR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absolute_variable_wins_and_a_relative_one_is_refused() {
        let exe_dir = std::env::temp_dir().join("bin");
        let absolute = std::env::temp_dir().join("data");
        assert_eq!(
            data_dir_from(Some(absolute.clone().into_os_string()), Some(&exe_dir)),
            Some(absolute)
        );
        assert_eq!(
            data_dir_from(Some(OsString::from("relative")), Some(&exe_dir)),
            None
        );
        assert_eq!(
            data_dir_from(None, Some(&exe_dir)),
            Some(exe_dir.join(DATA_DIR))
        );
        assert_eq!(data_dir_from(None, None), None);
    }
}
