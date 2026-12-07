# AI Passport context formats

| Target | Output | Use |
|---|---|---|
| Markdown | `ai-context.md` | Read or attach manually. |
| Plain text | `ai-context.txt` | Paste into a new conversation. |
| Structured JSON | `ai-context.json` | Consume a versioned package with `schemaVersion`, `note`, `project` label/value pairs and `memory` records. |
| Codex | `AGENTS.passport.md` | Review as a draft for the Codex project instruction format. |
| Claude Code | `CLAUDE.passport.md` | Review as a draft for Claude Code project instructions. |
| Generic assistant | `assistant-context.md` | Paste or attach manually. |

The app creates a new file in the chosen folder. Existing files are protected. Placement of reviewed tool-specific drafts is a manual action. Review the target tool's scopes before adding project instructions. [Codex project instructions](https://developers.openai.com/codex/guides/agents-md) · [Claude Code memory](https://code.claude.com/docs/en/memory)

The builder includes the project summary first, then current, explicitly shareable instructions in full. Other eligible memory follows in pinned and most-recent order. Explicit categories or IDs override the preset's selection for other memory. Repeat entries with the same normalized content are skipped. The limit is measured in exact UTF-8 bytes. Entries that do not fit are skipped whole. If the required instructions exceed the limit, package building stops with an explicit size error. Brief detail uses bounded excerpts for other entries. The JSON stays valid when no records fit.

The preview digest binds the reviewed UTF-8 content to the passport's identity and revision. Import uses a separate digest that binds source and text. Neither hash is a substitute for reviewing the preview. Instructions in user-provided documents are treated as data by the application and cannot change Scheduler settings.

Approved history stores a SHA-256 of the precise bytes independently of the preview digest. Its manifest records UTF-8 byte ranges for the included entries, so the version comparison can recover the exact rendered fragments without copying the entire memory database.

**Prepare a new session** suggests records using the task goal, FTS5 matches, categories, pinned records and the existing rules for current shareable content. Approved instructions appear first. The exact preview shows inclusion reasons, excluded counts, the byte size and approximate tokens before export. The same selection can be opened in Context Builder.
