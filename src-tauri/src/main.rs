#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod doctor_commands;
mod passport_commands;
mod settings;
mod state;
mod timeline_commands;

use ai_control_center::connect::{self, Connect, ConnectStatus, Network, Pairing};
use ai_control_center::notices::Kind;
use ai_control_center::providers::{ProviderCache, ProviderScan, ProviderSnapshot, PROVIDER_EVENT};
use ai_control_center::scheduler::{self, Scheduler};
use ai_control_center::telemetry::{Monitor, Sample, TELEMETRY_EVENT};
use settings::{Change, Locale, SettingsStore};
use state::{AppState, Snapshot, SNAPSHOT_EVENT};
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use timeline_commands::{time_machine, timeline_pick_folder, Machine};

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
        let locale_changed = matches!(change, Change::Locale(_));
        let (snapshot, changed) = app.state::<AppState>().update(change, |seconds| {
            app.state::<Monitor>()
                .set_interval(Duration::from_secs(u64::from(seconds)));
            app.state::<Connect>().set_interval(seconds);
        })?;
        if changed {
            if let Err(error) = app.emit_to("main", SNAPSHOT_EVENT, snapshot) {
                eprintln!("Failed to deliver {SNAPSHOT_EVENT}: {error}");
            }
            if locale_changed {
                let refresh = app.clone();
                let _ = app.run_on_main_thread(move || background::refresh_tray(&refresh));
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
    app: AppHandle,
    connect: State<'_, Connect>,
    id: Option<String>,
) -> Result<(), &'static str> {
    connect.revoke(id).await?;
    let background = app.state::<Arc<background::Background>>();
    background.record(
        Kind::DeviceRevoked,
        format!("revoke:{}", scheduler::now()),
        None,
    );
    Ok(())
}

#[tauri::command]
async fn ai_scheduler(
    app: AppHandle,
    action: scheduler::Action,
) -> scheduler::Result<scheduler::View> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Scheduler>().command(action))
        .await
        .map_err(|_| "internal")?
}

#[tauri::command]
async fn scheduler_summary(app: AppHandle) -> scheduler::Result<scheduler::Summary> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Scheduler>().summary())
        .await
        .map_err(|_| "internal")
}

#[tauri::command]
async fn scheduler_next(app: AppHandle) -> scheduler::Result<Option<scheduler::NextTask>> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Scheduler>().next_task())
        .await
        .map_err(|_| "storage")?
}

fn open_settings(app: &AppHandle) -> Result<SettingsStore, Box<dyn std::error::Error>> {
    let directory = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&directory)?;
    Ok(SettingsStore::open(&directory.join("settings.sqlite3"))?)
}

fn main() {
    #[cfg(all(windows, not(debug_assertions)))]
    if !webview2_available() {
        startup_failure(&"Microsoft Edge WebView2 Runtime is unavailable");
    }

    let context = tauri::generate_context!();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            background::show(app, None)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name(context.config().identifier.clone())
                .arg(background::AUTOSTART)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .on_window_event(background::window_event)
        .setup(|app| {
            let handle = app.handle().clone();
            let store = open_settings(&handle)
                .inspect_err(|error| eprintln!("Could not open settings: {error}"))
                .ok();
            let state = AppState::new(store);
            let settings = state.snapshot()?;
            let interval = settings.settings.interval_seconds;
            let connect_path = handle
                .path()
                .app_local_data_dir()
                .ok()
                .map(|directory| directory.join("ai-connect.sqlite3"));
            let connect = Connect::new(connect_path.as_deref(), interval);
            let connect_feed = connect.clone();
            let machine = Machine::new(
                handle.clone(),
                handle
                    .path()
                    .app_local_data_dir()
                    .ok()
                    .map(|path| path.join("time-machine")),
            );
            let machine_feed = machine.clone();
            let cache = ProviderCache::default();
            let scheduler_machine = machine.clone();
            let scheduler_app = handle.clone();
            let scheduler_feed = connect.clone();
            let scheduler_events = handle.clone();
            let scheduler_directory = settings
                .settings_writable
                .then(|| handle.path().app_local_data_dir().ok())
                .flatten();
            let background = Arc::new(background::Background::new(
                handle.clone(),
                scheduler_directory.as_deref(),
                connect.clone(),
            ));
            let login = std::env::args_os().any(|arg| arg == background::AUTOSTART);
            let preferences = background.preferences();
            let listener = Arc::downgrade(&background);
            let notifier: Arc<ai_control_center::notices::Sink> =
                Arc::new(move |kind, key, job| {
                    if let Some(background) = listener.upgrade() {
                        background.record(kind, key, job);
                    }
                });
            connect.set_notifier(notifier.clone());
            let provider_notifier = notifier.clone();
            let started_at = connect::now_ms();
            let scheduler = Scheduler::start(
                scheduler_directory.as_deref(),
                cache.clone(),
                Arc::new(move |input, job| {
                    scheduler_machine.scheduler_workspace(&scheduler_app, input, job)
                }),
                Arc::new(move |summary| {
                    scheduler_feed.publish_scheduler(summary);
                    let _ = scheduler_events.emit_to("main", scheduler::EVENT, summary);
                    let refresh = scheduler_events.clone();
                    let _ = scheduler_events
                        .run_on_main_thread(move || background::refresh_tray(&refresh));
                }),
                notifier,
                !login || preferences.resume_background,
            );
            let mut providers = ProviderScan::new(cache.clone());
            let mut notified_events = std::collections::VecDeque::with_capacity(64);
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
                        for event in snapshot
                            .mobile_events()
                            .into_iter()
                            .filter(|event| event.at >= started_at)
                        {
                            if notified_events.contains(&event.key) {
                                continue;
                            }
                            let kind = match event.kind {
                                "task_finished" => Kind::AgentFinished,
                                "task_error" => Kind::AgentFailed,
                                _ => continue,
                            };
                            if notified_events.len() == 64 {
                                notified_events.pop_front();
                            }
                            notified_events.push_back(event.key.clone());
                            provider_notifier(kind, event.key, None);
                        }
                        machine_feed.observe(snapshot.checkpoint_activity());
                        if let Err(error) = handle.emit_to("main", PROVIDER_EVENT, snapshot) {
                            eprintln!("Failed to deliver {PROVIDER_EVENT}: {error}");
                        }
                    }
                },
            )?;
            app.manage(cache);
            app.manage(state);
            app.manage(monitor);
            app.manage(connect.clone());
            app.manage(machine);
            app.manage(doctor_commands::Doctor::new(
                app.path().app_local_data_dir().ok(),
            ));
            app.manage(passport_commands::Passport::new(
                scheduler_directory.as_deref(),
                connect,
            ));
            app.manage(scheduler);
            app.manage(background.clone());
            let tray = background.install_tray();
            if tray.is_err() {
                background.record(Kind::SystemError, format!("tray:{started_at}"), None);
            }
            if !(login && preferences.start_hidden && tray.is_ok()) {
                background::show(&app.handle().clone(), None);
            }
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
            revoke_connect,
            ai_scheduler,
            scheduler_summary,
            scheduler_next,
            doctor_commands::ai_doctor,
            doctor_commands::doctor_cancel,
            background::background,
            time_machine,
            passport_commands::passport,
            passport_commands::passport_smart,
            passport_commands::passport_pick,
            passport_commands::passport_checkpoints,
            passport_commands::passport_import,
            passport_commands::passport_export,
            timeline_pick_folder
        ])
        .build(context);
    let app = match app {
        Ok(app) => app,
        Err(error) => startup_failure(&error),
    };
    app.run(|app, event| {
        if matches!(event, RunEvent::Exit) {
            let _ = app.state::<doctor_commands::Doctor>().cancel();
            tauri::async_runtime::block_on(app.state::<Scheduler>().stop());
            app.state::<Monitor>().stop();
            app.state::<Machine>().stop();
            let connect = app.state::<Connect>();
            tauri::async_runtime::block_on(connect.stop());
        }
    });
}

fn startup_failure(error: &impl std::fmt::Display) -> ! {
    eprintln!("Could not start AI Control Center: {error}");
    #[cfg(all(windows, not(debug_assertions)))]
    startup_message();
    std::process::exit(1);
}

#[cfg(all(windows, not(debug_assertions)))]
fn webview2_available() -> bool {
    use std::{os::windows::ffi::OsStrExt, path::PathBuf};
    use webview2_com_sys::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    use windows::{
        core::{PCWSTR, PWSTR},
        Win32::System::Com::CoTaskMemFree,
    };
    let fixed =
        std::env::var_os("WEBVIEW2_BROWSER_EXECUTABLE_FOLDER").filter(|path| !path.is_empty());
    let folder = if let Some(path) = fixed {
        let path = PathBuf::from(path);
        if !path.join("msedgewebview2.exe").is_file() {
            return false;
        }
        Some(
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>(),
        )
    } else {
        None
    };
    let mut version = PWSTR::null();
    unsafe {
        let result = GetAvailableCoreWebView2BrowserVersionString(
            PCWSTR(
                folder
                    .as_ref()
                    .map_or(std::ptr::null(), |value| value.as_ptr()),
            ),
            &mut version,
        );
        let available = result.is_ok() && !version.0.is_null();
        CoTaskMemFree(Some(version.0.cast()));
        available
    }
}

#[cfg(all(windows, not(debug_assertions)))]
fn startup_message() {
    use windows::{
        core::w,
        Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
    };
    unsafe {
        MessageBoxW(None, w!("Could not open AI Control Center. Install or repair Microsoft Edge WebView2 Runtime, then try again.\n\nНе удалось открыть AI Control Center. Установите или восстановите Microsoft Edge WebView2 Runtime и повторите попытку."),
            w!("AI Control Center"), MB_OK | MB_ICONERROR);
    }
}
