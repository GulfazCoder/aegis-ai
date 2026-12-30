# Aegis AI — Security, Privacy & Operations Guide

**Version:** 1.0  
**Scope:** Rust control plane (`aegis-gateway`, `aegis-core`, `aegis-db`, `aegis-policy`), Gemini/Hermes adapters, Windows & Kali agents, Desktop UI (`apps/desktop`), Android companion (`apps/android`).

---

## 1. Trust Boundaries & Authority
1. **Aegis Core is the sole authority (`RULE-010`):** Only `TaskService` and `AegisStore` may transition canonical task state.
2. **Untrusted Model & Runtime Outputs (`RULE-020`, `RULE-023`, `RULE-031`):**
   - Gemini proposals are strictly validated against allowlisted `action_type`s (`workspace.health`, `workspace.list`, `tests.run`, `application.launch`, `browser.workflow`) and require a `verification_strategy`.
   - Model `risk_hint` cannot downgrade `MEDIUM`/`HIGH` actions to `LOW`. Unknown actions fail closed (`Deny`).
   - Hermes runs are bounded (`allowed_capabilities`, `workspace_scope`, `timeout_secs`, `DEFAULT_MAX_OUTPUT_BYTES`) and never mark tasks `COMPLETED`.
3. **Device Agents (`RULE-040`–`RULE-045`):**
   - Outbound authenticated WSS (`/ws/v1/devices/{device_id}`), SHA-256 token hashing, single-use expiring pairing challenges, and immediate revocation.
   - Local second-boundary validation rejects expired, unsupported, or replayed `action_id`s and blocks `..` / absolute path traversal (`resolve_scoped_path`).

---

## 2. Secrets & Credential Handling (`RULE-063`)
- **Never commit `.env`**, private keys, or API keys. Only `.env.example` belongs in Git.
- `AegisConfig` redacts `database_url`, `redis_url`, `gemini_api_key`, `hermes_auth_token`, `token_signing_key`, and `encryption_key` in `Debug` output and fails startup in `production` if signing/encryption keys are absent.
- Session tokens and device tokens are stored only as SHA-256 digests in PostgreSQL (`sessions.token_hash`, `devices.token_hash`).
- Frontend clients (`apps/desktop`, `apps/android`) never receive or store Gemini, Hermes, or database secrets.

---

## 3. Emergency Stop & Incident Response (`RULE-054`)
- **Emergency Stop (UI / API):** Cancels all non-terminal tasks via `POST /api/v1/tasks/{task_id}/cancel`, recording `task.cancelled` events and `audit_logs` entries.
- **Compromised Device:** Revoke immediately via `POST /api/v1/devices/{device_id}/revoke` (clears `token_hash`, sets `status = 'REVOKED'`, rejects future WSS/HTTP auth).
- **Compromised Session:** Revoke via `POST /api/v1/auth/logout` or rotate `AEGIS_TOKEN_SIGNING_KEY` and restart `aegis-gateway`.

---

## 4. Database Backup, Restore & Retention (`M10.07`, `M10.12`)
- **Backup PostgreSQL:**
  ```sh
  pg_dump -h 127.0.0.1 -U aegis -d aegis -F c -f aegis_backup.dump
  ```
- **Restore PostgreSQL:**
  ```sh
  pg_restore -h 127.0.0.1 -U aegis -d aegis --clean --if-exists aegis_backup.dump
  ```
- **Startup Recovery:** On boot, `aegis-gateway` calls `reconcile_transient_tasks`, moving any `QUEUED` or `RUNNING` tasks interrupted by a crash/restart to `VERIFICATION_REQUIRED` without blindly replaying non-idempotent actions.
- **Data Minimization:** Full screenshots/audio/raw files are not retained in PostgreSQL rows by default.

---

## 5. Pre-Release Verification Checklist
Run before tagging a release:
```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
And for the desktop UI:
```sh
cd apps/desktop && npm run build
```
