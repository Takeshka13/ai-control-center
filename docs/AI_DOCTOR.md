# AI Doctor

AI Doctor is an on-demand troubleshooting page. Run a full check for an overview or select one area. A result shows what was observed, what to try next, and the details available from the source. See [the quick start](AI_DOCTOR_QUICK_START.md) for examples.

## What Doctor observes

| Area | Sources and coverage |
|---|---|
| AI tools | The existing Task Manager cache for Codex CLI, Codex in VS Code, Claude Code, Gemini CLI, Ollama, OpenCode, Cline and FreeLLMAPI. Installation, version, processes, sessions and errors appear only when their adapters can observe them. Doctor starts no tool to test installation. |
| MCP | Codex's user `config.toml`, Claude Code's user `.claude.json`, VS Code's user `mcp-config.json` and legacy `mcp.json`. Use the file picker for another allowlisted workspace or profile config. The passive check validates the supported syntax and top-level server fields and checks local file availability. A desktop PATH miss is evidence about that environment. |
| FreeLLMAPI | Observed Codex MCP outcomes, recognized HTTP and initialization failures, request statistics and the presence of model/AUTO metadata when reported. This view does not run provider health tools or inference. Unobserved provider state stays unknown. |
| Dashboard | Latest telemetry age and GPU enumeration coverage. Hardware usage counters depend on the adapter and driver. |
| AI Scheduler | Local queue state, managed executor availability, observed quota windows and reset timestamps, stale approved Passport context, interrupted runs and known checkpoint failures. |
| AI Passport | Active passports, last recorded document review states and stale Scheduler attachments. Refreshing linked documents is an explicit action in Passport. |
| AI TimeMachine | Registered project access, free space on the checkpoint volume, pending recovery records and checkpoint failures recorded in the notification history. |
| AI Connect | Listener state, interface selection, pending pairing count, sessions and last observed bind failure. A stopped service is expected and Doctor leaves it stopped. |
| SQLite and WebView2 | Read-only schema inspection and an optional bounded SQLite `quick_check(1)`. The current native window confirms a usable WebView2 runtime here. If WebView2 is missing, use the app's startup message and Microsoft's runtime installer. |

The overall state is scoped to the current run. Errors take precedence over warnings, followed by unknown or unchecked results. A missing optional tool is a separate state. The desktop displays counts for each state. AI Connect receives only the most recent **full** check from the current desktop process and its aggregate state, warning count, error count, timestamp and attention flag.

## Active connection check and files

An active check only opens a TCP socket to a loopback endpoint found by the current passive scan. Doctor shows the exact address and port and requires consent for each check. It uses no DNS lookup, sends no application data, starts no subprocess and closes the socket on completion, timeout or cancellation. The two-second deadline bounds attempts. A successful connection confirms a listening port. HTTP, TLS, MCP initialization and tool execution are separate outcomes.

Doctor reads supported configuration files and explicitly selected `.log` or `.txt` on local fixed disks. It rejects reparse paths and nonregular inputs. It reads at most 128 KB per config or log tail and processes at most 32 entries per config. The log analyzer groups recognized patterns and only retains rule identifiers, optional RFC 3339 timestamps and counts. Text, credentials, command arguments, configuration values and full local paths are excluded from findings and stored history. It can miss events outside the tail and timestamps in unsupported formats. Consent is required before copying or saving a reviewed report. Export also checks for common credential patterns. These checks complement the preview.

## History and reports

Up to 24 reports from the last 30 days are visible in local `doctor.sqlite3`. Older rows are pruned on the next save. Clearing history also clears the mobile summary. Reports compare matching findings with the preceding run of the same scope when history is open. They do not infer that a changed observation proves a repair. SQLite is local and has no additional app-level encryption.

Choose **Preview report**, select Markdown or JSON, inspect the exact text, then approve copying or saving it. Saving creates a new file in the chosen folder and rejects an existing file of the same name. To keep the report in AI Passport, choose an existing project and save it under **Known Issues** or **Solutions**. That entry remains private and needs review.

## Performance interpretation

The performance check uses the latest process snapshot and the app/WebView2 process relationship. CPU is normalized by logical processor count. The sum of per-process working sets can count shared pages more than once. Windows private resident RAM is read separately from `PrivateWorkingSetSize` when all relevant process readings are available. Scheduler executor count and AI-tool working sets come from their existing services. A single Doctor check is a snapshot. Compare repeatable release measurements before drawing conclusions about growth.
