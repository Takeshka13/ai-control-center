use ai_control_center::timemachine::{Activity, Progress, Timeline};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager, State};

const EVENT: &str = "acc://timeline/progress";

#[derive(Clone)]
pub struct Machine {
    pub(crate) timeline: Arc<Mutex<Option<Timeline>>>,
    observations: SyncSender<Message>,
    worker: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    stopping: Arc<AtomicBool>,
}

enum Message {
    Observe(Activity),
    Stop,
}

impl Machine {
    pub fn new(app: AppHandle, path: Option<PathBuf>) -> Self {
        let timeline = Arc::new(Mutex::new(None));
        let store = timeline.clone();
        let (observations, receiver) = mpsc::sync_channel(8);
        let stopping = Arc::new(AtomicBool::new(false));
        let worker_stopping = stopping.clone();
        let worker = std::thread::Builder::new()
            .name("timeline".into())
            .spawn(move || {
                if let Some(path) = path {
                    match Timeline::open(&path) {
                        Ok(timeline) => {
                            if let Ok(mut slot) = store.lock() {
                                *slot = Some(timeline);
                            }
                        }
                        Err(error) => {
                            let _ = app.emit_to(
                                "main",
                                EVENT,
                                json!({"phase":"unavailable","error":error.code()}),
                            );
                        }
                    }
                }
                while let Ok(Message::Observe(event)) = receiver.recv() {
                    if worker_stopping.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(mut slot) = store.lock() else {
                        break;
                    };
                    let Some(timeline) = slot.as_mut() else {
                        break;
                    };
                    let result = timeline.observe(event, &|report| publish(&app, report));
                    drop(slot);
                    if matches!(result, Ok(true)) || result.is_err() {
                        finish(&app, result.as_ref().err().map(|error| error.code()));
                        checkpoint_notice(&app, result.is_ok(), "observed");
                    }
                }
            })
            .ok();
        Self {
            timeline,
            observations,
            worker: Arc::new(Mutex::new(worker)),
            stopping,
        }
    }

    pub fn observe(&self, events: impl Iterator<Item = Activity>) {
        for event in events.take(8) {
            let _ = self.observations.try_send(Message::Observe(event));
        }
    }

    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Release);
        if let Some(worker) = self.worker.lock().ok().and_then(|mut slot| slot.take()) {
            let _ = self.observations.send(Message::Stop);
            let _ = worker.join();
        }
        if let Ok(mut timeline) = self.timeline.lock() {
            timeline.take();
        }
    }

    pub fn scheduler_workspace(
        &self,
        app: &AppHandle,
        input: &ai_control_center::scheduler::JobInput,
        job: i64,
    ) -> ai_control_center::scheduler::Result<ai_control_center::scheduler::Workspace> {
        let mut slot = self.timeline.lock().map_err(|_| "project")?;
        let timeline = slot.as_mut().ok_or("project")?;
        let result =
            timeline.scheduler_workspace(&input.project, job, input.checkpoint, &|report| {
                publish(app, report)
            });
        if input.checkpoint {
            finish(app, result.as_ref().err().map(|error| error.code()));
        }
        let mut workspace = result.map_err(|_| {
            if input.checkpoint {
                "checkpoint"
            } else {
                "project"
            }
        })?;
        drop(slot);
        if input.access == ai_control_center::scheduler::Access::WorkspaceWrite {
            let checkpoint = workspace.checkpoint.clone().ok_or("checkpoint")?;
            let project = input.project.clone();
            let timeline = self.timeline.clone();
            workspace.compare = Some(Box::new(move || {
                let changes = timeline
                    .lock()
                    .ok()
                    .and_then(|store| {
                        store
                            .as_ref()
                            .and_then(|store| store.compare(&project, &checkpoint, None).ok())
                    })
                    .map(|comparison| comparison.scheduler_changes());
                ai_control_center::scheduler::RunComparison {
                    project,
                    checkpoint,
                    changes,
                }
            }));
        }
        Ok(workspace)
    }
}

fn publish(app: &AppHandle, progress: Progress<'_>) {
    let _ = app.emit_to("main", EVENT, &progress);
}

fn finish(app: &AppHandle, error: Option<&str>) {
    let _ = app.emit_to("main", EVENT, json!({ "phase": "done", "error": error }));
}

fn checkpoint_notice(app: &AppHandle, success: bool, key: &str) {
    use ai_control_center::notices::Kind;
    if let Some(background) = app.try_state::<Arc<crate::background::Background>>() {
        background.record(
            if success {
                Kind::Checkpoint
            } else {
                Kind::CheckpointFailed
            },
            format!("timeline:{key}:{}", ai_control_center::scheduler::now()),
            None,
        );
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Action {
    Projects,
    Settings {
        project: String,
        exclusions: String,
        automatic: bool,
    },
    History {
        project: String,
    },
    Capture {
        project: String,
        name: String,
        description: String,
    },
    Compare {
        project: String,
        left: String,
        right: Option<String>,
    },
    Text {
        project: String,
        left: String,
        right: Option<String>,
        path: String,
    },
    Preview {
        project: String,
        checkpoint: String,
        selected: Option<Vec<String>>,
        remove: bool,
    },
    Restore {
        token: String,
        confirm: bool,
        remove_confirmed: bool,
    },
    Recoveries {
        project: String,
    },
    Rollback {
        project: String,
        recovery: String,
        confirm: bool,
    },
    Delete {
        project: String,
        checkpoint: String,
        confirm: bool,
    },
}

fn value<T: Serialize>(
    result: ai_control_center::timemachine::Result<T>,
) -> Result<Value, &'static str> {
    serde_json::to_value(result.map_err(|error| error.code())?).map_err(|_| "internal")
}

#[tauri::command]
pub async fn time_machine(
    app: AppHandle,
    state: State<'_, Machine>,
    action: Action,
) -> Result<Value, &'static str> {
    let store = state.timeline.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = store.lock().map_err(|_| "unavailable")?;
        let timeline = slot.as_mut().ok_or("unavailable")?;
        let progress = |report: Progress<'_>| publish(&app, report);
        let capture = matches!(&action, Action::Capture { .. });
        let long = capture || matches!(&action, Action::Restore { .. });
        let result = match action {
            Action::Projects => value(timeline.projects()),
            Action::Settings {
                project,
                exclusions,
                automatic,
            } => value(timeline.settings(&project, &exclusions, automatic)),
            Action::History { project } => value(timeline.history(&project)),
            Action::Capture {
                project,
                name,
                description,
            } => value(timeline.capture(&project, &name, &description, &progress)),
            Action::Compare {
                project,
                left,
                right,
            } => value(timeline.compare(&project, &left, right.as_deref())),
            Action::Text {
                project,
                left,
                right,
                path,
            } => value(timeline.text(&project, &left, right.as_deref(), &path)),
            Action::Preview {
                project,
                checkpoint,
                selected,
                remove,
            } => value(timeline.prepare(&project, &checkpoint, selected.as_deref(), remove)),
            Action::Restore {
                token,
                confirm,
                remove_confirmed,
            } => value(timeline.restore(&token, confirm, remove_confirmed, &progress)),
            Action::Recoveries { project } => value(timeline.recoveries(&project)),
            Action::Rollback {
                project,
                recovery,
                confirm,
            } => value(timeline.rollback(&project, &recovery, confirm)),
            Action::Delete {
                project,
                checkpoint,
                confirm: true,
            } => value(timeline.delete(&project, &checkpoint)),
            Action::Delete { confirm: false, .. } => Err("confirmation_required"),
        };
        drop(slot);
        if long {
            finish(&app, result.as_ref().err().copied());
        }
        if capture {
            checkpoint_notice(&app, result.is_ok(), "manual");
        }
        result
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub async fn timeline_pick_folder(
    app: AppHandle,
    state: State<'_, Machine>,
) -> Result<Value, &'static str> {
    let store = state.timeline.clone();
    #[cfg(windows)]
    let owner = app
        .get_webview_window("main")
        .and_then(|window| window.hwnd().ok())
        .map_or(0, |hwnd| hwnd.0 as isize);
    #[cfg(not(windows))]
    let owner = {
        let _ = app;
        0
    };
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = pick(owner, true)? else {
            return Ok(Value::Null);
        };
        let mut slot = store.lock().map_err(|_| "unavailable")?;
        value(slot.as_mut().ok_or("unavailable")?.add(&path))
    })
    .await
    .map_err(|_| "internal")?
}

#[cfg(windows)]
pub(crate) fn pick(owner: isize, folders: bool) -> Result<Option<PathBuf>, &'static str> {
    use windows::Win32::{
        Foundation::HWND,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
            FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        },
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "folder_dialog")?;
        let result = (|| {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(
                dialog.GetOptions()?
                    | (if folders {
                        FOS_PICKFOLDERS
                    } else {
                        FOS_FILEMUSTEXIST
                    })
                    | FOS_FORCEFILESYSTEM
                    | FOS_PATHMUSTEXIST,
            )?;
            if let Err(error) = dialog.Show(Some(HWND(owner as *mut _))) {
                if error.code().0 as u32 == 0x8007_04c7 {
                    return Ok(None);
                }
                return Err(error);
            }
            let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let utf16 = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            Ok(Some(PathBuf::from(utf16?)))
        })();
        CoUninitialize();
        result.map_err(|_: windows::core::Error| "folder_dialog")
    }
}

#[cfg(not(windows))]
pub(crate) fn pick(_: isize, _: bool) -> Result<Option<PathBuf>, &'static str> {
    Err("windows_only")
}
