use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};

pub(crate) const SCHEMA_VERSION: i32 = 2;
pub const INTERVALS: [u32; 5] = [1, 2, 5, 10, 30];

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    En,
    Ru,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
    ElectricNight,
    Burgundy,
    Cyberpunk,
    DeepOcean,
    Emerald,
    Inferno,
    MidnightBlue,
    Sakura,
    Arctic,
    Matcha,
    Porcelain,
}

impl Theme {
    const KEYS: &[(Self, &str)] = &[
        (Self::Dark, "dark"),
        (Self::Light, "light"),
        (Self::System, "system"),
        (Self::ElectricNight, "electric-night"),
        (Self::Burgundy, "burgundy"),
        (Self::Cyberpunk, "cyberpunk"),
        (Self::DeepOcean, "deep-ocean"),
        (Self::Emerald, "emerald"),
        (Self::Inferno, "inferno"),
        (Self::MidnightBlue, "midnight-blue"),
        (Self::Sakura, "sakura"),
        (Self::Arctic, "arctic"),
        (Self::Matcha, "matcha"),
        (Self::Porcelain, "porcelain"),
    ];

    fn key(self) -> &'static str {
        Self::KEYS
            .iter()
            .find(|(theme, _)| *theme == self)
            .expect("registered theme")
            .1
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::KEYS
            .iter()
            .find_map(|&(theme, value)| (key == value).then_some(theme))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub locale: Locale,
    pub theme: Theme,
    pub interval_seconds: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            locale: Locale::En,
            theme: Theme::Dark,
            interval_seconds: 2,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "key", content = "value", rename_all = "camelCase")]
pub enum Change {
    Locale(Locale),
    Theme(Theme),
    IntervalSeconds(u32),
}

pub struct SettingsStore(Connection);

impl SettingsStore {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::initialize(Connection::open(path)?)
    }

    fn initialize(mut connection: Connection) -> rusqlite::Result<Self> {
        connection.busy_timeout(Duration::from_secs(1))?;
        let migration = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i32 = migration.pragma_query_value(None, "user_version", |row| row.get(0))?;
        match version {
            0 | 1 => {
                let keys = Theme::KEYS
                    .iter()
                    .map(|(_, key)| format!("'{key}'"))
                    .collect::<Vec<_>>()
                    .join(", ");
                migration.execute_batch(&format!(
                    "CREATE TABLE settings_v2 (
                        id INTEGER PRIMARY KEY CHECK (id = 1),
                        locale TEXT NOT NULL CHECK (locale IN ('en', 'ru')),
                        theme TEXT NOT NULL CHECK (theme IN ({keys})),
                        interval_seconds INTEGER NOT NULL CHECK (interval_seconds IN (1, 2, 5, 10, 30))
                    ) STRICT;",
                ))?;
                if version == 0 {
                    migration.execute(
                        "INSERT INTO settings_v2 VALUES (1, 'en', 'dark', ?1)",
                        [Settings::default().interval_seconds],
                    )?;
                } else {
                    migration.execute_batch(
                        "INSERT INTO settings_v2 SELECT id, locale, theme, interval_seconds FROM settings;
                         DROP TABLE settings;",
                    )?;
                }
                migration.execute_batch("ALTER TABLE settings_v2 RENAME TO settings;")?;
                migration.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            }
            SCHEMA_VERSION => {}
            _ => return Err(rusqlite::Error::InvalidQuery),
        }
        migration.commit()?;
        Ok(Self(connection))
    }

    pub fn load(&self) -> rusqlite::Result<Settings> {
        read_settings(&self.0)
    }

    pub fn update(&mut self, change: Change) -> rusqlite::Result<Settings> {
        let transaction = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        match change {
            Change::Locale(locale) => {
                let value = match locale {
                    Locale::En => "en",
                    Locale::Ru => "ru",
                };
                transaction.execute(
                    "UPDATE settings SET locale = ?1 WHERE id = 1 AND locale <> ?1",
                    [value],
                )?;
            }
            Change::Theme(theme) => {
                transaction.execute(
                    "UPDATE settings SET theme = ?1 WHERE id = 1 AND theme <> ?1",
                    [theme.key()],
                )?;
            }
            Change::IntervalSeconds(seconds) => {
                transaction.execute(
                    "UPDATE settings SET interval_seconds = ?1
                     WHERE id = 1 AND interval_seconds <> ?1",
                    [seconds],
                )?;
            }
        }
        let settings = read_settings(&transaction)?;
        transaction.commit()?;
        Ok(settings)
    }
}

fn read_settings(connection: &Connection) -> rusqlite::Result<Settings> {
    connection.query_row(
        "SELECT locale, theme, interval_seconds FROM settings WHERE id = 1",
        [],
        |row| {
            let locale = match row.get::<_, String>(0)?.as_str() {
                "en" => Locale::En,
                "ru" => Locale::Ru,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            let theme =
                Theme::from_key(&row.get::<_, String>(1)?).ok_or(rusqlite::Error::InvalidQuery)?;
            let interval_seconds = row.get(2)?;
            if !INTERVALS.contains(&interval_seconds) {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Ok(Settings {
                locale,
                theme,
                interval_seconds,
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_version_one_and_persists_every_theme() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("settings.sqlite3");
        let legacy = Connection::open(&file).unwrap();
        legacy
            .execute_batch(
                "CREATE TABLE settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                locale TEXT NOT NULL CHECK (locale IN ('en', 'ru')),
                theme TEXT NOT NULL CHECK (theme IN ('dark', 'light', 'system')),
                interval_seconds INTEGER NOT NULL CHECK (interval_seconds IN (1, 2, 5, 10, 30))
             ) STRICT;
             INSERT INTO settings VALUES (1, 'ru', 'system', 10);
             PRAGMA user_version=1;",
            )
            .unwrap();
        drop(legacy);
        assert_eq!(
            SettingsStore::open(&file).unwrap().load().unwrap(),
            Settings {
                locale: Locale::Ru,
                theme: Theme::System,
                interval_seconds: 10,
            }
        );
        for &(theme, key) in Theme::KEYS {
            assert_eq!(serde_json::to_value(theme).unwrap(), key);
            SettingsStore::open(&file)
                .unwrap()
                .update(Change::Theme(theme))
                .unwrap();
            let saved = SettingsStore::open(&file).unwrap().load().unwrap();
            assert_eq!(
                saved,
                Settings {
                    locale: Locale::Ru,
                    theme,
                    interval_seconds: 10
                }
            );
        }
    }

    #[test]
    fn migrates_a_new_database_and_reopens_without_resetting_preferences() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("settings.sqlite3");
        let mut store = SettingsStore::open(&file).unwrap();
        assert_eq!(store.load().unwrap(), Settings::default());
        store.update(Change::Locale(Locale::Ru)).unwrap();
        store.update(Change::Theme(Theme::Light)).unwrap();
        store.update(Change::IntervalSeconds(5)).unwrap();
        drop(store);

        let reopened = SettingsStore::open(&file).unwrap();
        assert_eq!(
            reopened.load().unwrap(),
            Settings {
                locale: Locale::Ru,
                theme: Theme::Light,
                interval_seconds: 5,
            }
        );
        let version: i32 = reopened
            .0
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn rejects_invalid_updates_without_changing_the_database() {
        let mut store = SettingsStore::initialize(Connection::open_in_memory().unwrap()).unwrap();
        assert!(store.update(Change::IntervalSeconds(0)).is_err());
        assert_eq!(store.load().unwrap(), Settings::default());
    }

    #[test]
    fn leaves_a_future_schema_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("settings.sqlite3");
        let connection = Connection::open(&file).unwrap();
        connection.pragma_update(None, "user_version", 42).unwrap();
        drop(connection);
        assert!(SettingsStore::open(&file).is_err());
        let connection = Connection::open(&file).unwrap();
        let version: i32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 42);
    }

    #[test]
    fn rejects_corruption_without_replacing_the_file() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("settings.sqlite3");
        let data = b"invalid SQLite database file";
        std::fs::write(&file, data).unwrap();
        assert!(SettingsStore::open(&file).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), data);
    }
}
