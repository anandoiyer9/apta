-- Product-local receipt lifecycle for provider-independent execution evidence.
-- Request and receipt envelopes contain opaque references and commitments only.
CREATE TABLE apta_evidence.receipt_records (
    receipt_request_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    action TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id TEXT NOT NULL,
    provider_code TEXT NOT NULL,
    handling_mode TEXT NOT NULL CHECK (handling_mode IN ('synchronous', 'asynchronous')),
    failure_policy TEXT NOT NULL CHECK (failure_policy IN ('fail_closed', 'commit_then_reconcile', 'not_required')),
    receipt_status TEXT NOT NULL CHECK (
        receipt_status IN (
            'not_required',
            'pending',
            'issued',
            'verification_failed',
            'issuance_failed',
            'reconciled'
        )
    ),
    idempotency_key TEXT NOT NULL UNIQUE,
    request_commitment_sha256 TEXT NOT NULL CHECK (
        request_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'
    ),
    evidence_commitment_sha256 TEXT NOT NULL CHECK (
        evidence_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'
    ),
    request_envelope JSONB NOT NULL,
    receipt_id TEXT UNIQUE,
    receipt_envelope JSONB,
    verification_result JSONB,
    failure_code TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    CHECK (resource_id = application_id),
    CHECK (
        (receipt_status IN ('pending', 'issuance_failed') AND receipt_envelope IS NULL)
        OR
        (receipt_status IN ('issued', 'verification_failed', 'reconciled') AND receipt_envelope IS NOT NULL)
        OR
        receipt_status = 'not_required'
    )
);

CREATE INDEX idx_apta_receipt_records_application_time
    ON apta_evidence.receipt_records (application_id, created_at DESC);

CREATE INDEX idx_apta_receipt_records_reconciliation
    ON apta_evidence.receipt_records (receipt_status, updated_at)
    WHERE receipt_status IN ('pending', 'issuance_failed', 'verification_failed');

COMMENT ON TABLE apta_evidence.receipt_records IS
    'Provider-independent receipt requests, explicit lifecycle status, safe commitment envelopes, and verification results.';

COMMENT ON COLUMN apta_evidence.receipt_records.receipt_envelope IS
    'Versioned provider envelope. The local mock is explicitly non-production and not a cryptographic signature.';
