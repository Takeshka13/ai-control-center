pub mod config;
pub mod history;
pub mod mcp;
pub mod performance;

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Instant};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Healthy,
    Warning,
    Error,
    Unknown,
    NotInstalled,
    NotChecked,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    All,
    Tools,
    Mcp,
    Providers,
    Application,
    Performance,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    Tool,
    MissingExecutable,
    PathLookup,
    ConfigMissing,
    InvalidConfig,
    Transport,
    WorkingDirectory,
    McpPassive,
    SocketAvailable,
    SocketError,
    McpTimeout,
    McpConfiguration,
    McpHttpTransport,
    McpProtocol,
    McpCapabilities,
    McpToolList,
    McpToolRun,
    McpResponse,
    McpVersion,
    McpRedirect,
    McpAuthorization,
    McpUpstream,
    Handshake,
    Closed,
    Http400,
    Http401,
    Http403,
    Http429,
    Http500,
    Http502,
    Http503,
    Http504,
    Routing,
    FreeLlmLocal,
    FreeLlmGateway,
    ModelMismatch,
    QuotaExhausted,
    QuotaUnknown,
    QuotaAvailable,
    Telemetry,
    Gpu,
    Scheduler,
    Approval,
    Checkpoint,
    Interrupted,
    Passport,
    ContextChanged,
    Timeline,
    Connect,
    Port,
    Sqlite,
    Webview,
    WebviewMissing,
    Webview1412,
    Performance,
    Evidence,
    LogLimit,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: String,
    pub category: Category,
    pub rule: Rule,
    pub status: Status,
    pub severity: String,
    pub elapsed_ms: u64,
    pub source: String,
    pub subject: Option<String>,
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub values: BTreeMap<String, u64>,
    pub first_at: Option<u64>,
    pub last_at: Option<u64>,
    pub repeats: u32,
    pub run: Option<i64>,
}

impl Check {
    pub fn new(
        id: impl Into<String>,
        category: Category,
        rule: Rule,
        status: Status,
        source: &'static str,
    ) -> Self {
        Self {
            id: id.into(),
            category,
            rule,
            status,
            severity: match status {
                Status::Error => "high",
                Status::Warning => "medium",
                _ => "info",
            }
            .into(),
            elapsed_ms: 0,
            source: source.into(),
            subject: None,
            version: None,
            model: None,
            values: BTreeMap::new(),
            first_at: None,
            last_at: None,
            repeats: 1,
            run: None,
        }
    }

    pub fn number(mut self, name: &str, value: u64) -> Self {
        self.values.insert(name.into(), value);
        self
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub at: u64,
    pub duration_ms: u64,
    pub checks: Vec<Check>,
    #[serde(default = "full_scope")]
    pub scope: Category,
}

fn full_scope() -> Category {
    Category::All
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSummary {
    pub status: Status,
    pub warnings: usize,
    pub errors: usize,
    pub checked_at: u64,
    pub attention: bool,
}

pub fn elapsed(start: Instant) -> u64 {
    start.elapsed().as_millis() as u64
}

impl Report {
    pub fn mobile(&self) -> MobileSummary {
        let warnings = self
            .checks
            .iter()
            .filter(|check| check.status == Status::Warning)
            .count();
        let errors = self
            .checks
            .iter()
            .filter(|check| check.status == Status::Error)
            .count();
        let status = if errors > 0 {
            Status::Error
        } else if warnings > 0 {
            Status::Warning
        } else if self
            .checks
            .iter()
            .any(|check| matches!(check.status, Status::Unknown | Status::NotChecked))
        {
            Status::Unknown
        } else if self
            .checks
            .iter()
            .any(|check| check.status == Status::Healthy)
        {
            Status::Healthy
        } else {
            Status::NotChecked
        };
        MobileSummary {
            status,
            warnings,
            errors,
            checked_at: self.at,
            attention: errors + warnings > 0,
        }
    }
}

pub fn http(status: u16) -> Option<Rule> {
    Some(match status {
        400 => Rule::Http400,
        401 => Rule::Http401,
        403 => Rule::Http403,
        429 => Rule::Http429,
        500 => Rule::Http500,
        502 => Rule::Http502,
        503 => Rule::Http503,
        504 => Rule::Http504,
        _ => return None,
    })
}

pub fn classify_log(line: &str) -> Option<Rule> {
    let lower = line.to_ascii_lowercase();
    if lower.contains("1412") && (lower.contains("chrome_widgetwin") || lower.contains("webview2"))
    {
        return Some(Rule::Webview1412);
    }
    if lower.contains("webview2") && (lower.contains("missing") || lower.contains("not installed"))
    {
        return Some(Rule::WebviewMissing);
    }
    if lower.contains("address already in use")
        || lower.contains("addrinuse")
        || lower.contains("port_in_use")
    {
        return Some(Rule::Port);
    }
    if lower.contains("sqlite") && (lower.contains("corrupt") || lower.contains("error")) {
        return Some(Rule::Sqlite);
    }
    if lower.contains("mcp") {
        if lower.contains("timeout") || lower.contains("timed out") {
            return Some(Rule::McpTimeout);
        }
        if lower.contains("handshake") && lower.contains("fail") {
            return Some(Rule::Handshake);
        }
        if lower.contains("connection closed") || lower.contains("transport closed") {
            return Some(Rule::Closed);
        }
        if lower.contains("executable not found") || lower.contains("program not found") {
            return Some(Rule::MissingExecutable);
        }
    }
    [
        "http/1.1 ",
        "http/2 ",
        "http ",
        "status code",
        "freellmapi inference failed (",
    ]
    .iter()
    .filter_map(|prefix| lower.split_once(prefix).map(|(_, tail)| tail))
    .find_map(|tail| {
        let code: String = tail
            .trim_start_matches([' ', ':', '=', '(', '"'])
            .chars()
            .take_while(char::is_ascii_digit)
            .take(4)
            .collect();
        code.parse().ok().and_then(http)
    })
}

pub const LOG_LIMIT: u64 = 128_000;

pub fn log_tail(
    file: &mut std::fs::File,
    subject: &str,
    cancelled: &std::sync::atomic::AtomicBool,
) -> std::io::Result<Vec<Check>> {
    log_tail_format(file, subject, false, cancelled)
}

pub fn log_tail_format(
    file: &mut std::fs::File,
    subject: &str,
    codex_jsonl: bool,
    cancelled: &std::sync::atomic::AtomicBool,
) -> std::io::Result<Vec<Check>> {
    use std::{
        io::{Read, Seek, SeekFrom},
        sync::atomic::Ordering,
    };
    let start = Instant::now();
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(LOG_LIMIT)))?;
    let mut bytes = Vec::new();
    file.take(LOG_LIMIT).read_to_end(&mut bytes)?;
    let mut skipped = 0;
    let mut found: Vec<Check> = Vec::new();
    for raw in bytes
        .split_inclusive(|byte| *byte == b'\n')
        .skip(usize::from(size > LOG_LIMIT))
    {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        if !raw.ends_with(b"\n") {
            skipped += 1;
            continue;
        }
        let line = match std::str::from_utf8(raw) {
            Ok(line) => line.trim_end_matches(['\r', '\n']),
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let (rule, at) = if codex_jsonl {
            let record: serde_json::Value = match serde_json::from_str(line) {
                Ok(record) => record,
                Err(_) => {
                    skipped += 1;
                    continue;
                }
            };
            let payload = &record["payload"];
            let rule = if record["type"] == "event_msg" && payload["type"] == "error" {
                payload["message"].as_str().and_then(classify_log)
            } else {
                None
            };
            (rule, record["timestamp"].as_str().and_then(log_time))
        } else {
            let timestamp = line.split_whitespace().next().and_then(log_time);
            (classify_log(line), timestamp)
        };
        let Some(rule) = rule else {
            continue;
        };
        if let Some(item) = found.iter_mut().find(|item| item.rule == rule) {
            item.repeats += 1;
            if let Some(at) = at {
                item.first_at = Some(item.first_at.map_or(at, |old| old.min(at)));
                item.last_at = Some(item.last_at.map_or(at, |old| old.max(at)));
            }
        } else {
            let mut item = Check::new(
                format!("log-{}", found.len()),
                Category::Providers,
                rule,
                if matches!(rule, Rule::WebviewMissing | Rule::MissingExecutable) {
                    Status::Error
                } else {
                    Status::Warning
                },
                "log",
            );
            item.subject = Some(subject.into());
            item.first_at = at;
            item.last_at = at;
            item.elapsed_ms = elapsed(start);
            found.push(item);
        }
    }
    found.push(
        Check::new(
            "log-scope",
            Category::Providers,
            Rule::LogLimit,
            Status::NotChecked,
            "log",
        )
        .number("bytes", bytes.len() as u64)
        .number("skippedRecords", skipped),
    );
    Ok(found)
}

fn log_time(stamp: &str) -> Option<u64> {
    u64::try_from(
        chrono::DateTime::parse_from_rfc3339(stamp)
            .ok()?
            .timestamp_millis(),
    )
    .ok()
}

pub fn version(value: &str) -> Option<String> {
    let value = value.strip_prefix('v').unwrap_or(value);
    (value.len() <= 32
        && value.split('.').count() >= 2
        && value
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit())))
    .then(|| value.to_owned())
}

pub fn report_contains_secret(text: &str) -> bool {
    crate::passport::has_secret(text)
}

pub fn public_model(value: &str) -> Option<&'static str> {
    [
        "gpt-oss-20b",
        "gpt-oss-120b",
        "qwen3.8-27b",
        "qwen3.5-397b",
        "omni-moderation-latest",
        "text-embedding-3-small",
        "text-embedding-3-large",
    ]
    .into_iter()
    .find(|known| value.eq_ignore_ascii_case(known))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, sync::atomic::AtomicBool};

    #[test]
    fn observed_http_status_does_not_infer_quota_or_provider_cause() {
        for code in [400, 401, 403, 429, 500, 502, 503, 504] {
            assert_eq!(
                classify_log(&format!("HTTP {code} provider failure")),
                http(code)
            );
        }
        assert_eq!(classify_log("gateway listening on 502"), None);
        assert_eq!(classify_log("Windows error 1412"), None);
        assert_eq!(
            classify_log("WebView2 GfxWindow warning 1412"),
            Some(Rule::Webview1412)
        );
    }

    #[test]
    fn log_tail_is_bounded_grouped_and_never_serializes_secret_text() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(&vec![b'x'; LOG_LIMIT as usize + 100])
            .unwrap();
        writeln!(file, " HTTP 503 excluded partial line").unwrap();
        writeln!(file, "2026-12-01T10:00:00Z FreeLLMAPI inference failed (502): Authorization: Bearer PRIVATE_KEY_FIXTURE").unwrap();
        writeln!(file, "2026-12-01T10:01:00Z HTTP 502 upstream cookie=PRIVATE_COOKIE_FIXTURE C:\\Users\\PRIVATE_PERSON").unwrap();
        let results = log_tail(&mut file, "FreeLLMAPI", &AtomicBool::new(false)).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].rule, Rule::Http502);
        assert_eq!(results[0].repeats, 2);
        assert_eq!(
            results[0].last_at.unwrap() - results[0].first_at.unwrap(),
            60_000
        );
        assert_eq!(results[1].values["bytes"], LOG_LIMIT);
        assert!(!serde_json::to_string(&results).unwrap().contains("PRIVATE"));
    }

    #[test]
    fn codex_log_ignores_messages_and_skips_partial_or_invalid_records() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"{broken}\nHTTP 429\xff\n").unwrap();
        writeln!(
            file,
            "{}",
            serde_json::json!({"type":"response_item","payload":{"message":"MCP handshake failed"}})
        )
        .unwrap();
        writeln!(file, "{}", serde_json::json!({"type":"event_msg","timestamp":"2026-12-01T10:00:00Z","payload":{"type":"error","message":"HTTP 502 cookie=PRIVATE_FIXTURE"}})).unwrap();
        write!(
            file,
            "{}",
            serde_json::json!({"type":"event_msg","payload":{"type":"error","message":"HTTP 401"}})
        )
        .unwrap();
        let results = log_tail_format(&mut file, "Codex", true, &AtomicBool::new(false)).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].rule, Rule::Http502);
        assert!(results[0].last_at.is_some());
        assert_eq!(results[1].values["skippedRecords"], 3);
        assert!(!serde_json::to_string(&results).unwrap().contains("PRIVATE"));
    }

    #[test]
    fn mobile_projection_is_allowlisted_and_preserves_unknown_and_errors() {
        let mut report = Report {
            at: 123,
            duration_ms: 5,
            checks: vec![
                Check::new(
                    "hidden-id",
                    Category::Application,
                    Rule::Sqlite,
                    Status::Unknown,
                    "hidden-source",
                ),
                Check::new(
                    "hidden-id-2",
                    Category::Mcp,
                    Rule::SocketAvailable,
                    Status::Healthy,
                    "hidden-source",
                ),
            ],
            scope: Category::All,
        };
        assert_eq!(report.mobile().status, Status::Unknown);
        report.checks[0].status = Status::Error;
        assert_eq!(report.mobile().status, Status::Error);
        let payload = serde_json::to_value(report.mobile()).unwrap();
        assert_eq!(
            payload,
            serde_json::json!({"status":"error","errors":1,"warnings":0,"checkedAt":123,"attention":true})
        );
    }
}
