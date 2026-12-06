# AI Control Center v0.1.0 — First Preview

**Tag:** `v0.1.0-rc.1` · **Source commit:** `f382bf338aa0fd0b29a2e29ecfa05edc0d75b282`

[Release downloads](https://github.com/Takeshka13/ai-control-center/releases)

## Features

- Dashboard: live CPU, RAM, GPU and VRAM telemetry.
- AI Task Manager: passive monitoring of supported Codex sessions, agents, token usage and available quota data.
- AI Connect: QR-code pairing and read-only monitoring over a trusted local network.
- AI TimeMachine: local project checkpoints, comparisons and recovery, with or without Git.
- 14 appearance options and English/Russian localization.

The release candidate passed 63 automated tests.

## Windows x64 downloads / Загрузки

| Package | Size (MB, decimal) | SHA-256 |
|---|---:|---|
| `ai-control-center.exe` | 16.80 | `f1d837d5ca9445433ebdfa20148f3d269c5fef79ac1b8946f2ba4c54d2de720f` |
| `AI.Control.Center_0.1.0_x64_en-US.msi` | 6.93 | `c2fee84c42b047931e13763d35bfea97e63c7f0de8222db5b37b0abe681ce7d9` |
| `AI.Control.Center_0.1.0_x64-setup.exe` | 4.77 | `2d185fa5fbeb975343293ce36b9ebbab0122a7ff109ac756722a36dddb5eccd6` |

These SHA-256 digests are reported by GitHub for the uploaded release assets. They can be used to verify downloaded bytes; they do not establish authorship or replace code signing. Comparison with the original local build manifest has not been independently completed here.

Контрольные суммы получены из метаданных файлов релиза на GitHub. Они позволяют проверить целостность скачанных файлов, но не заменяют цифровую подпись. Независимая сверка с локальным манифестом сборки ещё не проведена.

[SHA256SUMS.txt](SHA256SUMS.txt)

On Windows, run PowerShell in your download directory:

```powershell
Get-FileHash .\ai-control-center.exe -Algorithm SHA256
```

Compare the result with the corresponding digest above. Для других файлов укажите их имена вместо `ai-control-center.exe`.

## Known limitations / Известные ограничения

- This is a pre-release for Windows x64. WebView2 Runtime is required.
- The executables are unsigned.
- AI Connect uses unencrypted HTTP in the local network, is disabled by default and provides read-only monitoring. Use it only on a trusted network.
- Clean-system installation/removal, physical Android testing in the release build and long-duration memory tests remain pending.
- AI Scheduler is under development and is not included in this preview.

See [installation](INSTALLATION.md), [AI Connect](AI_CONNECT.md), and [AI TimeMachine](AI_TIMEMACHINE.md) for details.

Предварительная версия для Windows x64. Сборки не подписаны, требуется WebView2. AI Connect работает в доверенной локальной сети без шифрования и выключен по умолчанию. Проверки на чистой Windows, физическом Android и длительные замеры ещё не завершены. AI Scheduler не входит в эту версию.

MIT License.
