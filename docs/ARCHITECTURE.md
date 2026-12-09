# Architecture

## Desktop application

React renders the localized application shell in the Tauri WebView. Vite builds the desktop and mobile frontends. A collapsible sidebar uses hash links, preserves native keyboard activation and focuses the page heading when a route changes. Dashboard, AI Task Manager, AI TimeMachine, AI Scheduler, AI Passport, AI Doctor, AI Connect and Settings have functional routes. The remaining routes share a development placeholder.

AI Doctor is lazy-loaded. Its on-demand engine projects typed evidence from shared adapters, validates selected configs and bounds UTF-8 and structured log-tail analysis. One diagnostic operation runs at a time. With consent, direct loopback TCP or bounded Streamable HTTP runs on the existing async runtime. HTTP clients use an exact socket address, a fixed operation set and bounded JSON or POST-scoped SSE replies. Doctor keeps upstream request evidence separate from local MCP availability. SQLite stores bounded typed reports and the read-only mobile feed receives the five-field aggregate of a full run. See [AI Doctor](AI_DOCTOR.md).

The theme collection in `src/themes` shares semantic CSS tokens across desktop and AI Connect. Original is the original dark setting. Light and system-following settings remain available. Tailwind utilities, controls, navigation, previews and charts consume the shared tokens. The mobile browser saves its choice independently in local storage. Container queries adapt the dashboard to the workspace width. Rust owns application state, commands and desktop events.

## Settings

Bundled SQLite stores a single settings row at `<Tauri app_local_data_dir>/settings.sqlite3`. On Windows, this resolves to `%LOCALAPPDATA%\dev.aicontrolcenter.desktop\settings.sqlite3`. Schema 2 extends the list of allowed theme IDs and preserves all version-1 preferences in one transaction. Defaults are English, dark theme and a two-second refresh interval. Supported intervals are 1, 2, 5, 10 and 30 seconds. Settings commands serialize writes, commit before publishing changed state and work off the UI thread.

An unreadable, corrupt or newer-schema database leaves settings read-only at their defaults and shows a notice on Settings. A failed write preserves the last committed settings. The preferences row stores only language, theme and interval. The scheduler uses separate tables in this database.

## Application state events

`get_snapshot`, `set_locale`, `set_setting` and `acc://app/snapshot` use the same settings snapshot.

```json
{ "schemaVersion": 1, "revision": 0, "locale": "en", "theme": "dark", "intervalSeconds": 2, "settingsWritable": true }
```

Rust serializes state updates under a mutex and increments the revision for each actual change. Revisions are scoped to one process session. The frontend subscribes before requesting a snapshot and applies only strictly newer revisions, so a delayed reply, duplicate event or reordered delivery cannot revert its view.

## System telemetry

One Rust worker owns the collectors and their OS handles. It samples immediately, waits on an interruptible channel, and updates its schedule after a successful interval change. The exit handler signals and joins the worker. Each completed measurement replaces the in-memory cache and publishes `acc://system/telemetry` to the main window. The shell maintains one frontend subscription across routes. It listens before calling `get_telemetry`, applies newer revisions and marks interrupted updates as stale. Future local modules can use the same immutable sample through `Monitor::latest`.

Desktop telemetry schema 1 has a session-local monotonic revision, Unix measurement time in milliseconds and typed CPU, memory, GPU, disk, process and OS fields. Bytes and seconds are integers. CPU and GPU load values are percentages. Metrics use `{"status":"available","value":...}` or `{"status":"unavailable"}`. The sampler retains the latest measurement in memory.

The shell keeps at most 61 CPU and RAM points within 60 seconds of the latest measurement. The Dashboard positions each point by its timestamp. Missing values and skipped revisions split the trend lines. Each point records the refresh interval for gap detection when the interval changes. History stays in the WebView's memory during navigation and resets when the app restarts.

### Provider adapters

The existing telemetry worker hands its process sample to the provider registry. Provider scans have their own refresh cadence on that worker. Manual refresh wakes the worker and reuses the latest system sample. Installation discovery is cached. Codex rollout readers keep byte offsets and bounded per-file state in memory.

`get_providers` reads the cached schema-1 snapshot. The shell maintains one subscription to `acc://providers/snapshot` across routes. `ProviderSnapshot::for_mobile()` exposes provider statuses, recorded session counts, aggregated process resources, observed usage and anonymous agent trees. Models are restricted to recognized public identifiers. Session identifiers, project names, custom roles, paths and call payloads stay on the desktop. [Provider adapters](PROVIDER_ADAPTERS.md)

`sysinfo` provides hardware identity, disk capacity, process and OS information. Windows `GetSystemTimes` and `GlobalMemoryStatusEx` provide host load and RAM. CPU load measures busy time and needs two observations. On Windows hosts with more than 64 logical processors, global load is unavailable to avoid reporting a processor group's load as the whole system. Process RAM counts the working set on Windows. Some protected or newly started processes have unavailable values. Local volumes are rediscovered every 30 seconds.

The Windows GPU adapter matches DXGI adapter LUIDs to Windows performance counters and uses the busiest engine for load. Dedicated capacity comes from DXGI and system-wide dedicated usage comes from Windows counters. Driver and session support determine metric availability. DXGI can report multiple logical adapters with the same model name. Shared graphics memory is outside these VRAM fields. Non-Windows GPU readings are currently unavailable. Production assets run inside WebView2, while Vite's development server binds to loopback.

## AI Connect

The existing monitor publishes its completed system and provider samples to the AI Connect service while the LAN listener is running. The server combines the versioned privacy projections into one immutable schema-1 frame. A Tokio watch channel holds the latest encoded frame, so all clients share one source and slow streams can skip readings. Each server run has a new instance identifier and its own monotonic revision. The bounded event history contains evidence from provider transitions and reported lifecycle events for that run.

The local server binds one selected IPv4 address and embeds a separate Vite bundle for smartphones. Axum serves pairing and snapshots over HTTP, and SSE carries an initial frame, subsequent revisions and heartbeats. SQLite holds the preferred interface and port plus device metadata. Invitations and authorization are transient and stay in Rust memory as digests. Native exit stops the listener and drains the connection tasks. [AI Connect design and threat model](AI_CONNECT.md)

## AI TimeMachine

The desktop registers local Windows folders and stores checkpoint metadata in a separate SQLite database and file bytes in a SHA-256 object store under the Tauri application data directory. A single writer serializes checkpoint and restore work. The monitor can publish recent local Codex activity to a bounded queue. Project paths used for matching stay inside Rust. [Protection scope and recovery](AI_TIMEMACHINE.md)

## AI Scheduler

One worker owns scheduling and coordinates transactions and bounded managed executions. The store uses a process-lifetime lock and a unique partial index for open runs. A startup recovery transaction marks running work as interrupted. The executor boundary receives a registered project lease. Checkpoints and post-write comparisons use the existing TimeMachine writer and comparison API. The Codex adapter checks the effective sandbox and active quota before sending a turn and binds streamed evidence to its own thread and turn. Dashboard and AI Connect receive the same counts-only summary. [Scheduler design and operation](AI_SCHEDULER.md)

The same worker evaluates night eligibility under the queue transaction. Explicit task approval, attempt counters, time budget and terminal reasons persist independently of normal window state. Windows desktop integration uses Tauri's tray, single-instance, autostart and notification interfaces. Notification history and preferences use additive SQLite tables with bounded retention. Backend events publish generic notice codes and the LAN feed carries a separate allowlisted projection. [Background automation](BACKGROUND_AUTOMATION.md) · [Notifications](NOTIFICATIONS.md)

## AI Passport

AI Passport uses additive tables in the existing settings SQLite database. The native command boundary resolves the registered project through AI TimeMachine. Entries and presets use project-scoped queries and keys. SQLite FTS5 indexes titles, content and tags through same-transaction triggers. Search returns at most 24 records per page. Import reads a bounded file after a native picker and uses existing Windows identity and reparse-point checks. The module does its work on request, off the UI thread.

A project stamp and SHA-256 digest identify the exact reviewed context. Approved versions reference project-scoped content-addressed bodies, with byte ranges for included entries and foreign-key protection for Scheduler links. Scheduler checks the passport stamp at queue claim and verifies the exact body and job fingerprint in a SQLite read snapshot before `turn/start`. Editing or archiving a passport or its memory invalidates outstanding approvals. Desktop lists load summaries and fetch bodies on demand. TimeMachine provides local checkpoint references, and the existing AI Connect feed carries only the typed Passport count projection. [Passport design](AI_PASSPORT.md)

### Windows shutdown diagnostic

The isolated Windows release build logged Win32 error 1412 when Chromium tried to unregister `Chrome_WidgetWin_0` during window exit. Windows reports this code while the class still has windows. In a release test after Passport and paired loopback monitoring had been exercised, the app exited with code 0, all seven tracked processes disappeared, and reopening preserved the approved context and task state. SQLite integrity checking passed. This observation covers the tested shutdown path. The message remains enabled for diagnostics. [Windows error codes](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1300-1699-) · [Chromium window class cleanup](https://chromium.googlesource.com/chromium/src/+/main/ui/gfx/win/window_impl.cc)
