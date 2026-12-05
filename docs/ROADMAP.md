# Roadmap

| Module | Scope |
|---|---|
| Dashboard | Live Windows resource readings and 60-second CPU and RAM charts. Add agent and quota summaries as those modules arrive. |
| AI Task Manager | Track AI jobs and their state. |
| AI TimeMachine | Inspect prior activity and recover supported state. |
| AI Scheduler | Schedule and manage recurring AI jobs. |
| AI Passport | Record model, agent and provider capabilities. |
| AI Doctor | Diagnose configuration, connectivity and resource issues. |
| AI Guild | Manage agents and their collaboration roles. |
| AI Game Mode | Manage resource policies for gaming or other foreground workloads. |
| AI Capture | Capture user-selected context for supported workflows. |
| AI Connect | Required. The telemetry projection is available. Pair via QR on LAN, show agents, resources and limits, add notifications, then add authorized remote control. |
| AI Extensions | Define extension manifests, permissions and lifecycle. |
| Settings | Local preferences for language, theme and telemetry refresh. |

1. Establish the desktop foundation, localization, state events, tooling and initial tests.
2. Implemented SQLite settings, the Windows telemetry service, Dashboard readings and the restricted AI Connect telemetry projection.
3. Implemented the application shell, design tokens, Settings, telemetry charts and navigation placeholders.
4. Add model and agent inventory, job lifecycle and scheduler.
5. Implement AI Connect pairing and read-only monitoring, then add notifications and remote actions.
6. Add remaining modules and test Linux and macOS portability as platform interfaces mature.
