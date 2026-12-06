use crate::{settings::Locale, state::AppState};
use ai_control_center::{
    connect::Connect,
    notices::{self, Kind, Preferences},
    scheduler::{self, Scheduler},
};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use tauri::{
    menu::{Menu, MenuBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

const TRAY: &str = "acc-background";
const ROUTE: &str = "acc://app/route";
pub const AUTOSTART: &str = "--acc-autostart";

#[derive(Clone)]
pub struct Background {
    store: Option<Arc<notices::Store>>,
    app: AppHandle,
    connect: Connect,
    settings_write: Arc<Mutex<()>>,
}

impl Background {
    pub fn new(app: AppHandle, directory: Option<&Path>, connect: Connect) -> Self {
        let store = directory
            .and_then(|path| notices::Store::open(&path.join("settings.sqlite3")).ok())
            .map(Arc::new);
        Self {
            store,
            app,
            connect,
            settings_write: Arc::default(),
        }
    }

    pub fn preferences(&self) -> Preferences {
        self.store
            .as_ref()
            .map_or_else(Preferences::default, |store| store.preferences())
    }

    pub fn record(&self, kind: Kind, key: String, job: Option<i64>) {
        let Some(store) = &self.store else {
            return;
        };
        let Ok(Some(event)) = store.record(
            kind,
            &format!("{}:{key}", kind.code()),
            job,
            scheduler::now(),
        ) else {
            return;
        };
        self.connect.publish_notice(event);
        let _ = self.app.emit_to("main", notices::EVENT, ());
        if store.preferences().allows(kind, notices::local_minute()) {
            let _ = self
                .app
                .notification()
                .builder()
                .title("AI Control Center")
                .body(native_text(kind, locale(&self.app)))
                .show();
        }
    }

    pub fn install_tray(&self) -> tauri::Result<()> {
        let mut builder = TrayIconBuilder::with_id(TRAY)
            .tooltip("AI Control Center")
            .menu(&tray_menu(&self.app)?)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id().as_ref() {
                "acc-open" => show(app, None),
                "acc-dashboard" => show(app, Some("dashboard")),
                "acc-scheduler" | "acc-active" => show(app, Some("scheduler")),
                "acc-connect" => show(app, Some("connect")),
                "acc-settings" => show(app, Some("settings")),
                "acc-pause" => {
                    let app = app.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        let _ = app.state::<Scheduler>().toggle_pause();
                        let _ = app.clone().run_on_main_thread(move || refresh_tray(&app));
                    });
                }
                "acc-exit" => request_exit(app),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    show(tray.app_handle(), None);
                }
            });
        if let Some(icon) = self.app.default_window_icon() {
            builder = builder.icon(icon.clone());
        }
        builder.build(&self.app)?;
        Ok(())
    }
}

fn locale(app: &AppHandle) -> Locale {
    app.try_state::<AppState>()
        .and_then(|state| state.snapshot().ok())
        .map_or(Locale::En, |snapshot| snapshot.settings.locale)
}

fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let ru = locale(app) == Locale::Ru;
    let summary = app
        .try_state::<Scheduler>()
        .map(|scheduler| scheduler.summary())
        .unwrap_or_default();
    let active = if ru {
        format!("Активных заданий: {}", summary.running)
    } else {
        format!("Active tasks: {}", summary.running)
    };
    let paused = summary.status == scheduler::Mode::Paused;
    MenuBuilder::new(app)
        .text(
            "acc-open",
            if ru {
                "Открыть AI Control Center"
            } else {
                "Open AI Control Center"
            },
        )
        .separator()
        .text("acc-dashboard", if ru { "Обзор" } else { "Dashboard" })
        .text("acc-scheduler", "AI Scheduler")
        .text("acc-connect", "AI Connect")
        .text(
            "acc-pause",
            match (ru, paused) {
                (true, true) => "Возобновить очередь",
                (true, false) => "Приостановить очередь",
                (false, true) => "Resume queue",
                (false, false) => "Pause queue",
            },
        )
        .text("acc-active", active)
        .text("acc-settings", if ru { "Настройки" } else { "Settings" })
        .separator()
        .text(
            "acc-exit",
            if ru {
                "Завершить приложение"
            } else {
                "Quit AI Control Center"
            },
        )
        .build()
}

pub fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY), tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn show(app: &AppHandle, section: Option<&str>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        if let Some(section) = section {
            let _ = window.emit(ROUTE, section);
        }
    }
}

pub fn window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    if window.label() != "main" {
        return;
    }
    api.prevent_close();
    let app = window.app_handle();
    if app.state::<Arc<Background>>().preferences().tray_on_close && app.tray_by_id(TRAY).is_some()
    {
        let _ = window.hide();
    } else {
        request_exit(app);
    }
}

fn request_exit(app: &AppHandle) {
    let active = app.state::<Scheduler>().suspend_for_exit();
    if active && !confirm_exit(app) {
        app.state::<Scheduler>().abort_exit();
        return;
    }
    app.exit(0);
}

#[cfg(windows)]
fn confirm_exit(app: &AppHandle) -> bool {
    use windows::{
        core::w,
        Win32::UI::WindowsAndMessaging::{
            MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
        },
    };
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok());
    let body = if locale(app) == Locale::Ru {
        w!("Активные задания будут прерваны. Завершить AI Control Center?")
    } else {
        w!("Active tasks will be interrupted. Quit AI Control Center?")
    };
    unsafe {
        MessageBoxW(
            owner,
            body,
            w!("AI Control Center"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}

#[cfg(not(windows))]
fn confirm_exit(_: &AppHandle) -> bool {
    false
}

#[derive(Serialize)]
pub struct View {
    #[serde(flatten)]
    notifications: notices::View,
    autostart: bool,
}

#[tauri::command]
pub async fn background(app: AppHandle, action: notices::Action) -> Result<View, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        let background = app.state::<Arc<Background>>();
        let store = background.store.as_ref().ok_or("storage")?;
        let _write = background.settings_write.lock().map_err(|_| "storage")?;
        let login = app.autolaunch();
        let registered = login.is_enabled().map_err(|_| "autostart")?;
        if let notices::Action::Preferences {
            preferences,
            autostart,
        } = &action
        {
            if !preferences.valid() {
                return Err("invalid");
            }
            if *autostart != registered {
                if *autostart {
                    login.enable()
                } else {
                    login.disable()
                }
                .map_err(|_| "autostart")?;
                if login.is_enabled().ok() != Some(*autostart) {
                    return Err("autostart");
                }
                if let Err(error) = store.command(action) {
                    let _ = if registered {
                        login.enable()
                    } else {
                        login.disable()
                    };
                    eprintln!("Background preferences: {error}");
                    return Err("storage");
                }
                let notifications = store
                    .command(notices::Action::View)
                    .map_err(|_| "storage")?;
                return Ok(View {
                    notifications,
                    autostart: !registered,
                });
            }
        }
        let notifications = store.command(action).map_err(|_| "storage")?;
        Ok(View {
            notifications,
            autostart: registered,
        })
    })
    .await
    .map_err(|_| "storage")?
}

fn native_text(kind: Kind, locale: Locale) -> &'static str {
    let (en, ru) = match kind {
        Kind::Started => ("Task started", "Задание начато"),
        Kind::Completed | Kind::AgentFinished => ("Task completed", "Задание завершено"),
        Kind::Failed | Kind::AgentFailed => ("Task failed", "Ошибка задания"),
        Kind::Cancelled => ("Task cancelled", "Задание отменено"),
        Kind::TimedOut => ("Task timed out", "Истёк таймаут задания"),
        Kind::Confirmation => ("Attention required", "Требуется подтверждение"),
        Kind::QuotaBlocked => ("Codex quota reached", "Достигнут лимит Codex"),
        Kind::QuotaResetSoon => (
            "Observed quota reset time is approaching",
            "Приближается наблюдаемое время сброса квоты",
        ),
        Kind::QuotaAvailable => (
            "Codex quota available",
            "Доступность квоты Codex подтверждена",
        ),
        Kind::Checkpoint => ("Checkpoint created", "Контрольная точка создана"),
        Kind::CheckpointFailed => ("Checkpoint failed", "Не удалось создать контрольную точку"),
        Kind::PhoneConnected => ("Phone connected", "Телефон подключён"),
        Kind::DeviceRevoked => ("Device access revoked", "Доступ устройства отозван"),
        Kind::SystemError => ("System error", "Системная ошибка"),
    };
    if locale == Locale::Ru {
        ru
    } else {
        en
    }
}
