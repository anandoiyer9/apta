-- Apta underwriting-decision vertical slice.
-- Separates immutable facts, calculations, policy/AUS evaluations, agent
-- recommendation, and human determination for the submitted synthetic case.

ALTER TABLE apta_core.applications
    ADD COLUMN underwriting_version INTEGER NOT NULL DEFAULT 0 CHECK (underwriting_version >= 0);

CREATE TABLE apta_decisioning.decision_input_snapshots (
    decision_input_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    application_version_id TEXT NOT NULL REFERENCES apta_core.application_versions(application_version_id) ON DELETE RESTRICT,
    aggregate_version BIGINT NOT NULL CHECK (aggregate_version > 1),
    input_schema TEXT NOT NULL,
    input_commitment_sha256 TEXT NOT NULL CHECK (input_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    source_evidence_manifest_id TEXT NOT NULL REFERENCES apta_evidence.evidence_manifests(manifest_id) ON DELETE RESTRICT,
    snapshot JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (application_id, aggregate_version)
);

CREATE TABLE apta_decisioning.verified_facts (
    verified_fact_id TEXT PRIMARY KEY,
    decision_input_id TEXT NOT NULL REFERENCES apta_decisioning.decision_input_snapshots(decision_input_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    fact_code TEXT NOT NULL,
    fact_category TEXT NOT NULL CHECK (fact_category IN ('credit', 'capacity', 'capital', 'collateral', 'compliance', 'documentation')),
    fact_status TEXT NOT NULL CHECK (fact_status IN ('verified', 'conflicting', 'missing', 'stale')),
    observed_value_masked TEXT NOT NULL,
    normalized_value_integer BIGINT,
    unit TEXT NOT NULL,
    source_evidence_refs JSONB NOT NULL,
    fact_commitment_sha256 TEXT NOT NULL CHECK (fact_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    verified_by TEXT NOT NULL,
    verified_at TIMESTAMPTZ NOT NULL,
    UNIQUE (decision_input_id, fact_code)
);

CREATE TABLE apta_decisioning.calculation_results (
    calculation_id TEXT PRIMARY KEY,
    decision_input_id TEXT NOT NULL REFERENCES apta_decisioning.decision_input_snapshots(decision_input_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    calculation_code TEXT NOT NULL,
    calculation_version TEXT NOT NULL,
    result_integer BIGINT NOT NULL,
    result_unit TEXT NOT NULL CHECK (result_unit IN ('basis_points', 'cents', 'months')),
    rounding_rule TEXT NOT NULL,
    input_fact_ids JSONB NOT NULL,
    calculation_commitment_sha256 TEXT NOT NULL CHECK (calculation_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    calculated_at TIMESTAMPTZ NOT NULL,
    UNIQUE (decision_input_id, calculation_code)
);

CREATE TABLE apta_decisioning.policy_evaluations (
    policy_evaluation_id TEXT PRIMARY KEY,
    decision_input_id TEXT NOT NULL REFERENCES apta_decisioning.decision_input_snapshots(decision_input_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    policy_bundle_version TEXT NOT NULL,
    rule_id TEXT NOT NULL,
    finding_code TEXT NOT NULL,
    finding_result TEXT NOT NULL CHECK (finding_result IN ('pass', 'fail', 'manual_review')),
    explanation TEXT NOT NULL,
    observed_value TEXT NOT NULL,
    threshold_value TEXT NOT NULL,
    evidence_refs JSONB NOT NULL,
    evaluation_commitment_sha256 TEXT NOT NULL CHECK (evaluation_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    evaluated_at TIMESTAMPTZ NOT NULL,
    UNIQUE (decision_input_id, rule_id)
);

CREATE TABLE apta_decisioning.model_evaluations (
    model_evaluation_id TEXT PRIMARY KEY,
    decision_input_id TEXT NOT NULL REFERENCES apta_decisioning.decision_input_snapshots(decision_input_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    model_kind TEXT NOT NULL CHECK (model_kind = 'aus_style_simulation'),
    model_manifest_version TEXT NOT NULL,
    data_snapshot_sha256 TEXT NOT NULL CHECK (data_snapshot_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    recommendation TEXT NOT NULL CHECK (recommendation IN ('approve_eligible', 'approve_ineligible', 'refer', 'suspend', 'deny')),
    findings JSONB NOT NULL,
    stale BOOLEAN NOT NULL DEFAULT FALSE,
    evaluation_commitment_sha256 TEXT NOT NULL CHECK (evaluation_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    evaluated_at TIMESTAMPTZ NOT NULL,
    UNIQUE (decision_input_id, model_kind)
);

CREATE TABLE apta_decisioning.agent_recommendations (
    recommendation_id TEXT PRIMARY KEY,
    decision_input_id TEXT NOT NULL REFERENCES apta_decisioning.decision_input_snapshots(decision_input_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    agent_run_id TEXT NOT NULL UNIQUE,
    agent_code TEXT NOT NULL REFERENCES apta_agent.agent_definitions(agent_code) ON DELETE RESTRICT,
    agent_definition_version TEXT NOT NULL,
    tool_manifest_version TEXT NOT NULL,
    policy_bundle_version TEXT NOT NULL,
    model_manifest_version TEXT NOT NULL,
    recommended_outcome TEXT NOT NULL CHECK (recommended_outcome IN ('approve', 'approve_with_conditions', 'suspend', 'deny')),
    concise_rationale TEXT NOT NULL,
    proposed_conditions JSONB NOT NULL,
    adverse_action_reason_codes JSONB NOT NULL,
    unsupported_claims JSONB NOT NULL,
    human_review_required BOOLEAN NOT NULL CHECK (human_review_required),
    recommendation_commitment_sha256 TEXT NOT NULL CHECK (recommendation_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    analysis_snapshot JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (decision_input_id)
);

ALTER TABLE apta_decisioning.underwriting_decisions
    ADD COLUMN decision_input_id TEXT REFERENCES apta_decisioning.decision_input_snapshots(decision_input_id) ON DELETE RESTRICT,
    ADD COLUMN recommendation_id TEXT REFERENCES apta_decisioning.agent_recommendations(recommendation_id) ON DELETE RESTRICT,
    ADD COLUMN supersedes_decision_id TEXT REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    ADD COLUMN decision_commitment_sha256 TEXT CHECK (decision_commitment_sha256 IS NULL OR decision_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    ADD COLUMN authority_snapshot JSONB,
    ADD COLUMN override_applied BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN override_reason_code TEXT,
    ADD COLUMN override_rationale TEXT,
    ADD CONSTRAINT underwriting_override_reason_required CHECK (
        (override_applied AND override_reason_code IS NOT NULL AND override_rationale IS NOT NULL)
        OR
        (NOT override_applied AND override_reason_code IS NULL AND override_rationale IS NULL)
    );

CREATE TABLE apta_decisioning.human_determinations (
    determination_id TEXT PRIMARY KEY,
    decision_id TEXT NOT NULL UNIQUE REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    recommendation_id TEXT NOT NULL REFERENCES apta_decisioning.agent_recommendations(recommendation_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    outcome TEXT NOT NULL CHECK (outcome IN ('approve', 'approve_with_conditions', 'suspend', 'deny')),
    rationale TEXT NOT NULL,
    adverse_action_reason_codes JSONB NOT NULL,
    authority_snapshot JSONB NOT NULL,
    override_applied BOOLEAN NOT NULL,
    determination_commitment_sha256 TEXT NOT NULL CHECK (determination_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    determination_snapshot JSONB NOT NULL,
    determined_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE apta_decisioning.adverse_action_reason_catalog (
    reason_code TEXT PRIMARY KEY,
    customer_text TEXT NOT NULL,
    factor_category TEXT NOT NULL CHECK (factor_category IN ('credit', 'capacity', 'capital', 'collateral', 'documentation')),
    active BOOLEAN NOT NULL DEFAULT TRUE
);

INSERT INTO apta_decisioning.adverse_action_reason_catalog
    (reason_code, customer_text, factor_category)
VALUES
    ('CREDIT_HISTORY', 'Your credit history did not meet the requirements for the mortgage product requested.', 'credit'),
    ('EXCESSIVE_OBLIGATIONS', 'Your current monthly obligations were too high in relation to verified income.', 'capacity'),
    ('INSUFFICIENT_INCOME', 'We could not verify sufficient qualifying income for the mortgage payment requested.', 'capacity'),
    ('INADEQUATE_COLLATERAL', 'The property value or collateral characteristics did not support the requested loan amount.', 'collateral'),
    ('UNVERIFIABLE_INFORMATION', 'We could not verify information required to make a final credit decision.', 'documentation');

CREATE TABLE apta_decisioning.decision_command_idempotency (
    idempotency_key TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    principal_id TEXT NOT NULL,
    command_commitment_sha256 TEXT NOT NULL CHECK (command_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    result_type TEXT CHECK (result_type IN ('recommendation', 'determination')),
    result_id TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    CHECK ((result_id IS NULL) = (completed_at IS NULL)),
    CHECK ((result_type IS NULL) = (completed_at IS NULL))
);

ALTER TABLE apta_evidence.receipt_records
    ADD COLUMN decision_id TEXT REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT;

CREATE TRIGGER trg_decision_input_snapshots_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.decision_input_snapshots
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_verified_facts_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.verified_facts
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_calculation_results_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.calculation_results
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_policy_evaluations_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.policy_evaluations
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_model_evaluations_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.model_evaluations
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_agent_recommendations_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.agent_recommendations
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_underwriting_decisions_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.underwriting_decisions
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();
CREATE TRIGGER trg_human_determinations_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.human_determinations
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

-- Synthetic verification inputs for APT-10502. These simulate institution-owned
-- bureau, valuation, and control-provider responses; no live vendor is called.
INSERT INTO apta_credit.bureau_reports
    (report_id, application_id, applicant_id, bureau, score, score_model,
     pulled_at, report_reference, total_accounts, open_accounts,
     revolving_utilization_bps, monthly_debt_cents, hard_inquiries_12m,
     late_payments_24m, bankruptcies, fraud_alert, freeze_status, raw_report_sha256)
VALUES
    ('bureau_submit_exp', 'app_submit_001', 'borrower_app_submit_001', 'experian', 742, 'FICO Classic 2', '2026-08-07 09:14-07', 'EXP-SYN-APT10502', 18, 9, 1840, 136000, 1, 0, 0, FALSE, 'clear', encode(digest('app_submit_001:experian:synthetic', 'sha256'), 'hex')),
    ('bureau_submit_eqf', 'app_submit_001', 'borrower_app_submit_001', 'equifax', 735, 'FICO Classic 5', '2026-08-07 09:14-07', 'EQF-SYN-APT10502', 19, 9, 1910, 136000, 1, 0, 0, FALSE, 'clear', encode(digest('app_submit_001:equifax:synthetic', 'sha256'), 'hex')),
    ('bureau_submit_tu', 'app_submit_001', 'borrower_app_submit_001', 'transunion', 748, 'FICO Classic 4', '2026-08-07 09:14-07', 'TUC-SYN-APT10502', 18, 8, 1790, 136000, 1, 0, 0, FALSE, 'clear', encode(digest('app_submit_001:transunion:synthetic', 'sha256'), 'hex'));

INSERT INTO apta_credit.tri_merge_credit
    (application_id, applicant_id, experian_score, equifax_score,
     transunion_score, representative_score, selection_method,
     combined_monthly_debt_cents, generated_at)
VALUES
    ('app_submit_001', 'borrower_app_submit_001', 742, 735, 748, 742,
     'middle_of_three', 136000, '2026-08-07 09:15-07');

INSERT INTO apta_collateral.appraisals
    (appraisal_id, application_id, property_id, appraisal_type, order_status,
     ordered_at, completed_at, effective_date, appraiser_name, appraisal_company,
     appraiser_license_token, appraised_value_cents, confidence_score_bps,
     quality_risk_score, condition_rating, market_trend, review_status, report_sha256)
VALUES
    ('appraisal_submit_001', 'app_submit_001', 'property_submit_001', 'full_1004',
     'received', '2026-08-07 09:20-07', '2026-08-08 15:40-07', '2026-08-08',
     'Jordan Reyes', 'Bay Valuation Partners', 'tok_appraiser_submit_001',
     142000000, 9630, 2, 'C3', 'stable', 'pass',
     encode(digest('app_submit_001:appraisal:synthetic', 'sha256'), 'hex'));

INSERT INTO apta_collateral.appraisal_comparables
    (comparable_id, appraisal_id, line1, city, state_code, postal_code,
     sale_date, sale_price_cents, distance_miles, living_area_sqft,
     price_per_sqft_cents, gross_adjustment_bps, adjusted_value_cents, source)
VALUES
    ('comp_submit_001_a', 'appraisal_submit_001', '6124 Colton Boulevard', 'Oakland', 'CA', '94611', '2026-06-18', 138500000, 0.72, 2110, 65640, 510, 141200000, 'synthetic MLS extract'),
    ('comp_submit_001_b', 'appraisal_submit_001', '95 Estates Drive', 'Oakland', 'CA', '94611', '2026-05-27', 146000000, 1.04, 2265, 64459, 430, 143100000, 'synthetic MLS extract'),
    ('comp_submit_001_c', 'appraisal_submit_001', '18 Glenwood Glade', 'Piedmont', 'CA', '94611', '2026-07-09', 141500000, 1.18, 2175, 65057, 620, 141800000, 'synthetic MLS extract');

INSERT INTO apta_collateral.property_checks
    (check_id, application_id, property_id, check_type, provider_name, status,
     result_summary, reference_id, completed_at, expires_at)
VALUES
    ('check_submit_flood', 'app_submit_001', 'property_submit_001', 'flood', 'Synthetic Flood Determination', 'clear', 'Zone X; mandatory flood insurance not indicated.', 'FLOOD-SYN-10502', '2026-08-08 12:10-07', '2027-02-08 12:10-08'),
    ('check_submit_title', 'app_submit_001', 'property_submit_001', 'title', 'Synthetic Title Services', 'clear', 'Preliminary title report shows standard exceptions only.', 'TITLE-SYN-10502', '2026-08-08 13:32-07', NULL),
    ('check_submit_insurance', 'app_submit_001', 'property_submit_001', 'insurance', 'Synthetic Insurance Verification', 'pending', 'Binder requested; adequate hazard coverage must be confirmed before funding.', 'INS-SYN-10502', NULL, NULL);

COMMENT ON TABLE apta_decisioning.agent_recommendations IS
    'Structured recommendation only. The decision agent has no authority to approve, suspend, or deny credit.';
COMMENT ON TABLE apta_decisioning.human_determinations IS
    'Final human lending determination with frozen authority, evidence, and receipt bindings.';
