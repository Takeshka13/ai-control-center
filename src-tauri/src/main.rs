#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod state;

use state::{AppState, Locale, Snapshot, SNAPSHOT_EVENT};
use tauri::{Emitter, State};

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    state.snapshot()
}

#[tauri::command]
fn set_locale(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    locale: Locale,
) -> Result<Snapshot, String> {
    let (snapshot, changed) = state.set_locale(locale)?;
    if changed {
        if let Err(error) = app.emit_to("main", SNAPSHOT_EVENT, snapshot) {
            eprintln!("Failed to deliver {SNAPSHOT_EVENT}: {error}");
        }
    }
    Ok(snapshot)
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![get_snapshot, set_locale])
        .run(tauri::generate_context!())
        .expect("failed to run AI Control Center");
}
