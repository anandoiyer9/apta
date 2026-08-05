CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE SCHEMA IF NOT EXISTS apta_core;
CREATE SCHEMA IF NOT EXISTS apta_credit;
CREATE SCHEMA IF NOT EXISTS apta_collateral;
CREATE SCHEMA IF NOT EXISTS apta_documents;
CREATE SCHEMA IF NOT EXISTS apta_decisioning;
CREATE SCHEMA IF NOT EXISTS apta_agent;
CREATE SCHEMA IF NOT EXISTS apta_compliance;
CREATE SCHEMA IF NOT EXISTS apta_evidence;
CREATE SCHEMA IF NOT EXISTS apta_demo;

COMMENT ON SCHEMA apta_core IS 'Synthetic mortgage applicants, applications, properties, loans, income, assets, liabilities, and consent records.';
COMMENT ON SCHEMA apta_credit IS 'Synthetic three-bureau credit reports, tri-merge results, and credit-agent findings.';
COMMENT ON SCHEMA apta_collateral IS 'Synthetic appraisal, comparable-sale, title, flood, insurance, and property-risk evidence.';
COMMENT ON SCHEMA apta_documents IS 'Synthetic document inventory, versions, extraction jobs, and field-level provenance.';
COMMENT ON SCHEMA apta_decisioning IS 'Product eligibility, pricing, AUS, underwriting decisions, reasons, and conditions.';
COMMENT ON SCHEMA apta_agent IS 'Agent definitions, workflow execution, handoffs, tool calls, and human authority tasks.';
COMMENT ON SCHEMA apta_compliance IS 'Compliance checks, fair-lending review, HMDA data, and adverse-action delivery.';
COMMENT ON SCHEMA apta_evidence IS 'Evidence manifests, lineage, execution records, optional external receipts, and protected handoffs.';
COMMENT ON SCHEMA apta_demo IS 'Read-only presentation views for a realistic Apta demonstration.';

CREATE TABLE apta_core.staff_users (
    user_id TEXT PRIMARY KEY,
    employee_number TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    role_code TEXT NOT NULL CHECK (role_code IN (
        'loan_officer', 'processor', 'underwriter', 'senior_underwriter',
        'closing_specialist', 'qc_analyst', 'compliance_officer', 'system_service'
    )),
    team_name TEXT NOT NULL,
    branch_code TEXT NOT NULL,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE apta_core.applicants (
    applicant_id TEXT PRIMARY KEY,
    first_name TEXT NOT NULL,
    middle_name TEXT,
    last_name TEXT NOT NULL,
    date_of_birth DATE NOT NULL,
    citizenship_status TEXT NOT NULL CHECK (citizenship_status IN ('us_citizen', 'permanent_resident', 'eligible_non_permanent_resident')),
    marital_status TEXT NOT NULL CHECK (marital_status IN ('married', 'unmarried', 'separated')),
    dependents_count SMALLINT NOT NULL DEFAULT 0 CHECK (dependents_count BETWEEN 0 AND 20),
    ssn_token TEXT NOT NULL UNIQUE,
    ssn_last4 CHAR(4) NOT NULL CHECK (ssn_last4 ~ '^[0-9]{4}$'),
    email TEXT NOT NULL,
    phone TEXT NOT NULL,
    preferred_language TEXT NOT NULL DEFAULT 'en-US',
    synthetic_data BOOLEAN NOT NULL DEFAULT TRUE CHECK (synthetic_data),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE apta_core.applicant_addresses (
    address_id TEXT PRIMARY KEY,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    address_type TEXT NOT NULL CHECK (address_type IN ('current', 'mailing', 'former')),
    line1 TEXT NOT NULL,
    line2 TEXT,
    city TEXT NOT NULL,
    state_code CHAR(2) NOT NULL,
    postal_code TEXT NOT NULL,
    country_code CHAR(2) NOT NULL DEFAULT 'US',
    occupancy_start DATE,
    occupancy_end DATE,
    UNIQUE (applicant_id, address_type, line1, postal_code)
);

CREATE TABLE apta_core.applications (
    application_id TEXT PRIMARY KEY,
    loan_number TEXT NOT NULL UNIQUE,
    application_channel TEXT NOT NULL CHECK (application_channel IN ('retail', 'digital', 'branch', 'correspondent', 'broker')),
    loan_purpose TEXT NOT NULL CHECK (loan_purpose IN ('purchase', 'rate_term_refinance', 'cash_out_refinance')),
    application_status TEXT NOT NULL CHECK (application_status IN ('active', 'approved', 'declined', 'withdrawn', 'funded', 'delivered')),
    workflow_stage TEXT NOT NULL,
    stage_entered_at TIMESTAMPTZ NOT NULL,
    submitted_at TIMESTAMPTZ NOT NULL,
    received_at TIMESTAMPTZ NOT NULL,
    assigned_owner_id TEXT NOT NULL REFERENCES apta_core.staff_users(user_id),
    assigned_team TEXT NOT NULL,
    branch_code TEXT NOT NULL,
    risk_tier TEXT NOT NULL CHECK (risk_tier IN ('low', 'moderate', 'elevated', 'critical')),
    campaign_code TEXT,
    synthetic_data BOOLEAN NOT NULL DEFAULT TRUE CHECK (synthetic_data),
    source_system TEXT NOT NULL DEFAULT 'apta-los',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (received_at <= submitted_at)
);

CREATE INDEX idx_apta_applications_stage ON apta_core.applications(workflow_stage);
CREATE INDEX idx_apta_applications_owner ON apta_core.applications(assigned_owner_id);
CREATE INDEX idx_apta_applications_status ON apta_core.applications(application_status);

CREATE TABLE apta_core.application_parties (
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    party_role TEXT NOT NULL CHECK (party_role IN ('primary_borrower', 'co_borrower', 'non_borrowing_spouse')),
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    ownership_percentage NUMERIC(5,2) CHECK (ownership_percentage BETWEEN 0 AND 100),
    PRIMARY KEY (application_id, applicant_id),
    UNIQUE (application_id, party_role)
);

CREATE TABLE apta_core.consents (
    consent_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    consent_type TEXT NOT NULL CHECK (consent_type IN ('credit_pull', 'electronic_disclosures', 'income_verification', 'employment_verification', 'asset_verification')),
    consent_status TEXT NOT NULL CHECK (consent_status IN ('granted', 'declined', 'withdrawn', 'expired')),
    granted_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ,
    channel TEXT NOT NULL,
    disclosure_version TEXT NOT NULL,
    electronic_signature_ref TEXT,
    ip_address_hash TEXT,
    UNIQUE (application_id, applicant_id, consent_type)
);

CREATE TABLE apta_core.properties (
    property_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL UNIQUE REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    line1 TEXT NOT NULL,
    line2 TEXT,
    city TEXT NOT NULL,
    state_code CHAR(2) NOT NULL,
    postal_code TEXT NOT NULL,
    county_name TEXT NOT NULL,
    census_tract TEXT,
    property_type TEXT NOT NULL CHECK (property_type IN ('single_family', 'townhome', 'condominium', 'two_to_four_unit')),
    occupancy_type TEXT NOT NULL CHECK (occupancy_type IN ('primary_residence', 'second_home', 'investment')),
    units SMALLINT NOT NULL DEFAULT 1 CHECK (units BETWEEN 1 AND 4),
    bedrooms SMALLINT CHECK (bedrooms BETWEEN 0 AND 20),
    bathrooms NUMERIC(3,1) CHECK (bathrooms BETWEEN 0 AND 20),
    living_area_sqft INTEGER CHECK (living_area_sqft > 0),
    year_built SMALLINT CHECK (year_built BETWEEN 1800 AND 2100),
    monthly_hoa_cents BIGINT NOT NULL DEFAULT 0 CHECK (monthly_hoa_cents >= 0),
    contract_price_cents BIGINT NOT NULL CHECK (contract_price_cents > 0),
    borrower_estimated_value_cents BIGINT NOT NULL CHECK (borrower_estimated_value_cents > 0),
    latitude NUMERIC(9,6),
    longitude NUMERIC(9,6),
    synthetic_data BOOLEAN NOT NULL DEFAULT TRUE CHECK (synthetic_data)
);

CREATE TABLE apta_core.loan_requests (
    loan_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL UNIQUE REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    product_code TEXT NOT NULL,
    loan_amount_cents BIGINT NOT NULL CHECK (loan_amount_cents > 0),
    down_payment_cents BIGINT NOT NULL CHECK (down_payment_cents >= 0),
    term_months SMALLINT NOT NULL CHECK (term_months IN (120, 180, 240, 360)),
    amortization_type TEXT NOT NULL CHECK (amortization_type IN ('fixed', 'arm')),
    lien_position SMALLINT NOT NULL DEFAULT 1 CHECK (lien_position BETWEEN 1 AND 3),
    agency TEXT NOT NULL,
    requested_rate_bps INTEGER CHECK (requested_rate_bps BETWEEN 0 AND 2500),
    locked_rate_bps INTEGER CHECK (locked_rate_bps BETWEEN 0 AND 2500),
    apr_bps INTEGER CHECK (apr_bps BETWEEN 0 AND 3000),
    points_bps INTEGER NOT NULL DEFAULT 0 CHECK (points_bps BETWEEN -1000 AND 1000),
    rate_lock_status TEXT NOT NULL CHECK (rate_lock_status IN ('floating', 'locked', 'expired', 'funded')),
    rate_lock_expires_at TIMESTAMPTZ,
    calculated_ltv_bps INTEGER CHECK (calculated_ltv_bps BETWEEN 0 AND 20000),
    calculated_dti_bps INTEGER CHECK (calculated_dti_bps BETWEEN 0 AND 10000),
    calculated_housing_ratio_bps INTEGER CHECK (calculated_housing_ratio_bps BETWEEN 0 AND 10000),
    verified_reserves_months NUMERIC(6,2) CHECK (verified_reserves_months >= 0),
    cash_to_close_cents BIGINT CHECK (cash_to_close_cents >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE apta_core.employment_records (
    employment_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    employer_name TEXT NOT NULL,
    employer_phone TEXT,
    position_title TEXT NOT NULL,
    employment_type TEXT NOT NULL CHECK (employment_type IN ('salaried', 'hourly', 'self_employed', 'contract')),
    start_date DATE NOT NULL,
    end_date DATE,
    verification_status TEXT NOT NULL CHECK (verification_status IN ('pending', 'verified', 'exception', 'failed')),
    verification_method TEXT,
    verified_at TIMESTAMPTZ,
    UNIQUE (application_id, applicant_id, employer_name, start_date)
);

CREATE TABLE apta_core.income_sources (
    income_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    employment_id TEXT REFERENCES apta_core.employment_records(employment_id) ON DELETE RESTRICT,
    income_type TEXT NOT NULL CHECK (income_type IN ('base_salary', 'hourly', 'bonus', 'commission', 'self_employment', 'rental', 'other')),
    gross_monthly_cents BIGINT NOT NULL CHECK (gross_monthly_cents >= 0),
    qualifying_monthly_cents BIGINT NOT NULL CHECK (qualifying_monthly_cents >= 0),
    months_history SMALLINT NOT NULL CHECK (months_history >= 0),
    calculation_method TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'excluded', 'needs_review')),
    evidence_manifest_ref TEXT,
    calculated_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE apta_core.asset_accounts (
    asset_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    institution_name TEXT NOT NULL,
    account_type TEXT NOT NULL CHECK (account_type IN ('checking', 'savings', 'brokerage', 'retirement', 'gift', 'other')),
    account_token TEXT NOT NULL,
    current_balance_cents BIGINT NOT NULL CHECK (current_balance_cents >= 0),
    eligible_balance_cents BIGINT NOT NULL CHECK (eligible_balance_cents >= 0),
    verification_status TEXT NOT NULL CHECK (verification_status IN ('pending', 'verified', 'exception', 'failed')),
    as_of_date DATE NOT NULL,
    large_deposit_review BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE apta_core.liabilities (
    liability_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    creditor_name TEXT NOT NULL,
    liability_type TEXT NOT NULL CHECK (liability_type IN ('mortgage', 'installment', 'revolving', 'student_loan', 'lease', 'alimony', 'other')),
    account_token TEXT NOT NULL,
    unpaid_balance_cents BIGINT NOT NULL CHECK (unpaid_balance_cents >= 0),
    monthly_payment_cents BIGINT NOT NULL CHECK (monthly_payment_cents >= 0),
    remaining_months SMALLINT,
    source_bureau TEXT,
    excluded_from_dti BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE apta_credit.bureau_reports (
    report_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    bureau TEXT NOT NULL CHECK (bureau IN ('experian', 'equifax', 'transunion')),
    score SMALLINT NOT NULL CHECK (score BETWEEN 300 AND 850),
    score_model TEXT NOT NULL,
    pulled_at TIMESTAMPTZ NOT NULL,
    report_reference TEXT NOT NULL UNIQUE,
    total_accounts SMALLINT NOT NULL CHECK (total_accounts >= 0),
    open_accounts SMALLINT NOT NULL CHECK (open_accounts >= 0),
    revolving_utilization_bps INTEGER NOT NULL CHECK (revolving_utilization_bps BETWEEN 0 AND 10000),
    monthly_debt_cents BIGINT NOT NULL CHECK (monthly_debt_cents >= 0),
    hard_inquiries_12m SMALLINT NOT NULL CHECK (hard_inquiries_12m >= 0),
    late_payments_24m SMALLINT NOT NULL CHECK (late_payments_24m >= 0),
    bankruptcies SMALLINT NOT NULL DEFAULT 0 CHECK (bankruptcies >= 0),
    fraud_alert BOOLEAN NOT NULL DEFAULT FALSE,
    freeze_status TEXT NOT NULL CHECK (freeze_status IN ('clear', 'frozen', 'temporarily_lifted')),
    raw_report_sha256 CHAR(64) NOT NULL,
    UNIQUE (application_id, applicant_id, bureau)
);

CREATE INDEX idx_apta_bureau_reports_application ON apta_credit.bureau_reports(application_id, bureau);

CREATE TABLE apta_credit.tri_merge_credit (
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    experian_score SMALLINT NOT NULL CHECK (experian_score BETWEEN 300 AND 850),
    equifax_score SMALLINT NOT NULL CHECK (equifax_score BETWEEN 300 AND 850),
    transunion_score SMALLINT NOT NULL CHECK (transunion_score BETWEEN 300 AND 850),
    representative_score SMALLINT NOT NULL CHECK (representative_score BETWEEN 300 AND 850),
    selection_method TEXT NOT NULL DEFAULT 'middle_of_three',
    combined_monthly_debt_cents BIGINT NOT NULL CHECK (combined_monthly_debt_cents >= 0),
    credit_agent_run_id TEXT,
    generated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (application_id, applicant_id)
);

CREATE TABLE apta_credit.credit_findings (
    finding_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    finding_code TEXT NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'exception', 'decline')),
    description TEXT NOT NULL,
    policy_rule_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('open', 'cleared', 'waived', 'accepted')),
    evidence_ref TEXT,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE apta_collateral.appraisals (
    appraisal_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    property_id TEXT NOT NULL REFERENCES apta_core.properties(property_id) ON DELETE RESTRICT,
    appraisal_type TEXT NOT NULL CHECK (appraisal_type IN ('full_1004', 'condo_1073', 'desktop', 'hybrid', 'waiver')),
    order_status TEXT NOT NULL CHECK (order_status IN ('ordered', 'scheduled', 'received', 'review', 'accepted', 'reconsideration')),
    ordered_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    effective_date DATE,
    appraiser_name TEXT,
    appraisal_company TEXT,
    appraiser_license_token TEXT,
    appraised_value_cents BIGINT CHECK (appraised_value_cents > 0),
    confidence_score_bps INTEGER CHECK (confidence_score_bps BETWEEN 0 AND 10000),
    quality_risk_score INTEGER CHECK (quality_risk_score BETWEEN 1 AND 5),
    condition_rating TEXT,
    market_trend TEXT CHECK (market_trend IN ('declining', 'stable', 'increasing', 'unknown')),
    review_status TEXT NOT NULL CHECK (review_status IN ('pending', 'pass', 'exception', 'escalated')),
    report_sha256 CHAR(64),
    UNIQUE (application_id, appraisal_id)
);

CREATE TABLE apta_collateral.appraisal_comparables (
    comparable_id TEXT PRIMARY KEY,
    appraisal_id TEXT NOT NULL REFERENCES apta_collateral.appraisals(appraisal_id) ON DELETE RESTRICT,
    line1 TEXT NOT NULL,
    city TEXT NOT NULL,
    state_code CHAR(2) NOT NULL,
    postal_code TEXT NOT NULL,
    sale_date DATE NOT NULL,
    sale_price_cents BIGINT NOT NULL CHECK (sale_price_cents > 0),
    distance_miles NUMERIC(5,2) NOT NULL CHECK (distance_miles >= 0),
    living_area_sqft INTEGER NOT NULL CHECK (living_area_sqft > 0),
    price_per_sqft_cents BIGINT NOT NULL CHECK (price_per_sqft_cents > 0),
    gross_adjustment_bps INTEGER NOT NULL CHECK (gross_adjustment_bps BETWEEN 0 AND 10000),
    adjusted_value_cents BIGINT NOT NULL CHECK (adjusted_value_cents > 0),
    source TEXT NOT NULL
);

CREATE TABLE apta_collateral.property_checks (
    check_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    property_id TEXT NOT NULL REFERENCES apta_core.properties(property_id) ON DELETE RESTRICT,
    check_type TEXT NOT NULL CHECK (check_type IN ('flood', 'title', 'insurance', 'condo_project', 'fraud', 'tax')),
    provider_name TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'clear', 'exception', 'failed')),
    result_summary TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    completed_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ,
    UNIQUE (application_id, check_type, reference_id)
);

CREATE TABLE apta_documents.documents (
    document_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    document_type TEXT NOT NULL,
    document_status TEXT NOT NULL CHECK (document_status IN ('requested', 'received', 'processing', 'accepted', 'rejected', 'expired')),
    classification TEXT NOT NULL CHECK (classification IN ('restricted_pii', 'confidential', 'internal')),
    source_channel TEXT NOT NULL CHECK (source_channel IN ('borrower_portal', 'provider_api', 'email_ingest', 'branch_scan', 'system_generated')),
    requested_at TIMESTAMPTZ,
    received_at TIMESTAMPTZ,
    accepted_at TIMESTAMPTZ,
    retention_class TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_apta_documents_application ON apta_documents.documents(application_id, document_type);

CREATE TABLE apta_documents.document_versions (
    document_id TEXT NOT NULL REFERENCES apta_documents.documents(document_id) ON DELETE RESTRICT,
    version INTEGER NOT NULL CHECK (version > 0),
    file_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    page_count INTEGER NOT NULL CHECK (page_count > 0),
    storage_uri TEXT NOT NULL,
    sha256 CHAR(64) NOT NULL,
    malware_scan_status TEXT NOT NULL CHECK (malware_scan_status IN ('pending', 'clean', 'infected', 'failed')),
    ocr_status TEXT NOT NULL CHECK (ocr_status IN ('pending', 'complete', 'partial', 'failed')),
    created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (document_id, version)
);

CREATE TABLE apta_documents.extraction_jobs (
    extraction_id TEXT PRIMARY KEY,
    document_id TEXT NOT NULL,
    document_version INTEGER NOT NULL,
    agent_run_id TEXT,
    model_version TEXT NOT NULL,
    extraction_status TEXT NOT NULL CHECK (extraction_status IN ('queued', 'running', 'complete', 'needs_review', 'failed')),
    started_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    overall_confidence_bps INTEGER CHECK (overall_confidence_bps BETWEEN 0 AND 10000),
    exception_code TEXT,
    FOREIGN KEY (document_id, document_version)
        REFERENCES apta_documents.document_versions(document_id, version) ON DELETE RESTRICT
);

CREATE TABLE apta_documents.extracted_fields (
    extraction_id TEXT NOT NULL REFERENCES apta_documents.extraction_jobs(extraction_id) ON DELETE RESTRICT,
    field_name TEXT NOT NULL,
    field_value_masked TEXT NOT NULL,
    normalized_value TEXT,
    page_number INTEGER CHECK (page_number > 0),
    bounding_box JSONB,
    confidence_bps INTEGER NOT NULL CHECK (confidence_bps BETWEEN 0 AND 10000),
    validation_status TEXT NOT NULL CHECK (validation_status IN ('accepted', 'needs_review', 'rejected')),
    PRIMARY KEY (extraction_id, field_name, page_number)
);

CREATE TABLE apta_decisioning.product_catalog (
    product_code TEXT PRIMARY KEY,
    product_name TEXT NOT NULL,
    agency TEXT NOT NULL,
    term_months SMALLINT NOT NULL,
    amortization_type TEXT NOT NULL,
    min_credit_score SMALLINT NOT NULL CHECK (min_credit_score BETWEEN 300 AND 850),
    max_ltv_bps INTEGER NOT NULL CHECK (max_ltv_bps BETWEEN 0 AND 20000),
    max_dti_bps INTEGER NOT NULL CHECK (max_dti_bps BETWEEN 0 AND 10000),
    min_loan_cents BIGINT NOT NULL,
    max_loan_cents BIGINT NOT NULL,
    occupancy_rules JSONB NOT NULL,
    effective_from DATE NOT NULL,
    effective_to DATE,
    policy_version TEXT NOT NULL,
    active BOOLEAN NOT NULL DEFAULT TRUE,
    CHECK (min_loan_cents <= max_loan_cents)
);

CREATE TABLE apta_decisioning.pricing_quotes (
    quote_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    product_code TEXT NOT NULL REFERENCES apta_decisioning.product_catalog(product_code) ON DELETE RESTRICT,
    quote_status TEXT NOT NULL CHECK (quote_status IN ('eligible', 'ineligible', 'locked', 'expired', 'funded')),
    note_rate_bps INTEGER CHECK (note_rate_bps BETWEEN 0 AND 2500),
    apr_bps INTEGER CHECK (apr_bps BETWEEN 0 AND 3000),
    points_bps INTEGER NOT NULL DEFAULT 0,
    lender_credit_cents BIGINT NOT NULL DEFAULT 0,
    base_price_bps INTEGER,
    adjustments JSONB NOT NULL,
    risk_price_adjustment_bps INTEGER NOT NULL DEFAULT 0,
    generated_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ,
    pricing_engine_version TEXT NOT NULL,
    rate_sheet_id TEXT NOT NULL
);

CREATE TABLE apta_decisioning.aus_submissions (
    aus_submission_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    aus_system TEXT NOT NULL CHECK (aus_system IN ('du', 'lpa', 'manual')),
    casefile_id TEXT NOT NULL,
    submission_number SMALLINT NOT NULL CHECK (submission_number > 0),
    recommendation TEXT NOT NULL,
    submitted_at TIMESTAMPTZ NOT NULL,
    data_snapshot_sha256 CHAR(64) NOT NULL,
    findings JSONB NOT NULL,
    stale BOOLEAN NOT NULL DEFAULT FALSE,
    UNIQUE (application_id, aus_system, submission_number)
);

CREATE TABLE apta_decisioning.underwriting_decisions (
    decision_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    decision_version INTEGER NOT NULL CHECK (decision_version > 0),
    disposition TEXT NOT NULL CHECK (disposition IN ('approve', 'approve_with_conditions', 'counteroffer', 'suspend', 'decline')),
    authority_type TEXT NOT NULL CHECK (authority_type IN ('agent_recommendation', 'human_underwriter', 'dual_control')),
    recommended_by_agent_run_id TEXT,
    decided_by_user_id TEXT REFERENCES apta_core.staff_users(user_id),
    decision_summary TEXT NOT NULL,
    policy_version TEXT NOT NULL,
    evidence_manifest_sha256 CHAR(64) NOT NULL,
    decision_status TEXT NOT NULL CHECK (decision_status IN ('proposed', 'pending_review', 'final', 'superseded')),
    decided_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (application_id, decision_version)
);

CREATE TABLE apta_decisioning.decision_factors (
    decision_id TEXT NOT NULL REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    factor_sequence SMALLINT NOT NULL CHECK (factor_sequence > 0),
    factor_code TEXT NOT NULL,
    factor_category TEXT NOT NULL CHECK (factor_category IN ('credit', 'capacity', 'capital', 'collateral', 'compliance', 'pricing', 'documentation')),
    factor_description TEXT NOT NULL,
    policy_rule_id TEXT NOT NULL,
    observed_value TEXT,
    threshold_value TEXT,
    evidence_refs JSONB NOT NULL,
    adverse_action_reason BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (decision_id, factor_sequence)
);

CREATE TABLE apta_decisioning.conditions (
    condition_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    decision_id TEXT REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    condition_code TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    timing TEXT NOT NULL CHECK (timing IN ('prior_to_approval', 'prior_to_documents', 'prior_to_funding', 'post_close')),
    condition_status TEXT NOT NULL CHECK (condition_status IN ('requested', 'received', 'in_review', 'cleared', 'waived', 'rejected')),
    owner_role TEXT NOT NULL,
    due_at TIMESTAMPTZ,
    cleared_at TIMESTAMPTZ,
    waiver_authority TEXT NOT NULL,
    source_rule_id TEXT NOT NULL,
    evidence_refs JSONB NOT NULL,
    resubmission_required BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE INDEX idx_apta_conditions_open ON apta_decisioning.conditions(application_id, condition_status);

CREATE TABLE apta_agent.agent_definitions (
    agent_code TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    responsibility TEXT NOT NULL,
    implementation_kind TEXT NOT NULL CHECK (implementation_kind IN ('deterministic_rust', 'llm', 'rules_engine', 'external_adapter')),
    model_provider TEXT,
    model_name TEXT,
    model_version TEXT,
    prompt_version TEXT,
    tool_policy_version TEXT NOT NULL,
    data_access_scope JSONB NOT NULL,
    final_decision_authority BOOLEAN NOT NULL DEFAULT FALSE,
    active BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE apta_agent.workflow_instances (
    workflow_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL UNIQUE REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    workflow_definition TEXT NOT NULL,
    workflow_version TEXT NOT NULL,
    workflow_status TEXT NOT NULL CHECK (workflow_status IN ('queued', 'running', 'paused', 'completed', 'failed', 'cancelled')),
    current_step TEXT NOT NULL,
    correlation_id TEXT NOT NULL UNIQUE,
    started_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    last_heartbeat_at TIMESTAMPTZ NOT NULL,
    execution_mode TEXT NOT NULL CHECK (execution_mode IN ('conventional', 'weilliptic')),
    retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0)
);

CREATE TABLE apta_agent.workflow_steps (
    step_id TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL REFERENCES apta_agent.workflow_instances(workflow_id) ON DELETE RESTRICT,
    step_sequence SMALLINT NOT NULL CHECK (step_sequence > 0),
    step_code TEXT NOT NULL,
    assigned_agent_code TEXT REFERENCES apta_agent.agent_definitions(agent_code),
    step_status TEXT NOT NULL CHECK (step_status IN ('queued', 'running', 'completed', 'needs_review', 'blocked', 'failed', 'skipped')),
    attempt_count SMALLINT NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    started_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    input_commitment_sha256 CHAR(64),
    output_commitment_sha256 CHAR(64),
    failure_code TEXT,
    UNIQUE (workflow_id, step_sequence)
);

CREATE TABLE apta_agent.agent_runs (
    agent_run_id TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL REFERENCES apta_agent.workflow_instances(workflow_id) ON DELETE RESTRICT,
    step_id TEXT NOT NULL REFERENCES apta_agent.workflow_steps(step_id) ON DELETE RESTRICT,
    agent_code TEXT NOT NULL REFERENCES apta_agent.agent_definitions(agent_code) ON DELETE RESTRICT,
    run_status TEXT NOT NULL CHECK (run_status IN ('queued', 'running', 'completed', 'needs_review', 'failed', 'cancelled')),
    started_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    duration_ms BIGINT CHECK (duration_ms >= 0),
    input_evidence_manifest_sha256 CHAR(64) NOT NULL,
    output_sha256 CHAR(64),
    policy_snapshot_id TEXT NOT NULL,
    model_snapshot_id TEXT,
    prompt_snapshot_id TEXT,
    safe_summary TEXT NOT NULL,
    error_code TEXT,
    retry_of_run_id TEXT REFERENCES apta_agent.agent_runs(agent_run_id)
);

CREATE INDEX idx_apta_agent_runs_workflow ON apta_agent.agent_runs(workflow_id, started_at);

CREATE TABLE apta_agent.agent_handoffs (
    handoff_id TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL REFERENCES apta_agent.workflow_instances(workflow_id) ON DELETE RESTRICT,
    sequence_number INTEGER NOT NULL CHECK (sequence_number > 0),
    from_agent_code TEXT NOT NULL REFERENCES apta_agent.agent_definitions(agent_code) ON DELETE RESTRICT,
    to_agent_code TEXT NOT NULL REFERENCES apta_agent.agent_definitions(agent_code) ON DELETE RESTRICT,
    purpose TEXT NOT NULL,
    transport TEXT NOT NULL,
    payload_mode TEXT NOT NULL CHECK (payload_mode IN ('conventional_readable', 'tokenized', 'encrypted_envelope')),
    payload_safe_view JSONB NOT NULL,
    payload_sha256 CHAR(64) NOT NULL,
    contains_restricted_fields BOOLEAN NOT NULL DEFAULT FALSE,
    tcrypt_envelope_id TEXT,
    sent_at TIMESTAMPTZ NOT NULL,
    acknowledged_at TIMESTAMPTZ,
    UNIQUE (workflow_id, sequence_number)
);

CREATE TABLE apta_agent.tool_calls (
    tool_call_id TEXT PRIMARY KEY,
    agent_run_id TEXT NOT NULL REFERENCES apta_agent.agent_runs(agent_run_id) ON DELETE RESTRICT,
    tool_name TEXT NOT NULL,
    tool_version TEXT NOT NULL,
    operation_name TEXT NOT NULL,
    request_sha256 CHAR(64) NOT NULL,
    response_sha256 CHAR(64),
    response_status TEXT NOT NULL CHECK (response_status IN ('success', 'business_exception', 'technical_error', 'timeout')),
    started_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    duration_ms BIGINT CHECK (duration_ms >= 0),
    retry_count SMALLINT NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
    idempotency_key TEXT NOT NULL UNIQUE,
    safe_result_summary TEXT NOT NULL
);

CREATE TABLE apta_agent.human_tasks (
    task_id TEXT PRIMARY KEY,
    workflow_id TEXT NOT NULL REFERENCES apta_agent.workflow_instances(workflow_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    task_type TEXT NOT NULL CHECK (task_type IN ('underwriting_authority', 'compliance_review', 'document_exception', 'pricing_exception', 'quality_control')),
    required_role TEXT NOT NULL,
    assigned_user_id TEXT REFERENCES apta_core.staff_users(user_id),
    task_status TEXT NOT NULL CHECK (task_status IN ('open', 'claimed', 'approved', 'returned', 'escalated', 'cancelled')),
    reason TEXT NOT NULL,
    due_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    claimed_at TIMESTAMPTZ,
    decided_at TIMESTAMPTZ,
    decision_code TEXT,
    rationale_commitment_sha256 CHAR(64),
    expected_decision_version INTEGER NOT NULL CHECK (expected_decision_version > 0)
);

CREATE TABLE apta_compliance.compliance_checks (
    compliance_check_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    check_type TEXT NOT NULL CHECK (check_type IN ('ofac', 'fraud', 'identity', 'trid', 'ecoa', 'fcra', 'hmda', 'fair_lending', 'state_high_cost', 'flood', 'privacy')),
    check_status TEXT NOT NULL CHECK (check_status IN ('pending', 'pass', 'warning', 'fail', 'waived')),
    regulation_reference TEXT NOT NULL,
    policy_rule_id TEXT NOT NULL,
    result_summary TEXT NOT NULL,
    blocking BOOLEAN NOT NULL DEFAULT FALSE,
    performed_by TEXT NOT NULL,
    performed_at TIMESTAMPTZ NOT NULL,
    evidence_refs JSONB NOT NULL,
    expires_at TIMESTAMPTZ
);

CREATE INDEX idx_apta_compliance_application ON apta_compliance.compliance_checks(application_id, check_type);

CREATE TABLE apta_compliance.fair_lending_reviews (
    review_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    trigger_type TEXT NOT NULL CHECK (trigger_type IN ('pricing_outlier', 'decline_complaint', 'manual_referral', 'portfolio_monitoring')),
    protected_class_data_used_in_decision BOOLEAN NOT NULL,
    comparator_population_ref TEXT NOT NULL,
    pricing_delta_bps INTEGER,
    matched_policy_result TEXT NOT NULL,
    review_status TEXT NOT NULL CHECK (review_status IN ('open', 'cleared', 'remediation', 'escalated')),
    reviewed_by_user_id TEXT REFERENCES apta_core.staff_users(user_id),
    agent_decision_reproducible BOOLEAN NOT NULL,
    evidence_chain_status TEXT NOT NULL CHECK (evidence_chain_status IN ('conventional_logs', 'receipt_verified', 'incomplete')),
    conclusion TEXT NOT NULL,
    opened_at TIMESTAMPTZ NOT NULL,
    closed_at TIMESTAMPTZ
);

CREATE TABLE apta_compliance.adverse_action_notices (
    notice_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    decision_id TEXT NOT NULL REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    notice_status TEXT NOT NULL CHECK (notice_status IN ('draft', 'approved', 'delivered', 'returned')),
    principal_reasons JSONB NOT NULL,
    credit_score_disclosure JSONB NOT NULL,
    cra_contact_snapshot JSONB NOT NULL,
    generated_at TIMESTAMPTZ NOT NULL,
    approved_at TIMESTAMPTZ,
    delivered_at TIMESTAMPTZ,
    delivery_channel TEXT,
    delivery_receipt_ref TEXT
);

CREATE TABLE apta_compliance.hmda_records (
    application_id TEXT PRIMARY KEY REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    action_taken_code SMALLINT NOT NULL CHECK (action_taken_code BETWEEN 1 AND 8),
    action_taken_date DATE NOT NULL,
    loan_purpose_code SMALLINT NOT NULL,
    occupancy_code SMALLINT NOT NULL,
    property_type_code SMALLINT NOT NULL,
    loan_amount_cents BIGINT NOT NULL,
    census_tract TEXT NOT NULL,
    ethnicity_reported TEXT NOT NULL,
    race_reported TEXT NOT NULL,
    sex_reported TEXT NOT NULL,
    age SMALLINT NOT NULL CHECK (age BETWEEN 18 AND 120),
    income_thousands INTEGER,
    denial_reasons JSONB NOT NULL,
    reporting_year SMALLINT NOT NULL,
    validation_status TEXT NOT NULL CHECK (validation_status IN ('valid', 'warning', 'error'))
);

CREATE TABLE apta_evidence.evidence_manifests (
    manifest_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    manifest_version INTEGER NOT NULL CHECK (manifest_version > 0),
    manifest_sha256 CHAR(64) NOT NULL UNIQUE,
    item_count INTEGER NOT NULL CHECK (item_count >= 0),
    created_by TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    frozen BOOLEAN NOT NULL DEFAULT FALSE,
    UNIQUE (application_id, manifest_version)
);

CREATE TABLE apta_evidence.evidence_items (
    evidence_id TEXT PRIMARY KEY,
    manifest_id TEXT NOT NULL REFERENCES apta_evidence.evidence_manifests(manifest_id) ON DELETE RESTRICT,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    evidence_type TEXT NOT NULL,
    source_system TEXT NOT NULL,
    source_reference TEXT NOT NULL,
    observed_value_masked TEXT NOT NULL,
    normalized_value TEXT,
    confidence_bps INTEGER NOT NULL CHECK (confidence_bps BETWEEN 0 AND 10000),
    content_sha256 CHAR(64) NOT NULL,
    collected_at TIMESTAMPTZ NOT NULL,
    valid_as_of DATE,
    expires_at TIMESTAMPTZ,
    status TEXT NOT NULL CHECK (status IN ('accepted', 'needs_review', 'rejected', 'expired'))
);

CREATE INDEX idx_apta_evidence_application ON apta_evidence.evidence_items(application_id, evidence_type);

CREATE TABLE apta_evidence.lineage_edges (
    edge_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    from_evidence_id TEXT NOT NULL REFERENCES apta_evidence.evidence_items(evidence_id) ON DELETE RESTRICT,
    to_object_type TEXT NOT NULL CHECK (to_object_type IN ('calculation', 'agent_run', 'decision_factor', 'condition', 'notice')),
    to_object_id TEXT NOT NULL,
    relationship TEXT NOT NULL CHECK (relationship IN ('supports', 'derived_from', 'contradicts', 'supersedes', 'satisfies')),
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (from_evidence_id, to_object_type, to_object_id, relationship)
);

CREATE TABLE apta_evidence.execution_records (
    execution_record_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    workflow_id TEXT NOT NULL REFERENCES apta_agent.workflow_instances(workflow_id) ON DELETE RESTRICT,
    sequence_number BIGINT NOT NULL CHECK (sequence_number > 0),
    event_type TEXT NOT NULL,
    actor_ref TEXT NOT NULL,
    safe_payload JSONB NOT NULL,
    payload_sha256 CHAR(64) NOT NULL,
    previous_record_sha256 CHAR(64),
    record_type TEXT NOT NULL CHECK (record_type IN ('application_log', 'signed_receipt')),
    custody_model TEXT NOT NULL CHECK (custody_model IN ('institution_controlled', 'weilliptic_finalized')),
    external_receipt_id TEXT,
    signature_algorithm TEXT,
    block_height BIGINT,
    batch_id TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (workflow_id, sequence_number)
);

CREATE TABLE apta_evidence.protected_handoffs (
    envelope_id TEXT PRIMARY KEY,
    handoff_id TEXT NOT NULL UNIQUE REFERENCES apta_agent.agent_handoffs(handoff_id) ON DELETE RESTRICT,
    protection_provider TEXT NOT NULL CHECK (protection_provider IN ('none', 'tcrypt')),
    protected_fields JSONB NOT NULL,
    plaintext_commitment_sha256 CHAR(64) NOT NULL,
    protected_payload_commitment_sha256 CHAR(64),
    recipient_ref TEXT NOT NULL,
    roundtrip_verified BOOLEAN,
    platform_contract_id TEXT,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE VIEW apta_credit.v_tri_merge_scores AS
SELECT
    t.application_id,
    a.loan_number,
    concat(p.first_name, ' ', p.last_name) AS applicant_name,
    t.experian_score,
    t.equifax_score,
    t.transunion_score,
    t.representative_score,
    t.selection_method,
    t.combined_monthly_debt_cents,
    t.generated_at
FROM apta_credit.tri_merge_credit t
JOIN apta_core.applications a ON a.application_id = t.application_id
JOIN apta_core.applicants p ON p.applicant_id = t.applicant_id;

CREATE VIEW apta_demo.application_360 AS
SELECT
    a.application_id,
    a.loan_number,
    concat(p.first_name, ' ', p.last_name) AS borrower_name,
    p.ssn_last4,
    a.application_status,
    a.workflow_stage,
    a.risk_tier,
    a.assigned_team,
    su.display_name AS assigned_owner,
    pr.line1 AS property_address,
    pr.city,
    pr.state_code,
    pr.postal_code,
    pr.property_type,
    lr.loan_amount_cents,
    pr.contract_price_cents,
    ap.appraised_value_cents,
    lr.calculated_ltv_bps,
    lr.calculated_dti_bps,
    tc.experian_score,
    tc.equifax_score,
    tc.transunion_score,
    tc.representative_score,
    pq.note_rate_bps,
    pq.apr_bps,
    ud.disposition,
    ud.decision_status,
    wi.workflow_status,
    wi.execution_mode,
    (SELECT count(*) FROM apta_decisioning.conditions c WHERE c.application_id = a.application_id AND c.condition_status NOT IN ('cleared', 'waived')) AS open_conditions,
    (SELECT count(*) FROM apta_agent.human_tasks ht WHERE ht.application_id = a.application_id AND ht.task_status IN ('open', 'claimed', 'escalated')) AS open_human_tasks
FROM apta_core.applications a
JOIN apta_core.application_parties party ON party.application_id = a.application_id AND party.is_primary
JOIN apta_core.applicants p ON p.applicant_id = party.applicant_id
JOIN apta_core.staff_users su ON su.user_id = a.assigned_owner_id
JOIN apta_core.properties pr ON pr.application_id = a.application_id
JOIN apta_core.loan_requests lr ON lr.application_id = a.application_id
LEFT JOIN apta_credit.tri_merge_credit tc ON tc.application_id = a.application_id AND tc.applicant_id = p.applicant_id
LEFT JOIN LATERAL (
    SELECT appraisal.appraised_value_cents
    FROM apta_collateral.appraisals appraisal
    WHERE appraisal.application_id = a.application_id
    ORDER BY appraisal.completed_at DESC NULLS LAST
    LIMIT 1
) ap ON TRUE
LEFT JOIN LATERAL (
    SELECT quote.note_rate_bps, quote.apr_bps
    FROM apta_decisioning.pricing_quotes quote
    WHERE quote.application_id = a.application_id
    ORDER BY quote.generated_at DESC
    LIMIT 1
) pq ON TRUE
LEFT JOIN LATERAL (
    SELECT decision.disposition, decision.decision_status
    FROM apta_decisioning.underwriting_decisions decision
    WHERE decision.application_id = a.application_id
    ORDER BY decision.decision_version DESC
    LIMIT 1
) ud ON TRUE
LEFT JOIN apta_agent.workflow_instances wi ON wi.application_id = a.application_id;

CREATE VIEW apta_demo.agent_workflow AS
SELECT
    wi.application_id,
    a.loan_number,
    wi.workflow_id,
    wi.execution_mode,
    ws.step_sequence,
    ws.step_code,
    ad.display_name AS agent_name,
    ws.step_status,
    ar.agent_run_id,
    ar.duration_ms,
    ar.safe_summary,
    ar.policy_snapshot_id,
    ar.model_snapshot_id,
    ar.started_at,
    ar.completed_at
FROM apta_agent.workflow_instances wi
JOIN apta_core.applications a ON a.application_id = wi.application_id
JOIN apta_agent.workflow_steps ws ON ws.workflow_id = wi.workflow_id
LEFT JOIN apta_agent.agent_definitions ad ON ad.agent_code = ws.assigned_agent_code
LEFT JOIN apta_agent.agent_runs ar ON ar.step_id = ws.step_id
ORDER BY wi.application_id, ws.step_sequence;

CREATE VIEW apta_demo.decision_audit AS
SELECT
    a.application_id,
    a.loan_number,
    concat(p.first_name, ' ', p.last_name) AS borrower_name,
    d.decision_version,
    d.disposition,
    d.authority_type,
    d.decision_status,
    d.policy_version,
    d.evidence_manifest_sha256,
    d.decision_summary,
    d.decided_at,
    coalesce(jsonb_agg(jsonb_build_object(
        'sequence', f.factor_sequence,
        'category', f.factor_category,
        'code', f.factor_code,
        'description', f.factor_description,
        'rule', f.policy_rule_id,
        'observed', f.observed_value,
        'threshold', f.threshold_value,
        'adverse_action_reason', f.adverse_action_reason
    ) ORDER BY f.factor_sequence) FILTER (WHERE f.decision_id IS NOT NULL), '[]'::jsonb) AS factors
FROM apta_decisioning.underwriting_decisions d
JOIN apta_core.applications a ON a.application_id = d.application_id
JOIN apta_core.application_parties party ON party.application_id = a.application_id AND party.is_primary
JOIN apta_core.applicants p ON p.applicant_id = party.applicant_id
LEFT JOIN apta_decisioning.decision_factors f ON f.decision_id = d.decision_id
GROUP BY a.application_id, a.loan_number, p.first_name, p.last_name,
         d.decision_version, d.disposition, d.authority_type, d.decision_status,
         d.policy_version, d.evidence_manifest_sha256, d.decision_summary, d.decided_at;

CREATE VIEW apta_demo.fair_lending_cases AS
SELECT
    fl.review_id,
    fl.application_id,
    a.loan_number,
    concat(p.first_name, ' ', p.last_name) AS borrower_name,
    fl.trigger_type,
    fl.protected_class_data_used_in_decision,
    fl.pricing_delta_bps,
    fl.matched_policy_result,
    fl.agent_decision_reproducible,
    fl.evidence_chain_status,
    fl.review_status,
    fl.conclusion,
    fl.opened_at,
    fl.closed_at
FROM apta_compliance.fair_lending_reviews fl
JOIN apta_core.applications a ON a.application_id = fl.application_id
JOIN apta_core.application_parties party ON party.application_id = a.application_id AND party.is_primary
JOIN apta_core.applicants p ON p.applicant_id = party.applicant_id;
