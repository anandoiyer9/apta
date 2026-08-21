ALTER TABLE apta_evidence.execution_records
    ADD COLUMN receipt_location BIGINT;

ALTER TABLE apta_evidence.protected_handoffs
    ADD COLUMN protected_payload_safe_view JSONB;

CREATE TABLE apta_evidence.tcrypt_field_transactions (
    handoff_id TEXT NOT NULL REFERENCES apta_agent.agent_handoffs(handoff_id) ON DELETE RESTRICT,
    field_name TEXT NOT NULL,
    reference_commitment_sha256 CHAR(64) NOT NULL,
    location BIGINT NOT NULL CHECK (location >= 0),
    roundtrip_verified BOOLEAN NOT NULL,
    mask_block_height BIGINT NOT NULL CHECK (mask_block_height >= 0),
    mask_batch_id TEXT NOT NULL,
    mask_result_sha256 CHAR(64) NOT NULL,
    unmask_block_height BIGINT NOT NULL CHECK (unmask_block_height >= 0),
    unmask_batch_id TEXT NOT NULL,
    unmask_result_sha256 CHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (handoff_id, field_name)
);

COMMENT ON TABLE apta_evidence.tcrypt_field_transactions IS
    'Durable projection of finalized TCrypt mask/unmask transaction evidence returned by the Weilliptic platform.';
