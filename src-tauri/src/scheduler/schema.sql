CREATE TABLE scheduler_settings (
  id INTEGER PRIMARY KEY CHECK(id=1),
  schema_version INTEGER NOT NULL CHECK(schema_version=1),
  enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
  paused INTEGER NOT NULL CHECK(paused IN (0,1)),
  concurrency INTEGER NOT NULL CHECK(concurrency BETWEEN 1 AND 3),
  last_quota_failure INTEGER
) STRICT;
INSERT INTO scheduler_settings VALUES (1,1,0,0,1,NULL);

CREATE TABLE scheduler_jobs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL, description TEXT NOT NULL, prompt TEXT NOT NULL,
  project TEXT NOT NULL, tool TEXT NOT NULL CHECK(tool='codex'),
  priority INTEGER NOT NULL CHECK(priority BETWEEN 0 AND 2),
  scheduled_at INTEGER, queue_order INTEGER NOT NULL,
  dependency INTEGER REFERENCES scheduler_jobs(id),
  automatic INTEGER NOT NULL CHECK(automatic IN (0,1)),
  checkpoint INTEGER NOT NULL CHECK(checkpoint IN (0,1)),
  retries INTEGER NOT NULL CHECK(retries BETWEEN 0 AND 2),
  timeout_minutes INTEGER NOT NULL CHECK(timeout_minutes BETWEEN 1 AND 60),
  status TEXT NOT NULL CHECK(status IN ('draft','queued','scheduled','waitingForQuota','running','paused','completed','failed','cancelled','interrupted','requiresConfirmation')),
  manual INTEGER NOT NULL DEFAULT 0 CHECK(manual BETWEEN 0 AND 2),
  retry_after INTEGER NOT NULL DEFAULT 0,
  retry_count INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE scheduler_runs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  job INTEGER NOT NULL REFERENCES scheduler_jobs(id),
  status TEXT NOT NULL,
  started_at INTEGER NOT NULL, ended_at INTEGER,
  checkpoint TEXT, session TEXT, result TEXT, error TEXT
) STRICT;
CREATE INDEX scheduler_run_job ON scheduler_runs(job,id DESC);
CREATE UNIQUE INDEX scheduler_one_run_per_job ON scheduler_runs(job) WHERE ended_at IS NULL;
