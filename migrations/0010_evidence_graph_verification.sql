-- Persist verification and selective-disclosure outcomes for the evidence graph.
-- Graph nodes and edges are projected from immutable underwriting lineage at read
-- time; these tables retain every user-invoked verification or disclosure result.

CREATE TABLE apta_evidence.graph_verification_runs (
    verification_run_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    decision_id TEXT NOT NULL REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    principal_id TEXT NOT NULL,
    challenge_mode TEXT NOT NULL CHECK (challenge_mode IN (
        'live', 'tampered_copy', 'missing_receipt_copy', 'broken_link_copy'
    )),
    verification_status TEXT NOT NULL CHECK (verification_status IN (
        'verified', 'incomplete', 'tamper_detected', 'missing_receipt', 'broken_link'
    )),
    node_count INTEGER NOT NULL CHECK (node_count >= 0),
    edge_count INTEGER NOT NULL CHECK (edge_count >= 0),
    failures JSONB NOT NULL,
    graph_commitment_sha256 TEXT NOT NULL CHECK (graph_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    checked_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX idx_apta_graph_verification_application
    ON apta_evidence.graph_verification_runs(application_id, checked_at DESC);

CREATE TABLE apta_evidence.selective_disclosure_packages (
    disclosure_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    decision_id TEXT NOT NULL REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    purpose TEXT NOT NULL,
    recipient TEXT NOT NULL,
    created_by_principal TEXT NOT NULL,
    disclosed_node_ids JSONB NOT NULL,
    disclosed_snapshot JSONB NOT NULL,
    omitted_node_count INTEGER NOT NULL CHECK (omitted_node_count >= 0),
    package_commitment_sha256 TEXT NOT NULL CHECK (package_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TRIGGER trg_graph_verification_runs_immutable
    BEFORE UPDATE OR DELETE ON apta_evidence.graph_verification_runs
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

CREATE TRIGGER trg_selective_disclosure_packages_immutable
    BEFORE UPDATE OR DELETE ON apta_evidence.selective_disclosure_packages
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

COMMENT ON TABLE apta_evidence.graph_verification_runs IS
    'Immutable results from live lineage verification and non-mutating audit challenges.';
COMMENT ON TABLE apta_evidence.selective_disclosure_packages IS
    'Purpose-bound, PII-withheld evidence packages derived from a completed decision graph.';
