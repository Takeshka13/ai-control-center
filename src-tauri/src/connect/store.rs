use super::auth::DeviceView;
use rusqlite::{params, Connection, TransactionBehavior};
use std::{path::Path, time::Duration};

pub struct Store(Connection);

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::new(Connection::open(path)?)
    }

    fn new(mut connection: Connection) -> rusqlite::Result<Self> {
        connection.busy_timeout(Duration::from_secs(1))?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        match transaction.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))? {
            0 => {
                transaction.execute_batch(
                    "CREATE TABLE connect_settings (
                    id INTEGER PRIMARY KEY CHECK(id=1), ip TEXT, port INTEGER NOT NULL
                ) STRICT;
                INSERT INTO connect_settings VALUES(1, NULL, 45827);
                CREATE TABLE devices (
                    id TEXT PRIMARY KEY, paired_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL,
                    revoked INTEGER NOT NULL CHECK(revoked IN (0,1))
                ) STRICT;",
                )?;
                transaction.pragma_update(None, "user_version", 1)?;
            }
            1 => {}
            _ => return Err(rusqlite::Error::InvalidQuery),
        }
        transaction.commit()?;
        Ok(Self(connection))
    }

    pub fn settings(&self) -> rusqlite::Result<(Option<String>, u16)> {
        self.0.query_row(
            "SELECT ip, port FROM connect_settings WHERE id=1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    pub fn save_settings(&self, ip: &str, port: u16) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE connect_settings SET ip=?1, port=?2 WHERE id=1",
            params![ip, port],
        )?;
        Ok(())
    }

    pub fn paired(&mut self, device: &DeviceView) -> rusqlite::Result<()> {
        let tx = self.0.transaction()?;
        tx.execute(
            "INSERT INTO devices VALUES(?1, ?2, ?3, 0)",
            params![
                device.id,
                device.paired_at as i64,
                device.last_seen_at as i64
            ],
        )?;
        tx.execute("DELETE FROM devices WHERE id NOT IN (SELECT id FROM devices ORDER BY paired_at DESC, id LIMIT 96)", [])?;
        tx.commit()
    }

    pub fn update(&self, device: &DeviceView) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE devices SET last_seen_at=max(last_seen_at,?2) WHERE id=?1",
            params![device.id, device.last_seen_at as i64],
        )?;
        Ok(())
    }

    pub fn revoke(&self, id: Option<&str>) -> rusqlite::Result<()> {
        match id {
            Some(id) => self
                .0
                .execute("UPDATE devices SET revoked=1 WHERE id=?1", [id])?,
            None => self.0.execute("UPDATE devices SET revoked=1", [])?,
        };
        Ok(())
    }

    pub fn history(&self) -> rusqlite::Result<Vec<DeviceView>> {
        let mut query = self.0.prepare("SELECT id, paired_at, last_seen_at, revoked FROM devices ORDER BY paired_at DESC LIMIT 16")?;
        let devices = query.query_map([], |row| {
            Ok(DeviceView {
                id: row.get(0)?,
                paired_at: row.get::<_, i64>(1)?.max(0) as u64,
                last_seen_at: row.get::<_, i64>(2)?.max(0) as u64,
                revoked: row.get(3)?,
                connected: false,
            })
        })?;
        devices.collect()
    }
}
