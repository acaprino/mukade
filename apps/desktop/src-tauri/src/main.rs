#![cfg_attr(windows, windows_subsystem = "windows")]
//! The Mukade window: browse every installation's sessions, read them, hop, export, import,
//! resume, and read the chat rooms. The window links nothing of Mukade: every piece of that work is
//! a request to the `mukade` command line beside it (`cli`, `mukade serve`), and `commands` passes
//! the answers to the page.

mod background;
mod cli;
mod commands;
mod error;
mod login;
mod state;
mod vago;

use tauri::{Emitter, Manager};
use tauri_plugin_sigrid::shell::{
    DARK_GROUND, LIGHT_GROUND, Material, Options, on_run_event, open_main, plugin,
};

/// Whether a reload of the page may go ahead. A reload the person asked for (the item of the window menu) waits while a hop or an
/// import writes, so that the page that comes back finds the write in progress and not a half of it; a reload after the page was
/// lost has nothing to wait for: the write belongs to the command line, and the page asks for it again (`write_status`) when it is
/// back.
fn reload_allowed(writes_running: usize, asked_by_the_person: bool) -> bool {
    !asked_by_the_person || writes_running == 0
}

fn main() {
    use tauri_plugin_sigrid::shell::single_instance::{self, Launch};
    // The window opens no vault (ADR-0009): no harness, terminal or command line it starts gets
    // the passphrase. A remote member started from a terminal still finds it there.
    if std::env::var_os("MUKADE_VAULT_PASSPHRASE").is_some() {
        // SAFETY: the first thing `main` does, before the window or anything else starts a thread.
        unsafe { std::env::remove_var("MUKADE_VAULT_PASSPHRASE") };
    }
    let Some(folder) = vago_core::data::data_dir() else {
        tauri_plugin_sigrid::shell::message::tell("Mukade", "Choose an absolute MUKADE_DATA_DIR.");
        return;
    };
    let folder = vago_core::marker::canonicalize_clean(&folder);
    let in_tray = std::env::args_os().skip(1).any(|arg| arg == "--background");
    let instance = match single_instance::launch(&folder, in_tray) {
        Ok(Launch::First(instance)) => instance,
        Ok(Launch::Running) => return,
        Ok(Launch::Closing) => {
            tauri_plugin_sigrid::shell::message::tell(
                "Mukade",
                "Mukade is still closing. Try again shortly.",
            );
            return;
        }
        Err(error) => {
            tauri_plugin_sigrid::shell::message::tell(
                "Mukade",
                &format!("Cannot check for an existing window: {error}"),
            );
            return;
        }
    };
    let state = state::AppState::new(
        cli::Cli::beside_this_program(),
        cli::Cli::chat_beside_this_program(),
        cli::Cli::plugins_beside_this_program(),
    );
    tauri::Builder::default()
        .plugin(plugin())
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .setup(move |app| {
            // The window is the shell's: hidden until the page has drawn, where it was last time, in the theme and the glass it had. Glass
            // is the person's choice (Settings, or the palette): off at the first start.
            let handle = app.handle().clone();
            // `mukade serve` starts with the window, while the page loads; the page's `startup` waits for it.
            let starting = app.state::<state::AppState>().inner().clone();
            std::thread::spawn(move || {
                let _ = starting.start_cli();
            });
            // Never open a hidden window without a way to restore it.
            let background = in_tray && background::install(app.handle()).is_ok();
            let options = Options {
                background,
                material: Material::Opaque {
                    dark: DARK_GROUND,
                    light: LIGHT_GROUND,
                },
                reload_label: "Reload interface".into(),
                stopped_message: "The Mukade window stopped responding. Reload it?".into(),
                lost_message: "The Mukade window could not be restored. Mukade will close.".into(),
                before_reload: Box::new(move |failure| {
                    reload_allowed(
                        handle.state::<state::AppState>().writes_running(),
                        failure.is_none(),
                    )
                }),
                ..Options::for_app(app)?
            };
            open_main(app.handle(), options)?;
            let handle = app.handle().clone();
            instance.on_raise(move || background::show(&handle));
            Ok(())
        })
        .on_window_event(|window, event| {
            // The window refuses to close while a hop or import writes; the page asks first and
            // calls `quit` when the person confirms.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<state::AppState>().maintaining() {
                    api.prevent_close();
                    let _ = window.emit("harness-busy", ());
                    return;
                }
                if background::active(window.app_handle()) && window.hide().is_ok() {
                    api.prevent_close();
                    return;
                }
                let running = window.state::<state::AppState>().writes_running();
                if running > 0 {
                    api.prevent_close();
                    let _ = window.emit("close-blocked", running);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            background::plugin_background,
            background::plugin_review,
            login::plugin_login,
            commands::startup,
            commands::installations,
            commands::sessions,
            commands::transcript,
            commands::ask_session,
            commands::session_stamp,
            commands::raw,
            commands::write_status,
            commands::acknowledge_write,
            commands::hop_options,
            commands::hop,
            commands::export,
            commands::import,
            commands::resume,
            commands::work,
            commands::handoff_options,
            commands::handoff,
            commands::pick,
            commands::chat_status,
            commands::chat_rooms,
            commands::chat_members,
            commands::chat_ledger,
            commands::chat_write,
            commands::chat_start,
            commands::chat_stop,
            commands::chat_launch,
            commands::harness_inventory,
            commands::plugins,
            commands::system_roots,
            commands::scan_folder,
            commands::finder_startup,
            commands::finder_list,
            commands::finder_describe,
            commands::finder_scan,
            commands::finder_operation,
            commands::finder_run,
            commands::finder_history,
            commands::finder_forget,
            commands::quit,
        ])
        .build(tauri::generate_context!())
        .expect("the Mukade window failed to start")
        // Without the shell's handler a window that is built again, after its browser process was lost, ends the app. When the window
        // cannot be built again the program ends at once: a hop or an import is `mukade serve`'s, which finishes it when its input ends.
        .run(on_run_event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_key_follows_the_cli_data_directory() {
        use vago_core::{data::data_dir_from, marker::canonicalize_clean};
        let base = tempfile::tempdir().unwrap();
        let key = |folder: &str| {
            canonicalize_clean(
                &data_dir_from(Some(base.path().join(folder).into_os_string()), None).unwrap(),
            )
        };
        assert_eq!(
            key("mukade-data"),
            canonicalize_clean(&data_dir_from(None, Some(base.path())).unwrap())
        );
        assert_ne!(key("one"), key("two"));
        assert_eq!(key("one"), key("./one"));
    }

    #[test]
    fn a_reload_the_person_asked_for_waits_for_a_write() {
        assert!(reload_allowed(0, true));
        assert!(!reload_allowed(1, true));
    }

    #[test]
    fn a_reload_after_the_page_was_lost_does_not_wait_for_a_write() {
        assert!(reload_allowed(1, false));
        assert!(reload_allowed(0, false));
    }
}
