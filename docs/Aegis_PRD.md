# Aegis AI — Product Requirements Document (PRD)

**Document version:** 1.0  
**Status:** Initial product baseline  
**Product:** Aegis AI  
**Document type:** Product Requirements Document  
**Primary platforms:** Windows, Kali Linux, Android  
**Primary intelligence provider:** Google Gemini API  
**Autonomous execution runtime:** Hermes Agent  

---

## 1. Executive Summary

Aegis AI is a personal, secure, multi-device AI assistant designed to understand natural-language instructions, plan work, delegate suitable tasks to an autonomous agent, and execute approved actions on a user's Windows or Kali Linux computer.

The user can interact with Aegis through text or voice from a desktop application or an Android companion app. Aegis uses Google Gemini for conversational understanding, reasoning, multimodal interpretation, and task planning. It integrates Hermes Agent as an execution runtime for delegated, longer-running workflows. A Aegis-controlled desktop agent performs permitted operations on the selected computer and reports progress to the central orchestrator.

Aegis is more than a chat interface or a collection of automation scripts. It is intended to provide a consistent assistant experience across devices, with task tracking, permissions, approvals, recovery, verification, and conversational communication.

When a user explicitly requests it, Aegis may place an outbound telephone call after a task is verified as complete. The call should support a natural conversation rather than merely playing a prerecorded announcement. Telephony is an optional integration and may incur charges.

### Product vision

> Build a dependable personal AI operating system that can understand what the user wants, safely work across their devices, keep the user informed, and communicate naturally when human attention is needed.

### Core product promise

The user should be able to give Aegis a goal, choose a device, monitor progress remotely, approve sensitive actions, and receive a verified result without needing to manually supervise every routine step.

---

## 2. Problem Statement

Today's AI assistants commonly provide advice, generate content, or execute isolated actions. They often lack a unified system for:

- Working across more than one desktop operating system.
- Running longer tasks while maintaining reliable task state.
- Delegating work to an autonomous agent without losing central control.
- Receiving commands from a phone and executing them on a computer.
- Asking for approval before risky or irreversible actions.
- Verifying that an operation actually succeeded.
- Recovering or explaining what happened after a failure or disconnection.
- Communicating completion through a natural phone conversation when requested.

Aegis addresses these gaps through a central orchestration layer, dedicated device agents, an Android companion, and replaceable AI and telephony integrations.

---

## 3. Goals and Non-Goals

### 3.1 Product goals

1. Provide a unified text and voice assistant experience.
2. Use Gemini as the primary language and reasoning interface.
3. Integrate Hermes Agent for delegated autonomous workflows.
4. Control a user's Windows and Kali Linux desktop through authenticated device agents.
5. Allow Android users to submit commands and monitor tasks remotely.
6. Maintain canonical task state independently of the agent runtime.
7. Support pause, resume, cancel, approval, and recovery workflows.
8. Verify task outcomes before reporting completion.
9. Provide optional, user-requested conversational outbound phone calls.
10. Keep the initial architecture local-first, modular, secure, and affordable to develop.

### 3.2 Non-goals for the initial release

The initial release will not:

- Replace the operating system or act as a full operating-system shell.
- Execute unrestricted AI-generated commands without policy checks.
- Provide unattended access to every file, application, or account on a device.
- Guarantee that every task can be completed autonomously.
- Operate a desktop that is powered off or unavailable.
- Run large language models locally as a requirement.
- Provide enterprise fleet management or multi-tenant administration.
- Make emergency, financial, legal, medical, or other high-impact decisions on the user's behalf.
- Place unsolicited calls or contact people without explicit user authorization.
- Promise zero-cost unlimited AI or telephony usage.

---

## 4. Target Users and Primary Use Cases

### 4.1 Primary user

A technically capable individual who wants a personal assistant that can communicate naturally, work on their computers, and be controlled remotely from an Android phone.

### 4.2 User needs

- Give instructions in ordinary language.
- Avoid repeating context across devices.
- Know which computer is currently available.
- See what a task is doing and what it has changed.
- Stop or approve an operation remotely.
- Receive useful explanations when something fails.
- Trust completion reports because they are based on observable verification.

### 4.3 Key use cases

**UC-01 — Ask a question:** The user sends a text or voice message and receives a Gemini-powered response.

**UC-02 — Delegate a computer task:** The user asks Aegis to inspect a project, edit files, run tests, or perform another permitted workflow. Aegis plans the work and delegates it through the Hermes adapter.

**UC-03 — Remote desktop task:** The user sends a command from Android, selects a connected Windows or Kali device, and monitors execution.

**UC-04 — Approval-required action:** Aegis pauses before a sensitive action and asks the user to approve or reject it.

**UC-05 — Stop a task:** The user cancels a running task from the desktop or Android app. The system stops further actions as soon as safely possible and reports any action already in progress.

**UC-06 — Completion call:** The user requests a phone call when a task finishes. After verification, Aegis attempts an outbound call and conducts a conversational update.

**UC-07 — Device reconnect:** A desktop agent disconnects during a task, reconnects later, and reports its current state so the orchestrator can decide whether the task can safely resume.

---

## 5. Product Principles

1. **User control first:** The user can see, approve, pause, or cancel meaningful actions.
2. **Verified outcomes:** An agent's statement that a task is complete is not sufficient proof.
3. **Least privilege:** Each device agent receives only the access required for its configured capabilities.
4. **Explainable activity:** Important actions and state changes are recorded and visible.
5. **Graceful failure:** Failures should be recoverable where possible and clearly explained otherwise.
6. **Local-first development:** Core development and testing should work without a mandatory VPS.
7. **Provider independence:** Gemini, Hermes, and telephony integrations should be replaceable through adapters.
8. **Privacy by design:** Capture and transmit only the screen, audio, and files needed for the requested task.

---

## 6. Scope and Feature Priorities

Priority definitions:

- **P0 — MVP blocker:** Required for the first meaningful end-to-end release.
- **P1 — Next release:** Important capability after the core workflow is reliable.
- **P2 — Later:** Valuable extension that should not delay the MVP.

### 6.1 P0 — Minimum viable product

| ID | Feature | Requirement |
|---|---|---|
| F-001 | Gemini text chat | User can send a message and receive a response through the configured Gemini model. |
| F-002 | Task understanding | Aegis distinguishes a question from a request to perform an action. |
| F-003 | Structured task plan | Aegis converts an actionable request into a structured plan with target device, steps, risk level, and expected result. |
| F-004 | Hermes integration | Aegis can submit an approved, scoped task to Hermes through a version-compatible adapter. |
| F-005 | Windows agent | An authenticated Windows agent can report health and execute permitted desktop actions. |
| F-006 | Linux agent | An authenticated Kali Linux agent can report health and execute permitted desktop actions. |
| F-007 | Device registry | User can register, identify, connect, disconnect, and revoke devices. |
| F-008 | Android command interface | Android user can send text instructions and select an available device. |
| F-009 | Live task updates | Task status and important events are visible in the desktop and Android interfaces. |
| F-010 | Task controls | User can pause where supported, resume eligible tasks, and cancel tasks. |
| F-011 | Approval workflow | Sensitive actions can be blocked pending explicit user approval. |
| F-012 | Verification | Aegis checks task-specific evidence before marking a task complete. |
| F-013 | Task history | User can inspect prior tasks, outcomes, timestamps, and relevant action summaries. |
| F-014 | Authentication | Desktop and mobile clients authenticate securely to the Aegis backend. |

### 6.2 P1 — Post-MVP

| ID | Feature | Requirement |
|---|---|---|
| F-101 | Voice interaction | User can speak to Aegis and receive spoken responses. |
| F-102 | Conversational phone calls | Aegis can place an authorized outbound call and converse with the user using a supported voice AI bridge. |
| F-103 | Call preferences | User can configure whether a task may trigger a call, allowed hours, and fallback notification behavior. |
| F-104 | Persistent memory | Aegis can retain user-approved preferences and useful project context with controls to inspect and delete it. |
| F-105 | Push notifications | Android receives task, approval, device, and call-status notifications. |
| F-106 | Multiple devices | User can manage multiple registered Windows and Linux devices. |
| F-107 | Screenshot review | User can request or view a task-related screenshot when permitted by device policy. |

### 6.3 P2 — Future enhancements

- Scheduled and recurring tasks.
- Multi-agent task decomposition and delegation.
- Additional operating systems.
- More integrations with development tools and productivity applications.
- Advanced workflow templates.
- Optional self-hosted model providers.
- Richer analytics and resource monitoring.
- Shared or team workspaces, subject to a separate security and product review.

---

## 7. Functional Requirements

### 7.1 Conversation and intent handling

- The system shall accept text input from desktop and Android clients.
- The system shall support voice input and spoken output when the voice feature is enabled.
- Gemini shall classify the request as conversation, information retrieval, or an actionable task.
- For an actionable task, Gemini shall produce structured output validated against a Aegis-defined schema.
- Aegis shall ask a concise clarification question when an essential task detail is missing.
- The system shall preserve the conversation-to-task relationship so the user can understand why a task was created.
- The system shall not treat untrusted content found in websites, documents, terminal output, or downloaded files as system-level instructions.

### 7.2 Planning and orchestration

- Aegis Core shall own the canonical task record and lifecycle.
- The planner shall identify the target device, required capabilities, expected outcome, and potential risks.
- The orchestrator shall check device availability and policy before dispatch.
- Tasks shall be divided into bounded steps where practical.
- Each step shall have a timeout and a defined success or failure condition.
- The orchestrator shall support retries only when the operation is safe to retry or protected by an idempotency mechanism.
- The system shall record task events and execution references.
- A task shall not be marked complete solely because Gemini or Hermes returns a success message.

### 7.3 Hermes integration

- Hermes shall be integrated behind a dedicated adapter.
- The adapter shall isolate Aegis from changes in Hermes transport, configuration, and version-specific interfaces.
- The implementation team shall verify the supported Hermes interface and Gemini/provider configuration for the exact version selected before implementation.
- Aegis shall pass only the context and permissions required for the delegated task.
- Aegis shall record the Hermes run identifier, status, relevant outputs, and errors where available.
- Aegis shall handle timeouts, unavailable runtimes, and malformed responses.
- Hermes shall not own the canonical Aegis task state.

### 7.4 Desktop agents

Each desktop agent shall:

- Register with Aegis using a device identity and authenticated connection.
- Report operating system, agent version, capabilities, health, and last heartbeat.
- Maintain an outbound authenticated connection to the backend where practical.
- Receive only actions supported by its registered capabilities.
- Validate action schemas and policy constraints before execution.
- Return structured results, errors, and relevant evidence.
- Support cancellation of queued or cancellable work.
- Avoid recording or transmitting unnecessary screen content.
- Reconnect safely after temporary network interruption.

**Windows capabilities planned for the MVP**

- Launch or focus approved applications.
- Read basic process and window state.
- Capture a task-scoped screenshot with permission.
- Perform approved mouse and keyboard operations.
- Run allowlisted commands or scripts within configured workspaces.
- Automate supported browser workflows through Playwright.

**Kali Linux capabilities planned for the MVP**

- Launch or focus approved applications.
- Read basic process and window state.
- Capture a task-scoped screenshot with permission.
- Perform approved mouse and keyboard operations.
- Run allowlisted commands or scripts within configured workspaces.
- Automate supported browser workflows through Playwright.
- Detect the active display environment and use a compatible automation method rather than assuming X11.

The exact supported actions shall be documented per agent version. Unsupported actions must return a clear capability error.

### 7.5 Android companion app

- The app shall provide text-based conversation.
- The app shall list registered devices and show their connection status.
- The user shall be able to select the target device before dispatching a computer task.
- The app shall display task state, progress events, approval requests, and final results.
- The user shall be able to cancel a task remotely.
- The app shall support push notifications when configured.
- Voice interaction shall be added in the P1 release.
- The app shall not store provider API keys or long-lived backend secrets in plaintext.

### 7.6 Voice and telephone communication

**In-app voice**

- Support speech-to-text and text-to-speech.
- Support local speech components where practical.
- Allow cloud conversational voice through Gemini Live or a compatible provider.
- Clearly indicate microphone use and active voice sessions.

**Outbound telephone calls**

- Calls must be initiated only by an explicit user request or a user-configured rule.
- Aegis shall call only an authorized, configured destination.
- A task completion call may be initiated only after the task reaches verified completion.
- The voice service shall receive a concise task summary and relevant permitted context.
- The AI shall identify itself as an AI assistant when appropriate and shall not impersonate a human.
- The user shall be able to end the call.
- Failed calls shall not change a successfully completed task to failed.
- Call attempts, outcomes, and provider references shall be recorded.
- Telephony costs and regional availability shall be disclosed before activation.

### 7.7 Approvals and permissions

- Actions shall be classified by risk.
- Low-risk actions may run automatically within configured permissions.
- Sensitive, destructive, externally visible, or security-relevant actions shall require approval unless a narrowly scoped user policy explicitly permits them.
- Approval requests shall describe the proposed action, target device, and material consequence.
- Approval shall be bound to the specific action and expire after a configured period.
- Approval for one action shall not automatically authorize unrelated actions.
- Rejected or expired approvals shall prevent the corresponding action from executing.
- Users shall be able to revoke device access and disable capabilities.

Examples that should normally require approval include deleting or overwriting important files, installing software, changing security settings, sending messages, publishing content, making purchases, and executing commands outside an approved workspace.

### 7.8 Verification and reporting

- Every task shall define an expected outcome before execution where possible.
- Verification shall use task-appropriate evidence, such as test results, file existence and metadata, application state, process status, or a structured result.
- The system shall distinguish `completed`, `completed_with_warnings`, `failed`, and `verification_required` outcomes where applicable.
- The final report shall summarize what was attempted, what succeeded, what changed, and any remaining issue.
- If evidence is insufficient, Aegis shall state that the result is unverified rather than claiming success.

---

## 8. Task Lifecycle and State Model

The canonical task lifecycle is:

```text
CREATED
   |
UNDERSTANDING
   |
PLANNED
   |
   +----> AWAITING_APPROVAL
   |             |
   |          APPROVED
   |             |
   +-------------+
   |
QUEUED
   |
RUNNING
   |
VERIFYING
   |
   +----> COMPLETED
   +----> COMPLETED_WITH_WARNINGS
   +----> VERIFICATION_REQUIRED
   +----> FAILED
   +----> CANCELLED
```

Additional rules:

- `PAUSED` may be used for tasks that can safely pause and resume.
- A cancellation request shall be recorded even if an in-progress operation cannot be interrupted immediately.
- A disconnected device shall not automatically cause a task to be reported as failed; the orchestrator shall apply a timeout and recovery policy.
- A task that cannot safely resume shall require user intervention or a new task.
- Phone-call state shall be tracked separately from task state.

### 8.1 Separate call lifecycle

```text
CALL_NOT_REQUESTED
CALL_PENDING
CALLING
CALL_CONNECTED
CALL_COMPLETED
CALL_FAILED
CALL_CANCELLED
```

A call failure must not reverse the result of the task that triggered it.

---

## 9. User Experience Requirements

### 9.1 Desktop experience

The desktop interface should provide:

- A clean conversation view.
- Device connection and health indicators.
- Current task and recent task history.
- A readable task plan and progress timeline.
- Approval prompts with clear action descriptions.
- Controls for pause, resume, and cancel when supported.
- A concise completion report and verification status.
- Settings for permissions, integrations, voice, and notifications.

### 9.2 Android experience

The Android app should prioritize fast remote interaction:

- Conversation screen with text input.
- Voice input control when enabled.
- Device selector.
- Active task status and event timeline.
- Approval and rejection actions.
- Cancel task action.
- Notification preferences and call preferences.
- Device connection and revocation controls.

### 9.3 UX principles

- Use plain language rather than exposing internal agent terminology unnecessarily.
- Always show which device is targeted before execution.
- Clearly distinguish planning, running, waiting for approval, and verification.
- Avoid displaying a success state until verification has passed.
- Make dangerous actions visually and verbally clear.
- Provide useful error messages with a suggested next step.

---

## 10. Non-Functional Requirements

### 10.1 Security

- All remote client-to-backend communication shall use TLS.
- WebSocket connections shall use authenticated, authorized sessions.
- Device credentials shall be unique and revocable.
- Short-lived access tokens shall be preferred for client sessions.
- Secrets shall be stored in an OS credential store or an appropriate secret manager.
- API keys shall never be embedded in the Android application or committed to source control.
- Desktop agents shall enforce local action permissions in addition to backend policy.
- The system shall maintain an auditable record of sensitive actions and approvals.
- The system shall provide an emergency stop or disable mechanism.
- Remote shell access shall not be exposed as an unrestricted general-purpose endpoint.

### 10.2 Privacy

- Screen capture shall be task-scoped and permission-controlled.
- Audio shall be captured only during an active voice session or call.
- The system shall avoid retaining raw screenshots, audio, or document contents unless needed and explicitly configured.
- Users shall be able to inspect and delete stored memories and conversation/task data subject to the product's retention design.
- Sensitive data shall not be sent to third-party AI providers unless required for the requested feature and covered by the user's configuration.

### 10.3 Reliability

- Task state shall survive backend restarts.
- The system shall use durable task and event storage.
- Agents shall send periodic heartbeats.
- Connections shall recover after temporary network interruptions.
- Retries shall use bounded backoff.
- Duplicate task submissions and actions shall be mitigated with idempotency keys.
- Errors shall be logged with correlation identifiers.

### 10.4 Performance

Initial targets for the MVP, to be validated during implementation:

- Typical text response should begin within 3 seconds under normal network and provider conditions.
- Task status events should normally appear within 2 seconds of being received by the backend.
- Device health should update at least once every 30 seconds while connected.
- The application should remain usable on a 16 GB RAM development machine when local model inference is disabled.
- Actual task duration depends on the requested work, device performance, network, and AI provider.

These are engineering targets, not guaranteed service-level commitments.

### 10.5 Compatibility

- Windows 11 is the initial Windows target.
- Kali Linux is the initial Linux target.
- Linux automation must detect whether the active session uses X11 or Wayland and handle unsupported environments explicitly.
- Android 10 or later is the initial mobile target, with Android 13 or later preferred.
- The backend should run locally during development and support containerized deployment.

### 10.6 Maintainability

- Use typed API contracts and validated request/response schemas.
- Keep provider integrations behind adapters.
- Maintain unit, integration, and end-to-end tests.
- Version desktop-agent protocols.
- Document setup, configuration, security, and recovery procedures.
- Use structured logs and task correlation IDs.

---

## 11. Proposed Technical Product Components

This section defines logical product boundaries. It does not require every component to be a separate deployable service.

| Component | Preferred implementation | Responsibility |
|---|---|---|
| Aegis Gateway | Rust / Axum | Authentication, sessions, API routing, WebSocket connections |
| Aegis Core | Rust | Conversation coordination and central business logic |
| Gemini Adapter | Rust integration module | Gemini requests, structured output, model configuration |
| Hermes Adapter | Rust integration module | Delegation to the selected Hermes runtime |
| Task Orchestrator | Rust | Task planning flow, execution coordination, retries, recovery |
| Policy Engine | Rust | Risk checks, permissions, approval requirements |
| Memory Service | Rust initially; Python only for specialized processing | User-approved long-term context and preferences |
| Device Registry | Rust | Registered devices, capabilities, health, revocation |
| Windows Agent | Rust | Controlled Windows desktop execution |
| Linux Agent | Rust | Controlled Kali Linux desktop execution |
| Python AI Workers | Python | Specialized AI/ML, speech, and ecosystem-dependent workloads |
| Android Companion | Flutter / Dart | Remote text/voice commands, status, approvals |
| Desktop Companion | Tauri + React + TypeScript | Desktop conversation, task and device interface |
| Voice Service | Rust coordination + Python/local speech tools where appropriate | Speech input/output and conversational voice sessions |
| Telephony Adapter | Rust integration module | Outbound calls through a supported provider |
| Notification Service | Rust backend integration + FCM | Push and in-app notifications |

### 11.1 Proposed polyglot technology baseline

Aegis shall use a **polyglot architecture**: each component uses the language and framework best suited to its responsibilities. Rust is the primary systems and backend language; Python is retained for AI/ML and ecosystem-specific workloads. This is a deliberate separation of responsibilities, not a requirement to rewrite every integration in one language.

| Component | Preferred technology | Responsibility |
|---|---|---|
| Core backend and gateway | Rust, Tokio, Axum | API, sessions, orchestration, task lifecycle, policy enforcement, real-time connections |
| Shared contracts | Serde, JSON Schema / OpenAPI | Typed and versioned messages between components |
| Database access | Rust, SQLx | Persistent task, device, approval, and audit data |
| Queue and cache | Redis | Background work coordination and transient state |
| Primary intelligence | Google Gemini API | Conversation, reasoning, vision, structured planning |
| Agent runtime | Hermes Agent | Delegated autonomous workflows, integrated through a compatibility adapter |
| AI/ML utilities | Python | ML libraries, model inference, data processing, and integrations where Python has a clear ecosystem advantage |
| Speech services | Python where useful; local Whisper-compatible STT and Piper-compatible TTS | Speech recognition and speech synthesis |
| Windows desktop agent | Rust | Authenticated, policy-controlled Windows operations |
| Kali Linux desktop agent | Rust | Authenticated, policy-controlled Linux operations |
| Desktop application shell | Tauri | Lightweight cross-platform desktop application |
| Desktop interface | React, TypeScript | Conversation, device management, task monitoring, settings |
| Android application | Flutter, Dart | Remote commands, voice interface, approvals, notifications |
| Browser automation | Playwright | Browser workflows, exposed through a controlled automation adapter |
| Push notifications | Firebase Cloud Messaging | Android notifications |
| Conversational voice | Gemini Live or compatible provider | Real-time conversational audio |
| Outbound telephony | Exotel Connect Voice AI or another verified provider | User-authorized outbound calls |
| Private connectivity | Tailscale or equivalent | Secure connectivity during development and remote use |
| Local development | Docker Compose where useful | Repeatable local infrastructure |

**Language boundary rules**

- Rust owns canonical task state, orchestration, device identity, authorization, policy decisions, and desktop-agent execution.
- Python services are specialized workers. They communicate with the Rust core through authenticated, versioned APIs or structured messages; they do not independently own task state or security policy.
- Hermes remains an independent agent runtime. Aegis integrates through the supported interface for the selected Hermes version and does not recreate its agent loop.
- Gemini access is isolated behind a provider adapter so model identifiers and providers can change without rewriting orchestration.
- Desktop agents enforce local permissions as well as backend policy. A backend approval does not bypass local OS permissions.
- Use a modular Rust backend first. Split components into separate processes only where isolation, platform dependencies, scaling, or reliability justify it.

The exact Hermes interface, Gemini API capabilities, desktop automation libraries, and voice/telephony provider behavior must be verified in a technical spike before implementation commitments are finalized.

Avoid adding a second agent framework such as LangChain or LangGraph until a concrete requirement justifies it.

---

### 11.2 Polyglot service communication

Rust shall be the control plane and source of truth. Python workers and external runtimes shall be treated as execution or capability providers.

- Use HTTP/JSON for request-response integrations and WebSockets for real-time client/device events.
- Define versioned request and response schemas for every cross-language boundary.
- Include task ID, correlation ID, device ID where relevant, idempotency key where applicable, and schema version in execution messages.
- Authenticate service-to-service calls and validate all payloads at the receiving boundary.
- Use bounded timeouts, retries with backoff, and explicit error categories.
- Do not pass arbitrary executable code from Rust to Python workers.
- Do not allow a Python worker or Hermes run to modify canonical task state directly; they return structured events/results to Aegis Core.

### 11.3 Initial repository direction

The repository should reflect the technology boundaries without turning every folder into a separately deployed service:

```text
Aegis-AI/
├── apps/
│   ├── desktop/              # Tauri + React + TypeScript
│   └── mobile/               # Flutter + Dart
├── crates/
│   ├── aegis-core/           # Rust core and orchestration
│   ├── aegis-gateway/        # Rust API and WebSocket gateway
│   ├── aegis-policy/         # Rust permissions and approvals
│   ├── aegis-integrations/   # Gemini, Hermes, Exotel adapters
│   ├── aegis-agent-common/   # Shared device-agent contracts
│   ├── aegis-agent-windows/  # Windows-specific Rust agent
│   └── aegis-agent-linux/    # Linux-specific Rust agent
├── services/
│   ├── ai-python/            # Specialized Python AI/ML workers
│   └── voice-python/         # Python speech utilities where appropriate
├── packages/
│   └── api-contracts/        # Versioned schemas and shared contracts
├── infrastructure/
│   ├── docker/
│   ├── database/
│   └── deployment/
├── docs/
├── scripts/
├── Cargo.toml
├── docker-compose.yml
└── .env.example
```

This is a logical starting structure. Modules may be combined or split after implementation evidence supports the change.

---

## 12. High-Level API Requirements

Initial REST endpoints:

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/v1/chat` | Submit a conversation message |
| POST | `/api/v1/tasks` | Create an actionable task |
| GET | `/api/v1/tasks/{task_id}` | Read task status and summary |
| POST | `/api/v1/tasks/{task_id}/cancel` | Request cancellation |
| POST | `/api/v1/tasks/{task_id}/resume` | Resume an eligible paused task |
| GET | `/api/v1/devices` | List registered devices |
| POST | `/api/v1/devices/register` | Register a device |
| POST | `/api/v1/approvals/{approval_id}/approve` | Approve a specific action |
| POST | `/api/v1/approvals/{approval_id}/reject` | Reject a specific action |
| POST | `/api/v1/calls` | Request an authorized outbound call |
| GET | `/api/v1/calls/{call_id}` | Read call status |

Initial WebSocket channels:

- `/ws/v1/chat`
- `/ws/v1/tasks`
- `/ws/v1/devices/{device_id}`
- `/ws/v1/voice`

API details, payload schemas, authentication, and error contracts shall be defined in the technical specification.

---

## 13. Data Requirements

Proposed core entities:

- `users`
- `devices`
- `device_capabilities`
- `sessions`
- `messages`
- `tasks`
- `task_events`
- `approvals`
- `agent_runs`
- `device_actions`
- `call_records`
- `memories`
- `audit_logs`

Data rules:

- Every task shall have a unique identifier and owner.
- Every device action shall be associated with a task and device.
- Approval records shall identify the exact action being approved.
- Agent-run identifiers shall be stored as external references, not used as the canonical task ID.
- Call records shall be associated with a task when applicable but shall maintain their own lifecycle.
- Sensitive values and provider secrets shall not be stored in ordinary application logs.
- Retention periods and deletion behavior shall be documented before production use.

---

## 14. Integrations and External Dependencies

### 14.1 Google Gemini

Used for conversation, intent classification, task planning, structured outputs, and supported multimodal interpretation.

Requirements:

- Configurable model identifiers.
- Quota and rate-limit handling.
- Provider errors surfaced in a user-friendly way.
- No assumption of unlimited free usage.
- Sensitive-data handling reviewed against the selected provider plan and terms.

### 14.2 Hermes Agent

Used as the delegated autonomous execution runtime.

Requirements:

- Verify the exact supported interface for the selected release.
- Keep integration details inside the Hermes adapter.
- Handle runtime availability, timeout, and version incompatibility.
- Limit delegated permissions and context.

### 14.3 Telephony provider

Used only for optional outbound conversational calls.

Requirements:

- Verify country support, number requirements, API behavior, pricing, and regulatory obligations.
- Store provider credentials securely.
- Require explicit user configuration and authorization.
- Handle no-answer, busy, rejected, and provider-error outcomes.

### 14.4 Firebase Cloud Messaging

Used for Android push notifications when configured. Push notifications should avoid exposing sensitive task content on a locked screen unless the user enables detailed previews.

### 14.5 Remote connectivity

A private overlay network such as Tailscale may be used during development. The product should prefer authenticated outbound agent connections and must not require exposing desktop-control ports directly to the public internet.

---

## 15. Acceptance Criteria

The MVP is considered ready for an internal demonstration when all of the following are true:

1. A user can send a text request to Aegis.
2. Gemini can distinguish a normal question from an actionable request.
3. Aegis can generate and validate a structured task plan.
4. Aegis can dispatch a bounded task through the Hermes adapter.
5. A registered Windows agent can receive and execute at least one approved end-to-end workflow.
6. A registered Kali Linux agent can receive and execute at least one approved end-to-end workflow.
7. The Android app can send a command and select a connected device.
8. The user can see task progress from Android.
9. A sensitive action is blocked until approval is granted.
10. The user can cancel a running task and see the cancellation result.
11. A simulated network interruption does not corrupt the canonical task record.
12. Aegis verifies an outcome using evidence before reporting completion.
13. The task history records the plan, major events, result, and relevant errors.
14. Provider secrets are not present in the client application or source repository.
15. A failed phone call, when telephony is later enabled, does not change the task's verified result.

A complete public release requires additional security review, compatibility testing, privacy documentation, and operational readiness.

---

## 16. Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Hermes interface changes | Integration breaks | Versioned adapter and compatibility tests |
| Gemini quota or pricing changes | Requests fail or costs increase | Quota handling, configurable models, usage limits |
| Desktop UI changes | Automation becomes unreliable | Capability checks, evidence-based verification, bounded workflows |
| Wayland/X11 differences | Linux automation incompatibility | Detect session type and provide environment-specific adapters |
| Device disconnects | Tasks become interrupted | Heartbeats, durable state, safe recovery rules |
| Prompt injection in external content | Unsafe actions | Treat external content as untrusted data; policy-check tool actions |
| Unrestricted command execution | Device compromise or data loss | Allowlist, scoped workspaces, approvals, local enforcement |
| Accidental screen/audio capture | Privacy breach | Task-scoped capture, visible indicators, minimal retention |
| Telephony charges | Unexpected expense | Opt-in calling, cost disclosure, usage limits |
| False completion report | Loss of trust | Independent verification and explicit unverified state |
| 16 GB RAM constraints | Slow development environment | Avoid mandatory local LLMs; run only necessary services |

---

## 17. Delivery Roadmap

Indicative roadmap for a solo developer or small team. Timing depends on experience, integration availability, and testing depth.

| Phase | Focus | Deliverable |
|---|---|---|
| 0 | Foundation | Repository, Rust workspace, Axum service, database, logging, shared API contracts |
| 1 | Gemini conversation | Working text chat and structured intent output |
| 2 | Task orchestration | Task schema, state machine, task events, policy checks |
| 3 | Hermes integration | Adapter, delegated task execution, timeout/error handling |
| 4 | Desktop agents | Windows and Kali registration, heartbeat, scoped actions |
| 5 | End-to-end workflow | Verified task execution, cancellation, approvals, recovery |
| 6 | Android companion | Text commands, device selection, live task monitoring |
| 7 | Voice | In-app speech input and spoken response |
| 8 | Conversational calls | Opt-in outbound call integration and call-state tracking |
| 9 | Hardening | Security, privacy, compatibility, reliability, documentation |

A realistic first milestone is not a fully featured assistant. It is one narrow, reliable workflow:

**Android or desktop text command → Gemini plan → Hermes delegation → selected desktop agent performs a permitted action → Aegis verifies the result → user sees the report.**

Expand the range of actions only after this path is dependable.

---

## 18. Analytics and Observability

The initial product should record operational metrics without collecting unnecessary personal content.

Suggested metrics:

- Task creation count and outcome distribution.
- Task duration and time spent in each state.
- Device online availability and reconnect frequency.
- Agent execution errors and timeouts.
- Approval request count and response time.
- Verification success and failure rates.
- Gemini request latency, quota errors, and usage where available.
- Hermes delegation success and failure rates.
- Telephony call attempt and outcome counts.

Logs should use correlation IDs and redact secrets, authentication tokens, and sensitive user content.

---

## 19. Open Decisions

The following decisions must be finalized during implementation:

1. Exact Hermes release and supported integration interface.
2. Gemini model selection and fallback policy.
3. Whether the initial Rust backend runs only on the main laptop or on an always-on home server.
4. Whether desktop UI is required in the first internal MVP or Android plus a web/admin interface is sufficient.
5. Exact Windows and Kali desktop automation libraries after testing on the target environments.
6. Task and artifact retention periods.
7. Approval policy defaults and user-configurable risk levels.
8. Voice provider and local/cloud fallback behavior.
9. Telephony provider plan, caller ID, destination verification, and cost controls.
10. Whether remote connectivity uses Tailscale or another private network solution.

No open decision should be silently treated as a confirmed product commitment.

---

## 20. Definition of Done

A feature is done only when:

- Its behavior is documented.
- Inputs and outputs are validated.
- Permissions and failure paths are implemented.
- Relevant tests pass.
- Logs do not expose secrets.
- User-facing status and error messages are clear.
- The feature has been tested on its target platform.
- The feature does not claim success without appropriate evidence.
- Any external cost, permission, or privacy implications are disclosed.

---

## 21. Success Definition

Aegis AI succeeds when the user can reliably delegate useful computer work from a natural-language instruction, understand what the system is doing, intervene when necessary, and trust the final report because it is supported by verification.

The first release should prioritize **reliability, safety, and a complete end-to-end workflow** over a large number of flashy features.
