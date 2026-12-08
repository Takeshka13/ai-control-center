# AI Doctor

AI Doctor is an on-demand troubleshooting page. Run a full check for an overview or select one area. A result shows what was observed, what to try next, and the details available from the source. See [the quick start](AI_DOCTOR_QUICK_START.md) for examples.

## What Doctor observes

| Area | Sources and coverage |
|---|---|
| AI tools | The existing Task Manager cache for Codex CLI, Codex in VS Code, Claude Code, Gemini CLI, Ollama, OpenCode, Cline and FreeLLMAPI. Installation, version, processes, sessions and errors appear only when their adapters can observe them. Doctor starts no tool to test installation. |
| MCP | Passive validation of Codex's user `config.toml`, Claude Code's user `.claude.json`, VS Code's user `mcp-config.json` and legacy `mcp.json`. The file picker accepts the same supported names for other workspaces or profiles. A desktop PATH miss is evidence about that environment. Separate actions cover reachability, protocol negotiation, advertised capabilities and the first page of available tools. |
| FreeLLMAPI | Local protocol evidence from an explicitly checked FreeLLMAPI endpoint, and separate request evidence from the existing Task Manager cache or a selected log. Doctor shows observed errors, structured replies, unclassified replies and public model metadata where available. A structured reply establishes receipt, while usefulness remains unverified. Missing token values remain unavailable. |
| Dashboard | Latest telemetry age and GPU enumeration coverage. Hardware usage counters depend on the adapter and driver. |
| AI Scheduler | Local queue state, managed executor availability, observed quota windows and reset timestamps, stale approved Passport context, interrupted runs and known checkpoint failures. |
| AI Passport | Active passports, last recorded document review states and stale Scheduler attachments. Refreshing linked documents is an explicit action in Passport. |
| AI TimeMachine | Registered project access, free space on the checkpoint volume, pending recovery records and checkpoint failures recorded in the notification history. |
| AI Connect | Listener state, interface selection, pending pairing count, sessions and last observed bind failure. A stopped service is expected and Doctor leaves it stopped. |
| SQLite and WebView2 | Read-only schema inspection and an optional bounded SQLite `quick_check(1)`. The current native window confirms a usable WebView2 runtime here. If WebView2 is missing, use the app's startup message and Microsoft's runtime installer. |

The overall state is scoped to the current run. Errors take precedence over warnings, followed by unknown or unchecked results. A missing optional tool is a separate state. The desktop displays counts for each state. AI Connect receives only the most recent **full** check from the current desktop process and its aggregate state, warning count, error count, timestamp and attention flag.

## Active connection check and files

Doctor shows a loopback address, port and supported route found by the current passive scan. Each check requires consent. The transport-only check opens a TCP connection and sends no application data. The protocol check uses direct local Streamable HTTP over HTTP/1.1 and understands JSON responses and POST-scoped SSE.

- **2026-07-28** uses `server/discover` with request metadata in the HTTP headers and JSON-RPC envelope. Doctor requests `tools/list` only if the server advertises tools.
- **2025-03-26**, **2025-06-18** and **2025-11-25** use a classic `initialize` lifecycle when compatible. Doctor acknowledges initialization and attempts to close any session it created on ordinary completion. Cancelling closes the current connection immediately.
- Doctor confirms the configured endpoint, transport, MCP revision, recognized capabilities and catalog availability separately. The catalog count covers the first page. Individual tool execution remains untested.
- Protocol checks accept only `http://` on loopback with `/`, `/mcp`, `/api/mcp` or `/rpc`, without query, fragment or configured headers. There is no DNS, proxy, redirect, credential lookup, tool execution, subprocess launch or continuation of server input requests. HTTPS and standalone legacy HTTP+SSE are outside this active protocol check. Stdio remains passive. Responses are capped at 64 KB and each request at two seconds, with a seven-second diagnostic deadline plus up to 400 ms for legacy cleanup.

See the [modern Streamable HTTP specification](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http), [server discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) and [classic lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle).

Doctor reads supported configurations and explicitly selected UTF-8 `.log` or `.txt` files on fixed local disks. The source selector covers Codex, Claude Code, Cline, Ollama, FreeLLMAPI, MCP and AI Control Center. Under Codex, a selected `.jsonl` rollout is also supported for structured error events. Conversation records are ignored. The source selector labels a file the user supplies. It does not discover logs across the disk.

Doctor rejects reparse paths and nonregular files. It reads at most 128 KB per config or log tail and processes at most 32 server entries per config. The reader skips malformed UTF-8, invalid structured records and incomplete lines. It projects only diagnostic rules, optional RFC 3339 times and counts. Filter by source, importance or finding text. Raw text, credentials, arguments, URLs and full local paths are excluded from history and mobile. Consent and a common-credential check protect reviewed exports. The preview remains the final review step.

## History and reports

Up to 24 reports from the last 30 days are visible in local `doctor.sqlite3`. Older rows are pruned on the next save. Clearing history also clears the mobile summary. Reports compare matching findings with the preceding run of the same scope when history is open. They do not infer that a changed observation proves a repair. SQLite is local and has no additional app-level encryption.

Choose **Review report for AI**, select Markdown or JSON, inspect the exact text, then approve copying or saving it. Saving creates a new file in the chosen folder and rejects an existing file of the same name. To keep the report in AI Passport, choose an existing project and save it under **Known Issues** or **Solutions**. That entry remains private and needs review.

## Performance interpretation

The performance check uses the latest process snapshot and the app/WebView2 process relationship. CPU is normalized by logical processor count. The sum of per-process working sets can count shared pages more than once. Windows private resident RAM is read separately from `PrivateWorkingSetSize` when all relevant process readings are available. Scheduler executor count and AI-tool working sets come from their existing services. A single Doctor check is a snapshot. Compare repeatable release measurements before drawing conclusions about growth.

The RC1 tray run measured 60 minutes and 12 seconds on the same isolated release process, excluding four gaps longer than 75 seconds. It used the build before the final Doctor wording edits. CPU averaged 0.296%. Private resident memory averaged 156.10 MB against a 150 MB target and peaked at 204.87 MB after the test window was reopened and hidden again. The native process increased by 4.52 MB from the first to the last sample, while the WebView2 children increased by 87.21 MB. Renderer JavaScript heap snapshots were 18.43 MB near the start and 18.18 MB after resumption. These results identify where the measured increase occurred. An uninterrupted run is needed to characterize its long-term pattern.

## Windows shutdown diagnostic

Closing to the tray hides the main window and preserves the running services. Full exit suspends Scheduler claims, then the Tauri exit callback cancels Doctor, awaits Scheduler, stops telemetry and TimeMachine, and awaits AI Connect shutdown. Tauri then clears its window and WebView resources, and Wry calls the WebView2 controller's close method on drop. Frontend subscriptions release their listeners during unmount or WebView disposal.

The recorded Windows warning 1412 came from WebView2 unregistering `Chrome_WidgetWin_0` during shutdown. Windows reports that the class still has open windows at that instant. RC1 verification reproduced it with and without WebView2 debugging enabled. Both processes exited with code 0, all related WebView2 processes terminated, and the isolated SQLite databases passed their integrity check. In the mobile browser case, the AI Connect endpoint also stopped accepting requests. The warning remains visible in Windows diagnostics. [Windows system error reference](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1300-1699-)

The Windows RC1 executable and installers are unsigned. The MSI was extracted administratively into a test directory and its payload matched the standalone executable except for Tauri's three-byte bundle-type marker. NSIS metadata and the container were checked. Full install, upgrade and uninstall in a separate Windows environment remain outside this verification run.
