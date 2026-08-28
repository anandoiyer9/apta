ALTER TABLE apta_evidence.protected_handoffs
    DROP CONSTRAINT protected_handoffs_protection_provider_check;

ALTER TABLE apta_evidence.protected_handoffs
    ADD CONSTRAINT protected_handoffs_protection_provider_check
    CHECK (protection_provider IN ('none', 'tcrypt', 'apta_secure_envelope'));

ALTER TABLE apta_evidence.protected_handoffs
    ADD COLUMN protection_method TEXT,
    ADD COLUMN key_reference TEXT;

CREATE TABLE apta_evidence.handoff_field_protections (
    handoff_id TEXT NOT NULL REFERENCES apta_agent.agent_handoffs(handoff_id) ON DELETE RESTRICT,
    field_name TEXT NOT NULL,
    protection_provider TEXT NOT NULL CHECK (protection_provider IN ('tcrypt', 'apta_secure_envelope')),
    algorithm TEXT NOT NULL,
    key_id TEXT,
    reference_commitment_sha256 CHAR(64) NOT NULL,
    nonce_sha256 CHAR(64),
    aad_sha256 CHAR(64),
    ciphertext_sha256 CHAR(64),
    roundtrip_verified BOOLEAN NOT NULL,
    provider_evidence JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (handoff_id, field_name)
);

COMMENT ON TABLE apta_evidence.handoff_field_protections IS
    'Provider-neutral field protection evidence. Ciphertext and commitments are retained; plaintext and key material are excluded.';

COMMENT ON COLUMN apta_evidence.protected_handoffs.key_reference IS
    'Non-secret key identifier only. Key material remains outside PostgreSQL.';
