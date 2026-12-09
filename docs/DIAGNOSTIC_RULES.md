# Diagnostic rules

Rule IDs are stable codes held in Rust. The desktop maps them to English and Russian explanations and actions. Add a regression fixture with new rules and keep exported observations typed. A match confirms the recorded condition or text pattern. Root-cause confidence depends on the underlying source.

| Evidence or rule | Interpretation and next step |
|---|---|
| Missing executable, PATH lookup, working directory | A guarded local lookup failed. Check the installed executable, launch environment or configured directory. A missing optional tool is not an app error. |
| Invalid configuration and transport | The selected syntax or a supported field failed validation, or the transport is outside Doctor's supported types. Check the documentation for the client version. |
| TCP connection accepted, failed or timed out | Direct loopback observation, limited to a single socket attempt. Check server lifecycle before investigating MCP. |
| Streamable HTTP protocol, version and catalog | An HTTP response establishes transport reachability. Matching JSON-RPC envelopes and the supported discovery or initialization lifecycle establish the protocol. Advertised capabilities and the first tool-list page have separate checks. |
| Redirect, authorization or invalid HTTP response | Use the configured endpoint directly. Review authorization in the MCP client. Check protocol support and server-side errors when the response cannot be validated. |
| Local FreeLLMAPI available and upstream HTTP 502 observed | There is separate evidence for the local MCP protocol and an upstream outcome. Compare timestamps and check the affected AUTO route. |
| MCP initialization failure, timeout, transport closure | Recognized error text or a recorded failed MCP outcome. Confirm the client/server transport and versions. |
| HTTP 400, 401, 403 | Request rejected, authentication unavailable, or access denied. Verify parameters, credentials through the client, or permission to use the model. |
| HTTP 429 | Observed request limiting. Check provider or route cooldown and Retry-After. The account-wide quota is independent. |
| HTTP 500, 502, 503, 504 | Observed service or gateway error. Check the affected route and service status. The HTTP code does not establish a specific upstream cause. |
| Model capability mismatch | A recorded generation call selected an explicitly recognized moderation or embedding model. Review AUTO's capability filters. Unknown model IDs are left unclassified. |
| Quota exhausted or unknown | Scheduler uses its existing freshness and quota policy. Inspect observed windows and wait for fresh availability evidence. |
| WebView2 runtime missing, Windows 1412 | Runtime absence can prevent launch. Error 1412 refers to a window class with open windows. Check recurrence at shutdown and remaining processes before assessing impact. |
| SQLite, TimeMachine, Scheduler, Passport and Connect | Follow the local module link and validate the specific condition. A recorded busy port means a bind failed at the time of the attempt. |

Configuration and error references

- [Codex MCP configuration](https://developers.openai.com/learn/docs-mcp)
- [Claude Code MCP documentation](https://code.claude.com/docs/en/mcp)
- [VS Code MCP configuration reference](https://code.visualstudio.com/docs/agents/reference/mcp-configuration)
- [Microsoft Windows system errors, including 1412](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--1300-1699-)
- [OpenAI moderation model capabilities](https://developers.openai.com/api/docs/models/omni-moderation-latest)
- [OpenAI embedding model capabilities](https://developers.openai.com/api/docs/models/text-embedding-3-small)
