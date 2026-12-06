use super::{
    Job, JobInput, Limits, Mode, Outcome, Quota, Result, Run, Settings, Summary, View, Workspace,
};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    time::Duration,
};

const JOB_COLUMNS: &str = "id,name,description,prompt,project,tool,priority,scheduled_at,queue_order,dependency,automatic,checkpoint,retries,timeout_minutes,status,updated_at";
const EDITABLE: &str =
    "'draft','queued','scheduled','waitingForQuota','paused','requiresConfirmation'";
const PENDING: &str = "'queued','scheduled','waitingForQuota','paused','requiresConfirmation'";
const JOB_LIMIT: u32 = 250;

pub(super) struct Store {
    conn: Connection,
    _lock: Option<File>,
}

pub(super) struct Claim {
    pub job: Job,
    pub run: i64,
    pub confirm_unknown: bool,
}

fn storage<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(|_| "storage")
}

impl Store {
    pub fn open(directory: &Path) -> Result<Self> {
        std::fs::create_dir_all(directory).map_err(|_| "storage")?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("scheduler.lock"))
            .map_err(|_| "storage")?;
        lock.try_lock().map_err(|_| "scheduler_in_use")?;
        let conn = storage(Connection::open(directory.join("settings.sqlite3")))?;
        Self::init(conn, Some(lock))
    }

    pub(super) fn init(mut conn: Connection, lock: Option<File>) -> Result<Self> {
        storage(conn.busy_timeout(Duration::from_secs(1)))?;
        storage(conn.execute_batch("PRAGMA foreign_keys=ON;"))?;
        let tx = storage(conn.transaction_with_behavior(TransactionBehavior::Immediate))?;
        let exists: bool = storage(tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='scheduler_settings')",
            [],
            |r| r.get(0),
        ))?;
        if !exists {
            storage(tx.execute_batch(include_str!("schema.sql")))?;
        }
        let version: u8 = storage(tx.query_row(
            "SELECT schema_version FROM scheduler_settings WHERE id=1",
            [],
            |r| r.get(0),
        ))?;
        if version != 1 {
            return Err("storage");
        }
        let now = super::now();
        storage(tx.execute("UPDATE scheduler_runs SET status='interrupted',ended_at=?1,error='restart' WHERE ended_at IS NULL", [now]))?;
        storage(tx.execute(
            "UPDATE scheduler_jobs SET status='interrupted',updated_at=?1 WHERE status='running'",
            [now],
        ))?;
        storage(tx.execute("UPDATE scheduler_jobs SET manual=0 WHERE manual<>0", []))?;
        storage(tx.commit())?;
        Ok(Self { conn, _lock: lock })
    }

    pub fn save(&mut self, id: Option<i64>, input: JobInput, draft: bool, now: i64) -> Result<()> {
        if input.name.trim().is_empty()
            || input.name.len() > 160
            || input.description.len() > 2048
            || input.prompt.len() > 16_384
            || (!draft && input.prompt.trim().is_empty())
            || input.project.is_empty()
            || input.project.len() > 80
            || input.tool != "codex"
            || input.priority > 2
            || input.retries > 2
            || !(1..=60).contains(&input.timeout_minutes)
            || input
                .scheduled_at
                .is_some_and(|at| !(0..=253_402_300_799_999).contains(&at))
        {
            return Err("invalid");
        }
        let tx = storage(
            self.conn
                .transaction_with_behavior(TransactionBehavior::Immediate),
        )?;
        if let Some(dep) = input.dependency {
            let exists: bool = storage(tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM scheduler_jobs WHERE id=?1)",
                [dep],
                |r| r.get(0),
            ))?;
            if !exists {
                return Err("dependency");
            }
            if let Some(id) = id {
                let cycle: bool = storage(tx.query_row(
                    "WITH RECURSIVE chain(id) AS (SELECT ?1 UNION SELECT j.dependency FROM scheduler_jobs j JOIN chain ON j.id=chain.id WHERE j.dependency IS NOT NULL)
                     SELECT EXISTS(SELECT 1 FROM chain WHERE id=?2)", params![dep, id], |r| r.get(0),
                ))?;
                if cycle {
                    return Err("dependency");
                }
            }
        }
        let status = if draft {
            "draft"
        } else if input.scheduled_at.is_some_and(|at| at > now) {
            "scheduled"
        } else {
            "queued"
        };
        let values = params![
            input.name.trim(),
            input.description,
            input.prompt,
            input.project,
            input.tool,
            input.priority,
            input.scheduled_at,
            input.queue_order,
            input.dependency,
            input.automatic,
            input.checkpoint,
            input.retries,
            input.timeout_minutes,
            status,
            now,
            id
        ];
        let changed = if id.is_some() {
            storage(tx.execute(&format!(
                "UPDATE scheduler_jobs SET name=?1,description=?2,prompt=?3,project=?4,tool=?5,priority=?6,scheduled_at=?7,queue_order=?8,dependency=?9,automatic=?10,checkpoint=?11,retries=?12,timeout_minutes=?13,status=?14,updated_at=?15,manual=0,retry_after=0,retry_count=0 WHERE id=?16 AND status IN ({EDITABLE})"
            ), values))?
        } else {
            let count: u32 =
                storage(tx.query_row("SELECT count(*) FROM scheduler_jobs", [], |r| r.get(0)))?;
            if count >= JOB_LIMIT {
                return Err("limit");
            }
            storage(tx.execute(
                "INSERT INTO scheduler_jobs(name,description,prompt,project,tool,priority,scheduled_at,queue_order,dependency,automatic,checkpoint,retries,timeout_minutes,status,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                &values[..15],
            ))?
        };
        if changed != 1 {
            return Err("state");
        }
        storage(tx.commit())
    }

    fn read_settings(conn: &Connection) -> Result<Settings> {
        storage(conn.query_row(
            "SELECT enabled,paused,concurrency FROM scheduler_settings WHERE id=1",
            [],
            |r| {
                Ok(Settings {
                    enabled: r.get(0)?,
                    paused: r.get(1)?,
                    concurrency: r.get(2)?,
                })
            },
        ))
    }

    pub fn settings(&mut self, settings: Settings) -> Result<()> {
        if !(1..=3).contains(&settings.concurrency) {
            return Err("invalid");
        }
        storage(self.conn.execute(
            "UPDATE scheduler_settings SET enabled=?1,paused=?2,concurrency=?3 WHERE id=1",
            params![settings.enabled, settings.paused, settings.concurrency],
        ))?;
        Ok(())
    }

    pub fn request(&mut self, id: i64, confirm_unknown: bool, now: i64) -> Result<()> {
        self.update_one(&format!(
            "UPDATE scheduler_jobs SET retry_count=CASE WHEN status IN ('failed','interrupted') THEN retries ELSE retry_count END,manual=?2,status='queued',retry_after=0,updated_at=?3 WHERE id=?1 AND status IN ({PENDING},'failed','interrupted')"
        ), params![id, if confirm_unknown {2} else {1}, now])
    }

    pub fn cancel(&mut self, id: i64, now: i64) -> Result<()> {
        self.update_one(&format!("UPDATE scheduler_jobs SET status='cancelled',manual=0,updated_at=?2 WHERE id=?1 AND status IN ({EDITABLE})"), params![id,now])
    }

    pub fn remove(&mut self, id: i64) -> Result<()> {
        let tx = storage(
            self.conn
                .transaction_with_behavior(TransactionBehavior::Immediate),
        )?;
        let removable: bool = storage(tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM scheduler_jobs WHERE id=?1 AND status IN ('completed','failed','cancelled','interrupted'))
             AND NOT EXISTS(SELECT 1 FROM scheduler_jobs WHERE dependency=?1)", [id], |r| r.get(0),
        ))?;
        if !removable {
            return Err("state");
        }
        storage(tx.execute("DELETE FROM scheduler_runs WHERE job=?1", [id]))?;
        storage(tx.execute("DELETE FROM scheduler_jobs WHERE id=?1", [id]))?;
        storage(tx.commit())
    }

    pub fn guard_quota(&self, limits: Option<&Limits>, quota: Quota) -> Result<Quota> {
        let observed_at = limits.map_or(0, |limit| limit.observed_at() as i64);
        let rejected_at: Option<i64> = storage(self.conn.query_row(
            "SELECT last_quota_failure FROM scheduler_settings WHERE id=1",
            [],
            |r| r.get(0),
        ))?;
        if let Some(at) = rejected_at.filter(|at| *at >= observed_at) {
            return Ok(if super::now().saturating_sub(at) <= 300_000 {
                Quota::Exhausted
            } else {
                Quota::Unknown
            });
        }
        Ok(quota)
    }

    fn update_one(&self, sql: &str, values: impl rusqlite::Params) -> Result<()> {
        match storage(self.conn.execute(sql, values))? {
            1 => Ok(()),
            _ => Err("state"),
        }
    }

    pub fn claim(&mut self, now: i64, quota: Quota) -> Result<Option<Claim>> {
        let tx = storage(
            self.conn
                .transaction_with_behavior(TransactionBehavior::Immediate),
        )?;
        let settings = Self::read_settings(&tx)?;
        let running: u8 = storage(tx.query_row(
            "SELECT count(*) FROM scheduler_jobs WHERE status='running'",
            [],
            |r| r.get(0),
        ))?;
        let next_status = if settings.paused { "paused" } else { "queued" };
        storage(tx.execute(&format!(
            "UPDATE scheduler_jobs SET status=CASE WHEN ?2='paused' THEN 'paused' WHEN manual=0 AND scheduled_at>?1 THEN 'scheduled' ELSE 'queued' END,updated_at=?1
             WHERE status IN ({PENDING}) AND status<>CASE WHEN ?2='paused' THEN 'paused' WHEN manual=0 AND scheduled_at>?1 THEN 'scheduled' ELSE 'queued' END
             AND (status IN ('paused','scheduled','queued') OR (status='waitingForQuota' AND NOT(manual>0 OR (automatic=1 AND ?3))))"
        ), params![now,next_status,settings.enabled]))?;
        if settings.paused || running >= settings.concurrency {
            storage(tx.commit())?;
            return Ok(None);
        }
        let eligibility = "j.status IN ('queued','waitingForQuota','requiresConfirmation')
            AND (j.manual>0 OR (j.automatic=1 AND ?2))
            AND (j.manual>0 OR j.scheduled_at IS NULL OR j.scheduled_at<=?1)
            AND j.retry_after<=?1
            AND (j.dependency IS NULL OR EXISTS (SELECT 1 FROM scheduler_jobs d WHERE d.id=j.dependency AND d.status='completed'))
            AND NOT EXISTS (SELECT 1 FROM scheduler_jobs r WHERE r.status='running' AND r.project=j.project)";
        let target = match quota {
            Quota::Unknown => "requiresConfirmation",
            Quota::Exhausted => "waitingForQuota",
            Quota::Available => "queued",
        };
        let allow = match quota {
            Quota::Available => 0,
            Quota::Exhausted => 3,
            Quota::Unknown => 2,
        };
        storage(tx.execute(&format!(
            "UPDATE scheduler_jobs AS j SET status=?3,updated_at=?1,
                manual=CASE WHEN ?3='waitingForQuota' AND manual=2 THEN 1 ELSE manual END
             WHERE {eligibility} AND j.manual<?4 AND (j.status<>?3 OR (?3='waitingForQuota' AND j.manual=2))"
        ), params![now,settings.enabled,target,allow]))?;
        let candidate = storage(tx.query_row(&format!(
            "SELECT {JOB_COLUMNS},manual FROM scheduler_jobs j WHERE {eligibility} AND j.manual>=?3 ORDER BY j.priority DESC,j.queue_order,j.id LIMIT 1"
        ), params![now,settings.enabled,allow], |r| Ok((read_job(r)?, r.get::<_, u8>(16)?)))
        .optional())?;
        let Some((job, manual)) = candidate else {
            storage(tx.commit())?;
            return Ok(None);
        };
        storage(tx.execute(
            "UPDATE scheduler_jobs SET status='running',manual=0,updated_at=?2 WHERE id=?1",
            params![job.id, now],
        ))?;
        storage(tx.execute(
            "INSERT INTO scheduler_runs(job,status,started_at) VALUES (?1,'running',?2)",
            params![job.id, now],
        ))?;
        let run = tx.last_insert_rowid();
        storage(tx.execute("DELETE FROM scheduler_runs WHERE job=?1 AND id NOT IN (SELECT id FROM scheduler_runs WHERE job=?1 ORDER BY id DESC LIMIT 10)",[job.id]))?;
        storage(tx.commit())?;
        Ok(Some(Claim {
            job,
            run,
            confirm_unknown: manual == 2,
        }))
    }

    pub fn metadata(
        &mut self,
        id: i64,
        checkpoint: Option<&str>,
        session: Option<&str>,
    ) -> Result<()> {
        self.update_one("UPDATE scheduler_runs SET checkpoint=coalesce(?2,checkpoint),session=coalesce(?3,session) WHERE id=?1 AND ended_at IS NULL", params![id,checkpoint,session])
    }

    pub fn defer(&mut self, claim: &Claim, quota: Quota, workspace: &Workspace) -> Result<()> {
        self.metadata(claim.run, workspace.checkpoint.as_deref(), None)?;
        let status = if quota == Quota::Exhausted {
            "waitingForQuota"
        } else {
            "requiresConfirmation"
        };
        self.finish(claim, Outcome::error(status, "quota_changed"), super::now())
    }

    pub fn finish(&mut self, claim: &Claim, outcome: Outcome, now: i64) -> Result<()> {
        let tx = storage(
            self.conn
                .transaction_with_behavior(TransactionBehavior::Immediate),
        )?;
        let count = storage(tx.execute("UPDATE scheduler_runs SET status=?2,ended_at=?3,result=?4,error=?5 WHERE id=?1 AND ended_at IS NULL", params![claim.run,outcome.status,now,outcome.result,outcome.error]))?;
        if count != 1 {
            return Err("state");
        }
        let retry = outcome.error == Some("transient");
        if outcome.error == Some("quota_rejected") {
            storage(tx.execute(
                "UPDATE scheduler_settings SET last_quota_failure=?1 WHERE id=1",
                [now],
            ))?;
        }
        storage(tx.execute(
            "UPDATE scheduler_jobs SET
               status=CASE WHEN ?4 AND automatic=1 AND retry_count<retries THEN 'queued' ELSE ?2 END,
               automatic=CASE WHEN ?5='approval_unsupported' THEN 0 ELSE automatic END,
               retry_after=CASE WHEN ?4 THEN ?3+60000 ELSE 0 END,
               retry_count=retry_count+CASE WHEN ?4 AND automatic=1 AND retry_count<retries THEN 1 ELSE 0 END,
               updated_at=?3
             WHERE id=?1 AND status='running'",
            params![claim.job.id,outcome.status,now,retry,outcome.error],
        ))?;
        storage(tx.commit())
    }

    pub fn view(
        &self,
        quota: Option<Limits>,
        quota_state: Quota,
        executor_available: bool,
    ) -> Result<View> {
        let mut jobs = storage(self.conn.prepare(&format!(
            "SELECT {JOB_COLUMNS} FROM scheduler_jobs ORDER BY priority DESC,queue_order,id"
        )))?;
        let jobs = storage(storage(jobs.query_map([], read_job))?.collect())?;
        let mut runs = storage(self.conn.prepare("SELECT id,job,status,started_at,ended_at,checkpoint,session,result,error FROM scheduler_runs ORDER BY id DESC LIMIT 80"))?;
        let runs = storage(
            storage(runs.query_map([], |r| {
                Ok(Run {
                    id: r.get(0)?,
                    job: r.get(1)?,
                    status: r.get(2)?,
                    started_at: r.get(3)?,
                    ended_at: r.get(4)?,
                    checkpoint: r.get(5)?,
                    session: r.get(6)?,
                    result: r.get(7)?,
                    error: r.get(8)?,
                })
            }))?
            .collect(),
        )?;
        Ok(View {
            sampled_at: super::now(),
            settings: Self::read_settings(&self.conn)?,
            jobs,
            runs,
            quota,
            quota_state,
            executor_available,
        })
    }

    pub fn summary(&self) -> Result<Summary> {
        let settings = Self::read_settings(&self.conn)?;
        let mode = if settings.paused {
            Mode::Paused
        } else if settings.enabled {
            Mode::Automatic
        } else {
            Mode::Manual
        };
        storage(self.conn.query_row(&format!(
            "SELECT count(*) FILTER(WHERE status IN ({PENDING})),count(*) FILTER(WHERE status='running'),count(*) FILTER(WHERE status='completed'),count(*) FILTER(WHERE status IN ('failed','interrupted')) FROM scheduler_jobs"
        ), [], |r| Ok(Summary { status: mode, queued:r.get(0)?,running:r.get(1)?,completed:r.get(2)?,failed:r.get(3)? })))
    }
}

fn read_job(r: &Row<'_>) -> rusqlite::Result<Job> {
    Ok(Job {
        id: r.get(0)?,
        input: JobInput {
            name: r.get(1)?,
            description: r.get(2)?,
            prompt: r.get(3)?,
            project: r.get(4)?,
            tool: r.get(5)?,
            priority: r.get(6)?,
            scheduled_at: r.get(7)?,
            queue_order: r.get(8)?,
            dependency: r.get(9)?,
            automatic: r.get(10)?,
            checkpoint: r.get(11)?,
            retries: r.get(12)?,
            timeout_minutes: r.get(13)?,
        },
        status: r.get(14)?,
        updated_at: r.get(15)?,
    })
}
