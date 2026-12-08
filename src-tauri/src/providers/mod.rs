mod codex;
mod discovery;
mod jsonl;
mod process;

use crate::telemetry::{Metric, Sample};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

pub const PROVIDER_EVENT: &str = "acc://providers/snapshot";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolId {
    CodexCli,
    CodexVscode,
    ClaudeCode,
    GeminiCli,
    Ollama,
    OpenCode,
    Cline,
    FreeLlmApi,
}

impl ToolId {
    fn name(self) -> &'static str {
        match self {
            Self::CodexCli => "Codex CLI",
            Self::CodexVscode => "Codex for VS Code",
            Self::ClaudeCode => "Claude Code",
            Self::GeminiCli => "Gemini CLI",
            Self::Ollama => "Ollama",
            Self::OpenCode => "OpenCode",
            Self::Cline => "Cline",
            Self::FreeLlmApi => "FreeLLMAPI",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Unavailable,
    #[default]
    Unknown,
    Installed,
    Running,
    Idle,
    Active,
    Error,
    Stale,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resources {
    count: usize,
    cpu_percent: Option<f64>,
    memory_bytes: Option<u64>,
    cpu_samples: usize,
    memory_samples: usize,
}

#[derive(Clone, Default, Deserialize, Debug, PartialEq, Serialize)]
pub(super) struct TokenWire {
    input_tokens: Option<u64>,
    cached_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    total_tokens: Option<u64>,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    input: Option<u64>,
    cached_input: Option<u64>,
    output: Option<u64>,
    total: Option<u64>,
}

impl From<TokenWire> for Tokens {
    fn from(value: TokenWire) -> Self {
        Self {
            input: value.input_tokens,
            cached_input: value.cached_input_tokens,
            output: value.output_tokens,
            total: value.total_tokens,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct QuotaWindow {
    used_percent: Option<f64>,
    remaining_percent: Option<f64>,
    window_minutes: Option<u64>,
    resets_at: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct Limits {
    limit_id: Option<String>,
    primary: Option<QuotaWindow>,
    secondary: Option<QuotaWindow>,
    #[serde(skip_deserializing)]
    observed_at: u64,
}

impl Limits {
    pub(crate) fn add_doctor_evidence(&self, check: &mut crate::doctor::Check) {
        check.last_at = Some(self.observed_at);
        for (window, usage, reset) in [
            (&self.primary, "quotaPrimaryPercent", "quotaPrimaryReset"),
            (
                &self.secondary,
                "quotaSecondaryPercent",
                "quotaSecondaryReset",
            ),
        ] {
            if let Some(window) = window {
                if let Some(used) = window.used_percent.filter(|n| n.is_finite() && *n >= 0.0) {
                    check
                        .values
                        .insert(usage.into(), (used * 100.0).round() as u64);
                }
                if let Some(at) = window.resets_at {
                    check.values.insert(reset.into(), at);
                }
            }
        }
    }

    pub(crate) fn scheduler_reset(&self, now: u64) -> Option<u64> {
        if self.scheduler_state(now) != crate::scheduler::Quota::Exhausted {
            return None;
        }
        [self.primary.as_ref(), self.secondary.as_ref()]
            .into_iter()
            .flatten()
            .filter(|window| window.used_percent.is_some_and(|used| used >= 100.0))
            .filter_map(|window| window.resets_at)
            .filter(|at| *at > now && *at - now <= 900_000)
            .min()
    }

    pub(crate) fn observed_at(&self) -> u64 {
        self.observed_at
    }

    pub(crate) fn scheduler_state(&self, now: u64) -> crate::scheduler::Quota {
        use crate::scheduler::Quota;
        if self.observed_at > now || now - self.observed_at > 300_000 {
            return Quota::Unknown;
        }
        let mut available = false;
        let mut unknown = false;
        for window in [self.primary.as_ref(), self.secondary.as_ref()]
            .into_iter()
            .flatten()
        {
            match (window.used_percent, window.resets_at) {
                (_, Some(at)) if at <= now => unknown = true,
                (Some(used), _) if (100.0..).contains(&used) => return Quota::Exhausted,
                (Some(used), _) if (0.0..100.0).contains(&used) => available = true,
                _ => unknown = true,
            }
        }
        if available && !unknown {
            Quota::Available
        } else {
            Quota::Unknown
        }
    }
}

#[cfg(test)]
#[test]
fn scheduler_quota_checks_freshness_and_never_treats_reset_as_capacity() {
    use crate::scheduler::Quota;
    let mut limits = Limits {
        observed_at: 400_000,
        primary: Some(QuotaWindow {
            used_percent: Some(100.0),
            resets_at: Some(420_000),
            ..QuotaWindow::default()
        }),
        ..Limits::default()
    };
    assert!(limits.scheduler_state(410_000) == Quota::Exhausted);
    assert!(limits.scheduler_state(420_000) == Quota::Unknown);
    limits.primary.as_mut().unwrap().used_percent = Some(30.0);
    assert!(limits.scheduler_state(410_000) == Quota::Available);
    limits.primary.as_mut().unwrap().resets_at = Some(1_200_000);
    assert!(limits.scheduler_state(701_000) == Quota::Unknown);
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    #[serde(skip)]
    id: Option<String>,
    #[serde(skip)]
    cwd: Option<PathBuf>,
    #[serde(skip)]
    checkpoint_finished: bool,
    status: Status,
    started_at: Option<u64>,
    ended_at: Option<u64>,
    duration_ms: Option<u64>,
    error: Option<&'static str>,
    tokens: Option<Tokens>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    id: String,
    parent_id: Option<String>,
    role: Option<String>,
    model: Option<String>,
    project: Option<String>,
    #[serde(skip)]
    cwd: Option<PathBuf>,
    engine_version: Option<String>,
    current: bool,
    updated_at: u64,
    total_tokens: Option<Tokens>,
    limits: Option<Limits>,
    task: Task,
    #[serde(skip)]
    tool: Option<ToolId>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCall {
    #[serde(skip)]
    id: String,
    model: Option<String>,
    status: Status,
    started_at: Option<u64>,
    finished_at: u64,
    duration_ms: Option<u64>,
    http_status: Option<u16>,
    #[serde(skip)]
    diagnostic: Option<crate::doctor::Rule>,
    #[serde(skip)]
    auto: bool,
    tokens: Option<Tokens>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct ServiceUsage {
    range: Option<String>,
    requests: u64,
    success_rate: f64,
    input_tokens: u64,
    output_tokens: u64,
    #[serde(skip_deserializing)]
    observed_at: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    installation: bool,
    processes: bool,
    sessions: bool,
    task_events: bool,
    tokens: bool,
    limits: bool,
    agents: bool,
    mcp_calls: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    id: ToolId,
    name: &'static str,
    version: Option<String>,
    installation: Status,
    process_status: Status,
    task_status: Status,
    resources: Option<Resources>,
    sessions: Option<Vec<Session>>,
    calls: Option<Vec<McpCall>>,
    service_usage: Option<ServiceUsage>,
    updated_at: u64,
    sources: Vec<&'static str>,
    #[serde(rename = "confidence")]
    confidence: &'static str,
    capabilities: Capabilities,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSnapshot {
    schema_version: u32,
    revision: u32,
    updated_at: u64,
    tools: Vec<Tool>,
}

impl ProviderSnapshot {
    pub fn doctor_checks(&self, now: u64) -> Vec<crate::doctor::Check> {
        use crate::doctor::{self, Category, Check, Rule, Status as Health};
        let mut checks = Vec::new();
        for tool in &self.tools {
            let age = now.saturating_sub(tool.updated_at);
            let category = if tool.id == ToolId::FreeLlmApi {
                Category::Providers
            } else {
                Category::Tools
            };
            let status = if self.updated_at == 0 || now.saturating_sub(self.updated_at) > 120_000 {
                Health::Unknown
            } else {
                match (tool.installation, tool.process_status, tool.task_status) {
                    (_, Status::Error, _) | (_, _, Status::Error) => Health::Warning,
                    (Status::Installed, _, _) | (_, Status::Running, _) => Health::Healthy,
                    (Status::Unavailable | Status::Unknown, _, _)
                        if tool.capabilities.installation
                            && tool.id != ToolId::FreeLlmApi
                            && tool.sources.is_empty() =>
                    {
                        Health::NotInstalled
                    }
                    _ => Health::Unknown,
                }
            };
            let mut item = Check::new(tool.name, category, Rule::Tool, status, "providers")
                .number("ageMs", age)
                .number("sources", tool.sources.len() as u64);
            item.subject = Some(tool.name.into());
            item.version = tool.version.as_deref().and_then(doctor::version);
            if let Some(resources) = &tool.resources {
                item = item.number("processes", resources.count as u64);
                if let Some(memory) = resources
                    .memory_bytes
                    .filter(|_| resources.memory_samples == resources.count)
                {
                    item = item.number("workingBytes", memory);
                }
                if let Some(cpu) = resources
                    .cpu_percent
                    .filter(|value| value.is_finite() && resources.cpu_samples == resources.count)
                {
                    item = item.number("processCpuPercent", (cpu * 100.0).round() as u64);
                }
            }
            if let Some(sessions) = &tool.sessions {
                item = item
                    .number("sessions", sessions.len() as u64)
                    .number(
                        "activeSessions",
                        sessions
                            .iter()
                            .filter(|s| s.task.status == Status::Active)
                            .count() as u64,
                    )
                    .number(
                        "sessionErrors",
                        sessions
                            .iter()
                            .filter(|s| s.task.status == Status::Error)
                            .count() as u64,
                    );
            }
            checks.push(item);
            if tool.id != ToolId::FreeLlmApi {
                continue;
            }
            let mut routing = Check::new(
                "freellmapi-routing",
                category,
                Rule::Routing,
                Health::Unknown,
                "providers",
            );
            if let Some(usage) = &tool.service_usage {
                routing = routing
                    .number("requests", usage.requests)
                    .number("inputTokens", usage.input_tokens)
                    .number("outputTokens", usage.output_tokens);
                routing.last_at = Some(usage.observed_at);
            }
            if let Some(calls) = &tool.calls {
                routing = routing.number("calls", calls.len() as u64);
                routing = routing
                    .number(
                        "requestErrors",
                        calls
                            .iter()
                            .filter(|call| call.status == Status::Error)
                            .count() as u64,
                    )
                    .number(
                        "structuredReplies",
                        calls
                            .iter()
                            .filter(|call| call.status == Status::Idle)
                            .count() as u64,
                    )
                    .number(
                        "unclassifiedReplies",
                        calls
                            .iter()
                            .filter(|call| call.status == Status::Unknown)
                            .count() as u64,
                    );
                if let Some(last) = calls.iter().max_by_key(|call| call.finished_at) {
                    let mut latest = Check::new(
                        "freellmapi-last",
                        category,
                        Rule::Routing,
                        match last.status {
                            Status::Error => Health::Warning,
                            Status::Idle => Health::Healthy,
                            _ => Health::Unknown,
                        },
                        "providers",
                    );
                    latest.subject = Some("FreeLLMAPI".into());
                    latest.last_at = Some(last.finished_at);
                    if let Some(code) = last.http_status {
                        latest.values.insert("httpCode".into(), u64::from(code));
                    }
                    if let Some(model) = last.model.as_deref().and_then(doctor::public_model) {
                        latest.model = Some(model.to_owned());
                    }
                    checks.push(latest);
                }
                routing = routing
                    .number(
                        "autoCalls",
                        calls.iter().filter(|call| call.auto).count() as u64,
                    )
                    .number(
                        "modelObserved",
                        calls.iter().filter(|call| call.model.is_some()).count() as u64,
                    );
                for (index, call) in calls.iter().take(24).enumerate() {
                    let Some(rule) = call
                        .http_status
                        .and_then(doctor::http)
                        .or(call.diagnostic)
                        .or_else(|| {
                            let model = call.model.as_deref()?;
                            matches!(
                                model,
                                "omni-moderation-latest"
                                    | "omni-moderation-2024-09-26"
                                    | "text-embedding-3-small"
                                    | "text-embedding-3-large"
                                    | "text-embedding-ada-002"
                            )
                            .then_some(Rule::ModelMismatch)
                        })
                    else {
                        continue;
                    };
                    let mut item = Check::new(
                        format!("provider-http-{index}"),
                        category,
                        rule,
                        Health::Warning,
                        "providers",
                    );
                    item.subject = Some("FreeLLMAPI".into());
                    item.last_at = Some(call.finished_at);
                    item.elapsed_ms = call.duration_ms.unwrap_or_default();
                    checks.push(item);
                }
            }
            checks.push(routing);
        }
        checks
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MobileTool {
    id: ToolId,
    installation: Status,
    process_status: Status,
    task_status: Status,
    session_count: Option<usize>,
    active_sessions: Option<usize>,
    quota: Option<MobileQuota>,
    agents: Option<Vec<MobileAgent>>,
    resources: Option<Resources>,
    observed_session_usage: Option<Tokens>,
    observed_usage_at: Option<u64>,
    service_usage: Option<ServiceUsage>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MobileQuota {
    observed_at: u64,
    primary: Option<QuotaWindow>,
    secondary: Option<QuotaWindow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MobileAgent {
    child: bool,
    status: Status,
    model: Option<&'static str>,
    tokens: Option<Tokens>,
    children: Vec<MobileAgent>,
}

pub struct MobileEventEvidence {
    pub key: String,
    pub at: u64,
    pub kind: &'static str,
    pub tool: ToolId,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileProviders {
    schema_version: u32,
    revision: u32,
    updated_at: u64,
    tools: Vec<MobileTool>,
}

#[derive(Default)]
struct AdapterData {
    sessions: Option<Vec<Session>>,
    calls: Option<Vec<McpCall>>,
    service_usage: Option<ServiceUsage>,
}

trait Adapter {
    fn id(&self) -> ToolId;
    fn read(&self, _: &codex::Journal, _: Status, _: u64) -> AdapterData {
        AdapterData::default()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            installation: true,
            processes: self.id() != ToolId::Cline,
            sessions: false,
            task_events: false,
            tokens: false,
            limits: false,
            agents: false,
            mcp_calls: false,
        }
    }
}

struct ProcessAdapter(ToolId);
impl Adapter for ProcessAdapter {
    fn id(&self) -> ToolId {
        self.0
    }
}

struct CodexAdapter(ToolId);
impl Adapter for CodexAdapter {
    fn id(&self) -> ToolId {
        self.0
    }
    fn read(&self, journal: &codex::Journal, process: Status, now: u64) -> AdapterData {
        AdapterData {
            sessions: journal.sessions(self.0, process, now),
            ..AdapterData::default()
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            installation: true,
            processes: true,
            sessions: true,
            task_events: true,
            tokens: true,
            limits: true,
            agents: true,
            mcp_calls: false,
        }
    }
}

struct FreeAdapter;
impl Adapter for FreeAdapter {
    fn id(&self) -> ToolId {
        ToolId::FreeLlmApi
    }
    fn read(&self, journal: &codex::Journal, _: Status, _: u64) -> AdapterData {
        AdapterData {
            calls: journal.calls(),
            service_usage: journal.service_usage(),
            ..AdapterData::default()
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            installation: true,
            processes: true,
            sessions: false,
            task_events: true,
            tokens: true,
            limits: false,
            agents: false,
            mcp_calls: true,
        }
    }
}

const ADAPTERS: &[&dyn Adapter] = &[
    &CodexAdapter(ToolId::CodexVscode),
    &CodexAdapter(ToolId::CodexCli),
    &ProcessAdapter(ToolId::ClaudeCode),
    &ProcessAdapter(ToolId::GeminiCli),
    &ProcessAdapter(ToolId::Ollama),
    &ProcessAdapter(ToolId::OpenCode),
    &ProcessAdapter(ToolId::Cline),
    &FreeAdapter,
];

impl ProviderSnapshot {
    pub(crate) fn scheduler_limits(&self) -> Option<Limits> {
        self.tools
            .iter()
            .filter(|tool| matches!(tool.id, ToolId::CodexCli | ToolId::CodexVscode))
            .flat_map(|tool| tool.sessions.iter().flatten())
            .filter_map(|session| session.limits.as_ref())
            .filter(|limit| limit.limit_id.as_deref().is_none_or(|id| id == "codex"))
            .max_by_key(|limit| limit.observed_at)
            .cloned()
    }
    pub fn checkpoint_activity(&self) -> impl Iterator<Item = crate::timemachine::Activity> + '_ {
        self.tools
            .iter()
            .filter(|tool| matches!(tool.id, ToolId::CodexCli | ToolId::CodexVscode))
            .flat_map(|tool| tool.sessions.iter().flatten())
            .filter_map(|session| {
                let task = &session.task;
                let cwd = task.cwd.as_ref()?;
                let turn = task.id.as_ref()?;
                let (finished, at) = task
                    .ended_at
                    .filter(|_| task.checkpoint_finished)
                    .map(|at| (true, at))
                    .or_else(|| {
                        (task.status == Status::Active && session.current)
                            .then_some((false, task.started_at?))
                    })?;
                if self.updated_at.saturating_sub(at) > 60_000 {
                    return None;
                }
                Some(crate::timemachine::Activity {
                    cwd: cwd.clone(),
                    session: session.id.clone(),
                    turn: turn.clone(),
                    at,
                    finished,
                })
            })
    }

    pub fn for_mobile(&self) -> MobileProviders {
        MobileProviders {
            schema_version: 1,
            revision: self.revision,
            updated_at: self.updated_at,
            tools: self
                .tools
                .iter()
                .map(|tool| {
                    let sessions = tool.sessions.as_deref();
                    let usage = sessions
                        .and_then(|items| items.iter().find(|item| item.total_tokens.is_some()));
                    MobileTool {
                        id: tool.id,
                        installation: tool.installation,
                        process_status: tool.process_status,
                        task_status: tool.task_status,
                        session_count: sessions.map(<[Session]>::len),
                        active_sessions: sessions.map(|items| {
                            items
                                .iter()
                                .filter(|item| item.task.status == Status::Active)
                                .count()
                        }),
                        quota: sessions
                            .and_then(|items| {
                                items
                                    .iter()
                                    .filter_map(|item| item.limits.as_ref())
                                    .max_by_key(|quota| quota.observed_at)
                            })
                            .map(|quota| MobileQuota {
                                observed_at: quota.observed_at,
                                primary: quota.primary.clone(),
                                secondary: quota.secondary.clone(),
                            }),
                        agents: sessions.map(mobile_agents),
                        resources: tool.resources.clone(),
                        observed_session_usage: usage
                            .and_then(|session| session.total_tokens.clone()),
                        observed_usage_at: usage.map(|session| session.updated_at),
                        service_usage: tool.service_usage.clone(),
                    }
                })
                .collect(),
        }
    }

    pub(crate) fn mobile_states(&self) -> impl Iterator<Item = (ToolId, Status, Status)> + '_ {
        self.tools
            .iter()
            .map(|tool| (tool.id, tool.process_status, tool.task_status))
    }

    pub fn mobile_events(&self) -> Vec<MobileEventEvidence> {
        let mut result = Vec::new();
        for tool in &self.tools {
            for session in tool.sessions.iter().flatten() {
                let Some(turn) = session.task.id.as_deref() else {
                    continue;
                };
                let error = session.task.error.is_some();
                let events = [
                    ("task_started", session.task.started_at),
                    ("task_finished", session.task.ended_at.filter(|_| !error)),
                    (
                        "task_error",
                        error.then(|| session.task.ended_at.unwrap_or(session.updated_at)),
                    ),
                ];
                for (kind, at) in events {
                    if let Some(at) = at {
                        result.push(MobileEventEvidence {
                            key: format!("{}:{turn}:{kind}", session.id),
                            at,
                            kind,
                            tool: tool.id,
                        });
                    }
                }
            }
            for call in tool
                .calls
                .iter()
                .flatten()
                .filter(|call| call.status == Status::Error || call.status == Status::Idle)
            {
                let kind = if call.status == Status::Error {
                    "mcp_error"
                } else {
                    "mcp_finished"
                };
                result.push(MobileEventEvidence {
                    key: format!("mcp:{}:{kind}", call.id),
                    at: call.finished_at,
                    kind,
                    tool: tool.id,
                });
            }
        }
        result
    }
}

fn mobile_agents(sessions: &[Session]) -> Vec<MobileAgent> {
    fn node(
        session: &Session,
        sessions: &[Session],
        depth: usize,
        seen: &mut Vec<String>,
    ) -> MobileAgent {
        seen.push(session.id.clone());
        let mut children = Vec::new();
        if depth < 4 {
            for child in sessions
                .iter()
                .filter(|node| node.parent_id.as_deref() == Some(&session.id))
            {
                if !seen.contains(&child.id) {
                    children.push(node(child, sessions, depth + 1, seen));
                }
            }
        }
        let model = session.model.as_deref().and_then(|value| {
            [
                "gpt-6.2-sol",
                "gpt-6.2-astra",
                "gpt-6.1-sol",
                "gpt-6.1-astra",
                "gpt-5.5",
                "gpt-5.4",
                "gpt-5.3-codex",
                "gpt-oss-20b",
                "gpt-oss-120b",
            ]
            .into_iter()
            .find(|approved| *approved == value)
        });
        MobileAgent {
            child: session.parent_id.is_some(),
            status: session.task.status,
            model,
            tokens: session.total_tokens.clone(),
            children,
        }
    }
    let mut seen = Vec::with_capacity(sessions.len());
    let mut result = Vec::new();
    for session in sessions.iter().filter(|session| {
        session
            .parent_id
            .as_ref()
            .is_none_or(|parent| !sessions.iter().any(|entry| &entry.id == parent))
    }) {
        result.push(node(session, sessions, 0, &mut seen));
    }
    for session in sessions {
        if !seen.contains(&session.id) {
            result.push(node(session, sessions, 0, &mut seen));
        }
    }
    result
}

#[derive(Clone, Default)]
pub struct ProviderCache(Arc<RwLock<Option<Arc<ProviderSnapshot>>>>);

impl ProviderCache {
    pub fn latest(&self) -> Option<Arc<ProviderSnapshot>> {
        self.0.read().ok()?.clone()
    }
}

pub struct ProviderScan {
    cache: ProviderCache,
    catalog: discovery::Catalog,
    journal: codex::Journal,
    last_poll: Option<Instant>,
    revision: u32,
}

impl ProviderScan {
    pub fn new(cache: ProviderCache) -> Self {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from);
        let codex_home = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|home| home.join(".codex")));
        Self {
            cache,
            catalog: discovery::Catalog::new(home),
            revision: 0,
            last_poll: None,
            journal: codex::Journal::new(codex_home, std::env::var("CODEX_THREAD_ID").ok()),
        }
    }

    pub fn observe(&mut self, sample: &Sample, manual: bool) -> Option<Arc<ProviderSnapshot>> {
        if !manual
            && self
                .last_poll
                .is_some_and(|last| last.elapsed() < Duration::from_secs(5))
        {
            return None;
        }
        self.last_poll = Some(Instant::now());
        self.catalog.refresh(manual);
        self.journal.refresh(manual);
        let now = chrono::Utc::now().timestamp_millis().max(0) as u64;
        let resources = match &sample.processes {
            Metric::Available(rows) => Some(process::aggregate(rows)),
            Metric::Unavailable => None,
        };
        let tools = ADAPTERS
            .iter()
            .map(|adapter| {
                let id = adapter.id();
                let installation = self.catalog.installations.get(&id);
                let process_status = if id == ToolId::Cline || resources.is_none() {
                    Status::Unknown
                } else if resources
                    .as_ref()
                    .is_some_and(|items| items.contains_key(&id))
                {
                    Status::Running
                } else if installation.is_some() {
                    Status::Idle
                } else {
                    Status::Unknown
                };
                let resources = resources.as_ref().and_then(|items| items.get(&id)).cloned();
                let AdapterData {
                    sessions,
                    calls,
                    service_usage,
                } = adapter.read(&self.journal, process_status, now);
                let task_status = if let Some(sessions) = &sessions {
                    [Status::Active, Status::Error, Status::Stale, Status::Idle]
                        .into_iter()
                        .find(|status| {
                            sessions
                                .iter()
                                .any(|session| session.task.status == *status)
                        })
                        .unwrap_or(Status::Unknown)
                } else if let Some(call) = calls.as_ref().and_then(|calls| calls.first()) {
                    if now.saturating_sub(call.finished_at) > 180_000 {
                        Status::Stale
                    } else {
                        call.status
                    }
                } else {
                    Status::Unavailable
                };
                let mut sources = Vec::new();
                if let Some(installation) = installation {
                    sources.push(installation.source);
                }
                if resources.is_some() {
                    sources.push("process_snapshot");
                }
                if sessions.is_some() {
                    sources.push("codex_rollout");
                }
                if calls.is_some() || service_usage.is_some() {
                    sources.push("mcp_rollout");
                }
                Tool {
                    id,
                    name: id.name(),
                    version: installation.and_then(|item| item.version.clone()),
                    installation: if installation.is_some() || resources.is_some() {
                        Status::Installed
                    } else {
                        Status::Unknown
                    },
                    process_status,
                    task_status,
                    resources,
                    sessions,
                    calls,
                    service_usage,
                    updated_at: now,
                    confidence: if sources.is_empty() {
                        "unknown"
                    } else {
                        "observed"
                    },
                    sources,
                    capabilities: adapter.capabilities(),
                }
            })
            .collect();
        self.revision = self.revision.checked_add(1)?;
        let result = Arc::new(ProviderSnapshot {
            schema_version: 1,
            revision: self.revision,
            updated_at: now,
            tools,
        });
        if let Ok(mut cached) = self.cache.0.write() {
            *cached = Some(result.clone());
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricted_mobile_projection_exposes_counts_and_aggregate_usage_only() {
        let tool = Tool {
            id: ToolId::CodexVscode,
            name: "Desktop label",
            version: None,
            installation: Status::Installed,
            process_status: Status::Running,
            task_status: Status::Unknown,
            resources: None,
            sessions: Some(vec![Session {
                id: "private identifier".into(),
                parent_id: Some("private parent".into()),
                role: Some("private role".into()),
                model: Some("private model".into()),
                project: Some("private project".into()),
                cwd: None,
                engine_version: None,
                current: true,
                updated_at: 4,
                total_tokens: Some(Tokens {
                    total: Some(8),
                    ..Tokens::default()
                }),
                limits: None,
                task: Task::default(),
                tool: None,
            }]),
            calls: None,
            service_usage: None,
            updated_at: 5,
            sources: vec!["codex_rollout"],
            confidence: "observed",
            capabilities: CodexAdapter(ToolId::CodexVscode).capabilities(),
        };
        let snapshot = ProviderSnapshot {
            schema_version: 1,
            revision: 1,
            updated_at: 5,
            tools: vec![tool],
        };
        let mobile = serde_json::to_value(snapshot.for_mobile()).unwrap();
        let tool = &mobile["tools"][0];
        assert_eq!(mobile["schemaVersion"], 1);
        assert_eq!(tool["sessionCount"], 1);
        assert_eq!(tool["observedSessionUsage"]["total"], 8);
        for key in [
            "sessions",
            "calls",
            "sources",
            "path",
            "project",
            "processes",
            "prompt",
            "role",
        ] {
            assert!(tool.get(key).is_none());
        }
        assert!(!mobile.to_string().contains("private"));
    }
}
