# AI Control Center v0.3.0 — Smart AI Passport

**Candidate:** v0.3.0-rc.2  
**Build source:** `efcb8e1efe5997f318fd8db545a59298e1ea1f03`

[Releases](https://github.com/Takeshka13/ai-control-center/releases) · [Quick start](AI_PASSPORT_QUICK_START.md)

## New features

- Guided project setup and local documentation discovery with source attribution.
- Searchable project memory, document refresh and side-by-side comparison.
- Local task-relevant context suggestions, exact preview and explicit approval.
- Six context export formats, immutable approved context versions and agent handoff.
- Scheduler drafts and context reauthorization, TimeMachine links, read-only mobile counters.

121 local automated tests were reported passed. Windows GitHub Actions passed for the develop push, pull request and RC2 tag. The native Windows workflow used a synthetic project; no new live inference tests were performed.

## Windows x64 downloads / Загрузки

| GitHub asset | Size (bytes) | SHA-256 |
|---|---:|---|
| ai-control-center.exe | 20201472 | `a35aa37000bc04e555d44f0b9dc2b870dd5951545a485024ddb1f5a3ad3747b7` |
| AI.Control.Center_0.3.0_x64-setup.exe | 5518051 | `274c4cd980a5445e71ce12ccf90bea2d48396770d583246230d999c6fb91a327` |
| AI.Control.Center_0.3.0_x64_en-US.msi | 8048640 | `8cb8afd9f742b1ceb0f945c111c5a8de496ed4541fb4b2ec3977023d18e57641` |

All three GitHub-uploaded binary digests match the local RC2 build report. GitHub normalizes spaces in asset names to periods. Compare the digest regardless of filename spelling. The uploaded SHA256SUMS.txt is present; its contents were not independently downloaded from the draft. Hashes verify integrity, not publisher identity.

Контрольные суммы всех трёх загруженных установщиков совпадают с локальным отчётом RC2. GitHub заменяет пробелы в именах файлов точками. Сверяйте значения SHA-256; это не заменяет цифровую подпись.

## Known limitations

- Unsigned executables; WebView2 Runtime required. MSI unpacking was checked, not full clean-system installation/removal.
- SQLite without application-level encryption, heuristic secret detection, approximate token counts.
- External AI sessions require manual context transfer; managed Scheduler runs require separate authorization.
- AI Connect remains opt-in unencrypted LAN monitoring.
- RC2 tray short sample: 0.34% CPU, 147.59 MB private resident memory average, 150.21 MB peak including WebView2. Long-duration memory stability remains unconfirmed.

## Кратко на русском

Упрощённый AI Passport помогает создать память проекта из документации, обновлять её, подбирать контекст под задачу и передавать его другим ассистентам. Сохраняются история согласований, интеграция Scheduler и снимки TimeMachine. Контекст не отправляется автоматически. Сборка предварительная, без цифровой подписи, длительная стабильность памяти и чистая установка требуют дальнейших проверок.

MIT License.
