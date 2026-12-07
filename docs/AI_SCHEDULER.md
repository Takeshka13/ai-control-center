# AI Scheduler

AI Scheduler is a local Windows queue. Register a project through AI TimeMachine, then create a task with its prompt and execution settings. Save it as a draft or add it to the queue. The calendar groups scheduled tasks by date in the PC's local time. An optional predecessor must complete successfully before its dependent task can start.

## Starting tasks

Use **Run now** to request a single run without waiting for the scheduled time. Dependencies, the queue pause, project checks and quota checks still apply. The queue is manual by default. To schedule automatic runs, enable automation and authorize it separately for each task with its chosen project, executor, prompt, schedule and limits. Queue pause holds waiting tasks. Use **Stop managed run** for a running task. The app must remain open for the queue to run.

The worker processes due jobs by priority, ascending queue order and creation order. The default concurrency is one. The maximum is three, with at most one run per registered project. A task may retry service overload at most twice, with a one-minute delay and fresh quota checks. A failed or interrupted task can be retried after desktop confirmation. The scheduler never automatically resumes a turn that may already have run. It clears outstanding manual launch authorizations and marks unfinished runs interrupted on startup.

## Codex execution and approvals

The adapter needs a native Windows x64 Codex executable installed through the standard npm location or available on an absolute PATH entry. Each attempt creates a new App Server process and thread. The adapter sends the prompt as JSON over stdin and tracks thread and turn IDs, completion notifications, final text and observed token counters.

Read-only is the default. Workspace Write requires explicit task authorization, a registered workspace, zero retries and a committed TimeMachine checkpoint. Manual launches ask again before writing. The adapter verifies the reported workspace policy against the selected project, rejects additional write roots or temporary-directory grants, and requires restricted network access. The task is instructed to leave Git publishing alone. When the expected policy cannot be established, the adapter stops before sending the prompt.

The approval policy is independent of file access. This client cancels supported, scoped approval requests and stops the managed turn. The run history records the reason. Timeouts are 1–60 minutes. A running checkpoint can finish before the app exits. The adapter calls `turn/interrupt` for a known active turn and cleans up its own process tree using a Windows Job Object. Existing VS Code sessions and previously created Codex threads stay outside Scheduler control. [Official App Server protocol](https://developers.openai.com/codex/app-server)

## Quota

The desktop shows the observed Codex quota windows, usage, timestamps and observation age. A passive reading older than five minutes or past its indicated reset does not establish capacity. Before sending a prompt, the adapter checks the active account through `account/rateLimits/read`. Workspace Write and unattended runs require current usage windows and a confirmed positive allowance. A manual read-only request may grant one-time consent when quota is unknown. A confirmed denial blocks either mode.

## Checkpoints and storage

The worker validates the registered project and uses the existing checkpoint writer before opening Codex when a snapshot is required. Failed capture blocks execution. A successful Workspace Write run compares its checkpoint with the current project through TimeMachine. Run History and the morning report show added, modified and deleted paths, with a bounded preview and a link to the full comparison. Restore still requires explicit approval in TimeMachine.

Additive scheduler schema 1 lives alongside settings in the existing SQLite database. It records jobs, statuses, scheduling options, attempts, errors and bounded final output. The schema has no credential fields. Prompts and final responses are stored as local text, so keep credentials out of prompts and task output. The app limits the queue to 250 jobs and history to ten runs per job. The history page displays the latest 80 runs. Deleting a terminal job also deletes its run history after confirmation. A task that another job depends on must be retained until the dependent job is removed or its dependency is edited.

The optional AI Connect frame field contains only scheduler mode and counts of queued, running, completed and failed or interrupted jobs. Prompts, results, errors, project names, paths, session IDs and task IDs stay outside the mobile contract. The phone cannot change the queue.

## Background and night work

The desktop tray can keep authorized work running after the window is hidden. Night Automation uses a local time window, an explicit allowlist, sequential execution and a morning report. A denied or unknown quota never starts a night task. [Background automation](BACKGROUND_AUTOMATION.md)

## Windows validation

Codex CLI 0.169.0 completed two authorized turns on a disposable project. Both test sessions recorded `gpt-6.2-sol` in Codex metadata. The read-only turn returned the expected control string and left both original files unchanged. The write turn created only `result.txt` with the exact bytes `ACC_SCHEDULER_OK`. The latter run linked its committed checkpoint to a comparison showing one added file. Separate no-inference probes confirmed read-only write denial, workspace write allowance and write denial in a sibling folder.

## AI Passport attachments

Choose a registered project with an active passport, select a context preset, review the exact package and explicitly approve sending it to Codex. Saving a job links an immutable context version and binds its hash to the project, tool, prompt, file access, checkpoint policy and execution parameters. Scheduler validates this binding and reads the exact bytes in one SQLite snapshot immediately before dispatch. Changed or archived passports and memory invalidate approval. Edit the job to compare old and new content, review a fresh package or explicitly remove the attachment. Editing a task clears any saved night authorization for that task. Sandbox, approval, quota and TimeMachine policies continue to apply.

Existing attachments from the initial Passport implementation require fresh review after migration because their legacy records have no immutable version manifest or job fingerprint. Jobs and execution history remain available for review. Selecting a historical version never reauthorizes a task.

**Create Scheduler task** in Passport opens an unsaved task editor with the project, goal and suggested context. The editor rebuilds the preview and asks for its own consent to send the context. Saving a draft leaves execution and automation disabled. An accepted source update changes the passport revision and invalidates earlier approvals. Completed results can be edited before saving them as private memory.

Run details show observed cumulative counters from the fresh managed Codex thread, where available. Each thread contains one managed turn. Repeated totals are coalesced, and cached input and reasoning output are displayed as reported subsets. These are usage observations, not quota or billing data. A run result can be saved manually as a private memory entry that needs review.
