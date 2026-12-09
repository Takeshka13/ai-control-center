# AI team

Architect is the main Codex agent. Architect owns decisions, edits and verification. The other roles are on-demand FreeLLMAPI consultants.

| Role | Scope |
|---|---|
| Architect | Main Codex session, architecture, integration and verification |
| Engineer | Implementation |
| Designer | Interface design, accessibility and UX |
| Integrator | Integration and protocols |
| Inspector | Independent testing and defensive review |

Use the live tool's automatic route for external roles. The stage 9 MCP exposes `model: "auto"` and has no model-exclusion parameter. Submit independent tasks and record the model identified by each response. If exclusion becomes available, use it to prefer different models. Repeat only when a transient error has a plausible recovery path, for up to three attempts under Retry-After and quota limits. Stop on confirmed general unavailability. Detailed model names in the historical record describe those calls only.

## Stage 10

| Role | AUTO task | Requests | Observed result |
|---|---|---:|---|
| Engineer | Typed diagnostic engine and evidence bounds | 1 | HTTP 502 after 12 reported routes. |
| Designer | Plain-language diagnostics and accessibility | 1 | HTTP 502 after 13 reported routes. |
| Integrator | Passive MCP and provider checks | 1 | HTTP 502 after six reported routes. |
| Inspector | Privacy and regression tests | 2 | MCP request timed out. The AUTO retry returned HTTP 502 after 13 reported routes. |

MCP health responded with AUTO enabled and two ready inference providers. Actual inference across the available routes still failed. There were no model responses, selected-model confirmations or response token statistics to integrate. Only synthetic task descriptions were supplied.

## Stage 10.1

| Role | AUTO task | Requests | Observed result |
|---|---|---:|---|
| Engineer | Version-aware loopback MCP discovery and tests | 1 | HTTP 502 after seven reported routes. |
| Designer | Plain-language MCP and upstream status labels | 1 | HTTP 502 after 13 reported routes. |
| Integrator | Bounded local UTF-8 log-tail parsing | 1 | HTTP 502 after nine reported routes. |
| Inspector | Read-only protocol and tray-exit regression matrix | 1 | HTTP 502 after two reported routes. |

The MCP healthcheck succeeded, while provider health reported eleven active OVH cooldowns and each AUTO request exhausted its reported routes. Architect continued independently. No selected-model confirmation or inference token statistics were returned.

## Stage 9

| Role | AUTO task | Requests | Reported model and usage |
|---|---|---:|---|
| Engineer | SQLite search, bounded assembly and consistency checks | 1 | HTTP 502 across six upstream routes. Model and token usage unreported. |
| Designer | Accessible memory editor and consent flow | 1 | HTTP 502 across six upstream routes. Model and token usage unreported. |
| Integrator | Scheduler attachment and invalidation design | 1 | HTTP 502 across four upstream routes. Model and token usage unreported. |
| Inspector | Import and export privacy tests | 1 | HTTP 502 across eleven upstream routes. Model and token usage unreported. |

The health diagnostic confirmed cooldowns and unavailable routes across providers. Architect continued locally. There were zero model responses to integrate.

## Stage 9.1

| Role | AUTO model returned | Call outcome | Input / output tokens |
|---|---|---|---:|
| Engineer | Mistral-Small-3.2-24B-Instruct-2506 | Partial review of indexes and pagination | 50 / 500 |
| Designer | Qwen3Guard-Gen-0.6B | Classification, without a usable design response | 335 / 8 |
| Integrator | gpt-oss-120b | Partial review of immutable packages and dispatch binding | 105 / 500 |
| Inspector | Qwen3.5-9B | Partial reasoning about privacy regression cases | 42 / 500 |

All four calls returned model metadata. The Inspector response reported 500 reasoning tokens within its 500 output tokens, and Integrator reported 172 reasoning tokens within its 500 output tokens. Architect checked scope indexes, implemented byte-offset comparison and tested history redaction, job binding and desktop-only checkpoint links independently.

## Stage 9.2

| Role | AUTO model returned | Requests | Outcome | Reported input / output tokens |
|---|---|---:|---|---:|
| Engineer | Unreported | 2 | HTTP 502 after seven routed attempts and an alternate-provider retry | Unreported |
| Designer | Qwen2.5-VL-72B-Instruct | 1 | Partial onboarding advice. Simple and advanced entry points were relevant. Its task-management suggestions were outside the request. | 49 / 604 |
| Integrator | Qwen3Guard-Gen-8B | 1 | Classification without a usable integration result | 328 / 8 |
| Inspector | Unreported | 2 | HTTP 502 after eight routed attempts and a retry that exhausted three routes | Unreported |

The exposed AUTO interface has no model capability filter. Architect used separate sanitized requests, reviewed the available advice and implemented the remaining work locally.

## Stage 1 profile checks

On 2026-12-05, the MCP catalogue returned 40 entries. Four synthetic specialist prompts used a 1,024-token output budget each. Measurements are elapsed tool-call times. Output counters include reasoning where the provider reports it.

| Role | Result | Elapsed | Input / output tokens | Assessment |
|---|---|---:|---:|---|
| Engineer | Completed, OVH | 14.54 s | 110 / 878 | Proposed serialized updates, monotonic revisions and a reversed-delivery test. Use a JavaScript-safe revision range and frontend state in place of its suggested UI atomic. |
| Designer | Partial, OVH, length limit | 10.50 s | 119 / 1,024 | Native buttons, pressed state and per-button language were usable. Requested test assertions were missing. The dashboard uses a labeled group and updates the document language. |
| Integrator | OVH returned HTTP 429 | 4.87 s | Unreported | No model output. MCP estimated a cooldown of approximately 24 hours at the time. The alternative was identified from the catalogue. |
| Inspector | Completed, OVH | 8.82 s | 110 / 494 | Covered cleanup, invalid input and duplicates. Its ordering case mixed subscription acknowledgment and event delivery. A regression test should compare reversed revisions and assert the resulting state. |

Architect checked that the state contract supports subscribing before an initial read, that equal and stale revisions cannot overwrite the dashboard, and that AI Connect has no listener in the foundation. The specialist tests provide one observation each and do not establish comparative quality or speed.

## Stage 2 delegation

The Engineer review of Windows counters returned HTTP 502. The Integrator review of the mobile allowlist returned HTTP 429 on the temporary `qwen3.8-27b` assignment. Both calls returned errors without a model response or token usage. Architect continued the implementation and verification directly.

## Stage 3 delegation

The Designer review of the compact dashboard layout (`gpt-oss-20b`) returned HTTP 429. The Inspector review of keyboard navigation and listener lifecycle (`gpt-oss-120b`) returned HTTP 502. Both calls ended without a model response or reported token usage. Architect continued directly.

## Stage 4 provider monitoring

Architect validated the installed tooling and rollout schema directly. The FreeLLMAPI MCP health, usage and quota diagnostics were read-only. The application uses FreeLLMAPI call results and usage reports already recorded by Codex. An MCP inference call and a Codex child session have separate records.

## Stage 6 delegation

Ten consultation requests produced five HTTP 429 errors and five model responses. Reported usage was 683 input and 2,738 output tokens, including reasoning. The available MCP route was `freellmapi`.

| Role | Routing and result | Applied |
|---|---|---|
| Engineer | `qwen3.8-27b` rate-limited. `qwen3.6-27b` returned a partial analysis. Automatic routing reached Meta Llama 3.3 70B and returned a deduplication test. | Verified that deleting one manifest preserves an object referenced by another. |
| Designer | `gpt-oss-20b` and `mistral-small-3.2-24b` rate-limited. Automatic routing returned a partial skeleton from Llama 3.2 3B. | Used the staged preview and separate deletion confirmation concept. Implemented the controls with project components. |
| Integrator | `qwen3.8-27b` and `qwen3.5-397b` rate-limited. Automatic routing reached a safety classifier without an implementation. | Integrated and tested directly. |
| Inspector | `gpt-oss-120b` returned a partial defensive review. | Verified the same opened file before rename and committed the journal before mutation. |

## Stage 7.0 release audit

Each role tried its primary model, its alternative and automatic routing through `freellmapi`. The bridge was unavailable. Eight calls returned HTTP 429 with provider cooldowns of about four hours. Inspector's automatic route returned HTTP 502. Three automatic routes reported 464 input and 1,711 output tokens in total.

| Role | Automatic route |
|---|---|
| Engineer | Qwen3Guard‑Gen‑0.6B returned a classification. |
| Designer | Qwen3.5‑9B exhausted its output allowance in reasoning. |
| Integrator | Qwen2.5‑VL‑72B‑Instruct returned a partial installer draft. |
| Inspector | The router exhausted upstream routes. |

Architect performed the measurements, usability checks and security verification directly. The installer uses Tauri's built-in WiX and NSIS templates.

## Stage 7.1 device revocation review

Inspector's primary `gpt-oss-120b` and fallback `qwen3.8-27b` routes returned HTTP 429. Automatic routing through `freellmapi` returned HTTP 502. The router reported no token counts or review output. Architect implemented and tested the revocation changes directly.

## Stage 8 scheduler

Each role made three requests through `freellmapi`. No bridge was exposed. The primary OVH routes reported cooldowns of approximately two hours. Seven requests returned HTTP 429 and five returned HTTP 502. No model output or token count was reported.

| Role | Requested implementation | Routes |
|---|---|---|
| Engineer | Transactional SQLite claims, dependencies and recovery tests | `qwen3.8-27b` 429, `qwen3.6-27b` 429, automatic 502 |
| Designer | Accessible queue, calendar and task editor | `gpt-oss-20b` 429, `mistral-small-3.2-24b` 429, automatic 502 |
| Integrator | App Server and quota mapping with confirmation boundaries | `qwen3.8-27b` 429, `qwen3.5-397b` 429, automatic 502 |
| Inspector | Concurrency, checkpoint and executor regression tests | `gpt-oss-120b` 429, `qwen2.5-coder-3b-instruct` 502, automatic 502 |

Architect completed implementation and verification locally.

## Stage 8.2 background automation

| Role | Result |
|---|---|
| Engineer | Tray and lifecycle implementation request. Three routes returned HTTP 502, 429 and 502. |
| Designer | Notification UX request. Two routes returned HTTP 429. Automatic routing reached Qwen3.5-397B-A17B and returned a partial draft. The implementation uses native controls, named filters and explicit focus restoration. |
| Integrator | Registry verification and mobile schema request. Qwen3.8-27B reached its output limit before completing its code. The implemented startup path uses the official Tauri plugin and registry registration is verified independently. |
| Inspector | Scheduling, notification and lifecycle regression request. Three routes returned HTTP 429, 502 and 502. |

Two of ten calls returned partial output. The router reported 108 input and 2,200 output tokens, including reasoning. No bridge route was exposed.

## Stage 8.3 execution and release

| Role | Result |
|---|---|
| Engineer | Turn lifecycle and cancellation. The primary and reserve returned HTTP 429; the automatic route returned HTTP 502. |
| Integrator | Effective App Server sandbox, quota and model gates. The primary and reserve returned HTTP 429; the automatic route returned HTTP 502. |
| Inspector | Approval and thread/turn regression tests. The primary returned HTTP 429 and the reserve HTTP 502. Automatic routing reached Llama 3.2 3B and provided a test outline. The implementation uses explicit thread and turn equality tests. |

Nine requests, eight errors and one model response. The router reported 47 input and 619 output tokens. Designer was not needed for this stage. No external call received project files or account data.
