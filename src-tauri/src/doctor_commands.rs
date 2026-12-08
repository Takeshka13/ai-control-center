use crate::{
    passport_commands,
    state::AppState,
    timeline_commands::{pick, Machine},
};
use ai_control_center::{
    connect::{now_ms, Connect},
    doctor::{
        self,
        config::{self, Format, Target},
        history::History,
        Category, Check, Report, Rule, Status,
    },
    providers::ProviderCache,
    scheduler::Scheduler,
    telemetry::{Metric, Monitor},
    timemachine::Timeline,
};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};
use tokio::sync::watch;

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone)]
pub struct Doctor {
    directory: Option<PathBuf>,
    active: Arc<Mutex<Option<Cancel>>>,
    targets: Arc<Mutex<Vec<Target>>>,
    free_mcp: Arc<Mutex<Option<Check>>>,
}

#[derive(Clone)]
struct Cancel {
    flag: Arc<AtomicBool>,
    signal: watch::Sender<bool>,
}

struct Job(Doctor, Cancel);

fn lock<T>(value: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    value.lock().map_err(|_| "internal")
}

impl Doctor {
    pub fn new(directory: Option<PathBuf>) -> Self {
        Self {
            directory,
            active: Arc::default(),
            targets: Arc::default(),
            free_mcp: Arc::default(),
        }
    }

    fn begin(&self) -> Result<Job> {
        let mut running = lock(&self.active)?;
        if running.is_some() {
            return Err("busy");
        }
        let cancel = Cancel {
            flag: Arc::default(),
            signal: watch::channel(false).0,
        };
        *running = Some(cancel.clone());
        Ok(Job(self.clone(), cancel))
    }

    pub fn cancel(&self) -> Result<()> {
        if let Some(task) = lock(&self.active)?.as_ref() {
            task.flag.store(true, Ordering::Release);
            task.signal.send_replace(true);
        }
        Ok(())
    }

    fn history(&self) -> Result<History> {
        let path = self
            .directory
            .as_ref()
            .ok_or("history")?
            .join("doctor.sqlite3");
        History::open(&path).map_err(|_| "history")
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Ok(mut active) = self.0.active.lock() {
            active.take();
        }
    }
}

impl Job {
    fn check(&self) -> Result<()> {
        if self.1.flag.load(Ordering::Acquire) {
            Err("cancelled")
        } else {
            Ok(())
        }
    }

    fn finish(
        &self,
        app: &AppHandle,
        start: Instant,
        scope: Category,
        mut checks: Vec<Check>,
    ) -> Result<Run> {
        self.check()?;
        if matches!(scope, Category::All | Category::Providers) {
            let local = lock(&self.0.free_mcp)?.clone().unwrap_or_else(|| {
                Check::new(
                    "freellmapi-local",
                    Category::Providers,
                    Rule::FreeLlmLocal,
                    Status::NotChecked,
                    "mcpHttp",
                )
            });
            if local.status == Status::Healthy
                && checks.iter().any(|check| {
                    check.rule == Rule::Http502 && check.subject.as_deref() == Some("FreeLLMAPI")
                })
            {
                checks.insert(
                    0,
                    Check::new(
                        "freellmapi-gateway",
                        Category::Providers,
                        Rule::FreeLlmGateway,
                        Status::Warning,
                        "providers",
                    ),
                );
            }
            checks.push(local);
        }
        let report = Report {
            at: now_ms(),
            duration_ms: doctor::elapsed(start),
            checks,
            scope,
        };
        let history_saved = self
            .0
            .history()
            .and_then(|mut db| db.save(&report).map_err(|_| "history"))
            .is_ok();
        if scope == Category::All {
            app.state::<Connect>().publish_doctor(Some(report.mobile()));
        }
        Ok(Run {
            report,
            targets: lock(&self.0.targets)?.clone(),
            history_saved,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    report: Report,
    targets: Vec<Target>,
    history_saved: bool,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ActionInput {
    Run {
        category: Category,
        integrity: bool,
    },
    Config {
        format: Format,
    },
    Log {
        tool: LogTool,
    },
    Probe {
        target: String,
        port: u16,
        consent: bool,
        path: Option<String>,
    },
    Clear {
        consent: bool,
    },
    History,
    Latest,
    Export {
        format: ExportFormat,
        content: String,
        copy: bool,
        consent: bool,
    },
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Markdown,
    Json,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LogTool {
    Codex,
    Claude,
    Cline,
    Ollama,
    FreeLlmApi,
    App,
    Other,
}

impl LogTool {
    fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Cline => "Cline",
            Self::Ollama => "Ollama",
            Self::FreeLlmApi => "FreeLLMAPI",
            Self::App => "AI Control Center",
            Self::Other => "MCP",
        }
    }
}

#[tauri::command]
pub fn doctor_cancel(state: State<'_, Doctor>) -> Result<()> {
    state.cancel()
}

#[tauri::command]
pub async fn ai_doctor(app: AppHandle, input: ActionInput) -> Result<serde_json::Value> {
    if let ActionInput::Probe {
        target,
        port,
        consent,
        path,
    } = input
    {
        if !consent {
            return Err("consent");
        }
        let state = app.state::<Doctor>();
        let job = state.begin()?;
        let address: std::net::IpAddr = target.parse().map_err(|_| "scope")?;
        let target = lock(&state.targets)?
            .iter()
            .copied()
            .find(|candidate| {
                candidate.address == address
                    && candidate.port == port
                    && (path.is_none() || candidate.path == path.as_deref())
            })
            .ok_or("scope")?;
        let start = Instant::now();
        let result = if path.is_some() {
            doctor::mcp::diagnose(target, &job.1.signal).await?
        } else {
            vec![config::probe(target, &job.1.signal).await?]
        };
        if target.free_llm_api && path.is_some() {
            let status = result
                .iter()
                .find(|row| row.rule == Rule::McpProtocol)
                .map_or(Status::Unknown, |row| {
                    if row.status == Status::Healthy {
                        Status::Healthy
                    } else {
                        Status::Unknown
                    }
                });
            let mut check = Check::new(
                "freellmapi-local",
                Category::Providers,
                Rule::FreeLlmLocal,
                status,
                "mcpHttp",
            );
            check.last_at = Some(now_ms());
            *lock(&state.free_mcp)? = Some(check);
        }
        return tauri::async_runtime::spawn_blocking(move || {
            json(job.finish(&app, start, Category::Mcp, result)?)
        })
        .await
        .map_err(|_| "internal")?;
    }
    tauri::async_runtime::spawn_blocking(move || handle(&app, input))
        .await
        .map_err(|_| "internal")?
}

fn json(value: impl Serialize) -> Result<serde_json::Value> {
    serde_json::to_value(value).map_err(|_| "internal")
}

fn handle(app: &AppHandle, input: ActionInput) -> Result<serde_json::Value> {
    let state = app.state::<Doctor>();
    let start = Instant::now();
    match input {
        ActionInput::Run {
            category,
            integrity,
        } => {
            let job = state.begin()?;
            let checks = scan(app, &job, category, integrity)?;
            json(job.finish(app, start, category, checks)?)
        }
        ActionInput::Config { format } => {
            let job = state.begin()?;
            let Some(path) = pick(passport_commands::owner(app), false)? else {
                return json(());
            };
            job.check()?;
            let (checks, targets) = config::inspect(format, &path);
            *lock(&state.targets)? = targets;
            json(job.finish(app, start, Category::Mcp, checks)?)
        }
        ActionInput::Log { tool } => {
            let job = state.begin()?;
            let Some(path) = pick(passport_commands::owner(app), false)? else {
                return json(());
            };
            job.check()?;
            let extension = path
                .extension()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let codex_jsonl =
                matches!(tool, LogTool::Codex) && extension.eq_ignore_ascii_case("jsonl");
            if !codex_jsonl
                && !{
                    ["log", "txt"]
                        .iter()
                        .any(|allowed| extension.eq_ignore_ascii_case(allowed))
                }
            {
                return Err("logFormat");
            }
            let mut file = config::guarded(&path).map_err(|_| "input")?;
            let checks = doctor::log_tail_format(&mut file, tool.name(), codex_jsonl, &job.1.flag)
                .map_err(|_| "input")?;
            json(job.finish(app, start, Category::Providers, checks)?)
        }
        ActionInput::Clear { consent } => {
            if !consent {
                return Err("consent");
            }
            let _job = state.begin()?;
            state.history()?.clear().map_err(|_| "history")?;
            *lock(&state.free_mcp)? = None;
            app.state::<Connect>().publish_doctor(None);
            json(())
        }
        ActionInput::History => json(state.history()?.list(now_ms()).map_err(|_| "history")?),
        ActionInput::Latest => json(state.history()?.latest(now_ms()).map_err(|_| "history")?),
        ActionInput::Export {
            format,
            content,
            copy,
            consent,
        } => {
            if !consent {
                return Err("consent");
            }
            if content.is_empty() || content.len() > 200_000 {
                return Err("reportSize");
            }
            if doctor::report_contains_secret(&content) {
                return Err("reportSecret");
            }
            let owner = passport_commands::owner(app);
            if copy {
                passport_commands::clipboard(owner, &content)?;
                return json(());
            }
            let Some(folder) = pick(owner, true)? else {
                return json(());
            };
            let name = match format {
                ExportFormat::Markdown => "AI-Doctor.md",
                ExportFormat::Json => "AI-Doctor.json",
            };
            Timeline::passport_export(&folder, name, &content)?;
            json(name)
        }
        ActionInput::Probe { .. } => Err("internal"),
    }
}

fn scan(app: &AppHandle, task: &Job, category: Category, integrity: bool) -> Result<Vec<Check>> {
    let matches = |section| category == Category::All || category == section;
    let mut checks = Vec::new();
    let sample = app.state::<Monitor>().latest();
    if matches(Category::Tools) || matches(Category::Providers) {
        checks.extend(app.state::<ProviderCache>().latest().map_or_else(
            || {
                vec![Check::new(
                    "providers",
                    category,
                    Rule::Evidence,
                    Status::Unknown,
                    "providers",
                )]
            },
            |snapshot| {
                snapshot
                    .doctor_checks(now_ms())
                    .into_iter()
                    .filter(|check| matches(check.category))
                    .collect()
            },
        ));
    }
    if matches(Category::Mcp) {
        let mut targets = Vec::new();
        for (index, (format, path)) in config::defaults().into_iter().enumerate() {
            task.check()?;
            let (rows, found) = config::inspect(format, &path);
            checks.extend(rows.into_iter().map(|mut row| {
                row.id = format!("{index}-{}", row.id);
                row
            }));
            for target in found {
                if !targets.contains(&target) {
                    targets.push(target);
                }
            }
        }
        *lock(&task.0.targets)? = targets;
    }
    if matches(Category::Application) {
        task.check()?;
        checks.extend(application(app, sample.as_deref(), task, integrity));
    }
    if matches(Category::Performance) {
        task.check()?;
        let start = Instant::now();
        let mut performance = doctor::performance::collect(sample.as_deref()).number(
            "activeExecutors",
            u64::from(app.state::<Scheduler>().summary().running),
        );
        performance.elapsed_ms = doctor::elapsed(start);
        checks.push(performance);
    }
    Ok(checks)
}

fn application(
    app: &AppHandle,
    sample: Option<&ai_control_center::telemetry::Sample>,
    task: &Job,
    integrity: bool,
) -> Vec<Check> {
    let mut checks = app.state::<Connect>().doctor_checks();
    let start = Instant::now();
    checks.extend(
        app.state::<Scheduler>()
            .doctor_checks()
            .unwrap_or_else(|_| {
                vec![Check::new(
                    "scheduler",
                    Category::Application,
                    Rule::Scheduler,
                    Status::Unknown,
                    "scheduler",
                )]
            })
            .into_iter()
            .map(|mut check| {
                check.elapsed_ms = doctor::elapsed(start);
                check
            }),
    );
    let mut telemetry = Check::new(
        "dashboard",
        Category::Application,
        Rule::Telemetry,
        Status::Unknown,
        "telemetry",
    );
    if let Some(sample) = sample {
        if let Metric::Available(at) = sample.measured_at_unix_ms {
            let age = now_ms().saturating_sub(at);
            let interval = app
                .state::<AppState>()
                .snapshot()
                .map_or(2, |value| value.settings.interval_seconds);
            telemetry.status = if age > (u64::from(interval) * 3_000).max(10_000) {
                Status::Warning
            } else {
                Status::Healthy
            };
            telemetry = telemetry.number("ageMs", age);
            telemetry.last_at = Some(at);
        }
        let gpu = match &sample.gpus {
            Metric::Available(gpus) if !gpus.is_empty() => Status::Healthy,
            _ => Status::Unknown,
        };
        checks.push(Check::new(
            "gpu",
            Category::Application,
            Rule::Gpu,
            gpu,
            "telemetry",
        ));
    }
    checks.push(telemetry);
    checks.push(Check::new(
        "webview",
        Category::Application,
        Rule::Webview,
        Status::Healthy,
        "native",
    ));
    let machine = app.state::<Machine>();
    let timeline = machine
        .timeline
        .try_lock()
        .ok()
        .and_then(|value| value.as_ref().map(Timeline::doctor_check));
    checks.push(timeline.unwrap_or_else(|| {
        Check::new(
            "timeline",
            Category::Application,
            Rule::Timeline,
            Status::Unknown,
            "timeline",
        )
    }));
    if task.check().is_ok() {
        checks.extend(sqlite(
            task.0.directory.as_deref(),
            integrity,
            task.1.flag.clone(),
        ));
    }
    checks
}

fn sqlite(directory: Option<&Path>, integrity: bool, cancelled: Arc<AtomicBool>) -> Vec<Check> {
    let start = Instant::now();
    let mut schema = Check::new(
        "sqlite",
        Category::Application,
        Rule::Sqlite,
        Status::Unknown,
        "sqlite",
    );
    let mut passport = Check::new(
        "passport",
        Category::Application,
        Rule::Passport,
        Status::Unknown,
        "sqlite",
    );
    let mut checkpoint = None;
    if let Some(directory) = directory {
        match Connection::open_with_flags(
            directory.join("settings.sqlite3"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        ) {
            Ok(mut connection) => {
                let _ = connection.busy_timeout(Duration::from_millis(350));
                let timed_out = Arc::new(AtomicBool::new(false));
                let deadline = timed_out.clone();
                let _ = connection.progress_handler(
                    1_000,
                    Some(move || {
                        if start.elapsed() >= Duration::from_secs(3) {
                            deadline.store(true, Ordering::Release);
                        }
                        deadline.load(Ordering::Acquire) || cancelled.load(Ordering::Acquire)
                    }),
                );
                if let Ok(version) =
                    connection.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
                {
                    schema.status = if version == crate::settings::SCHEMA_VERSION as u32 {
                        Status::Healthy
                    } else {
                        Status::Warning
                    };
                    schema = schema.number("schemaVersion", u64::from(version));
                }
                if integrity {
                    match connection
                        .query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0))
                    {
                        Ok(value) if value == "ok" => {
                            schema = schema.number("integrity", 1);
                        }
                        Ok(_) => {
                            schema.status = Status::Error;
                        }
                        Err(_) => {
                            schema.status = Status::Unknown;
                        }
                    }
                }
                if let Ok((count, pending)) = connection.query_row(
                    "SELECT (SELECT count(*) FROM passports WHERE archived=0),
                    (SELECT count(*) FROM passport_sources WHERE status IN ('new','changed','missing','unavailable'))",
                    [], |row| Ok((row.get::<_,i64>(0)?, row.get::<_,i64>(1)?)),
                ) {
                    passport.status = if pending > 0 { Status::Warning } else { Status::Healthy };
                    passport = passport.number("passports",count as u64).number("pending",pending as u64);
                }
                if let Ok(count) = connection.query_row(
                    "SELECT count(*) FROM notification_history WHERE kind='checkpointFailed'",
                    [],
                    |row| row.get::<_, u32>(0),
                ) {
                    if count > 0 {
                        checkpoint = Some(
                            Check::new(
                                "timeline-errors",
                                Category::Application,
                                Rule::Checkpoint,
                                Status::Warning,
                                "timeline",
                            )
                            .number("checkpointErrors", u64::from(count)),
                        );
                    }
                }
            }
            Err(_) => schema.status = Status::Error,
        }
    }
    schema.elapsed_ms = doctor::elapsed(start);
    passport.elapsed_ms = schema.elapsed_ms;
    let mut checks = vec![schema, passport];
    checks.extend(checkpoint);
    checks
}
