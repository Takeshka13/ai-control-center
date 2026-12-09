use super::Report;
use rusqlite::{params, Connection, OptionalExtension};
use std::{path::Path, time::Duration};

const RETENTION_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const MAX_REPORTS: usize = 24;
const MAX_BYTES: usize = 200_000;

pub struct History(Connection);

impl History {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(300))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS doctor_history (
            id INTEGER PRIMARY KEY, at INTEGER NOT NULL, report TEXT NOT NULL
            CHECK(length(CAST(report AS BLOB)) <= 200000)) STRICT;",
        )?;
        Ok(Self(db))
    }

    pub fn save(&mut self, report: &Report) -> rusqlite::Result<()> {
        let data = serde_json::to_string(report).map_err(|_| rusqlite::Error::InvalidQuery)?;
        if data.len() > MAX_BYTES {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let transaction = self.0.transaction()?;
        transaction.execute(
            "INSERT INTO doctor_history(at, report) VALUES(?1, ?2)",
            params![report.at as i64, data],
        )?;
        transaction.execute(
            "DELETE FROM doctor_history WHERE at < ?1 OR id IN
            (SELECT id FROM doctor_history ORDER BY id DESC LIMIT -1 OFFSET ?2)",
            params![
                report.at.saturating_sub(RETENTION_MS) as i64,
                MAX_REPORTS as i64
            ],
        )?;
        transaction.commit()
    }

    pub fn list(&self, now: u64) -> rusqlite::Result<Vec<Report>> {
        let mut query = self.0.prepare(
            "SELECT report FROM doctor_history WHERE at >= ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = query.query_map(
            params![now.saturating_sub(RETENTION_MS) as i64, MAX_REPORTS as i64],
            |row| {
                let data = row.get::<_, String>(0)?;
                serde_json::from_str(&data).map_err(|err| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(err),
                    )
                })
            },
        )?;
        rows.collect()
    }

    pub fn latest(&self, now: u64) -> rusqlite::Result<Option<Report>> {
        self.0
            .query_row(
                "SELECT report FROM doctor_history WHERE at >= ?1 ORDER BY id DESC LIMIT 1",
                [now.saturating_sub(RETENTION_MS) as i64],
                |row| {
                    let data = row.get::<_, String>(0)?;
                    serde_json::from_str(&data).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            0,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })
                },
            )
            .optional()
    }

    pub fn clear(&self) -> rusqlite::Result<()> {
        self.0.execute("DELETE FROM doctor_history", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_retention_and_clear_apply_across_restarts() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("doctor.sqlite3");
        let mut history = History::open(&path).unwrap();
        for at in 0..30 {
            history
                .save(&Report {
                    at,
                    duration_ms: 0,
                    checks: vec![],
                    scope: super::super::Category::All,
                })
                .unwrap();
        }
        drop(history);
        let history = History::open(&path).unwrap();
        let reports = history.list(30).unwrap();
        assert_eq!(reports.len(), MAX_REPORTS);
        assert_eq!(reports[0].at, 29);
        assert!(history.list(30 + RETENTION_MS).unwrap().is_empty());
        history.clear().unwrap();
        assert!(history.list(30).unwrap().is_empty());
    }
}
