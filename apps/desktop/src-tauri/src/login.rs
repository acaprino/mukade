//! Start just this copy in the tray at sign-in, by explicit request only.
//! A different portable copy may already own the Run value.
use crate::error::CmdResult;
use serde_json::{Value, json};

#[cfg(any(windows, test))]
fn command(exe: &str) -> String {
    format!(r#""{exe}" --background"#)
}

#[cfg(windows)]
fn registration(change: Option<bool>) -> std::io::Result<Value> {
    use std::io::{Error, ErrorKind};
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
    };
    const NAME: &str = "Mukade";
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    let path = std::env::current_exe()?;
    let path = path
        .to_str()
        .ok_or_else(|| Error::other("The program path is not valid Unicode"))?;
    let expected = command(path);
    let access = if change.is_some() {
        KEY_QUERY_VALUE | KEY_SET_VALUE
    } else {
        KEY_QUERY_VALUE
    };
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let key = match user.open_subkey_with_flags(KEY, access) {
        Ok(key) => key,
        Err(e) if e.kind() == ErrorKind::NotFound && change == Some(true) => {
            user.create_subkey(KEY)?.0
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(json!({"supported":true,"enabled":false}));
        }
        Err(e) => return Err(e),
    };
    let enabled = match key.get_value::<String, _>(NAME) {
        Ok(value) if value == expected => true,
        Ok(_) => return Ok(json!({"supported":true,"other":true,"enabled":false})),
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(e) => return Err(e),
    };
    match change {
        Some(true) if !enabled => {
            if expected.encode_utf16().count() > 260 {
                return Err(Error::other("This path is too long for Windows sign-in"));
            }
            key.set_value(NAME, &expected)?;
        }
        Some(false) if enabled => key.delete_value(NAME)?,
        _ => {}
    }
    Ok(json!({"supported":true,"enabled":change.unwrap_or(enabled)}))
}

#[tauri::command]
pub fn plugin_login(enabled: Option<bool>) -> CmdResult<Value> {
    #[cfg(windows)]
    {
        registration(enabled)
            .map_err(|error| crate::error::CmdError::failed(format!("Windows sign-in: {error}")))
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(json!({"supported":false,"enabled":false}))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_quoted_executable_and_the_background_flag() {
        assert_eq!(
            super::command(r"C:\My apps\mukade-ui.exe"),
            r#""C:\My apps\mukade-ui.exe" --background"#
        );
    }
}
