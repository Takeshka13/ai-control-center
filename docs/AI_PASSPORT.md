# AI Passport

AI Passport keeps portable project context in the local settings SQLite database. Register a project with AI TimeMachine, select it in AI Passport and create a passport. A passport holds the project's goal, stack, architecture, development status, version, commands and documentation references. Archiving disables context assembly. Deleting a passport removes the current passport, memory and presets while leaving the source project intact.

## Memory

The ten categories are Project Context, Architecture, Decisions, Instructions, Preferences, Progress, Known Issues, Solutions, Task History and Handoff Notes. An entry has a title, body, tags, source, creation and update timestamps, relevance, pin state, sensitivity and a sharing flag. Search indexes title, body and tags. Filter by category or status and page through the results. Only current, shareable entries with explicit sharing enabled can appear in a package.

## Review a document or handoff

Use the native file chooser to select a UTF-8 Markdown or text document inside the registered project. The review shows the source and exact import text. If content or source matches a local record, choose skip, update or keep both. Confirming repeats the file read and checks its digest. Imported text starts private, excluded from sharing and marked for review. The file stays unchanged. Use the Handoff form to record work, constraints, next steps, relevant files and TimeMachine checkpoint IDs as a memory entry. Allow sharing on the form to open the builder with that handoff selected.

## Share context

Choose Compact, Standard, Full or a saved preset. Refine the package by category, individual entry, detail, purpose and decimal size limit. Review the exact preview and explicitly approve copying or saving it. Token estimates use approximately four Unicode characters per token. See the [context format](AI_CONTEXT_FORMAT.md).

For a managed Codex task, attach context from the selected project's passport in the Scheduler editor. Review and approve it separately from permission to write files or run automatically. An edit to the passport or its memory requires a fresh approval, including for automatic and night tasks. The history view can save a Codex result as a private entry pending review after confirmation.

## Privacy and limits

- The database is local SQLite without application-level encryption. Local OS account and file permissions determine access. Logical deletion does not guarantee erasure from filesystem backups or previously exported copies.
- Imports are limited to 64 KB per file. Memory lists use 24 records per page, with at most 2,000 entries and 30 custom presets per project.
- Import checks block known sensitive paths and common credential patterns. Export checks the selected project fields and entries before showing a shareable preview. Heuristics can miss secrets and can flag examples. Review content and references before sharing.
- Passport text and references stay outside AI Connect. Exports are local actions. A job sends approved context only when its configured Codex execution starts.
