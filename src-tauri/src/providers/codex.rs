use super::{
    jsonl::{Backfill, Tail},
    Limits, McpCall, ServiceUsage, Session, Status, Task, TokenWire, ToolId,
};
use chrono::{DateTime, Days, Local};
use serde::Deserialize;
use serde_json::{value::RawValue, Value};
use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque},
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

const STALE_MS: u64 = 180_000;
const MAX_FILES: usize = 24;
const MAX_CALLS: usize = 16;
const BOOTSTRAP: usize = 384 * 1024;
const CURRENT_BOOTSTRAP: usize = 2 * 1024 * 1024;

pub struct Journal {
    root: Option<PathBuf>,
    current: Option<String>,
    last_discovery: Option<Instant>,
    tracks: HashMap<PathBuf, Track>,
    available: bool,
}

#[derive(Default)]
struct Track {
    tail: Tail,
    records: Records,
    backfill: Option<Backfill>,
}

#[derive(Default)]
struct Records {
    session: Option<Session>,
    stopped_turns: VecDeque<String>,
    calls: VecDeque<McpCall>,
    service_usage: Option<ServiceUsage>,
    total_at: Option<u64>,
    quota_at: Option<u64>,
}

impl Journal {
    pub fn new(home: Option<PathBuf>, current: Option<String>) -> Self {
        Self {
            root: home.map(|path| path.join("sessions")),
            current: current.as_deref().and_then(session_id),
            last_discovery: None,
            tracks: HashMap::new(),
            available: false,
        }
    }

    pub fn refresh(&mut self, manual: bool) {
        let Some(root) = self.root.as_deref() else {
            return;
        };
        let discover = manual
            || self
                .last_discovery
                .is_none_or(|last| last.elapsed() > Duration::from_secs(20));
        if discover {
            self.last_discovery = Some(Instant::now());
            self.available = fs::read_dir(root).is_ok();
            if self.available {
                let selected = recent_logs(root, self.current.as_deref());
                self.tracks.retain(|path, _| selected.contains(path));
                for path in selected {
                    self.tracks.entry(path).or_default();
                }
            }
        }
        let mut budget = 4;
        let mut history_budget = 2;
        // Prefer the exact launch context. Limit cold reads while already tracked files catch up.
        let mut paths: Vec<_> = self.tracks.iter_mut().collect();
        paths.sort_by_key(|(path, _)| {
            (
                !is_current(path, self.current.as_deref()),
                std::cmp::Reverse(path.file_name()),
            )
        });
        for (path, track) in paths {
            let Ok(metadata) = path.symlink_metadata() else {
                continue;
            };
            let changed = discover || !track.tail.unchanged(&metadata);
            let recover =
                history_budget > 0 && track.backfill.as_ref().is_some_and(Backfill::has_work);
            if !metadata.is_file() || (!changed && !recover) {
                continue;
            }
            if track.records.session.is_none() {
                if budget == 0 {
                    continue;
                }
                budget -= 1;
            }
            let Ok(mut file) = open_rollout(path) else {
                continue;
            };
            let current = is_current(path, self.current.as_deref());
            let bootstrap = if current {
                CURRENT_BOOTSTRAP
            } else {
                BOOTSTRAP
            };
            if changed {
                let updated = track.tail.update(
                    &mut file,
                    &metadata,
                    bootstrap,
                    &mut track.records,
                    |records| *records = Records::default(),
                    Records::accept,
                );
                if let Ok(Some(start)) = updated {
                    track.backfill = (start > 0).then(|| Backfill::new(start));
                }
            }
            if history_budget > 0 {
                if let Some(history) = track.backfill.as_mut().filter(|history| history.has_work())
                {
                    history_budget -= 1;
                    let _ = history.read(
                        &mut file,
                        if current { 1024 * 1024 } else { 384 * 1024 },
                        |line| track.records.accept_history(line),
                    );
                }
            }
        }
    }

    pub fn sessions(&self, tool: ToolId, process: Status, now: u64) -> Option<Vec<Session>> {
        if !self.available {
            return None;
        }
        let selected = deduplicate(
            self.tracks
                .values()
                .filter_map(|track| track.records.session.as_ref()),
        );
        let tool_for = |session: &Session| {
            session.tool.or_else(|| {
                session
                    .parent_id
                    .as_deref()
                    .and_then(|parent| selected.get(parent))
                    .and_then(|parent| parent.tool)
            })
        };
        let mut sessions = selected
            .values()
            .filter(|session| tool_for(session) == Some(tool))
            .map(|source| {
                let mut session = (*source).clone();
                session.current = self.current.as_ref() == Some(&session.id);
                if session.task.status == Status::Active
                    && (process != Status::Running
                        || now.saturating_sub(session.updated_at) > STALE_MS)
                {
                    session.task.status = Status::Stale;
                }
                session
            })
            .collect::<Vec<_>>();
        let current = self.current.as_deref();
        sessions.sort_by_key(|session| {
            (
                !session.current,
                session.parent_id.as_deref() != current,
                std::cmp::Reverse(session.updated_at),
            )
        });
        sessions.truncate(20);
        Some(sessions)
    }

    pub fn calls(&self) -> Option<Vec<McpCall>> {
        if !self.available {
            return None;
        }
        let mut by_id = HashMap::<&str, &McpCall>::new();
        for call in self.tracks.values().flat_map(|track| &track.records.calls) {
            let entry = by_id.entry(&call.id).or_insert(call);
            if call.finished_at > entry.finished_at {
                *entry = call;
            }
        }
        let mut entries = by_id.into_values().cloned().collect::<Vec<_>>();
        entries.sort_by_key(|call| std::cmp::Reverse(call.finished_at));
        entries.truncate(MAX_CALLS);
        (!entries.is_empty()).then_some(entries)
    }

    pub fn service_usage(&self) -> Option<ServiceUsage> {
        self.tracks
            .values()
            .filter_map(|track| track.records.service_usage.clone())
            .max_by_key(|stat| stat.observed_at)
    }
}

fn recent_logs(root: &Path, current: Option<&str>) -> Vec<PathBuf> {
    let today = Local::now().date_naive();
    let mut list = Vec::new();
    for day in (0..7).filter_map(|offset| today.checked_sub_days(Days::new(offset))) {
        let directory = root.join(day.format("%Y/%m/%d").to_string());
        let Ok(entries) = fs::read_dir(directory) else {
            continue;
        };
        list.extend(
            entries
                .take(2048)
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    let name = entry.file_name();
                    let name = name.to_str()?;
                    if !name.starts_with("rollout-")
                        || !name.ends_with(".jsonl")
                        || !entry.file_type().ok()?.is_file()
                    {
                        return None;
                    }
                    Some((
                        entry
                            .metadata()
                            .ok()?
                            .modified()
                            .unwrap_or(SystemTime::UNIX_EPOCH),
                        entry.path(),
                    ))
                }),
        );
    }
    list.sort_unstable_by_key(|(changed, path)| {
        (!is_current(path, current), std::cmp::Reverse(*changed))
    });
    list.into_iter()
        .take(MAX_FILES)
        .map(|(_, path)| path)
        .collect()
}

fn is_current(path: &Path, current: Option<&str>) -> bool {
    path.file_stem()
        .and_then(|name| name.to_str())
        .zip(current)
        .is_some_and(|(file, id)| file.ends_with(id))
}

#[cfg(windows)]
fn open_rollout(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    if file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(std::io::Error::other("Rollout is a reparse point"));
    }
    Ok(file)
}

#[cfg(not(windows))]
fn open_rollout(path: &Path) -> std::io::Result<File> {
    File::open(path)
}

fn deduplicate<'a>(items: impl Iterator<Item = &'a Session>) -> HashMap<&'a str, &'a Session> {
    let mut sessions = HashMap::new();
    for session in items {
        let existing = sessions.entry(session.id.as_str()).or_insert(session);
        let weight = |session: &Session| {
            (
                session.updated_at,
                session.total_tokens.is_some(),
                session.limits.is_some(),
            )
        };
        if weight(session) > weight(existing) {
            *existing = session;
        }
    }
    sessions
}

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    timestamp: Option<&'a str>,
    #[serde(borrow)]
    payload: &'a RawValue,
}

#[derive(Deserialize)]
struct Meta<'a> {
    id: &'a str,
    #[serde(borrow)]
    cwd: Option<Cow<'a, str>>,
    timestamp: Option<&'a str>,
    cli_version: Option<&'a str>,
    originator: Option<&'a str>,
    parent_thread_id: Option<&'a str>,
    source: Option<Value>,
}

#[derive(Default, Deserialize)]
struct Event<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    turn_id: Option<&'a str>,
    started_at: Option<u64>,
    completed_at: Option<u64>,
    duration_ms: Option<u64>,
    #[serde(borrow)]
    info: Option<CountInfo<'a>>,
    rate_limits: Option<Limits>,
}

#[derive(Deserialize)]
struct CountInfo<'a> {
    #[serde(borrow)]
    total_token_usage: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct UsageRecord<'a> {
    turn_id: Option<&'a str>,
    turn_token_usage: Option<TokenWire>,
    thread_token_usage: Option<TokenWire>,
}

#[derive(Deserialize)]
struct Context<'a> {
    model: Option<&'a str>,
    turn_id: Option<&'a str>,
    cwd: Option<Cow<'a, str>>,
}

impl Records {
    fn accept(&mut self, line: &[u8]) {
        let Ok(envelope) = serde_json::from_slice::<Envelope<'_>>(line) else {
            return;
        };
        let at = envelope.timestamp.and_then(timestamp);
        match envelope.kind {
            "session_meta" => {
                if let Ok(meta) = serde_json::from_str::<Meta<'_>>(envelope.payload.get()) {
                    if let Some(session) = read_session(meta, at) {
                        if let Some(previous) = self
                            .session
                            .as_mut()
                            .filter(|previous| previous.id == session.id)
                        {
                            previous.parent_id = session.parent_id.or(previous.parent_id.take());
                            previous.role = session.role.or(previous.role.take());
                            previous.project = session.project.or(previous.project.take());
                            previous.cwd = session.cwd.or(previous.cwd.take());
                            previous.engine_version =
                                session.engine_version.or(previous.engine_version.take());
                            previous.tool = session.tool.or(previous.tool);
                        } else {
                            *self = Self {
                                session: Some(session),
                                ..Self::default()
                            };
                        }
                    }
                }
            }
            "turn_context" => {
                let Some(session) = &mut self.session else {
                    return;
                };
                let Ok(context) = serde_json::from_str::<Context<'_>>(envelope.payload.get())
                else {
                    return;
                };
                if let (Some(at), Some(turn)) = (at, context.turn_id) {
                    observe_turn(session, &self.stopped_turns, turn, at);
                    if session.task.id.as_deref() == Some(turn) && at >= session.updated_at {
                        if let Some(model) = context.model.and_then(identifier) {
                            session.model = Some(model);
                        }
                        if let Some(cwd) = context
                            .cwd
                            .as_deref()
                            .map(PathBuf::from)
                            .filter(|path| path.is_absolute())
                        {
                            session.task.cwd = Some(cwd);
                        }
                    }
                }
            }
            "token_usage_record" => {
                let Some(session) = &mut self.session else {
                    return;
                };
                let (Some(at), Ok(record)) = (
                    at,
                    serde_json::from_str::<UsageRecord<'_>>(envelope.payload.get()),
                ) else {
                    return;
                };
                if let Some(tokens) = record.thread_token_usage {
                    update_tokens(session, &mut self.total_at, at, tokens);
                }
                if let Some(turn) = record.turn_id {
                    observe_turn(session, &self.stopped_turns, turn, at);
                    if session.task.id.as_deref() == Some(turn) && at >= session.updated_at {
                        if let Some(tokens) = record.turn_token_usage {
                            merge_tokens(&mut session.task.tokens, tokens.into());
                        }
                    }
                }
            }
            "event_msg" => {
                let Some(at) = at else {
                    return;
                };
                // Skip chat payloads without allocating their text or serializing their fields.
                let Ok(event) = serde_json::from_str::<Event<'_>>(envelope.payload.get()) else {
                    return;
                };
                if event.kind == "mcp_tool_call_end" {
                    self.record_mcp(envelope.payload, at);
                } else {
                    self.record_event(event, at);
                }
            }
            _ => {}
        }
    }

    fn record_event(&mut self, event: Event<'_>, at: u64) {
        let Some(session) = &mut self.session else {
            return;
        };
        match event.kind {
            "task_started" | "turn_started" => {
                let Some(id) = event.turn_id else {
                    return;
                };
                if self.stopped_turns.iter().any(|turn| turn == id) {
                    return;
                }
                if session.task.id.as_deref() != Some(id) {
                    session.model = None;
                    session.task = Task {
                        id: Some(id.to_owned()),
                        ..Task::default()
                    };
                }
                session.task.status = Status::Active;
                session.task.cwd = session.task.cwd.take().or_else(|| session.cwd.clone());
                session.task.started_at = Some(event.started_at.map(epoch_ms).unwrap_or(at));
            }
            "task_complete" | "turn_completed" | "turn_aborted" | "task_failed" => {
                if let Some(id) = event.turn_id {
                    if self.stopped_turns.iter().any(|ended| ended == id) {
                        return;
                    }
                    self.stopped_turns.push_back(id.to_owned());
                    if self.stopped_turns.len() > 16 {
                        self.stopped_turns.pop_front();
                    }
                    if session
                        .task
                        .id
                        .as_deref()
                        .is_some_and(|current| current != id)
                        && session.task.status == Status::Active
                    {
                        return;
                    }
                    if session.task.id.as_deref() != Some(id) {
                        session.model = None;
                        session.task = Task {
                            id: Some(id.to_owned()),
                            ..Task::default()
                        };
                    }
                }
                session.task.status = if event.kind == "task_failed" {
                    Status::Error
                } else {
                    Status::Idle
                };
                session.task.error = match event.kind {
                    "turn_aborted" => Some("turn_aborted"),
                    "task_failed" => Some("task_failed"),
                    _ => None,
                };
                session.task.ended_at = Some(event.completed_at.map(epoch_ms).unwrap_or(at));
                session.task.checkpoint_finished = event.turn_id.is_some();
                session.task.started_at =
                    event.started_at.map(epoch_ms).or(session.task.started_at);
                session.task.duration_ms = event.duration_ms.or_else(|| {
                    session
                        .task
                        .started_at
                        .and_then(|start| at.checked_sub(start))
                });
            }
            "error" | "turn_error" => {
                if at >= session.updated_at {
                    session.task.status = Status::Error;
                    session.task.error = Some("codex_error");
                }
            }
            "token_count" => {
                if let Some(tokens) = event
                    .info
                    .and_then(|info| info.total_token_usage)
                    .and_then(|usage| serde_json::from_str::<TokenWire>(usage.get()).ok())
                {
                    update_tokens(session, &mut self.total_at, at, tokens);
                }
                if self.quota_at.is_none_or(|previous| at >= previous) {
                    if let Some(mut limits) = event.rate_limits.and_then(valid_limits) {
                        limits.observed_at = at;
                        session.limits = Some(limits);
                        self.quota_at = Some(at);
                    }
                }
                // Rollouts may contain quota or lifetime counters outside a task.
                return;
            }
            _ => return,
        }
        session.updated_at = session.updated_at.max(at);
    }

    fn accept_history(&mut self, line: &[u8]) {
        let Ok(item) = serde_json::from_slice::<Envelope<'_>>(line) else {
            return;
        };
        let at = item.timestamp.and_then(timestamp);
        match item.kind {
            "turn_context" => {
                let Some(session) = self
                    .session
                    .as_mut()
                    .filter(|session| session.model.is_none())
                else {
                    return;
                };
                let Ok(context) = serde_json::from_str::<Context<'_>>(item.payload.get()) else {
                    return;
                };
                if context.turn_id.is_some() && context.turn_id == session.task.id.as_deref() {
                    session.model = context.model.and_then(identifier);
                }
            }
            "event_msg" => {
                let (Some(at), Ok(event)) =
                    (at, serde_json::from_str::<Event<'_>>(item.payload.get()))
                else {
                    return;
                };
                if event.kind == "mcp_tool_call_end" {
                    self.record_mcp(item.payload, at);
                } else if matches!(event.kind, "task_started" | "turn_started") {
                    if let Some(session) = self.session.as_mut() {
                        if session.task.started_at.is_none()
                            && event.turn_id.is_some()
                            && event.turn_id == session.task.id.as_deref()
                        {
                            session.task.started_at =
                                Some(event.started_at.map(epoch_ms).unwrap_or(at));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn read_session(meta: Meta<'_>, at: Option<u64>) -> Option<Session> {
    let id = session_id(meta.id)?;
    let source = meta.source.as_ref();
    let parent_id = meta.parent_thread_id.and_then(session_id).or_else(|| {
        source?
            .pointer("/subagent/thread_spawn/parent_thread_id")?
            .as_str()
            .and_then(session_id)
    });
    let role = source
        .and_then(|source| {
            source
                .pointer("/subagent/thread_spawn/agent_role")
                .or_else(|| source.pointer("/subagent/thread_spawn/agent_nickname"))
        })
        .and_then(Value::as_str)
        .and_then(identifier);
    let tool = if meta.originator == Some("codex_vscode")
        || source.and_then(Value::as_str) == Some("vscode")
    {
        Some(ToolId::CodexVscode)
    } else if matches!(source.and_then(Value::as_str), Some("cli" | "exec"))
        || meta.originator == Some("codex_cli_rs")
    {
        Some(ToolId::CodexCli)
    } else {
        None
    };
    Some(Session {
        id,
        parent_id,
        role,
        model: None,
        project: meta.cwd.as_deref().and_then(project_name),
        cwd: meta
            .cwd
            .as_deref()
            .map(PathBuf::from)
            .filter(|path| path.is_absolute()),
        engine_version: meta.cli_version.and_then(identifier),
        current: false,
        tool,
        total_tokens: None,
        limits: None,
        task: Task::default(),
        updated_at: at.or_else(|| meta.timestamp.and_then(timestamp))?,
    })
}

fn observe_turn(session: &mut Session, stopped: &VecDeque<String>, turn: &str, at: u64) {
    if stopped.iter().any(|id| id == turn) || at < session.updated_at {
        return;
    }
    if session.task.id.as_deref() != Some(turn) {
        session.model = None;
        session.task = Task {
            id: Some(turn.to_owned()),
            status: Status::Active,
            ..Task::default()
        };
    } else if matches!(session.task.status, Status::Unknown | Status::Error) {
        session.task.status = Status::Active;
    }
    session.updated_at = at;
}

fn update_tokens(session: &mut Session, last_at: &mut Option<u64>, at: u64, tokens: TokenWire) {
    let usage = super::Tokens::from(tokens);
    if usage == super::Tokens::default() || last_at.is_some_and(|previous| at < previous) {
        return;
    }
    merge_tokens(&mut session.total_tokens, usage);
    *last_at = Some(at);
}

fn merge_tokens(target: &mut Option<super::Tokens>, usage: super::Tokens) {
    if usage == super::Tokens::default() {
        return;
    }
    let target = target.get_or_insert_with(Default::default);
    target.input = target.input.max(usage.input);
    target.output = target.output.max(usage.output);
    target.cached_input = target.cached_input.max(usage.cached_input);
    target.total = target.total.max(usage.total);
}

fn valid_limits(mut limits: Limits) -> Option<Limits> {
    limits.limit_id = limits.limit_id.as_deref().and_then(identifier);
    let valid = |mut window: super::QuotaWindow| {
        let is_percent = |value: &f64| value.is_finite() && (0.0..=100.0).contains(value);
        window.used_percent = window.used_percent.filter(is_percent);
        window.remaining_percent = window.remaining_percent.filter(is_percent);
        window.resets_at = window.resets_at.map(epoch_ms);
        (window.used_percent.is_some()
            || window.remaining_percent.is_some()
            || window.resets_at.is_some())
        .then_some(window)
    };
    limits.primary = limits.primary.and_then(valid);
    limits.secondary = limits.secondary.and_then(valid);
    (limits.primary.is_some() || limits.secondary.is_some()).then_some(limits)
}

fn timestamp(value: &str) -> Option<u64> {
    u64::try_from(DateTime::parse_from_rfc3339(value).ok()?.timestamp_millis()).ok()
}

fn epoch_ms(value: u64) -> u64 {
    if value < 100_000_000_000 {
        value.saturating_mul(1000)
    } else {
        value
    }
}

fn session_id(value: &str) -> Option<String> {
    (value.len() == 36
        && value.bytes().enumerate().all(|(index, ch)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                ch == b'-'
            } else {
                ch.is_ascii_hexdigit()
            }
        }))
    .then(|| value.to_owned())
}

pub(super) fn identifier(value: &str) -> Option<String> {
    (!value.is_empty()
        && value.len() <= 96
        && !value.contains("://")
        && value
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_' | b'.' | b':' | b'/')))
    .then(|| value.to_owned())
}

fn project_name(path: &str) -> Option<String> {
    let label = path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()?;
    (!label.is_empty()
        && label.len() <= 128
        && !label.contains(':')
        && !label.chars().any(char::is_control))
    .then(|| label.to_owned())
}

#[derive(Deserialize)]
struct McpEvent<'a> {
    call_id: &'a str,
    invocation: Invocation<'a>,
    duration: Option<Duration>,
    #[serde(borrow)]
    result: &'a RawValue,
}

#[derive(Deserialize)]
struct Invocation<'a> {
    server: &'a str,
    tool: &'a str,
}

#[derive(Deserialize)]
struct McpResult<'a> {
    #[serde(rename = "Ok", borrow)]
    ok: Option<McpResponse<'a>>,
    #[serde(rename = "Err")]
    error: Option<&'a RawValue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct McpResponse<'a> {
    is_error: Option<bool>,
    #[serde(borrow)]
    structured_content: Option<&'a RawValue>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct FreeResponse<'a> {
    model: Option<&'a str>,
    #[serde(alias = "requestedModel")]
    requested_model: Option<&'a str>,
    usage: Option<FreeTokens>,
}

#[derive(Deserialize)]
struct FreeTokens {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    total_tokens: Option<u64>,
    prompt_tokens_details: Option<CachedTokens>,
}

#[derive(Deserialize)]
struct CachedTokens {
    cached_tokens: Option<u64>,
}

impl Records {
    fn record_mcp(&mut self, raw: &RawValue, at: u64) {
        let Ok(event) = serde_json::from_str::<McpEvent<'_>>(raw.get()) else {
            return;
        };
        if !["freellmapi", "freellmapi-bridge"]
            .iter()
            .any(|name| event.invocation.server.eq_ignore_ascii_case(name))
        {
            return;
        }
        let Ok(result) = serde_json::from_str::<McpResult<'_>>(event.result.get()) else {
            return;
        };
        let response = result.ok.as_ref();
        let is_error =
            result.error.is_some() || response.is_some_and(|result| result.is_error == Some(true));
        let structured = if is_error {
            None
        } else {
            response.and_then(|result| result.structured_content)
        };
        match event.invocation.tool {
            "usage_summary" => {
                if let Some(mut stats) = structured
                    .and_then(|payload| serde_json::from_str::<ServiceUsage>(payload.get()).ok())
                {
                    if !(0.0..=100.0).contains(&stats.success_rate) {
                        return;
                    }
                    stats.range = stats
                        .range
                        .filter(|range| matches!(range.as_str(), "24h" | "7d" | "30d"));
                    stats.observed_at = at;
                    if self
                        .service_usage
                        .as_ref()
                        .is_none_or(|previous| previous.observed_at <= at)
                    {
                        self.service_usage = Some(stats);
                    }
                }
            }
            "ask_freellmapi" => {
                if self.calls.iter().any(|call| call.id == event.call_id) {
                    return;
                }
                let payload = structured
                    .and_then(|result| serde_json::from_str::<FreeResponse<'_>>(result.get()).ok());
                let status = if is_error {
                    Status::Error
                } else if payload.is_some() {
                    Status::Idle
                } else {
                    Status::Unknown
                };
                let error_content = is_error
                    .then(|| response.and_then(|result| result.content).or(result.error))
                    .flatten();
                let http_status = error_content.and_then(free_error_text).and_then(|text| {
                    let code = text
                        .strip_prefix("FreeLLMAPI inference failed (")?
                        .split_once("):")?
                        .0
                        .parse::<u16>()
                        .ok()?;
                    (400..=599).contains(&code).then_some(code)
                });
                let diagnostic = error_content.and_then(free_error_text).and_then(|text| {
                    use crate::doctor::Rule;
                    if text.starts_with("FreeLLMAPI inference timed out") {
                        Some(Rule::McpTimeout)
                    } else {
                        crate::doctor::classify_log(&format!("MCP {text}"))
                    }
                });
                let duration_ms = event
                    .duration
                    .and_then(|duration| u64::try_from(duration.as_millis()).ok());
                self.calls.push_back(McpCall {
                    id: event.call_id.to_owned(),
                    model: payload
                        .as_ref()
                        .and_then(|payload| payload.model.and_then(identifier)),
                    status,
                    started_at: duration_ms.and_then(|elapsed| at.checked_sub(elapsed)),
                    finished_at: at,
                    duration_ms,
                    http_status,
                    diagnostic,
                    auto: payload.as_ref().and_then(|data| data.requested_model) == Some("auto"),
                    tokens: payload
                        .and_then(|payload| payload.usage)
                        .map(|usage| super::Tokens {
                            input: usage.prompt_tokens,
                            output: usage.completion_tokens,
                            total: usage.total_tokens,
                            cached_input: usage
                                .prompt_tokens_details
                                .and_then(|details| details.cached_tokens),
                        }),
                });
                self.calls
                    .make_contiguous()
                    .sort_by_key(|call| call.finished_at);
                if self.calls.len() > MAX_CALLS {
                    self.calls.pop_front();
                }
            }
            _ => {}
        }
    }
}

fn free_error_text(raw: &RawValue) -> Option<String> {
    let value: Value = serde_json::from_str(raw.get()).ok()?;
    let text = value
        .as_str()
        .or_else(|| value.get(0)?.get("text")?.as_str())?;
    Some(text.chars().take(1024).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "01234567-abcd-0123-abcd-0123456789ab";
    const PARENT: &str = "01234567-abcd-0123-abcd-0123456789ac";

    fn write(records: &mut Records, kind: &str, second: u8, payload: Value) {
        let line = json!({"type":kind,"timestamp":format!("2026-12-05T05:10:{second:02}Z"),"payload":payload});
        records.accept(&serde_json::to_vec(&line).unwrap());
    }

    fn fixture() -> Records {
        let mut records = Records::default();
        write(
            &mut records,
            "session_meta",
            0,
            json!({
                "id":ID,"originator":"codex_vscode","source":"vscode","cli_version":"0.171.0-alpha.13.2",
                "cwd":r"C:\Sensitive root\Project","creator_account_id":"private-account","base_instructions":"private prompt"
            }),
        );
        records
    }

    #[test]
    fn merges_duplicate_rollouts_by_id_and_preserves_a_confirmed_parent() {
        let mut a = fixture();
        let b = fixture();
        assert_eq!(
            deduplicate(
                [&a, &b]
                    .into_iter()
                    .filter_map(|record| record.session.as_ref())
            )
            .len(),
            1
        );
        write(
            &mut a,
            "session_meta",
            0,
            json!({
                "id":ID,"originator":"codex_vscode","parent_thread_id":PARENT,
                "source":{"subagent":{"thread_spawn":{"agent_role":"designer"}}}
            }),
        );
        let session = a.session.unwrap();
        assert_eq!(session.parent_id.as_deref(), Some(PARENT));
        assert_eq!(session.role.as_deref(), Some("designer"));
    }

    #[test]
    fn token_events_are_cumulative_and_turn_counters_are_separate() {
        let mut r = fixture();
        write(
            &mut r,
            "event_msg",
            1,
            json!({"type":"task_started","turn_id":"turn-1"}),
        );
        for second in 2..=3 {
            write(
                &mut r,
                "token_usage_record",
                second,
                json!({"turn_id":"turn-1",
                "thread_token_usage":{"total_tokens":60,"cached_input_tokens":9},
                "turn_token_usage":{"total_tokens":10,"output_tokens":5}}),
            );
        }
        write(
            &mut r,
            "event_msg",
            4,
            json!({"type":"token_count","info":{
            "last_token_usage":{"total_tokens":99},
            "total_token_usage":{"total_tokens":65,"input_tokens":38}}}),
        );
        write(
            &mut r,
            "token_usage_record",
            3,
            json!({"turn_id":"turn-1",
            "thread_token_usage":{"total_tokens":20}, "turn_token_usage":{"total_tokens":1}}),
        );
        let session = r.session.unwrap();
        let tokens = session.total_tokens.unwrap();
        assert_eq!(tokens.total, Some(65));
        assert_eq!(tokens.cached_input, Some(9));
        assert_eq!(session.task.tokens.unwrap().total, Some(10));
        assert!(session.limits.is_none());
    }

    #[test]
    fn lifecycle_requires_log_evidence_and_completion_survives_replay() {
        let mut r = fixture();
        r.accept(b"{\"type\":\"event_msg\", bad event");
        write(
            &mut r,
            "event_msg",
            1,
            json!({"type":"user_message","message":"private prompt"}),
        );
        assert_eq!(r.session.as_ref().unwrap().task.status, Status::Unknown);
        write(
            &mut r,
            "event_msg",
            2,
            json!({"type":"task_started","turn_id":"t"}),
        );
        assert_eq!(r.session.as_ref().unwrap().task.status, Status::Active);
        write(
            &mut r,
            "event_msg",
            3,
            json!({"type":"error","message":"protected error text"}),
        );
        assert_eq!(r.session.as_ref().unwrap().task.status, Status::Error);
        write(
            &mut r,
            "event_msg",
            4,
            json!({"type":"task_complete","turn_id":"t","last_agent_message":"private reply"}),
        );
        write(
            &mut r,
            "event_msg",
            2,
            json!({"type":"task_started","turn_id":"t"}),
        );
        let session = r.session.unwrap();
        assert_eq!(session.task.status, Status::Idle);
        let wire = serde_json::to_string(&session).unwrap();
        for forbidden in [
            "private-account",
            "private prompt",
            "private reply",
            "Sensitive root",
            "protected error text",
        ] {
            assert!(!wire.contains(forbidden));
        }
        assert_eq!(session.project.as_deref(), Some("Project"));
    }

    #[test]
    fn log_without_fresh_process_evidence_is_stale() {
        let mut r = fixture();
        write(
            &mut r,
            "event_msg",
            1,
            json!({"type":"task_started","turn_id":"t"}),
        );
        let at = r.session.as_ref().unwrap().updated_at;
        let mut journal = Journal::new(None, Some(ID.into()));
        journal.available = true;
        journal.tracks.insert(
            "fixture".into(),
            Track {
                records: r,
                ..Track::default()
            },
        );
        let recent = journal
            .sessions(ToolId::CodexVscode, Status::Running, at)
            .unwrap();
        assert!(recent[0].current);
        assert_eq!(recent[0].task.status, Status::Active);
        let old = journal
            .sessions(ToolId::CodexVscode, Status::Running, at + STALE_MS + 1)
            .unwrap();
        assert_eq!(old[0].task.status, Status::Stale);
        let stopped = journal
            .sessions(ToolId::CodexVscode, Status::Idle, at)
            .unwrap();
        assert_eq!(stopped[0].task.status, Status::Stale);
    }

    #[test]
    fn repeated_session_metadata_preserves_the_active_turn_model_and_counters() {
        let mut r = fixture();
        write(
            &mut r,
            "event_msg",
            1,
            json!({"type":"task_started","turn_id":"turn-1"}),
        );
        write(
            &mut r,
            "turn_context",
            2,
            json!({"turn_id":"turn-1","model":"gpt-6.2-sol"}),
        );
        write(
            &mut r,
            "token_usage_record",
            3,
            json!({"turn_id":"turn-1","thread_token_usage":{"total_tokens":12}}),
        );
        write(
            &mut r,
            "session_meta",
            4,
            json!({"id":ID,"originator":"codex_vscode","source":"vscode"}),
        );
        let session = r.session.unwrap();
        assert_eq!(session.model.as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(session.task.status, Status::Active);
        assert_eq!(session.total_tokens.unwrap().total, Some(12));
        assert_eq!(session.project.as_deref(), Some("Project"));
    }

    #[test]
    fn historical_metadata_applies_only_to_the_observed_turn() {
        let mut r = fixture();
        write(
            &mut r,
            "token_usage_record",
            10,
            json!({"turn_id":"turn-current","turn_token_usage":{"total_tokens":12}}),
        );
        for (turn, model) in [("older", "old-model"), ("turn-current", "current-model")] {
            let line = json!({"type":"turn_context","timestamp":"2026-12-05T05:10:03Z","payload":{"turn_id":turn,"model":model}});
            r.accept_history(&serde_json::to_vec(&line).unwrap());
        }
        let session = r.session.unwrap();
        assert_eq!(session.model.as_deref(), Some("current-model"));
        assert_eq!(session.task.status, Status::Active);
        assert_eq!(session.task.tokens.unwrap().total, Some(12));
    }

    #[test]
    fn quota_needs_a_confirmed_window_and_does_not_infer_remaining_tokens() {
        let mut r = fixture();
        write(
            &mut r,
            "event_msg",
            1,
            json!({"type":"token_count","rate_limits":{"limit_id":"codex","primary":null}}),
        );
        assert!(r.session.as_ref().unwrap().limits.is_none());
        write(
            &mut r,
            "event_msg",
            2,
            json!({"type":"token_count","rate_limits":{"limit_id":"codex",
            "primary":{"used_percent":15.0,"window_minutes":300,"resets_at":1796504174}}}),
        );
        let limits = r.session.unwrap().limits.unwrap();
        assert_eq!(limits.primary.as_ref().unwrap().used_percent, Some(15.0));
        assert_eq!(
            limits.primary.as_ref().unwrap().resets_at,
            Some(1796504174000)
        );
        assert!(limits.primary.unwrap().remaining_percent.is_none());
    }

    #[test]
    fn mcp_failures_and_duplicates_are_separate_from_agents() {
        let mut records = fixture();
        for (second, server, id, result) in [
            (
                1,
                "freellmapi",
                "call-a",
                json!({"Ok":{"isError":true,"content":[{"type":"text","text":"FreeLLMAPI inference failed (429): private message"}]}}),
            ),
            (2, "freellmapi", "call-a", json!({"Ok":{"isError":true}})),
            (
                3,
                "different-server",
                "call-b",
                json!({"Ok":{"structuredContent":{"model":"gpt-oss-20b"}}}),
            ),
            (
                4,
                "freellmapi",
                "call-c",
                json!({"Ok":{"structuredContent":{"model":"gpt-oss-20b","answer":"private answer",
                "usage":{"prompt_tokens":12,"completion_tokens":9,"total_tokens":21,"prompt_tokens_details":{"cached_tokens":2}}}}}),
            ),
        ] {
            write(
                &mut records,
                "event_msg",
                second,
                json!({"type":"mcp_tool_call_end","call_id":id,
                "invocation":{"server":server,"tool":"ask_freellmapi","arguments":{"api_key":"private key"}},
                "duration":{"secs":1,"nanos":0},"result":result}),
            );
        }
        assert_eq!(records.calls.len(), 2);
        assert_eq!(records.calls[0].status, Status::Error);
        assert_eq!(records.calls[0].http_status, Some(429));
        assert_eq!(
            records.calls[1].tokens.as_ref().unwrap().cached_input,
            Some(2)
        );
        assert!(records.session.unwrap().parent_id.is_none());
        assert!(!serde_json::to_string(&records.calls)
            .unwrap()
            .contains("private"));
    }
}
