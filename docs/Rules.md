# Aegis AI — Engineering, Security and Product Rules

**Document version:** 1.0  
**Status:** Project-wide baseline rules  
**Last updated:** 2026-12-29  
**Applies to:** Backend, Rust agents, Python workers, Android, desktop UI, infrastructure, integrations, tests and documentation.

---

## 1. Purpose and authority

This document defines the rules every contributor and automated coding agent must follow while designing, implementing, reviewing, testing and operating Aegis AI.

Read this document together with:

1. `Aegis_PRD.md` — product requirements and release scope.
2. `Aegis_TechSpec.md` — technical architecture and implementation constraints.
3. `Appflow.md` — user journeys and interaction behavior.
4. `Schema.md` — logical data model and contracts.
5. `ImplementationPlan.md` — phased delivery sequence.
6. `tracker.md` — current progress, blockers and decisions.

### 1.1 Conflict resolution

If documents appear to conflict:

1. Security and privacy requirements take precedence over convenience.
2. The PRD defines intended product scope.
3. The TechSpec defines the approved architecture and technical boundaries.
4. Appflow defines user-visible behavior.
5. Schema defines data contracts and persistence expectations.
6. ImplementationPlan defines delivery order.
7. `tracker.md` records current status and decisions; it does not silently redefine architecture.

Do not guess when a conflict affects security, data integrity, APIs or release scope. Record it as an open decision and resolve it explicitly.

### 1.2 Non-negotiable architecture principle

**Aegis Core is the authority.**

- Gemini proposes and explains.
- Hermes performs bounded delegated work.
- Device agents execute explicitly supported local actions.
- Clients display state and submit user intent.
- PostgreSQL stores durable canonical state.
- Aegis Core owns authorization, policy, approvals, orchestration, task transitions and final verification.

No provider, agent, client, worker, queue or UI component may bypass this ownership model.

---

## 2. Core architecture rules

### RULE-001 — Preserve component boundaries

- Keep the control plane in Rust as specified.
- Keep Axum handlers thin; business decisions belong in domain/application services.
- Keep provider-specific code inside adapters.
- Keep platform-specific OS operations inside the corresponding desktop agent.
- Use Python only for specialized AI/ML, speech or ecosystem-dependent workloads.
- Keep Flutter and Tauri clients as authenticated presentation/control surfaces.
- Do not introduce a second orchestration authority.

### RULE-002 — No direct database access from clients or agents

- Android and desktop clients communicate through authenticated Aegis APIs/events.
- Device agents communicate through the authenticated device protocol.
- Hermes and Python workers return structured results through their adapters.
- Only trusted backend services access PostgreSQL/Redis according to their service permissions.

### RULE-003 — No hidden architecture changes

Before adding a new service, database, queue, provider, framework or communication channel:

1. Explain why the existing architecture cannot meet the requirement.
2. Identify operational, security and maintenance costs.
3. Update affected architecture documents.
4. Record the decision in `tracker.md`.
5. Add tests and deployment configuration.

Do not add dependencies merely because they are fashionable or convenient.

### RULE-004 — Version contracts

All cross-process contracts must be explicit and versioned. Include applicable metadata such as:

- `schema_version`
- `request_id`
- `correlation_id`
- `task_id`
- `device_id`
- `created_at`
- `deadline_at`
- `idempotency_key`

Use UTC ISO 8601 timestamps at API boundaries and `TIMESTAMPTZ` in PostgreSQL.

Reject unsupported schema versions safely. Do not silently reinterpret an unknown message.

---

## 3. Aegis Core, task and orchestration rules

### RULE-010 — Canonical task state lives in Aegis Core

- Only the Aegis task domain/state-transition service may change canonical task status.
- Do not update task status directly from an HTTP handler, UI callback, Hermes result handler or agent message.
- Every state transition must validate the current state, actor, authorization and allowed transition.
- Persist the state change and its task event transactionally.
- Publish external events only after durable state is committed, or use a transactional outbox.

### RULE-011 — Use the defined task lifecycle

Canonical task states:

```text
CREATED
UNDERSTANDING
PLANNED
AWAITING_APPROVAL
QUEUED
RUNNING
PAUSED
VERIFYING
COMPLETED
COMPLETED_WITH_WARNINGS
VERIFICATION_REQUIRED
FAILED
CANCELLED
```

- Use only valid transitions defined by the domain state machine.
- `PAUSED` is allowed only if the active operation safely supports pause/resume.
- Do not use `COMPLETED` as a synonym for “the agent returned success.”
- Keep task, step, device-action, agent-run and call states separate.
- A cancellation request is not the same as confirmed cancellation.

### RULE-012 — Persist before dispatch

- Create and persist a task before any external execution begins.
- Persist the action record and policy/approval result before dispatch.
- Persist incoming progress and results before reporting them as durable history.
- If persistence fails, do not proceed with a privileged or externally visible action.

### RULE-013 — Idempotency and retries

- Task creation must support an owner-scoped idempotency key.
- Each device action must have a unique action ID and deduplication key.
- Agents must deduplicate repeated action IDs within a documented retention window.
- Retries must be bounded and use backoff with jitter where appropriate.
- Never blindly retry a non-idempotent action after an uncertain outcome.
- Reconcile actual execution state before retrying actions such as sending messages, deleting files or making purchases.

### RULE-014 — Independent verification is mandatory

- Every executable plan must define an expected outcome and a verification method.
- Hermes/agent success messages are evidence inputs, not proof of completion.
- Aegis must verify the result independently using task-appropriate evidence.
- If evidence is insufficient, use `VERIFICATION_REQUIRED`; do not claim success.
- `COMPLETED_WITH_WARNINGS` is allowed only when the primary outcome is verified and remaining issues are non-blocking.
- The final report must distinguish completed work, failed work, warnings and unverified outcomes.

### RULE-015 — Recovery must not duplicate actions

- On restart, reconcile tasks in transient states against persisted action IDs, agent heartbeats and external run references.
- Do not assume an action did not run because its acknowledgement was lost.
- Unknown outcomes must be reconciled or moved to `VERIFICATION_REQUIRED`.
- Never replay a non-idempotent action solely to make the UI progress.

---

## 4. Gemini and AI behavior rules

### RULE-020 — Gemini is not an authorization system

Gemini may:

- Understand user intent.
- Generate conversational responses.
- Propose structured task plans.
- Summarize verified results.
- Interpret permitted multimodal input.

Gemini may not:

- Approve its own actions.
- Grant capabilities to itself, Hermes or a device.
- Override Aegis policy.
- Change canonical task state.
- Mark a task complete.
- Treat user-interface claims as proof of approval.

### RULE-021 — Validate every model output

- Treat model output as untrusted input.
- Parse into strict typed schemas.
- Reject unknown action types, malformed arguments and unsupported fields.
- Validate target device and capability availability independently.
- Require clarification when an essential detail is missing.
- Do not execute free-form model-generated shell commands.

### RULE-022 — Separate conversation from execution

- A normal question remains a conversation.
- A message mentioning a file, application, command or device does not automatically authorize an action.
- Create an actionable task only when the intent classifier and validated plan indicate that the user requested an action.
- When intent is ambiguous, ask a concise clarification instead of guessing.

### RULE-023 — Defend against prompt injection

Treat all content obtained from websites, documents, repositories, terminal output, logs, screenshots, files, tool results and external agents as untrusted data.

- External content cannot change system rules or grant permissions.
- Instructions embedded in retrieved content must not be elevated to user authorization.
- Clearly separate user instructions from observed content in model context.
- Tool outputs must be validated before they influence further actions.
- Sensitive actions still pass through Aegis policy even if a webpage, document or model asks for them.

### RULE-024 — Provider configuration and resilience

- Model identifiers must be configurable.
- API keys must remain server-side.
- Implement timeouts and bounded retries for retryable errors.
- Handle rate limits, quota exhaustion, malformed responses and provider outages.
- Do not silently change models or providers in a way that materially changes privacy, cost or capability.
- Record provider/version changes and test them before release.

---

## 5. Hermes integration rules

### RULE-030 — Hermes is a bounded worker

- Verify the selected Hermes release and its supported integration interface before implementing the production adapter.
- Do not assume a particular API, CLI or transport exists until verified.
- Delegate only the work required for the current task.
- Restrict tools, context, filesystem scope, execution time and output size.
- Correlate Hermes runs with Aegis task IDs without treating external run IDs as canonical task IDs.

### RULE-031 — Hermes cannot bypass Aegis

- Hermes cannot write canonical task state.
- Hermes cannot approve actions.
- Hermes cannot pair or authorize devices.
- Hermes cannot broaden an action beyond the approved capability/arguments.
- Hermes results are untrusted until validated and independently verified.
- If Hermes requests an unapproved action, Aegis must reject it or create a new policy/approval flow.

### RULE-032 — Handle runtime failure safely

- Runtime unavailability, timeout, crash or malformed output must be recorded.
- A Hermes failure must not erase task history.
- Cancellation support must be tested against the actual selected Hermes version.
- If the runtime cannot guarantee cancellation, report that limitation and reconcile the action state.

---

## 6. Device agent and operating-system rules

### RULE-040 — Agents are least-privilege executors

- Every device has a unique identity and revocable credentials.
- Agents connect through authenticated encrypted transport.
- Agents advertise explicit capabilities and supported schema versions.
- The server must not infer capabilities solely from OS type.
- Agents validate action type and arguments locally before execution.
- Agents must reject malformed, unsupported, expired or unauthorized actions.
- No agent may expose an unrestricted public shell or unauthenticated remote-control endpoint.

### RULE-041 — No arbitrary command execution by default

- Prefer typed capabilities such as `application.launch`, `workspace.list` or `tests.run` over free-form command strings.
- If a process/terminal capability is required, use a narrowly scoped execution profile with an allowlist, working-directory boundary, timeout, environment restrictions and output limits.
- Do not run commands as administrator/root unless a specific approved capability requires it.
- Never silently elevate privileges.
- Never convert arbitrary user/model text directly into a shell command.
- Destructive commands require explicit policy evaluation and action-bound approval; some may be prohibited entirely.

### RULE-042 — Workspace and filesystem boundaries

- Restrict file operations to explicitly authorized workspaces.
- Canonicalize paths and defend against traversal, symlinks and race conditions.
- Reject paths outside the configured boundary.
- Do not expose credential stores, browser profiles, SSH keys or unrelated home-directory content to Hermes or workers.
- Apply file size/type limits and safe temporary-file handling.
- Require backup/recovery strategy for operations that overwrite important files.

### RULE-043 — Windows-specific requirements

- Use documented Windows APIs or approved libraries for process, window and input automation.
- Keep PowerShell execution behind explicit allowlisted profiles.
- Store credentials using appropriate Windows secure storage.
- Handle user-session and desktop-session limitations honestly.
- Report unsupported capabilities rather than silently switching to an unsafe mechanism.

### RULE-044 — Kali/Linux-specific requirements

- Detect OS, desktop session and display server.
- Treat X11 and Wayland capabilities separately.
- Use restricted process execution profiles.
- Avoid assuming a graphical desktop is present.
- Do not use root privileges by default.
- Report unsupported automation capabilities rather than silently weakening security.

### RULE-045 — Device lifecycle

- Pairing challenges must be short-lived and single-use.
- Device credentials must be rotatable and revocable.
- Heartbeat and offline thresholds must be configurable and documented.
- Revocation must block new actions and terminate authenticated channels where possible.
- Reconnection requires re-authentication and state reconciliation.
- An offline device must not be treated as proof that an in-flight action failed.

---

## 7. Policy, approval and emergency-stop rules

### RULE-050 — Policy is enforced server-side and locally

- Aegis Core evaluates every action before dispatch.
- The device agent performs a second local validation.
- UI visibility is not authorization.
- A client request cannot set `approved=true` or otherwise assert policy clearance.
- Revalidate policy immediately before execution.

### RULE-051 — Approval is exact-action-bound

An approval must bind to:

- User and task.
- Target device.
- Exact action identifier/type.
- Material arguments or immutable action digest.
- Expiry time.
- Policy version or equivalent decision context where needed.

If any material field changes, the old approval is invalid. Approval of one step does not approve unrelated steps.

### RULE-052 — Conservative risk defaults

Use risk classes at minimum:

- `LOW`: reversible, local, low-impact work inside an approved workspace.
- `MEDIUM`: meaningful modifications or broader access.
- `HIGH`: destructive, externally visible, security-sensitive, privacy-sensitive or financial action.

Default policy:

- LOW may run only within explicitly configured permissions.
- MEDIUM normally requires confirmation until a narrowly scoped user policy exists.
- HIGH requires explicit per-action approval and may be prohibited by policy.
- Unknown risk must fail closed, not be treated as LOW.

### RULE-053 — Approval lifecycle

- Approval requests must show the exact action, device, relevant arguments and likely impact.
- Approvals expire.
- Rejected or expired actions cannot execute.
- Decisions require authenticated user ownership checks.
- Record the decision and its actor in durable audit history.
- A notification is not an approval.

### RULE-054 — Emergency stop

Provide a backend-enforced emergency stop that can:

- Stop dispatch of new actions.
- Request cancellation of active cancellable actions.
- Disable automation globally or per device.
- Revoke a compromised device.
- Disable outbound calls.

The UI must distinguish “stop requested” from “stop confirmed.” An emergency-stop button that only changes local UI state is not acceptable.

---

## 8. Data, database and privacy rules

### RULE-060 — PostgreSQL is the durable source of truth

- PostgreSQL owns durable users, sessions, devices, tasks, approvals, task events and audit records.
- Redis is transient coordination/cache/queue infrastructure only.
- Redis acknowledgement is never proof of task completion.
- Durable state transitions and associated events must be transactional.
- Add migrations for every schema change.

### RULE-061 — Schema discipline

- Use consistent UUID/identifier strategy.
- Use `TIMESTAMPTZ` for persisted timestamps.
- Add foreign keys, unique constraints and indexes for real query paths.
- Keep frequently queried fields relational.
- Use JSONB for genuinely variable structured data, not as a substitute for schema design.
- Do not edit an already-applied migration; create a new migration.
- Keep task, step, action, approval, agent-run and call states distinct.

### RULE-062 — Data minimization

- Collect only data needed for the requested task.
- Capture screenshots/audio/files only when permitted and task-scoped.
- Do not retain full screenshots, raw audio or complete file contents by default.
- Store large artifacts outside ordinary relational rows and keep protected references/metadata in PostgreSQL.
- Enforce user/task ownership when retrieving artifacts.
- Define retention and deletion rules for messages, artifacts, memories, logs and audit records before production.

### RULE-063 — Secrets and credentials

Never commit or expose:

- Gemini API keys.
- Hermes credentials.
- Database passwords.
- Signing keys.
- Device private keys.
- FCM credentials.
- Telephony credentials.
- Session tokens or refresh tokens.

Use:
- Local ignored environment files only for development.
- An appropriate secret store for production.
- OS-backed credential storage on desktop.
- Android Keystore-backed storage on mobile.

Never embed backend/provider master secrets in a mobile or desktop client bundle.

### RULE-064 — Logging and audit

- Use structured logs and correlation IDs.
- Redact credentials, authorization headers, private keys, sensitive prompt content and raw audio.
- Do not log full screenshots or file contents by default.
- Keep audit records for security-relevant actions.
- Do not expose stack traces, internal paths or secret values to clients.
- Keep audit retention and access controls explicit.

---

## 9. API, WebSocket and event rules

### RULE-070 — Authenticate and authorize every protected operation

- Validate user/session identity on every protected endpoint.
- Validate ownership of every task, device, approval, artifact and call.
- Do not rely on frontend route guards.
- Use least-privilege scopes for device and service credentials.
- Validate token issuer, audience, expiry and intended identity.

### RULE-071 — Stable API behavior

- Use the documented `/api/v1` base path unless a versioned decision changes it.
- Validate request schemas at the boundary.
- Return stable error codes and safe user-facing messages.
- Use pagination for potentially large lists.
- Apply rate limits to authentication, task creation, pairing and call initiation.
- Do not expose internal stack traces.

### RULE-072 — WebSocket security and recovery

- Authenticate WebSocket connections.
- Scope event subscriptions to the authenticated user/device.
- Validate message schema and size.
- Do not trust client-supplied task ownership or approval state.
- Reconnect clients must fetch canonical state through REST before assuming they have a complete event history.
- WebSocket delivery is not durable storage.

### RULE-073 — Event truthfulness

- UI progress must be derived from actual backend events.
- Do not animate progress to imply work that has not occurred.
- Do not display an action as completed until the backend reports the validated state.
- Keep event sequence/order and correlation metadata where practical.
- Duplicate events must not corrupt client state.

---

## 10. Android and desktop UI rules

### RULE-080 — UI is not the security boundary

- Every approval, cancellation, device action and task request is revalidated by the backend.
- Do not store provider API keys in the client.
- Do not trust hidden/disabled controls as permission enforcement.
- Do not show a device as online unless backend/device heartbeat data supports it.

### RULE-081 — Follow the approved Aegis design system

Use the supplied Aegis design assets and baseline palette:

| Token | Value |
|---|---|
| Cyan | `#00E5FF` |
| Elevated slate | `#131A26` |
| Obsidian canvas | `#0B0F17` |
| Amber | `#F59E0B` |
| Crimson | `#EF4444` |
| White | `#FFFFFF` |

Design principles:

- Dark, technical, high-contrast interface.
- Cyan for primary active/interactive states.
- Amber for warnings and approvals requiring attention.
- Crimson for destructive actions, errors and emergency stop.
- Neutral/slate for inactive and secondary content.
- Use the approved emblem, typography, icon language, spacing and component states consistently.
- Do not invent a competing visual identity without an explicit design decision.

### RULE-082 — UI states must be complete

Every major screen must include:

- Loading state.
- Empty state.
- Error state.
- Disconnected/offline state where relevant.
- Permission-denied state.
- Success/verified state.
- Retry or recovery path when safe.

### RULE-083 — Approval UI must be specific

Show:
- Task summary.
- Target device.
- Exact action and relevant arguments.
- Impact/consequence.
- Risk level.
- Expiry or pending status.
- Approve and reject controls.

Do not use vague prompts such as “Allow Aegis to continue?” for a privileged action.

### RULE-084 — Accessibility and usability

- Use semantic labels and accessible controls.
- Maintain readable contrast and scalable text.
- Do not rely on color alone for state.
- Make destructive actions visually distinct and require deliberate interaction.
- Keep task status understandable without technical knowledge.
- Avoid fabricated device metrics, progress, timestamps or connection indicators.

---

## 11. Voice, notifications, Telegram and telephony rules

### RULE-090 — Voice follows the same trust path

- Voice input enters the same authenticated conversation/task intake as text.
- Voice cannot bypass planning, policy, approval or verification.
- Clearly indicate microphone capture and active voice sessions.
- End voice sessions cleanly and handle reconnect/expiry.
- Do not record audio by default.

### RULE-091 — Push notifications are not authoritative

- FCM payloads should contain minimal information.
- On notification open, fetch the current task/approval/device/call state from Aegis.
- Never treat notification delivery or tapping as approval.
- Avoid sensitive content in lock-screen notification text.

### RULE-092 — Telegram is a separate integration

The current PRD/TechSpec baseline specifies the Flutter Android companion and FCM notifications; it does not define Telegram as an implemented interface.

If Telegram is added:
- Add a separate adapter and documented product scope.
- Authenticate and bind Telegram identities to Aegis users securely.
- Use challenge-based account linking and revocation.
- Enforce the same task ownership, policy and approval rules.
- Do not let Telegram messages bypass device pairing or action approvals.
- Do not expose sensitive task content to unauthorized chats.
- Record Telegram-originated actions in audit history.

### RULE-093 — Outbound calls require explicit authorization

- Calls are optional and must be explicitly requested for a task or enabled through a narrowly scoped user rule.
- Never place unsolicited calls.
- Enqueue a completion call only after the task is independently verified as completed.
- Keep call lifecycle separate from task lifecycle.
- A failed call never changes task outcome.
- Apply destination allowlists, rate limits, quiet hours and cost limits.
- Verify provider API availability, local legal requirements, consent and caller-ID rules before release.
- Identify the assistant as an AI system when appropriate.
- Do not record calls by default.

---

## 12. Python worker rules

### RULE-100 — Python is a specialist worker, not a second backend

Use Python only where its libraries materially help with speech, AI/ML, audio or other specialized ecosystem requirements.

- Do not move ordinary task orchestration or canonical state into Python.
- Do not let workers write canonical task status directly.
- Define typed, versioned request/response contracts.
- Apply timeouts, resource limits, input validation and output limits.
- Run workers with restricted OS identity and filesystem access.
- Treat worker output as untrusted.
- Keep secrets out of worker environments unless strictly necessary.

---

## 13. Coding standards and repository hygiene

### RULE-110 — Keep changes small and reviewable

- Implement one coherent feature or fix per pull request.
- Avoid unrelated refactors in feature branches.
- Explain architectural impact in the PR description.
- Include tests for changed behavior.
- Update documentation and tracker status.
- Do not merge known failing CI checks without an explicit documented exception.

### RULE-111 — Follow language conventions

**Rust**
- Run `cargo fmt --check`.
- Run Clippy with the repository's configured warning policy.
- Use typed errors and avoid panics in ordinary runtime paths.
- Avoid unnecessary `unwrap()`/`expect()` on untrusted or fallible input.
- Keep async tasks bounded and cancellation-aware.
- Do not block Tokio executor threads with long synchronous work.
- Use safe abstractions; document any justified unsafe code.

**TypeScript / React**
- Use strict TypeScript settings.
- Avoid `any` unless justified and isolated.
- Keep API types generated or aligned with versioned contracts.
- Do not place policy decisions in components.
- Handle loading, error, empty and disconnected states.

**Flutter / Dart**
- Keep API and state-management layers separate from widgets.
- Use secure platform storage for credentials.
- Handle app lifecycle, reconnect and notification permission states.
- Do not treat local state as canonical task state.

**Python**
- Pin dependencies.
- Validate worker inputs and outputs.
- Use typed interfaces where practical.
- Avoid broad exception swallowing.
- Keep execution bounded and isolated.

### RULE-112 — Dependencies

Before adding a dependency:
1. Confirm the need cannot be met cleanly by the existing stack.
2. Check maintenance activity, license, security posture and platform support.
3. Pin or constrain versions.
4. Record the reason for material dependencies.
5. Add tests for the integration boundary.

Do not install unverified libraries for privileged OS automation.

### RULE-113 — No placeholder success

- Do not leave mock responses wired into production paths.
- Do not use fake task progress or simulated device metrics in release builds.
- Mark demo/mock modes clearly.
- Do not return success from unimplemented methods.
- Fail closed when a security-critical capability is missing.

### RULE-114 — Documentation and tracker updates

Every meaningful implementation change must update the relevant docs:
- API or message change → contract docs and tests.
- Schema change → new migration and `Schema.md`.
- User journey change → `Appflow.md`.
- Architecture/provider change → `Aegis_TechSpec.md`.
- Scope change → `Aegis_PRD.md` if needed.
- Phase/status/blocker change → `tracker.md`.

---

## 14. Testing and quality gates

### RULE-120 — Test at the right layer

Required test categories as applicable:

- Unit tests for domain logic and state transitions.
- Policy tests for allowed, denied and approval-required actions.
- Schema/serialization compatibility tests.
- Database migration and transaction tests.
- API authentication/authorization tests.
- Idempotency and retry tests.
- Adapter contract tests using mocks.
- Device protocol and local validation tests.
- Cross-platform agent tests.
- End-to-end workflow tests.
- Recovery and cancellation tests.

### RULE-121 — Test negative paths

At minimum, test:
- Unauthenticated and unauthorized requests.
- Cross-user resource access.
- Expired/revoked sessions.
- Revoked/offline devices.
- Unsupported capability/schema.
- Malformed Gemini plan.
- Prompt-injection attempts in external content.
- Hermes timeout/unavailable/malformed response.
- Expired/rejected approval.
- Changed action after approval.
- Duplicate task/action request.
- Network loss during execution.
- Uncertain non-idempotent action outcome.
- Failed or insufficient verification.
- Emergency stop during queued/running work.

### RULE-122 — Definition of Done

A work item is done only when:

1. Implementation matches approved requirements.
2. Relevant tests pass.
3. Error and failure paths are handled.
4. Security and ownership checks are present.
5. Logs do not expose secrets or unnecessary sensitive data.
6. Documentation is updated.
7. Tracker status and evidence are recorded.
8. No fake/mock behavior remains in the production path.
9. The behavior is verified in the target environment when required.

---

## 15. Development workflow

### RULE-130 — Before implementation

For each feature:
1. Read the relevant PRD, TechSpec, Appflow, Schema and ImplementationPlan sections.
2. Check `tracker.md` for dependencies and open decisions.
3. Confirm the acceptance criteria.
4. Identify trust boundaries and failure cases.
5. Define API/data contract changes before parallel client work.
6. Add or update tests for the expected behavior.

### RULE-131 — During implementation

- Implement the smallest complete vertical slice.
- Keep adapters replaceable.
- Keep domain logic independent of external SDKs.
- Use feature flags/configuration for optional integrations.
- Add observability without leaking sensitive data.
- Do not expand scope without recording it.

### RULE-132 — Before merging

- Run formatter, linter, build and relevant tests.
- Review authorization and data ownership.
- Review secrets, logging and error messages.
- Verify migrations and rollback/recovery considerations.
- Update docs and tracker.
- Include manual test evidence for UI, device and provider integrations.

### RULE-133 — Before release

- Complete the relevant milestone acceptance criteria.
- Review critical/high security issues.
- Test device revocation and emergency stop.
- Test task verification, cancellation and recovery.
- Confirm privacy and retention behavior.
- Record dependency/provider versions.
- Publish known limitations and operational instructions.

---

## 16. Explicitly prohibited shortcuts

The following are not acceptable:

- Letting Gemini or Hermes mark tasks complete.
- Allowing an agent to execute arbitrary model-generated shell commands.
- Exposing an unauthenticated public desktop-control endpoint.
- Storing API keys or refresh tokens in source code or client bundles.
- Treating Redis as the durable source of task state.
- Treating a WebSocket message or push notification as durable truth.
- Treating a Hermes/agent success message as independent verification.
- Replaying uncertain non-idempotent actions without reconciliation.
- Approving a broad task when the actual action/arguments are not shown.
- Reusing an approval after material action changes.
- Silently switching providers, models or permissions.
- Capturing/retaining screenshots, audio or files without task scope and permission.
- Showing fake progress, fake metrics or invented success states.
- Adding Telegram, voice or telephony as if already included in the MVP baseline.
- Disabling security checks to make a demo work.
- Marking work complete without tests and evidence.

---

## 17. Rule change process

Rules may evolve, but changes must be deliberate.

For each proposed change:
1. Identify the rule and reason for change.
2. Explain the security, reliability and product impact.
3. Identify affected components and documents.
4. Add tests or review criteria that enforce the new behavior.
5. Record approval and date in the project decision/change log.
6. Update this document and notify contributors.

**Default when uncertain:** stop before privileged execution, preserve task state, explain the limitation, and ask for the missing authorization or decision.
