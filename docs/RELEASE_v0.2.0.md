# AI Control Center v0.2.0 — Scheduler & Background Automation

**Release candidate:** v0.2.0-rc.1  
**Build source commit:** `6a52664b8d6d71b1f26501104c39185d6662b82b`

[Available releases](https://github.com/Takeshka13/ai-control-center/releases) · [Changes](../CHANGELOG.md)

## What's new

- Persistent AI Scheduler with task queue, dependencies, priorities, calendar and run history.
- Real Codex execution in Read-only and explicitly authorized Workspace Write modes, with workspace-policy checks and mandatory TimeMachine snapshots before writing.
- Post-run file comparisons, quota-aware scheduling, bounded retries, cancellation and timeouts.
- Windows system tray, single-instance restoration and opt-in startup.
- Notification Center, Windows delivery preferences, quiet hours and Do Not Disturb.
- Opt-in night automation with approved tasks, execution limits and Markdown morning reports.
- Read-only mobile event summaries.
- Consistent localized decimal memory and file-size displays.

## Validation

97 local automated tests passed. Windows GitHub Actions passed for the candidate push and the pull request. Two live Codex CLI 0.169.0 tasks completed on a disposable project: reading without file changes, and writing one expected file with a linked checkpoint. Separate sandbox probes confirmed the tested read-only and workspace restrictions. Requests for extra permissions stop the run.

## Windows x64 packages

| Package | Approximate size (MB) |
|---|---:|
| Standalone EXE | 18.90 |
| NSIS setup | 5.22 |
| MSI | 7.61 |

Sizes are from the locally built candidate, rounded to decimal MB. The original build manifest must be compared with the SHA-256 digests of the uploaded release assets before publishing. See Releases for actual availability.

## Known limitations

- Unsigned executables; Microsoft Edge WebView2 Runtime is required.
- Interactive approval of additional Codex permissions is not supported.
- Automatic execution and startup are disabled until authorized. Scheduled work needs the application running and the PC awake.
- AI Connect uses opt-in unencrypted LAN HTTP and is read-only.
- Windows notification history delivery was observed. Banner, sound and suppression behavior have not been independently confirmed here.
- The reported 15-minute tray benchmark was on the preceding build; longer memory testing on the final candidate remains advisable.
- Full clean-system installation/removal validation has not been independently confirmed.

See [Scheduler](AI_SCHEDULER.md), [background automation](BACKGROUND_AUTOMATION.md), [notifications](NOTIFICATIONS.md) and [installation](INSTALLATION.md).

## Кратко на русском

В v0.2.0 добавлены реальное выполнение заданий Codex с режимами чтения и записи, обязательные защитные снимки перед записью, очередь и календарь, ночная автоматизация, системный трей, автозапуск, уведомления и утренние отчёты. Пройдены 97 локальных тестов и проверки Windows CI. Сборки предварительные, без цифровой подписи. Дополнительные разрешения Codex интерактивно не предоставляются. AI Connect остаётся локальным мониторингом без шифрования; автоматизация включается только пользователем.

MIT License.
