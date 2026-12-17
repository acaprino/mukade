//! Opt-in tray mode. A native timer survives WebView throttling. A visible
//! window still owns review and progress. Hidden sync uses the same service,
//! which rechecks the persisted settings while holding the registry lock.
use crate::{
    error::{CmdError, CmdResult},
    state::AppState,
};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

const ID: &str = "plugin-sync";
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit("plugin-inventory", ());
    }
}

pub fn active(app: &AppHandle) -> bool {
    app.tray_by_id(ID).is_some()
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
        show(&app);
        app.remove_tray_by_id(ID);
        return Ok(());
    }
    install(&app).map_err(|e| CmdError::failed(format!("Cannot enable the tray: {e}")))?;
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
