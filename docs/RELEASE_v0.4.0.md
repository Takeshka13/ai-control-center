# AI Control Center v0.4.0 — AI Doctor

**Candidate:** v0.4.0-rc.1  
**Build source:** `610886f187e7f21b4332e041004cbf4ef9033199`

[Releases](https://github.com/Takeshka13/ai-control-center/releases) · [Quick start](AI_DOCTOR_QUICK_START.md) · [Diagnostics and limitations](AI_DOCTOR.md)

## New features

- On-demand local diagnostics for AI tools, MCP, providers and application modules.
- Separate MCP transport, protocol, advertised capabilities and first-page catalog checks with explicit consent. Tested revisions: 2026-07-28, 2025-11-25, 2025-06-18 and 2025-03-26.
- Bounded selected-log analysis, local history, reviewed Markdown/JSON reports and private Passport records.
- Performance snapshots and anonymous read-only mobile diagnostic summary.

138 automated tests and six native Windows diagnostic scenarios passed according to the local development report. Windows CI passed for the develop push, pull request and release tag. The native tests used synthetic diagnostic data; no inference is needed for basic checks.

## Windows x64 downloads / Загрузки

| GitHub asset | Size (bytes) | SHA-256 |
|---|---:|---|
| ai-control-center.exe | 20912128 | `b475ae2bb85a9745d54b7f51e3e4623a4bf83f3e563f4ed2c919fab85b5f33ca` |
| AI.Control.Center_0.4.0_x64-setup.exe | 5679533 | `52323a9d4f86d32d79c392800753cffbced6468039bf9bb7b8d79fee8a607181` |
| AI.Control.Center_0.4.0_x64_en-US.msi | 8282112 | `311f7847b3e95d91ffea80f05aa32dee736a0b9b3e0d3bbd478b35c487f3528f` |

The GitHub-uploaded binary sizes and SHA-256 digests were retrieved from the draft; all three digests match the local SHA256SUMS.txt output shown by the maintainer. The manifest asset was uploaded; its contents were not independently downloaded from the draft. GitHub normalizes spaces in asset names to periods. Hashes check integrity, not publisher identity.

Контрольные суммы трёх загруженных установщиков совпали с локальным выводом SHA256SUMS.txt. GitHub заменяет пробелы в именах файлов точками. Сверяйте значения хешей; это не заменяет цифровую подпись.

## Known limitations

- Unsigned executables; Microsoft Edge WebView2 Runtime required. MSI administrative extraction and NSIS structure checks passed; clean installation, upgrade and removal on a separate Windows system remain pending.
- Active MCP protocol checks cover supported local HTTP endpoints only, not tool execution. Stdio remains passive. No automatic repairs.
- All four reported FreeLLMAPI AUTO requests returned HTTP 502; model and token counts are unconfirmed. Local protocol availability does not establish upstream availability.
- WebView2 shutdown warning 1412 remains unresolved. Test processes exited with code 0, related children terminated and test SQLite databases passed integrity checks.
- Tray observation: 60 min 12 s excluding four gaps, before final Doctor wording edits. Average CPU 0.296%, peak 3.17%; average private resident RAM 156.10 MB, peak 204.87 MB including WebView2. The 150 MB average target was exceeded. A continuous final-build measurement remains pending; these observations do not establish a memory leak.
- SQLite without application-level encryption; AI Connect remains opt-in read-only unencrypted LAN monitoring.

## Кратко на русском

AI Doctor помогает выяснить, что мешает работе ИИ-инструментов и компонентов приложения, проверить локальное подключение MCP, разобрать выбранные журналы и подготовить диагностический отчёт. Автоматическое исправление и выполнение MCP-инструментов не предусмотрены. Сборка предварительная; чистая установка, обновление и непрерывный замер памяти требуют дальнейших проверок.

MIT License.
