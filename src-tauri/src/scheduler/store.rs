use super::night::{self, Night, Report};
use super::{
    Access, Job, JobInput, Limits, Mode, Outcome, Quota, Result, Run, RunComparison, Settings,
    Summary, TokenDetails, View,
};
use crate::passport;
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    time::Duration,
};

const JOB_COLUMNS: &str = "id,name,description,prompt,project,tool,priority,scheduled_at,queue_order,dependency,automatic,checkpoint,retries,timeout_minutes,status,updated_at,workspace_write,
    EXISTS(SELECT 1 FROM scheduler_passport WHERE job=j.id),
    EXISTS(SELECT 1 FROM scheduler_passport a
        LEFT JOIN passports p ON p.project=a.project AND p.archived=0 AND hex(p.epoch)||':'||p.revision=a.stamp
        LEFT JOIN scheduler_context c ON c.job=a.job
        WHERE a.job=j.id AND (p.project IS NULL OR a.project<>j.project OR c.version IS NULL))";
const STALE_PASSPORT: &str = "EXISTS(SELECT 1 FROM scheduler_passport a
    LEFT JOIN passports p ON p.project=a.project AND p.archived=0 AND hex(p.epoch)||':'||p.revision=a.stamp
    LEFT JOIN scheduler_context c ON c.job=a.job
    WHERE a.job=j.id AND (p.project IS NULL OR a.project<>j.project OR c.version IS NULL))";
const EDITABLE: &str =
    "'draft','queued','scheduled','waitingForQuota','paused','requiresConfirmation'";
const PENDING: &str = "'queued','scheduled','waitingForQuota','paused','requiresConfirmation'";
const JOB_LIMIT: u32 = 250;

pub(super) struct Store {
    pub(super) conn: Connection,
    _lock: Option<File>,
}

pub(super) struct Claim {
    pub job: Job,
    pub run: i64,
    pub confirm_unknown: bool,
    pub deadline: Option<i64>,
    night: Option<i64>,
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
        let access_exists: bool = storage(tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('scheduler_jobs') WHERE name='workspace_write')",
            [], |r| r.get(0),
        ))?;
        if !access_exists {
            storage(tx.execute_batch("ALTER TABLE scheduler_jobs ADD COLUMN workspace_write INTEGER NOT NULL DEFAULT 0 CHECK(workspace_write IN (0,1));"))?;
        }
        storage(tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS scheduler_run_evidence(
            run INTEGER PRIMARY KEY REFERENCES scheduler_runs(id) ON DELETE CASCADE,
            turn TEXT, events INTEGER NOT NULL DEFAULT 0, comparison TEXT
        ) STRICT;",
        ))?;
        storage(tx.execute_batch(night::SCHEMA))?;
        storage(tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS scheduler_token_details(
            run INTEGER PRIMARY KEY REFERENCES scheduler_runs(id) ON DELETE CASCADE,
            total INTEGER NOT NULL, details TEXT NOT NULL);",
        ))?;
        passport::migrate(&tx)?;
        storage(tx.execute("UPDATE scheduler_passport SET body='' WHERE body<>''", []))?;
        passport::history::prune(&tx, None)?;
        storage(tx.execute("UPDATE scheduler_nights SET stop='restart' WHERE stop IS NULL AND night IN (
            SELECT nr.night FROM scheduler_night_runs nr JOIN scheduler_runs r ON r.id=nr.run WHERE r.ended_at IS NULL
        )", []))?;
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
        let write = input.access == Access::WorkspaceWrite;
        if write && (!input.consent_write || !input.checkpoint || input.retries != 0) {
            return Err("write_consent");
        }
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
        let context = input
            .passport
            .as_ref()
            .map(|approval| {
                if approval.spec.format != "codex" {
                    return Err("passport_invalid");
                }
                passport::approve(&tx, &input.project, approval)
            })
            .transpose()?;
        if let Some(id) = id {
            let attached: bool = storage(tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM scheduler_passport WHERE job=?1)",
                [id],
                |r| r.get(0),
            ))?;
            if attached && context.is_none() && !input.detach_passport {
                return Err("passport_confirm");
            }
        }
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
            write,
            id
        ];
        let changed = if id.is_some() {
            storage(tx.execute(&format!(
                "UPDATE scheduler_jobs AS j SET name=?1,description=?2,prompt=?3,project=?4,tool=?5,priority=?6,scheduled_at=?7,queue_order=?8,dependency=?9,automatic=?10,checkpoint=?11,retries=?12,timeout_minutes=?13,status=?14,updated_at=?15,workspace_write=?16,manual=0,retry_after=0,retry_count=0 WHERE id=?17 AND (status IN ({EDITABLE}) OR (status IN ('failed','interrupted') AND {STALE_PASSPORT}))"
            ), values))?
        } else {
            let count: u32 =
                storage(tx.query_row("SELECT count(*) FROM scheduler_jobs", [], |r| r.get(0)))?;
            if count >= JOB_LIMIT {
                return Err("limit");
            }
            storage(tx.execute(
                "INSERT INTO scheduler_jobs(name,description,prompt,project,tool,priority,scheduled_at,queue_order,dependency,automatic,checkpoint,retries,timeout_minutes,status,updated_at,workspace_write) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
                &values[..16],
            ))?
        };
        if changed != 1 {
            return Err("state");
        }
        if let Some(id) = id {
            storage(tx.execute("DELETE FROM scheduler_night_jobs WHERE job=?1", [id]))?;
        }
        let job = id.unwrap_or_else(|| tx.last_insert_rowid());
        if let Some(context) = context {
            let spec = &input.passport.as_ref().ok_or("passport_confirm")?.spec;
            let version = passport::history::record(&tx, &input.project, spec, &context)?;
            storage(tx.execute("INSERT INTO scheduler_passport VALUES(?1,?2,?3,?4,'')
                ON CONFLICT(job) DO UPDATE SET project=excluded.project,stamp=excluded.stamp,hash=excluded.hash,body=''",
                params![job,input.project,context.stamp,context.hash]))?;
            storage(tx.execute("INSERT INTO scheduler_context VALUES(?1,?2,?3,?4)
                ON CONFLICT(job) DO UPDATE SET version=excluded.version,authorization=excluded.authorization,approved=excluded.approved",
                params![job,version,authorization(&input,version,&context.hash),now/1000]))?;
        } else if input.detach_passport {
            storage(tx.execute("DELETE FROM scheduler_passport WHERE job=?1", [job]))?;
            storage(tx.execute("DELETE FROM scheduler_context WHERE job=?1", [job]))?;
        }
        storage(tx.commit())
    }

    pub fn passport_context(&self, run: i64) -> Result<Option<String>> {
        self.passport_dispatch(run, None)
    }

    pub fn passport_dispatch(&self, run: i64, actual: Option<&JobInput>) -> Result<Option<String>> {
        let tx = storage(self.conn.unchecked_transaction())?;
        let (job,stale) = storage(tx.query_row(&format!("SELECT {JOB_COLUMNS},{STALE_PASSPORT}
            FROM scheduler_jobs j WHERE j.id=(SELECT job FROM scheduler_runs WHERE id=?1 AND ended_at IS NULL)"),
            [run], |row| Ok((read_job(row)?,row.get::<_,bool>(19)?))))?;
        if stale || job.status != "running" {
            return Err("passport_changed");
        }
        if !job.passport_attached {
            return Ok(None);
        }
        let (version, authorized, stamp, hash, body, digest): (i64,String,String,String,String,String) = storage(tx.query_row(
            "SELECT c.version,c.authorization,a.stamp,a.hash,b.content,v.digest
             FROM scheduler_context c JOIN scheduler_passport a USING(job) JOIN passport_version v ON v.id=c.version
             AND v.project=a.project AND v.stamp=a.stamp AND v.hash=a.hash
             JOIN passport_package_body b ON b.project=v.project AND b.digest=v.digest WHERE c.job=?1",
            [job.id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?)))
            .optional())?.ok_or("passport_changed")?;
        if !passport::approved_bytes(&stamp, &hash, &body)
            || passport::digest(body.as_bytes()) != digest
            || authorization(&job.input, version, &hash) != authorized
            || actual.is_some_and(|input| authorization(input, version, &hash) != authorized)
        {
            return Err("passport_changed");
        }
        Ok(Some(body))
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

    #[cfg(test)]
    pub fn request(&mut self, id: i64, confirm_unknown: bool, now: i64) -> Result<()> {
        self.request_authorized(id, confirm_unknown, false, now)
    }

    pub fn request_authorized(
        &mut self,
        id: i64,
        confirm_unknown: bool,
        confirm_write: bool,
        now: i64,
    ) -> Result<()> {
        let (write, stale): (bool, bool) = storage(
            self.conn
                .query_row(
                    &format!(
                        "SELECT workspace_write,{STALE_PASSPORT} FROM scheduler_jobs j WHERE id=?1"
                    ),
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional(),
        )?
        .ok_or("state")?;
        if stale {
            return Err("passport_changed");
        }
        if write && !confirm_write {
            return Err("write_consent");
        }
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

    #[cfg(test)]
    pub fn claim(&mut self, now: i64, quota: Quota) -> Result<Option<Claim>> {
        self.claim_managed(now, quota, true)
    }

    pub fn toggle_pause(&mut self) -> Result<()> {
        storage(self.conn.execute(
            "UPDATE scheduler_settings SET paused=1-paused WHERE id=1",
            [],
        ))?;
        Ok(())
    }

    fn night(conn: &Connection) -> Result<Night> {
        let value: String = storage(conn.query_row(
            "SELECT data FROM scheduler_night_config WHERE id=1",
            [],
            |r| r.get(0),
        ))?;
        let mut night: Night = serde_json::from_str(&value).map_err(|_| "storage")?;
        let mut query = storage(conn.prepare("SELECT job FROM scheduler_night_jobs ORDER BY job"))?;
        night.jobs = storage(storage(query.query_map([], |r| r.get(0)))?.collect())?;
        Ok(night)
    }

    pub fn save_night(&mut self, settings: Night) -> Result<()> {
        if !settings.valid() {
            return Err("invalid");
        }
        let tx = storage(
            self.conn
                .transaction_with_behavior(TransactionBehavior::Immediate),
        )?;
        let data = serde_json::to_string(&settings).map_err(|_| "storage")?;
        storage(tx.execute(
            "UPDATE scheduler_night_config SET data=?1 WHERE id=1",
            [data],
        ))?;
        storage(tx.execute("DELETE FROM scheduler_night_jobs", []))?;
        for id in settings.jobs {
            if storage(tx.execute("INSERT OR IGNORE INTO scheduler_night_jobs SELECT id FROM scheduler_jobs WHERE id=?1 AND automatic=1
                AND status NOT IN ('draft','cancelled','completed','interrupted','failed')", [id]))? != 1 {
                return Err("invalid");
            }
        }
        storage(tx.commit())
    }

    pub fn claim_managed(
        &mut self,
        now: i64,
        mut quota: Quota,
        automation: bool,
    ) -> Result<Option<Claim>> {
        let tx = storage(
            self.conn
                .transaction_with_behavior(TransactionBehavior::Immediate),
        )?;
        let settings = Self::read_settings(&tx)?;
        storage(tx.execute(&format!("UPDATE scheduler_jobs AS j SET status='requiresConfirmation',manual=0,updated_at=?1
            WHERE status IN ({PENDING}) AND (status<>'requiresConfirmation' OR manual>0) AND {STALE_PASSPORT}"), [now]))?;
        let night = Self::night(&tx)?;
        let window = night.current();
        let is_night = window.is_some();
        let mut deadline = None;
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
        if settings.paused || running >= if is_night { 1 } else { settings.concurrency } {
            storage(tx.commit())?;
            return Ok(None);
        }
        if let Some(window) = &window {
            if automation {
                storage(tx.execute("INSERT OR IGNORE INTO scheduler_nights(night,started,planned)
                    SELECT ?1,0,count(*) FROM scheduler_night_jobs n JOIN scheduler_jobs j ON j.id=n.job
                    WHERE j.status IN ('queued','scheduled','running','waitingForQuota','requiresConfirmation','paused')
                    HAVING count(*)>0", [window.key]))?;
                storage(tx.execute("DELETE FROM scheduler_nights WHERE night IN (SELECT night FROM scheduler_nights ORDER BY night DESC LIMIT -1 OFFSET 30)", []))?;
            }
            let plan: Option<(i64, Option<String>)> = storage(
                tx.query_row(
                    "SELECT started,stop FROM scheduler_nights WHERE night=?1",
                    [window.key],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional(),
            )?;
            let (attempts, finished): (u32, i64) = storage(
                tx.query_row(
                    "SELECT attempts,last_finish FROM scheduler_nights WHERE night=?1",
                    [window.key],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional(),
            )?
            .unwrap_or_default();
            let used = plan
                .as_ref()
                .filter(|(started, _)| *started > 0)
                .map_or(0, |(started, _)| now.saturating_sub(*started));
            let budget = (i64::from(night.max_minutes) * 60_000 - used).min(window.remaining_ms);
            let reason = if used < 0 {
                Some("clock_changed")
            } else if attempts >= u32::from(night.max_jobs) {
                Some("job_limit")
            } else if budget <= 0 {
                Some("time_limit")
            } else {
                None
            };
            if let Some(reason) = reason {
                storage(tx.execute(
                    "UPDATE scheduler_nights SET stop=?2 WHERE night=?1 AND stop IS NULL",
                    params![window.key, reason],
                ))?;
            }
            if reason.is_some()
                || plan.is_some_and(|(_, stop)| stop.is_some())
                || (attempts != 0
                    && now < finished.saturating_add(i64::from(night.pause_seconds) * 1000))
            {
                storage(tx.commit())?;
                return Ok(None);
            }
            deadline = Some(now.saturating_add(budget));
            if quota == Quota::Unknown {
                quota = Quota::Exhausted;
            }
        }
        let allow_auto = automation
            && if is_night {
                night.enabled
            } else {
                settings.enabled
            };
        let eligibility = format!("j.status IN ('queued','waitingForQuota','requiresConfirmation')
            AND ((j.manual>0 AND NOT ?5) OR (j.automatic=1 AND ?2 AND (
                 (NOT ?6 AND NOT ?5) OR
                 EXISTS(SELECT 1 FROM scheduler_night_jobs n WHERE n.job=j.id)=?5
            )))
            AND (j.manual>0 OR j.scheduled_at IS NULL OR j.scheduled_at<=?1)
            AND j.retry_after<=?1
            AND (j.dependency IS NULL OR EXISTS (SELECT 1 FROM scheduler_jobs d WHERE d.id=j.dependency AND d.status='completed'))
            AND NOT EXISTS (SELECT 1 FROM scheduler_jobs r WHERE r.status='running' AND r.project=j.project)
            AND NOT ({STALE_PASSPORT})");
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
        ), params![now,allow_auto,target,allow,is_night,night.enabled]))?;
        let candidate = storage(tx.query_row(&format!(
            "SELECT {JOB_COLUMNS},manual FROM scheduler_jobs j WHERE {eligibility} AND j.manual>=?3 AND ?4=1 ORDER BY j.priority DESC,j.queue_order,j.id LIMIT 1"
        ), params![now,allow_auto,allow,1,is_night,night.enabled], |r| Ok((read_job(r)?, r.get::<_, u8>(19)?)))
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
        if let Some(window) = &window {
            storage(tx.execute("INSERT OR IGNORE INTO scheduler_nights(night,started,planned) VALUES(?1,?2,(
                SELECT count(*) FROM scheduler_night_jobs n JOIN scheduler_jobs j ON j.id=n.job WHERE j.status IN ('queued','scheduled','running','waitingForQuota','requiresConfirmation','paused')
            ))", params![window.key,now]))?;
            storage(tx.execute(
                "INSERT INTO scheduler_night_runs VALUES(?1,?2)",
                params![run, window.key],
            ))?;
            storage(tx.execute(
                "UPDATE scheduler_nights SET attempts=attempts+1,started=CASE WHEN started=0 THEN ?2 ELSE started END WHERE night=?1",
                params![window.key, now],
            ))?;
            storage(tx.execute("DELETE FROM scheduler_nights WHERE night IN (SELECT night FROM scheduler_nights ORDER BY night DESC LIMIT -1 OFFSET 30)", []))?;
        }
        storage(tx.execute("DELETE FROM scheduler_runs WHERE job=?1 AND id NOT IN (SELECT id FROM scheduler_runs WHERE job=?1 ORDER BY id DESC LIMIT 10)",[job.id]))?;
        storage(tx.commit())?;
        Ok(Some(Claim {
            job,
            run,
            confirm_unknown: manual == 2 && !is_night,
            deadline,
            night: window.map(|window| window.key),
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

    pub fn evidence(&mut self, run: i64, turn: &str, events: u32) -> Result<()> {
        self.update_one(
            "INSERT INTO scheduler_run_evidence(run,turn,events) VALUES(?1,?2,?3)
            ON CONFLICT(run) DO UPDATE SET turn=excluded.turn, events=max(events,excluded.events)",
            params![run, turn, events],
        )
    }

    pub fn comparison(&mut self, run: i64, comparison: &RunComparison) -> Result<()> {
        let data = serde_json::to_string(comparison).map_err(|_| "storage")?;
        self.update_one(
            "INSERT INTO scheduler_run_evidence(run,comparison) VALUES(?1,?2)
            ON CONFLICT(run) DO UPDATE SET comparison=excluded.comparison",
            params![run, data],
        )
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
        if let Some(night) = claim.night {
            storage(tx.execute(
                "UPDATE scheduler_nights SET last_finish=?2 WHERE night=?1",
                params![night, now],
            ))?;
            let reason = match (outcome.status, outcome.error) {
                (_, Some("night_deadline" | "timeout")) => Some("time_limit"),
                ("requiresConfirmation", Some("approval_unsupported")) => {
                    Some("approval_unsupported")
                }
                ("failed", _) if !retry => outcome.error,
                ("interrupted", _) => Some("interrupted"),
                _ => None,
            };
            if let Some(reason) = reason {
                storage(tx.execute(
                    "UPDATE scheduler_nights SET stop=?2 WHERE night=?1",
                    params![night, reason],
                ))?;
            }
        }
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
               retry_after=CASE WHEN ?4 OR ?5='quota_unconfirmed' THEN ?3+60000 ELSE 0 END,
               retry_count=retry_count+CASE WHEN ?4 AND automatic=1 AND retry_count<retries THEN 1 ELSE 0 END,
               updated_at=?3
             WHERE id=?1 AND status='running'",
            params![claim.job.id,outcome.status,now,retry,outcome.error],
        ))?;
        storage(tx.commit())
    }

    pub(super) fn doctor_queue(&self) -> Result<super::DoctorQueue> {
        let (running, waiting, approval, interrupted, changed) = storage(self.conn.query_row(
            &format!(
                "SELECT count(*) FILTER(WHERE status='running'),
             count(*) FILTER(WHERE status='waitingForQuota'),
             count(*) FILTER(WHERE status='requiresConfirmation' AND NOT ({STALE_PASSPORT})),
             count(*) FILTER(WHERE status='interrupted'),
             count(*) FILTER(WHERE status IN ({EDITABLE}) AND {STALE_PASSPORT})
             FROM scheduler_jobs j"
            ),
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        ))?;
        let checkpoint_run = storage(
            self.conn
                .query_row(
                    "SELECT id FROM (SELECT id,error FROM scheduler_runs ORDER BY id DESC LIMIT 80)
            WHERE error LIKE 'checkpoint%' ORDER BY id DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional(),
        )?;
        Ok(super::DoctorQueue {
            running,
            waiting,
            approval,
            interrupted,
            changed,
            checkpoint_run,
            paused: Self::read_settings(&self.conn)?.paused,
        })
    }

    pub fn view(
        &self,
        quota: Option<Limits>,
        quota_state: Quota,
        executor_available: bool,
    ) -> Result<View> {
        let mut jobs = storage(self.conn.prepare(&format!(
            "SELECT {JOB_COLUMNS} FROM scheduler_jobs j ORDER BY priority DESC,queue_order,id"
        )))?;
        let mut jobs: Vec<Job> = storage(storage(jobs.query_map([], read_job))?.collect())?;
        let mut context = storage(self.conn.prepare(
            "SELECT c.job,v.id,c.approved,v.bytes,v.tokens,v.preset
            FROM scheduler_context c JOIN passport_version v ON v.id=c.version",
        ))?;
        let metadata = storage(
            storage(context.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    super::ContextVersion {
                        id: row.get(1)?,
                        created: row.get(2)?,
                        bytes: row.get(3)?,
                        tokens_approx: row.get(4)?,
                        preset: row.get(5)?,
                    },
                ))
            }))?
            .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>(),
        )?;
        for job in &mut jobs {
            job.context_version = metadata.get(&job.id).cloned();
        }
        let mut runs = storage(self.conn.prepare("SELECT r.id,r.job,r.status,r.started_at,r.ended_at,r.checkpoint,r.session,r.result,r.error,e.turn,coalesce(e.events,0),u.model,u.total,e.comparison,t.details
            FROM scheduler_runs r LEFT JOIN scheduler_run_evidence e ON e.run=r.id LEFT JOIN scheduler_run_usage u ON u.run=r.id
            LEFT JOIN scheduler_token_details t ON t.run=r.id ORDER BY r.id DESC LIMIT 80"))?;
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
                    turn: r.get(9)?,
                    events: r.get(10)?,
                    model: r.get(11)?,
                    total_tokens: r.get(12)?,
                    tokens: r
                        .get::<_, Option<String>>(14)?
                        .and_then(|details| serde_json::from_str(&details).ok()),
                    comparison: read_comparison(r, 13)?,
                })
            }))?
            .collect(),
        )?;
        let mut night = Self::night(&self.conn)?;
        let night_jobs = std::mem::take(&mut night.jobs);
        Ok(View {
            sampled_at: super::now(),
            settings: Self::read_settings(&self.conn)?,
            jobs,
            runs,
            quota,
            quota_state,
            executor_available,
            night,
            night_jobs,
            night_report: self.report()?,
        })
    }

    pub fn usage(&mut self, run: i64, model: Option<&str>, total: Option<i64>) -> Result<()> {
        storage(self.conn.execute(
            "INSERT INTO scheduler_run_usage VALUES(?1,?2,?3)
            ON CONFLICT(run) DO UPDATE SET model=coalesce(excluded.model,model),
            total=CASE WHEN total IS NULL THEN excluded.total WHEN excluded.total IS NULL THEN total
                ELSE max(total,excluded.total) END",
            params![run, model, total],
        ))?;
        Ok(())
    }

    pub fn tokens(&mut self, run: i64, tokens: &TokenDetails) -> Result<()> {
        let details = serde_json::to_string(tokens).map_err(|_| "storage")?;
        let tx = storage(self.conn.transaction())?;
        storage(tx.execute("INSERT INTO scheduler_token_details VALUES(?1,?2,?3)
            ON CONFLICT(run) DO UPDATE SET total=excluded.total,details=CASE WHEN excluded.total>total THEN excluded.details
             ELSE json_patch(details,json_remove(excluded.details,
                CASE WHEN json_extract(excluded.details,'$.inputTokens') IS NULL THEN '$.inputTokens' ELSE '$._' END,
                CASE WHEN json_extract(excluded.details,'$.cachedInputTokens') IS NULL THEN '$.cachedInputTokens' ELSE '$._' END,
                CASE WHEN json_extract(excluded.details,'$.outputTokens') IS NULL THEN '$.outputTokens' ELSE '$._' END,
                CASE WHEN json_extract(excluded.details,'$.reasoningOutputTokens') IS NULL THEN '$.reasoningOutputTokens' ELSE '$._' END))
             END WHERE excluded.total>=total", params![run,tokens.total_tokens,details]))?;
        storage(tx.execute(
            "INSERT INTO scheduler_run_usage VALUES(?1,NULL,?2)
            ON CONFLICT(run) DO UPDATE SET total=max(coalesce(total,0),excluded.total)",
            params![run, tokens.total_tokens],
        ))?;
        storage(tx.commit())
    }

    fn report(&self) -> Result<Option<Report>> {
        let report = storage(self.conn.query_row(
            "SELECT n.night,n.planned,count(*) FILTER(WHERE r.status='completed'),
                count(*) FILTER(WHERE r.status='failed'),count(*) FILTER(WHERE r.status='interrupted'),
                coalesce(sum(coalesce(r.ended_at,?1)-r.started_at),0),count(r.checkpoint),n.stop,
                (SELECT count(*) FROM scheduler_night_jobs j JOIN scheduler_jobs t ON t.id=j.job
                  WHERE t.status IN ('queued','scheduled','waitingForQuota','paused','requiresConfirmation'))
             FROM scheduler_nights n LEFT JOIN scheduler_night_runs nr ON nr.night=n.night
             LEFT JOIN scheduler_runs r ON r.id=nr.run
             WHERE n.night=(SELECT max(night) FROM scheduler_nights) GROUP BY n.night",
            [super::now()], |r| Ok(Report {
                night:r.get(0)?,planned:r.get(1)?,completed:r.get(2)?,errors:r.get(3)?,interrupted:r.get(4)?,
                duration_ms:r.get(5)?,checkpoint_count:r.get(6)?,stop:r.get(7)?,remaining:r.get(8)?,
                models:Vec::new(),token_total:None,comparisons:Vec::new(),
            })
        ).optional())?;
        let Some(mut report) = report else {
            return Ok(None);
        };
        let mut models = storage(self.conn.prepare(
            "SELECT DISTINCT u.model FROM scheduler_run_usage u JOIN scheduler_night_runs r ON r.run=u.run
             WHERE r.night=?1 AND u.model IS NOT NULL ORDER BY u.model"
        ))?;
        report.models =
            storage(storage(models.query_map([report.night], |r| r.get(0)))?.collect())?;
        report.token_total = storage(self.conn.query_row(
            "SELECT sum(u.total) FROM scheduler_run_usage u JOIN scheduler_night_runs r ON r.run=u.run WHERE r.night=?1",
            [report.night], |r| r.get(0),
        ))?;
        let mut changes = storage(self.conn.prepare("SELECT e.comparison FROM scheduler_run_evidence e
            JOIN scheduler_night_runs r ON r.run=e.run WHERE r.night=?1 AND e.comparison IS NOT NULL ORDER BY e.run LIMIT 25"))?;
        report.comparisons = storage(
            storage(changes.query_map([report.night], |r| read_comparison(r, 0)))?
                .collect::<rusqlite::Result<Vec<_>>>(),
        )?
        .into_iter()
        .flatten()
        .collect();
        if report.stop.is_none()
            && Self::night(&self.conn)?
                .current()
                .is_none_or(|window| window.key != report.night)
        {
            report.stop = Some("window_ended".into());
        }
        Ok(Some(report))
    }

    pub fn summary(&self) -> Result<Summary> {
        let settings = Self::read_settings(&self.conn)?;
        let mode = if settings.paused {
            Mode::Paused
        } else if Self::night(&self.conn)?.current().is_some() {
            Mode::Night
        } else if settings.enabled {
            Mode::Automatic
        } else {
            Mode::Manual
        };
        storage(self.conn.query_row(&format!(
            "SELECT count(*) FILTER(WHERE status IN ({PENDING})),count(*) FILTER(WHERE status='running'),count(*) FILTER(WHERE status='completed'),count(*) FILTER(WHERE status IN ('failed','interrupted')) FROM scheduler_jobs"
        ), [], |r| Ok(Summary { status: mode, queued:r.get(0)?,running:r.get(1)?,completed:r.get(2)?,failed:r.get(3)? })))
    }

    pub fn next_task(&self) -> Result<Option<super::NextTask>> {
        storage(self.conn.query_row(
            "SELECT name,scheduled_at FROM scheduler_jobs WHERE status IN ('scheduled','paused')
             AND scheduled_at>?1 ORDER BY scheduled_at,priority DESC,queue_order,id LIMIT 1",
            [super::now()], |r| Ok(super::NextTask { name:r.get(0)?, at:r.get(1)? })
        ).optional())
    }

    pub fn pending_attention(&self) -> Result<(u32, u32)> {
        storage(self.conn.query_row(
            "SELECT count(*) FILTER(WHERE status='waitingForQuota'),
                    count(*) FILTER(WHERE status='requiresConfirmation' AND (automatic=1 OR manual=1)) FROM scheduler_jobs",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ))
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
            access: if r.get(16)? {
                Access::WorkspaceWrite
            } else {
                Access::ReadOnly
            },
            consent_write: false,
            passport: None,
            detach_passport: false,
        },
        status: r.get(14)?,
        updated_at: r.get(15)?,
        passport_attached: r.get(17)?,
        passport_changed: r.get(18)?,
        context_version: None,
    })
}

fn authorization(input: &JobInput, version: i64, hash: &str) -> String {
    let data = serde_json::json!([
        version,
        hash,
        input.project,
        input.tool,
        input.prompt,
        input.access,
        input.checkpoint,
        input.timeout_minutes,
        input.retries,
        input.scheduled_at,
        input.automatic,
        input.dependency,
        input.priority,
        input.queue_order
    ]);
    passport::digest(data.to_string().as_bytes())
}

fn read_comparison(r: &Row<'_>, index: usize) -> rusqlite::Result<Option<RunComparison>> {
    r.get::<_, Option<String>>(index)?
        .map(|value| {
            serde_json::from_str(&value).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    index,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })
        })
        .transpose()
}
