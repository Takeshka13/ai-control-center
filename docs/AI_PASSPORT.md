# AI Passport

AI Passport keeps portable project context in the local settings SQLite database. Register a project with AI TimeMachine, select it in AI Passport and create a passport. A passport holds the project's goal, stack, architecture, development status, version, commands and documentation references. Archiving disables context assembly. Deleting a passport removes the current passport, memory and presets while leaving the source project intact.

The default overview links directly to the five-step setup, source refresh, session preparation, Scheduler draft editor and Handoff. Existing management tabs remain under **Advanced memory tools**. See the [quick start](AI_PASSPORT_QUICK_START.md).

## Local document sources

Setup offers supported root files such as README, AGENTS, CLAUDE, CHANGELOG, package.json and Cargo.toml, plus bounded Markdown and text discovery under docs. Project ignore rules, file bounds and Windows path checks apply. The UI shows the origin of suggested metadata. Importing uses explicitly selected files and rechecks the digest on acceptance. Imported memory defaults to private. Sharing is a separate choice available when viewing the source.

Linked sources keep their relative path, digest, check time, import time and state. Refresh runs on request and shows changed, new or missing files. An update creates a separate entry if the linked note was manually edited. A missing file leaves memory available. The file contents are treated as data.

## Memory

The ten categories are Project Context, Architecture, Decisions, Instructions, Preferences, Progress, Known Issues, Solutions, Task History and Handoff Notes. An entry has a title, body, tags, source, creation and update timestamps, relevance, pin state, sensitivity and a sharing flag. Search indexes title, body and tags. Filter by category or status and page through the results. Only current, shareable entries with explicit sharing enabled can appear in a package.

## Review a document or handoff

Use the native file chooser to select a UTF-8 Markdown or text document inside the registered project. The review shows the source and exact import text. If content or source matches a local record, choose skip, update or keep both. Confirming repeats the file read and checks its digest. Imported text starts private, excluded from sharing and marked for review. The file stays unchanged. Use the Handoff form to record work, constraints, next steps, relevant files and TimeMachine checkpoint IDs as a memory entry. Allow sharing on the form to open the builder with that handoff selected.

Select TimeMachine checkpoints from the current project's list. Links show the checkpoint name, creation time, description and latest associated Scheduler run when available. The project card and saved Handoff entries retain their links. Links to deleted checkpoints show an unavailable status. The destination opens TimeMachine for viewing or comparing the snapshot. Handoff can prefill project information and add the latest completed Scheduler result or a selected memory entry on request. Source labels accompany the editable text.

## Share context

Choose Compact, Standard, Full or a saved preset. Refine the package by category, individual entry, detail, purpose and decimal size limit. Review the exact preview and explicitly approve copying or saving it. Token estimates use approximately four Unicode characters per token. See the [context format](AI_CONTEXT_FORMAT.md).

For a managed Codex task, attach context from the selected project's passport in the Scheduler editor. Review and approve it separately from permission to write files or run automatically. An edit to the passport or its memory requires a fresh approval, including for automatic and night tasks. The history view can save a Codex result as a private entry pending review after confirmation.

## Context history

Approving a preview, exporting it or saving an approved Scheduler attachment records an immutable local version. Each version shows its identifier, date, preset, exact content SHA-256, byte length and estimated tokens. Identical bodies share storage within a project. History keeps the latest 30 unlinked versions per project and expires unlinked versions after 90 days. Versions held by tasks stay protected until the task reference is removed. Old versions can be viewed or compared. Approvals are issued only from a new preview of current context.

The comparison lets you open the full rendered text of changed entries and shows project fields, instructions, sharing and sensitivity changes, size and estimated token differences. Revoking sharing hides affected historical text in the desktop history and comparisons. Previously copied files remain under the user's control.

## Privacy and limits

- The database is local SQLite without application-level encryption. Local OS account and file permissions determine access. Logical deletion does not guarantee erasure from filesystem backups or previously exported copies.
- Imports are limited to 64 KB per file. Memory lists fetch 24 summaries per page and load bodies when opened for reading or editing. Each project supports up to 2,000 entries and 30 custom presets.
- Import checks block known sensitive paths and common credential patterns. Export checks the selected project fields and entries before showing a shareable preview. Heuristics can miss secrets and can flag examples. Review content and references before sharing.
- AI Connect shows read-only counts and the last update time. Passport text, references and project identities stay in the desktop application. Exports are local actions. A job sends approved context only when its configured Codex execution starts.
