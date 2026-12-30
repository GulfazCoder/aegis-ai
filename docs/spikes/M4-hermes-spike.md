# M4 Compatibility Spike: Hermes Agent (`NousResearch/hermes-agent`)

**Date:** 2026-12-29  
**Target Repository:** `https://github.com/NousResearch/hermes-agent`  
**Verified Release Tag:** `v1.1.2`  
**Decision Reference:** `DEC-001`

## Findings
1. **Available Interfaces in `v1.1.2`:**
   - **ACP (Agent Communication Protocol) adapter (`acp_adapter/`):** Includes `gateway_server.py`, `session.py`, `events.py`, `permissions.py`, `auth.py`, and `tools.py` for structured session/run/event/permission exchange.
   - **CLI / Python runner (`cli.py`, `run_agent.py`):** Local Python execution entrypoints.
2. **Transport & Auth:**
   - HTTP/JSON + Bearer token over loopback/private network (`HERMES_BASE_URL`, `HERMES_AUTH_TOKEN`), isolating Hermes in its own Python process outside Rust Core.
3. **Trust Boundary (`RULE-030`, `RULE-031`, `RULE-032`):**
   - Aegis passes only `task_id`, `instruction`, `allowed_capabilities`, `workspace_scope`, `timeout_secs`, and `max_output_bytes`.
   - Master API keys, DB credentials, and unrestricted shell access are never passed to Hermes.
   - Hermes `external_run_id` is stored in `agent_runs`; Hermes output is treated as untrusted evidence and never marks a canonical task `COMPLETED`.
