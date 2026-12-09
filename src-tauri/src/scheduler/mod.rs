mod executor;
mod night;
mod store;
#[cfg(test)]
mod tests;

use crate::notices::{Kind, Sink};
use crate::providers::{Limits, ProviderCache};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use store::{Claim, Store};
use tokio::{sync::watch, task::JoinSet};

pub const EVENT: &str = "acc://scheduler/summary";
pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Unavailable,
    Manual,
    Automatic,
    Night,
    Paused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub status: Mode,
    pub queued: u32,
    pub running: u32,
    pub completed: u32,
    pub failed: u32,
}

#[derive(Serialize)]
pub struct NextTask {
    name: String,
    at: i64,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    enabled: bool,
    paused: bool,
    concurrency: u8,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobInput {
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub project: String,
    pub tool: String,
    pub priority: u8,
    pub scheduled_at: Option<i64>,
    pub queue_order: i32,
    pub dependency: Option<i64>,
    pub automatic: bool,
    pub checkpoint: bool,
    pub retries: u8,
    pub timeout_minutes: u8,
    #[serde(default)]
    pub access: Access,
    #[serde(default, skip_serializing)]
    pub consent_write: bool,
    #[serde(default, skip_serializing)]
    pub passport: Option<Box<crate::passport::Approval>>,
    #[serde(default, skip_serializing)]
    pub detach_passport: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Access {
    #[default]
    ReadOnly,
    WorkspaceWrite,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectChanges {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    pub files: Vec<(String, String)>,
    pub truncated: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunComparison {
    pub project: String,
    pub checkpoint: String,
    pub changes: Option<ProjectChanges>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    id: i64,
    #[serde(flatten)]
    input: JobInput,
    status: String,
    updated_at: i64,
    passport_attached: bool,
    passport_changed: bool,
    context_version: Option<ContextVersion>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ContextVersion {
    id: i64,
    created: i64,
    bytes: i64,
    tokens_approx: i64,
    preset: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    id: i64,
    job: i64,
    status: String,
    started_at: i64,
    ended_at: Option<i64>,
    checkpoint: Option<String>,
    session: Option<String>,
    result: Option<String>,
    error: Option<String>,
    turn: Option<String>,
    events: u32,
    model: Option<String>,
    total_tokens: Option<i64>,
    tokens: Option<TokenDetails>,
    comparison: Option<RunComparison>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenDetails {
    total_tokens: i64,
    input_tokens: Option<i64>,
    cached_input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    reasoning_output_tokens: Option<i64>,
}

impl TokenDetails {
    fn observed(value: &serde_json::Value) -> Option<Self> {
        let count = |key| {
            value
                .get(key)
                .and_then(serde_json::Value::as_i64)
                .filter(|n| (0..=1_000_000_000).contains(n))
        };
        Some(Self {
            total_tokens: count("totalTokens")?,
            input_tokens: count("inputTokens"),
            cached_input_tokens: count("cachedInputTokens"),
            output_tokens: count("outputTokens"),
            reasoning_output_tokens: count("reasoningOutputTokens"),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    sampled_at: i64,
    settings: Settings,
    jobs: Vec<Job>,
    runs: Vec<Run>,
    quota: Option<Limits>,
    quota_state: Quota,
    executor_available: bool,
    night: night::Night,
    night_jobs: Vec<i64>,
    night_report: Option<night::Report>,
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Quota {
    Unknown,
    Available,
    Exhausted,
}

struct DoctorQueue {
    running: u32,
    waiting: u32,
    approval: u32,
    interrupted: u32,
    changed: u32,
    checkpoint_run: Option<i64>,
    paused: bool,
}

impl Scheduler {
    pub fn doctor_checks(&self) -> Result<Vec<crate::doctor::Check>> {
        use crate::doctor::{Category::Application, Check, Rule, Status};
        let queue_state = db(self.store.as_ref().ok_or("storage")?, |store| {
            store.doctor_queue()
        })?;
        let (limits, quota) = observe(&self.cache);
        let available = self.adapter.available();
        let mut queue = Check::new(
            "scheduler",
            Application,
            Rule::Scheduler,
            if available {
                Status::Healthy
            } else {
                Status::Warning
            },
            "scheduler",
        )
        .number("running", u64::from(queue_state.running))
        .number("waitingForQuota", u64::from(queue_state.waiting))
        .number("paused", u64::from(queue_state.paused))
        .number("executor", u64::from(available));
        if queue_state.paused {
            queue.status = Status::NotChecked;
        }
        let (rule, status) = match quota {
            Quota::Unknown => (Rule::QuotaUnknown, Status::Unknown),
            Quota::Exhausted => (Rule::QuotaExhausted, Status::Warning),
            Quota::Available => (Rule::QuotaAvailable, Status::Healthy),
        };
        let mut quota_result =
            Check::new("scheduler-quota", Application, rule, status, "scheduler");
        if let Some(limits) = limits {
            limits.add_doctor_evidence(&mut quota_result);
        }
        let mut result = vec![queue, quota_result];
        for (id, rule, number) in [
            (
                "scheduler-context",
                Rule::ContextChanged,
                queue_state.changed,
            ),
            ("scheduler-approval", Rule::Approval, queue_state.approval),
            (
                "scheduler-interrupted",
                Rule::Interrupted,
                queue_state.interrupted,
            ),
        ] {
            if number > 0 {
                result.push(
                    Check::new(id, Application, rule, Status::Warning, "scheduler")
                        .number("affected", u64::from(number)),
                );
            }
        }
        if let Some(run) = queue_state.checkpoint_run {
            let mut item = Check::new(
                "scheduler-checkpoint",
                Application,
                Rule::Checkpoint,
                Status::Warning,
                "scheduler",
            );
            item.run = Some(run);
            result.push(item);
        }
        Ok(result)
    }
}

fn observe(cache: &ProviderCache) -> (Option<Limits>, Quota) {
    let quota = cache.latest().and_then(|sample| sample.scheduler_limits());
    let decision = quota
        .as_ref()
        .map_or(Quota::Unknown, |limit| limit.scheduler_state(now() as u64));
    (quota, decision)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Action {
    View,
    Save {
        id: Option<i64>,
        input: JobInput,
        draft: bool,
    },
    Settings {
        settings: Settings,
    },
    Run {
        id: i64,
        confirm_unknown: bool,
        #[serde(default)]
        confirm_write: bool,
    },
    Cancel {
        id: i64,
    },
    Remove {
        id: i64,
    },
    Stop {
        id: i64,
    },
    Night {
        settings: night::Night,
        jobs: Vec<i64>,
    },
}

pub struct Workspace {
    pub path: PathBuf,
    pub checkpoint: Option<String>,
    pub lease: Box<dyn Send>,
    pub compare: Option<Box<dyn FnOnce() -> RunComparison + Send>>,
}

#[derive(Debug)]
struct Outcome {
    status: &'static str,
    error: Option<&'static str>,
    result: Option<String>,
}

impl Outcome {
    fn error(status: &'static str, error: &'static str) -> Self {
        Self {
            status,
            error: Some(error),
            result: None,
        }
    }
}

type Prepare = dyn Fn(&JobInput, i64) -> Result<Workspace> + Send + Sync;
type Publish = dyn Fn(Summary) + Send + Sync;
type Execution<'a> = Pin<Box<dyn Future<Output = Outcome> + Send + 'a>>;

struct Reporter {
    store: Arc<Mutex<Store>>,
    run: i64,
    allow_unknown_quota: bool,
}

impl Reporter {
    fn passport_dispatch(&self, input: &JobInput) -> Result<Option<String>> {
        db(&self.store, |db| {
            db.passport_dispatch(self.run, Some(input))
        })
    }
    fn tokens(&self, tokens: &TokenDetails) -> Result<()> {
        db(&self.store, |db| db.tokens(self.run, tokens))
    }
    fn passport_context(&self) -> Result<Option<String>> {
        db(&self.store, |db| db.passport_context(self.run))
    }

    fn usage(&self, model: Option<&str>, tokens: Option<i64>) -> Result<()> {
        db(&self.store, |db| db.usage(self.run, model, tokens))
    }

    fn metadata(&self, checkpoint: Option<&str>, session: Option<&str>) -> Result<()> {
        db(&self.store, |db| db.metadata(self.run, checkpoint, session))
    }

    fn evidence(&self, turn: &str, events: u32) -> Result<()> {
        db(&self.store, |db| db.evidence(self.run, turn, events))
    }
}

trait Adapter: Send + Sync {
    fn available(&self) -> bool;
    fn execute<'a>(
        &'a self,
        path: &'a Path,
        input: &'a JobInput,
        report: &'a Reporter,
        stop: watch::Receiver<bool>,
    ) -> Execution<'a>;
}

pub struct Scheduler {
    store: Option<Arc<Mutex<Store>>>,
    adapter: Arc<dyn Adapter>,
    cache: ProviderCache,
    control: Arc<Mutex<Control>>,
    shutdown: watch::Sender<bool>,
    wake: Arc<tokio::sync::Notify>,
    worker: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    notifications: Arc<Sink>,
    automation: Arc<AtomicBool>,
}

#[derive(Default)]
struct Control {
    active: std::collections::HashMap<i64, (i64, watch::Sender<bool>)>,
    exiting: bool,
}

fn db<T>(store: &Mutex<Store>, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
    work(&mut *store.lock().map_err(|_| "storage")?)
}

impl Scheduler {
    pub fn next_task(&self) -> Result<Option<NextTask>> {
        db(self.store.as_ref().ok_or("storage")?, |store| {
            store.next_task()
        })
    }
    pub fn summary(&self) -> Summary {
        self.store
            .as_ref()
            .and_then(|store| db(store, |db| db.summary()).ok())
            .unwrap_or_default()
    }

    pub fn start(
        directory: Option<&Path>,
        cache: ProviderCache,
        prepare: Arc<Prepare>,
        publish: Arc<Publish>,
        notifications: Arc<Sink>,
        restore_automation: bool,
    ) -> Self {
        let adapter: Arc<dyn Adapter> = Arc::new(executor::Codex::discover());
        let (shutdown, shutdown_rx) = watch::channel(false);
        let store = directory
            .and_then(|path| Store::open(path).ok())
            .map(|db| Arc::new(Mutex::new(db)));
        let control = Arc::new(Mutex::new(Control::default()));
        let wake = Arc::new(tokio::sync::Notify::new());
        let automation = Arc::new(AtomicBool::new(restore_automation));
        let worker = store.as_ref().map(|store| {
            let worker = Worker {
                store: store.clone(),
                control: control.clone(),
                wake: wake.clone(),
                cache: cache.clone(),
                adapter: adapter.clone(),
                prepare,
                publish: publish.clone(),
                notifications: notifications.clone(),
                automation: automation.clone(),
            };
            tauri::async_runtime::spawn(worker.run(shutdown_rx))
        });
        if worker.is_none() {
            publish(Summary::default());
        }
        Self {
            store,
            adapter,
            cache,
            control,
            shutdown,
            wake,
            worker: Mutex::new(worker),
            notifications,
            automation,
        }
    }

    pub fn command(&self, action: Action) -> Result<View> {
        let store = self.store.as_ref().ok_or("storage")?;
        let available = self.adapter.available();
        let (limits, quota) = observe(&self.cache);
        if let Action::Stop { id } = action {
            let control = self.control.lock().map_err(|_| "storage")?;
            control.active.get(&id).ok_or("state")?.1.send_replace(true);
        } else {
            let cancelled = if let Action::Cancel { id } = &action {
                Some(*id)
            } else {
                None
            };
            let authorize = matches!(
                &action,
                Action::Settings {
                    settings: Settings { enabled: true, .. }
                } | Action::Night {
                    settings: night::Night { enabled: true, .. },
                    ..
                }
            );
            db(store, |db| match action {
                Action::View => Ok(()),
                Action::Save { id, input, draft } => db.save(id, input, draft, now()),
                Action::Settings { settings } => db.settings(settings),
                Action::Run {
                    id,
                    confirm_unknown,
                    confirm_write,
                } => {
                    if !available {
                        return Err("executor");
                    }
                    db.request_authorized(id, confirm_unknown, confirm_write, now())
                }
                Action::Cancel { id } => db.cancel(id, now()),
                Action::Night { mut settings, jobs } => {
                    settings.jobs = jobs;
                    db.save_night(settings)
                }
                Action::Remove { id } => db.remove(id),
                Action::Stop { .. } => unreachable!(),
            })?;
            if authorize {
                self.automation.store(true, Ordering::Release);
            }
            if let Some(id) = cancelled {
                (self.notifications)(Kind::Cancelled, format!("job:{id}"), Some(id));
            }
        }
        self.wake.notify_one();
        db(store, |db| {
            let quota = db.guard_quota(limits.as_ref(), quota)?;
            db.view(limits, quota, available)
        })
    }

    pub async fn stop(&self) {
        self.shutdown.send_replace(true);
        let worker = self.worker.lock().ok().and_then(|mut slot| slot.take());
        if let Some(worker) = worker {
            let _ = worker.await;
        }
    }

    pub fn toggle_pause(&self) -> Result<()> {
        db(self.store.as_ref().ok_or("storage")?, |store| {
            store.toggle_pause()
        })?;
        self.wake.notify_one();
        Ok(())
    }

    pub fn suspend_for_exit(&self) -> bool {
        self.control.lock().map_or_else(
            |_| self.summary().running > 0,
            |mut control| {
                control.exiting = true;
                !control.active.is_empty()
            },
        )
    }

    pub fn abort_exit(&self) {
        if let Ok(mut control) = self.control.lock() {
            control.exiting = false;
        }
        self.wake.notify_one();
    }
}

struct Worker {
    store: Arc<Mutex<Store>>,
    control: Arc<Mutex<Control>>,
    wake: Arc<tokio::sync::Notify>,
    cache: ProviderCache,
    adapter: Arc<dyn Adapter>,
    prepare: Arc<Prepare>,
    publish: Arc<Publish>,
    notifications: Arc<Sink>,
    automation: Arc<AtomicBool>,
}

impl Worker {
    async fn run(self, mut shutdown: watch::Receiver<bool>) {
        let mut active = JoinSet::new();
        let mut previous = None;
        let mut previous_quota = Quota::Unknown;
        let mut previous_attention = (0, 0);
        let mut announced_reset = None;
        while !*shutdown.borrow() {
            let (limits, quota) = observe(&self.cache);
            let available = self.adapter.available();
            if quota != previous_quota {
                let kind = match quota {
                    Quota::Available => Some(Kind::QuotaAvailable),
                    Quota::Exhausted => Some(Kind::QuotaBlocked),
                    Quota::Unknown => None,
                };
                if let Some(kind) = kind {
                    (self.notifications)(kind, format!("quota:{}", now() / 300_000), None);
                }
                previous_quota = quota;
            }
            if let Some(reset) = limits
                .as_ref()
                .and_then(|limit| limit.scheduler_reset(now() as u64))
            {
                if announced_reset != Some(reset) {
                    announced_reset = Some(reset);
                    (self.notifications)(Kind::QuotaResetSoon, reset.to_string(), None);
                }
            }
            if let Ok(mut control) = self.control.lock() {
                while available && !control.exiting && !*shutdown.borrow() {
                    let Ok(Some(claim)) = db(&self.store, |db| {
                        let quota = db.guard_quota(limits.as_ref(), quota)?;
                        db.claim_managed(now(), quota, self.automation.load(Ordering::Acquire))
                    }) else {
                        break;
                    };
                    let (stop, receiver) = watch::channel(false);
                    control.active.insert(claim.job.id, (claim.run, stop));
                    active.spawn(run_claim(
                        self.store.clone(),
                        self.cache.clone(),
                        self.adapter.clone(),
                        self.prepare.clone(),
                        claim,
                        receiver,
                        Some(self.notifications.clone()),
                    ));
                }
            }
            let summary = db(&self.store, |db| db.summary()).unwrap_or_default();
            if let Ok(attention) = db(&self.store, |db| db.pending_attention()) {
                if attention.0 > previous_attention.0 {
                    (self.notifications)(
                        Kind::QuotaBlocked,
                        format!("quota:{}", now() / 300_000),
                        None,
                    );
                }
                if attention.1 > previous_attention.1 {
                    (self.notifications)(
                        Kind::Confirmation,
                        format!("queue:{}", now() / 300_000),
                        None,
                    );
                }
                previous_attention = attention;
            }
            if previous != Some(summary) {
                (self.publish)(summary);
                previous = Some(summary);
            }
            tokio::select! {
                _ = shutdown.changed() => {},
                _ = self.wake.notified() => {},
                _ = tokio::time::sleep(Duration::from_secs(2)) => {},
                Some(result) = active.join_next(), if !active.is_empty() => {
                    if let (Ok((id, run)), Ok(mut control)) = (result, self.control.lock()) {
                        if control.active.get(&id).is_some_and(|(active, _)| *active == run) {
                            control.active.remove(&id);
                        }
                    }
                }
            }
        }
        if let Ok(control) = self.control.lock() {
            for (_, stop) in control.active.values() {
                stop.send_replace(true);
            }
        }
        while active.join_next().await.is_some() {}
    }
}

async fn run_claim(
    store: Arc<Mutex<Store>>,
    cache: ProviderCache,
    adapter: Arc<dyn Adapter>,
    prepare: Arc<Prepare>,
    claim: Claim,
    stop: watch::Receiver<bool>,
    notifications: Option<Arc<Sink>>,
) -> (i64, i64) {
    let job = claim.job.id;
    let event = |kind| {
        if let Some(notify) = &notifications {
            notify(kind, format!("run:{}", claim.run), Some(job));
        }
    };
    event(Kind::Started);
    let report = Reporter {
        store: store.clone(),
        run: claim.run,
        allow_unknown_quota: claim.confirm_unknown && claim.job.input.access == Access::ReadOnly,
    };
    if let Err(error) = report.passport_context() {
        if db(&store, |db| {
            db.finish(&claim, Outcome::error("requiresConfirmation", error), now())
        })
        .is_ok()
        {
            event(Kind::Confirmation);
        }
        return (job, claim.run);
    }
    let input = claim.job.input.clone();
    let workspace = tokio::task::spawn_blocking(move || prepare(&input, job)).await;
    let mut comparison = None;
    let execute = async {
        match workspace {
            Ok(Ok(workspace)) if !*stop.borrow() => {
                let (limits, quota) = observe(&cache);
                let quota = db(&store, |db| db.guard_quota(limits.as_ref(), quota))
                    .unwrap_or(Quota::Exhausted);
                let _ = report.metadata(workspace.checkpoint.as_deref(), None);
                if quota == Quota::Exhausted || (quota == Quota::Unknown && !claim.confirm_unknown)
                {
                    let status = if quota == Quota::Exhausted || claim.deadline.is_some() {
                        "waitingForQuota"
                    } else {
                        "requiresConfirmation"
                    };
                    return Outcome::error(status, "quota_changed");
                }
                if (claim.job.input.checkpoint || claim.job.input.access == Access::WorkspaceWrite)
                    && workspace.checkpoint.is_none()
                {
                    Outcome::error("failed", "checkpoint")
                } else if report
                    .metadata(workspace.checkpoint.as_deref(), None)
                    .is_err()
                {
                    Outcome::error("failed", "storage")
                } else {
                    let _lease = workspace.lease;
                    if workspace.checkpoint.is_some() {
                        event(Kind::Checkpoint);
                    }
                    let result = adapter
                        .execute(&workspace.path, &claim.job.input, &report, stop)
                        .await;
                    if result.status == "completed"
                        && claim.job.input.access == Access::WorkspaceWrite
                    {
                        comparison = workspace.compare;
                    }
                    result
                }
            }
            _ if *stop.borrow() => Outcome::error("interrupted", "stopped"),
            Ok(Err(error)) => Outcome::error("failed", error),
            _ => Outcome::error("interrupted", "internal"),
        }
    };
    let result = if let Some(deadline) = claim.deadline {
        tokio::time::timeout(
            Duration::from_millis(deadline.saturating_sub(now()).max(0) as u64),
            execute,
        )
        .await
        .unwrap_or_else(|_| Outcome::error("interrupted", "night_deadline"))
    } else {
        execute.await
    };
    if let Some(compare) = comparison {
        if let Ok(comparison) = tokio::task::spawn_blocking(compare).await {
            let _ = db(&store, |db| db.comparison(claim.run, &comparison));
        }
    }
    let kind = match (result.status, result.error) {
        ("completed", _) => Kind::Completed,
        (_, Some("timeout" | "night_deadline")) => Kind::TimedOut,
        (_, Some("checkpoint")) => Kind::CheckpointFailed,
        ("requiresConfirmation", _) => Kind::Confirmation,
        ("waitingForQuota", _) | (_, Some("quota_rejected")) => Kind::QuotaBlocked,
        _ => Kind::Failed,
    };
    if db(&store, |db| db.finish(&claim, result, now())).is_ok() {
        event(kind);
    }
    (job, claim.run)
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
