# Provider adapters

| Tool | Installation | Process and resources | Sessions and tasks | Tokens | Quota | Agent relationships |
|---|---|---|---|---|---|---|
| Codex for VS Code | Extension manifest and version | Extension-owned Codex executable and descendants | Recent VS Code rollouts, task lifecycle, model, project basename and engine version when recorded | Cumulative session and confirmed turn counters | Observed Codex windows with use and reset when recorded | Explicit parent thread links in rollout metadata |
| Codex CLI | Command and npm manifest | Standalone Codex executable and descendants | Recent CLI rollouts with the same supported event fields | Same as VS Code | Same as VS Code | Explicit parent thread links |
| Claude Code | Command and package or Windows executable version | Named process and descendants | Unavailable | Unavailable | Unavailable | Unavailable |
| Gemini CLI | Command and package version | Named process and descendants | Unavailable | Unavailable | Unavailable | Unavailable |
| Ollama | Command and Windows executable version when present | Named process and descendants | Unavailable | Unavailable | Unavailable | Unavailable |
| OpenCode | Command and package or Windows executable version | Named process and descendants | Unavailable | Unavailable | Unavailable | Unavailable |
| Cline | Extension manifest and version | Shared VS Code host. Attribution unavailable | Unavailable | Unavailable | Unavailable | Unavailable |
| FreeLLMAPI | Command or named process | Named process and descendants | Recorded MCP model calls with elapsed time and error code when available | Reported per-call usage and previously recorded usage summaries | Unavailable when the provider supplies no verified pool balance | External MCP calls are separate from agents |

## Codex transport and rollout scope

The App Server documentation specifies JSON-RPC over stdio by default and opt-in listeners. The inspected VS Code process used its extension-owned Codex binary and exposed no listening TCP socket. The adapter opens rollout files read-only. The `CODEX_THREAD_ID` launch context can identify the exact current session when supplied. Other records are grouped by their explicit origin and parent links. A rollout alone cannot attribute a session to a particular VS Code window or process.

- [Official App Server guide](https://developers.openai.com/codex/app-server)
- [Official App Server source and protocol notes](https://github.com/openai/codex/tree/main/codex-rs/app-server)

Discovery examines up to 24 rollout files from the last seven daily directories in `CODEX_HOME/sessions` or `~/.codex/sessions`. Existing files get a bounded head and tail bootstrap. Later reads resume at the previous byte offset. A bounded pass over older blocks can recover the matching turn’s model and start time, and recent MCP observations. The reader keeps incomplete records, skips malformed and oversized lines, and resets its cursor on replacement or truncation. Per-session snapshots use the latest deduplicated record. Long-running tasks without fresh proof are shown as stale. Token values remain separate for session lifetime, a specific turn and a particular MCP call. Quota values come from the logged quota snapshot. An unreported balance appears as unavailable.

The process mapper uses the existing system sample, avoids assigning descendants to a later-started parent, and checks Codex executable ownership against the sampled creation time on Windows. Some tools use generic host processes whose ownership cannot be established from their executable names. CPU is expressed relative to the machine’s logical processors. RAM is the sum of available process working sets and includes shared pages. Cards show sample coverage when measurements are missing.

Rollout ingestion retains only the metadata needed to display observations. The mobile contract includes provider IDs, installation and task statuses, recorded session counts, aggregate resource measurements, and available usage and observation time. The opt-in AI Connect listener uses the same adapter snapshots and publishes anonymous agent trees and supported task events. [Mobile projection and transport](AI_CONNECT.md)
