# AI Doctor quick start

1. Open **AI Doctor** and select **Run diagnostics**. To investigate one area, select **Check MCP**, **Providers**, **AI Control Center**, **AI tools** or **Performance**.
2. Read the finding and follow the recommended action. Expand **Technical details** for evidence and timestamps. Unknown results point to missing observations or checks outside the selected scope.
3. Use **Open module** to review the related settings or job. Apply changes there and rerun the same check. Open **History** to compare saved findings.

For a local MCP endpoint, open **Technical details**, select the discovered endpoint, verify its address, then consent to the connection. Read the protocol, capability and catalog rows separately. If a local FreeLLMAPI server responds and a provider log shows HTTP 502, check the AUTO routes around the recorded error time.

## Common cases

| What you see | First thing to do |
|---|---|
| MCP executable is missing | Compare the configured executable path with the actual installation. Reopen the supported MCP config under **Technical details** to verify. |
| FreeLLMAPI gateway returned HTTP 502 | Check the provider and AUTO route status at the time of the error. A gateway response may have several causes. |
| Codex quota is unconfirmed | Check the last observed quota in AI Task Manager. Review the waiting job in Scheduler and wait for fresh evidence. |
| AI Passport context needs new approval | Compare current and approved text in Scheduler. Review the full package before reauthorizing. |
| AI Connect could not bind a busy port | Pick a different port in AI Connect and retry. |
| Windows reported open windows (1412) | Check whether it happens only at shutdown and whether AI Control Center or its WebView2 processes remain. |

To share a finding with an AI tool, open **Review report for AI**, read the contents, and confirm **Copy report for AI**. You decide where to paste it. To keep it on this PC, save a file or a private entry in AI Passport.
