# AI Scheduler

AI Scheduler is a local Windows queue. Register a project through AI TimeMachine, then create a task with its prompt and execution settings. Save it as a draft or add it to the queue. The calendar groups scheduled tasks by date in the PC's local time. An optional predecessor must complete successfully before its dependent task can start.

## Starting tasks

Use **Run now** to request a single run without waiting for the scheduled time. Dependencies, the queue pause, project checks and quota checks still apply. The queue is manual by default. To schedule automatic runs, enable automation and authorize it separately for each task with its chosen project, executor, prompt, schedule and limits. Queue pause holds waiting tasks. Use **Stop managed run** for a running task. The app must remain open for the queue to run.

The worker processes due jobs by priority, ascending queue order and creation order. The default concurrency is one. The maximum is three, with at most one run per registered project. A task may retry service overload at most twice, with a one-minute delay and fresh quota checks. A failed or interrupted task can be retried after desktop confirmation. The scheduler never automatically resumes a turn that may already have run. It clears outstanding manual launch authorizations and marks unfinished runs interrupted on startup.

## Codex execution and approvals

The adapter needs a native Windows x64 Codex executable installed through the standard npm location or available as an executable on an absolute PATH entry. It uses a fresh App Server over stdin/stdout with a new thread for each run. Prompts are JSON data on stdin. The adapter verifies the reported read-only sandbox, approval reviewer and OpenAI provider before issuing a turn. It never approves a server request. An approval request interrupts the managed turn and disables that task's automatic launches. Use Codex directly to handle actions that need write access or approvals.

Timeouts are 1–60 minutes for the executor. A running checkpoint can finish before the app exits. The adapter requests `turn/interrupt` for a known active turn and cleans up its own process tree using a Windows Job Object. Existing VS Code sessions are outside the scheduler. CLI `exec` and `exec resume` are advertised by the installed CLI, and App Server exposes thread and turn operations. Scheduler does not launch through CLI `exec`, resume older turns, run write-enabled tasks or support other provider executors in this release. [Official App Server protocol](https://developers.openai.com/codex/app-server)

## Quota

The desktop shows the observed Codex quota windows, usage, timestamps and the age of the observation. The passive provider monitor supplies this information. A reading older than five minutes or past its indicated reset does not establish capacity. Stale or missing readings require a one-time desktop confirmation. The adapter also checks the active App Server account through `account/rateLimits/read` before sending a prompt. A confirmed denial blocks the turn. No token count is treated as an estimate of subscription entitlement.

## Checkpoints and storage

The task editor defaults to requiring a checkpoint. The worker validates the registered project with TimeMachine and invokes its existing local checkpoint writer before starting Codex. If the check or capture fails, the executor remains idle. The run record links the task, saved checkpoint and the new Codex thread once known. TimeMachine still owns its exclusion and restoration rules.

Additive scheduler schema 1 lives alongside settings in the existing SQLite database. It records jobs, statuses, scheduling options, attempts, errors and bounded final output. The schema has no credential fields. Prompts and final responses are stored as local text, so keep credentials out of prompts and task output. The app limits the queue to 250 jobs and history to ten runs per job. The history page displays the latest 80 runs. Deleting a terminal job also deletes its run history after confirmation. A task that another job depends on must be retained until the dependent job is removed or its dependency is edited.

The optional AI Connect frame field contains only scheduler mode and counts of queued, running, completed and failed or interrupted jobs. Prompts, results, errors, project names, paths, session IDs and task IDs stay outside the mobile contract. The phone cannot change the queue.

## Background and night work

The desktop tray can keep authorized work running after the window is hidden. Night Automation adds a local time window, an explicit allowlist, sequential execution, caps and a morning report. A denied or unknown quota never starts a night task. Wake from sleep and real Codex output require their own verification. [Background automation](BACKGROUND_AUTOMATION.md)
