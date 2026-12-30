# Aegis AI — Application Flow

**Document version:** 1.0  
**Status:** Initial product and interaction flow  
**Related documents:** `Aegis_PRD.md`, `Aegis_TechSpec.md`, `Schema.md`  
**Platforms:** Android (Flutter), Desktop (Tauri + React), Windows Agent, Kali Linux Agent

---

## 1. Purpose

This document describes how a user interacts with Aegis AI and how requests move through the application, Aegis Gateway, Aegis Core, Gemini, Hermes, device agents, verification, and notifications.

The flow is based on the Aegis PRD and Technical Specification. It does not make the UI responsible for orchestration or security decisions. **Aegis Core owns canonical task state, policy enforcement, approvals, and task outcomes.**

## 2. Product interaction model

Aegis has three user-facing interaction surfaces and a controlled execution layer:

| Surface / component | Primary responsibility |
|---|---|
| Android Companion — Flutter | Remote commands, device selection, task monitoring, approvals, cancellation, notifications |
| Desktop UI — Tauri + React + TypeScript | Conversation, device health, task orchestration view, approvals, task history, settings |
| Aegis Gateway — Rust / Axum | Authenticated REST API and WebSocket entry points |
| Aegis Core — Rust | Conversation coordination, canonical state, orchestration, policy, device registry and events |
| Windows / Kali Agents — Rust | Execute only supported and authorized local actions; report progress and evidence |

Gemini provides language understanding and planning. Hermes is a delegated execution runtime behind an Aegis adapter. Neither Gemini nor Hermes may bypass Aegis Core policy or become the source of truth for task state.

## 3. Navigation and screen structure

### 3.1 Desktop application

The desktop design reference defines these primary navigation areas:

1. **Command Center** — assistant conversation, active task summary, current device and live activity.
2. **Task Orchestrator** — task list, task details, execution timeline, progress, verification and task controls.
3. **Device Registry** — registered devices, connection/health state, capabilities, pairing and revocation.
4. **Policy Engine** — permission settings and policy visibility; actual enforcement remains in Aegis Core.

The command-center layout may use three working regions:

- **Device panel:** connected Windows/Kali devices, online state and permitted health information.
- **Task panel:** selected task, plan, steps, progress, status and approval state.
- **Assistant panel:** conversation, clarifications, progress explanations and final report.

### 3.2 Android companion

The Android app prioritizes fast remote operation:

1. **Conversation / Command** — enter a text instruction; voice controls appear when voice is enabled.
2. **Device selector** — choose a registered, available target device before dispatching a computer task.
3. **Active task** — status, progress timeline, current step, relevant task events and verification state.
4. **Approval request** — review the exact proposed action and approve or reject it.
5. **Task history** — inspect previous tasks, outcomes and summaries.
6. **Devices and settings** — connection status, capabilities, revocation, notification preferences and call preferences.

The Android app must not contain Gemini/Hermes provider secrets or long-lived backend secrets in plaintext.

## 4. Main user journey: ask a question

1. User opens the Android or desktop conversation surface.
2. Client authenticates with Aegis Gateway.
3. User submits a message.
4. Gateway validates the request and forwards it to Aegis Core.
5. Core sends the conversation request to Gemini through the Gemini adapter.
6. Core stores the user and assistant messages against the session.
7. The response is returned to the originating client and made available to the user's other authenticated clients as appropriate.

A question that does not request an action remains a conversation. It does not create a desktop execution task merely because it mentions an application, file, or device.

## 5. Main user journey: create and execute a task

```mermaid
flowchart TD
    A[User submits instruction] --> B[Authenticate and validate request]
    B --> C[Create durable task: CREATED]
    C --> D[Gemini interprets request]
    D --> E{Actionable task?}
    E -- No --> F[Return conversational response]
    E -- Yes --> G[Validate structured plan]
    G --> H{Essential detail missing?}
    H -- Yes --> I[Ask user for clarification]
    I --> D
    H -- No --> J[Resolve target device and capabilities]
    J --> K{Device available and capable?}
    K -- No --> L[Explain unavailable device/capability]
    K -- Yes --> M[Evaluate policy and risk]
    M --> N{Approval required?}
    N -- Yes --> O[Create approval and await decision]
    O --> P{Approved before expiry?}
    P -- No --> Q[Reject/expire action; update task]
    P -- Yes --> R[Queue approved work]
    N -- No --> R
    R --> S[Delegate via Hermes adapter and/or device agent]
    S --> T[Receive structured progress and results]
    T --> U[Persist task events and action results]
    U --> V[Independent verification]
    V --> W{Evidence passes?}
    W -- Yes --> X[COMPLETED or COMPLETED_WITH_WARNINGS]
    W -- No, recoverable --> Y[VERIFICATION_REQUIRED / reconcile]
    W -- No, failed --> Z[FAILED]
    X --> AA[Notify user and show final report]
    AA --> AB{Completion call explicitly requested/configured?}
    AB -- Yes --> AC[Enqueue separate call workflow]
    AB -- No --> AD[End]
    AC --> AD
```

### 5.1 Request intake and planning

- Client submits the instruction, interaction mode, and selected target device when relevant.
- Client-generated idempotency information is used to protect against duplicate task creation.
- Gateway authenticates the user and validates ownership of the selected device.
- Core creates the durable task before dispatching work.
- Gemini classifies the message and returns structured task intent/plan when execution is requested.
- Aegis validates the plan against its own schemas. Client-supplied approval claims are never trusted.
- If an essential detail is missing, Aegis asks a clarification question and does not dispatch an incomplete plan.

### 5.2 Device and capability resolution

- Core checks the selected device's registration, revocation state, last heartbeat and current connection.
- Core checks that the device advertises each required capability and supported schema version.
- The agent validates the received action locally as a second enforcement boundary.
- An unsupported action returns a capability error; the system must not silently substitute an unrestricted command.

### 5.3 Policy and approval

Actions are classified by risk. Low-risk actions may run automatically within configured permissions. Sensitive, destructive, externally visible or security-relevant actions normally require explicit approval unless a narrowly scoped user policy permits them.

An approval screen must identify:

- The task and target device.
- The exact proposed action (not merely a broad task description).
- Relevant arguments or command summary.
- Material impact/consequence.
- Expiry or decision status.

Approval is bound to the exact action and expires. Approving one action does not authorize unrelated actions. Rejection or expiry blocks the corresponding action.

### 5.4 Execution and live updates

- Approved work is queued and dispatched through the orchestrator.
- Hermes may execute delegated workflow steps through the Hermes adapter; device actions are sent to the appropriate authenticated agent.
- Agents emit structured started, progress, succeeded, failed or cancelled events.
- Core persists task events and updates canonical task state.
- Desktop and Android clients receive user-scoped updates through the event channel/WebSocket and can refresh from REST endpoints after reconnecting.
- UI progress is derived from backend events; it must not be simulated or independently advanced by the client.

### 5.5 Verification and completion

Each task plan should define an expected outcome and one or more suitable verifiers. Examples include process exit code and test report, file existence and metadata, application/process state, or build artifact checks.

- Hermes/agent success messages are not sufficient proof.
- Core evaluates task-specific evidence.
- A task is marked `COMPLETED` only when verification passes.
- If verification passes with known non-blocking issues, use `COMPLETED_WITH_WARNINGS`.
- If evidence is insufficient or execution state cannot be reconciled, use `VERIFICATION_REQUIRED`.
- The final report summarizes attempted work, successful work, changes, verification evidence/references and remaining issues.

## 6. Task lifecycle and UI states

Canonical lifecycle:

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

`PAUSED` is allowed only where the active task/step supports safe pause and resume.

| Backend state | User-facing presentation | Available interaction |
|---|---|---|
| CREATED | Creating task | View task once available |
| UNDERSTANDING | Understanding request | Provide clarification if asked |
| PLANNED | Plan ready | Review plan; wait for approval if required |
| AWAITING_APPROVAL | Awaiting approval | Approve or reject exact action |
| QUEUED | Queued | Cancel |
| RUNNING | Running / executing | View progress; pause if supported; cancel |
| PAUSED | Paused | Resume or cancel |
| VERIFYING | Verifying result | View verification progress |
| COMPLETED | Completed | View final report/evidence |
| COMPLETED_WITH_WARNINGS | Completed with warnings | Review warnings and report |
| VERIFICATION_REQUIRED | Verification required | Review issue or provide intervention |
| FAILED | Failed | Review safe error and next step |
| CANCELLED | Cancelled | Review what completed before cancellation |

A cancellation request must be recorded even when an in-progress operation cannot be interrupted immediately. The UI should distinguish cancellation requested from cancellation confirmed when needed.

## 7. Task controls

### Cancel

1. User selects Cancel.
2. Client submits `POST /api/v1/tasks/{task_id}/cancel`.
3. Core validates ownership and current task state.
4. Core records the request and signals the orchestrator/agent to stop queued or cancellable work.
5. Core reconciles any action already in progress and updates task events/state.
6. Client receives the confirmed outcome and any action that could not be interrupted immediately.

### Pause and resume

Pause/resume are available only when the current execution step supports safe interruption and continuation. Resume is allowed only for an eligible paused task after state, device availability and policy are revalidated. The UI must not promise pause/resume for arbitrary terminal commands or non-interruptible operations.

## 8. Device lifecycle

```mermaid
flowchart TD
    A[User starts device pairing] --> B[Gateway creates short-lived pairing challenge]
    B --> C[Agent completes authenticated pairing]
    C --> D[Device identity stored]
    D --> E[Agent opens outbound authenticated WSS]
    E --> F[Register OS, version, capabilities, health]
    F --> G[Connected / heartbeat updates]
    G --> H{Connection lost?}
    H -- No --> G
    H -- Yes --> I[Mark disconnected after heartbeat policy]
    I --> J[Agent reconnects and re-authenticates]
    J --> K[Reconcile device/task state]
    K --> G
    D --> L[User revokes device]
    L --> M[Reject future sessions/actions; close active channel]
```

Device details shown to the user should include a recognizable name, platform, agent version, connection state, last-seen time and supported capabilities. Resource metrics may be displayed only when actually reported by the agent and permitted by the privacy model.

A disconnected device does not automatically mean a task failed. Core applies timeout and recovery policy, checks execution references and reconciles before deciding whether a task can safely resume. It must not repeat an action merely because an acknowledgement was lost.

## 9. Approval lifecycle

```mermaid
flowchart TD
    A[Policy evaluates planned action] --> B{Approval required?}
    B -- No --> C[Action may proceed within policy]
    B -- Yes --> D[Create action-bound approval]
    D --> E[Notify authenticated user clients]
    E --> F{User decision before expiry?}
    F -- Approve --> G[Revalidate task, action, expiry and policy]
    G --> H[Authorize only the bound action]
    F -- Reject --> I[Block action and record decision]
    F -- Expire --> J[Block action and record expiry]
```

Approval endpoints:

- `GET /api/v1/approvals`
- `POST /api/v1/approvals/{approval_id}/approve`
- `POST /api/v1/approvals/{approval_id}/reject`

Every decision verifies user ownership, expiry, action binding and current task state.

## 10. Voice and outbound call flow

### 10.1 In-app voice (P1)

1. User explicitly starts a voice session.
2. Client requests an authenticated voice session.
3. UI clearly indicates active microphone/audio capture.
4. Voice service handles the selected speech/voice provider path (for example Gemini Live or compatible provider; local STT/TTS may be used where selected).
5. Recognized user input enters the same conversation/task intake and policy flow as text.
6. User can end the session; session state is recorded.

Voice must not bypass task planning, approvals, device policy or verification.

### 10.2 Completion phone call (P1)

1. User explicitly requests a call for a task or enables a narrowly defined configured rule.
2. Aegis records the call request/preferences separately from task state.
3. Task reaches verified completion.
4. Only then may the call workflow be enqueued.
5. Voice service/telephony provider attempts the authorized destination.
6. If connected, the assistant gives a concise task summary and may converse naturally; it identifies itself as an AI assistant when appropriate.
7. Call outcome is recorded in `call_records` and shown separately from task outcome.

Call lifecycle:

`CALL_NOT_REQUESTED -> CALL_PENDING -> CALLING -> CALL_CONNECTED -> CALL_COMPLETED`

Alternative terminal states: `CALL_FAILED`, `CALL_CANCELLED`.

A failed call never changes a successfully completed task to failed. Calls are optional, may incur charges and must not be unsolicited.

## 11. Notifications

Android push notifications (FCM) are planned for task, approval, device and call-status events. Notification delivery is an alerting channel, not the source of truth. On opening a notification, the client fetches the current task/approval/device/call state from Aegis.

Telegram is not specified as an implemented channel in the current PRD/TechSpec baseline. If Telegram is retained as a requirement, add it as a separately scoped notification/command adapter with its own authentication and authorization review; do not treat it as already included in the Flutter/FCM flow.

## 12. API and event touchpoints

Base REST path: `/api/v1`.

| Area | Main endpoints |
|---|---|
| Authentication | `POST /auth/login`, `/auth/refresh`, `/auth/logout`; `GET /me` |
| Conversation | `POST /chat` |
| Tasks | `POST /tasks`, `GET /tasks`, `GET /tasks/{task_id}`, `GET /tasks/{task_id}/events`, task `cancel`, `pause`, `resume` |
| Devices | `GET /devices`, pairing create/complete, device detail, revoke, capabilities |
| Approvals | `GET /approvals`, approve, reject |
| Voice/calls | voice session create/end; call create/read/cancel |

WebSocket channels in the Technical Specification:

- `/ws/v1/events` — user-scoped events.
- `/ws/v1/devices/{device_id}` — authenticated device-agent channel.
- `/ws/v1/voice/{session_id}` — only if required by the selected audio protocol.

The PRD also lists logical chat/task/device/voice channels. The exact client subscription envelope should be finalized in the versioned API contract; do not create competing channel conventions in separate clients.

Cross-process messages should carry applicable `schema_version`, `request_id`, `correlation_id`, `task_id`, `device_id`, `created_at`, `deadline_at` and `idempotency_key`. Timestamps use UTC ISO 8601.

## 13. Error and recovery flows

| Condition | Required behavior |
|---|---|
| Authentication failure | Reject request; do not expose protected state |
| Target device offline | Explain that the selected device is disconnected; do not dispatch |
| Capability unavailable | Return a clear capability error; do not silently broaden permissions |
| Gemini unavailable/malformed plan | Preserve task/conversation context; report controlled failure or retry according to bounded policy |
| Hermes unavailable/timeout | Record adapter/runtime error; do not lose canonical task state |
| Agent disconnects | Reconcile heartbeat and execution reference before resuming or failing |
| Approval rejected/expired | Prevent the exact action from executing |
| Duplicate request/action | Deduplicate using idempotency key/action ID |
| Verification evidence insufficient | Mark `VERIFICATION_REQUIRED`; do not claim completion |
| Call provider failure | Record call failure independently; preserve verified task outcome |

## 14. Security and trust boundaries in the user flow

- All clients and agents authenticate; device connections are outbound authenticated secure channels where practical.
- User clients can only access their own sessions, tasks, devices, approvals and calls.
- Agents execute only advertised capabilities and validate action schemas locally.
- The policy engine checks every planned action; approval cannot be asserted by a client payload.
- Approval is exact-action-bound, expiring and revalidated immediately before execution.
- Content from websites, documents, terminal output and downloaded files is untrusted data, not system instructions.
- Screenshots/audio/files are task-scoped and captured only when permitted; do not retain full screenshots or file contents by default.
- Emergency stop and device revocation must be available as backend-enforced controls, not merely UI decoration.

## 15. MVP implementation order

Follow the TechSpec implementation sequence:

1. Foundation: Rust workspace, Axum service, database, logging and API/domain contracts.
2. Rust Core and Gemini: authenticated conversation and structured intent/plan validation.
3. Task state and policy: durable state machine, events, idempotency and approvals.
4. Hermes adapter: verify selected Hermes interface/version, then implement bounded delegation.
5. Desktop agents: shared protocol, Windows/Kali registration, capabilities, heartbeat and revocation.
6. Verified end-to-end workflow: dispatch, evidence, verification, cancellation and recovery.
7. Desktop and Android clients: device selection, task timeline, approvals and notifications.
8. Voice and calls: P1, after core workflow is reliable and providers are verified.
9. Hardening: security, privacy, cross-platform, recovery, load and packaging tests.

**First end-to-end milestone:** a text command from a client creates a task, Gemini produces a validated plan, Hermes delegates a bounded workflow, the selected desktop agent executes permitted actions, Aegis independently verifies the result, and the client displays a truthful report.

## 16. Open decisions (not silently assumed)

- Exact Hermes release and supported integration interface.
- Gemini model selection and fallback behavior.
- Local backend versus always-on server deployment.
- Whether desktop UI is required in the first MVP or Android plus a web/admin surface is sufficient.
- Exact Windows/Kali automation libraries and supported capability list.
- Data/artifact retention and deletion periods.
- Default approval policy and risk thresholds.
- Voice provider and audio transport.
- Telephony provider, caller ID, regional availability and cost limits.
- Tailscale or another private-connectivity approach.
- Whether Telegram is added as a separate integration.
