CREATE TABLE IF NOT EXISTS application_snapshots (
    application_id TEXT PRIMARY KEY,
    stage TEXT NOT NULL,
    payload JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_application_snapshots_stage
    ON application_snapshots (stage);

CREATE TABLE IF NOT EXISTS audit_events (
    application_id TEXT NOT NULL,
    sequence BIGINT NOT NULL,
    event_kind TEXT NOT NULL,
    safe_payload JSONB NOT NULL,
    receipt_sha256_short TEXT NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (application_id, sequence)
);

CREATE INDEX IF NOT EXISTS idx_audit_events_application_sequence
    ON audit_events (application_id, sequence);
