# Aegis AI — Data Schema

**Document version:** 1.0  
**Status:** Initial logical database and contract schema  
**Related documents:** `Aegis_PRD.md`, `Aegis_TechSpec.md`, `Appflow.md`  
**Primary database:** PostgreSQL  
**Transient coordination:** Redis

---

## 1. Purpose and scope

This document defines the initial logical data model for Aegis AI. It expands the entity/table list in the Technical Specification into relationships, proposed columns, constraints, indexes, state values and JSON contract shapes needed by the application flows.

The Technical Specification explicitly proposes the core tables listed below. Column types and several supporting fields in this document are implementation recommendations to make the model usable; they are not claims that the original specification already fixed every type or field. Final SQL migrations must be reviewed against retention, privacy, authentication and deployment decisions.

## 2. Database principles

1. PostgreSQL is the durable source of truth for users, devices, sessions, messages, tasks, approvals, execution records, calls, memories and audit events.
2. Aegis Core owns canonical task state. Hermes run IDs and device action IDs are external/execution references, not canonical task IDs.
3. Use UUIDs consistently (or another collision-resistant strategy selected once for the project).
4. Use `TIMESTAMPTZ` for persisted timestamps and UTC ISO 8601 in API payloads.
5. Use foreign keys and ownership checks for user-scoped data.
6. Use transactions for task state transitions and approval decisions.
7. Keep task events and audit history append-only where practical.
8. Use `JSONB` for genuinely variable plans, event payloads, capability metadata and structured evidence; keep commonly filtered fields relational.
9. Never store raw provider secrets or authentication tokens in ordinary application tables or logs.
10. Every schema change must be delivered through a versioned migration.
11. Retention and deletion behavior must be decided before production deployment.

## 3. Entity relationship overview

```mermaid
erDiagram
    USERS ||--o{ DEVICES : owns
    USERS ||--o{ SESSIONS : opens
    USERS ||--o{ TASKS : creates
    USERS ||--o{ APPROVALS : decides
    USERS ||--o{ MEMORIES : owns
    USERS ||--o{ AUDIT_LOGS : performs
    DEVICES ||--o{ DEVICE_CAPABILITIES : advertises
    DEVICES ||--o{ TASKS : target
    DEVICES ||--o{ DEVICE_ACTIONS : receives
    DEVICES ||--o{ AUDIT_LOGS : involved_in
    SESSIONS ||--o{ MESSAGES : contains
    SESSIONS ||--o{ TASKS : originates
    TASKS ||--o{ TASK_STEPS : contains
    TASKS ||--o{ TASK_EVENTS : records
    TASKS ||--o{ APPROVALS : requires
    TASKS ||--o{ AGENT_RUNS : delegates
    TASKS ||--o{ DEVICE_ACTIONS : dispatches
    TASKS ||--o{ CALL_RECORDS : may_trigger
```

A task may exist without a selected device for conversational or planning stages, but a desktop-execution task must resolve and validate its target device before dispatch.

## 4. Core tables

### 4.1 `users`

Stores the Aegis account or local single-user identity.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `email` | CITEXT or VARCHAR, nullable | Unique when email login is enabled |
| `username` | VARCHAR, nullable | Unique when username login is enabled |
| `password_hash` | TEXT, nullable | Store only a modern password hash; null for external identity mode |
| `identity_ref` | TEXT, nullable | External identity reference; never a provider secret |
| `created_at` | TIMESTAMPTZ | Not null, default current timestamp |
| `updated_at` | TIMESTAMPTZ | Not null |

At least one supported identity mechanism must be configured. The authentication choice remains an implementation decision in the TechSpec.

### 4.2 `devices`

Represents a paired Windows or Kali Linux agent.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `user_id` | UUID | FK → `users.id`, not null |
| `name` | VARCHAR(120) | User-visible device name |
| `platform` | VARCHAR(32) | Expected values include `windows` and `kali_linux` |
| `os_version` | TEXT, nullable | Reported OS version |
| `agent_version` | VARCHAR(64) | Agent build/version |
| `status` | VARCHAR(24) | `pending`, `online`, `offline`, `revoked`, `error` (proposed values) |
| `last_seen_at` | TIMESTAMPTZ, nullable | Last authenticated heartbeat |
| `revoked_at` | TIMESTAMPTZ, nullable | Revocation timestamp |
| `created_at` | TIMESTAMPTZ | Not null |
| `updated_at` | TIMESTAMPTZ | Not null |

A revoked device cannot reconnect or receive new actions. Device identity material must be stored securely; private keys/tokens do not belong in ordinary plaintext columns.

### 4.3 `device_capabilities`

Stores the capabilities advertised by each agent and their contract versions.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `device_id` | UUID | FK → `devices.id`, not null |
| `capability` | VARCHAR(120) | Stable capability identifier, e.g. `application.launch` |
| `schema_version` | VARCHAR(32) | Version of the action contract |
| `enabled` | BOOLEAN | Not null, default true |
| `metadata` | JSONB | Optional non-secret capability metadata |
| `updated_at` | TIMESTAMPTZ | Not null |

Unique constraint: (`device_id`, `capability`, `schema_version`). A capability must not be inferred from the operating-system name alone.

### 4.4 `sessions`

Represents an authenticated client session / conversation context.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `user_id` | UUID | FK → `users.id`, not null |
| `client_type` | VARCHAR(24) | `desktop`, `android`, or supported client type |
| `created_at` | TIMESTAMPTZ | Not null |
| `expires_at` | TIMESTAMPTZ | Not null |
| `revoked_at` | TIMESTAMPTZ, nullable | Session revocation |
| `last_seen_at` | TIMESTAMPTZ, nullable | Activity timestamp |

Session credentials are not stored in plaintext. Token rotation/revocation details belong to the authentication implementation.

### 4.5 `messages`

Stores conversation messages or references to protected content.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `session_id` | UUID | FK → `sessions.id`, not null |
| `role` | VARCHAR(24) | `user`, `assistant`, `system` or tool role as explicitly modeled |
| `content` | TEXT, nullable | Use only where direct storage is appropriate |
| `content_ref` | TEXT, nullable | Reference to protected content/artifact storage |
| `created_at` | TIMESTAMPTZ | Not null |
| `metadata` | JSONB | Optional provider-neutral metadata; exclude secrets |

Use either inline `content` or `content_ref` according to retention/privacy policy. Do not store large screenshots/audio/file bodies directly in ordinary message rows.

### 4.6 `tasks`

Canonical record for every actionable task. This table is owned by Aegis Core, not Hermes.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key; canonical task ID |
| `user_id` | UUID | FK → `users.id`, not null |
| `session_id` | UUID, nullable | FK → `sessions.id` |
| `device_id` | UUID, nullable | FK → `devices.id`; resolved before desktop dispatch |
| `original_instruction` | TEXT | User's request, subject to retention policy |
| `status` | VARCHAR(32) | Canonical task state (see §5) |
| `plan_json` | JSONB | Validated structured plan and version |
| `plan_version` | VARCHAR(32) | Schema/version marker |
| `risk_level` | VARCHAR(24) | Risk classification from policy engine |
| `required_capabilities` | JSONB | Capability identifiers/schema versions required |
| `current_step_id` | UUID, nullable | Optional pointer to current task step |
| `progress_summary` | TEXT, nullable | Human-readable summary derived from actual events |
| `idempotency_key` | VARCHAR(160), nullable | Client/task creation deduplication key, scoped to owner |
| `failure_code` | VARCHAR(80), nullable | Safe stable error code |
| `failure_message` | TEXT, nullable | Safe user-facing explanation; no stack trace/secrets |
| `result_json` | JSONB, nullable | Structured final result summary |
| `verification_status` | VARCHAR(32), nullable | `pending`, `passed`, `passed_with_warnings`, `failed`, `insufficient` (proposed) |
| `verification_evidence` | JSONB, nullable | Structured evidence or artifact references, not unnecessary raw content |
| `created_at` | TIMESTAMPTZ | Not null |
| `started_at` | TIMESTAMPTZ, nullable | Execution start |
| `updated_at` | TIMESTAMPTZ | Not null |
| `completed_at` | TIMESTAMPTZ, nullable | Terminal completion timestamp |

Recommended unique constraint: (`user_id`, `idempotency_key`) where key is not null. State changes must be performed transactionally and recorded in `task_events`.

### 4.7 `task_steps`

Represents ordered steps within a task plan.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `task_id` | UUID | FK → `tasks.id`, not null |
| `sequence` | INTEGER | Not null; unique within task |
| `name` | VARCHAR(200) | Human-readable step label |
| `action_type` | VARCHAR(120) | Typed action identifier |
| `status` | VARCHAR(32) | Step state (see §5.2) |
| `input_ref` | TEXT, nullable | Protected input/artifact reference |
| `input_json` | JSONB, nullable | Validated structured arguments when suitable |
| `result_ref` | TEXT, nullable | Protected result/evidence reference |
| `result_json` | JSONB, nullable | Structured step result |
| `deadline_at` | TIMESTAMPTZ, nullable | Step deadline |
| `started_at` | TIMESTAMPTZ, nullable | Start timestamp |
| `ended_at` | TIMESTAMPTZ, nullable | End timestamp |

Unique constraint: (`task_id`, `sequence`). Step inputs must not become an unrestricted shell command simply because they contain strings.

### 4.8 `task_events`

Append-oriented event history for task state and execution updates.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `task_id` | UUID | FK → `tasks.id`, not null |
| `event_type` | VARCHAR(100) | Stable event identifier |
| `payload_json` | JSONB | Validated event payload; avoid secrets/raw unnecessary content |
| `sequence_no` | BIGINT | Optional per-task monotonic sequence |
| `created_at` | TIMESTAMPTZ | Not null |

Events should be append-only where practical. They support live updates, history, recovery and auditability; they do not replace the canonical `tasks.status` field.

### 4.9 `approvals`

Approval decisions are bound to one exact proposed action.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `task_id` | UUID | FK → `tasks.id`, not null |
| `action_id` | UUID or VARCHAR(160) | Exact action being approved; not null |
| `user_id` | UUID | FK → `users.id`, not null |
| `status` | VARCHAR(24) | `pending`, `approved`, `rejected`, `expired`, `cancelled` (proposed values) |
| `action_summary` | TEXT | User-readable exact action summary |
| `action_digest` | VARCHAR(128), nullable | Optional immutable digest of action envelope/arguments |
| `expires_at` | TIMESTAMPTZ | Not null |
| `decided_at` | TIMESTAMPTZ, nullable | Decision timestamp |
| `created_at` | TIMESTAMPTZ | Not null |

Approval decision transaction must verify user ownership, expiry, action binding and current task state. An approval must not authorize a different action if its arguments change.

### 4.10 `agent_runs`

Tracks delegated execution runtime sessions, including Hermes.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key; Aegis internal record ID |
| `task_id` | UUID | FK → `tasks.id`, not null |
| `runtime` | VARCHAR(40) | e.g. `hermes` |
| `external_run_id` | TEXT, nullable | Runtime's own identifier; not canonical task ID |
| `status` | VARCHAR(32) | Adapter-normalized runtime status |
| `request_ref` | TEXT, nullable | Reference to scoped delegation request |
| `result_ref` | TEXT, nullable | Reference to delegated output |
| `error_code` | VARCHAR(80), nullable | Normalized adapter/runtime error |
| `started_at` | TIMESTAMPTZ, nullable | Start time |
| `ended_at` | TIMESTAMPTZ, nullable | End time |
| `created_at` | TIMESTAMPTZ | Not null |

Hermes interface/version must be verified before implementation. This table records normalized Aegis observations, not an assumption about a specific Hermes API.

### 4.11 `device_actions`

Tracks individual commands/actions sent to a device agent.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key; action ID |
| `task_id` | UUID | FK → `tasks.id`, not null |
| `device_id` | UUID | FK → `devices.id`, not null |
| `action_type` | VARCHAR(120) | Capability/action identifier |
| `schema_version` | VARCHAR(32) | Action contract version |
| `idempotency_key` | VARCHAR(160) | Required unique action deduplication key per device |
| `status` | VARCHAR(32) | `queued`, `sent`, `started`, `succeeded`, `failed`, `cancel_requested`, `cancelled`, `unknown` (proposed) |
| `approval_id` | UUID, nullable | FK → `approvals.id` |
| `arguments_ref` | TEXT, nullable | Protected argument reference |
| `result_ref` | TEXT, nullable | Protected result/evidence reference |
| `error_code` | VARCHAR(80), nullable | Normalized error code |
| `deadline_at` | TIMESTAMPTZ, nullable | Execution deadline |
| `created_at` | TIMESTAMPTZ | Not null |
| `updated_at` | TIMESTAMPTZ | Not null |

Unique constraint: (`device_id`, `idempotency_key`). Agents must deduplicate action IDs within a defined retention window. Uncertain outcomes require reconciliation before retrying non-idempotent work.

### 4.12 `call_records`

Tracks optional outbound calls independently from task state.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `task_id` | UUID, nullable | FK → `tasks.id`; null for a call not associated with a task if supported |
| `user_id` | UUID | FK → `users.id`, not null |
| `provider` | VARCHAR(64) | Provider adapter identifier |
| `provider_call_id` | TEXT, nullable | Provider's call reference |
| `status` | VARCHAR(32) | Call lifecycle (see §5.3) |
| `destination_ref` | TEXT | Protected reference to authorized destination; avoid plaintext phone number where possible |
| `request_source` | VARCHAR(32) | Explicit task request or configured user rule |
| `requested_at` | TIMESTAMPTZ | Not null |
| `started_at` | TIMESTAMPTZ, nullable | Call attempt start |
| `ended_at` | TIMESTAMPTZ, nullable | Call end |
| `outcome_summary` | TEXT, nullable | Safe call outcome summary |
| `created_at` | TIMESTAMPTZ | Not null |

A call may be enqueued only after verified task completion when it is a completion call. Call failure must never reverse a successful task outcome.

### 4.13 `memories`

Stores user-approved persistent memory. This is a P1 capability, not required for the first MVP.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `user_id` | UUID | FK → `users.id`, not null |
| `memory_type` | VARCHAR(64) | Typed category |
| `content` | TEXT, nullable | Only when direct storage is permitted |
| `content_ref` | TEXT, nullable | Protected content reference |
| `created_at` | TIMESTAMPTZ | Not null |
| `deleted_at` | TIMESTAMPTZ, nullable | Logical deletion timestamp |

Memory must be user-controlled and support inspection/deletion. Apply the approved privacy and retention policy.

### 4.14 `audit_logs`

Records security- and policy-relevant actions.

| Column | Suggested type | Rules / notes |
|---|---|---|
| `id` | UUID | Primary key |
| `user_id` | UUID, nullable | FK → `users.id` |
| `device_id` | UUID, nullable | FK → `devices.id` |
| `action` | VARCHAR(120) | Stable audit action name |
| `target_ref` | TEXT, nullable | Reference to task/action/approval/device without embedding secrets |
| `outcome` | VARCHAR(32) | Normalized outcome |
| `details_json` | JSONB, nullable | Minimized structured metadata |
| `created_at` | TIMESTAMPTZ | Not null |

Do not log provider credentials, access tokens, raw secrets, unnecessary screen content or full file contents.

## 5. Enumerations and state values

Use PostgreSQL enums or validated text/check constraints consistently. The values below are the application-level contract; database representation can be selected during migrations.

### 5.1 Task status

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

Allowed transitions are controlled by Aegis Core. `PAUSED` is valid only when safe pause/resume is supported. Do not permit arbitrary client-side state changes.

### 5.2 Task-step / device-action status

Suggested normalized values:

```text
PENDING
QUEUED
SENT
STARTED
RUNNING
SUCCEEDED
FAILED
CANCEL_REQUESTED
CANCELLED
SKIPPED
UNKNOWN
```

Keep the task-level lifecycle distinct from individual action/step execution status.

### 5.3 Call status

```text
CALL_NOT_REQUESTED
CALL_PENDING
CALLING
CALL_CONNECTED
CALL_COMPLETED
CALL_FAILED
CALL_CANCELLED
```

Call state is independent of task state.

### 5.4 Approval status

```text
PENDING
APPROVED
REJECTED
EXPIRED
CANCELLED
```

### 5.5 Device status

Suggested values:

```text
PENDING
ONLINE
OFFLINE
REVOKED
ERROR
```

## 6. Relationships and deletion behavior

| Parent | Child | Relationship / recommended behavior |
|---|---|---|
| users | devices | One user owns many devices; revoke before deletion |
| users | sessions | One user owns many sessions; revoke expired sessions |
| sessions | messages | One session contains many messages |
| users | tasks | One user owns many tasks; preserve audit/history according to retention policy |
| sessions | tasks | A task may originate from a session |
| devices | device_capabilities | Device advertises many versioned capabilities |
| devices | tasks | Device may be target of many tasks |
| tasks | task_steps | Task contains ordered steps |
| tasks | task_events | Task has an append-oriented event history |
| tasks | approvals | Task may require one or more action-bound approvals |
| tasks | agent_runs | Task may have one or more delegated runtime runs |
| tasks | device_actions | Task may dispatch multiple device actions |
| tasks | call_records | Task may have an optional independent completion call |
| users | memories | User owns approved memory records |
| users/devices | audit_logs | Audit records reference actor and/or involved device |

Avoid cascading deletion that silently erases audit evidence or task history. Define explicit user-data export/deletion and retention behavior before production.

## 7. Required indexes and constraints

The Technical Specification calls out these minimum index candidates:

```sql
CREATE INDEX idx_tasks_user_created
    ON tasks (user_id, created_at DESC);

CREATE INDEX idx_tasks_status_updated
    ON tasks (status, updated_at);

CREATE INDEX idx_task_events_task_created
    ON task_events (task_id, created_at);

CREATE INDEX idx_devices_user_status
    ON devices (user_id, status);

CREATE INDEX idx_approvals_user_status_expiry
    ON approvals (user_id, status, expires_at);

CREATE INDEX idx_device_actions_device_idempotency
    ON device_actions (device_id, idempotency_key);

CREATE INDEX idx_sessions_user_expiry
    ON sessions (user_id, expires_at);
```

Additional recommended constraints/indexes:

- Unique (`device_id`, `capability`, `schema_version`) on `device_capabilities`.
- Unique (`task_id`, `sequence`) on `task_steps`.
- Unique (`device_id`, `idempotency_key`) on `device_actions`.
- Unique (`user_id`, `idempotency_key`) on `tasks` where key is not null.
- Index `messages(session_id, created_at)`.
- Index `agent_runs(task_id, created_at)`.
- Index `call_records(user_id, requested_at DESC)` and `call_records(task_id)`.
- Index `audit_logs(created_at DESC)` and, where useful, `audit_logs(user_id, created_at DESC)`.

Use foreign keys for all declared relationships. Add check constraints for nonnegative step sequence, valid timestamp ordering where practical, and mutually exclusive inline content/content reference where required by the storage policy.

## 8. Structured JSON contracts

JSON examples below are illustrative versioned contracts. The exact OpenAPI/JSON Schema files should live under `contracts/openapi/` and `contracts/json-schema/` in the repository.

### 8.1 Task creation request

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

The server validates ownership of `target_device_id`. A client cannot mark an action approved by including a field in this request.

### 8.2 Task response

```json
{
  "schema_version": "1.0",
  "task_id": "tsk_01JEXAMPLE",
  "status": "UNDERSTANDING",
  "created_at": "2026-12-29T10:00:00Z"
}
```

### 8.3 Device action envelope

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

This envelope does not define every action's arguments. Each capability must have its own strict schema and the agent must validate it locally. Do not interpret arbitrary free-form text as privileged commands.

### 8.4 Standard error response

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

Never return stack traces, internal file paths, secret values or raw provider credentials to clients.

### 8.5 Cross-process metadata

Where relevant, cross-process requests/events should include:

| Field | Purpose |
|---|---|
| `schema_version` | Contract compatibility |
| `request_id` | Unique request tracing |
| `correlation_id` | Trace related operations across components |
| `task_id` | Canonical task reference |
| `device_id` | Target/source device reference |
| `created_at` | UTC event/request timestamp |
| `deadline_at` | Operation deadline |
| `idempotency_key` | Duplicate request/action protection |

All API timestamps use UTC ISO 8601. Database timestamps use `TIMESTAMPTZ`.

## 9. Redis usage (non-canonical)

Redis is for transient coordination, caching, rate limiting and optional queue support. It is not the durable source of truth for tasks, approvals, devices or audit history.

Potential keys/structures (implementation choices):

- Short-lived WebSocket presence and connection metadata.
- Rate-limit counters.
- Ephemeral dispatch/worker coordination.
- Cache of non-sensitive device capability snapshots, with database revalidation before execution.
- Notification delivery coordination.

Do not make a task appear complete solely because a Redis job was acknowledged. Persist authoritative state transitions in PostgreSQL.

## 10. Storage of artifacts and evidence

Task outputs may include files, screenshots, audio, logs or test reports. Store large artifacts outside ordinary relational rows (local artifact directory or selected object storage) and keep protected references/metadata in PostgreSQL.

- Capture only task-scoped data and only when permitted.
- Avoid retaining full screenshots or file contents by default.
- Use access-controlled references and enforce user/task ownership on retrieval.
- Record evidence type, timestamp, source action/device and verification purpose where appropriate.
- Apply the retention/deletion policy to both metadata and artifact bytes.

## 11. Migration and transaction guidance

- Use SQLx migrations under `infrastructure/database/migrations/` (per the repository layout in the TechSpec).
- Every schema change is a new migration; do not edit an already-applied migration.
- Task creation, state transition plus event append, and approval decision plus authorization state must be transactional.
- Persist task state before dispatch.
- Use bounded retries and exponential backoff with jitter for transient operations.
- Do not blindly retry non-idempotent actions (e.g. sending a message, deleting data, making a purchase). Reconcile uncertain outcomes or request user intervention.
- On restart, reconcile tasks left in transient states against device heartbeat and external execution references before resuming.

## 12. Open schema decisions

The following remain open in the source specifications and must be decided before production migrations are considered final:

1. Authentication mode and whether users support email/password, external identity, or local single-user pairing.
2. Exact retention and deletion policy for messages, screenshots, artifacts, memories and audit records.
3. Whether content is stored inline, encrypted in a separate store, or referenced through artifact storage.
4. Exact device identity/key lifecycle and session-token storage mechanism.
5. Final task plan, step, event and evidence JSON schemas.
6. Exact Hermes adapter/run metadata available from the selected Hermes release.
7. Whether completion-call destination/preferences require additional normalized tables.
8. Whether Telegram is added as a separate integration; it is not part of the current PRD/TechSpec data model baseline.
9. Whether additional indexes/partitioning are justified by observed usage rather than assumed prematurely.
