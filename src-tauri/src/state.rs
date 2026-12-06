use crate::settings::{Change, Settings, SettingsStore, INTERVALS};
use serde::Serialize;
use std::sync::Mutex;

pub const SNAPSHOT_EVENT: &str = "acc://app/snapshot";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    schema_version: u32,
    revision: u32,
    #[serde(flatten)]
    pub settings: Settings,
    pub settings_writable: bool,
}

struct Inner {
    snapshot: Snapshot,
    store: Option<SettingsStore>,
}

pub struct AppState(Mutex<Inner>);

impl AppState {
    pub fn new(mut store: Option<SettingsStore>) -> Self {
        let settings = match store.as_ref().map(SettingsStore::load).transpose() {
            Ok(settings) => settings.unwrap_or_default(),
            Err(error) => {
                eprintln!("Could not read settings: {error}");
                store = None;
                Settings::default()
            }
        };
        Self(Mutex::new(Inner {
            snapshot: Snapshot {
                schema_version: 1,
                revision: 0,
                settings,
                settings_writable: store.is_some(),
            },
            store,
        }))
    }

    pub fn snapshot(&self) -> Result<Snapshot, &'static str> {
        self.0
            .lock()
            .map(|state| state.snapshot)
            .map_err(|_| "Application state is unavailable.")
    }

    pub fn update(
        &self,
        change: Change,
        update_interval: impl FnOnce(u32),
    ) -> Result<(Snapshot, bool), &'static str> {
        if matches!(change, Change::IntervalSeconds(seconds) if !INTERVALS.contains(&seconds)) {
            return Err("Unsupported telemetry interval.");
        }
        let mut state = self
            .0
            .lock()
            .map_err(|_| "Application state is unavailable.")?;
        let previous = state.snapshot;
        let revision = previous
            .revision
            .checked_add(1)
            .ok_or("Settings revision limit reached.")?;
        let store = state
            .store
            .as_mut()
            .ok_or("Settings storage is unavailable.")?;
        let settings = store.update(change).map_err(|error| {
            eprintln!("Could not save settings: {error}");
            "Could not save settings."
        })?;
        if previous.settings == settings {
            return Ok((previous, false));
        }
        if previous.settings.interval_seconds != settings.interval_seconds {
            update_interval(settings.interval_seconds);
        }
        let snapshot = Snapshot {
            revision,
            settings,
            ..previous
        };
        state.snapshot = snapshot;
        Ok((snapshot, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Locale;

    #[test]
    fn concurrent_identical_changes_commit_once() {
        let directory = tempfile::tempdir().unwrap();
        let store = SettingsStore::open(&directory.path().join("settings.sqlite3")).unwrap();
        let state = AppState::new(Some(store));

        std::thread::scope(|scope| {
            let change = || state.update(Change::Locale(Locale::Ru), |_| {}).unwrap();
            let first = scope.spawn(change);
            let second = scope.spawn(change);
            let (first_snapshot, first_changed) = first.join().unwrap();
            let (second_snapshot, second_changed) = second.join().unwrap();

            assert_ne!(first_changed, second_changed);
            assert_eq!(first_snapshot, second_snapshot);
            assert_eq!(first_snapshot.revision, 1);
            assert_eq!(state.snapshot().unwrap().settings.locale, Locale::Ru);
        });
    }

    #[test]
    fn unavailable_storage_keeps_defaults_and_rejects_writes() {
        let state = AppState::new(None);
        let before = state.snapshot().unwrap();
        assert_eq!(before.settings, Settings::default());
        assert!(!before.settings_writable);
        assert!(state
            .update(Change::IntervalSeconds(10), |_| panic!())
            .is_err());
        assert_eq!(state.snapshot().unwrap(), before);
    }
}
