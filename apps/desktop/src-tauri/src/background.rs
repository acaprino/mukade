//! Opt-in tray mode. A native timer survives WebView throttling. A visible
//! window still owns review and progress. Hidden sync uses the same service,
//! which rechecks the persisted settings while holding the registry lock.
use crate::{
    error::{CmdError, CmdResult},
    state::AppState,
};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

const ID: &str = "plugin-sync";
static GENERATION: AtomicU64 = AtomicU64::new(0);

static ENABLED: AtomicBool = AtomicBool::new(false);

fn keep_icon(enabled: bool, visible: bool) -> bool {
    enabled || !visible
}

pub fn show(app: &AppHandle) {
    imago_shell::show_main(app);
    if let Some(window) = app.get_webview_window("main") {
        if !keep_icon(active(app), window.is_visible().unwrap_or(false)) {
            app.remove_tray_by_id(ID);
        }
        let _ = window.emit("plugin-inventory", ());
    }
}

pub fn active(_app: &AppHandle) -> bool {
    ENABLED.load(Ordering::SeqCst)
}

fn install(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open-mukade", "Open Mukade", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit-mukade", "Quit Mukade", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Mukade · Automatic plugin sync")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open-mukade" => show(app),
            "quit-mukade" => {
                if app.state::<AppState>().writes_running() == 0 {
                    app.exit(0);
                } else {
                    show(app);
                    let _ = app.emit("harness-busy", ());
                }
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[tauri::command]
pub fn plugin_review(state: tauri::State<'_, AppState>, open: bool) -> CmdResult<()> {
    state.plugin_review(open)
}

#[tauri::command]
pub fn plugin_background(app: AppHandle, enabled: bool) -> CmdResult<()> {
    if active(&app) == enabled {
        return Ok(());
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if !enabled {
        ENABLED.store(false, Ordering::SeqCst);
        let visible = app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(false));
        if !keep_icon(false, visible) {
            app.remove_tray_by_id(ID);
        } else if let Some(icon) = app.tray_by_id(ID) {
            let _ = icon.set_tooltip(Some("Mukade · Sync paused"));
        }
        return Ok(());
    }
    if let Some(icon) = app.tray_by_id(ID) {
        let _ = icon.set_tooltip(Some("Mukade · Automatic plugin sync"));
    } else {
        install(&app).map_err(|e| CmdError::failed(format!("Cannot enable the tray: {e}")))?;
    }
    ENABLED.store(true, Ordering::SeqCst);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(3600));
            if GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let Some(window) = app.get_webview_window("main") else {
                return;
            };
            if window.is_visible().unwrap_or(true) {
                let _ = window.emit("plugin-sync-due", ());
                continue;
            }
            let state = app.state::<AppState>();
            let result = state.background_sync(|| {
                state.ask(
                    "plugins",
                    json!({
                        "action":"sync_now","payload":{"automatic":true,"background":true}
                    }),
                )
            });
            if matches!(result, Ok(None)) {
                continue;
            }
            if let Err(e) = result {
                let _ = window.emit("plugin-sync-error", e.message);
            }
            let _ = window.emit("plugin-inventory", ());
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabling_sync_while_hidden_keeps_a_way_back_until_opened() {
        assert!(keep_icon(true, false));
        assert!(keep_icon(false, false));
        assert!(!keep_icon(false, true));
        assert!(keep_icon(true, true));
    }
}
