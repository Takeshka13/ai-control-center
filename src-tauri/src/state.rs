use serde::{Deserialize, Serialize};
use std::sync::Mutex;

pub const SNAPSHOT_EVENT: &str = "acc://app/snapshot";
const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Ru,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    schema_version: u32,
    revision: u32,
    locale: Locale,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            revision: 0,
            locale: Locale::default(),
        }
    }
}

#[derive(Default)]
pub struct AppState(Mutex<Snapshot>);

impl AppState {
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        self.0
            .lock()
            .map(|state| *state)
            .map_err(|error| error.to_string())
    }

    pub fn set_locale(&self, locale: Locale) -> Result<(Snapshot, bool), String> {
        let mut state = self.0.lock().map_err(|error| error.to_string())?;
        if state.locale == locale {
            return Ok((*state, false));
        }
        let revision = state
            .revision
            .checked_add(1)
            .ok_or("snapshot revision limit reached")?;
        *state = Snapshot {
            revision,
            locale,
            ..*state
        };
        Ok((*state, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_locale_increments_revision() {
        let state = AppState::default();
        assert_eq!(state.snapshot().unwrap(), Snapshot::default());
        let (snapshot, changed) = state.set_locale(Locale::Ru).unwrap();
        assert!(changed);
        assert_eq!(snapshot.revision, 1);
        assert_eq!(snapshot.locale, Locale::Ru);
        assert_eq!(state.snapshot().unwrap(), snapshot);
    }

    #[test]
    fn setting_the_same_locale_keeps_its_revision() {
        let state = AppState::default();
        let (first, _) = state.set_locale(Locale::Ru).unwrap();
        assert_eq!(state.set_locale(Locale::Ru).unwrap(), (first, false));
    }

    #[test]
    fn concurrent_identical_changes_commit_once() {
        let state = AppState::default();

        std::thread::scope(|scope| {
            let first = scope.spawn(|| state.set_locale(Locale::Ru).unwrap());
            let second = scope.spawn(|| state.set_locale(Locale::Ru).unwrap());
            let (first_snapshot, first_changed) = first.join().unwrap();
            let (second_snapshot, second_changed) = second.join().unwrap();

            assert_ne!(first_changed, second_changed);
            assert_eq!(first_snapshot, second_snapshot);
            assert_eq!(first_snapshot.revision, 1);
        });
    }
}
