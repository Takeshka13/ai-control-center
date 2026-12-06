use chrono::{Local, Timelike};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Mutex, time::Duration};

pub const EVENT: &str = "acc://notices/changed";
const RETAIN: i64 = 250;
pub type Sink = dyn Fn(Kind, String, Option<i64>) + Send + Sync;

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Started,
    Completed,
    Failed,
    Cancelled,
    TimedOut,
    Confirmation,
    QuotaBlocked,
    QuotaResetSoon,
    QuotaAvailable,
    Checkpoint,
    CheckpointFailed,
    PhoneConnected,
    DeviceRevoked,
    SystemError,
    AgentFinished,
    AgentFailed,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::TimedOut => "timedOut",
            Self::Confirmation => "confirmation",
            Self::QuotaBlocked => "quotaBlocked",
            Self::QuotaResetSoon => "quotaResetSoon",
            Self::QuotaAvailable => "quotaAvailable",
            Self::Checkpoint => "checkpoint",
            Self::CheckpointFailed => "checkpointFailed",
            Self::PhoneConnected => "phoneConnected",
            Self::DeviceRevoked => "deviceRevoked",
            Self::SystemError => "systemError",
            Self::AgentFinished => "agentFinished",
            Self::AgentFailed => "agentFailed",
        }
    }

    fn category(self) -> &'static str {
        match self {
            Self::Checkpoint | Self::CheckpointFailed => "timeline",
            Self::PhoneConnected => "connect",
            Self::DeviceRevoked => "security",
            Self::SystemError => "system",
            Self::AgentFinished | Self::AgentFailed => "tasks",
            _ => "scheduler",
        }
    }

    fn severity(self) -> &'static str {
        match self {
            Self::Failed
            | Self::TimedOut
            | Self::CheckpointFailed
            | Self::SystemError
            | Self::AgentFailed => "error",
            Self::Confirmation
            | Self::QuotaBlocked
            | Self::QuotaResetSoon
            | Self::DeviceRevoked => "warning",
            _ => "info",
        }
    }

    pub fn mobile(self) -> bool {
        matches!(
            self,
            Self::Started
                | Self::Completed
                | Self::Failed
                | Self::TimedOut
                | Self::Confirmation
                | Self::QuotaBlocked
                | Self::Checkpoint
                | Self::CheckpointFailed
        )
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub tray_on_close: bool,
    pub start_hidden: bool,
    pub resume_background: bool,
    pub task_complete: bool,
    pub errors: bool,
    pub quotas: bool,
    pub checkpoints: bool,
    pub devices: bool,
    pub do_not_disturb: bool,
    pub quiet: bool,
    pub quiet_from: u16,
    pub quiet_until: u16,
}

pub fn in_window(minute: u16, start: u16, end: u16) -> bool {
    if start < end {
        (start..end).contains(&minute)
    } else {
        start != end && (minute >= start || minute < end)
    }
}

pub fn local_minute() -> u16 {
    let time = Local::now();
    (time.hour() * 60 + time.minute()) as u16
}

impl Preferences {
    pub fn valid(self) -> bool {
        self.quiet_from < 1440
            && self.quiet_until < 1440
            && (!self.quiet || self.quiet_from != self.quiet_until)
    }

    pub fn allows(self, kind: Kind, minute: u16) -> bool {
        if self.do_not_disturb
            || (self.quiet && in_window(minute, self.quiet_from, self.quiet_until))
        {
            return false;
        }
        match kind {
            Kind::Completed | Kind::AgentFinished => self.task_complete,
            Kind::Failed
            | Kind::AgentFailed
            | Kind::TimedOut
            | Kind::CheckpointFailed
            | Kind::SystemError
            | Kind::Confirmation => self.errors,
            Kind::QuotaBlocked | Kind::QuotaResetSoon | Kind::QuotaAvailable => self.quotas,
            Kind::Checkpoint => self.checkpoints,
            Kind::PhoneConnected | Kind::DeviceRevoked => self.devices,
            _ => false,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    id: i64,
    kind: String,
    category: String,
    severity: String,
    at: i64,
    read: bool,
    job: Option<i64>,
}

#[derive(Clone, Copy, Serialize)]
pub struct MobileNotice {
    pub id: i64,
    pub at: i64,
    pub kind: Kind,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub preferences: Preferences,
    unread: usize,
    items: Vec<Notice>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Action {
    View,
    Read {
        id: i64,
        read: bool,
    },
    ReadAll,
    Remove {
        id: i64,
    },
    Clear,
    Preferences {
        preferences: Preferences,
        autostart: bool,
    },
}

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    fn init(db: Connection) -> rusqlite::Result<Self> {
        db.busy_timeout(Duration::from_secs(1))?;
        db.execute_batch("BEGIN IMMEDIATE;
            CREATE TABLE IF NOT EXISTS background_preferences (id INTEGER PRIMARY KEY CHECK(id=1), data TEXT NOT NULL) STRICT;
            INSERT OR IGNORE INTO background_preferences VALUES(1,'{}');
            CREATE TABLE IF NOT EXISTS notification_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, category TEXT NOT NULL,
                severity TEXT NOT NULL, at INTEGER NOT NULL, read INTEGER NOT NULL DEFAULT 0, job INTEGER
            ) STRICT;
            CREATE TABLE IF NOT EXISTS notification_dedup (key TEXT PRIMARY KEY, at INTEGER NOT NULL) STRICT;
            COMMIT;")?;
        Ok(Self(Mutex::new(db)))
    }

    pub fn preferences(&self) -> Preferences {
        self.0
            .lock()
            .ok()
            .and_then(|db| Self::read_preferences(&db).ok())
            .unwrap_or_default()
    }

    fn read_preferences(db: &Connection) -> rusqlite::Result<Preferences> {
        let data: String = db.query_row(
            "SELECT data FROM background_preferences WHERE id=1",
            [],
            |r| r.get(0),
        )?;
        serde_json::from_str(&data).map_err(|_| rusqlite::Error::InvalidQuery)
    }

    pub fn command(&self, action: Action) -> rusqlite::Result<View> {
        let db = self.0.lock().map_err(|_| rusqlite::Error::InvalidQuery)?;
        match action {
            Action::View => {}
            Action::Read { id, read } => {
                db.execute(
                    "UPDATE notification_history SET read=?2 WHERE id=?1",
                    params![id, read],
                )?;
            }
            Action::ReadAll => {
                db.execute("UPDATE notification_history SET read=1 WHERE read=0", [])?;
            }
            Action::Remove { id } => {
                db.execute("DELETE FROM notification_history WHERE id=?1", [id])?;
            }
            Action::Clear => {
                db.execute("DELETE FROM notification_history", [])?;
            }
            Action::Preferences { preferences, .. } => {
                if !preferences.valid() {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                let data = serde_json::to_string(&preferences)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
                db.execute(
                    "UPDATE background_preferences SET data=?1 WHERE id=1",
                    [data],
                )?;
            }
        }
        let mut query = db.prepare("SELECT id,kind,category,severity,at,read,job FROM notification_history ORDER BY id DESC")?;
        let items: Vec<_> = query
            .query_map([], |r| {
                Ok(Notice {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    category: r.get(2)?,
                    severity: r.get(3)?,
                    at: r.get(4)?,
                    read: r.get(5)?,
                    job: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(View {
            unread: items.iter().filter(|row| !row.read).count(),
            items,
            preferences: Self::read_preferences(&db)?,
        })
    }

    pub fn record(
        &self,
        kind: Kind,
        key: &str,
        job: Option<i64>,
        at: i64,
    ) -> rusqlite::Result<Option<MobileNotice>> {
        let mut db = self.0.lock().map_err(|_| rusqlite::Error::InvalidQuery)?;
        let tx = db.transaction()?;
        let changed = tx.execute(
            "INSERT OR IGNORE INTO notification_dedup VALUES(?1,?2)",
            params![key, at],
        )?;
        if changed != 1 {
            return Ok(None);
        }
        tx.execute("INSERT INTO notification_history(kind,category,severity,at,job) VALUES(?1,?2,?3,?4,?5)",
            params![kind.code(),kind.category(),kind.severity(),at,job])?;
        let id = tx.last_insert_rowid();
        tx.execute(
            "DELETE FROM notification_history WHERE id <= ?1-?2",
            params![id, RETAIN],
        )?;
        tx.execute("DELETE FROM notification_dedup WHERE key IN (SELECT key FROM notification_dedup ORDER BY rowid DESC LIMIT -1 OFFSET 2048)", [])?;
        tx.commit()?;
        Ok(Some(MobileNotice { id, at, kind }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_and_dedup_have_independent_retention() {
        let store = Store::init(Connection::open_in_memory().unwrap()).unwrap();
        for id in 0..300 {
            assert!(store
                .record(Kind::Started, &id.to_string(), Some(id), id)
                .unwrap()
                .is_some());
        }
        store.command(Action::ReadAll).unwrap();
        let view = store.command(Action::View).unwrap();
        assert_eq!(view.items.len(), RETAIN as usize);
        assert_eq!(view.unread, 0);
        store.command(Action::Clear).unwrap();
        assert!(store
            .record(Kind::Started, "299", Some(299), 301)
            .unwrap()
            .is_none());
    }

    #[test]
    fn quiet_hours_cross_midnight_and_do_not_disturb_wins() {
        let mut p = Preferences {
            task_complete: true,
            quiet: true,
            quiet_from: 1320,
            quiet_until: 420,
            ..Default::default()
        };
        assert!(!p.allows(Kind::Completed, 0));
        assert!(p.allows(Kind::Completed, 420));
        assert!(!p.allows(Kind::Completed, 1320));
        p.do_not_disturb = true;
        assert!(!p.allows(Kind::Completed, 720));
    }

    #[test]
    fn mobile_notice_has_no_job_or_content() {
        let event = MobileNotice {
            id: 3,
            at: 5,
            kind: Kind::Completed,
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            serde_json::json!({"id":3,"at":5,"kind":"completed"})
        );
        assert!(!Kind::PhoneConnected.mobile());
    }

    #[test]
    fn background_preferences_survive_reopening_the_settings_database() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.sqlite3");
        let store = Store::open(&path).unwrap();
        assert!(!store.preferences().tray_on_close);
        assert!(!store.preferences().start_hidden);
        store
            .command(Action::Preferences {
                preferences: Preferences {
                    tray_on_close: true,
                    start_hidden: true,
                    resume_background: false,
                    ..Default::default()
                },
                autostart: false,
            })
            .unwrap();
        drop(store);
        let saved = Store::open(&path).unwrap().preferences();
        assert!(saved.tray_on_close && saved.start_hidden && !saved.resume_background);
    }
}
