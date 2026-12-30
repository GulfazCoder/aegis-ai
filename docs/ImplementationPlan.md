# Aegis AI — Detailed Implementation Plan

**Document version:** 1.0  
**Status:** Proposed engineering execution plan  
**Primary references:** `Aegis_PRD.md`, `Aegis_TechSpec.md`, `Appflow.md`, `Schema.md`  
**Product:** Aegis AI  
**Architecture baseline:** Rust-first control plane, Gemini for intelligence and planning, Hermes for delegated execution, Rust desktop agents, Flutter Android companion, Tauri + React desktop UI.

---

## 1. Purpose

This document turns the Aegis AI product requirements, technical specification, application flows and logical data schema into an actionable engineering plan.

It defines:

- What to build and in what order.
- The boundaries and responsibilities of each component.
- Phase-by-phase deliverables, dependencies and exit criteria.
- The first end-to-end workflow to prove the architecture.
- Database, API, security, testing and deployment work.
- Integration spikes and decisions that must be verified before committing to a provider or interface.
- A practical definition of MVP completion.

This is an implementation plan, not a replacement for the PRD or TechSpec. Where a detail is still an open decision, it is explicitly marked as such rather than silently treated as settled.

## 2. Product and engineering outcome

Aegis AI is a personal, secure, multi-device assistant. A user should be able to submit a text or voice instruction from an authenticated client, select a connected device when execution is required, follow task progress, approve or reject sensitive actions, stop work, and receive a verified outcome.

The first release must prove a narrow but real workflow:

1. A user sends a text instruction from an authenticated client.
2. Aegis Core creates a durable task.
3. Gemini interprets the instruction and proposes a structured plan.
4. Aegis validates the plan, target device and required capabilities.
5. Aegis policy determines whether approval is required.
6. Hermes receives only bounded delegated work through the Aegis Hermes Adapter.
7. The selected authenticated Windows or Kali agent performs an allowed action.
8. Aegis collects structured results and independently verifies the expected outcome.
9. Aegis persists the final state and events.
10. The client displays the result and task history.

**Core ownership rule:** Aegis Core owns canonical task state, orchestration, authorization, policy decisions and final verification. Gemini proposes; Hermes performs delegated work; device agents perform permitted local actions. Neither provider nor agent may independently mark a task complete or bypass Aegis policy.

## 3. Scope, priorities and release boundaries

### 3.1 P0 — MVP

P0 is the first production-shaped milestone. It should include:

- Rust workspace and Axum gateway.
- PostgreSQL persistence and versioned migrations.
- Redis for transient coordination where needed.
- Authentication and session foundation.
- Gemini text conversation and structured intent/plan generation.
- Task creation, state machine, event history and idempotency.
- Policy engine and approval workflow.
- Hermes adapter with a verified, bounded integration.
- Windows and Kali Rust agents with authenticated registration, heartbeat and a small capability set.
- Device registry and capability validation.
- End-to-end execution and independent verification.
- Android command interface and task monitoring.
- Task cancellation and safe recovery.
- Desktop UI foundation for command center, tasks, devices and approvals, if retained in the MVP delivery slice.
- Audit logging, observability and security baseline.

The PRD identifies Android as a P0 command interface. The exact MVP necessity and depth of the Tauri desktop UI remains an open scope decision; the backend must not depend on the desktop UI being present.

### 3.2 P1 — Post-MVP

- In-app voice interaction.
- Gemini Live or a verified compatible live-voice provider.
- Outbound completion calls with explicit user request/configuration.
- Call preferences and separate call lifecycle.
- Persistent memory.
- Android push notifications through Firebase Cloud Messaging.
- Multiple devices per user and richer device management.
- Screenshot review and task evidence presentation.
- Telegram integration only if explicitly retained as a product requirement and added to the integration design. It is not implied by FCM.

### 3.3 P2 — Future

- Scheduled tasks.
- Multi-agent decomposition.
- Additional operating systems.
- More integrations and workflow templates.
- Self-hosted models.
- Analytics and team workspaces.

Do not pull P1/P2 features into the critical path for the first verified desktop workflow.

## 4. Architecture and component ownership

| Component | Technology baseline | Owns | Must not own |
|---|---|---|---|
| Aegis Gateway | Rust, Axum, Tokio | HTTP/WebSocket entry, authentication middleware, request validation, routing | Canonical task policy or independent execution state |
| Aegis Core | Rust | Task state, orchestration, policy, approvals, device registry, event publication, verification coordination | Provider-specific business logic embedded in handlers |
| Gemini adapter | Rust service/module | Gemini API calls, typed request/response mapping, retries and provider errors | Authorization, approval decisions or task completion |
| Hermes adapter | Rust service/module | Version-specific Hermes integration, bounded delegation, run correlation, timeout/result mapping | Canonical task state, unrestricted tool permissions |
| Hermes runtime | Verified selected release/interface | Executes delegated workflows within the configured boundary | Bypassing Aegis authorization |
| Windows agent | Rust | Authenticated local execution of explicitly supported capabilities | Arbitrary unrestricted shell access |
| Kali agent | Rust | Authenticated local execution of explicitly supported capabilities | Arbitrary unrestricted shell access |
| Python AI workers | Python, isolated worker contract | Specialized AI/ML, speech or ecosystem-dependent tasks | Direct writes to canonical task state |
| Android companion | Flutter/Dart | Remote commands, device selection, monitoring, approvals, settings and notifications | Provider credentials or policy enforcement |
| Desktop UI | Tauri + React + TypeScript | Command center, conversation, task/device/policy views | Direct database access or trusted approval decisions |
| PostgreSQL | PostgreSQL | Durable source of truth | Transient presence/queue state |
| Redis | Redis | Short-lived coordination, queues, presence and cache | Canonical task history |
| Voice service | Provider adapter | In-app voice transport and audio session lifecycle | Permission bypass |
| Telephony adapter | Exotel or verified provider | Outbound call initiation/status mapping | Task completion decision |

### 4.1 Architectural invariants

1. All user-originated commands enter through authenticated Aegis interfaces.
2. All execution decisions are made by Aegis Core.
3. Every device action has a task, owner, target device, capability, action identifier and policy decision.
4. Approval is bound to the exact proposed action and expires.
5. A device must advertise the capability and compatible schema version before dispatch.
6. Task status is persisted in PostgreSQL; Redis is not the source of truth.
7. Task events are persisted before or transactionally with the state change they describe.
8. Completion requires independent verification.
9. Hermes run IDs and device action IDs are external execution references, not task IDs.
10. A revoked device cannot receive new actions.
11. Voice, Telegram (if added), push and telephony are alternate communication surfaces, not alternate authorization paths.
12. No public unrestricted desktop-control endpoint is introduced.

## 5. Repository and development environment

### 5.1 Monorepo baseline

Follow the repository layout in `Aegis_TechSpec.md`. Keep the workspace organized by deployable component and shared contract:

```text
aegis-ai/
├── Cargo.toml
├── rust-toolchain.toml
├── crates/
│   ├── aegis-core/
│   ├── aegis-gateway/
│   ├── aegis-domain/
│   ├── aegis-db/
│   ├── aegis-events/
│   ├── aegis-policy/
│   ├── aegis-gemini/
│   ├── aegis-hermes/
│   ├── aegis-device-protocol/
│   ├── aegis-observability/
│   └── aegis-config/
├── apps/
│   ├── desktop/
│   └── android/
├── agents/
│   ├── windows/
│   └── kali/
├── workers/
│   └── python/
├── migrations/
├── contracts/
├── deploy/
│   ├── docker/
│   └── compose/
├── docs/
│   ├── Aegis_PRD.md
│   ├── Aegis_TechSpec.md
│   ├── Appflow.md
│   ├── Schema.md
│   └── ImplementationPlan.md
├── scripts/
├── tests/
└── .github/workflows/
```

This is a proposed practical organization; preserve the exact workspace package names and directories already committed if the TechSpec's repository section specifies a more precise structure.

### 5.2 Local developer prerequisites

Install and pin compatible versions of:

- Rust toolchain and Cargo.
- Git.
- Docker Engine/Desktop and Docker Compose.
- PostgreSQL client utilities (server can run in Compose).
- Redis client utilities (server can run in Compose).
- Node.js package manager and runtime required by Tauri/React.
- Flutter SDK and Android SDK for Android work.
- Python only for worker packages that require it.
- Platform build tools for Windows agent and Tauri.
- Kali Linux test environment or a dedicated Kali machine/VM for agent validation.

Record exact versions in repository toolchain/configuration files. Do not rely on a developer's globally installed “latest” versions.

### 5.3 First repository tasks

- Create the repository and protect the default branch.
- Add `.gitignore` files for Rust, Node, Flutter, Python, IDEs and local secrets.
- Add `.editorconfig`.
- Add Rust formatting and lint configuration.
- Add frontend format/lint configuration.
- Add commit/PR checklist.
- Add CI workflow for formatting, linting and unit tests.
- Add `README.md` with setup instructions.
- Add `.env.example` containing names and safe placeholders only.
- Ensure actual `.env`, API keys, signing keys and provider credentials are ignored by Git.
- Add a dependency update strategy and license review process.

**Exit criteria:** A clean clone can run the documented checks and start the local infrastructure without undocumented machine-specific setup.

## 6. Phase 0 — Foundation

**Goal:** Establish a repeatable development environment and stable contracts before building features.

### Work items

#### 6.1 Workspace and code quality

- Create the Rust workspace.
- Create minimal compilable crate skeletons.
- Establish module boundaries and dependency direction.
- Prevent domain crates from depending on HTTP handlers or UI code.
- Add formatting, linting and test commands.
- Add CI for every pull request.
- Add dependency audit and secret scanning where practical.

#### 6.2 Configuration

Create typed configuration modules for:

- Runtime environment.
- HTTP bind address and port.
- PostgreSQL connection.
- Redis connection.
- Gemini model/API configuration.
- Hermes runtime/interface configuration.
- Agent connection and authentication settings.
- Logging and tracing.
- Optional voice, FCM and telephony providers.
- Security and token settings.

Rules:

- Validate required settings at startup.
- Fail clearly when a required secret is absent.
- Never log secret values.
- Keep optional providers disabled until fully configured.
- Keep provider-specific settings out of general domain structures.

#### 6.3 Infrastructure

Create Docker Compose services for:

- PostgreSQL.
- Redis.
- Aegis backend development service, if useful for the local workflow.

Add health checks, named volumes and clear local reset instructions. Do not expose databases to public interfaces.

#### 6.4 Observability foundation

- Initialize structured tracing/logging.
- Include request/correlation IDs.
- Define task ID, device ID and provider-run ID fields where available.
- Redact credentials, authorization headers, private keys, sensitive prompt content and raw audio.
- Add `/health` and `/ready` semantics as described in the TechSpec.
- Distinguish startup readiness from liveness.

#### 6.5 API and domain contracts

Define versioned request/response types for:

- Authentication/session.
- Conversation message.
- Task creation and task detail.
- Task event.
- Device registration and heartbeat.
- Device capability.
- Approval request and decision.
- Agent action and result.
- Standard error.
- Voice/call records when those phases begin.

Use the JSON examples in `Schema.md` and API section in `Aegis_TechSpec.md` as the baseline. Validate inputs at the gateway and again at the domain boundary where trust changes.

### Deliverables

- Compiling Rust workspace.
- Local PostgreSQL/Redis Compose environment.
- Typed configuration.
- Logging and health endpoints.
- CI checks.
- Initial API/domain contracts.
- Developer setup documentation.

### Exit criteria

- A new developer can clone, configure and start the project.
- CI passes on a clean checkout.
- Backend starts, connects to PostgreSQL/Redis and reports health.
- Missing mandatory configuration fails safely.
- No secrets are committed or logged.

## 7. Phase 1 — Database foundation and identity

**Goal:** Make durable ownership, sessions and conversation possible before execution.

### 7.1 PostgreSQL migrations

Implement migrations for the logical tables in `Schema.md`, in dependency order:

1. `users`
2. `devices`
3. `device_capabilities`
4. `sessions`
5. `messages`
6. `tasks`
7. `task_steps`
8. `task_events`
9. `approvals`
10. `agent_runs`
11. `device_actions`
12. `call_records`
13. `memories`
14. `audit_logs`

Not every P1 table must be active in MVP, but the migration strategy and ownership rules should be clear. Avoid creating speculative fields that are not consumed.

Implementation rules:

- UUID primary keys consistently.
- `TIMESTAMPTZ` for persisted times.
- Foreign keys for ownership and task relationships.
- Unique constraints for idempotency and per-task step ordering.
- Index user-scoped list queries and task timeline queries.
- Keep event/audit records append-only where practical.
- Use JSONB only for genuinely variable structured content.
- Do not store plaintext provider tokens or device private keys.
- Keep binary artifacts in protected artifact storage, not large PostgreSQL text/blob fields unless explicitly justified.

### 7.2 Authentication decision

The TechSpec leaves the exact authentication mode open. Select and document one MVP approach before implementing sessions:

- Local single-user identity with secure local authentication, or
- A supported external identity provider.

Do not invent a production password system without selecting a secure password hashing and recovery design. If passwords are used, store only an appropriate password hash.

### 7.3 Session and message APIs

Implement:

- Session creation/validation/revocation.
- Session ownership checks.
- Message creation and retrieval.
- Conversation history pagination.
- Client type metadata (`desktop`, `android`).
- Expiry and last-seen handling.

### 7.4 Audit baseline

Record security-relevant actions:

- Login/session lifecycle.
- Device pairing/revocation.
- Task creation/cancellation.
- Approval decisions.
- Policy changes.
- Agent action dispatch and result.
- Administrative/security configuration changes.

### Deliverables

- Versioned migrations.
- DB access layer and repositories.
- Authentication/session API.
- Conversation persistence.
- Audit event foundation.
- Migration tests.

### Exit criteria

- Migrations apply from an empty database and upgrade from the previous version.
- User data is scoped to the authenticated owner.
- Sessions can be revoked.
- Messages are persisted and retrieved in stable order.
- Unique and foreign-key constraints are tested.

## 8. Phase 2 — Gemini conversation and structured planning

**Goal:** Connect the assistant's intelligence without allowing model output to become authority.

### 8.1 Gemini adapter

Build a provider-specific adapter behind a provider-neutral interface. It should handle:

- Request construction.
- Model configuration.
- Timeouts.
- Retry policy for safe transient errors.
- Rate-limit and quota errors.
- Response parsing.
- Usage/latency metadata where available.
- Provider error normalization.
- Redaction-safe logs.

Choose the exact Gemini model/version in configuration after validating availability, capability, cost and latency. Do not hardcode a model identifier throughout the codebase.

### 8.2 Conversation behavior

Implement the distinction between:

- Normal question or conversation.
- Request for a computer/device action.
- Ambiguous request requiring clarification.
- Unsupported or disallowed request.

A normal question must not create a desktop execution task merely because it mentions a file, command or device.

### 8.3 Structured task plan

Define a versioned, typed plan schema. At minimum, a plan should identify:

- User intent and concise summary.
- Whether execution is requested.
- Target device requirement.
- Required capabilities and schema versions.
- Ordered steps.
- Typed action identifiers.
- Validated arguments.
- Expected outcomes.
- Verification strategy.
- Risk-relevant action metadata.
- Clarification requirements.

Gemini returns a proposal. Aegis validates it against strict schemas and policy. Unknown action types, malformed arguments, unsupported capabilities and missing required fields must be rejected or clarified.

### 8.4 Prompt-injection handling

- Treat webpage, document, terminal and tool output as untrusted data.
- Do not let retrieved content redefine system policy.
- Separate instructions from observed content.
- Do not allow the model to grant itself capabilities or approvals.
- Apply policy after planning and before dispatch.
- Keep provider prompts and policy rules versioned and testable.

### Deliverables

- Gemini adapter.
- Conversation endpoint.
- Intent classification.
- Structured plan schema and validator.
- Clarification flow.
- Provider error mapping and tests.

### Exit criteria

- Text conversation works end-to-end.
- Model output is parsed into typed structures.
- Invalid or unsupported plans are rejected safely.
- Conversation-only messages do not trigger execution.
- Provider failures do not corrupt sessions or create phantom running tasks.

## 9. Phase 3 — Task orchestration, state machine and policy

**Goal:** Build the control plane before connecting autonomous execution.

### 9.1 Canonical task model

Implement the task lifecycle from the TechSpec/Schema:

```text
CREATED
  -> UNDERSTANDING
  -> PLANNED
  -> AWAITING_APPROVAL (when required)
  -> QUEUED
  -> RUNNING
  -> VERIFYING
  -> COMPLETED | COMPLETED_WITH_WARNINGS
     | VERIFICATION_REQUIRED | FAILED | CANCELLED
```

`PAUSED` is allowed only where the active step supports safe pause/resume. Preserve the exact canonical enum values in the schema and API; UI labels may be friendlier.

### 9.2 State transition service

Do not let arbitrary handlers update `tasks.status` directly. Create a domain service that:

- Loads current task state.
- Validates the requested transition.
- Checks actor and policy.
- Writes the new state.
- Appends a task event.
- Updates timestamps and relevant summary fields.
- Uses a database transaction.
- Emits an event after durable commit (or uses a transactional outbox pattern).

Reject invalid transitions and stale updates.

### 9.3 Idempotency and duplicate protection

- Require or generate an idempotency key for task creation.
- Scope it to the authenticated user.
- Make repeated requests return the existing task where appropriate.
- Give every dispatchable action a stable action ID.
- Ensure retrying an API call cannot accidentally execute the same action twice.
- Persist provider/agent references for reconciliation.

### 9.4 Policy engine

Create a central policy service that evaluates:

- User identity and ownership.
- Target device ownership, status and revocation.
- Advertised capability and schema version.
- Action type and arguments.
- Risk category.
- User policy and approval requirements.
- Task scope and expiry.
- Whether the action is destructive, sensitive, security-relevant or externally visible.

Policy result should be explicit, for example:

- Allow.
- Require approval.
- Deny.
- Require clarification or additional context.

Do not rely on Gemini to classify its own permissions. Model-provided risk labels are untrusted hints only.

### 9.5 Approval workflow

Approval must be bound to one exact proposed action and its arguments. Persist:

- Task ID.
- Action ID.
- User ID.
- Target device.
- Action summary and impact.
- Approval status.
- Expiry.
- Decision timestamp.
- Decision source/client.
- Relevant plan/action version or digest.

Approval behavior:

1. Create approval record.
2. Move task/action into waiting state.
3. Publish approval-needed event.
4. Display exact action details in clients.
5. Authenticate decision request.
6. Check owner, status, expiry and action binding.
7. Record approve/reject atomically.
8. Queue only the approved exact action.
9. Reject duplicate, expired or altered approvals.

Approving one action must not authorize later unrelated actions.

### 9.6 Task controls

Implement cancellation first. Pause/resume only when the underlying step can be paused safely.

- Cancellation records intent in Core.
- Core signals Hermes/agent.
- Agent acknowledges cancellation or reports that it cannot safely interrupt.
- Core reconciles final state and evidence.
- UI must distinguish cancellation requested from cancellation confirmed.

### Deliverables

- Task state machine.
- Task/step/event repositories.
- Idempotency.
- Policy engine.
- Approval API and event flow.
- Cancel flow.
- Transactional event/outbox approach.
- State transition and policy tests.

### Exit criteria

- Every state transition is validated and persisted.
- Invalid transitions are rejected.
- Duplicate requests do not create duplicate tasks/actions.
- Approval cannot be replayed, reused or applied to altered arguments.
- Cancellation state is reconciled rather than assumed.

## 10. Phase 4 — Hermes integration spike and adapter

**Goal:** Integrate the selected Hermes Agent release without coupling Aegis Core to unstable runtime details.

### 10.1 Mandatory discovery spike

Before implementation, verify:

- Exact Hermes release/version.
- Supported launch and communication interface.
- Whether it exposes a stable CLI, API, SDK, MCP interface or another integration boundary.
- Authentication and runtime isolation options.
- How runs are started, monitored, cancelled and queried.
- How structured results and errors are returned.
- Tool/skill permission controls.
- Whether the runtime can run locally in the intended deployment mode.
- Resource and concurrency behavior.
- Compatibility with the Aegis Rust service.

Document the result, proof-of-concept, limitations and chosen interface. Do not assume direct Gemini/Hermes compatibility.

### 10.2 Adapter interface

Create a Rust adapter with provider/runtime-neutral methods conceptually equivalent to:

- Validate runtime availability.
- Start bounded delegated run.
- Get run status.
- Stream or poll progress.
- Request cancellation.
- Retrieve structured result.
- Map provider/runtime errors.

The exact method names and payloads should follow the selected interface and TechSpec contracts.

### 10.3 Trust boundary

- Hermes receives only the task context and tools necessary for the delegated job.
- It does not receive master credentials or unrestricted host access.
- It cannot update canonical task status directly.
- It cannot approve its own actions.
- Its proposed actions still pass through Aegis policy.
- Its run ID is stored in `agent_runs` and linked to the canonical task.
- Timeouts, crashes and partial results are handled by Core.
- Returned output is treated as untrusted input and validated.

### 10.4 Failure handling

Test:

- Runtime unavailable.
- Runtime exits before accepting work.
- Run times out.
- Run returns malformed output.
- Run loses connection.
- Cancellation requested during work.
- Duplicate start request.
- Partial work followed by failure.
- Runtime reports success but verifier fails.

### Deliverables

- Hermes compatibility report.
- Small executable proof-of-concept.
- Rust Hermes adapter.
- Run correlation and status mapping.
- Timeout/cancellation/recovery tests.
- Security boundary documentation.

### Exit criteria

- Aegis can start and observe a bounded Hermes run.
- Results map to the correct task.
- Hermes cannot write canonical task state.
- Failures and timeouts are visible and recoverable.
- No unrestricted host permissions are granted by default.

## 11. Phase 5 — Device protocol and desktop agents

**Goal:** Register real Windows and Kali devices and execute a deliberately small capability set safely.

### 11.1 Shared device protocol

Define a versioned protocol shared by both agents:

- Device registration/pairing.
- Authenticated connection.
- Heartbeat and health.
- Capability advertisement.
- Action dispatch.
- Action acknowledgement.
- Progress updates.
- Structured result/evidence.
- Cancellation.
- Reconnection and revocation.
- Protocol/schema version negotiation.

Each action envelope should contain:

- Protocol version.
- Action ID.
- Task ID.
- Device ID.
- Capability identifier and schema version.
- Typed arguments.
- Issued-at and expiry.
- Correlation/idempotency data.
- Approval/policy reference where applicable.

Agents must reject expired, malformed, unsupported, replayed or unauthorized actions.

### 11.2 Device identity and connection

- Pair device using a short-lived enrollment process.
- Establish a revocable device identity.
- Authenticate every outbound connection.
- Use TLS/WSS or an equivalently protected channel.
- Store private credentials in the OS credential store or appropriate protected mechanism.
- Support device revocation from the control plane.
- Avoid inbound public desktop-control ports.
- Use Tailscale or an equivalent private connectivity approach after validating the deployment requirement.

### 11.3 Windows Rust agent

Implement in small increments:

1. Agent service/application startup.
2. Device enrollment and identity.
3. Secure connection to Aegis.
4. Heartbeat and version reporting.
5. Capability advertisement.
6. Action validation.
7. One safe, narrow capability.
8. Structured result reporting.
9. Cancellation.
10. Local audit and diagnostic logs.

Use Windows-specific APIs and a least-privilege execution model. Do not make unrestricted PowerShell or arbitrary command execution the default capability.

### 11.4 Kali Linux Rust agent

Implement the same shared protocol and lifecycle. Add Linux/Kali-specific implementations only behind typed capabilities.

- Run with least required OS permissions.
- Avoid running the agent as root unless a specific capability requires it and the permission boundary is explicitly designed.
- Keep command execution constrained by capability allowlists and validated arguments.
- Record execution result and evidence.
- Support revocation and safe cancellation.

### 11.5 Capability strategy

Start with a minimal, low-risk capability set that proves dispatch and verification. Add capabilities individually with:

- Stable identifier.
- Input schema.
- Output schema.
- Required OS permissions.
- Risk classification.
- Approval requirement.
- Timeout.
- Cancellation semantics.
- Verification method.
- Tests for malformed and hostile arguments.

Do not implement a generic “run anything” capability as the MVP foundation.

### Deliverables

- Shared device protocol crate.
- Pairing and device registry flow.
- Windows agent skeleton and first capability.
- Kali agent skeleton and first capability.
- Heartbeat/capability reporting.
- Revocation and cancellation.
- Agent integration tests.

### Exit criteria

- Both platforms can register and report health.
- Core can resolve a capability from actual advertisement.
- Only authenticated, authorized and unexpired actions are accepted.
- Revoked agents cannot receive new work.
- Agent results are structured and correlated to task/action IDs.

## 12. Phase 6 — End-to-end verified execution

**Goal:** Prove the central product promise before expanding the UI or adding voice.

### 12.1 Choose one narrow demonstration workflow

Select one low-risk workflow that is supported on the target device and has an objective verifier. The exact action should be selected after the agent capability list is implemented. Avoid using destructive system changes as the first demonstration.

### 12.2 Full execution sequence

1. Client submits task.
2. Gateway authenticates and validates request.
3. Core creates task and initial event.
4. Gemini creates structured plan.
5. Core validates plan and schema version.
6. Core resolves target device and capability.
7. Policy engine evaluates action.
8. Approval is created if required.
9. User decision is validated and persisted.
10. Core dispatches bounded work through Hermes/adapter and device protocol.
11. Agent acknowledges action.
12. Progress events are persisted and published.
13. Agent/Hermes returns structured result.
14. Core invokes task-specific verifier.
15. Verifier records evidence and pass/fail.
16. Core commits final task state.
17. Clients receive final event and render report.
18. Audit history contains the critical decisions and actions.

### 12.3 Verification design

Each executable task type must define what success means before dispatch. Examples may include:

- Expected file exists and has expected metadata.
- Test command exits successfully and test report is present.
- Expected process/application state is observed.
- A generated artifact is present and can be inspected.

Do not treat an agent's “success” message as proof. Aegis Core must independently evaluate evidence appropriate to the task.

### 12.4 Recovery and reconciliation

Test process restarts at every critical boundary:

- Task created, before planning.
- Plan stored, before policy.
- Approval pending.
- Approval accepted, before dispatch.
- Action dispatched, before acknowledgement.
- Agent executing.
- Agent finished, before result persisted.
- Result persisted, before verification.
- Verification passed, before final state commit.
- Final state committed, before notification.

Use durable state and external IDs to reconcile. Never blindly replay an action whose execution outcome is unknown; query/reconcile first.

### Deliverables

- One working end-to-end workflow.
- Verification contract.
- Task timeline and final report.
- Failure/recovery scenarios.
- Automated integration test.
- Recorded acceptance demonstration.

### Exit criteria

A user can submit a real instruction, observe real execution on a selected device, approve when required, cancel when supported, and receive a verified outcome. A backend restart must not silently duplicate the action or falsely mark it complete.

## 13. Phase 7 — Android companion

**Goal:** Deliver the Flutter remote command and monitoring experience.

### 13.1 Application foundation

- Create Flutter project and environment configuration.
- Establish navigation and theme tokens from the Aegis design system.
- Implement secure API client.
- Implement authenticated session handling.
- Add typed API models and error mapping.
- Add WebSocket/event subscription with reconnect behavior.
- Add loading, empty, offline and failure states.

### 13.2 MVP screens

1. Sign-in/session screen.
2. Command/conversation screen.
3. Device selector.
4. Active task detail and timeline.
5. Approval request detail.
6. Task history.
7. Device list/detail.
8. Basic settings and session controls.

### 13.3 Interaction requirements

- User can submit text commands.
- User can choose an eligible connected device for desktop execution.
- Client shows task state from backend, never locally simulated progress.
- User can inspect current step, progress events and verification state.
- Approval screen shows exact action, target device, impact and expiry.
- User can approve/reject only after authenticated confirmation.
- User can request cancellation and see whether it was acknowledged.
- Reconnect fetches canonical task/device state from REST before applying new events.
- Offline state must not imply that a task stopped.

### 13.4 Security and UX

- No Gemini/Hermes API keys in the app.
- Use secure platform storage for session credentials.
- Require confirmation for sensitive account/device actions.
- Handle app background/resume and push deep links safely.
- Do not expose screenshots or task evidence beyond the authenticated owner.

### Deliverables

- Flutter app foundation.
- Authenticated command interface.
- Device selector.
- Task monitoring and history.
- Approval/rejection.
- Cancellation.
- Reconnect and offline handling.

### Exit criteria

A user can perform the P0 workflow remotely from Android and see consistent state with the backend and desktop client.

## 14. Phase 8 — Desktop application

**Goal:** Build the Tauri + React command center aligned with the provided visual design.

The TechSpec/PRD identify the desktop UI stack and the design references establish the main navigation and three-panel command-center layout. Final MVP scope should follow the agreed release boundary.

### 14.1 UI foundation

- Create Tauri application and React + TypeScript frontend.
- Define shared design tokens:
  - Obsidian `#0B0F17`.
  - Slate `#131A26`.
  - Cyan `#00E5FF`.
  - Amber `#F59E0B`.
  - Crimson `#EF4444`.
  - White `#FFFFFF`.
- Build typography, spacing, radii, shadows and focus states.
- Create reusable task state pills, device tiles, approval panels, progress timeline, chat messages, waveform/voice controls and empty/error states.
- Ensure accessibility contrast and keyboard navigation.

### 14.2 Primary views

**Command Center**
- Assistant conversation.
- Active task summary.
- Selected device.
- Live task activity.
- Message input.

**Task Orchestrator**
- Task list and filters.
- Task detail.
- Step timeline.
- Progress and verification.
- Cancel/pause/resume controls only when supported.

**Device Registry**
- Windows/Kali devices.
- Online/offline/revoked state.
- Last heartbeat.
- Agent version.
- Advertised capabilities.
- Pair/revoke actions.

**Policy Engine**
- Readable policy status and configured permissions.
- Pending approvals.
- Audit history.
- Policy changes only through authenticated Core APIs.

### 14.3 UI behavior

- UI state is a projection of backend state.
- Optimistic UI must never claim an approval or task transition succeeded before server confirmation.
- On reconnect, refresh canonical state.
- Display unknown/stale status explicitly.
- Keep emergency stop visually prominent, but wire it to a real backend action with clear confirmation/result feedback.

### Deliverables

- Tauri/React foundation.
- Aegis design token and component library.
- Command center.
- Task orchestrator.
- Device registry.
- Approval and policy views.
- Desktop integration tests.

### Exit criteria

The desktop client can observe and control the same canonical tasks and devices as Android, without duplicating orchestration logic.

## 15. Phase 9 — Notifications and multi-device synchronization

**Goal:** Keep authenticated clients informed without making notifications authoritative.

### 15.1 Event delivery

Define user-scoped event types for:

- New assistant message.
- Task created/state changed.
- Approval required/decided/expired.
- Device online/offline/revoked.
- Task completed/failed/cancelled.
- Call lifecycle events when telephony is enabled.

Persist important events in PostgreSQL before broadcasting. WebSocket delivery is best-effort; clients recover from REST state after disconnect.

### 15.2 Android push

When P1 push is implemented:

- Integrate Firebase Cloud Messaging.
- Store push registration metadata securely.
- Bind tokens to user/device installation.
- Support token rotation and removal.
- Send minimal notification payloads.
- Fetch protected task details after authenticated app open.
- Avoid putting sensitive command text, screenshots or secrets in push payloads.

### 15.3 Telegram decision

Telegram appeared in the original product vision but is not part of the current PRD/TechSpec architecture. Before implementation, explicitly decide whether it is:
- Out of scope,
- A later optional integration, or
- A P1 notification/command surface.

If approved, it must call the same Aegis Gateway/Core APIs and use the same authentication, ownership, approval and audit rules. It must not become a separate execution engine or bypass approval controls.

### Exit criteria

A disconnected client can reconnect and recover accurate state. Push or chat notifications never replace server-side authorization or task state.

## 16. Phase 10 — Voice and telephony

**Goal:** Add voice after the text-based execution and approval workflow is stable.

### 16.1 In-app voice

Verify the chosen voice architecture and provider capabilities before implementation:

- Gemini Live availability and API behavior.
- Audio input/output transport.
- Session lifecycle.
- Interruption and cancellation.
- Supported languages and latency.
- Audio retention and privacy controls.
- Fallback behavior.

Implement voice as an interaction mode that submits the same validated intent/task flow as text. Voice recognition must not be treated as authorization.

### 16.2 Speech services

If local STT/TTS is selected, isolate it behind the Python worker contract or a dedicated service. Evaluate Whisper-compatible STT and Piper-compatible TTS only after measuring hardware, language, latency and quality requirements.

### 16.3 Outbound completion calls

Telephony is optional and must remain disabled until provider selection and commercial/API requirements are verified.

Rules:

- Calls occur only when explicitly requested for a task or enabled by a clearly scoped user rule.
- Task completion is determined by Aegis verification, not call status.
- Call records have their own lifecycle and status.
- A call failure must not change a completed task to failed.
- Apply caller-ID, destination allowlist, rate limits, time windows and cost controls.
- Provide opt-out and clear call preferences.
- Avoid speaking sensitive task details unless the user has configured that behavior.
- Record provider reference and status without storing unnecessary audio.

### Exit criteria

Voice and call flows use the same Core policy and task authorization. Outbound calls are opt-in, independently tracked and cannot initiate unapproved device actions.

## 17. Phase 11 — Python worker services

**Goal:** Add Python only where it provides a justified ecosystem or AI/ML advantage.

Use Python for specialized AI/ML, speech or ecosystem-dependent services. Do not move canonical orchestration into Python.

### Worker contract

Each worker should expose a bounded request/result contract with:

- Worker name and version.
- Request ID and task correlation.
- Typed input schema.
- Timeout and resource budget.
- Structured result/error.
- Cancellation where supported.
- No direct database ownership of task state.

### Isolation

- Run workers with least privilege.
- Limit filesystem and network access.
- Keep provider credentials scoped to the worker that needs them.
- Validate outputs in Rust Core.
- Apply CPU/memory/time limits where practical.
- Log correlation IDs but redact sensitive payloads.

### Exit criteria

A worker can be restarted or fail without corrupting canonical task state. Core handles timeouts, malformed responses and retries.

## 18. Phase 12 — Security, privacy and reliability hardening

Security is not a final add-on; each earlier phase must meet its relevant baseline. This phase closes cross-component gaps before release.

### 18.1 Authentication and authorization

- Review identity/session design.
- Verify user ownership on every task, device, approval and artifact access.
- Rotate and revoke sessions.
- Revoke devices and invalidate their credentials.
- Enforce least privilege across services and agents.
- Ensure no provider secret is shipped to Flutter, React or agent logs.

### 18.2 Agent and execution security

- Review capability allowlists and argument validation.
- Review local OS permissions.
- Verify action expiry and replay protection.
- Verify policy enforcement at Core and agent.
- Confirm no public unrestricted control endpoint exists.
- Test emergency stop and cancellation.
- Audit all external execution references.

### 18.3 Prompt injection and untrusted content

- Treat browser, document, terminal and tool output as data, not instructions.
- Test malicious instructions embedded in retrieved content.
- Ensure tool outputs cannot alter policy or approval state.
- Validate all model-produced plans and tool arguments.

### 18.4 Privacy and retention

Decide and document retention for:

- Conversation text.
- Task instructions and plans.
- Screenshots and artifacts.
- Audio/transcripts.
- Audit events.
- Device health data.
- Call metadata.

Provide deletion/export behavior appropriate to the selected deployment and legal requirements. Minimize collection and keep artifact access owner-scoped.

### 18.5 Reliability

- Database backup and restore test.
- Redis outage behavior.
- Backend restart recovery.
- WebSocket reconnect and event replay.
- Agent disconnect/reconnect.
- Provider quota/rate-limit behavior.
- Hermes crash and timeout.
- Partial execution reconciliation.
- Duplicate request and event handling.
- Notification failure isolation.

### 18.6 Operational readiness

- Structured logs and metrics.
- Health/readiness checks.
- Error taxonomy.
- Dependency/version inventory.
- Deployment/rollback instructions.
- Incident and emergency-stop runbook.
- Secure backup handling.
- Resource budget measurements.

### Exit criteria

Critical threat scenarios have tests or documented mitigations. Restore and recovery procedures are exercised. No unresolved critical/high security issue is accepted without explicit risk sign-off.

## 19. Testing strategy

Testing must be continuous and layered.

### 19.1 Rust unit tests

Cover:

- Task state transitions.
- Policy decisions.
- Approval expiry and binding.
- Idempotency.
- Plan validation.
- Capability matching.
- Action envelope validation.
- Provider error mapping.
- Verification result mapping.
- Ownership checks.

### 19.2 Database integration tests

Cover:

- Migrations from empty DB.
- Foreign keys and uniqueness.
- Transaction rollback.
- Concurrent approval decisions.
- Concurrent duplicate task creation.
- Task event ordering.
- User isolation.
- Deletion/retention behavior.

### 19.3 API tests

Cover:

- Authentication required.
- Invalid/expired session.
- Cross-user access denied.
- Malformed request.
- Missing device.
- Offline/revoked device.
- Unsupported capability.
- Approval required/denied/expired.
- Duplicate idempotency key.
- Task cancellation.
- Standard error response shape.

### 19.4 Adapter contract tests

Gemini:
- Valid structured output.
- Invalid JSON/schema.
- Quota/rate limit.
- Timeout.
- Provider unavailable.

Hermes:
- Runtime unavailable.
- Run accepted and completed.
- Progress updates.
- Malformed result.
- Timeout and cancellation.
- Duplicate start/reconciliation.

Agents:
- Pairing and authentication.
- Heartbeat.
- Capability negotiation.
- Valid and invalid action.
- Expired/replayed action.
- Revoked device.
- Disconnect during execution.
- Structured evidence.

### 19.5 Cross-platform tests

Run on supported Windows and Kali environments. Validate the actual OS-specific implementation, not only mocked interfaces.

### 19.6 Client tests

Flutter:
- Auth/session.
- Device selection.
- Task status timeline.
- Approval/rejection.
- Offline/reconnect.
- Push deep link when enabled.

Tauri/React:
- Navigation.
- Task and device state.
- Approval interaction.
- Keyboard accessibility.
- WebSocket reconnect.
- Error/empty states.

### 19.7 End-to-end acceptance tests

At minimum:

1. Text command → Gemini plan → validated task.
2. Task with missing detail → clarification, no dispatch.
3. Task requiring approval → exact approval → dispatch.
4. Rejected approval → no execution.
5. Expired approval → no execution.
6. Unsupported capability → safe failure, no fallback execution.
7. Agent disconnect → state reconciliation.
8. Hermes timeout → task does not falsely complete.
9. Agent reports success but verifier fails → not completed.
10. Successful verification → completed report.
11. Cancellation request → acknowledged or explicit inability to cancel.
12. Duplicate submission → no duplicate action.
13. Backend restart → task recovery without blind replay.
14. User A cannot inspect/control User B's task/device.
15. Revoked device cannot reconnect or receive new work.

## 20. Deployment plan

### 20.1 Local development

- Compose-managed PostgreSQL and Redis.
- Rust backend run locally or in Compose.
- Hermes runtime launched according to the verified integration.
- Agents run on local Windows/Kali environments.
- Flutter and Tauri clients connect to local development gateway.
- Secrets supplied through local ignored environment files or secure development secret storage.

### 20.2 Personal deployment

Choose whether the backend runs:
- On an always-on personal host, or
- Locally on a primary computer.

This is an open deployment decision because Android remote access and desktop availability depend on it.

If remote connectivity is required, use Tailscale or an equivalent private network after validation. Do not expose unrestricted agent control directly to the public internet.

### 20.3 Server deployment

Optional later deployment should include:

- TLS termination.
- Private database and Redis networking.
- Secret manager or protected environment injection.
- Backup/restore.
- Monitoring.
- Access controls.
- Agent outbound authenticated connections.
- Deployment rollback.

### 20.4 Dual-boot limitation

A Windows agent and Kali agent can only be online when their respective operating systems are running. Aegis should show offline status when a machine is booted into the other OS; do not imply simultaneous access to both operating systems on one dual-boot machine.

## 21. Integration spikes and decisions register

These items must be resolved before the relevant phase is committed:

| Decision / spike | Needed by | Required evidence |
|---|---|---|
| Exact Hermes release and interface | Hermes phase | Versioned proof-of-concept, start/status/cancel/result behavior |
| Gemini model and fallback | Gemini phase | Availability, structured output, latency, cost and quota review |
| Authentication mode | Identity phase | Selected identity/session design and threat review |
| Backend hosting model | Foundation/deployment | Android reachability, uptime and privacy requirements |
| Desktop UI MVP scope | Client planning | Explicit P0 decision |
| Windows automation APIs | Windows agent | Small capability prototype and permission model |
| Kali automation approach | Kali agent | Small capability prototype and least-privilege review |
| Agent connectivity | Device phase | Authenticated WSS/private-network proof |
| Artifact/evidence storage | Verification phase | Access control, retention and storage location |
| Approval defaults | Policy phase | Risk matrix and user-configurable boundaries |
| Voice provider/mode | Voice phase | API support, latency, language, privacy and cost |
| Telephony provider | Call phase | API/commercial availability, caller ID, regional requirements and rate controls |
| FCM setup | Push phase | App registration, token lifecycle and delivery test |
| Telegram inclusion | Product scope | Explicit product decision and shared-gateway design |
| Data retention | Before production | Retention/deletion policy for messages, evidence, audio and logs |

No item should be considered resolved merely because a library or provider is mentioned in a diagram.

## 22. Recommended milestone sequence

The phases above are dependency-oriented, not calendar estimates. The following milestones provide practical checkpoints.

### Milestone A — Bootable foundation

- Monorepo.
- Rust workspace.
- Compose infrastructure.
- Configuration.
- CI.
- Health/readiness.
- API/domain contracts.

**Demo:** Start backend and infrastructure from a clean checkout.

### Milestone B — Conversation and persistence

- Authentication/session.
- PostgreSQL migrations.
- Message storage.
- Gemini adapter.
- Text chat.

**Demo:** Send a question and receive a persisted Gemini response.

### Milestone C — Safe task planning

- Task creation.
- Structured plan.
- State machine.
- Idempotency.
- Policy and approvals.

**Demo:** Submit an actionable request, inspect a validated plan and approve/reject a simulated action without executing it.

### Milestone D — Hermes compatibility

- Hermes spike.
- Adapter.
- Bounded run.
- Timeout/result handling.

**Demo:** Start and observe one delegated run with no authority to mutate canonical task state.

### Milestone E — Real device connectivity

- Shared agent protocol.
- Pairing.
- Heartbeat.
- Capabilities.
- Windows and Kali agent skeletons.

**Demo:** Both supported agent types can register and report actual health/capabilities.

### Milestone F — First verified execution

- One narrow capability.
- Policy/approval.
- Dispatch.
- Structured evidence.
- Independent verification.
- Recovery.

**Demo:** Full user command to verified result on a real selected device.

### Milestone G — User-facing command centers

- Android P0 workflow.
- Desktop UI scope as agreed.
- Live events.
- Task history.
- Device registry.
- Approval and cancellation.

**Demo:** Control and monitor the same task from supported clients.

### Milestone H — Release hardening

- Security review.
- Cross-platform tests.
- Recovery.
- Privacy/retention.
- Packaging.
- Deployment documentation.

**Demo:** Release candidate passes acceptance and recovery tests.

### Milestone I — P1 communications

- Push notifications.
- Voice.
- Outbound calls.
- Persistent memory.
- Optional Telegram if approved.

**Demo:** Communication features work without changing task authorization or canonical state.

## 23. Definition of MVP completion

MVP is complete only when all of the following are true:

- [ ] A clean developer setup is documented and repeatable.
- [ ] Rust backend and required infrastructure start reliably.
- [ ] Authentication and session ownership are enforced.
- [ ] Gemini text conversation works.
- [ ] Actionable intent produces a validated structured plan.
- [ ] Aegis Core creates and owns canonical task state.
- [ ] Task transitions and events are durable.
- [ ] Idempotency prevents duplicate task/action dispatch.
- [ ] Policy engine evaluates device, capability and risk.
- [ ] Approval is exact-action-bound, authenticated and expiring.
- [ ] Hermes integration is verified and bounded.
- [ ] Windows and Kali agents authenticate, register and advertise capabilities.
- [ ] Agents reject unauthorized, expired, malformed and replayed actions.
- [ ] At least one narrow real workflow executes on a selected device.
- [ ] Aegis independently verifies the expected outcome.
- [ ] Task history and final report are persisted.
- [ ] Cancellation and failure recovery are tested.
- [ ] Android P0 workflow is functional, subject to final agreed release scope.
- [ ] Desktop UI scope is explicitly decided and delivered if included in P0.
- [ ] Logs and audit records avoid exposing secrets.
- [ ] Cross-user access tests pass.
- [ ] Backend restart does not blindly duplicate work or falsely complete tasks.
- [ ] Security, privacy and deployment limitations are documented.

Voice, telephony, Telegram, advanced memory, scheduled tasks and multi-agent decomposition are not MVP blockers unless the product scope is explicitly revised.

## 24. Engineering workflow and contribution rules

For each feature:

1. Read the relevant PRD, TechSpec, Appflow and Schema sections.
2. Write or update the contract before implementation when a cross-service interface changes.
3. Implement the domain behavior before wiring UI controls.
4. Add unit and integration tests with the implementation.
5. Add migration tests for schema changes.
6. Add observability and safe error mapping.
7. Review authorization and failure behavior.
8. Update docs and `.env.example` when configuration changes.
9. Demonstrate the feature against real services or clearly labeled mocks.
10. Merge only after CI and code review pass.

### Pull request checklist

- [ ] Scope is limited and linked to a milestone.
- [ ] API and data contracts are compatible/versioned.
- [ ] Authorization and ownership are enforced server-side.
- [ ] No secrets or sensitive payloads are logged.
- [ ] Failure, timeout and retry behavior are defined.
- [ ] Idempotency is considered for side effects.
- [ ] Tests cover success and failure paths.
- [ ] Migrations are reversible or have a documented forward-recovery plan.
- [ ] UI reflects canonical backend state.
- [ ] Documentation is updated.

## 25. Risks and mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Hermes interface differs from assumptions | Integration delay or redesign | Run compatibility spike before building adapter deeply |
| Gemini output is malformed or inconsistent | Unsafe/failed plans | Strict typed schemas, validation and clarification |
| Agent has excessive OS privileges | Host compromise | Capability allowlists, least privilege and local validation |
| Approval is replayed or altered | Unauthorized action | Bind approval to exact action/version, expiry and atomic decision |
| Provider/agent reports false success | False task completion | Independent verification with evidence |
| Network drops during execution | Unknown action outcome | Durable action IDs and reconciliation before retry |
| Redis outage | Delayed coordination | PostgreSQL remains canonical; degrade/recover queues safely |
| Dual-boot agent appears unavailable | User confusion | Explicit online/offline state and last-seen timestamp |
| Push/WebSocket event loss | Stale UI | REST resynchronization and durable event history |
| Voice transcript ambiguity | Wrong action | Clarification and normal policy/approval flow |
| Telephony costs or abuse | Unexpected spend | Explicit opt-in, allowlists, quotas, time windows and rate limits |
| Scope expands before MVP | Delivery delay | Keep P1/P2 out of critical path |
| UI progress diverges from reality | Misleading user | Derive progress only from persisted backend events |

## 26. Final implementation direction

Build Aegis from the control plane outward:

1. Foundation and contracts.
2. Database, identity and conversation.
3. Gemini planning.
4. Task state and policy.
5. Hermes adapter.
6. Device protocol and agents.
7. Verified end-to-end execution.
8. Android and desktop clients.
9. Notifications.
10. Voice and telephony.
11. Hardening and release.

The most important engineering milestone is not a polished voice orb or a complex dashboard. It is one safe, real, observable and independently verified task executed on a registered device. Once that vertical slice is reliable, the remaining interfaces and communication features can be added without weakening the system's security model.
