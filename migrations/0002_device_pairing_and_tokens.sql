-- Aegis AI — M5 Device Pairing Challenges & Revocable Device Credentials
-- Added as a new migration per RULE-061 (never edit 0001_initial_schema.sql).

ALTER TABLE devices
    ADD COLUMN IF NOT EXISTS token_hash VARCHAR(128) UNIQUE;

CREATE TABLE IF NOT EXISTS device_pairing_challenges (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    device_id UUID NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id),
    challenge_hash VARCHAR(128) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_device_pairing_device
    ON device_pairing_challenges (device_id, expires_at);
