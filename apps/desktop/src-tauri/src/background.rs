//! Opt-in tray mode. A native timer survives WebView throttling. A visible
//! window still owns review and progress. Hidden sync uses the same service,
//! which rechecks the persisted settings while holding the registry lock.
use crate::{
    error::{CmdError, CmdResult},
    state::AppState,
};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

const ID: &str = "plugin-sync";
static TRAY_GENERATION: AtomicU64 = AtomicU64::new(0);
static GENERATION: AtomicU64 = AtomicU64::new(0);

static WATCH: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(false);

fn keep_icon(enabled: bool, visible: bool) -> bool {
    enabled || !visible
}

pub fn show(app: &AppHandle) {
    tauri_plugin_sigrid::shell::show_main(app);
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

pub fn install(app: &AppHandle) -> tauri::Result<()> {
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
pub fn plugin_background(app: AppHandle, enabled: bool, watch: bool) -> CmdResult<()> {
    if active(&app) == enabled && WATCH.load(Ordering::SeqCst) == watch {
        return Ok(());
    }
    let was_enabled = active(&app);
    if !enabled {
        TRAY_GENERATION.fetch_add(1, Ordering::SeqCst);
        let visible = app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(false));
        if !keep_icon(false, visible) {
            app.remove_tray_by_id(ID);
        } else if let Some(icon) = app.tray_by_id(ID) {
            let _ = icon.set_tooltip(Some("Mukade · Sync paused"));
        }
    } else if let Some(icon) = app.tray_by_id(ID) {
        let _ = icon.set_tooltip(Some("Mukade · Automatic plugin sync"));
    } else {
        install(&app).map_err(|e| CmdError::failed(format!("Cannot enable the tray: {e}")))?;
    }
    ENABLED.store(enabled, Ordering::SeqCst);
    if WATCH.swap(watch, Ordering::SeqCst) != watch && watch {
        monitor(app.clone(), GENERATION.fetch_add(1, Ordering::SeqCst) + 1);
    }
    if !enabled || was_enabled {
        return Ok(());
    }
    let generation = TRAY_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(3600));
            if TRAY_GENERATION.load(Ordering::SeqCst) != generation {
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

// Watch the same paths while visible and in the tray. Stay out of the way
// of manual reviews and let the registry recheck consent under its writer lock.
fn monitor(app: AppHandle, generation: u64) {
    std::thread::spawn(move || {
        let mut previous = Value::Null;
        let mut wait = Duration::ZERO;
        loop {
            std::thread::sleep(wait);
            wait = Duration::from_secs(15);
            if !WATCH.load(Ordering::SeqCst) || GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let Some(window) = app.get_webview_window("main") else {
                return;
            };
            let state = app.state::<AppState>();
            let Ok(now) = state.ask("plugins", json!({"action":"watch_status","payload":{}}))
            else {
                continue;
            };
            if previous.is_null() || now.is_null() || previous == now {
                previous = now;
                continue;
            }
            let hidden = !window.is_visible().unwrap_or(true);
            if hidden && !active(&app) {
                continue;
            }
            let result = state.background_sync(|| state.ask("plugins", json!({
                "action":"sync_now","payload":{"automatic":true,"background":hidden,"local_before":previous}
            })));
            match result {
                Ok(Some(snapshot)) => {
                    previous = snapshot["watch_ack"].clone();
                    if snapshot["watch_retry"] == true {
                        wait = Duration::from_secs(60);
                    }
                    let _ = window.emit("plugin-inventory", ());
                }
                Ok(None) => {}
                Err(error) => {
                    wait = Duration::from_secs(60);
                    let _ = window.emit("plugin-sync-error", error.message);
                }
            }
        }
    });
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
