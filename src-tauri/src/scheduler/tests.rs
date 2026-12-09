use super::*;
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};

fn memory() -> Store {
    Store::init(Connection::open_in_memory().unwrap(), None).unwrap()
}

#[test]
fn passport_attachment_is_scoped_and_rechecked_during_claim_and_dispatch() {
    use crate::passport::{self, Action, Approval, Spec};
    let mut store = memory();
    let save_card = |store: &mut Store, project, name| {
        passport::execute(
            &mut store.conn,
            project,
            serde_json::from_value::<Action>(serde_json::json!({
                "op":"save","card":{"name":name}
            }))
            .unwrap(),
        )
        .unwrap();
    };
    save_card(&mut store, "project", "First");
    save_card(&mut store, "other", "Other");
    let spec = Spec {
        format: "codex".into(),
        ..Spec::default()
    };
    let preview = passport::build(&store.conn, "project", &spec).unwrap();
    let mut job = input("approved");
    job.passport = Some(Box::new(Approval {
        spec: spec.clone(),
        hash: preview.hash,
        confirm: true,
    }));
    job.project = "other".into();
    assert_eq!(
        store.save(None, job.clone(), false, 1000),
        Err("passport_changed")
    );
    job.project = "project".into();
    let id = enqueue(&mut store, job.clone());
    assert_eq!(
        store.save(Some(id), input("implicit detach"), false, 1000),
        Err("passport_confirm")
    );
    store.request(id, false, 1000).unwrap();
    let claim = store
        .claim_managed(1001, Quota::Available, true)
        .unwrap()
        .unwrap();
    assert_eq!(
        store.passport_context(claim.run).unwrap().as_deref(),
        Some(preview.content.as_str())
    );
    let version = store.view(None, Quota::Available, true).unwrap().jobs[0]
        .context_version
        .as_ref()
        .unwrap()
        .id;
    assert_eq!(
        passport::history::remove(&store.conn, "project", version),
        Err("passport_version_unavailable")
    );
    let mut different = job.clone();
    different.prompt = "Different prompt".into();
    assert_eq!(
        store.passport_dispatch(claim.run, Some(&different)),
        Err("passport_changed")
    );
    save_card(&mut store, "project", "Changed during preparation");
    assert_eq!(store.passport_context(claim.run), Err("passport_changed"));
    store
        .finish(
            &claim,
            Outcome::error("requiresConfirmation", "passport_changed"),
            1002,
        )
        .unwrap();
    assert_eq!(store.request(id, false, 1003), Err("passport_changed"));
    assert!(store
        .claim_managed(1003, Quota::Available, true)
        .unwrap()
        .is_none());
    let view = store.view(None, Quota::Available, true).unwrap();
    assert!(view.jobs[0].passport_attached && view.jobs[0].passport_changed);
    assert_eq!(view.jobs[0].status, "requiresConfirmation");
    let diagnostic = store.doctor_queue().unwrap();
    assert_eq!(diagnostic.changed, 1);
    assert_eq!(diagnostic.approval, 0);
    let updated = passport::build(&store.conn, "project", &spec).unwrap();
    job.passport = Some(Box::new(Approval {
        spec,
        hash: updated.hash,
        confirm: true,
    }));
    store.save(Some(id), job, false, 1004).unwrap();
    store.request(id, false, 1004).unwrap();
    let claim = store
        .claim_managed(1005, Quota::Available, true)
        .unwrap()
        .unwrap();
    assert_eq!(
        store.passport_context(claim.run).unwrap().as_deref(),
        Some(updated.content.as_str())
    );
}

#[test]
fn scheduler_keeps_latest_cumulative_token_breakdown_without_adding_subsets() {
    let mut store = memory();
    let id = enqueue(&mut store, input("usage"));
    store.request(id, false, 1000).unwrap();
    let claim = store
        .claim_managed(1001, Quota::Available, true)
        .unwrap()
        .unwrap();
    for value in [
        serde_json::json!({"totalTokens": 70,"inputTokens":50,"cachedInputTokens":30,"outputTokens":20}),
        serde_json::json!({"totalTokens": 70,"reasoningOutputTokens":10}),
        serde_json::json!({"totalTokens": 50,"inputTokens":40}),
    ] {
        store
            .tokens(claim.run, &TokenDetails::observed(&value).unwrap())
            .unwrap();
    }
    let view = store.view(None, Quota::Available, true).unwrap();
    assert_eq!(view.runs[0].total_tokens, Some(70));
    let tokens = view.runs[0].tokens.as_ref().unwrap();
    assert_eq!(tokens.input_tokens, Some(50));
    assert_eq!(tokens.cached_input_tokens, Some(30));
    assert_eq!(tokens.output_tokens, Some(20));
    assert_eq!(tokens.reasoning_output_tokens, Some(10));
}

fn input(name: &str) -> JobInput {
    JobInput {
        name: name.into(),
        description: "local test".into(),
        prompt: "testing".into(),
        project: "project".into(),
        tool: "codex".into(),
        priority: 1,
        scheduled_at: None,
        queue_order: 0,
        dependency: None,
        automatic: false,
        checkpoint: true,
        retries: 0,
        timeout_minutes: 1,
        access: Access::ReadOnly,
        consent_write: false,
        passport: None,
        detach_passport: false,
    }
}

fn enqueue(store: &mut Store, input: JobInput) -> i64 {
    let name = input.name.clone();
    store.save(None, input, false, 1_000).unwrap();
    store
        .view(None, Quota::Unknown, true)
        .unwrap()
        .jobs
        .into_iter()
        .find(|job| job.input.name == name)
        .unwrap()
        .id
}

fn get(store: &Store, id: i64) -> Job {
    store
        .view(None, Quota::Unknown, true)
        .unwrap()
        .jobs
        .into_iter()
        .find(|job| job.id == id)
        .unwrap()
}

fn enable(store: &mut Store, concurrency: u8) {
    store
        .settings(Settings {
            enabled: true,
            paused: false,
            concurrency,
        })
        .unwrap();
}

fn complete() -> Outcome {
    Outcome {
        status: "completed",
        result: Some("test result".into()),
        error: None,
    }
}

#[test]
fn workspace_write_needs_explicit_consent_checkpoint_and_no_retries() {
    let mut store = memory();
    let mut task = input("write");
    task.access = Access::WorkspaceWrite;
    assert_eq!(
        store.save(None, task.clone(), false, 1_000),
        Err("write_consent")
    );
    task.consent_write = true;
    task.retries = 1;
    assert_eq!(
        store.save(None, task.clone(), false, 1_000),
        Err("write_consent")
    );
    task.retries = 0;
    task.checkpoint = false;
    assert_eq!(
        store.save(None, task.clone(), false, 1_000),
        Err("write_consent")
    );
    task.checkpoint = true;
    let id = enqueue(&mut store, task);
    assert_eq!(store.request(id, false, 1_001), Err("write_consent"));
    store.request_authorized(id, false, true, 1_001).unwrap();
    assert!(matches!(
        store
            .claim(1_002, Quota::Available)
            .unwrap()
            .unwrap()
            .job
            .input
            .access,
        Access::WorkspaceWrite
    ));
}

#[test]
fn history_preserves_observed_model_turn_and_workspace_comparison() {
    let mut store = memory();
    let job = enqueue(&mut store, input("observed"));
    store.request(job, true, 1_002).unwrap();
    let claim = store.claim(1_002, Quota::Unknown).unwrap().unwrap();
    store.evidence(claim.run, "turn-1", 3).unwrap();
    store.evidence(claim.run, "turn-1", 1).unwrap();
    store
        .usage(claim.run, Some("test-model"), Some(12))
        .unwrap();
    store
        .comparison(
            claim.run,
            &RunComparison {
                project: "test-project".into(),
                checkpoint: "test-checkpoint".into(),
                changes: Some(ProjectChanges {
                    added: 1,
                    changed: 0,
                    removed: 0,
                    files: vec![("added".into(), "new.txt".into())],
                    truncated: false,
                }),
            },
        )
        .unwrap();
    store.finish(&claim, complete(), 1_003).unwrap();
    let run = store
        .view(None, Quota::Unknown, true)
        .unwrap()
        .runs
        .remove(0);
    assert_eq!(run.events, 3);
    assert_eq!(run.turn.as_deref(), Some("turn-1"));
    assert_eq!(run.model.as_deref(), Some("test-model"));
    assert_eq!(run.total_tokens, Some(12));
    assert_eq!(
        run.comparison.unwrap().changes.unwrap().files[0].1,
        "new.txt"
    );
}

#[test]
fn night_waits_for_confirmed_quota_and_preserves_attempt_cap_after_history_deletion() {
    let mut store = memory();
    let minute = crate::notices::local_minute();
    let mut task = input("night task");
    task.automatic = true;
    let first = enqueue(&mut store, task.clone());
    task.name = "second night task".into();
    let second = enqueue(&mut store, task);
    store
        .save_night(night::Night {
            enabled: true,
            from: (minute + 1430) % 1440,
            until: (minute + 60) % 1440,
            max_jobs: 1,
            jobs: vec![first, second],
            ..Default::default()
        })
        .unwrap();
    assert!(store
        .claim_managed(2000, Quota::Available, false)
        .unwrap()
        .is_none());
    assert!(store
        .claim_managed(2000, Quota::Unknown, true)
        .unwrap()
        .is_none());
    assert_eq!(get(&store, first).status, "waitingForQuota");
    let run = store
        .claim_managed(2010, Quota::Available, true)
        .unwrap()
        .unwrap();
    assert_eq!(run.job.id, first);
    assert!(run.deadline.is_some());
    store
        .metadata(run.run, Some("checkpoint"), Some("session"))
        .unwrap();
    store.usage(run.run, Some("gpt-test"), Some(25)).unwrap();
    store.usage(run.run, None, Some(15)).unwrap();
    store.finish(&run, complete(), 2020).unwrap();
    let report = store
        .view(None, Quota::Available, true)
        .unwrap()
        .night_report
        .unwrap();
    assert_eq!(
        (
            report.planned,
            report.completed,
            report.duration_ms,
            report.checkpoint_count
        ),
        (2, 1, 10, 1)
    );
    assert_eq!(report.models, ["gpt-test"]);
    assert_eq!(report.token_total, Some(25));
    store.remove(first).unwrap();
    assert!(store
        .claim_managed(200_000, Quota::Available, true)
        .unwrap()
        .is_none());
    assert_eq!(
        store
            .view(None, Quota::Available, true)
            .unwrap()
            .night_report
            .unwrap()
            .stop
            .as_deref(),
        Some("job_limit")
    );
}

#[test]
fn editing_approved_task_requires_new_night_permission() {
    let mut store = memory();
    let mut task = input("editable night");
    task.automatic = true;
    let id = enqueue(&mut store, task.clone());
    store
        .save_night(night::Night {
            jobs: vec![id],
            ..Default::default()
        })
        .unwrap();
    task.prompt = "changed prompt".into();
    store.save(Some(id), task, false, 1500).unwrap();
    assert!(store
        .view(None, Quota::Unknown, true)
        .unwrap()
        .night_jobs
        .is_empty());
}

#[test]
fn saves_and_edits_draft_without_enabling_automation() {
    let mut store = memory();
    store.save(None, input("draft"), true, 1_000).unwrap();
    let job = get(&store, 1);
    assert_eq!(job.status, "draft");
    assert_eq!(job.input.prompt, "testing");
    assert_eq!(store.summary().unwrap().status, Mode::Manual);
    store.save(Some(1), input("edited"), false, 1_001).unwrap();
    assert_eq!(get(&store, 1).input.name, "edited");
    assert!(store.claim(1_002, Quota::Available).unwrap().is_none());
}

#[test]
fn priority_then_queue_order_with_schedule_and_parallelism() {
    let mut store = memory();
    enable(&mut store, 2);
    let mut low = input("low");
    low.automatic = true;
    let low = enqueue(&mut store, low);
    let mut delayed = input("delayed");
    delayed.project = "another".into();
    delayed.scheduled_at = Some(2_000);
    delayed.priority = 2;
    delayed.automatic = true;
    let delayed = enqueue(&mut store, delayed);
    let mut first = input("first");
    first.automatic = true;
    first.queue_order = -2;
    let first = enqueue(&mut store, first);
    let claim = store.claim(1_000, Quota::Available).unwrap().unwrap();
    assert_eq!(claim.job.id, first);
    assert!(store.claim(1_999, Quota::Available).unwrap().is_none());
    assert_eq!(
        store
            .claim(2_000, Quota::Available)
            .unwrap()
            .unwrap()
            .job
            .id,
        delayed
    );
    assert!(store.claim(2_000, Quota::Available).unwrap().is_none());
    store.finish(&claim, complete(), 2_100).unwrap();
    assert_eq!(
        store
            .claim(2_100, Quota::Available)
            .unwrap()
            .unwrap()
            .job
            .id,
        low
    );
}

#[test]
fn dependency_waits_for_success_and_cycles_are_rejected_without_writing() {
    let mut store = memory();
    let parent = enqueue(&mut store, input("parent"));
    let mut child = input("child");
    child.dependency = Some(parent);
    let child = enqueue(&mut store, child);
    let mut updated = input("parent");
    updated.dependency = Some(child);
    assert_eq!(
        store.save(Some(parent), updated, false, 1_001),
        Err("dependency")
    );
    assert_eq!(get(&store, parent).input.dependency, None);
    store.request(child, false, 1_002).unwrap();
    assert!(store.claim(1_003, Quota::Available).unwrap().is_none());
    store.request(parent, false, 1_003).unwrap();
    let claim = store.claim(1_003, Quota::Available).unwrap().unwrap();
    assert_eq!(claim.job.id, parent);
    store.finish(&claim, complete(), 1_004).unwrap();
    assert_eq!(
        store
            .claim(1_005, Quota::Available)
            .unwrap()
            .unwrap()
            .job
            .id,
        child
    );
    assert_eq!(store.remove(parent), Err("state"));
}

#[test]
fn restart_preserves_preferences_and_recovers_running_jobs_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite3");
    let preferences = Connection::open(path).unwrap();
    preferences.execute_batch("CREATE TABLE settings (locale TEXT); INSERT INTO settings VALUES ('ru'); PRAGMA user_version=2;").unwrap();
    let id;
    {
        let mut store = Store::open(dir.path()).unwrap();
        assert!(Store::open(dir.path()).is_err());
        enable(&mut store, 1);
        let mut running = input("running");
        running.automatic = true;
        id = enqueue(&mut store, running);
        assert!(store.claim(1_001, Quota::Available).unwrap().is_some());
        let mut manual = input("manual");
        manual.project = "other".into();
        let manual = enqueue(&mut store, manual);
        store.request(manual, true, 1_001).unwrap();
    }
    let mut store = Store::open(dir.path()).unwrap();
    assert_eq!(get(&store, id).status, "interrupted");
    let view = store.view(None, Quota::Unknown, true).unwrap();
    assert_eq!(view.runs[0].status, "interrupted");
    assert!(store.claim(2_000, Quota::Available).unwrap().is_none());
    assert_eq!(
        preferences
            .query_row("SELECT locale FROM settings", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "ru"
    );
    assert_eq!(
        preferences
            .pragma_query_value(None, "user_version", |row| row.get::<_, u8>(0))
            .unwrap(),
        2
    );
}

#[test]
fn duplicate_manual_requests_do_not_claim_twice() {
    let mut store = memory();
    let id = enqueue(&mut store, input("single"));
    store.request(id, false, 1_000).unwrap();
    store.request(id, false, 1_000).unwrap();
    let claim = store.claim(1_000, Quota::Available).unwrap().unwrap();
    assert_eq!(store.request(id, false, 1_001), Err("state"));
    assert!(store.claim(1_001, Quota::Available).unwrap().is_none());
    store.finish(&claim, complete(), 1_003).unwrap();
    assert_eq!(store.finish(&claim, complete(), 1_004), Err("state"));
    assert_eq!(
        store.view(None, Quota::Unknown, true).unwrap().runs.len(),
        1
    );
}

#[test]
fn exhausted_quota_blocks_even_explicit_confirmation() {
    let mut store = memory();
    let id = enqueue(&mut store, input("quota"));
    store.request(id, true, 1_001).unwrap();
    assert!(store.claim(1_001, Quota::Exhausted).unwrap().is_none());
    assert_eq!(get(&store, id).status, "waitingForQuota");
    assert!(store.claim(1_002, Quota::Exhausted).unwrap().is_none());
    assert!(store.claim(1_003, Quota::Unknown).unwrap().is_none());
    assert_eq!(get(&store, id).status, "requiresConfirmation");
}

#[test]
fn stale_quota_and_elapsed_reset_require_one_time_confirmation() {
    let now = 400_000;
    let quota: Limits =
        serde_json::from_value(serde_json::json!({"primary":{"used_percent":10.0}})).unwrap();
    assert!(quota.scheduler_state(now as u64) == Quota::Unknown);
    let mut store = memory();
    enable(&mut store, 1);
    let mut job = input("stale");
    job.automatic = true;
    let id = enqueue(&mut store, job);
    assert!(store.claim(now, Quota::Unknown).unwrap().is_none());
    assert_eq!(get(&store, id).status, "requiresConfirmation");
    store.request(id, true, now).unwrap();
    assert!(
        store
            .claim(now, Quota::Unknown)
            .unwrap()
            .unwrap()
            .confirm_unknown
    );
}

#[test]
fn overload_retry_is_limited_and_obeys_cooldown() {
    let mut store = memory();
    enable(&mut store, 1);
    let mut job = input("retry");
    job.automatic = true;
    job.retries = 1;
    let id = enqueue(&mut store, job);
    let run = store.claim(1_002, Quota::Available).unwrap().unwrap();
    store
        .finish(&run, Outcome::error("failed", "transient"), 1_002)
        .unwrap();
    assert!(store.claim(61_001, Quota::Available).unwrap().is_none());
    let run = store.claim(61_002, Quota::Available).unwrap().unwrap();
    store
        .finish(&run, Outcome::error("failed", "transient"), 61_002)
        .unwrap();
    assert_eq!(get(&store, id).status, "failed");
    assert!(store.claim(500_000, Quota::Available).unwrap().is_none());
}

#[test]
fn pause_cancel_and_remove_preserve_running_jobs() {
    let mut store = memory();
    let id = enqueue(&mut store, input("cancel"));
    store
        .settings(Settings {
            enabled: true,
            paused: true,
            concurrency: 1,
        })
        .unwrap();
    store.request(id, true, 1_000).unwrap();
    assert!(store.claim(1_001, Quota::Available).unwrap().is_none());
    assert_eq!(get(&store, id).status, "paused");
    store.cancel(id, 1_002).unwrap();
    enable(&mut store, 1);
    assert!(store.claim(1_003, Quota::Available).unwrap().is_none());
    assert_eq!(get(&store, id).status, "cancelled");
    store.remove(id).unwrap();
    assert!(store
        .view(None, Quota::Unknown, true)
        .unwrap()
        .jobs
        .is_empty());
}

#[test]
fn requested_cancellation_and_unsupported_approval_never_restart_automatically() {
    let mut store = memory();
    enable(&mut store, 1);
    for (name, status, reason) in [
        ("stop", "interrupted", "stopped"),
        ("approval", "requiresConfirmation", "approval_unsupported"),
    ] {
        let mut job = input(name);
        job.automatic = true;
        job.retries = 2;
        let id = enqueue(&mut store, job);
        let claim = store.claim(1_001, Quota::Available).unwrap().unwrap();
        store
            .finish(&claim, Outcome::error(status, reason), 1_002)
            .unwrap();
        assert!(store.claim(2_000, Quota::Available).unwrap().is_none());
        assert_eq!(get(&store, id).status, status);
    }
}

struct Fake(AtomicUsize);
impl Adapter for Fake {
    fn available(&self) -> bool {
        true
    }
    fn execute<'a>(
        &'a self,
        _: &'a Path,
        _: &'a JobInput,
        report: &'a Reporter,
        _: watch::Receiver<bool>,
    ) -> Execution<'a> {
        Box::pin(async move {
            self.0.fetch_add(1, Ordering::SeqCst);
            report.metadata(None, Some("fake-session")).unwrap();
            complete()
        })
    }
}

struct Waiting;

impl Adapter for Waiting {
    fn available(&self) -> bool {
        true
    }

    fn execute<'a>(
        &'a self,
        _: &'a Path,
        _: &'a JobInput,
        _: &'a Reporter,
        _: watch::Receiver<bool>,
    ) -> Execution<'a> {
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn elapsed_night_deadline_interrupts_a_managed_attempt_without_retrying() {
    let mut store = memory();
    let id = enqueue(&mut store, input("expired run"));
    store.request(id, true, 1_000).unwrap();
    let mut claim = store.claim(1_001, Quota::Unknown).unwrap().unwrap();
    claim.deadline = Some(now() + 50);
    let store = Arc::new(Mutex::new(store));
    let (_stop, rx) = watch::channel(false);
    tokio::time::timeout(
        Duration::from_secs(2),
        run_claim(
            store.clone(),
            ProviderCache::default(),
            Arc::new(Waiting),
            Arc::new(|_, _| {
                Ok(Workspace {
                    path: PathBuf::from("fixture"),
                    lease: Box::new(()),
                    checkpoint: Some("snapshot".into()),
                    compare: None,
                })
            }),
            claim,
            rx,
            None,
        ),
    )
    .await
    .unwrap();
    let mut store = store.lock().unwrap();
    let view = store.view(None, Quota::Unknown, true).unwrap();
    assert_eq!(view.runs[0].error.as_deref(), Some("night_deadline"));
    assert_eq!(get(&store, id).status, "interrupted");
    assert!(store.claim(5_000, Quota::Available).unwrap().is_none());
}

#[tokio::test]
async fn required_checkpoint_failure_never_invokes_executor() {
    let mut store = memory();
    let id = enqueue(&mut store, input("checkpoint"));
    store.request(id, true, 1_000).unwrap();
    let claim = store.claim(1_001, Quota::Unknown).unwrap().unwrap();
    let store = Arc::new(Mutex::new(store));
    let fake = Arc::new(Fake(AtomicUsize::new(0)));
    let (_stop, rx) = watch::channel(false);
    run_claim(
        store.clone(),
        ProviderCache::default(),
        fake.clone(),
        Arc::new(|input, _| {
            assert!(input.checkpoint);
            Err("checkpoint")
        }),
        claim,
        rx,
        None,
    )
    .await;
    assert_eq!(fake.0.load(Ordering::SeqCst), 0);
    let guard = store.lock().unwrap();
    assert_eq!(get(&guard, id).status, "failed");
    assert_eq!(
        guard.view(None, Quota::Unknown, true).unwrap().runs[0]
            .error
            .as_deref(),
        Some("checkpoint")
    );
}

#[tokio::test]
async fn managed_executor_records_checkpoint_session_and_result() {
    let mut store = memory();
    let id = enqueue(&mut store, input("checkpoint-success"));
    store.request(id, true, 1_000).unwrap();
    let claim = store.claim(1_001, Quota::Unknown).unwrap().unwrap();
    let store = Arc::new(Mutex::new(store));
    let fake = Arc::new(Fake(AtomicUsize::new(0)));
    let (_stop, rx) = watch::channel(false);
    run_claim(
        store.clone(),
        ProviderCache::default(),
        fake,
        Arc::new(|_, _| {
            Ok(Workspace {
                path: PathBuf::from("fake"),
                lease: Box::new(()),
                checkpoint: Some("test-checkpoint".into()),
                compare: None,
            })
        }),
        claim,
        rx,
        None,
    )
    .await;
    let guard = store.lock().unwrap();
    let view = guard.view(None, Quota::Unknown, true).unwrap();
    assert_eq!(view.runs[0].status, "completed");
    assert_eq!(view.runs[0].checkpoint.as_deref(), Some("test-checkpoint"));
    assert_eq!(view.runs[0].session.as_deref(), Some("fake-session"));
    assert_eq!(view.runs[0].result.as_deref(), Some("test result"));
    let value = serde_json::to_value(guard.summary().unwrap()).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"status":"manual","queued":0,"running":0,"completed":1,"failed":0})
    );
}
