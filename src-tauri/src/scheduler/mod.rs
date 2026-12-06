mod executor;
mod store;
#[cfg(test)]
mod tests;

use crate::providers::{Limits, ProviderCache};
use serde::{Deserialize, Serialize};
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
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    id: i64,
    #[serde(flatten)]
    input: JobInput,
    status: String,
    updated_at: i64,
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
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Quota {
    Unknown,
    Available,
    Exhausted,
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
}

pub struct Workspace {
    pub path: PathBuf,
    pub checkpoint: Option<String>,
    pub lease: Box<dyn Send>,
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
}

impl Reporter {
    fn metadata(&self, checkpoint: Option<&str>, session: Option<&str>) -> Result<()> {
        db(&self.store, |db| db.metadata(self.run, checkpoint, session))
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
}

#[derive(Default)]
struct Control {
    active: std::collections::HashMap<i64, (i64, watch::Sender<bool>)>,
}

fn db<T>(store: &Mutex<Store>, work: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
    work(&mut *store.lock().map_err(|_| "storage")?)
}

impl Scheduler {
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
    ) -> Self {
        let adapter: Arc<dyn Adapter> = Arc::new(executor::Codex::discover());
        let (shutdown, shutdown_rx) = watch::channel(false);
        let store = directory
            .and_then(|path| Store::open(path).ok())
            .map(|db| Arc::new(Mutex::new(db)));
        let control = Arc::new(Mutex::new(Control::default()));
        let wake = Arc::new(tokio::sync::Notify::new());
        let worker = store.as_ref().map(|store| {
            let worker = Worker {
                store: store.clone(),
                control: control.clone(),
                wake: wake.clone(),
                cache: cache.clone(),
                adapter: adapter.clone(),
                prepare,
                publish: publish.clone(),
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
            db(store, |db| match action {
                Action::View => Ok(()),
                Action::Save { id, input, draft } => db.save(id, input, draft, now()),
                Action::Settings { settings } => db.settings(settings),
                Action::Run {
                    id,
                    confirm_unknown,
                } => {
                    if !available {
                        return Err("executor");
                    }
                    db.request(id, confirm_unknown, now())
                }
                Action::Cancel { id } => db.cancel(id, now()),
                Action::Remove { id } => db.remove(id),
                Action::Stop { .. } => unreachable!(),
            })?;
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
}

struct Worker {
    store: Arc<Mutex<Store>>,
    control: Arc<Mutex<Control>>,
    wake: Arc<tokio::sync::Notify>,
    cache: ProviderCache,
    adapter: Arc<dyn Adapter>,
    prepare: Arc<Prepare>,
    publish: Arc<Publish>,
}

impl Worker {
    async fn run(self, mut shutdown: watch::Receiver<bool>) {
        let mut active = JoinSet::new();
        let mut previous = None;
        while !*shutdown.borrow() {
            let (limits, quota) = observe(&self.cache);
            let available = self.adapter.available();
            if let Ok(mut control) = self.control.lock() {
                while available && !*shutdown.borrow() {
                    let Ok(Some(claim)) = db(&self.store, |db| {
                        let quota = db.guard_quota(limits.as_ref(), quota)?;
                        db.claim(now(), quota)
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
                    ));
                }
            }
            let summary = db(&self.store, |db| db.summary()).unwrap_or_default();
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
) -> (i64, i64) {
    let job = claim.job.id;
    let report = Reporter {
        store: store.clone(),
        run: claim.run,
    };
    let input = claim.job.input.clone();
    let workspace = tokio::task::spawn_blocking(move || prepare(&input, job)).await;
    let result = match workspace {
        Ok(Ok(workspace)) if !*stop.borrow() => {
            let (limits, quota) = observe(&cache);
            let quota =
                db(&store, |db| db.guard_quota(limits.as_ref(), quota)).unwrap_or(Quota::Exhausted);
            if quota == Quota::Exhausted || (quota == Quota::Unknown && !claim.confirm_unknown) {
                let _ = db(&store, |db| db.defer(&claim, quota, &workspace));
                return (job, claim.run);
            }
            if claim.job.input.checkpoint && workspace.checkpoint.is_none() {
                Outcome::error("failed", "checkpoint")
            } else if report
                .metadata(workspace.checkpoint.as_deref(), None)
                .is_err()
            {
                Outcome::error("failed", "storage")
            } else {
                let _lease = workspace.lease;
                adapter
                    .execute(&workspace.path, &claim.job.input, &report, stop)
                    .await
            }
        }
        _ if *stop.borrow() => Outcome::error("interrupted", "stopped"),
        Ok(Err(error)) => Outcome::error("failed", error),
        _ => Outcome::error("interrupted", "internal"),
    };
    let _ = db(&store, |db| db.finish(&claim, result, now()));
    (job, claim.run)
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
