//! The vault's passphrase, taken out of the environment when a Mukade program starts (ADR-0009).
//!
//! `mukade` and `mukade-chat` call [`take_from_env`] first thing in `main`, whether or not they were
//! built with the vault, so that no harness, MCP server or other program they start inherits
//! `MUKADE_VAULT_PASSPHRASE`. A `mukade` built without the vault hands the value back only to the
//! `mukade-chat` it forwards a command to ([`hand_to`]).

use std::ffi::OsString;
use std::sync::OnceLock;

/// The environment variable that holds the passphrase.
pub const ENV: &str = "MUKADE_VAULT_PASSPHRASE";

static TAKEN: OnceLock<Option<OsString>> = OnceLock::new();

/// Read the passphrase once and take it out of this process's environment. Call it first thing
/// in `main`, before any thread.
pub fn take_from_env() {
    let value = std::env::var_os(ENV);
    if value.is_some() {
        // SAFETY: called at the start of `main`, before this process starts any thread, so no
        // other thread reads or writes the environment at the same time.
        unsafe { std::env::remove_var(ENV) };
    }
    let _ = TAKEN.set(value);
}

/// The passphrase as it was set: the one taken at start, or else the variable as it is now (a
/// library caller that never took it).
pub fn get() -> Option<OsString> {
    TAKEN.get_or_init(|| std::env::var_os(ENV)).clone()
}

/// Give the passphrase to `command`, a Mukade program that opens the vault itself.
pub fn hand_to(command: &mut std::process::Command) {
    if let Some(value) = get() {
        command.env(ENV, value);
    }
}
