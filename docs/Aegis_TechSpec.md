# Aegis AI — Technical Specification

**Document version:** 1.0  
**Status:** Initial engineering specification  
**Product:** Aegis AI  
**Related document:** `PRD.md`  
**Architecture:** Polyglot, local-first, modular system  
**Primary platforms:** Windows, Kali Linux, Android  

---

## 1. Purpose

This document translates the Aegis AI Product Requirements Document into an engineering blueprint. It defines the system boundaries, technology choices, communication contracts, data model, security model, runtime behavior, development conventions, and implementation sequence.

The specification is intentionally implementation-oriented, but some integrations require a technical spike before their exact protocol can be finalized. In particular, the selected Hermes Agent release and its supported integration interface must be verified rather than assumed.

### 1.1 Normative language

- **MUST** indicates a requirement for a correct and safe implementation.
- **SHOULD** indicates a strong recommendation that may be changed with a documented reason.
- **MAY** indicates an optional capability.

### 1.2 Architecture principles

1. Rust is the primary control-plane and systems language.
2. Python is used where its AI/ML, speech, or data ecosystem provides a clear advantage.
3. Aegis Core owns canonical task state and authorization decisions.
4. Gemini is the primary intelligence provider, isolated behind an adapter.
5. Hermes is an external autonomous execution runtime, not a replacement for Aegis orchestration.
6. Desktop agents use least privilege and enforce local policy.
7. Cross-language and external-service boundaries use versioned, validated contracts.
8. The first deployment is a modular monolith plus separately running device agents and only the workers that need process isolation.

---

## 2. System Context

### 2.1 High-level architecture

```text
                  +--------------------------+
                  | Android Companion        |
                  | Flutter / Dart           |
                  +------------+-------------+
                               |
                         HTTPS / WSS
                               |
+--------------------------+   |   +--------------------------+
| Desktop Companion       |---+---| Aegis Gateway             |
| Tauri + React + TS      |       | Rust / Axum               |
+--------------------------+       +------------+-------------+
                                                |
                                      +---------v---------+
                                      | Aegis Core        |
                                      | Rust              |
                                      |                   |
                                      | Task Orchestrator |
                                      | Policy Engine     |
                                      | Device Registry   |
                                      | Event Service     |
                                      +--+----+----+------+
                                         |    |    |
                     +-------------------+    |    +------------------+
                     |                        |                       |
             +-------v-------+        +-------v-------+       +-------v-------+
             | Gemini Adapter|        | Hermes Adapter|       | Python Worker|
             | Rust          |        | Rust          |       | AI / Speech  |
             +-------+-------+        +-------+-------+       +-------+-------+
                     |                        |                       |
             +-------v-------+        +-------v-------+       +-------v-------+
             | Gemini API    |        | Hermes Runtime|       | Local/cloud  |
             |               |        |               |       | AI libraries |
             +---------------+        +---------------+       +---------------+

             +------------------+             +------------------+
             | Windows Agent    |             | Kali Linux Agent |
             | Rust             |             | Rust             |
             +------------------+             +------------------+

                    +-------------------------------+
                    | PostgreSQL / Redis / Storage  |
                    +-------------------------------+

                    +-------------------------------+
                    | Voice / FCM / Telephony       |
                    +-------------------------------+
```

### 2.2 Logical components

| Component | Runtime | Responsibility |
|---|---|---|
| Gateway | Rust / Axum | REST API, WebSocket sessions, authentication middleware |
| Core | Rust | Conversation coordination and canonical application state |
| Orchestrator | Rust | Task planning lifecycle, dispatch, retries, recovery |
| Policy engine | Rust | Risk classification, permission checks, approval enforcement |
| Device registry | Rust | Device identities, capabilities, heartbeat and revocation |
| Gemini adapter | Rust | Gemini API requests and provider normalization |
| Hermes adapter | Rust | Version-compatible delegation and result collection |
| Windows agent | Rust | Windows-specific controlled desktop operations |
| Linux agent | Rust | Linux/Kali controlled desktop operations |
| Python worker | Python | ML, speech, and Python-native integrations |
| Desktop app | Tauri + React + TypeScript | Desktop user interface |
| Android app | Flutter + Dart | Remote command, monitoring and approval interface |
| Voice service | Rust coordination + Python tools if useful | Audio sessions, STT/TTS and voice provider bridging |
| Notification adapter | Rust + FCM | Push notification delivery |

These are logical boundaries. The first release should not deploy every row as a separate microservice.

---

## 3. Technology Stack

### 3.1 Rust workspace

| Technology | Intended use |
|---|---|
| Rust stable | Core language |
| Tokio | Async runtime |
| Axum | HTTP and WebSocket server |
| Tower | Middleware and service composition |
| Serde / serde_json | Serialization |
| SQLx | PostgreSQL access and compile-time checked queries where practical |
| tracing / tracing-subscriber | Structured logging and tracing |
| thiserror / anyhow | Typed library errors and application error context |
| UUID | Entity and correlation identifiers |
| jsonwebtoken or a maintained equivalent | Token validation, if JWT is selected |
| reqwest | Outbound HTTP integrations |
| tokio-tungstenite or provider-supported client | WebSocket integrations where required |
| config / envy | Runtime configuration |
| validator | Request validation where appropriate |
| utoipa or equivalent | OpenAPI generation, if adopted |

Use current stable, mutually compatible releases and commit `Cargo.lock` for applications.

### 3.2 Python services

| Technology | Intended use |
|---|---|
| Python 3 | Specialized worker runtime |
| FastAPI | Internal worker API where an HTTP boundary is needed |
| Pydantic | Validation of worker input/output |
| PyTorch | Optional local ML workloads |
| Whisper-compatible implementation | Speech-to-text, subject to hardware and licensing review |
| Piper-compatible implementation | Local text-to-speech, subject to voice/model licensing review |
| NumPy / soundfile | Audio and numerical processing where required |
| pytest | Tests |
| uv or another pinned dependency manager | Reproducible Python environment |

Python is not the canonical orchestrator. Python workers MUST return structured results to Aegis Core and MUST NOT independently change task state or bypass approvals.

### 3.3 User interfaces

**Desktop**
- Tauri as the desktop shell.
- React and TypeScript for the renderer.
- Strict Tauri command allowlist and capability configuration.
- No unnecessary Node.js runtime or broad native permissions.

**Android**
- Flutter and Dart.
- Secure token storage using platform-backed secure storage.
- Firebase Cloud Messaging for push notifications.
- WebSocket or authenticated HTTPS for live task state.

### 3.4 Infrastructure

- PostgreSQL: durable application state.
- Redis: transient coordination, rate limiting, cache, and optional queue support.
- Docker Compose: local infrastructure.
- Tailscale or an equivalent private network: optional remote connectivity.
- Object storage or a local artifact directory: task outputs and user-approved attachments.

---

## 4. Repository and Workspace Layout

Recommended monorepo:

```text
Aegis-AI/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── README.md
├── .env.example
├── .gitignore
├── docker-compose.yml
│
├── apps/
│   ├── desktop/
│   │   ├── src/
│   │   ├── src-tauri/
│   │   └── package.json
│   └── mobile/
│       ├── lib/
│       ├── android/
│       └── pubspec.yaml
│
├── crates/
│   ├── aegis-gateway/
│   ├── aegis-core/
│   ├── aegis-domain/
│   ├── aegis-orchestrator/
│   ├── aegis-policy/
│   ├── aegis-storage/
│   ├── aegis-events/
│   ├── aegis-integrations/
│   ├── aegis-agent-common/
│   ├── aegis-agent-windows/
│   └── aegis-agent-linux/
│
├── services/
│   ├── ai-python/
│   │   ├── app/
│   │   ├── tests/
│   │   └── pyproject.toml
│   └── voice-python/
│       ├── app/
│       ├── tests/
│       └── pyproject.toml
│
├── contracts/
│   ├── openapi/
│   ├── json-schema/
│   └── examples/
│
├── infrastructure/
│   ├── docker/
│   ├── database/
│   │   └── migrations/
│   └── deployment/
│
├── docs/
│   ├── PRD.md
│   ├── TECHSPEC.md
│   ├── ARCHITECTURE.md
│   ├── APPFLOW.md
│   ├── DESIGN.md
│   ├── SECURITY.md
│   └── ROADMAP.md
│
├── scripts/
└── tests/
    ├── integration/
    └── e2e/
```

### 4.1 Cargo workspace

The root `Cargo.toml` SHOULD define a workspace containing the Rust crates. Keep domain types independent of HTTP handlers and external provider SDKs.

Suggested dependency direction:

```text
aegis-gateway ------> aegis-core ------> aegis-domain
                         |   |
                         |   +----------> aegis-policy
                         |
                         +--------------> aegis-orchestrator
                         |
                         +--------------> aegis-storage
                         |
                         +--------------> aegis-integrations

aegis-agent-windows ---> aegis-agent-common
aegis-agent-linux -----> aegis-agent-common
```

Avoid circular crate dependencies. The domain crate should not depend on Axum, SQLx, provider clients, or UI frameworks.

---

## 5. Service Boundaries and Communication

### 5.1 Communication choices

| Boundary | Preferred protocol | Reason |
|---|---|---|
| Android to gateway | HTTPS + WebSocket Secure | Secure remote interaction |
| Desktop UI to Tauri backend | Tauri IPC | Local desktop interaction |
| Desktop app to gateway | HTTPS + WSS | Authenticated remote service access |
| Gateway to core | In-process Rust calls initially | Avoid unnecessary network hops |
| Core to device agent | WSS over authenticated outbound connection | Agents can connect without public inbound ports |
| Core to Python worker | HTTP over loopback/private network initially | Simple process isolation and typed contracts |
| Core to Gemini | HTTPS | Provider API |
| Core to Hermes | Verified supported interface | Must be confirmed for chosen release |
| Core to PostgreSQL | SQL over TLS where remote | Durable state |
| Core to Redis | Redis protocol over protected network | Queue/cache |

### 5.2 Contract requirements

Every cross-process request MUST include, where relevant:

- `schema_version`
- `request_id`
- `correlation_id`
- `task_id`
- `device_id`
- `created_at`
- `deadline_at`
- `idempotency_key`

All timestamps MUST use UTC ISO 8601 in API payloads. Database timestamps SHOULD use `TIMESTAMPTZ`.

Contracts MUST be versioned. Unknown required fields or unsupported schema versions should return a controlled compatibility error.

### 5.3 Example task creation request

```json
{
  "schema_version": "1.0",
  "client_request_id": "01JEXAMPLECLIENTREQUEST",
  "message": "Open my project, run its tests, and summarize any failures.",
  "target_device_id": "dev_01JEXAMPLE",
  "interaction_mode": "text",
  "completion_call": {
    "enabled": false
  }
}
```

The server must validate ownership of the target device and ignore any client-supplied claim that an action is already approved.

### 5.4 Example task response

```json
{
  "schema_version": "1.0",
  "task_id": "tsk_01JEXAMPLE",
  "status": "understanding",
  "created_at": "2026-12-29T10:00:00Z"
}
```

---

## 6. API Specification

Base path: `/api/v1`

### 6.1 Authentication and sessions

| Method | Path | Purpose |
|---|---|---|
| POST | `/auth/login` | Authenticate a user or supported identity |
| POST | `/auth/refresh` | Rotate/refresh a session token |
| POST | `/auth/logout` | Revoke the current session |
| GET | `/me` | Read current user profile and preferences |

Authentication mechanism should be selected during implementation. If password login is used, passwords MUST be hashed with a modern password-hashing algorithm. For local-first single-user mode, device pairing may be used, but it still requires cryptographic device identity and revocation.

### 6.2 Conversation and tasks

| Method | Path | Purpose |
|---|---|---|
| POST | `/chat` | Send a conversation message |
| POST | `/tasks` | Create an actionable task |
| GET | `/tasks` | List tasks with pagination and filters |
| GET | `/tasks/{task_id}` | Read task state and summary |
| GET | `/tasks/{task_id}/events` | Read task event history |
| POST | `/tasks/{task_id}/cancel` | Request cancellation |
| POST | `/tasks/{task_id}/pause` | Pause when supported |
| POST | `/tasks/{task_id}/resume` | Resume an eligible task |

### 6.3 Devices

| Method | Path | Purpose |
|---|---|---|
| GET | `/devices` | List user's devices |
| POST | `/devices/pairing` | Create a short-lived pairing challenge |
| POST | `/devices/pairing/complete` | Complete authenticated device pairing |
| GET | `/devices/{device_id}` | Read device details |
| POST | `/devices/{device_id}/revoke` | Revoke device access |
| GET | `/devices/{device_id}/capabilities` | Read supported actions |

### 6.4 Approvals

| Method | Path | Purpose |
|---|---|---|
| GET | `/approvals` | List pending approvals |
| POST | `/approvals/{approval_id}/approve` | Approve the exact proposed action |
| POST | `/approvals/{approval_id}/reject` | Reject the exact proposed action |

Approval endpoints MUST verify ownership, expiry, action binding, and current task state.

### 6.5 Voice and calls

| Method | Path | Purpose |
|---|---|---|
| POST | `/voice/sessions` | Start an authenticated voice session |
| POST | `/voice/sessions/{session_id}/end` | End a voice session |
| POST | `/calls` | Request a configured outbound call |
| GET | `/calls/{call_id}` | Read call status |
| POST | `/calls/{call_id}/cancel` | Request call cancellation where provider supports it |

### 6.6 WebSocket endpoints

- `/ws/v1/events`: user-scoped events.
- `/ws/v1/devices/{device_id}`: authenticated device-agent channel.
- `/ws/v1/voice/{session_id}`: only if the chosen audio protocol uses a WebSocket bridge.

A user client MUST NOT be able to subscribe to another user's task or device channel by changing a URL identifier.

### 6.7 Standard error shape

```json
{
  "schema_version": "1.0",
  "error": {
    "code": "DEVICE_OFFLINE",
    "message": "The selected device is not connected.",
    "request_id": "req_01JEXAMPLE",
    "retryable": true
  }
}
```

Do not return stack traces, secret values, internal file paths, or raw provider credentials to clients.

---

## 7. Task Orchestration

### 7.1 Canonical task states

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

`PAUSED` is an allowed state for tasks whose current execution step supports safe pause/resume.

### 7.2 Task record

A task SHOULD contain:

- ID and owner ID.
- Conversation/session reference.
- Original user instruction.
- Target device ID.
- Current state.
- Structured plan and plan version.
- Risk classification.
- Required capabilities.
- Approval references.
- Current step and progress summary.
- Creation, start, update, and completion timestamps.
- Final result and verification evidence references.
- Failure code and safe user-facing explanation when applicable.
- Idempotency key.

### 7.3 Orchestration sequence

1. Authenticate request and validate user/device ownership.
2. Create durable task record in `CREATED`.
3. Ask Gemini to classify and interpret the instruction.
4. Validate structured plan against Aegis schemas.
5. Resolve missing essential information through a clarification response.
6. Resolve target device and its currently advertised capabilities.
7. Run policy evaluation for each planned action.
8. Create approval records for actions requiring approval.
9. Dispatch the approved task or step to Hermes and/or the device agent according to the execution design.
10. Receive structured progress and results.
11. Validate each result and record task events.
12. Run independent verification appropriate to the requested outcome.
13. Mark task complete only when verification passes.
14. Notify the user and, if explicitly configured, enqueue the completion call.

### 7.4 Retry and idempotency

- Each task submission SHOULD accept a client-generated idempotency key.
- Each device action MUST have a unique action ID.
- A device agent MUST deduplicate repeated action IDs within its retention window.
- Retries MUST be bounded and use exponential backoff with jitter.
- Non-idempotent actions such as sending a message, deleting data, or making a purchase MUST NOT be blindly retried.
- A retry after an uncertain result requires reconciliation or user approval.

### 7.5 Recovery

- Task state is persisted before dispatch.
- On restart, the orchestrator scans tasks left in transient states.
- It checks the device heartbeat and external execution reference.
- It reconciles actual execution status before resuming.
- It must not repeat an action merely because the previous worker's acknowledgement was lost.
- Tasks that cannot be reconciled become `VERIFICATION_REQUIRED` or require user intervention.

### 7.6 Verification model

Each task plan should define one or more verifiers. Examples:

| Task | Possible verification evidence |
|---|---|
| Run tests | Captured process exit code and test report |
| Create a file | File exists, expected path and permitted content/metadata |
| Start an application | Process/window state |
| Build a project | Build command exit code and expected artifact |
| Modify source code | Diff summary, file checks and test results |

Verification evidence should be stored as structured metadata or references to artifacts. Do not retain full screenshots or file contents by default.

---

## 8. Gemini Integration

### 8.1 Responsibilities

Gemini is responsible for:

- Conversational response generation.
- Intent classification.
- Task-plan generation.
- Multimodal interpretation where enabled.
- Summarizing execution output.
- Conversational voice capabilities through supported Gemini Live functionality.

Gemini does not directly authorize or execute privileged actions. Aegis validates every proposed action.

### 8.2 Adapter interface

The internal adapter SHOULD expose operations conceptually equivalent to:

```text
generate_response(conversation_context, user_message)
classify_intent(user_message, context)
create_task_plan(user_message, device_capabilities, policy_context)
summarize_execution(task_context, execution_results)
```

The exact Rust trait and request types are implementation details, but all outputs MUST be validated against domain schemas.

### 8.3 Model configuration

- Model IDs MUST be configurable outside source code.
- Model changes MUST be logged as configuration changes.
- Rate limits, quotas, transient provider errors, and malformed output must be handled.
- Provider response text must be treated as untrusted model output.
- API keys MUST be stored only in backend secrets configuration.
- Sensitive content should be minimized before sending to a cloud model.

---

## 9. Hermes Integration

### 9.1 Integration strategy

Hermes is an independent agent runtime. Aegis must first inspect the selected Hermes version's documented and supported interfaces. Possible integration mechanisms may include a supported API, service interface, or command-line process, but no one mechanism is assumed by this specification.

### 9.2 Adapter responsibilities

- Check runtime availability and compatibility.
- Submit a bounded task with scoped context.
- Record the external run identifier.
- Stream or poll progress using the supported mechanism.
- Collect structured results and relevant artifact references.
- Enforce timeout and cancellation behavior where supported.
- Normalize Hermes errors into Aegis error categories.

### 9.3 Trust boundary

Hermes output is not proof of task success. Its tool calls and results remain subject to Aegis policy, device-agent checks, and outcome verification.

Do not grant Hermes unrestricted access to all user files or a general-purpose shell by default.

---

## 10. Desktop Agent Design

### 10.1 Shared agent protocol

Each agent connects outward to Aegis using an authenticated secure channel. It registers:

- Device ID.
- Agent version.
- OS name and version.
- Host capability profile.
- Supported action types and schema versions.
- Current health and resource status.
- Heartbeat timestamp.

The server must not assume a capability exists merely because an OS is recognized.

### 10.2 Common action envelope

```json
{
  "schema_version": "1.0",
  "action_id": "act_01JEXAMPLE",
  "task_id": "tsk_01JEXAMPLE",
  "device_id": "dev_01JEXAMPLE",
  "action_type": "application.launch",
  "arguments": {
    "application_id": "approved-editor"
  },
  "deadline_at": "2026-12-29T10:05:00Z",
  "approval_id": null
}
```

This is an illustrative contract. Real action schemas must be defined per capability. The agent must validate arguments locally and must not interpret arbitrary free-form strings as privileged commands.

### 10.3 Common agent responsibilities

- Authenticate server identity and its own device identity.
- Validate message schema and action permissions.
- Enforce configured workspace boundaries.
- Execute supported actions using OS-specific modules.
- Emit started, progress, succeeded, failed, and cancelled events.
- Return evidence needed for verification.
- Deduplicate action IDs.
- Support graceful shutdown and reconnect.
- Keep secrets in the OS credential store where available.

### 10.4 Windows agent

Potential implementation areas:

- Windows process and window APIs.
- PowerShell only through controlled, allowlisted execution profiles.
- Application launching and focus operations.
- Screen capture with explicit task-scoped permission.
- Input simulation through a narrowly scoped automation module.
- Browser automation through Playwright.

### 10.5 Kali Linux agent

Potential implementation areas:

- Process and window management through Linux interfaces.
- Bash only through controlled, allowlisted execution profiles.
- Display-server detection for X11 or Wayland.
- Browser automation through Playwright.
- Screen capture and input automation only where the active environment permits it.

The agent MUST report unsupported desktop automation capability rather than silently falling back to an unsafe method.

### 10.6 Local safety boundary

The local agent should enforce:

- Approved action types.
- Allowed workspace paths.
- Maximum execution duration.
- Output size limits.
- Restricted environment variables.
- No implicit privilege escalation.
- No access to unrelated home directories or secrets.
- User-visible indication for sensitive screen/audio capture where practical.

---

## 11. Python Worker Design

### 11.1 When Python is justified

Use Python for workloads where its ecosystem materially reduces development effort or provides necessary functionality, such as:

- Speech recognition and synthesis libraries.
- Local ML inference.
- Audio processing.
- Specialized data processing.
- Libraries not practically available in the Rust ecosystem.

Do not create a Python service merely to perform ordinary HTTP requests or task-state updates that belong in Rust.

### 11.2 Worker contract

A worker request should include:

- Schema version.
- Request and correlation IDs.
- Task ID when applicable.
- Operation name.
- Validated operation arguments.
- Deadline.
- Explicit input artifact references.

A worker response should include:

- Schema version.
- Request ID.
- Status.
- Structured result or artifact references.
- Error code and safe message when failed.
- Execution duration.

### 11.3 Isolation

- Run workers under a dedicated OS user where possible.
- Expose only required directories and ports.
- Do not mount the user's entire home directory into a worker.
- Set CPU, memory, and execution time limits.
- Validate file types and sizes.
- Treat all worker output as untrusted input.
- Keep provider secrets out of worker environments unless strictly required.

---

## 12. Database Design

PostgreSQL is the source of truth for durable application state.

### 12.1 Proposed tables

| Table | Key fields |
|---|---|
| users | id, email/username, password_hash or identity_ref, created_at |
| devices | id, user_id, name, platform, agent_version, status, last_seen_at, revoked_at |
| device_capabilities | id, device_id, capability, schema_version, enabled |
| sessions | id, user_id, client_type, created_at, expires_at, revoked_at |
| messages | id, session_id, role, content_ref/content, created_at |
| tasks | id, user_id, session_id, device_id, status, plan_json, risk_level, timestamps |
| task_steps | id, task_id, sequence, action_type, status, input_ref, result_ref |
| task_events | id, task_id, event_type, payload_json, created_at |
| approvals | id, task_id, action_id, user_id, status, expires_at, decided_at |
| agent_runs | id, task_id, runtime, external_run_id, status, started_at, ended_at |
| device_actions | id, task_id, device_id, action_type, idempotency_key, status |
| call_records | id, task_id, provider, provider_call_id, status, destination_ref, timestamps |
| memories | id, user_id, memory_type, content_ref/content, created_at, deleted_at |
| audit_logs | id, user_id, device_id, action, target_ref, outcome, created_at |

### 12.2 Database rules

- Use UUID or another collision-resistant identifier strategy consistently.
- Add foreign keys and indexes for ownership and common query paths.
- Use transactions for task state transitions and approval decisions.
- Store event history append-only where practical.
- Avoid storing raw secrets or authentication tokens.
- Use JSONB only for genuinely variable structured data; keep frequently queried fields relational.
- Add migrations for every schema change.
- Define retention and deletion behavior before production deployment.

### 12.3 Important indexes

At minimum, evaluate indexes for:

- `tasks(user_id, created_at DESC)`
- `tasks(status, updated_at)`
- `task_events(task_id, created_at)`
- `devices(user_id, status)`
- `approvals(user_id, status, expires_at)`
- `device_actions(device_id, idempotency_key)`
- `sessions(user_id, expires_at)`

---

## 13. Redis and Background Work

Redis is used for transient coordination, not as the only record of a task.

Potential uses:

- Task dispatch queues.
- Device presence and heartbeat cache.
- Rate limiting.
- Short-lived pairing challenges.
- WebSocket fan-out.
- Temporary locks and deduplication windows.

Durable task and event records must be committed to PostgreSQL. Queue messages should carry identifiers and references, not large sensitive payloads.

Use a transactional outbox pattern if reliable event publication becomes necessary: commit the task state and outbox event in one database transaction, then publish asynchronously.

---

## 14. Security Architecture

### 14.1 Threat model

Protect against:

- Unauthorized device pairing.
- Stolen or replayed tokens.
- Cross-user task or device access.
- Malicious instructions embedded in websites, files, terminal output, or model responses.
- Destructive or externally visible automation.
- Compromised or outdated device agents.
- Secret leakage through logs or screenshots.
- Duplicate execution after reconnect or timeout.
- Abuse of outbound telephone calling.

### 14.2 Authentication

- Every device MUST have a unique identity.
- Pairing challenges MUST be short-lived and single-use.
- Device credentials MUST be revocable.
- Sessions MUST expire and support revocation.
- Use TLS for remote transport.
- Validate token audience, issuer, expiry, and intended device/user.
- Prefer short-lived access tokens and secure refresh-token rotation.

### 14.3 Authorization

- Check user ownership for every task, device, approval, and call resource.
- Enforce capability-level permissions.
- Use least privilege for agents and workers.
- Do not rely only on frontend visibility to protect an API.
- Revalidate authorization at execution time, not only when a plan is created.

### 14.4 Approval policy

The policy engine should classify actions at minimum as:

- `LOW`: reversible, local, low-impact action within an allowed workspace.
- `MEDIUM`: action with meaningful changes or broader access.
- `HIGH`: destructive, externally visible, security-sensitive, financial, or privacy-sensitive action.

Default behavior:

- LOW may run within explicit configured permissions.
- MEDIUM should normally require confirmation until the user establishes a narrowly scoped policy.
- HIGH requires explicit per-action approval and may be disallowed entirely.

Approval must be bound to a specific action, arguments, device, and task. Any material change to those values invalidates the approval.

### 14.5 Prompt-injection defense

- Treat website text, downloaded documents, source files, terminal output, and model output as untrusted data.
- Never let external content redefine system policy or grant permissions.
- Separate instructions from data in prompts and tool schemas.
- Validate every tool action against the policy engine.
- Require approval for sensitive actions even if an external page or document requests them.

### 14.6 Secrets

- Keep secrets out of Git and application bundles.
- Use environment variables only for local development; use an appropriate secret store for production.
- Use OS-backed secure storage for desktop credentials.
- Use Android Keystore-backed storage for mobile credentials.
- Never embed Gemini, Hermes, Exotel, or backend master secrets in the mobile app.
- Redact authorization headers, API keys, tokens, and sensitive payloads from logs.

### 14.7 Emergency controls

Provide:
- Revoke device.
- Disconnect agent.
- Disable automation globally.
- Cancel active tasks.
- Disable outbound calls.
- Clear locally stored session credentials.

---

## 15. Voice and Telephony

### 15.1 Voice modes

**Local mode**
- Speech-to-text and text-to-speech run locally where supported.
- Model and voice assets are downloaded and managed explicitly.
- Resource use is measured on the target laptop.

**Cloud conversational mode**
- Use Gemini Live or a compatible real-time audio provider.
- Establish a session with explicit user consent.
- Handle reconnect, interruption, and session expiry.

### 15.2 Outbound calls

- Telephony is an optional integration.
- A call requires a configured destination and explicit authorization.
- A verified task completion event may enqueue a call request.
- The call subsystem has a separate state machine from the task.
- Call failure does not change task success.
- Enforce rate limits, quiet hours, destination allowlists, and cost limits.
- Verify local legal, consent, caller-ID, and provider requirements before release.

### 15.3 Audio privacy

- Show when microphone or call audio is active.
- Do not record calls by default.
- If recording or transcription is introduced, require explicit configuration and disclose retention.
- Avoid sending unrelated desktop audio to cloud services.

---

## 16. Observability and Error Handling

### 16.1 Logging

Use structured logs with:

- Timestamp.
- Severity.
- Service/component.
- Request ID.
- Correlation ID.
- Task ID where applicable.
- Device ID where applicable.
- Event or error code.

Never log secrets or full sensitive content by default.

### 16.2 Error categories

Suggested stable codes:

- `AUTH_REQUIRED`
- `PERMISSION_DENIED`
- `DEVICE_OFFLINE`
- `DEVICE_CAPABILITY_UNAVAILABLE`
- `APPROVAL_REQUIRED`
- `APPROVAL_EXPIRED`
- `PROVIDER_RATE_LIMITED`
- `PROVIDER_UNAVAILABLE`
- `AGENT_TIMEOUT`
- `ACTION_REJECTED_BY_POLICY`
- `ACTION_EXECUTION_FAILED`
- `VERIFICATION_FAILED`
- `TASK_STATE_CONFLICT`
- `SCHEMA_VERSION_UNSUPPORTED`

### 16.3 Health endpoints

- `GET /health/live`: process is alive.
- `GET /health/ready`: required dependencies are ready.
- `GET /health/dependencies`: authenticated diagnostics for database, Redis, Gemini configuration, Hermes availability, and worker status.

Do not expose sensitive dependency details publicly.

---

## 17. Testing Strategy

### 17.1 Rust tests

- Unit tests for domain state transitions.
- Policy tests for allowed and rejected actions.
- Serialization and schema compatibility tests.
- Database integration tests.
- API authorization tests.
- Idempotency and retry tests.
- Agent protocol tests.

### 17.2 Python tests

- Worker input/output validation.
- Speech pipeline tests using non-sensitive sample audio.
- Timeout and resource-limit tests.
- Dependency and model-loading failure tests.

### 17.3 Cross-platform tests

- Windows agent registration and revocation.
- Kali agent registration and revocation.
- X11 and Wayland capability detection.
- Device reconnect and heartbeat expiration.
- User approval from Android.
- Task cancellation while an action is running.
- Verification after uncertain network response.

### 17.4 End-to-end acceptance scenario

1. Start backend, PostgreSQL, and Redis.
2. Register a Windows or Kali device.
3. Connect Android or desktop client.
4. Submit a bounded task such as opening an approved application or running tests in a configured project workspace.
5. Verify Gemini plan output.
6. Verify policy evaluation.
7. Dispatch through the appropriate execution adapter.
8. Receive device execution events.
9. Verify the expected outcome.
10. Confirm the task history and final report.
11. Cancel a second task and confirm no further queued actions run.

Use mock providers for deterministic automated tests. Real provider calls should be limited to explicitly configured integration tests.

---

## 18. Performance and Resource Budgets

The initial target device is a laptop with a Ryzen 7 7730U-class CPU and 16 GB RAM, without a dedicated GPU requirement.

Guidelines:

- Do not require a local large language model for the MVP.
- Keep Python workers optional unless a requested feature needs them.
- Avoid running multiple heavyweight speech or ML models simultaneously.
- Stream large files rather than loading them fully into memory.
- Apply request, response, screenshot, and artifact size limits.
- Use async I/O for network-bound Rust work.
- Measure CPU, RAM, startup time, and task latency before optimizing.

Initial engineering targets, to be validated:

- Gateway health response under 500 ms on a local development machine under normal load.
- Task status event delivery normally within 2 seconds after backend receipt.
- Device heartbeat interval around 20–30 seconds.
- Bounded provider and worker timeouts.
- No unbounded in-memory task queue.

These are targets, not guarantees.

---

## 19. Configuration

### 19.1 Example environment file

```dotenv
# Runtime
AEGIS_ENV=development
AEGIS_BIND_ADDRESS=127.0.0.1
AEGIS_PORT=8080
AEGIS_LOG_LEVEL=info

# Database
DATABASE_URL=postgres://aegis:change-me@localhost:5432/aegis

# Redis
REDIS_URL=redis://localhost:6379

# Gemini
GEMINI_API_KEY=
GEMINI_MODEL_ID=

# Hermes: set only after verifying the selected runtime interface
HERMES_BASE_URL=
HERMES_AUTH_TOKEN=

# Python workers
AI_WORKER_URL=http://127.0.0.1:8091
VOICE_WORKER_URL=http://127.0.0.1:8092

# Firebase / push
FIREBASE_PROJECT_ID=

# Exotel: optional, do not enable until configured and tested
EXOTEL_ACCOUNT_SID=
EXOTEL_API_KEY=
EXOTEL_API_TOKEN=
EXOTEL_CALLER_ID=

# Security
AEGIS_TOKEN_SIGNING_KEY=
AEGIS_ENCRYPTION_KEY=
```

This file is an example only. Use placeholders in `.env.example`; keep the real `.env` ignored by Git. Production secrets must be stored in a secret manager or equivalent protected environment.

---

## 20. Deployment Modes

### 20.1 Local development

- Rust backend on the main laptop.
- PostgreSQL and Redis through Docker Compose.
- Python workers launched only when needed.
- Hermes installed/configured independently according to its own supported instructions.
- Windows or Kali agent connected to the local backend.
- Android connected through a secure development tunnel or private network.

### 20.2 Local personal deployment

- Backend runs on an always-on computer or the user's primary machine.
- Device agents connect outbound.
- Remote access uses a private network or secure relay.
- If the target desktop is powered off or disconnected, its tasks wait or fail according to the recovery policy.

### 20.3 Optional server deployment

A VPS or home server may host the gateway, core, database, and Redis. Desktop agents remain installed on their respective machines. Do not expose agent-control endpoints directly to the public internet.

### 20.4 Dual-boot limitation

If Windows and Kali Linux are installed as a dual-boot configuration on one laptop, only the currently booted operating system can run its native agent. Simultaneous Windows and Kali execution requires separate machines or a suitably configured virtual machine.

---

## 21. Implementation Sequence

### Phase 0 — Foundation
- Create monorepo and Rust workspace.
- Add formatting, linting, tests, and CI.
- Start PostgreSQL and Redis.
- Implement configuration and structured logging.
- Define initial API and domain contracts.

### Phase 1 — Rust core and Gemini
- Implement Axum gateway.
- Implement user/session foundation.
- Implement Gemini adapter.
- Add conversation and intent classification.
- Validate structured task-plan output.

### Phase 2 — Task state and policy
- Implement task state machine.
- Add database persistence and migrations.
- Add task events and idempotency.
- Add policy engine and approval records.

### Phase 3 — Hermes adapter
- Verify Hermes supported interface and selected version.
- Implement adapter and compatibility tests.
- Add bounded delegation, result collection, and timeout behavior.

### Phase 4 — Desktop agents
- Implement shared device protocol.
- Build Windows agent registration and safe actions.
- Build Kali agent registration and safe actions.
- Add capability discovery, heartbeats, reconnect, and revocation.

### Phase 5 — Verified end-to-end workflow
- Dispatch a narrow task.
- Capture structured execution evidence.
- Implement verification.
- Add cancellation and recovery tests.

### Phase 6 — Desktop and Android clients
- Build Tauri desktop shell and React UI.
- Build Flutter Android app.
- Add device selection, task timeline, approvals, and notifications.

### Phase 7 — Voice and calls
- Add local or cloud voice interaction.
- Integrate Gemini Live if selected.
- Verify telephony provider API and commercial requirements.
- Implement opt-in outbound conversational calls.

### Phase 8 — Hardening
- Security review.
- Cross-platform testing.
- Recovery and load tests.
- Packaging and installation documentation.
- Privacy and retention controls.

---

## 22. Technical Decisions Requiring a Spike

Do not finalize these through assumption:

1. Exact Hermes version, supported transport, authentication, event streaming, cancellation, and provider configuration.
2. Gemini model IDs, structured-output support, multimodal limits, rate limits, and current pricing.
3. Windows UI automation approach and required permissions.
4. Kali X11/Wayland automation support on the actual target desktop.
5. Tauri plugin and capability configuration for the required native operations.
6. Local speech model performance on the target Ryzen 7 / 16 GB machine.
7. Exotel API requirements, India account configuration, call pricing, and audio streaming protocol.
8. Whether Redis is required for the first single-user deployment or can initially be deferred.
9. Remote access topology for a laptop that may be offline or behind changing networks.

Each spike should produce a short decision record with: question, options, test environment, findings, decision, risks, and follow-up work.

---

## 23. Definition of Technical Completion

The engineering foundation is complete when:

- The Rust workspace builds reproducibly.
- Core domain state transitions are unit-tested.
- PostgreSQL migrations can initialize a clean database.
- API contracts are versioned and validated.
- Authentication and device ownership checks are tested.
- A device can pair, connect, heartbeat, and revoke.
- A bounded action can be dispatched and deduplicated.
- Gemini and Hermes are accessed only through adapters.
- Python workers use validated, authenticated contracts.
- A task survives backend restart without unsafe duplicate execution.
- Verification evidence is recorded before task completion.
- Logs redact secrets.
- The documented end-to-end acceptance workflow passes on the target platform.

---

## 24. Open Engineering Questions

The following are intentionally unresolved until tested:

- Whether the initial deployment is strictly single-user or supports multiple local users.
- Whether the backend is always-on or starts with the desktop app.
- Whether the first desktop automation set uses only application/process operations or includes mouse and keyboard control.
- Which artifact storage strategy is sufficient for the first release.
- Whether voice should default to local processing or cloud conversational mode.
- Which Hermes interface is stable and supported for the chosen release.
- Which exact approval rules should be user-configurable.
- Whether a separate Python voice worker is needed or a local library can be embedded in the first voice prototype.

All decisions that affect security, privacy, data migration, or external costs must be recorded before implementation.

---

## 25. Final Engineering Direction

Aegis should be built as a **Rust-led polyglot system**:

- Rust controls the system, owns canonical state, enforces policy, and runs desktop agents.
- Python provides specialized AI, ML, audio, and ecosystem capabilities where it is genuinely stronger.
- Gemini supplies primary intelligence.
- Hermes supplies delegated autonomous execution through a verified adapter.
- Tauri and React provide the desktop experience.
- Flutter provides the Android experience.
- PostgreSQL and Redis provide durable and transient infrastructure.

The first engineering milestone is a narrow, safe, verified end-to-end workflow. Feature breadth should expand only after that workflow is reliable.
