mod diff;
mod files;
pub(crate) mod platform;
mod restore;
mod store;

pub use diff::{Comparison, TextDiff};
pub use restore::{Plan, Recovery};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt, io, path::PathBuf};
pub use store::Timeline;

const LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const RESERVE: u64 = 64 * 1024 * 1024;
type Manifest = BTreeMap<String, Entry>;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct Error {
    code: &'static str,
    missing: bool,
}

impl Error {
    pub fn code(&self) -> &'static str {
        self.code
    }
    fn missing(&self) -> bool {
        self.missing
    }
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.code)
    }
}

impl From<&'static str> for Error {
    fn from(code: &'static str) -> Self {
        Self {
            code,
            missing: false,
        }
    }
}
impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        let code = match error.kind() {
            io::ErrorKind::NotFound => "file_missing",
            io::ErrorKind::PermissionDenied => "access_denied",
            io::ErrorKind::AlreadyExists => "path_conflict",
            _ if matches!(error.raw_os_error(), Some(32 | 33)) => "file_locked",
            _ if error.to_string() == "unsafe_path" => "unsafe_path",
            _ => "file_io",
        };
        Self {
            code,
            missing: error.kind() == io::ErrorKind::NotFound,
        }
    }
}
impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        if matches!(error, rusqlite::Error::QueryReturnedNoRows) {
            "not_found".into()
        } else {
            "database".into()
        }
    }
}
impl From<ignore::Error> for Error {
    fn from(_: ignore::Error) -> Self {
        "invalid_rules".into()
    }
}
impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        "integrity".into()
    }
}
impl From<std::path::StripPrefixError> for Error {
    fn from(_: std::path::StripPrefixError) -> Self {
        "unsafe_path".into()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub size: u64,
    pub hash: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub added_at: u64,
    pub exclusions: String,
    pub automatic: bool,
    pub checkpoints: u64,
    pub unique_bytes: u64,
    pub available: bool,
    #[serde(skip)]
    identity: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    pub id: String,
    pub project_id: String,
    pub created_at: u64,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub file_count: u64,
    pub bytes: u64,
    pub git_commit: Option<String>,
    pub session: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress<'a> {
    pub phase: &'a str,
    pub files: usize,
    pub bytes: u64,
}

pub struct Activity {
    pub cwd: PathBuf,
    pub session: String,
    pub turn: String,
    pub at: u64,
    pub finished: bool,
}

pub fn id() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "randomness")?;
    Ok(hex(&bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}

fn unix_ms() -> i64 {
    chrono::Utc::now().timestamp_millis().max(0)
}
