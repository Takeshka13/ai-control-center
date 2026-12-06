use chrono::{Datelike, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS scheduler_night_config(id INTEGER PRIMARY KEY CHECK(id=1), data TEXT NOT NULL) STRICT;
INSERT OR IGNORE INTO scheduler_night_config VALUES(1,'{}');
CREATE TABLE IF NOT EXISTS scheduler_night_jobs(job INTEGER PRIMARY KEY REFERENCES scheduler_jobs(id) ON DELETE CASCADE) STRICT;
CREATE TABLE IF NOT EXISTS scheduler_nights(
  night INTEGER PRIMARY KEY, started INTEGER NOT NULL, planned INTEGER NOT NULL, stop TEXT,
  attempts INTEGER NOT NULL DEFAULT 0, last_finish INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE IF NOT EXISTS scheduler_night_runs(
 run INTEGER PRIMARY KEY REFERENCES scheduler_runs(id) ON DELETE CASCADE,
 night INTEGER NOT NULL REFERENCES scheduler_nights(night) ON DELETE CASCADE
) STRICT;
CREATE TABLE IF NOT EXISTS scheduler_run_usage(
  run INTEGER PRIMARY KEY REFERENCES scheduler_runs(id) ON DELETE CASCADE,
  model TEXT, total INTEGER
) STRICT;";

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Night {
    pub enabled: bool,
    pub from: u16,
    pub until: u16,
    pub max_jobs: u8,
    pub max_minutes: u16,
    pub pause_seconds: u16,
    #[serde(skip)]
    pub jobs: Vec<i64>,
}

impl Default for Night {
    fn default() -> Self {
        Self {
            enabled: false,
            from: 1320,
            until: 420,
            max_jobs: 3,
            max_minutes: 120,
            pause_seconds: 60,
            jobs: Vec::new(),
        }
    }
}

impl Night {
    pub fn valid(&self) -> bool {
        self.from < 1440
            && self.until < 1440
            && self.from != self.until
            && (1..=25).contains(&self.max_jobs)
            && (1..=480).contains(&self.max_minutes)
            && (15..=3600).contains(&self.pause_seconds)
            && self.jobs.len() <= 250
    }

    pub fn at(&self, minute: u16, date: NaiveDate) -> Option<Window> {
        if !self.enabled || !crate::notices::in_window(minute, self.from, self.until) {
            return None;
        }
        let day = if minute < self.from {
            date.pred_opt()?
        } else {
            date
        };
        let key =
            i64::from(day.year()) * 10000 + i64::from(day.month()) * 100 + i64::from(day.day());
        let minutes = (self.until + 1440 - minute) % 1440;
        Some(Window {
            key,
            remaining_ms: i64::from(minutes) * 60_000,
        })
    }

    pub fn current(&self) -> Option<Window> {
        let now = Local::now();
        let mut window = self.at((now.hour() * 60 + now.minute()) as u16, now.date_naive())?;
        window.remaining_ms -= i64::from(now.second()) * 1000;
        Some(window)
    }
}

pub struct Window {
    pub key: i64,
    pub remaining_ms: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub night: i64,
    pub planned: u32,
    pub completed: u32,
    pub errors: u32,
    pub interrupted: u32,
    pub remaining: u32,
    pub duration_ms: i64,
    pub checkpoint_count: u32,
    pub models: Vec<String>,
    pub token_total: Option<i64>,
    pub stop: Option<String>,
    pub comparisons: Vec<super::RunComparison>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midnight_keeps_same_night_budget_and_excludes_end() {
        let settings = Night {
            enabled: true,
            ..Default::default()
        };
        let date = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let late = settings.at(23 * 60, date).unwrap();
        let early = settings.at(3 * 60, date.succ_opt().unwrap()).unwrap();
        assert_eq!(late.key, early.key);
        assert!(late.remaining_ms > early.remaining_ms);
        assert!(settings.at(420, date.succ_opt().unwrap()).is_none());
    }
}
