# Roadmap

| Module | Scope |
|---|---|
| Dashboard | Live Windows resource readings, 60-second CPU and RAM charts, and status summaries for AI tools and AI Connect. |
| AI Task Manager | Passive tool discovery, Codex session and task metadata, resources and observed usage. |
| AI TimeMachine | Local checkpoints, file comparisons, protective snapshots and journaled restore. Optional checkpoints on observed Codex activity. |
| AI Scheduler | Schedule and manage recurring AI jobs. |
| AI Passport | Record model, agent and provider capabilities. |
| AI Doctor | Diagnose configuration, connectivity and resource issues. |
| AI Guild | Manage agents and their collaboration roles. |
| AI Game Mode | Manage resource policies for gaming or other foreground workloads. |
| AI Capture | Capture user-selected context for supported workflows. |
| AI Connect | QR pairing and read-only LAN monitoring for resources, AI tools, sessions, agents and observed limits. Planned work includes trusted HTTPS, notifications and explicitly authorized remote actions. |
| AI Extensions | Define extension manifests, permissions and lifecycle. |
| Settings | Local preferences for language, theme and telemetry refresh. |

1. Establish the desktop foundation, localization, state events, tooling and initial tests.
2. Implemented SQLite settings, the Windows telemetry service, Dashboard readings and the restricted AI Connect telemetry projection.
3. Implemented the application shell, design tokens, Settings, telemetry charts and navigation placeholders.
4. Implemented the passive AI Task Manager, Codex rollout observation, provider adapters and restricted mobile provider telemetry.
5. Implemented AI Connect pairing, read-only browser monitoring, and a mobile app shell prepared for secure-context installation.
6. Implement AI TimeMachine and verify safe restoration on Windows.
7. Add model and agent inventory workflows and scheduling. Extend AI Connect with trusted HTTPS and notifications.
8. Add remaining modules and test Linux and macOS portability. Scope remote actions for encrypted connections with explicit permissions and auditing.
