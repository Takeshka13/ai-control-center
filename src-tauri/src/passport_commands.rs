use crate::timeline_commands::{pick, Machine};
use ai_control_center::{
    passport::{self, Action, Approval, Result},
    timemachine::Timeline,
};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State};

struct Document {
    project: String,
    path: PathBuf,
}

pub struct Passport {
    pub database: Option<PathBuf>,
    selected: Arc<Mutex<Option<Document>>>,
}

impl Passport {
    pub fn new(directory: Option<&std::path::Path>) -> Self {
        Self {
            database: directory.map(|dir| dir.join("settings.sqlite3")),
            selected: Default::default(),
        }
    }
}

fn owner(app: &AppHandle) -> isize {
    #[cfg(windows)]
    {
        app.get_webview_window("main")
            .and_then(|window| window.hwnd().ok())
            .map_or(0, |hwnd| hwnd.0 as isize)
    }
    #[cfg(not(windows))]
    {
        let _ = app;
        0
    }
}

#[tauri::command]
pub async fn passport(
    state: State<'_, Passport>,
    machine: State<'_, Machine>,
    project: String,
    action: Action,
) -> Result<Value> {
    let path = state.database.clone().ok_or("passport_storage")?;
    let timeline = machine.timeline.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !timeline
            .lock()
            .map_err(|_| "passport_project")?
            .as_ref()
            .is_some_and(|db| db.passport_project(&project))
        {
            return Err("passport_project");
        }
        passport::execute(&mut passport::open(&path)?, &project, action)
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub async fn passport_pick(
    app: AppHandle,
    state: State<'_, Passport>,
    machine: State<'_, Machine>,
    project: String,
) -> Result<Value> {
    let path = state.database.clone().ok_or("passport_storage")?;
    let timeline = machine.timeline.clone();
    let selected = state.selected.clone();
    let owner = owner(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = pick(owner, false)? else {
            return Ok(Value::Null);
        };
        let (source, text) = timeline
            .lock()
            .map_err(|_| "passport_project")?
            .as_ref()
            .ok_or("passport_project")?
            .passport_document(&project, &file)?;
        let review = passport::import_review(&passport::open(&path)?, &project, &source, &text)?;
        *selected.lock().map_err(|_| "internal")? = Some(Document {
            project,
            path: file,
        });
        Ok(review)
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub async fn passport_import(
    state: State<'_, Passport>,
    machine: State<'_, Machine>,
    project: String,
    hash: String,
    mode: String,
) -> Result<Value> {
    let path = state.database.clone().ok_or("passport_storage")?;
    let timeline = machine.timeline.clone();
    let selected = state.selected.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut selected = selected.lock().map_err(|_| "internal")?;
        let file = selected
            .as_ref()
            .filter(|file| file.project == project)
            .ok_or("passport_file")?;
        let (source, text) = timeline
            .lock()
            .map_err(|_| "passport_project")?
            .as_ref()
            .ok_or("passport_project")?
            .passport_document(&project, &file.path)?;
        let result = passport::import(
            &mut passport::open(&path)?,
            &project,
            &source,
            &text,
            &hash,
            &mode,
        )?;
        selected.take();
        Ok(result)
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub async fn passport_export(
    app: AppHandle,
    state: State<'_, Passport>,
    machine: State<'_, Machine>,
    project: String,
    approval: Approval,
    copy: bool,
) -> Result<Value> {
    let path = state.database.clone().ok_or("passport_storage")?;
    let timeline = machine.timeline.clone();
    let owner = owner(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let folder = if copy {
            None
        } else {
            let Some(folder) = pick(owner, true)? else {
                return Ok(Value::Null);
            };
            Some(folder)
        };
        if !timeline
            .lock()
            .map_err(|_| "passport_project")?
            .as_ref()
            .is_some_and(|db| db.passport_project(&project))
        {
            return Err("passport_project");
        }
        let preview = passport::approve(&passport::open(&path)?, &project, &approval)?;
        if let Some(folder) = folder {
            Timeline::passport_export(&folder, preview.file_name, &preview.content)?;
            Ok(json!(preview.file_name))
        } else {
            clipboard(owner, &preview.content)?;
            Ok(Value::Null)
        }
    })
    .await
    .map_err(|_| "internal")?
}

#[cfg(windows)]
fn clipboard(owner: isize, text: &str) -> Result<()> {
    use windows::Win32::{
        Foundation::{GlobalFree, HANDLE, HWND},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
    };
    const CF_UNICODETEXT: u32 = 13;
    if owner == 0 || text.contains('\0') {
        return Err("passport_clipboard");
    }
    let bytes: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len() * size_of::<u16>())
            .map_err(|_| "passport_clipboard")?;
        let copied = (|| {
            let destination = GlobalLock(memory).cast::<u16>();
            if destination.is_null() {
                return Err("passport_clipboard");
            }
            destination.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            let _ = GlobalUnlock(memory);
            OpenClipboard(Some(HWND(owner as *mut _))).map_err(|_| "passport_clipboard")?;
            let result = EmptyClipboard()
                .and_then(|_| SetClipboardData(CF_UNICODETEXT, Some(HANDLE(memory.0))));
            let _ = CloseClipboard();
            result.map_err(|_| "passport_clipboard").map(|_| ())
        })();
        if copied.is_err() {
            let _ = GlobalFree(Some(memory));
        }
        copied
    }
}

#[cfg(not(windows))]
fn clipboard(_: isize, _: &str) -> Result<()> {
    Err("passport_clipboard")
}
