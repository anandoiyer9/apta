-- Apta application-submission vertical slice.
-- This migration adds a versioned source-of-truth submission model, transactional
-- event/outbox records, borrower authority data, and one complete synthetic draft.

ALTER TABLE apta_core.applications
    ALTER COLUMN submitted_at DROP NOT NULL,
    ADD COLUMN aggregate_version BIGINT NOT NULL DEFAULT 1 CHECK (aggregate_version > 0),
    ADD COLUMN latest_submission_version INTEGER NOT NULL DEFAULT 0 CHECK (latest_submission_version >= 0);

CREATE TABLE apta_core.application_section_status (
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    section_code TEXT NOT NULL CHECK (section_code IN (
        'borrower', 'property', 'loan_terms', 'employment_income', 'assets',
        'liabilities', 'declarations', 'documents', 'consents'
    )),
    completion_status TEXT NOT NULL CHECK (completion_status IN ('complete', 'incomplete', 'not_applicable')),
    completed_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (application_id, section_code),
    CHECK ((completion_status = 'complete') = (completed_at IS NOT NULL))
);

CREATE TABLE apta_core.permissible_purpose_records (
    permissible_purpose_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    applicant_id TEXT NOT NULL REFERENCES apta_core.applicants(applicant_id) ON DELETE RESTRICT,
    purpose_code TEXT NOT NULL CHECK (purpose_code = 'mortgage_credit_application'),
    purpose_status TEXT NOT NULL CHECK (purpose_status IN ('active', 'revoked', 'expired')),
    policy_version TEXT NOT NULL,
    granted_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (application_id, applicant_id, purpose_code),
    CHECK (expires_at IS NULL OR expires_at > granted_at)
);

CREATE TABLE apta_core.application_versions (
    application_version_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    submission_version INTEGER NOT NULL CHECK (submission_version > 0),
    aggregate_version BIGINT NOT NULL CHECK (aggregate_version > 1),
    version_kind TEXT NOT NULL CHECK (version_kind IN ('submitted_snapshot', 'amendment_snapshot')),
    supersedes_version_id TEXT REFERENCES apta_core.application_versions(application_version_id) ON DELETE RESTRICT,
    snapshot_schema TEXT NOT NULL,
    snapshot_sha256 TEXT NOT NULL CHECK (snapshot_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    evidence_manifest_id TEXT NOT NULL REFERENCES apta_evidence.evidence_manifests(manifest_id) ON DELETE RESTRICT,
    evidence_commitment_sha256 TEXT NOT NULL CHECK (evidence_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    snapshot JSONB NOT NULL,
    created_by_principal_type TEXT NOT NULL CHECK (created_by_principal_type IN ('human', 'service', 'agent')),
    created_by_principal_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (application_id, submission_version),
    UNIQUE (application_id, aggregate_version),
    CHECK (
        (version_kind = 'submitted_snapshot' AND submission_version = 1 AND supersedes_version_id IS NULL)
        OR
        (version_kind = 'amendment_snapshot' AND submission_version > 1 AND supersedes_version_id IS NOT NULL)
    )
);

CREATE TABLE apta_core.application_amendments (
    amendment_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    base_version_id TEXT NOT NULL REFERENCES apta_core.application_versions(application_version_id) ON DELETE RESTRICT,
    resulting_version_id TEXT NOT NULL UNIQUE REFERENCES apta_core.application_versions(application_version_id) ON DELETE RESTRICT,
    amendment_reason_code TEXT NOT NULL,
    changed_sections JSONB NOT NULL,
    evidence_manifest_id TEXT NOT NULL REFERENCES apta_evidence.evidence_manifests(manifest_id) ON DELETE RESTRICT,
    created_by_principal_type TEXT NOT NULL CHECK (created_by_principal_type IN ('human', 'service', 'agent')),
    created_by_principal_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE apta_core.command_idempotency (
    idempotency_key TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    principal_id TEXT NOT NULL,
    command_commitment_sha256 TEXT NOT NULL CHECK (command_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    application_version_id TEXT REFERENCES apta_core.application_versions(application_version_id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL,
    completed_at TIMESTAMPTZ,
    CHECK ((application_version_id IS NULL) = (completed_at IS NULL))
);

CREATE TABLE apta_core.domain_events (
    event_id TEXT PRIMARY KEY,
    event_type TEXT NOT NULL,
    aggregate_type TEXT NOT NULL,
    aggregate_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    aggregate_version BIGINT NOT NULL CHECK (aggregate_version > 0),
    correlation_id TEXT NOT NULL,
    causation_id TEXT NOT NULL,
    workflow_instance_id TEXT NOT NULL,
    principal_type TEXT NOT NULL CHECK (principal_type IN ('human', 'service', 'agent')),
    principal_id TEXT NOT NULL,
    authority_snapshot_id TEXT NOT NULL,
    data_classification TEXT NOT NULL CHECK (data_classification IN ('internal', 'confidential', 'restricted')),
    event_envelope JSONB NOT NULL,
    event_commitment_sha256 TEXT NOT NULL CHECK (event_commitment_sha256 ~ '^sha256:[0-9a-f]{64}$'),
    receipt_status_at_commit TEXT NOT NULL CHECK (receipt_status_at_commit IN (
        'not_required', 'pending', 'issued', 'verification_failed', 'issuance_failed', 'reconciled'
    )),
    occurred_at TIMESTAMPTZ NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL,
    UNIQUE (aggregate_id, aggregate_version, event_type)
);

CREATE TABLE apta_core.outbox_events (
    outbox_id TEXT PRIMARY KEY,
    event_id TEXT NOT NULL UNIQUE REFERENCES apta_core.domain_events(event_id) ON DELETE RESTRICT,
    aggregate_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    event_type TEXT NOT NULL,
    event_envelope JSONB NOT NULL,
    receipt_request_id TEXT REFERENCES apta_evidence.receipt_records(receipt_request_id) ON DELETE RESTRICT,
    outbox_status TEXT NOT NULL CHECK (outbox_status IN ('pending', 'published', 'failed')),
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    available_at TIMESTAMPTZ NOT NULL,
    claimed_at TIMESTAMPTZ,
    published_at TIMESTAMPTZ,
    last_error_code TEXT,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX idx_apta_outbox_claim
    ON apta_core.outbox_events (outbox_status, available_at, created_at)
    WHERE outbox_status IN ('pending', 'failed');

ALTER TABLE apta_evidence.receipt_records
    ADD COLUMN application_version_id TEXT REFERENCES apta_core.application_versions(application_version_id) ON DELETE RESTRICT;

CREATE OR REPLACE FUNCTION apta_core.reject_immutable_history_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'immutable Apta history cannot be updated or deleted: %.%', TG_TABLE_SCHEMA, TG_TABLE_NAME
        USING ERRCODE = '55000';
END;
$$;

CREATE TRIGGER trg_application_versions_immutable
    BEFORE UPDATE OR DELETE ON apta_core.application_versions
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

CREATE TRIGGER trg_application_amendments_immutable
    BEFORE UPDATE OR DELETE ON apta_core.application_amendments
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

CREATE TRIGGER trg_domain_events_immutable
    BEFORE UPDATE OR DELETE ON apta_core.domain_events
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

-- One complete, deterministic, synthetic borrower draft for the live submission slice.
INSERT INTO apta_core.applicants
    (applicant_id, first_name, last_name, date_of_birth, citizenship_status,
     marital_status, dependents_count, ssn_token, ssn_last4, email, phone)
VALUES
    ('borrower_app_submit_001', 'Maya', 'Thompson', '1988-04-21', 'us_citizen',
     'married', 1, 'tok_ssn_apta_submit_001', '4107',
     'maya.thompson@borrower.example', '+1-510-555-0174');

INSERT INTO apta_core.applicant_addresses
    (address_id, applicant_id, address_type, line1, city, state_code, postal_code, occupancy_start)
VALUES
    ('addr_submit_001', 'borrower_app_submit_001', 'current',
     '1812 Lakeshore Terrace', 'Oakland', 'CA', '94612', '2021-10-01');

INSERT INTO apta_core.applications
    (application_id, loan_number, application_channel, loan_purpose, application_status,
     workflow_stage, stage_entered_at, submitted_at, received_at, assigned_owner_id,
     assigned_team, branch_code, risk_tier, campaign_code, aggregate_version,
     latest_submission_version)
VALUES
    ('app_submit_001', 'APT-10502', 'digital', 'purchase', 'active',
     'application_in_progress', '2026-08-06 14:22-07', NULL, '2026-08-06 14:22-07',
     'maya_chen', 'West Digital Mortgage · Intake 2', 'SFO-014', 'moderate',
     'WEST-DIGITAL-26Q3', 1, 0);

INSERT INTO apta_core.application_parties
    (application_id, applicant_id, party_role, is_primary, ownership_percentage)
VALUES
    ('app_submit_001', 'borrower_app_submit_001', 'primary_borrower', TRUE, 100.00);

INSERT INTO apta_core.consents
    (consent_id, application_id, applicant_id, consent_type, consent_status,
     granted_at, expires_at, channel, disclosure_version, electronic_signature_ref,
     ip_address_hash)
SELECT
    'consent_submit_001_' || c.ordinal,
    'app_submit_001',
    'borrower_app_submit_001',
    c.consent_type,
    'granted',
    '2026-08-06 14:18-07'::timestamptz,
    CASE WHEN c.consent_type = 'credit_pull' THEN '2026-11-04 14:18-08'::timestamptz END,
    'digital',
    'consent-2026.2',
    'esign_app_submit_001_' || c.ordinal,
    encode(digest('app_submit_001:synthetic-ip', 'sha256'), 'hex')
FROM (VALUES
    (1, 'credit_pull'),
    (2, 'electronic_disclosures'),
    (3, 'income_verification'),
    (4, 'employment_verification'),
    (5, 'asset_verification')
) AS c(ordinal, consent_type);

INSERT INTO apta_core.permissible_purpose_records
    (permissible_purpose_id, application_id, applicant_id, purpose_code,
     purpose_status, policy_version, granted_at, expires_at)
VALUES
    ('purpose_submit_001', 'app_submit_001', 'borrower_app_submit_001',
     'mortgage_credit_application', 'active', 'fcra-purpose-2026.1',
     '2026-08-06 14:18-07', '2026-11-04 14:18-08');

INSERT INTO apta_core.properties
    (property_id, application_id, line1, city, state_code, postal_code, county_name,
     property_type, occupancy_type, units, bedrooms, bathrooms, living_area_sqft,
     year_built, monthly_hoa_cents, contract_price_cents,
     borrower_estimated_value_cents, latitude, longitude)
VALUES
    ('property_submit_001', 'app_submit_001', '4700 Redwood Crest Way', 'Oakland',
     'CA', '94611', 'Alameda County', 'single_family', 'primary_residence', 1,
     4, 3.0, 2184, 1938, 0, 140000000, 140000000, 37.832180, -122.215410);

INSERT INTO apta_core.loan_requests
    (loan_id, application_id, product_code, loan_amount_cents, down_payment_cents,
     term_months, amortization_type, lien_position, agency, requested_rate_bps,
     points_bps, rate_lock_status)
VALUES
    ('loan_submit_001', 'app_submit_001', 'CONF-HB-30FX', 105000000, 35000000,
     360, 'fixed', 1, 'Fannie Mae', 650, 0, 'floating');

INSERT INTO apta_core.employment_records
    (employment_id, application_id, applicant_id, employer_name, employer_phone,
     position_title, employment_type, start_date, verification_status)
VALUES
    ('employment_submit_001', 'app_submit_001', 'borrower_app_submit_001',
     'Golden Gate Infrastructure Partners', '+1-415-555-0127',
     'Director of Program Finance', 'salaried', '2020-03-16', 'pending');

INSERT INTO apta_core.income_sources
    (income_id, application_id, applicant_id, employment_id, income_type,
     gross_monthly_cents, qualifying_monthly_cents, months_history,
     calculation_method, status, calculated_at)
VALUES
    ('income_submit_001_base', 'app_submit_001', 'borrower_app_submit_001',
     'employment_submit_001', 'base_salary', 2400000, 2400000, 77,
     'borrower stated annual base / 12; verification pending', 'pending',
     '2026-08-06 14:20-07');

INSERT INTO apta_core.asset_accounts
    (asset_id, application_id, applicant_id, institution_name, account_type,
     account_token, current_balance_cents, eligible_balance_cents,
     verification_status, as_of_date, large_deposit_review)
VALUES
    ('asset_submit_001_checking', 'app_submit_001', 'borrower_app_submit_001',
     'Bay Community Bank', 'checking', 'tok_asset_submit_001_ck', 18240000,
     18240000, 'pending', '2026-07-31', FALSE),
    ('asset_submit_001_brokerage', 'app_submit_001', 'borrower_app_submit_001',
     'Pacific Brokerage Services', 'brokerage', 'tok_asset_submit_001_br',
     42870000, 39500000, 'pending', '2026-07-31', FALSE);

INSERT INTO apta_core.liabilities
    (liability_id, application_id, applicant_id, creditor_name, liability_type,
     account_token, unpaid_balance_cents, monthly_payment_cents, remaining_months,
     source_bureau)
VALUES
    ('liability_submit_001_auto', 'app_submit_001', 'borrower_app_submit_001',
     'West Coast Auto Finance', 'installment', 'tok_trade_submit_001_auto',
     2680000, 84000, 32, 'borrower_declaration'),
    ('liability_submit_001_revolving', 'app_submit_001', 'borrower_app_submit_001',
     'National Card Services', 'revolving', 'tok_trade_submit_001_card',
     1460000, 52000, NULL, 'borrower_declaration');

INSERT INTO apta_core.application_section_status
    (application_id, section_code, completion_status, completed_at, updated_at)
SELECT 'app_submit_001', section_code, 'complete',
       '2026-08-06 14:21-07'::timestamptz, '2026-08-06 14:21-07'::timestamptz
FROM (VALUES
    ('borrower'), ('property'), ('loan_terms'), ('employment_income'), ('assets'),
    ('liabilities'), ('declarations'), ('documents'), ('consents')
) AS sections(section_code);

INSERT INTO apta_documents.documents
    (document_id, application_id, applicant_id, document_type, document_status,
     classification, source_channel, received_at, accepted_at, retention_class,
     created_at)
VALUES
    ('document_submit_001_urla', 'app_submit_001', 'borrower_app_submit_001',
     'urla', 'accepted', 'restricted_pii', 'borrower_portal',
     '2026-08-06 14:08-07', '2026-08-06 14:16-07', 'MORTGAGE-LOAN-FILE-7Y',
     '2026-08-06 14:08-07'),
    ('document_submit_001_contract', 'app_submit_001', 'borrower_app_submit_001',
     'purchase_contract', 'accepted', 'confidential', 'borrower_portal',
     '2026-08-06 14:09-07', '2026-08-06 14:17-07', 'MORTGAGE-LOAN-FILE-7Y',
     '2026-08-06 14:09-07'),
    ('document_submit_001_paystub', 'app_submit_001', 'borrower_app_submit_001',
     'paystub', 'accepted', 'restricted_pii', 'borrower_portal',
     '2026-08-06 14:10-07', '2026-08-06 14:17-07', 'MORTGAGE-LOAN-FILE-7Y',
     '2026-08-06 14:10-07'),
    ('document_submit_001_bank', 'app_submit_001', 'borrower_app_submit_001',
     'bank_statement', 'accepted', 'restricted_pii', 'borrower_portal',
     '2026-08-06 14:11-07', '2026-08-06 14:18-07', 'MORTGAGE-LOAN-FILE-7Y',
     '2026-08-06 14:11-07');

INSERT INTO apta_documents.document_versions
    (document_id, version, file_name, content_type, page_count, storage_uri,
     sha256, malware_scan_status, ocr_status, created_at)
SELECT d.document_id, 1,
       replace(d.document_type, '_', '-') || '-APT-10502.pdf',
       'application/pdf',
       CASE d.document_type WHEN 'urla' THEN 12 WHEN 'purchase_contract' THEN 26
            WHEN 'bank_statement' THEN 9 ELSE 2 END,
       'apta://synthetic-mortgage-documents/app_submit_001/' || d.document_id || '/v1',
       encode(digest(d.document_id || ':v1:synthetic-document', 'sha256'), 'hex'),
       'clean', 'complete', d.received_at
FROM apta_documents.documents d
WHERE d.application_id = 'app_submit_001';

COMMENT ON TABLE apta_core.application_versions IS
    'Immutable submitted and amended application snapshots. Corrections create a new amendment snapshot and never overwrite a submitted version.';

COMMENT ON TABLE apta_core.outbox_events IS
    'Transactional outbox written in the same transaction as material mortgage state and domain events.';
