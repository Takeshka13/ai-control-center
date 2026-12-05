#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod settings;
mod state;

use ai_control_center::connect::{self, Connect, ConnectStatus, Network, Pairing};
use ai_control_center::providers::{ProviderCache, ProviderScan, ProviderSnapshot, PROVIDER_EVENT};
use ai_control_center::telemetry::{Monitor, Sample, TELEMETRY_EVENT};
use settings::{Change, Locale, SettingsStore};
use state::{AppState, Snapshot, SNAPSHOT_EVENT};
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};

#[tauri::command]
async fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, &'static str> {
    state.snapshot()
}

#[tauri::command]
async fn set_locale(app: AppHandle, locale: Locale) -> Result<Snapshot, &'static str> {
    save_setting(app, Change::Locale(locale)).await
}

#[tauri::command]
async fn set_setting(app: AppHandle, change: Change) -> Result<Snapshot, &'static str> {
    save_setting(app, change).await
}

async fn save_setting(app: AppHandle, change: Change) -> Result<Snapshot, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        let (snapshot, changed) = app.state::<AppState>().update(change, |seconds| {
            app.state::<Monitor>()
                .set_interval(Duration::from_secs(u64::from(seconds)));
            app.state::<Connect>().set_interval(seconds);
        })?;
        if changed {
            if let Err(error) = app.emit_to("main", SNAPSHOT_EVENT, snapshot) {
                eprintln!("Failed to deliver {SNAPSHOT_EVENT}: {error}");
            }
        }
        Ok(snapshot)
    })
    .await
    .map_err(|_| "Settings worker is unavailable.")?
}

#[tauri::command]
async fn get_telemetry(monitor: State<'_, Monitor>) -> Result<Option<Arc<Sample>>, &'static str> {
    Ok(monitor.latest())
}

#[tauri::command]
async fn get_providers(
    cache: State<'_, ProviderCache>,
) -> Result<Option<Arc<ProviderSnapshot>>, &'static str> {
    Ok(cache.latest())
}

#[tauri::command]
fn refresh_providers(monitor: State<'_, Monitor>) -> Result<(), &'static str> {
    monitor
        .refresh_providers()
        .then_some(())
        .ok_or("Provider monitor is unavailable.")
}

#[tauri::command]
async fn get_connect(connect: State<'_, Connect>) -> Result<ConnectStatus, &'static str> {
    let connect = (*connect).clone();
    tauri::async_runtime::spawn_blocking(move || connect.status())
        .await
        .map_err(|_| "internal")
}

#[tauri::command]
async fn connect_interfaces() -> Result<Vec<Network>, &'static str> {
    tauri::async_runtime::spawn_blocking(connect::networks)
        .await
        .map_err(|_| "interfaces")?
}

#[tauri::command]
async fn start_connect(
    app: AppHandle,
    ip: String,
    port: u16,
    consent: bool,
) -> Result<(), &'static str> {
    let connect = app.state::<Connect>();
    connect
        .start(ip.parse().map_err(|_| "interfaces")?, port, consent)
        .await?;
    let sample = app.state::<Monitor>().latest();
    let providers = app.state::<ProviderCache>().latest();
    connect.seed(sample.as_deref(), providers.as_deref());
    Ok(())
}

#[tauri::command]
async fn stop_connect(connect: State<'_, Connect>) -> Result<(), &'static str> {
    connect.stop().await;
    Ok(())
}

#[tauri::command]
async fn create_pairing(connect: State<'_, Connect>) -> Result<Pairing, &'static str> {
    connect.pairing()
}

#[tauri::command]
async fn decide_pairing(
    connect: State<'_, Connect>,
    id: String,
    approve: bool,
) -> Result<(), &'static str> {
    connect.decide(&id, approve)
}

#[tauri::command]
async fn revoke_connect(
    connect: State<'_, Connect>,
    id: Option<String>,
) -> Result<(), &'static str> {
    let connect = (*connect).clone();
    tauri::async_runtime::spawn_blocking(move || connect.revoke(id.as_deref()))
        .await
        .map_err(|_| "internal")?
}

fn open_settings(app: &AppHandle) -> Result<SettingsStore, Box<dyn std::error::Error>> {
    let directory = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&directory)?;
    Ok(SettingsStore::open(&directory.join("settings.sqlite3"))?)
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let store = open_settings(&handle)
                .inspect_err(|error| eprintln!("Could not open settings: {error}"))
                .ok();
            let state = AppState::new(store);
            let interval = state.snapshot()?.settings.interval_seconds;
            let connect_path = handle
                .path()
                .app_local_data_dir()
                .ok()
                .map(|directory| directory.join("ai-connect.sqlite3"));
            let connect = Connect::new(connect_path.as_deref(), interval);
            let connect_feed = connect.clone();
            let cache = ProviderCache::default();
            let mut providers = ProviderScan::new(cache.clone());
            let monitor = Monitor::start(
                Duration::from_secs(u64::from(interval)),
                move |sample, manual| {
                    if !manual {
                        if let Err(error) = handle.emit_to("main", TELEMETRY_EVENT, sample.clone())
                        {
                            eprintln!("Failed to deliver {TELEMETRY_EVENT}: {error}");
                        }
                    }
                    let provider_update = providers.observe(&sample, manual);
                    connect_feed.publish(
                        (!manual).then_some(sample.as_ref()),
                        provider_update.as_deref(),
                    );
                    if let Some(snapshot) = provider_update {
                        if let Err(error) = handle.emit_to("main", PROVIDER_EVENT, snapshot) {
                            eprintln!("Failed to deliver {PROVIDER_EVENT}: {error}");
                        }
                    }
                },
            )?;
            app.manage(cache);
            app.manage(state);
            app.manage(monitor);
            app.manage(connect);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_locale,
            set_setting,
            get_telemetry,
            get_providers,
            refresh_providers,
            get_connect,
            connect_interfaces,
            start_connect,
            stop_connect,
            create_pairing,
            decide_pairing,
            revoke_connect
        ])
        .build(tauri::generate_context!())
        .expect("failed to build AI Control Center")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                app.state::<Monitor>().stop();
                let connect = app.state::<Connect>();
                tauri::async_runtime::block_on(connect.stop());
            }
        });
}
