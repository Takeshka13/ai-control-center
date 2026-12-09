
<div align="center">

<img src="docs/media/github-banner.png" alt="AI Control Center" width="100%">

# AI Control Center

**PowerToys for the AI Era.**

Monitor your agents. Connect your phone. Protect your projects.

[![Release](https://img.shields.io/github/v/release/Takeshka13/ai-control-center?include_prereleases&style=for-the-badge&color=C200FB)](https://github.com/Takeshka13/ai-control-center/releases)
[![License](https://img.shields.io/badge/License-MIT-C200FB?style=for-the-badge)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-x64-303034?style=for-the-badge&logo=windows)](docs/INSTALLATION.md)
[![Stars](https://img.shields.io/github/stars/Takeshka13/ai-control-center?style=for-the-badge&color=C200FB)](https://github.com/Takeshka13/ai-control-center/stargazers)

[![Download](https://img.shields.io/badge/Download_for_Windows-C200FB?style=for-the-badge)](https://github.com/Takeshka13/ai-control-center/releases)

[English](README.md) · [Русский](README.ru.md) · [Documentation](docs/ARCHITECTURE.md) · [Report a bug](https://github.com/Takeshka13/ai-control-center/issues)

</div>

---

## Your entire AI workflow. One control center.

AI Control Center is a free, open-source, local-first desktop application for monitoring AI tools, tracking agent activity, connecting your smartphone and protecting your projects.

Built for developers, AI enthusiasts and anyone working with AI-powered tools.

AI Control Center itself requires no account or mandatory cloud service. Monitoring and snapshots are local; supported AI tools may require their own accounts. Optional AI Connect shares a limited telemetry feed over the local network.

## Features

| Module | Description | Status |
|---|---|---|
| Dashboard | Real-time CPU, RAM, GPU and VRAM monitoring | Available |
| AI Task Manager | Codex sessions, agents, tokens and quota monitoring | Available |
| AI Connect | Live monitoring from your smartphone | Available |
| AI TimeMachine | Project snapshots, file comparison and recovery | Available |
| AI Themes | 14 appearance options | Available |
| AI Scheduler | Managed Codex execution, queue, calendar and night automation | v0.2.0 RC |
| Background automation | System tray, startup, notifications and morning reports | v0.2.0 RC |
| AI Passport | Guided project memory, context selection and handoff | v0.3.0 RC |
| AI Doctor | Local diagnostics, MCP checks and reviewed reports | v0.4.0 RC |
| AI Guild | Visual AI agent workspace | Planned |
| AI Game Mode | System resource management | Planned |
| AI Capture | Screen context for AI assistants | Planned |
| AI Extensions | Community-powered extension system | Planned |

## Screenshots

### New in v0.4.0 — AI Doctor

[![AI tool diagnostics](docs/media/02-ai-tools.png)](docs/media/02-ai-tools.png)

| MCP protocol discovery | Provider errors |
|:---:|:---:|
| [![MCP protocol discovery](docs/media/03-mcp-diagnostics.png)](docs/media/03-mcp-diagnostics.png) | [![Provider errors](docs/media/04-freellmapi-diagnostics.png)](docs/media/04-freellmapi-diagnostics.png) |

| Log findings | Resource snapshot |
|:---:|:---:|
| [![Log findings](docs/media/05-log-analysis.png)](docs/media/05-log-analysis.png) | [![Resource snapshot](docs/media/06-performance.png)](docs/media/06-performance.png) |

| Reviewed JSON report | Russian interface |
|:---:|:---:|
| [![Reviewed JSON report](docs/media/07-diagnostic-report.png)](docs/media/07-diagnostic-report.png) | [![Russian interface](docs/media/08-doctor-ru.png)](docs/media/08-doctor-ru.png) |

<details>
<summary>Initial overview and mobile summary</summary>

[![Initial overview](docs/media/01-doctor-overview.png)](docs/media/01-doctor-overview.png)

<img src="docs/media/09-mobile-doctor.png" width="260" alt="Mobile summary">

</details>

*Actual Windows RC1 screenshots from acceptance testing, including synthetic diagnostic events. A successful local MCP check does not establish upstream model availability.*

### New in v0.3.0 — Smart AI Passport

[![Smart AI Passport](docs/media/01-passport-home.png)](docs/media/01-passport-home.png)

| Guided setup | Document refresh |
|:---:|:---:|
| [![Guided setup](docs/media/02-onboarding.png)](docs/media/02-onboarding.png) | [![Document refresh](docs/media/03-memory-refresh.png)](docs/media/03-memory-refresh.png) |

| New AI session | Context preview |
|:---:|:---:|
| [![New AI session](docs/media/04-new-session.png)](docs/media/04-new-session.png) | [![Context preview](docs/media/05-context-preview.png)](docs/media/05-context-preview.png) |

| Scheduler draft | Agent handoff |
|:---:|:---:|
| [![Scheduler draft](docs/media/06-scheduler-draft.png)](docs/media/06-scheduler-draft.png) | [![Agent handoff](docs/media/07-handoff.png)](docs/media/07-handoff.png) |

<details>
<summary>Russian interface and advanced tools</summary>

[![Russian interface](docs/media/08-passport-ru.png)](docs/media/08-passport-ru.png)

| Context version comparison | Mobile overview |
|:---:|:---:|
| [![Context comparison](docs/media/05-comparison.png)](docs/media/05-comparison.png) | <img src="docs/media/08-mobile-overview.png" width="260" alt="Mobile Passport overview"> |

Advanced tools shown with earlier RC1 QA data.
</details>

*Actual Windows RC2 screenshots with a synthetic demonstration project.*

### New in v0.2.0 — Scheduler & background automation

[![AI Scheduler](docs/media/01-scheduler.png)](docs/media/01-scheduler.png)

| Real Codex execution history | Notification Center |
|:---:|:---:|
| [![Completed Codex runs](docs/media/02-run-history.png)](docs/media/02-run-history.png) | [![Notifications](docs/media/03-notifications.png)](docs/media/03-notifications.png) |
| Verified Read-only and Workspace Write runs | Local event history and notification controls |

| Morning report (QA example) | Windows system tray |
|:---:|:---:|
| [![Morning report with test data](docs/media/04-morning-report-qa.png)](docs/media/04-morning-report-qa.png) | [<img src="docs/media/05-system-tray.png" alt="System tray menu" width="222">](docs/media/05-system-tray.png) |
| Test report with a synthetic date | Background access and queue controls |

*Screenshots from v0.2.0 development and acceptance testing. The morning report uses QA data; session identifiers have been hidden.*

### Core workspace — v0.1.0

### Dashboard — live system monitoring

[![AI Control Center Dashboard](docs/media/01-dashboard.png)](docs/media/01-dashboard.png)

| AI Task Manager | AI Connect |
|:---:|:---:|
| [![AI Task Manager](docs/media/02-task-manager.png)](docs/media/02-task-manager.png) | [![AI Connect](docs/media/03-ai-connect.png)](docs/media/03-ai-connect.png) |
| Monitor AI tools and recorded sessions | Set up local phone monitoring |

| AI TimeMachine | Appearance |
|:---:|:---:|
| [![AI TimeMachine](docs/media/04-time-machine.png)](docs/media/04-time-machine.png) | [![Theme collection](docs/media/05-themes.png)](docs/media/05-themes.png) |
| Configure project checkpoints | Choose from 14 appearance options |

*Actual Windows v0.1.0 screenshots. Select an image to view it at full size.*

## Dashboard

Monitor your computer in real time.

- CPU, RAM, GPU and VRAM usage.
- CPU and RAM history charts.
- System information.
- Configurable refresh interval.
- AI tool activity overview.

Hardware metric availability depends on the system and supported adapters.

## AI Task Manager

Understand what your AI tools are actually doing.

- Detect installed and running AI tools.
- Monitor supported Codex sessions.
- View observed task activity.
- Track input, output and cached tokens.
- Monitor available quota information.
- Discover recorded agent relationships.
- View available FreeLLMAPI activity.

Passive monitoring does not require additional AI inference requests.

[Supported providers and limitations](docs/PROVIDER_ADAPTERS.md)

## AI Connect

Turn your smartphone into a dedicated AI monitoring dashboard.

- QR-code device pairing.
- Real-time system telemetry.
- AI tool and agent activity.
- Available token and quota information.
- Fullscreen monitoring mode.
- Automatic reconnection.
- Independent appearance settings.
- Device access revocation.

No separate mobile application is required for browser-based monitoring.

> AI Connect currently uses experimental unencrypted HTTP over a local network. It is disabled by default and supports read-only monitoring. Use it only on a trusted network.

[Connection guide and security](docs/AI_CONNECT.md)

## AI TimeMachine

Protect your projects from unexpected AI-generated changes.

- Local project checkpoints.
- Support for projects with and without Git.
- Content deduplication using SHA-256.
- File comparison and text diffs.
- Individual file and project recovery.
- Automatic safety checkpoint before restoration.
- Configurable file exclusions.
- Optional snapshots triggered by observed Codex activity.

Automatic activity-based checkpoints are not guaranteed to precede the first file modification. Create a manual checkpoint before starting an agent when an exact baseline is required.

[Protection scope and recovery](docs/AI_TIMEMACHINE.md)

## AI Scheduler — new in v0.2.0

Schedule and run authorized Codex tasks without keeping the main window visible.

- Persistent task queue, drafts, priorities, dependencies, calendar and run history.
- Separate managed Codex sessions in Read-only or explicitly authorized Workspace Write mode.
- Mandatory TimeMachine checkpoint before writing; post-run file comparison and manual recovery.
- Observed quota checks, bounded retries, cancellation and timeouts.
- Opt-in night automation with an approved task list, execution limits and Markdown morning reports.

Codex CLI 0.169.0 successfully completed live read-only and workspace-write tests on a disposable project. Requests for additional permissions stop the managed run; interactive privilege escalation is not supported. Automated work waits when available quota cannot be confirmed. Codex requires its own compatible installation and account access.

[Scheduler documentation](docs/AI_SCHEDULER.md)

## Background automation & notifications

- Windows system tray, single-instance window restoration and optional launch at sign-in.
- Opt-in background operation and local notification history with filters.
- Windows notification delivery preferences, quiet hours and Do Not Disturb.
- Read-only event summaries for paired phones via AI Connect.

The PC must remain awake and the application must be running for scheduled work. Automatic execution and startup are opt-in. The mobile connection cannot approve or execute tasks.

[Background automation](docs/BACKGROUND_AUTOMATION.md) · [Notifications](docs/NOTIFICATIONS.md)

## AI Passport — new in v0.3.0

Keep project knowledge ready when you switch AI assistants or start a new session.

1. Choose a project folder and review the suggested documentation and metadata.
2. Build local project memory from approved documents and your own notes.
3. Choose an AI tool and describe the next task. Passport suggests relevant records locally, explains its selection and previews the exact context.
4. Approve and copy or save the package for a new Codex, Claude Code or other assistant session, or attach it to a Scheduler draft.

Refresh changed documents on demand, compare context versions, prepare handoffs and link TimeMachine checkpoints. Existing advanced memory tools remain available. Scheduler checks approved context before execution and requires fresh approval after changes.

Imports start private. Only approved shareable current records enter exported memory. Export to an external session is manual; no new model requests are required to prepare context. SQLite has no application-level encryption, secret checks are heuristic and token estimates are approximate.

[Quick start (Russian)](docs/AI_PASSPORT_QUICK_START.md) · [AI Passport](docs/AI_PASSPORT.md) · [Context formats](docs/AI_CONTEXT_FORMAT.md)

## AI Doctor — new in v0.4.0

Find out what is failing and what to try next without spending inference tokens on basic diagnostics.

- On-demand local checks for AI tools, providers and AI Control Center modules, with observed findings, possible causes and suggested actions.
- Passive MCP configuration inspection; separately approved loopback HTTP reachability and Streamable HTTP protocol discovery. Four protocol revisions tested with local fixtures; catalog discovery covers the first page, not tool execution.
- Bounded analysis of selected logs, filters, grouped findings and local diagnostic history.
- Resource snapshots including WebView2, reviewed Markdown and JSON export, and private diagnostic entries in AI Passport.
- Anonymous read-only summary on paired phones after a full check.

Active protocol discovery is restricted to supported local HTTP endpoints. No automatic stdio launch, tool calls, or configuration repairs. Provider connectivity and model response usefulness are separate questions. Reports are local and require review before export.

[Quick start](docs/AI_DOCTOR_QUICK_START.md) · [AI Doctor](docs/AI_DOCTOR.md) · [Diagnostic rules](docs/DIAGNOSTIC_RULES.md)

## Make it yours

Choose from 14 appearance options:

- Original
- Light
- Electric Night
- Burgundy
- Cyberpunk
- Deep Ocean
- Emerald
- Inferno
- Midnight Blue
- Sakura
- Arctic
- Matcha
- Porcelain
- System

Includes English and Russian localization, collapsible navigation and persistent settings.

## Performance

Designed to stay lightweight while monitoring your AI workflow.

The v0.4.0 RC1 tray observation collected 60 min 12 s excluding four gaps, before final Doctor wording edits. Average host CPU was 0.296%; average private resident RAM was 156.10 MB (204.87 MB peak), including WebView2. The 150 MB memory target was exceeded. Uninterrupted testing of the final candidate remains pending.

The v0.3.0 RC2 short tray sample (15–19 s per scenario) averaged 0.34% host CPU and 147.59 MB private resident memory (150.21 MB peak), including WebView2. Long-duration memory stability on RC2 remains unconfirmed.

A 15 min 35 s tray test of the preceding v0.2.0 development build averaged 0.196% host CPU and 130 MB private resident memory (159.34 MB peak), including WebView2. This was not a long-duration test of the final candidate. The historical v0.1.0 measurements are below.

<div align="center">

| Background CPU | Private resident RAM | NSIS installer |
|:---:|:---:|:---:|
| **~0.31%** | **~122 MB** | **4.77 MB** |

</div>

Earlier release-candidate benchmarks were measured on an AMD Ryzen 5 4500U system with 16 GB of RAM over 45-second intervals, including WebView2 child processes.

Total working set was approximately 421 MB in minimized mode and may include shared memory pages. Snapshot creation and file comparison require additional resources.

Actual performance depends on your hardware and workload. Long-duration memory testing remains pending.

## Installation

### Windows 10 / 11 x64

Download the available Windows preview from the [Releases page](https://github.com/Takeshka13/ai-control-center/releases).

[v0.4.0 RC1 notes and SHA-256 checksums](docs/RELEASE_v0.4.0.md) · [v0.3.0 RC2 notes and SHA-256 checksums](docs/RELEASE_v0.3.0.md) · [v0.2.0 release candidate notes](docs/RELEASE_v0.2.0.md) · [v0.1.0 release notes and SHA-256 checksums](docs/RELEASE_v0.1.0.md).

The main branch contains the v0.4.0 RC1 candidate. Check Releases for published installers; source availability does not imply a binary release has been published.

| Package | Description |
|---|---|
| Setup EXE | Recommended installer for most users |
| MSI | Windows Installer package |
| Standalone EXE | Run without installation |

Microsoft Edge WebView2 Runtime is required.

Release executables are currently unsigned. Full installation and removal testing on clean Windows systems remains pending.

[Installation guide and known limitations](docs/INSTALLATION.md)

## Technology stack

<div align="center">

![Rust](https://img.shields.io/badge/Rust-101012?style=for-the-badge&logo=rust&logoColor=white)
![Tauri](https://img.shields.io/badge/Tauri_2-101012?style=for-the-badge&logo=tauri)
![React](https://img.shields.io/badge/React-101012?style=for-the-badge&logo=react)
![TypeScript](https://img.shields.io/badge/TypeScript-101012?style=for-the-badge&logo=typescript)
![SQLite](https://img.shields.io/badge/SQLite-101012?style=for-the-badge&logo=sqlite)
![Vite](https://img.shields.io/badge/Vite-101012?style=for-the-badge&logo=vite)

</div>

## Roadmap

- [x] Application foundation
- [x] System telemetry
- [x] Application design system
- [x] AI Task Manager
- [x] AI Connect
- [x] Theme collection
- [x] AI TimeMachine
- [x] First release candidate
- [x] AI Scheduler (v0.2.0 candidate)
- [x] Background automation and notifications (v0.2.0 candidate)
- [x] AI Passport (v0.3.0 RC2)
- [x] AI Doctor (v0.4.0 RC1)
- [ ] AI Guild
- [ ] AI Game Mode
- [ ] AI Capture
- [ ] Secure remote monitoring and control
- [ ] Custom themes and community extensions
- [ ] Linux and macOS support

[Full development roadmap](docs/ROADMAP.md)

## Development

### Requirements

- Node.js 22.13+ (22.x, 24.x or 26.x)
- Stable Rust MSVC toolchain
- Rustfmt and Clippy
- Visual Studio C++ x64 toolchain
- Windows SDK
- WebView2 Runtime

### Getting started

```powershell
git clone https://github.com/Takeshka13/ai-control-center.git
cd ai-control-center
npm ci
npm run tauri dev
```

Reopen your terminal after installing Rust so that Cargo is available on PATH.

In VS Code, install the workspace's recommended extensions and select **AI Control Center — Rust** in **Run and Debug**.

F5 starts Vite, builds the Rust binary and opens the application in CodeLLDB.

After debugging, use **Tasks: Terminate Task** to stop **Vite: start** before running the Tauri CLI in another terminal.

Use WebView DevTools in debug builds to inspect the React UI.

### Build

```powershell
npm run tauri build
```

### Checks

```powershell
npm run typecheck
npm run lint
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
npm run tauri info
```

The v0.1.0 release candidate passed 63 automated tests; the v0.2.0 candidate passed 97 local automated tests. The v0.3.0 RC2 candidate passed 121 local automated tests; Windows CI passed for its develop push, pull request and tag. The v0.4.0 RC1 candidate passed 138 local automated tests according to the development report; Windows CI passed for its develop push, pull request and tag.

## Documentation

| Document | Link |
|---|---|
| Architecture | [ARCHITECTURE.md](docs/ARCHITECTURE.md) |
| Installation | [INSTALLATION.md](docs/INSTALLATION.md) |
| Provider adapters | [PROVIDER_ADAPTERS.md](docs/PROVIDER_ADAPTERS.md) |
| AI Connect | [AI_CONNECT.md](docs/AI_CONNECT.md) |
| AI TimeMachine | [AI_TIMEMACHINE.md](docs/AI_TIMEMACHINE.md) |
| AI Scheduler | [AI_SCHEDULER.md](docs/AI_SCHEDULER.md) |
| Background automation | [BACKGROUND_AUTOMATION.md](docs/BACKGROUND_AUTOMATION.md) |
| Notifications | [NOTIFICATIONS.md](docs/NOTIFICATIONS.md) |
| AI Passport | [AI_PASSPORT.md](docs/AI_PASSPORT.md) |
| Passport quick start | [AI_PASSPORT_QUICK_START.md](docs/AI_PASSPORT_QUICK_START.md) |
| Context formats | [AI_CONTEXT_FORMAT.md](docs/AI_CONTEXT_FORMAT.md) |
| AI Doctor | [AI_DOCTOR.md](docs/AI_DOCTOR.md) |
| Doctor quick start | [AI_DOCTOR_QUICK_START.md](docs/AI_DOCTOR_QUICK_START.md) |
| Diagnostic rules | [DIAGNOSTIC_RULES.md](docs/DIAGNOSTIC_RULES.md) |
| Roadmap | [ROADMAP.md](docs/ROADMAP.md) |
| AI development team | [AI_TEAM.md](docs/AI_TEAM.md) |
| Agent instructions | [AGENTS.md](AGENTS.md) |
| Changelog | [CHANGELOG.md](CHANGELOG.md) |
| Security | [SECURITY.md](SECURITY.md) |

## Contributing

Contributions are welcome!

You can help by reporting bugs, suggesting features, improving documentation, creating translations or contributing code.

Please read the [contribution guidelines](CONTRIBUTING.md) before submitting a pull request.

## License

AI Control Center is released under the [MIT License](LICENSE).

[Inter font license](public/licenses/Inter-OFL.txt)

---

<div align="center">

<img src="branding/acc-icon.png" width="72" alt="AI Control Center">

### PowerToys for the AI Era.

If AI Control Center makes your workflow better, consider giving the project a star.

**Built for the AI community.**

[![Star on GitHub](https://img.shields.io/badge/Star_on_GitHub-C200FB?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Takeshka13/ai-control-center)

</div>
