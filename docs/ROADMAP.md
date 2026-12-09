# Roadmap

| Module | Scope |
|---|---|
| Dashboard | Live Windows resource readings, 60-second CPU and RAM charts, and status summaries for AI tools, AI Scheduler and AI Connect. |
| AI Task Manager | Passive tool discovery, Codex session and task metadata, resources and observed usage. |
| AI TimeMachine | Local checkpoints, file comparisons, protective snapshots and journaled restore. Optional checkpoints on observed Codex activity. |
| AI Scheduler | Local persistent queue, calendar and managed Codex turns in read-only or explicitly authorized workspace-write mode. Additional executors, recurring schedules and interactive elevation are future work. |
| AI Passport | Project passports, searchable local memory, import and portable context, handoff and explicit Scheduler attachments. |
| AI Doctor | On-demand tool and module diagnostics, passive MCP configuration checks, consented loopback TCP probes, classified log tails and reviewed local reports. |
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
7. Prepared v0.1.0 release candidate, integrated the official branding and corrected mobile device revocation.
8. Added AI Scheduler and the persistent queue for v0.2.0 development.
   - 8.2 adds Windows background operation, notification history, night scheduling and reporting. Authenticated real Codex completion remains a release gate.
   - 8.3 verifies both Codex access modes on disposable files and prepares an unsigned local v0.2.0 release candidate.
9. Implemented project passports and portable context for v0.3.0 development.
   - 9.1 adds immutable context history and comparisons, hardened Scheduler attachments, TimeMachine checkpoint links and privacy-filtered mobile counts for the local candidate.
   - 9.2 adds a simple Passport overview, guided setup, on-demand source refresh, local context suggestions and direct handoff to the Scheduler draft editor.
10. Added AI Doctor for v0.4.0. Stage 10.1 adds consented Streamable HTTP discovery, with stateless 2026-07-28 and compatible 2025 initialization, and improves the log and FreeLLMAPI diagnosis flows. Additional transports and platforms remain future coverage.
11. Future work includes trusted HTTPS for AI Connect, the remaining modules and Linux and macOS portability testing.
