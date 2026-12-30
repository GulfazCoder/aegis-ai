-- Aegis AI — M1 Initial P0 Schema (PostgreSQL)
-- Matches docs/Schema.md §4 and §7.

CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- 1. users
CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email VARCHAR(320) UNIQUE,
    username VARCHAR(120) UNIQUE,
    password_hash TEXT,
    identity_ref TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_users_identity CHECK (
        email IS NOT NULL OR username IS NOT NULL OR identity_ref IS NOT NULL
    )
);

-- 2. devices
CREATE TABLE devices (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id),
    name VARCHAR(120) NOT NULL,
    platform VARCHAR(32) NOT NULL,
    os_version TEXT,
    agent_version VARCHAR(64) NOT NULL,
    status VARCHAR(24) NOT NULL DEFAULT 'PENDING',
    last_seen_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_devices_user_status ON devices (user_id, status);

-- 3. device_capabilities
CREATE TABLE device_capabilities (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    device_id UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    capability VARCHAR(120) NOT NULL,
    schema_version VARCHAR(32) NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    metadata JSONB,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_device_capability UNIQUE (device_id, capability, schema_version)
);

-- 4. sessions
CREATE TABLE sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id),
    client_type VARCHAR(24) NOT NULL,
    token_hash VARCHAR(128) NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    last_seen_at TIMESTAMPTZ
);

CREATE INDEX idx_sessions_user_expiry ON sessions (user_id, expires_at);

-- 5. messages
CREATE TABLE messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id UUID NOT NULL REFERENCES sessions(id),
    role VARCHAR(24) NOT NULL,
    content TEXT,
    content_ref TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    metadata JSONB,
    CONSTRAINT chk_messages_content_xor CHECK (
        NOT (content IS NOT NULL AND content_ref IS NOT NULL)
    )
);

CREATE INDEX idx_messages_session_created ON messages (session_id, created_at);

-- 6. tasks (canonical state owned by Aegis Core)
CREATE TABLE tasks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id),
    session_id UUID REFERENCES sessions(id),
    device_id UUID REFERENCES devices(id),
    original_instruction TEXT NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'CREATED',
    plan_json JSONB,
    plan_version VARCHAR(32),
    risk_level VARCHAR(24),
    required_capabilities JSONB,
    current_step_id UUID,
    progress_summary TEXT,
    idempotency_key VARCHAR(160),
    failure_code VARCHAR(80),
    failure_message TEXT,
    result_json JSONB,
    verification_status VARCHAR(32),
    verification_evidence JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ
);

CREATE UNIQUE INDEX uq_tasks_user_idempotency
    ON tasks (user_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
CREATE INDEX idx_tasks_user_created ON tasks (user_id, created_at DESC);
CREATE INDEX idx_tasks_status_updated ON tasks (status, updated_at);

-- 7. task_steps
CREATE TABLE task_steps (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    task_id UUID NOT NULL REFERENCES tasks(id),
    sequence INTEGER NOT NULL CHECK (sequence >= 0),
    name VARCHAR(200) NOT NULL,
    action_type VARCHAR(120) NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'PENDING',
    input_ref TEXT,
    input_json JSONB,
    result_ref TEXT,
    result_json JSONB,
    deadline_at TIMESTAMPTZ,
    started_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    CONSTRAINT uq_task_steps_sequence UNIQUE (task_id, sequence)
);

-- 8. task_events (append-oriented)
CREATE TABLE task_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    task_id UUID NOT NULL REFERENCES tasks(id),
    event_type VARCHAR(100) NOT NULL,
    payload_json JSONB NOT NULL,
    sequence_no BIGINT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_task_events_task_created ON task_events (task_id, created_at);

-- 9. approvals (exact-action bound)
CREATE TABLE approvals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    task_id UUID NOT NULL REFERENCES tasks(id),
    action_id VARCHAR(160) NOT NULL,
    user_id UUID NOT NULL REFERENCES users(id),
    status VARCHAR(24) NOT NULL DEFAULT 'PENDING',
    action_summary TEXT NOT NULL,
    action_digest VARCHAR(128) NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    decided_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_approvals_user_status_expiry ON approvals (user_id, status, expires_at);

-- 10. agent_runs (delegated runtimes such as Hermes)
CREATE TABLE agent_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    task_id UUID NOT NULL REFERENCES tasks(id),
    runtime VARCHAR(40) NOT NULL,
    external_run_id TEXT,
    status VARCHAR(32) NOT NULL,
    request_ref TEXT,
    result_ref TEXT,
    error_code VARCHAR(80),
    started_at TIMESTAMPTZ,
    ended_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_agent_runs_task_created ON agent_runs (task_id, created_at);

-- 11. device_actions
CREATE TABLE device_actions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    task_id UUID NOT NULL REFERENCES tasks(id),
    device_id UUID NOT NULL REFERENCES devices(id),
    action_type VARCHAR(120) NOT NULL,
    schema_version VARCHAR(32) NOT NULL,
    idempotency_key VARCHAR(160) NOT NULL,
    status VARCHAR(32) NOT NULL DEFAULT 'QUEUED',
    approval_id UUID REFERENCES approvals(id),
    arguments_ref TEXT,
    result_ref TEXT,
    error_code VARCHAR(80),
    deadline_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_device_actions_idempotency UNIQUE (device_id, idempotency_key)
);

-- 12. audit_logs (append-oriented)
CREATE TABLE audit_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID REFERENCES users(id),
    device_id UUID REFERENCES devices(id),
    action VARCHAR(120) NOT NULL,
    target_ref TEXT,
    outcome VARCHAR(32) NOT NULL,
    details_json JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_logs_created ON audit_logs (created_at DESC);
CREATE INDEX idx_audit_logs_user_created ON audit_logs (user_id, created_at DESC);
