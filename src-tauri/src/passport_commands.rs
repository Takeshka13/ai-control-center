use crate::timeline_commands::{pick, Machine};
use ai_control_center::{
    passport::{self, Action, Approval, Result},
    timemachine::Timeline,
};
use serde::Deserialize;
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
    connect: ai_control_center::connect::Connect,
}

impl Passport {
    pub fn new(
        directory: Option<&std::path::Path>,
        connect: ai_control_center::connect::Connect,
    ) -> Self {
        let state = Self {
            database: directory.map(|dir| dir.join("settings.sqlite3")),
            selected: Default::default(),
            connect,
        };
        let path = state.database.clone();
        let sink = state.connect.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Some(path) = path {
                if let Ok(db) = passport::open(&path) {
                    publish_counts(&sink, &db);
                }
            }
        });
        state
    }
}

fn publish_counts(connect: &ai_control_center::connect::Connect, db: &rusqlite::Connection) {
    if let Ok(summary) = passport::summary(db) {
        connect.publish_passport(summary);
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum SmartAction {
    Scan,
    Document {
        path: String,
    },
    Apply {
        card: Option<passport::Card>,
        selection: Vec<passport::smart::Selection>,
    },
    Recommend {
        goal: String,
        kind: String,
        target: String,
    },
    LastRun,
    KeepMissing {
        path: String,
    },
}

#[tauri::command]
pub async fn passport_smart(
    state: State<'_, Passport>,
    machine: State<'_, Machine>,
    project: String,
    action: SmartAction,
) -> Result<Value> {
    let path = state.database.clone().ok_or("passport_storage")?;
    let timeline = machine.timeline.clone();
    let connect = state.connect.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = passport::open(&path)?;
        let guard = timeline.lock().map_err(|_| "passport_project")?;
        let timeline = guard
            .as_ref()
            .filter(|store| store.passport_project(&project))
            .ok_or("passport_project")?;
        let read = |path: &str| timeline.passport_source(&project, path);
        match action {
            SmartAction::Scan => passport::smart::scan(
                &mut db,
                &project,
                timeline.passport_sources(&project)?,
                read,
            ),
            SmartAction::Document { path } => passport::smart::document(&db, &project, &path, read),
            SmartAction::Apply { card, selection } => {
                let result = passport::smart::apply(&mut db, &project, card, selection, read)?;
                publish_counts(&connect, &db);
                Ok(result)
            }
            SmartAction::Recommend { goal, kind, target } => {
                passport::smart::recommend(&db, &project, &goal, &kind, &target)
            }
            SmartAction::LastRun => passport::smart::last_run(&db, &project),
            SmartAction::KeepMissing { path } => {
                passport::smart::keep_missing(&db, &project, &path, read)
            }
        }
    })
    .await
    .map_err(|_| "internal")?
}

pub(crate) fn owner(app: &AppHandle) -> isize {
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
    let connect = state.connect.clone();
    tauri::async_runtime::spawn_blocking(move || {
        {
            let guard = timeline.lock().map_err(|_| "passport_project")?;
            let timeline = guard
                .as_ref()
                .filter(|db| db.passport_project(&project))
                .ok_or("passport_project")?;
            if let Some(ids) = action.checkpoint_ids() {
                if ids.len() > 24
                    || !ids
                        .iter()
                        .all(|id| timeline.passport_checkpoint(&project, id))
                {
                    return Err("passport_checkpoint");
                }
            }
        }
        let mut db = passport::open(&path)?;
        let updated = action.affects_counts();
        let result = passport::execute(&mut db, &project, action)?;
        if updated {
            publish_counts(&connect, &db);
        }
        Ok(result)
    })
    .await
    .map_err(|_| "internal")?
}

#[tauri::command]
pub async fn passport_checkpoints(
    state: State<'_, Passport>,
    machine: State<'_, Machine>,
    project: String,
) -> Result<Value> {
    let path = state.database.clone().ok_or("passport_storage")?;
    let timeline = machine.timeline.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let checkpoints = timeline
            .lock()
            .map_err(|_| "passport_project")?
            .as_ref()
            .ok_or("passport_project")?
            .history(&project)
            .map_err(|_| "passport_project")?;
        let db = passport::open(&path)?;
        let mut query = passport::sql(db.prepare(
            "SELECT max(r.id) FROM scheduler_runs r JOIN scheduler_jobs j ON j.id=r.job
            WHERE r.checkpoint=?1 AND j.project=?2",
        ))?;
        let results = checkpoints
            .into_iter()
            .map(|checkpoint| {
                let run: Option<i64> = passport::sql(
                    query.query_row(rusqlite::params![checkpoint.id, project], |row| row.get(0)),
                )?;
                Ok(json!({"checkpoint":checkpoint,"run":run}))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(json!(results))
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
    let connect = state.connect.clone();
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
        let mut db = passport::open(&path)?;
        let result = passport::import(&mut db, &project, &source, &text, &hash, &mode)?;
        selected.take();
        publish_counts(&connect, &db);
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
        let mut db = passport::open(&path)?;
        let tx = passport::sql(db.transaction())?;
        let preview = passport::approve(&tx, &project, &approval)?;
        passport::history::record(&tx, &project, &approval.spec, &preview)?;
        passport::sql(tx.commit())?;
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
pub(crate) fn clipboard(owner: isize, text: &str) -> Result<()> {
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
pub(crate) fn clipboard(_: isize, _: &str) -> Result<()> {
    Err("passport_clipboard")
}
