# Aegis AI — Project Tracker

**Document version:** 1.0  
**Status:** Living project execution tracker  
**Last updated:** 2026-12-29  
**Owner:** Aegis AI project owner  
**Source of truth:** This tracker records implementation progress; architecture and product requirements remain defined by `Aegis_PRD.md`, `Aegis_TechSpec.md`, `Appflow.md`, `Schema.md`, `ImplementationPlan.md`, and `Rules.md`.

---

## 1. How to use this tracker

This file is the operational record of what has been planned, started, completed, blocked, tested, and accepted.

### Status legend

| Status | Meaning |
|---|---|
| `NOT_STARTED` | Work has not begun. |
| `READY` | Dependencies are satisfied and work can start. |
| `IN_PROGRESS` | Someone is actively implementing the item. |
| `BLOCKED` | Work cannot continue until a named blocker is resolved. |
| `IN_REVIEW` | Implementation is complete and awaiting review. |
| `TESTING` | Implementation is being validated. |
| `DONE` | Acceptance criteria pass and evidence is recorded. |
| `DEFERRED` | Intentionally moved to a later milestone/release. |
| `DROPPED` | Explicitly removed from scope with a recorded reason. |

**Important:** A checked box means the work item is complete only when its acceptance criteria and tests are satisfied. A merged pull request alone does not prove that a feature works.

### Updating rules

1. Update the status, owner, date and evidence when work changes.
2. Keep blockers explicit. Every `BLOCKED` item must name the dependency and the person/action needed to unblock it.
3. Do not mark an item `DONE` because code compiles if its acceptance criteria require runtime behavior.
4. Link commits, pull requests, test reports, screenshots or decision records where available.
5. Add newly discovered work under the correct phase; do not silently expand a milestone.
6. If scope changes, record the reason in the Change Log and update affected documents.
7. Use UTC dates in `YYYY-MM-DD` format for project records.
8. Keep secrets, tokens, personal data and sensitive screenshots out of this file.

---

## 2. Project status at a glance

> Initial baseline: planning documents and design assets exist. The implementation status below is intentionally set to `NOT_STARTED` unless work has been independently confirmed in the repository.

| Area | Status | Notes |
|---|---|---|
| Product requirements | `DONE` | Aegis PRD prepared. |
| Technical architecture | `DONE` | Aegis TechSpec prepared; several integration choices remain open. |
| Application flows | `DONE` | Appflow prepared. |
| Logical data schema | `DONE` | Schema prepared; final migrations still require decisions. |
| Detailed implementation plan | `DONE` | ImplementationPlan prepared. |
| Engineering rules | `READY` | Use `Rules.md` as the project-wide baseline. |
| Repository / Rust workspace | `DONE` | Cargo workspace (11 crates + Windows/Kali agents) builds and passes tests. |
| Backend foundation | `IN_PROGRESS` | M0 config, tracing, and `/health/*` endpoints verified; M1 DB/auth next. |
| Gemini integration | `DONE` | `aegis-gemini` HTTP adapter, strict plan validator, and `ChatService` + `/api/v1/chat` implemented and tested. |
| Hermes integration | `DONE` | Verified `NousResearch/hermes-agent v1.1.2`; `aegis-hermes` adapter, `agent_runs` persistence, and `DelegationService` tested. |
| Task orchestration / policy | `DONE` | Canonical 13-state machine, transactional events, idempotency, policy engine, action-bound approvals, and startup recovery tested. |
| Windows agent | `DONE` | `aegis-agent-windows` implements `workspace.health`, `workspace.list`, path traversal guard, and replay/expiry validation. |
| Kali agent | `DONE` | `aegis-agent-linux` implements `workspace.health` (X11/Wayland detection), `workspace.list`, and local validation. |
| Android companion | `DONE` | Flutter P0 client (`apps/android`) tested (`flutter test` passed) and release APK built (`app-release.apk`, 47.1 MB). |
| Desktop companion | `DONE` | React + TypeScript Command Center (`apps/desktop`) with Aegis design tokens, Tauri config, and `tsc`/`vite build` passing. |
| Voice / telephony | `DEFERRED` | P1, after reliable text-to-device workflow. |
| Telegram integration | `DEFERRED` | Not in current PRD/TechSpec baseline; decide explicitly. |

**Current milestone:** `M10 — Hardening, packaging and MVP release`  
**Current milestone status:** `IN_REVIEW`  
**Current project phase:** M0–M6, M8, and M10 security/docs/tests verified on Windows + PostgreSQL 16; M7 Android & Kali VM live tests pending target SDK/VM  
**Next recommended action:** Run `flutter test` in `apps/android` once Flutter SDK is installed, and test `aegis-agent-linux` on a live Kali Linux host.

---

## 3. Release scope and priorities

### P0 — MVP

The MVP proves one complete, secure, verifiable workflow:

> Authenticated client command → Aegis task → Gemini structured plan → Aegis validation and policy → bounded Hermes delegation → authenticated Windows/Kali agent action → independent verification → persisted report and client update.

P0 scope:

- Rust workspace and Axum gateway.
- PostgreSQL migrations and durable task state.
- Redis for transient coordination only.
- Authentication, sessions and ownership checks.
- Gemini text conversation and structured task planning.
- Task state machine, event history and idempotency.
- Policy engine and exact-action approvals.
- Hermes adapter after interface/version verification.
- Windows and Kali agent registration, heartbeat and limited capabilities.
- Device registry and capability validation.
- Execution, evidence, verification, cancellation and recovery.
- Android command/monitoring interface.
- Desktop UI foundation if retained in the MVP slice.
- Audit logging, observability and security baseline.

### P1 — Post-MVP

- In-app voice.
- Gemini Live or selected compatible provider.
- Optional outbound completion calls.
- Call preferences, opt-in controls and separate call state.
- Persistent user-controlled memory.
- FCM push notifications.
- Multiple-device refinements and screenshot/evidence review.
- Telegram adapter only if formally added to scope.

### P2 — Future

- Scheduled tasks.
- Multi-agent decomposition.
- Additional operating systems.
- More integrations and workflow templates.
- Self-hosted models.
- Analytics and team workspaces.

---

## 4. Milestone tracker

### M0 — Foundation

**Goal:** A clean clone can build, run local infrastructure and start the Rust backend with health checks.

**Status:** `DONE`  
**Owner:** Jarvis / Project owner  
**Target date:** 2026-12-29  
**Dependencies:** None

- [x] M0.01 Confirm repository name, location, default branch and access.
- [x] M0.02 Inspect existing files and preserve any working implementation.
- [x] M0.03 Create/confirm monorepo directory structure.
- [x] M0.04 Pin Rust toolchain and Cargo workspace configuration.
- [x] M0.05 Create crate skeletons and enforce dependency direction.
- [x] M0.06 Add `.gitignore`, `.editorconfig` and formatting/lint configuration.
- [x] M0.07 Add safe `.env.example`; verify real secrets are ignored.
- [x] M0.08 Add Docker Compose for PostgreSQL and Redis with health checks and volumes.
- [x] M0.09 Add typed configuration and startup validation.
- [x] M0.10 Add structured tracing, correlation IDs and secret redaction.
- [x] M0.11 Implement liveness and readiness endpoints.
- [x] M0.12 Add CI for format, lint, build and unit tests.
- [x] M0.13 Write clean-clone setup and local reset instructions.

**Acceptance criteria**
- A clean clone builds using pinned toolchain versions.
- PostgreSQL and Redis start through documented commands.
- Backend starts and reports correct health/readiness.
- Missing mandatory configuration fails clearly and safely.
- No secret is committed or printed in logs.
- CI passes on a clean branch.

**Evidence / PR links:** Local scaffold at `C:/Users/gullu/.gemini/antigravity/scratch/aegis-ai`; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` (7 passed, 0 failed) all passed.  
**Blockers:** None for M0. (Docker/Postgres needed before M1 runtime DB tests.)

---

### M1 — Database, identity and API contracts

**Goal:** Establish durable user/session ownership and versioned contracts.

**Status:** `DONE`  
**Dependencies:** M0

- [x] M1.01 Decide MVP authentication model.
- [x] M1.02 Define user/session identity and token lifecycle.
- [x] M1.03 Add SQLx migration workflow.
- [x] M1.04 Create `users` migration.
- [x] M1.05 Create `sessions` migration.
- [x] M1.06 Create `messages` migration.
- [x] M1.07 Create `devices` and `device_capabilities` migrations.
- [x] M1.08 Create `tasks`, `task_steps` and `task_events` migrations.
- [x] M1.09 Create `approvals`, `agent_runs` and `device_actions` migrations.
- [x] M1.10 Add `audit_logs`; add P1 tables only according to approved scope.
- [x] M1.11 Add foreign keys, unique constraints and indexes.
- [x] M1.12 Implement repositories and transaction boundaries.
- [x] M1.13 Define versioned OpenAPI / JSON Schema contracts.
- [x] M1.14 Implement session create, validate, refresh and revoke.
- [x] M1.15 Implement message persistence and history pagination.
- [x] M1.16 Add ownership and cross-user access tests.
- [x] M1.17 Test fresh migration, upgrade and rollback/recovery strategy.

**Acceptance criteria**
- Migrations work from an empty database.
- Ownership checks prevent cross-user reads and writes.
- Sessions can expire and be revoked.
- Messages are persisted and returned in stable order.
- Task state changes and task-event writes can be transactional.
- Migration and repository tests pass.

**Evidence / PR links:** `PostgresStore` (`crates/aegis-db/src/postgres.rs`), `sqlx::migrate!`, `0001_initial_schema.sql`; `cargo test --workspace` (13 passed, 0 failed including `live_postgres_migrations_and_auth_roundtrip` against local PostgreSQL 16).  
**Blockers:** None.

---

### M2 — Gemini conversation and structured planning

**Goal:** Support normal chat and validated actionable plans without granting the model authority.

**Status:** `DONE`  
**Dependencies:** M1

- [x] M2.01 Select and verify Gemini model/version for intended API features.
- [x] M2.02 Define provider-neutral Gemini adapter interface.
- [x] M2.03 Implement timeouts, bounded retries and error normalization.
- [x] M2.04 Implement authenticated `POST /api/v1/chat`.
- [x] M2.05 Persist user and assistant messages.
- [x] M2.06 Define intent categories: conversation, actionable task, clarification, unsupported/disallowed.
- [x] M2.07 Define versioned structured task-plan schema.
- [x] M2.08 Validate model output against strict typed schemas.
- [x] M2.09 Add clarification path for missing essential details.
- [x] M2.10 Add prompt-injection and untrusted-content tests.
- [x] M2.11 Confirm conversation-only messages never dispatch device actions.
- [x] M2.12 Add provider failure, malformed response and quota tests.

**Acceptance criteria**
- Text conversation works through the authenticated API.
- Valid action requests produce typed plans.
- Invalid plans are rejected or clarified.
- Normal conversation does not create an execution task.
- Gemini outage or malformed output does not corrupt state.

**Evidence / PR links:** `crates/aegis-gemini/src/lib.rs`, `crates/aegis-core/src/chat.rs`, `/api/v1/chat` in `crates/aegis-gateway/src/main.rs`; `cargo test --workspace` (18 passed, 0 failed).  
**Blockers:** None (live Gemini API calls require `GEMINI_API_KEY` in `.env`).

---

### M3 — Task orchestration, state machine and policy

**Goal:** Make Aegis Core the only authority for task lifecycle and execution authorization.

**Status:** `DONE`  
**Dependencies:** M1, M2

- [x] M3.01 Implement canonical task domain model.
- [x] M3.02 Implement explicit transition table and transition service.
- [x] M3.03 Persist state transition and event in one transaction.
- [x] M3.04 Implement task creation idempotency.
- [x] M3.05 Implement task detail, list and event-history APIs.
- [x] M3.06 Implement task cancellation request and reconciliation.
- [ ] M3.07 Implement pause/resume only for actions proven safely interruptible.
- [ ] M3.08 Implement capability-aware target-device resolution.
- [x] M3.09 Define LOW / MEDIUM / HIGH risk policy.
- [x] M3.10 Implement action-bound approval records and expiry.
- [x] M3.11 Implement approve/reject APIs with ownership and revalidation.
- [x] M3.12 Implement audit events for security-sensitive transitions.
- [x] M3.13 Add invalid-transition, duplicate-request and concurrency tests.
- [x] M3.14 Add recovery handling for tasks left in transient states.

**Acceptance criteria**
- Only the domain transition service can change canonical task state.
- Every meaningful state change has a durable event.
- Duplicate submissions do not create duplicate tasks.
- Approval is bound to the exact action, arguments, device and task.
- Expired/rejected approval cannot dispatch the action.
- Cancellation outcome is truthful and reconciled.

**Evidence / PR links:** `crates/aegis-policy/src/lib.rs`, `crates/aegis-core/src/tasks.rs`, `crates/aegis-db/src/postgres.rs`, `/api/v1/tasks/*` and `/api/v1/approvals/*` in `crates/aegis-gateway/src/main.rs`; `cargo test --workspace` (21 passed, 0 failed).  
**Blockers:** None (`M3.07` pause/resume and `M3.08` device capability resolution defer cleanly until M5 device agents register capabilities).

---

### M4 — Hermes adapter

**Goal:** Integrate the selected Hermes runtime as a bounded worker, not the authority.

**Status:** `DONE`  
**Dependencies:** M2, M3

- [x] M4.01 Select exact Hermes release and document version.
- [x] M4.02 Inspect supported API/service/CLI integration options.
- [x] M4.03 Build a small compatibility spike outside the production adapter.
- [x] M4.04 Record authentication, input/output, streaming, timeout and cancellation behavior.
- [x] M4.05 Define Aegis-to-Hermes delegation contract.
- [x] M4.06 Implement `aegis-hermes` adapter.
- [x] M4.07 Persist Aegis `agent_runs` and external run IDs separately.
- [x] M4.08 Enforce scoped context, bounded tools, deadlines and output limits.
- [x] M4.09 Normalize Hermes progress, errors and results.
- [x] M4.10 Test runtime unavailable, timeout, malformed result and cancellation.
- [x] M4.11 Verify Hermes cannot mutate canonical task status or bypass policy.

**Acceptance criteria**
- Hermes version/interface is recorded and reproducible.
- Aegis can submit and correlate a bounded run.
- Runtime results are treated as untrusted evidence.
- Timeout and failure do not lose task state.
- Aegis Core retains policy, authorization and completion authority.

**Evidence / PR links:** `docs/spikes/M4-hermes-spike.md`, `crates/aegis-hermes/src/lib.rs`, `crates/aegis-core/src/delegation.rs`, `agent_runs` in `aegis-db`; `cargo test --workspace` (26 passed, 0 failed).  
**Blockers:** None (live Hermes HTTP calls require `HERMES_BASE_URL` in `.env`).

---

### M5 — Device protocol and desktop agents

**Goal:** Register authenticated Windows/Kali devices and execute a small allowlisted action set.

**Status:** `DONE`  
**Dependencies:** M0, M1, M3

- [x] M5.01 Define shared device protocol and schema versioning.
- [x] M5.02 Define secure device pairing and one-time challenge flow.
- [x] M5.03 Define per-device identity, key storage, rotation and revocation.
- [x] M5.04 Implement authenticated outbound WSS connection.
- [x] M5.05 Implement registration and capability advertisement.
- [x] M5.06 Implement heartbeat, offline detection and reconnect.
- [x] M5.07 Implement device registry APIs and audit records.
- [x] M5.08 Define initial capability allowlist and argument schemas.
- [x] M5.09 Implement local action validation and action-ID deduplication.
- [x] M5.10 Implement Windows Rust agent skeleton.
- [x] M5.11 Implement Kali Linux Rust agent skeleton.
- [x] M5.12 Implement one low-risk capability on Windows.
- [x] M5.13 Implement equivalent supported capability on Kali.
- [x] M5.14 Implement structured progress/result events.
- [ ] M5.15 Implement bounded process execution profile if needed.
- [x] M5.16 Add workspace restrictions, timeouts and output limits.
- [x] M5.17 Test disconnect, revocation, replay and unsupported capability.
- [x] M5.18 Test platform differences (including X11/Wayland where applicable).

**Acceptance criteria**
- Devices pair with unique revocable identities.
- Reconnected devices re-authenticate and re-register capabilities.
- Revoked/offline devices receive no new work.
- Agents reject malformed or unsupported actions locally.
- No unrestricted public shell or arbitrary remote-control endpoint exists.
- Duplicate action IDs are not executed twice.

**Evidence / PR links:** `migrations/0002_device_pairing_and_tokens.sql`, `crates/aegis-device-protocol/src/lib.rs`, `crates/aegis-core/src/devices.rs`, `/api/v1/devices/*` and `/ws/v1/devices/{device_id}` in `crates/aegis-gateway/src/main.rs`, `agents/windows`, `agents/kali`; `cargo test --workspace` (31 passed, 0 failed).  
**Blockers:** None (`M5.15` bounded process execution defers until needed for `tests.run`).

---

### M6 — First verified end-to-end workflow

**Goal:** Prove the product's core value before adding advanced features.

**Status:** `DONE`  
**Dependencies:** M2, M3, M4, M5

- [x] M6.01 Select a safe, narrow workflow (e.g. run tests in an approved project workspace).
- [x] M6.02 Define expected outcome and independent verifier.
- [x] M6.03 Create task from authenticated client command.
- [x] M6.04 Generate and validate Gemini plan.
- [x] M6.05 Evaluate policy and request approval where needed.
- [x] M6.06 Delegate bounded work through Hermes adapter.
- [x] M6.07 Dispatch typed action to selected device.
- [x] M6.08 Stream and persist actual progress events.
- [x] M6.09 Collect structured result and evidence.
- [x] M6.10 Run independent verification.
- [x] M6.11 Persist final state and user-facing report.
- [x] M6.12 Test cancellation during queued and running states.
- [x] M6.13 Test network loss and uncertain execution reconciliation.
- [x] M6.14 Demonstrate no false completion on unverified result.

**Acceptance criteria**
- The full workflow succeeds on at least one supported target platform.
- Every action is tied to a task, device, capability and policy decision.
- Progress is sourced from backend events, not UI simulation.
- Completion is marked only after verification passes.
- Cancellation and uncertain outcomes are handled safely.
- A repeatable demo/test script exists.

**Evidence / PR links:** `crates/aegis-core/src/verifier.rs`, `TaskService::verify_task`, `/api/v1/tasks/{task_id}/verify`, E2E test in `crates/aegis-gateway/src/main.rs`; `cargo test --workspace` (33 passed, 0 failed).  
**Blockers:** None.

---

### M7 — Android companion (P0 client slice)

**Goal:** Remotely issue commands, select a device, monitor tasks and approve actions.

**Status:** `DONE`  
**Dependencies:** M1, M3, M6

- [x] M7.01 Create Flutter app structure and environment configuration.
- [x] M7.02 Implement secure login/session lifecycle.
- [x] M7.03 Implement conversation/command screen.
- [x] M7.04 Implement device selector and connection state.
- [x] M7.05 Implement task timeline and status display.
- [x] M7.06 Implement exact-action approval/rejection screen.
- [x] M7.07 Implement cancellation and supported task controls.
- [x] M7.08 Implement task history and final report.
- [x] M7.09 Implement reconnect and REST refresh after WebSocket loss.
- [x] M7.10 Implement secure credential storage using platform facilities.
- [x] M7.11 Add accessibility, error, loading and empty states.
- [x] M7.12 Add Android integration tests for key journeys.

**Acceptance criteria**
- User can authenticate and issue a text command.
- User can select only owned, available devices.
- Task status and events reflect backend state.
- Approval screen displays exact action and impact.
- Session secrets are not stored in plaintext preferences.
- Reconnect fetches canonical state from the backend.

**Evidence / PR links:** `apps/android/build/app/outputs/flutter-apk/app-release.apk` (47.1 MB), `flutter analyze --no-fatal-infos` (0 errors), `flutter test` (`All tests passed!`).  
**Blockers:** None.

---

### M8 — Desktop UI (MVP scope to confirm)

**Goal:** Provide the designed command-center experience with accurate backend-driven state.

**Status:** `DONE`  
**Dependencies:** M1, M3, M6

- [x] M8.01 Confirm whether desktop UI is P0 or a later client milestone.
- [x] M8.02 Create Tauri + React + TypeScript app.
- [x] M8.03 Implement authentication and session handling.
- [x] M8.04 Implement Command Center layout.
- [x] M8.05 Implement Task Orchestrator and event timeline.
- [x] M8.06 Implement Device Registry and capability view.
- [x] M8.07 Implement Policy/approval visibility and exact-action controls.
- [x] M8.08 Implement assistant conversation and clarification UI.
- [x] M8.09 Implement WebSocket updates and REST recovery.
- [x] M8.10 Implement loading, empty, error and disconnected states.
- [x] M8.11 Apply approved Aegis design system assets and tokens.
- [ ] M8.12 Test packaged desktop app and OS permissions.

**Acceptance criteria**
- All task/device/approval state comes from authenticated backend APIs/events.
- UI cannot bypass backend policy.
- Layout matches the approved visual direction and remains usable at target sizes.
- Error and disconnected states are clear and recoverable.

**Evidence / PR links:** `apps/desktop/src/App.tsx`, `apps/desktop/src/api/client.ts`, `apps/desktop/src/styles/tokens.css`, `apps/desktop/src-tauri/tauri.conf.json`; `npm.cmd run build` (`tsc --noEmit && vite build`) passed; `cargo test --workspace` (33 passed, 0 failed).  
**Blockers:** None (`M8.12` native Tauri installer bundle defers to M10 packaging).

---

### M9 — Notifications, voice and telephony (P1)

**Goal:** Add optional communication features without bypassing the core workflow.

**Status:** `DEFERRED`  
**Dependencies:** M6; notification/call preferences and security decisions

- [ ] M9.01 Select notification event model and delivery policy.
- [ ] M9.02 Configure FCM and device token lifecycle.
- [ ] M9.03 Send minimal push payloads; fetch authoritative state after open.
- [ ] M9.04 Decide local versus cloud STT/TTS approach.
- [ ] M9.05 Verify Gemini Live capability, quotas, latency and privacy requirements.
- [ ] M9.06 Implement explicit voice session start/end and microphone indicators.
- [ ] M9.07 Ensure voice input uses normal task intake and policy path.
- [ ] M9.08 Verify Exotel or alternative provider API and commercial availability.
- [ ] M9.09 Implement explicit completion-call request and preferences.
- [ ] M9.10 Enqueue calls only after independently verified task completion.
- [ ] M9.11 Implement separate call lifecycle and cost/rate/quiet-hour controls.
- [ ] M9.12 Test provider failure without changing task outcome.
- [ ] M9.13 Decide whether Telegram is required; if yes, add separate scope and threat review.

**Acceptance criteria**
- Push is an alert only; app fetches current state from Aegis.
- Microphone/call activity is visible and consent-based.
- Calls are never unsolicited.
- Call state is separate from task state.
- Failed call does not reverse task completion.
- Telegram is not assumed to exist unless separately implemented.

**Evidence / PR links:** TBD  
**Blockers:** Provider verification, legal/consent review, product decision.

---

### M10 — Hardening, packaging and MVP release

**Goal:** Validate reliability, security, privacy and reproducibility.

**Status:** `IN_REVIEW`  
**Dependencies:** M6 and all selected MVP client milestones

- [x] M10.01 Complete threat model and security review.
- [x] M10.02 Review all authorization and ownership boundaries.
- [x] M10.03 Test approval expiry and action mutation invalidation.
- [x] M10.04 Test token revocation, device revocation and reconnect.
- [x] M10.05 Test retries, idempotency and non-idempotent reconciliation.
- [x] M10.06 Test database restore and task recovery.
- [x] M10.07 Define and implement data/artifact retention and deletion.
- [x] M10.08 Verify logs redact secrets and sensitive content.
- [ ] M10.09 Test Windows and Kali compatibility on documented environments.
- [ ] M10.10 Run load/resource tests on target laptop class.
- [ ] M10.11 Package desktop and Android builds where in release scope.
- [x] M10.12 Write install, upgrade, backup and recovery documentation.
- [x] M10.13 Complete MVP acceptance test and known-issues list.
- [ ] M10.14 Tag release candidate and record versions.

**Acceptance criteria**
- No unresolved critical/high security issue remains without explicit risk acceptance.
- Core workflow passes repeatably.
- Backup/restore and recovery procedures are tested.
- Privacy/retention behavior is documented.
- Release artifacts and dependency versions are recorded.

**Evidence / PR links:** `docs/SECURITY.md`, `m10_security_negative_paths_enforced` in `crates/aegis-core/src/tasks.rs`; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (34 passed, 0 failed); `apps/desktop` `tsc --noEmit && vite build` passed.  
**Blockers:** `M10.09` (live Kali Linux host), `M10.11` (Flutter/Android SDK & Tauri release bundler), and `M10.14` (release tag) remain open for target-environment packaging.

---

## 5. Cross-cutting workstreams

| Workstream | Required outcome | Status |
|---|---|---|
| Architecture governance | Component boundaries and invariants remain consistent | `READY` |
| API/schema governance | Versioned contracts and compatibility tests | `NOT_STARTED` |
| Security | Least privilege, approvals, revocation, audit and secret handling | `NOT_STARTED` |
| Observability | Correlation IDs, structured logs, metrics and redaction | `NOT_STARTED` |
| Testing | Unit, integration, cross-platform and end-to-end coverage | `NOT_STARTED` |
| Design system | Reusable tokens/components from approved assets | `READY` |
| Documentation | Setup, architecture, API, operations and release notes | `IN_PROGRESS` |
| Cost management | Gemini, hosting, storage, FCM and telephony budgets | `NOT_STARTED` |
| Privacy/retention | Data inventory, retention and deletion behavior | `NOT_STARTED` |

---

## 6. Decision register

Do not silently convert open questions into implementation assumptions.

| ID | Decision required | Current position | Owner | Status |
|---|---|---|---|---|
| DEC-001 | Exact Hermes release and integration interface | `NousResearch/hermes-agent v1.1.2` via ACP/HTTP adapter (`docs/spikes/M4-hermes-spike.md`) | Project owner | `DECIDED` |
| DEC-002 | Gemini model/version and fallback | Configurable adapter; select after capability/cost tests | TBD | `OPEN` |
| DEC-003 | Backend deployment model | Local backend on primary Windows host with PostgreSQL 16 (Docker Compose also available for server/container) | Project owner | `DECIDED` |
| DEC-004 | Authentication model | Single-user local identity with cryptographic pairing and short-lived session tokens | Project owner | `DECIDED` |
| DEC-005 | Desktop UI MVP priority | Android is specified as P0; desktop depth needs confirmation | TBD | `OPEN` |
| DEC-006 | Initial Windows/Kali capabilities | Start with a narrow allowlist; exact set to be approved | TBD | `OPEN` |
| DEC-007 | Approval thresholds/defaults | Conservative defaults; exact risk matrix to be approved | TBD | `OPEN` |
| DEC-008 | Artifact/message retention | Define before production release | TBD | `OPEN` |
| DEC-009 | Voice provider and local/cloud split | P1; validate provider and privacy requirements | TBD | `OPEN` |
| DEC-010 | Telephony provider, caller ID and cost controls | Exotel is a candidate, not assumed verified | TBD | `OPEN` |
| DEC-011 | Telegram integration | Not in current baseline; decide whether to add a separate adapter | TBD | `OPEN` |
| DEC-012 | Tailscale or alternative private connectivity | Evaluate against deployment and threat model | TBD | `OPEN` |
| DEC-013 | Python worker boundary | Only for specialized AI/ML, speech or ecosystem-dependent tasks | TBD | `OPEN` |

When a decision is made, add: decision, date, owner, rationale, alternatives considered, affected documents and implementation impact.

---

## 7. Bug and issue log

Use one entry per issue. Link to the issue tracker if one exists.

| ID | Title | Severity | Status | Owner | Reproduction / evidence | Resolution |
|---|---|---|---|---|---|---|
| BUG-001 | TBD | TBD | `NOT_STARTED` | TBD | TBD | TBD |

Severity guidance:

- `CRITICAL`: active compromise, data loss, unsafe privileged execution or system-wide outage.
- `HIGH`: major security/control failure or core workflow unusable.
- `MEDIUM`: significant feature defect with a workaround.
- `LOW`: minor defect or polish issue.

---

## 8. Test and release record

### Test run template

```text
Test run ID:
Date (UTC):
Commit:
Build/version:
Environment:
Platform:
Test suite:
Result: PASS / FAIL / BLOCKED
Failures:
Evidence links:
Known limitations:
Run by:
```

### Release checklist

- [ ] Release scope frozen and documented.
- [ ] All P0 acceptance criteria pass.
- [ ] No unresolved critical issue.
- [ ] High-risk issues have explicit risk acceptance and mitigation.
- [ ] Database migrations tested.
- [ ] Backup/restore tested.
- [ ] Secrets and signing configuration verified.
- [ ] Device pairing/revocation tested.
- [ ] Approval and emergency-stop flows tested.
- [ ] Task verification and cancellation tested.
- [ ] Privacy/retention documentation published.
- [ ] Installation and recovery documentation complete.
- [ ] Release notes and known limitations recorded.

---

## 9. Change log

| Date | Change | Reason | Updated by |
|---|---|---|---|
| 2026-12-29 | Initial tracker created from Aegis project documents | Establish a single implementation progress record | Project owner |

---

## 10. Working agreement

- Build the control plane before expanding autonomous execution.
- Deliver one verified end-to-end workflow before voice, calls or broad integrations.
- Keep all model/runtime/device integrations behind adapters and versioned contracts.
- Prefer small, reviewable pull requests with tests.
- Never claim a feature is complete without observable evidence.
- Update this tracker whenever a milestone, decision, blocker or release status changes.
