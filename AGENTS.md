# AI Control Center agent instructions

## Responsibilities

- Architect (the main Codex agent) owns the project and architecture. Architect decides what to delegate, edits files, verifies suggestions and checks the final result.
- Engineer advises on Rust, Windows APIs and system logic.
- Designer advises on React, strict TypeScript, accessibility and UX.
- Integrator advises on AI, APIs, MCP and mobile connectivity.
- Inspector advises on tests, defensive security reviews and diagnostics.

## Delegation

- Handle simple tasks directly. For complex specialist work, use the relevant role through FreeLLMAPI MCP as an external consultant and code-drafting assistant.
- Use the exact catalogue IDs and alternatives in [docs/AI_TEAM.md](docs/AI_TEAM.md). Prefer a compact model when it can answer the question.
- Send only the minimum context needed. Never send the entire repository, secrets or user data.
- Obtain explicit user authorization before starting additional Codex subagents.
- Validate advice against the code, primary documentation and relevant checks before applying it.
- FreeLLMAPI calls return advice for the current request. Report actual results, including errors and model availability. Do not imply that an external model worked autonomously or modified files.
- Avoid duplicate requests. Report FreeLLMAPI unavailability. Try a fallback only when it would advance the current work.

## Project conventions

- Use strict TypeScript, Rust, Tauri 2 and scoped Tauri capabilities. Keep desktop state authoritative in Rust and localize interface strings in EN and RU together.
- Keep Windows-specific code behind its own boundary as platform-specific modules are added.
- Run the relevant checks from [README.md](README.md) before committing.
