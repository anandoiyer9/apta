-- Apta operational mortgage portfolio and compliance-review vertical slice.
-- All people, properties, documents, reports, and outcomes are deterministic,
-- synthetic records. The migration deliberately keeps protected monitoring data
-- in the compliance schema and out of agent decision payloads.

CREATE TABLE apta_documents.document_contents (
    document_id TEXT NOT NULL,
    document_version INTEGER NOT NULL,
    synthetic_text TEXT NOT NULL,
    structured_fields JSONB NOT NULL,
    redaction_profile TEXT NOT NULL CHECK (redaction_profile IN ('loan_officer', 'compliance_full')),
    content_commitment_sha256 CHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (document_id, document_version),
    FOREIGN KEY (document_id, document_version)
        REFERENCES apta_documents.document_versions(document_id, version) ON DELETE RESTRICT
);

CREATE TABLE apta_compliance.policy_documents (
    policy_document_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    policy_category TEXT NOT NULL CHECK (policy_category IN (
        'fair_lending', 'adverse_action', 'ability_to_repay', 'credit',
        'collateral', 'pricing', 'privacy', 'record_retention'
    )),
    authority TEXT NOT NULL,
    source_url TEXT NOT NULL,
    version TEXT NOT NULL,
    effective_from DATE NOT NULL,
    effective_to DATE,
    document_status TEXT NOT NULL CHECK (document_status IN ('active', 'superseded')),
    document_commitment_sha256 CHAR(64) NOT NULL UNIQUE,
    approved_by TEXT NOT NULL,
    approved_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE apta_compliance.policy_sections (
    policy_section_id TEXT PRIMARY KEY,
    policy_document_id TEXT NOT NULL REFERENCES apta_compliance.policy_documents(policy_document_id) ON DELETE RESTRICT,
    section_reference TEXT NOT NULL,
    section_title TEXT NOT NULL,
    section_text TEXT NOT NULL,
    decision_use TEXT NOT NULL,
    section_commitment_sha256 CHAR(64) NOT NULL UNIQUE,
    UNIQUE (policy_document_id, section_reference)
);

CREATE TABLE apta_compliance.policy_retrievals (
    retrieval_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    agent_code TEXT NOT NULL REFERENCES apta_agent.agent_definitions(agent_code) ON DELETE RESTRICT,
    query_text TEXT NOT NULL,
    policy_section_id TEXT NOT NULL REFERENCES apta_compliance.policy_sections(policy_section_id) ON DELETE RESTRICT,
    rank SMALLINT NOT NULL CHECK (rank > 0),
    relevance_bps INTEGER NOT NULL CHECK (relevance_bps BETWEEN 0 AND 10000),
    retrieval_engine_version TEXT NOT NULL,
    query_commitment_sha256 CHAR(64) NOT NULL,
    result_commitment_sha256 CHAR(64) NOT NULL,
    retrieved_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX idx_apta_policy_retrievals_application
    ON apta_compliance.policy_retrievals(application_id, retrieved_at);

CREATE TABLE apta_compliance.pricing_compliance_assessments (
    assessment_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    quote_id TEXT NOT NULL REFERENCES apta_decisioning.pricing_quotes(quote_id) ON DELETE RESTRICT,
    apor_bps INTEGER NOT NULL CHECK (apor_bps BETWEEN 0 AND 3000),
    apor_as_of DATE NOT NULL,
    apor_source TEXT NOT NULL,
    apor_spread_bps INTEGER NOT NULL,
    hpml_threshold_bps INTEGER NOT NULL,
    hpml_status TEXT NOT NULL CHECK (hpml_status IN ('not_hpml', 'hpml', 'manual_review')),
    hoepa_status TEXT NOT NULL CHECK (hoepa_status IN ('not_high_cost', 'high_cost', 'manual_review')),
    comparator_population_ref TEXT NOT NULL,
    comparator_median_rate_bps INTEGER NOT NULL,
    comparator_delta_bps INTEGER NOT NULL,
    state_review_status TEXT NOT NULL CHECK (state_review_status IN ('pass', 'manual_review', 'not_applicable')),
    calculation_version TEXT NOT NULL,
    assessment_commitment_sha256 CHAR(64) NOT NULL,
    assessed_at TIMESTAMPTZ NOT NULL,
    UNIQUE (application_id, quote_id)
);

CREATE TABLE apta_compliance.applicant_complaints (
    complaint_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    complaint_type TEXT NOT NULL CHECK (complaint_type IN ('unfair_decline', 'pricing_discrimination', 'appraisal_bias', 'adverse_action_accuracy')),
    allegation_summary TEXT NOT NULL,
    received_at TIMESTAMPTZ NOT NULL,
    channel TEXT NOT NULL,
    investigation_status TEXT NOT NULL CHECK (investigation_status IN ('open', 'in_review', 'substantiated', 'unsubstantiated', 'remediation')),
    assigned_compliance_user_id TEXT NOT NULL REFERENCES apta_core.staff_users(user_id),
    response_due_at TIMESTAMPTZ NOT NULL,
    conclusion TEXT,
    closed_at TIMESTAMPTZ
);

CREATE TABLE apta_compliance.fair_lending_comparators (
    comparator_id TEXT PRIMARY KEY,
    review_id TEXT NOT NULL REFERENCES apta_compliance.fair_lending_reviews(review_id) ON DELETE RESTRICT,
    subject_application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    comparator_application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    match_score_bps INTEGER NOT NULL CHECK (match_score_bps BETWEEN 0 AND 10000),
    legitimate_factor_differences JSONB NOT NULL,
    outcome_difference_explained BOOLEAN NOT NULL,
    comparison_summary TEXT NOT NULL,
    analysis_version TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    UNIQUE (review_id, comparator_application_id)
);

CREATE TABLE apta_decisioning.operational_determinations (
    operational_determination_id TEXT PRIMARY KEY,
    application_id TEXT NOT NULL REFERENCES apta_core.applications(application_id) ON DELETE RESTRICT,
    source_decision_id TEXT NOT NULL REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    final_decision_id TEXT NOT NULL UNIQUE REFERENCES apta_decisioning.underwriting_decisions(decision_id) ON DELETE RESTRICT,
    principal_id TEXT NOT NULL REFERENCES apta_core.staff_users(user_id),
    principal_role TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK (outcome IN ('approve', 'approve_with_conditions', 'suspend', 'decline')),
    rationale TEXT NOT NULL,
    adverse_action_reason_codes JSONB NOT NULL,
    authority_snapshot JSONB NOT NULL,
    determination_commitment_sha256 CHAR(64) NOT NULL,
    determined_at TIMESTAMPTZ NOT NULL
);

CREATE TRIGGER trg_operational_determinations_immutable
    BEFORE UPDATE OR DELETE ON apta_decisioning.operational_determinations
    FOR EACH ROW EXECUTE FUNCTION apta_core.reject_immutable_history_mutation();

INSERT INTO apta_compliance.policy_documents
    (policy_document_id, title, policy_category, authority, source_url, version,
     effective_from, document_status, document_commitment_sha256, approved_by, approved_at)
VALUES
    ('policy_ecoa_aa_2026', 'Adverse Action and Specific Reasons Standard', 'adverse_action',
     'CFPB Regulation B · 12 CFR 1002.9', 'https://www.consumerfinance.gov/rules-policy/regulations/1002/9/',
     'ECOA-AA-2026.08', '2026-01-01', 'active', encode(digest('policy_ecoa_aa_2026', 'sha256'), 'hex'), 'ada_brooks', '2026-08-01 09:00-07'),
    ('policy_ecoa_retention_2026', 'Application and Decision Record Retention', 'record_retention',
     'CFPB Regulation B · 12 CFR 1002.12', 'https://www.consumerfinance.gov/rules-policy/regulations/1002/12/',
     'ECOA-RET-2026.08', '2026-01-01', 'active', encode(digest('policy_ecoa_retention_2026', 'sha256'), 'hex'), 'ada_brooks', '2026-08-01 09:00-07'),
    ('policy_atr_2026', 'Ability-to-Repay Underwriting Standard', 'ability_to_repay',
     'CFPB Regulation Z · 12 CFR 1026.43', 'https://www.consumerfinance.gov/rules-policy/regulations/1026/43/',
     'ATR-2026.08', '2026-01-01', 'active', encode(digest('policy_atr_2026', 'sha256'), 'hex'), 'ada_brooks', '2026-08-01 09:00-07'),
    ('policy_hpml_2026', 'APOR and Higher-Priced Mortgage Controls', 'pricing',
     'CFPB Regulation Z · 12 CFR 1026.35', 'https://www.consumerfinance.gov/rules-policy/regulations/1026/35/',
     'PRICING-HPML-2026.08', '2026-01-01', 'active', encode(digest('policy_hpml_2026', 'sha256'), 'hex'), 'ada_brooks', '2026-08-01 09:00-07'),
    ('policy_fair_lending_2026', 'Fair Lending Comparative Review Standard', 'fair_lending',
     'OCC Comptroller''s Handbook · Fair Lending', 'https://www.occ.treas.gov/publications-and-resources/publications/comptrollers-handbook/files/fair-lending/pub-ch-fair-lending.pdf',
     'FAIR-LENDING-2026.08', '2026-01-01', 'active', encode(digest('policy_fair_lending_2026', 'sha256'), 'hex'), 'ada_brooks', '2026-08-01 09:00-07'),
    ('policy_credit_2026', 'Retail Conventional Credit Matrix', 'credit',
     'Apta Synthetic Bank Policy', 'apta://policy/credit/2026.08',
     'CREDIT-2026.08', '2026-08-01', 'active', encode(digest('policy_credit_2026', 'sha256'), 'hex'), 'robert_ellis', '2026-08-01 09:00-07'),
    ('policy_collateral_2026', 'Residential Collateral and Appraisal Review', 'collateral',
     'Apta Synthetic Bank Policy', 'apta://policy/collateral/2026.08',
     'COLLATERAL-2026.08', '2026-08-01', 'active', encode(digest('policy_collateral_2026', 'sha256'), 'hex'), 'robert_ellis', '2026-08-01 09:00-07'),
    ('policy_privacy_2026', 'Protected Monitoring Data Isolation', 'privacy',
     'Apta Synthetic Bank Policy', 'apta://policy/privacy/2026.08',
     'PRIVACY-2026.08', '2026-08-01', 'active', encode(digest('policy_privacy_2026', 'sha256'), 'hex'), 'ada_brooks', '2026-08-01 09:00-07');

INSERT INTO apta_compliance.policy_sections
    (policy_section_id, policy_document_id, section_reference, section_title,
     section_text, decision_use, section_commitment_sha256)
VALUES
    ('section_ecoa_specific_reasons', 'policy_ecoa_aa_2026', '§1002.9(b)(2)', 'Specific principal reasons',
     'Adverse-action reasons must identify the principal factors actually considered. Generic references to internal standards or failure to achieve a score are not sufficient.',
     'Maps failed decision factors to stable, applicant-facing adverse-action reasons.', encode(digest('section_ecoa_specific_reasons', 'sha256'), 'hex')),
    ('section_ecoa_timing', 'policy_ecoa_aa_2026', '§1002.9(a)', 'Notification timing',
     'Action on a completed consumer application must be communicated within the applicable Regulation B period, with the required content for adverse action.',
     'Starts and monitors the adverse-action notice deadline.', encode(digest('section_ecoa_timing', 'sha256'), 'hex')),
    ('section_ecoa_retention', 'policy_ecoa_retention_2026', '§1002.12(b)', 'Preservation of application records',
     'Retain the application, information used in evaluation, action notice, specific reasons, and applicant allegations for the required retention period and longer when an investigation is pending.',
     'Assigns retention class ECOA-25M and litigation-hold controls.', encode(digest('section_ecoa_retention', 'sha256'), 'hex')),
    ('section_atr_factors', 'policy_atr_2026', '§1026.43(c)', 'Reasonable ability to repay',
     'Make a reasonable and good-faith repayment determination using verified income or assets, obligations, mortgage payment, simultaneous loans, employment where relied upon, credit history, and debt-to-income or residual-income analysis.',
     'Defines verified capacity facts and deterministic DTI calculations.', encode(digest('section_atr_factors', 'sha256'), 'hex')),
    ('section_hpml_spread', 'policy_hpml_2026', '§1026.35(a)', 'APR-to-APOR spread',
     'Compare APR with the APOR for a comparable transaction on the rate-lock date. Apply the applicable first-lien, jumbo, or subordinate-lien threshold and route triggered protections.',
     'Calculates APOR spread and HPML control status.', encode(digest('section_hpml_spread', 'sha256'), 'hex')),
    ('section_fair_comparator', 'policy_fair_lending_2026', 'Comparative file review', 'Similarly situated applicant comparison',
     'Compare decision and pricing treatment for similarly situated applicants and determine whether differences are explained by legitimate, consistently applied factors.',
     'Builds matched-file comparisons for complaints, declines, pricing outliers, and overrides.', encode(digest('section_fair_comparator', 'sha256'), 'hex')),
    ('section_credit_score', 'policy_credit_2026', 'CR-101', 'Representative credit score',
     'Use the middle of three valid bureau scores. The standard conventional minimum is 660; scores from 660 through 679 require senior review and additional compensating factors.',
     'Evaluates the seeded three-bureau reports without using protected monitoring attributes.', encode(digest('section_credit_score', 'sha256'), 'hex')),
    ('section_credit_dti', 'policy_credit_2026', 'CAP-204', 'Maximum total DTI',
     'Standard maximum total debt-to-income is 45.00 percent. Up to 50.00 percent requires AUS eligibility, documented reserves, and senior-underwriter approval.',
     'Evaluates verified monthly obligations against accepted qualifying income.', encode(digest('section_credit_dti', 'sha256'), 'hex')),
    ('section_collateral_ltv', 'policy_collateral_2026', 'COL-224', 'Collateral support and LTV',
     'The lower of contract price or accepted appraised value controls purchase LTV. Values producing LTV above the selected product maximum require a lower loan amount, additional equity, or decline.',
     'Links appraisal value and local comparable evidence to product eligibility.', encode(digest('section_collateral_ltv', 'sha256'), 'hex')),
    ('section_privacy_isolation', 'policy_privacy_2026', 'PRIV-022', 'Protected monitoring firewall',
     'HMDA and protected-basis monitoring attributes are segregated from underwriting, pricing, agent prompts, tools, and recommendation payloads. Compliance may access them only for authorized monitoring and investigation.',
     'Enforces purpose and role separation between credit decisioning and fair-lending monitoring.', encode(digest('section_privacy_isolation', 'sha256'), 'hex'));

-- Seventy-three additional normalized applications plus the seven existing cases
-- produce a stable 80-case operational portfolio.
WITH seed AS (
    SELECT n,
           (ARRAY['Amelia','Noah','Olivia','Ethan','Sophia','Liam','Isabella','Mateo','Mia','Lucas','Ava','Arjun','Camila','James','Leila','Henry','Nora','Owen','Zara','Benjamin'])[1 + ((n - 1) % 20)] AS first_name,
           (ARRAY['Carter','Nguyen','Rodriguez','Patel','Williams','Kim','Johnson','Martinez','Brown','Shah','Davis','Nair','Garcia','Wilson','Ali','Thompson','Miller','Lopez','Morgan','Anderson'])[1 + ((n * 3 - 1) % 20)] AS last_name
    FROM generate_series(1, 73) AS n
)
INSERT INTO apta_core.applicants
    (applicant_id, first_name, last_name, date_of_birth, citizenship_status,
     marital_status, dependents_count, ssn_token, ssn_last4, email, phone)
SELECT format('borrower_app_ops_%s', lpad(n::text, 3, '0')), first_name, last_name,
       date '1973-01-01' + (n * 173 % 9000),
       CASE WHEN n % 11 = 0 THEN 'permanent_resident' ELSE 'us_citizen' END,
       CASE WHEN n % 3 = 0 THEN 'unmarried' ELSE 'married' END,
       n % 4, format('tok_ssn_ops_%s', lpad(n::text, 3, '0')),
       lpad((2100 + n)::text, 4, '0'),
       lower(first_name || '.' || last_name || '.' || n || '@borrower.example'),
       format('+1-%s-555-%s', 200 + n % 700, lpad((1000 + n)::text, 4, '0'))
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.applicant_addresses
    (address_id, applicant_id, address_type, line1, city, state_code, postal_code, occupancy_start)
SELECT format('addr_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')), 'current',
       format('%s Harbor Oak Lane', 110 + n * 7),
       (ARRAY['San Francisco','San Jose','Dallas','Miami','Tampa','Brooklyn'])[1 + ((n - 1) % 6)],
       (ARRAY['CA','CA','TX','FL','FL','NY'])[1 + ((n - 1) % 6)],
       (ARRAY['94118','95126','75205','33131','33606','11217'])[1 + ((n - 1) % 6)],
       date '2017-01-01' + (n * 31 % 1800)
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.applications
    (application_id, loan_number, application_channel, loan_purpose, application_status,
     workflow_stage, stage_entered_at, submitted_at, received_at, assigned_owner_id,
     assigned_team, branch_code, risk_tier, campaign_code, aggregate_version,
     latest_submission_version, underwriting_version)
SELECT format('app_ops_%s', lpad(n::text, 3, '0')),
       format('APT-%s', 20000 + n),
       (ARRAY['digital','retail','branch'])[1 + ((n - 1) % 3)], 'purchase',
       CASE WHEN n BETWEEN 56 AND 65 THEN 'approved' WHEN n >= 66 THEN 'declined' ELSE 'active' END,
       CASE WHEN n <= 25 THEN 'intake' WHEN n <= 35 THEN 'verification'
            WHEN n <= 55 THEN 'decision_review' WHEN n <= 65 THEN 'conditional_approval'
            ELSE 'adverse_action' END,
       timestamptz '2026-08-19 09:00-07' - n * interval '5 hours',
       timestamptz '2026-08-18 15:00-07' - n * interval '5 hours',
       timestamptz '2026-08-18 14:30-07' - n * interval '5 hours',
       CASE WHEN n <= 35 THEN 'maya_chen' ELSE 'robert_ellis' END,
       CASE WHEN n % 6 IN (1,2) THEN 'West Retail · Pod 4'
            WHEN n % 6 = 3 THEN 'Central Retail · Pod 2'
            WHEN n % 6 IN (4,5) THEN 'Southeast Retail · Pod 7'
            ELSE 'Northeast Retail · Pod 3' END,
       (ARRAY['SFO-014','SJC-011','DAL-022','MIA-017','TPA-009','NYC-031'])[1 + ((n - 1) % 6)],
       CASE WHEN n >= 66 OR n % 13 = 0 THEN 'elevated' WHEN n % 4 = 0 THEN 'moderate' ELSE 'low' END,
       'OPS-PORTFOLIO-26Q3', 2, 1, CASE WHEN n >= 36 THEN 1 ELSE 0 END
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.application_parties
    (application_id, applicant_id, party_role, is_primary, ownership_percentage)
SELECT format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       'primary_borrower', TRUE, 100.00
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n),
consent(ordinal, consent_type) AS (VALUES
    (1, 'credit_pull'), (2, 'electronic_disclosures'), (3, 'income_verification'),
    (4, 'employment_verification'), (5, 'asset_verification')
)
INSERT INTO apta_core.consents
    (consent_id, application_id, applicant_id, consent_type, consent_status,
     granted_at, expires_at, channel, disclosure_version, electronic_signature_ref, ip_address_hash)
SELECT format('consent_ops_%s_%s', lpad(n::text, 3, '0'), ordinal),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       consent_type, 'granted', timestamptz '2026-08-18 14:00-07' - n * interval '5 hours',
       CASE WHEN consent_type = 'credit_pull' THEN timestamptz '2026-11-16 14:00-08' END,
       'digital', 'consent-2026.3', format('esign_ops_%s_%s', n, ordinal),
       encode(digest(format('ops:%s:synthetic-ip', n), 'sha256'), 'hex')
FROM seed CROSS JOIN consent;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.permissible_purpose_records
    (permissible_purpose_id, application_id, applicant_id, purpose_code,
     purpose_status, policy_version, granted_at, expires_at)
SELECT format('purpose_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       'mortgage_credit_application', 'active', 'fcra-purpose-2026.2',
       timestamptz '2026-08-18 14:00-07' - n * interval '5 hours',
       timestamptz '2026-11-16 14:00-08'
FROM seed;

WITH seed AS (
    SELECT n,
           (ARRAY['San Francisco','San Jose','Dallas','Miami','Tampa','Brooklyn'])[1 + ((n - 1) % 6)] city,
           (ARRAY['CA','CA','TX','FL','FL','NY'])[1 + ((n - 1) % 6)] state_code,
           (ARRAY['94118','95126','75205','33131','33606','11217'])[1 + ((n - 1) % 6)] postal_code,
           (ARRAY['San Francisco County','Santa Clara County','Dallas County','Miami-Dade County','Hillsborough County','Kings County'])[1 + ((n - 1) % 6)] county_name,
           (ARRAY[165000000,142000000,62000000,78000000,51000000,118000000])[1 + ((n - 1) % 6)]::bigint + (n % 5) * 2500000 AS price
    FROM generate_series(1, 73) AS n
)
INSERT INTO apta_core.properties
    (property_id, application_id, line1, city, state_code, postal_code, county_name,
     census_tract, property_type, occupancy_type, units, bedrooms, bathrooms,
     living_area_sqft, year_built, monthly_hoa_cents, contract_price_cents,
     borrower_estimated_value_cents, latitude, longitude)
SELECT format('property_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('%s Market Ridge Avenue', 500 + n * 11), city, state_code, postal_code,
       county_name, format('%011s', 60000000000 + n),
       CASE WHEN n % 4 = 0 THEN 'condominium' WHEN n % 4 = 1 THEN 'townhome' ELSE 'single_family' END,
       'primary_residence', 1, 2 + n % 4, 1.5 + (n % 4) * 0.5,
       1150 + (n % 9) * 185, 1940 + n % 80,
       CASE WHEN n % 4 IN (0,1) THEN 42000 + (n % 6) * 9500 ELSE 0 END,
       price, price, NULL, NULL
FROM seed;

WITH seed AS (
    SELECT n,
           (ARRAY[165000000,142000000,62000000,78000000,51000000,118000000])[1 + ((n - 1) % 6)]::bigint + (n % 5) * 2500000 AS price,
           CASE WHEN n = 69 THEN 10150 WHEN n IN (66,68,70,72) THEN 9150
                ELSE 7400 + (n * 137 % 1200) END AS ltv_bps,
           CASE WHEN n IN (42,49,67,71,73) THEN 5350
                ELSE 3180 + (n * 113 % 1400) END AS dti_bps
    FROM generate_series(1, 73) AS n
)
INSERT INTO apta_core.loan_requests
    (loan_id, application_id, product_code, loan_amount_cents, down_payment_cents,
     term_months, amortization_type, lien_position, agency, requested_rate_bps,
     locked_rate_bps, apr_bps, points_bps, rate_lock_status, rate_lock_expires_at,
     calculated_ltv_bps, calculated_dti_bps, calculated_housing_ratio_bps,
     verified_reserves_months, cash_to_close_cents)
SELECT format('loan_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       CASE WHEN n % 6 IN (1,2,0) THEN 'CONF-HB-30FX' ELSE 'CONF-30FX' END,
       price * least(ltv_bps, 9400) / 10000,
       price - (price * least(ltv_bps, 9400) / 10000),
       360, 'fixed', 1, CASE WHEN n % 2 = 0 THEN 'Fannie Mae' ELSE 'Freddie Mac' END,
       610 + (n % 7) * 25, CASE WHEN n <= 25 THEN NULL ELSE 610 + (n % 7) * 25 END,
       CASE WHEN n <= 25 THEN NULL ELSE 628 + (n % 7) * 25 END, 0,
       CASE WHEN n <= 25 THEN 'floating' ELSE 'locked' END,
       CASE WHEN n <= 25 THEN NULL ELSE timestamptz '2026-09-18 17:00-07' END,
       ltv_bps, dti_bps, greatest(2200, dti_bps - 900),
       3.0 + (n % 15),
       price - (price * least(ltv_bps, 9400) / 10000) + 1800000
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.employment_records
    (employment_id, application_id, applicant_id, employer_name, position_title,
     employment_type, start_date, verification_status, verification_method, verified_at)
SELECT format('employment_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       (ARRAY['Pacific Systems Group','Lone Star Medical Network','Atlantic Design Partners','Civic Infrastructure Labs','North Harbor Foods'])[1 + ((n - 1) % 5)],
       (ARRAY['Engineering Manager','Clinical Operations Director','Product Counsel','Finance Manager','Senior Analyst'])[1 + ((n - 1) % 5)],
       CASE WHEN n % 9 = 0 THEN 'self_employed' ELSE 'salaried' END,
       date '2014-01-01' + (n * 47 % 2800),
       CASE WHEN n <= 25 THEN 'pending' ELSE 'verified' END,
       CASE WHEN n <= 25 THEN NULL ELSE 'synthetic direct VOE' END,
       CASE WHEN n <= 25 THEN NULL ELSE timestamptz '2026-08-18 17:00-07' - n * interval '5 hours' END
FROM seed;

WITH seed AS (
    SELECT n,
           CASE WHEN n IN (67,71,73) THEN 1150000 + n * 1000
                ELSE 1050000 + (n % 12) * 145000 END::bigint AS monthly_income
    FROM generate_series(1, 73) AS n
)
INSERT INTO apta_core.income_sources
    (income_id, application_id, applicant_id, employment_id, income_type,
     gross_monthly_cents, qualifying_monthly_cents, months_history,
     calculation_method, status, evidence_manifest_ref, calculated_at)
SELECT format('income_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       format('employment_ops_%s', lpad(n::text, 3, '0')),
       CASE WHEN n % 9 = 0 THEN 'self_employment' ELSE 'base_salary' END,
       monthly_income, monthly_income, 30 + n % 90,
       CASE WHEN n % 9 = 0 THEN '24-month synthetic tax-return average' ELSE 'verified annual base divided by 12' END,
       CASE WHEN n <= 25 THEN 'pending' ELSE 'accepted' END,
       CASE WHEN n <= 25 THEN NULL ELSE format('manifest_app_ops_%s_v1', lpad(n::text, 3, '0')) END,
       timestamptz '2026-08-18 17:05-07' - n * interval '5 hours'
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.asset_accounts
    (asset_id, application_id, applicant_id, institution_name, account_type,
     account_token, current_balance_cents, eligible_balance_cents,
     verification_status, as_of_date, large_deposit_review)
SELECT format('asset_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       (ARRAY['Civic National Bank','Pacific Community Bank','Atlantic Federal Credit Union'])[1 + ((n - 1) % 3)],
       CASE WHEN n % 3 = 0 THEN 'brokerage' ELSE 'checking' END,
       format('tok_asset_ops_%s', n), 22000000 + n * 720000,
       20500000 + n * 700000,
       CASE WHEN n <= 25 THEN 'pending' ELSE 'verified' END,
       date '2026-08-15', n % 17 = 0
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_core.liabilities
    (liability_id, application_id, applicant_id, creditor_name, liability_type,
     account_token, unpaid_balance_cents, monthly_payment_cents, remaining_months,
     source_bureau, excluded_from_dti)
SELECT format('liability_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       'Synthetic Auto Finance', 'installment', format('tok_liability_ops_%s', n),
       1800000 + n * 40000, 42000 + (n % 7) * 6500, 24 + n % 40,
       'tri_merge', FALSE
FROM seed;

WITH seed AS (
    SELECT n,
           CASE WHEN n IN (40,45,50,55) THEN 642 + (n % 3) * 5
                WHEN n = 66 THEN 638 WHEN n = 67 THEN 704 WHEN n = 68 THEN 651
                WHEN n = 69 THEN 718 WHEN n = 70 THEN 625 WHEN n = 71 THEN 690
                WHEN n = 72 THEN 659 WHEN n = 73 THEN 676
                ELSE 690 + (n * 17 % 112) END AS middle_score
    FROM generate_series(1, 73) AS n
), bureau AS (
    SELECT * FROM (VALUES ('experian', -7, 'FICO Classic 2'),
                          ('equifax', 0, 'FICO Classic 5'),
                          ('transunion', 6, 'FICO Classic 4'))
         AS b(bureau, score_delta, score_model)
)
INSERT INTO apta_credit.bureau_reports
    (report_id, application_id, applicant_id, bureau, score, score_model,
     pulled_at, report_reference, total_accounts, open_accounts,
     revolving_utilization_bps, monthly_debt_cents, hard_inquiries_12m,
     late_payments_24m, bankruptcies, fraud_alert, freeze_status, raw_report_sha256)
SELECT format('bureau_ops_%s_%s', lpad(n::text, 3, '0'), bureau),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       bureau, greatest(300, least(850, middle_score + score_delta)), score_model,
       timestamptz '2026-08-18 16:00-07' - n * interval '5 hours',
       upper(left(bureau, 3)) || '-SYN-' || lpad(n::text, 6, '0'),
       11 + n % 18, 5 + n % 10, 1200 + (n * 197 % 6200),
       110000 + n * 7500, n % 4, CASE WHEN middle_score < 660 THEN 3 ELSE n % 2 END,
       CASE WHEN n = 70 THEN 1 ELSE 0 END, FALSE, 'clear',
       encode(digest(format('ops:%s:%s:synthetic-report', n, bureau), 'sha256'), 'hex')
FROM seed CROSS JOIN bureau;

WITH seed AS (
    SELECT n,
           CASE WHEN n IN (40,45,50,55) THEN 642 + (n % 3) * 5
                WHEN n = 66 THEN 638 WHEN n = 67 THEN 704 WHEN n = 68 THEN 651
                WHEN n = 69 THEN 718 WHEN n = 70 THEN 625 WHEN n = 71 THEN 690
                WHEN n = 72 THEN 659 WHEN n = 73 THEN 676
                ELSE 690 + (n * 17 % 112) END AS score
    FROM generate_series(1, 73) AS n
)
INSERT INTO apta_credit.tri_merge_credit
    (application_id, applicant_id, experian_score, equifax_score, transunion_score,
     representative_score, selection_method, combined_monthly_debt_cents, generated_at)
SELECT format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       score - 7, score, score + 6, score, 'middle_of_three',
       110000 + n * 7500, timestamptz '2026-08-18 16:01-07' - n * interval '5 hours'
FROM seed;

WITH seed AS (
    SELECT n,
           (ARRAY[165000000,142000000,62000000,78000000,51000000,118000000])[1 + ((n - 1) % 6)]::bigint + (n % 5) * 2500000 AS price,
           CASE WHEN n = 69 THEN 92 ELSE 100 + ((n % 5) - 2) END AS value_pct
    FROM generate_series(1, 73) AS n
)
INSERT INTO apta_collateral.appraisals
    (appraisal_id, application_id, property_id, appraisal_type, order_status,
     ordered_at, completed_at, effective_date, appraiser_name, appraisal_company,
     appraiser_license_token, appraised_value_cents, confidence_score_bps,
     quality_risk_score, condition_rating, market_trend, review_status, report_sha256)
SELECT format('appraisal_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('property_ops_%s', lpad(n::text, 3, '0')), 'full_1004',
       CASE WHEN n <= 25 THEN 'received' ELSE 'accepted' END,
       timestamptz '2026-08-17 10:00-07' - n * interval '5 hours',
       timestamptz '2026-08-18 10:00-07' - n * interval '5 hours', date '2026-08-18',
       (ARRAY['Jordan Reyes','Morgan Price','Taylor Singh','Casey Bennett'])[1 + ((n - 1) % 4)],
       'Synthetic Residential Valuation Partners', format('tok_appraiser_ops_%s', n),
       price * value_pct / 100, 9250 + n % 650, CASE WHEN n = 69 THEN 4 ELSE 2 END,
       'C3', CASE WHEN n % 8 = 0 THEN 'declining' ELSE 'stable' END,
       CASE WHEN n = 69 THEN 'exception' ELSE 'pass' END,
       encode(digest(format('ops:%s:synthetic-appraisal', n), 'sha256'), 'hex')
FROM seed;

WITH seed AS (
    SELECT n,
           (ARRAY['San Francisco','San Jose','Dallas','Miami','Tampa','Brooklyn'])[1 + ((n - 1) % 6)] city,
           (ARRAY['CA','CA','TX','FL','FL','NY'])[1 + ((n - 1) % 6)] state_code,
           (ARRAY['94118','95126','75205','33131','33606','11217'])[1 + ((n - 1) % 6)] postal_code,
           (ARRAY[165000000,142000000,62000000,78000000,51000000,118000000])[1 + ((n - 1) % 6)]::bigint + (n % 5) * 2500000 AS price
    FROM generate_series(1, 73) AS n
), comps AS (SELECT * FROM (VALUES (1, 0.42, 97), (2, 0.88, 101), (3, 1.27, 103)) c(ordinal, distance_miles, value_pct))
INSERT INTO apta_collateral.appraisal_comparables
    (comparable_id, appraisal_id, line1, city, state_code, postal_code,
     sale_date, sale_price_cents, distance_miles, living_area_sqft,
     price_per_sqft_cents, gross_adjustment_bps, adjusted_value_cents, source)
SELECT format('comp_ops_%s_%s', lpad(n::text, 3, '0'), ordinal),
       format('appraisal_ops_%s', lpad(n::text, 3, '0')),
       format('%s Comparable Terrace', 700 + n * 9 + ordinal), city, state_code, postal_code,
       date '2026-07-31' - ordinal * 19, price * value_pct / 100,
       distance_miles, 1200 + (n % 9) * 180 + ordinal * 35,
       greatest(20000, price * value_pct / 100 / (1200 + (n % 9) * 180 + ordinal * 35)),
       350 + ordinal * 95, price * (98 + ordinal) / 100, 'synthetic MLS and public-record extract'
FROM seed CROSS JOIN comps;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n),
doc(ordinal, document_type, file_prefix, page_count, classification) AS (VALUES
    (1, 'uniform_residential_loan_application', 'URLA', 12, 'restricted_pii'),
    (2, 'paystub', 'Paystub', 2, 'restricted_pii'),
    (3, 'bank_statement', 'Bank_Statement', 8, 'restricted_pii'),
    (4, 'tri_merge_credit', 'Tri_Merge_Credit', 14, 'restricted_pii'),
    (5, 'uniform_appraisal', 'Appraisal_1004', 38, 'confidential')
)
INSERT INTO apta_documents.documents
    (document_id, application_id, applicant_id, document_type, document_status,
     classification, source_channel, requested_at, received_at, accepted_at,
     retention_class, created_at)
SELECT format('document_ops_%s_%s', lpad(n::text, 3, '0'), ordinal),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('borrower_app_ops_%s', lpad(n::text, 3, '0')),
       document_type, CASE WHEN n <= 25 THEN 'received' ELSE 'accepted' END,
       classification, CASE WHEN ordinal IN (4,5) THEN 'provider_api' ELSE 'borrower_portal' END,
       timestamptz '2026-08-16 09:00-07' - n * interval '5 hours',
       timestamptz '2026-08-17 09:00-07' - n * interval '5 hours',
       CASE WHEN n <= 25 THEN NULL ELSE timestamptz '2026-08-18 11:00-07' - n * interval '5 hours' END,
       'ECOA-25M', timestamptz '2026-08-17 09:00-07' - n * interval '5 hours'
FROM seed CROSS JOIN doc;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n),
doc(ordinal, document_type, file_prefix, page_count) AS (VALUES
    (1, 'uniform_residential_loan_application', 'URLA', 12),
    (2, 'paystub', 'Paystub', 2), (3, 'bank_statement', 'Bank_Statement', 8),
    (4, 'tri_merge_credit', 'Tri_Merge_Credit', 14), (5, 'uniform_appraisal', 'Appraisal_1004', 38)
)
INSERT INTO apta_documents.document_versions
    (document_id, version, file_name, content_type, page_count, storage_uri,
     sha256, malware_scan_status, ocr_status, created_at)
SELECT format('document_ops_%s_%s', lpad(n::text, 3, '0'), ordinal), 1,
       format('%s_APT%s_v1.pdf', file_prefix, 20000 + n), 'application/pdf', page_count,
       format('apta://synthetic-documents/app_ops_%s/%s', lpad(n::text, 3, '0'), lower(file_prefix)),
       encode(digest(format('ops:%s:document:%s:v1', n, ordinal), 'sha256'), 'hex'),
       'clean', CASE WHEN n <= 25 THEN 'pending' ELSE 'complete' END,
       timestamptz '2026-08-17 09:05-07' - n * interval '5 hours'
FROM seed CROSS JOIN doc;

WITH seed AS (
    SELECT n, a.first_name, a.last_name, lr.loan_amount_cents, lr.calculated_dti_bps,
           tc.representative_score, pr.line1, pr.city, pr.state_code, ap.appraised_value_cents
    FROM generate_series(1, 73) n
    JOIN apta_core.applications app ON app.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
    JOIN apta_core.application_parties party ON party.application_id = app.application_id AND party.is_primary
    JOIN apta_core.applicants a ON a.applicant_id = party.applicant_id
    JOIN apta_core.loan_requests lr ON lr.application_id = app.application_id
    JOIN apta_credit.tri_merge_credit tc
      ON tc.application_id = app.application_id AND tc.applicant_id = party.applicant_id
    JOIN apta_core.properties pr ON pr.application_id = app.application_id
    JOIN apta_collateral.appraisals ap ON ap.application_id = app.application_id
), doc(ordinal, kind) AS (VALUES (1, 'application'), (2, 'income'), (3, 'assets'), (4, 'credit'), (5, 'appraisal'))
INSERT INTO apta_documents.document_contents
    (document_id, document_version, synthetic_text, structured_fields,
     redaction_profile, content_commitment_sha256, created_at)
SELECT format('document_ops_%s_%s', lpad(n::text, 3, '0'), ordinal), 1,
       CASE kind
           WHEN 'application' THEN format('SYNTHETIC UNIFORM RESIDENTIAL LOAN APPLICATION\nBorrower: %s %s\nSubject: %s, %s, %s\nRequested loan: $%s\nCertification: information is synthetic and complete for controlled testing.', first_name, last_name, line1, city, state_code, to_char(loan_amount_cents / 100.0, 'FM999,999,999'))
           WHEN 'income' THEN format('SYNTHETIC PAY STATEMENT\nEmployee: %s %s\nEmployer and year-to-date earnings verified by the Income Agent.\nDTI used by policy evaluation: %s%%.', first_name, last_name, round(calculated_dti_bps / 100.0, 2))
           WHEN 'assets' THEN format('SYNTHETIC ACCOUNT STATEMENT\nAccount owner: %s %s\nFunds-to-close and reserve balances are pre-seeded and source-account tokens are masked.', first_name, last_name)
           WHEN 'credit' THEN format('SYNTHETIC TRI-BUREAU REPORT\nExperian, Equifax, and TransUnion responses reconciled.\nRepresentative middle score: %s.\nNo live consumer-reporting agency was contacted.', representative_score)
           ELSE format('SYNTHETIC UNIFORM APPRAISAL REPORT\nSubject: %s, %s, %s\nAccepted value: $%s\nThree local synthetic comparable sales and adjustment details are attached.', line1, city, state_code, to_char(appraised_value_cents / 100.0, 'FM999,999,999'))
       END,
       CASE kind
           WHEN 'application' THEN jsonb_build_object('borrower_name', first_name || ' ' || last_name, 'loan_amount_cents', loan_amount_cents, 'property_city', city)
           WHEN 'income' THEN jsonb_build_object('calculated_dti_bps', calculated_dti_bps, 'verification', 'synthetic direct VOE')
           WHEN 'assets' THEN jsonb_build_object('account_reference', format('tok_asset_ops_%s', n), 'verification', 'pre-seeded')
           WHEN 'credit' THEN jsonb_build_object('representative_score', representative_score, 'selection_method', 'middle_of_three')
           ELSE jsonb_build_object('appraised_value_cents', appraised_value_cents, 'comparable_count', 3, 'review_status', CASE WHEN n = 69 THEN 'exception' ELSE 'pass' END)
       END,
       CASE WHEN kind IN ('application','income','assets','credit') THEN 'loan_officer' ELSE 'compliance_full' END,
       encode(digest(format('ops:%s:document-content:%s', n, ordinal), 'sha256'), 'hex'),
       timestamptz '2026-08-18 11:05-07' - n * interval '5 hours'
FROM seed CROSS JOIN doc;

WITH seed AS (
    SELECT n, lr.application_id, lr.product_code,
           610 + (n % 7) * 25 AS note_rate_bps,
           628 + (n % 7) * 25 AS apr_bps,
           tc.representative_score, lr.calculated_ltv_bps
    FROM generate_series(26, 73) n
    JOIN apta_core.loan_requests lr ON lr.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
    JOIN apta_credit.tri_merge_credit tc USING (application_id)
)
INSERT INTO apta_decisioning.pricing_quotes
    (quote_id, application_id, product_code, quote_status, note_rate_bps, apr_bps,
     points_bps, lender_credit_cents, base_price_bps, adjustments,
     risk_price_adjustment_bps, generated_at, expires_at, pricing_engine_version, rate_sheet_id)
SELECT format('quote_ops_%s', lpad(n::text, 3, '0')), application_id, product_code,
       CASE WHEN n <= 55 THEN 'eligible' ELSE 'locked' END, note_rate_bps, apr_bps,
       0, 0, 600,
       jsonb_build_array(
           jsonb_build_object('factor', 'representative_credit_score', 'value', representative_score, 'adjustment_bps', CASE WHEN representative_score < 680 THEN 50 ELSE 0 END),
           jsonb_build_object('factor', 'loan_to_value', 'value_bps', calculated_ltv_bps, 'adjustment_bps', CASE WHEN calculated_ltv_bps > 8000 THEN 25 ELSE 0 END),
           jsonb_build_object('factor', 'occupancy', 'value', 'primary_residence', 'adjustment_bps', 0)
       ),
       CASE WHEN representative_score < 680 THEN 50 ELSE 0 END + CASE WHEN calculated_ltv_bps > 8000 THEN 25 ELSE 0 END,
       timestamptz '2026-08-18 17:20-07' - n * interval '5 hours',
       timestamptz '2026-09-18 17:00-07', 'apta-pricing-rust-2026.08', 'RATE-2026-08-18-NATL'
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n)
INSERT INTO apta_agent.workflow_instances
    (workflow_id, application_id, workflow_definition, workflow_version,
     workflow_status, current_step, correlation_id, started_at, completed_at,
     last_heartbeat_at, execution_mode)
SELECT format('workflow_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       'retail_conventional_purchase', 'mortgage-flow-2026.08',
       CASE WHEN n <= 25 THEN 'queued' WHEN n <= 35 THEN 'running'
            WHEN n <= 55 THEN 'paused' ELSE 'completed' END,
       CASE WHEN n <= 25 THEN 'intake' WHEN n <= 35 THEN 'collateral_appraisal'
            WHEN n <= 55 THEN 'human_authority' ELSE 'decision_complete' END,
       format('corr_ops_%s', lpad(n::text, 3, '0')),
       timestamptz '2026-08-18 15:00-07' - n * interval '5 hours',
       CASE WHEN n >= 56 THEN timestamptz '2026-08-19 08:00-07' - n * interval '5 hours' END,
       timestamptz '2026-08-19 08:00-07' - n * interval '5 hours', 'conventional'
FROM seed;

WITH seed AS (SELECT n FROM generate_series(1, 73) AS n),
step_catalog(sequence, step_code, agent_code) AS (VALUES
    (1, 'document_intelligence', 'document_agent'),
    (2, 'three_bureau_credit', 'credit_agent'),
    (3, 'income_assets', 'income_agent'),
    (4, 'collateral_appraisal', 'appraisal_agent'),
    (5, 'product_pricing', 'pricing_agent'),
    (6, 'compliance_controls', 'compliance_agent'),
    (7, 'decision_explanation', 'decision_agent'),
    (8, 'human_authority', NULL)
)
INSERT INTO apta_agent.workflow_steps
    (step_id, workflow_id, step_sequence, step_code, assigned_agent_code,
     step_status, attempt_count, started_at, completed_at,
     input_commitment_sha256, output_commitment_sha256)
SELECT format('step_ops_%s_%s', lpad(n::text, 3, '0'), lpad(sequence::text, 2, '0')),
       format('workflow_ops_%s', lpad(n::text, 3, '0')), sequence, step_code, agent_code,
       CASE WHEN n <= 25 THEN 'queued'
            WHEN n <= 35 AND sequence < 4 THEN 'completed'
            WHEN n <= 35 AND sequence = 4 THEN 'running'
            WHEN n <= 35 THEN 'queued'
            WHEN n <= 55 AND sequence < 8 THEN 'completed'
            WHEN n <= 55 THEN 'needs_review'
            ELSE 'completed' END,
       CASE WHEN n <= 25 THEN 0 ELSE 1 END,
       CASE WHEN n <= 25 THEN NULL ELSE timestamptz '2026-08-18 15:00-07' - n * interval '5 hours' + sequence * interval '4 minutes' END,
       CASE WHEN n <= 25 OR (n <= 35 AND sequence >= 4) OR (n <= 55 AND sequence = 8) THEN NULL
            ELSE timestamptz '2026-08-18 15:00-07' - n * interval '5 hours' + sequence * interval '4 minutes 18 seconds' END,
       CASE WHEN n <= 25 THEN NULL ELSE encode(digest(format('ops:%s:step:%s:input', n, sequence), 'sha256'), 'hex') END,
       CASE WHEN n <= 25 OR (n <= 35 AND sequence >= 4) OR (n <= 55 AND sequence = 8) THEN NULL
            ELSE encode(digest(format('ops:%s:step:%s:output', n, sequence), 'sha256'), 'hex') END
FROM seed CROSS JOIN step_catalog;

INSERT INTO apta_agent.agent_runs
    (agent_run_id, workflow_id, step_id, agent_code, run_status, started_at,
     completed_at, duration_ms, input_evidence_manifest_sha256, output_sha256,
     policy_snapshot_id, model_snapshot_id, prompt_snapshot_id, safe_summary)
SELECT replace(ws.step_id, 'step_', 'run_'), ws.workflow_id, ws.step_id, ws.assigned_agent_code,
       CASE WHEN ws.step_status = 'running' THEN 'running' ELSE 'completed' END,
       ws.started_at, ws.completed_at,
       CASE WHEN ws.completed_at IS NULL THEN NULL ELSE 740 + ws.step_sequence * 211 END,
       encode(digest(wi.application_id || ':agent-input-manifest', 'sha256'), 'hex'),
       ws.output_commitment_sha256, 'policy-bundle-2026.08',
       CASE WHEN ws.assigned_agent_code = 'document_agent' THEN 'document-intelligence-2026.08'
            ELSE 'deterministic-rust-2026.08' END,
       CASE WHEN ws.assigned_agent_code = 'document_agent' THEN 'document-grounding-prompt-2026.08' END,
       CASE ws.step_code
           WHEN 'document_intelligence' THEN 'Classified five source documents and preserved field-level document provenance.'
           WHEN 'three_bureau_credit' THEN 'Read three pre-seeded bureau responses, reconciled variance, and selected the middle representative score.'
           WHEN 'income_assets' THEN 'Verified qualifying income, liabilities, funds to close, and post-close reserves.'
           WHEN 'collateral_appraisal' THEN 'Evaluated the accepted appraisal and three geographically relevant comparable sales.'
           WHEN 'product_pricing' THEN 'Applied the effective rate sheet and allowed non-protected risk adjustments.'
           WHEN 'compliance_controls' THEN 'Evaluated ECOA, FCRA, ability-to-repay, HPML, privacy, and fair-lending controls.'
           ELSE 'Assembled a policy-grounded recommendation and stopped at the human authority boundary.'
       END
FROM apta_agent.workflow_steps ws
JOIN apta_agent.workflow_instances wi USING (workflow_id)
WHERE wi.application_id LIKE 'app_ops_%'
  AND ws.assigned_agent_code IS NOT NULL
  AND ws.step_status IN ('completed', 'running');

WITH handoff(sequence, from_agent, to_agent, purpose, required_step) AS (VALUES
    (1, 'document_agent', 'credit_agent', 'Provide verified identity, permissible-purpose, and credit-consent references.', 2),
    (2, 'credit_agent', 'income_agent', 'Provide tri-bureau representative score and reconciled monthly obligations.', 3),
    (3, 'income_agent', 'appraisal_agent', 'Provide accepted qualifying income, funds to close, and reserve calculation.', 4),
    (4, 'appraisal_agent', 'pricing_agent', 'Provide accepted value, local comparable analysis, and resulting LTV.', 5),
    (5, 'pricing_agent', 'compliance_agent', 'Provide rate-sheet inputs, pricing adjustments, APR, and APOR spread.', 6),
    (6, 'compliance_agent', 'decision_agent', 'Provide policy findings, control outcomes, and specific reason candidates.', 7)
), cases AS (
    SELECT n, CASE WHEN n <= 35 THEN 4 ELSE 8 END AS reached_step
    FROM generate_series(26, 73) n
)
INSERT INTO apta_agent.agent_handoffs
    (handoff_id, workflow_id, sequence_number, from_agent_code, to_agent_code,
     purpose, transport, payload_mode, payload_safe_view, payload_sha256,
     contains_restricted_fields, sent_at, acknowledged_at)
SELECT format('handoff_ops_%s_%s', lpad(n::text, 3, '0'), sequence),
       format('workflow_ops_%s', lpad(n::text, 3, '0')), sequence,
       from_agent, to_agent, purpose, 'institution_event_bus', 'conventional_readable',
       CASE sequence
           WHEN 1 THEN jsonb_build_object('applicant_ref', format('borrower_app_ops_%s', lpad(n::text, 3, '0')), 'ssn_last4', lpad((2100 + n)::text, 4, '0'), 'credit_pull_consent', 'granted')
           WHEN 2 THEN jsonb_build_object('representative_score', tc.representative_score, 'monthly_debt_cents', tc.combined_monthly_debt_cents, 'bureau_count', 3)
           WHEN 3 THEN jsonb_build_object('qualifying_monthly_cents', inc.qualifying_monthly_cents, 'eligible_assets_cents', aa.eligible_balance_cents, 'source_status', inc.status)
           WHEN 4 THEN jsonb_build_object('appraised_value_cents', ap.appraised_value_cents, 'ltv_bps', lr.calculated_ltv_bps, 'comparable_count', 3)
           WHEN 5 THEN jsonb_build_object('note_rate_bps', pq.note_rate_bps, 'apr_bps', pq.apr_bps, 'rate_sheet_id', pq.rate_sheet_id)
           ELSE jsonb_build_object('ecoa', 'pass', 'fcra', 'pass', 'protected_monitoring_attributes_available', false, 'human_review_required', true)
       END,
       encode(digest(format('ops:%s:handoff:%s', n, sequence), 'sha256'), 'hex'),
       TRUE, timestamptz '2026-08-18 16:00-07' - n * interval '5 hours' + sequence * interval '5 minutes',
       timestamptz '2026-08-18 16:00-07' - n * interval '5 hours' + sequence * interval '5 minutes 260 milliseconds'
FROM cases CROSS JOIN handoff
JOIN apta_credit.tri_merge_credit tc ON tc.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
JOIN apta_core.income_sources inc ON inc.application_id = tc.application_id
JOIN apta_core.asset_accounts aa ON aa.application_id = tc.application_id
JOIN apta_collateral.appraisals ap ON ap.application_id = tc.application_id
JOIN apta_core.loan_requests lr ON lr.application_id = tc.application_id
LEFT JOIN apta_decisioning.pricing_quotes pq ON pq.application_id = tc.application_id
WHERE required_step <= reached_step;

INSERT INTO apta_evidence.execution_records
    (execution_record_id, application_id, workflow_id, sequence_number,
     event_type, actor_ref, safe_payload, payload_sha256,
     previous_record_sha256, record_type, custody_model, created_at)
SELECT replace(h.handoff_id, 'handoff_', 'log_'), wi.application_id, h.workflow_id,
       h.sequence_number, 'agent.handoff.acknowledged', h.from_agent_code,
       jsonb_build_object('handoff_id', h.handoff_id, 'purpose', h.purpose, 'payload_mode', h.payload_mode),
       h.payload_sha256,
       CASE WHEN h.sequence_number = 1 THEN NULL
            ELSE encode(digest(wi.application_id || ':prior-operational-log:' || (h.sequence_number - 1), 'sha256'), 'hex') END,
       'application_log', 'institution_controlled', h.acknowledged_at
FROM apta_agent.agent_handoffs h
JOIN apta_agent.workflow_instances wi USING (workflow_id)
WHERE wi.application_id LIKE 'app_ops_%';

INSERT INTO apta_evidence.protected_handoffs
    (envelope_id, handoff_id, protection_provider, protected_fields,
     plaintext_commitment_sha256, recipient_ref, roundtrip_verified, created_at)
SELECT replace(handoff_id, 'handoff_', 'envelope_'), handoff_id, 'none', '[]'::jsonb,
       payload_sha256, to_agent_code, NULL, sent_at
FROM apta_agent.agent_handoffs
WHERE handoff_id LIKE 'handoff_ops_%';

WITH seed AS (
    SELECT n, lr.application_id, tc.representative_score, lr.calculated_dti_bps,
           lr.calculated_ltv_bps,
           CASE WHEN n BETWEEN 36 AND 55 AND (n % 5 = 0 OR n % 7 = 0) THEN 'decline'
                WHEN n >= 66 THEN 'decline' ELSE 'approve_with_conditions' END AS disposition
    FROM generate_series(36, 73) n
    JOIN apta_core.loan_requests lr ON lr.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
    JOIN apta_credit.tri_merge_credit tc USING (application_id)
)
INSERT INTO apta_decisioning.underwriting_decisions
    (decision_id, application_id, decision_version, disposition, authority_type,
     recommended_by_agent_run_id, decision_summary, policy_version,
     evidence_manifest_sha256, decision_status, decided_at, created_at,
     decision_commitment_sha256, authority_snapshot)
SELECT format('decision_ops_%s_v1', lpad(n::text, 3, '0')), application_id, 1,
       disposition, 'agent_recommendation', format('run_ops_%s_07', lpad(n::text, 3, '0')),
       CASE WHEN disposition = 'decline' THEN
            'Agent recommendation is decline based on specific failed credit, capacity, or collateral rules; human authority is required.'
            ELSE 'Agent recommendation is approve with conditions based on verified capacity, credit, collateral, pricing, and compliance evidence; human authority is required.' END,
       'policy-bundle-2026.08', encode(digest(application_id || ':decision-evidence:v1', 'sha256'), 'hex'),
       'pending_review', NULL, timestamptz '2026-08-18 18:00-07' - n * interval '5 hours',
       'sha256:' || encode(digest(application_id || ':decision:v1', 'sha256'), 'hex'),
       jsonb_build_object('authority_boundary', 'human_underwriter_required', 'agent_final_decision_authority', false)
FROM seed;

WITH final_cases AS (
    SELECT n, a.application_id, d.decision_id AS source_decision_id,
           CASE WHEN n >= 66 THEN 'decline' ELSE 'approve_with_conditions' END AS disposition
    FROM generate_series(56, 73) n
    JOIN apta_core.applications a ON a.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
    JOIN apta_decisioning.underwriting_decisions d ON d.application_id = a.application_id AND d.decision_version = 1
)
INSERT INTO apta_decisioning.underwriting_decisions
    (decision_id, application_id, decision_version, disposition, authority_type,
     decided_by_user_id, decision_summary, policy_version, evidence_manifest_sha256,
     decision_status, decided_at, created_at, supersedes_decision_id,
     decision_commitment_sha256, authority_snapshot)
SELECT format('decision_ops_%s_v2', lpad(n::text, 3, '0')), application_id, 2,
       disposition, 'human_underwriter', 'robert_ellis',
       CASE WHEN disposition = 'decline' THEN
            'Authorized underwriter confirmed the specific adverse-action factors against source evidence and effective policy.'
            ELSE 'Authorized underwriter confirmed eligibility and imposed the documented prior-to-funding conditions.' END,
       'policy-bundle-2026.08', encode(digest(application_id || ':decision-evidence:v2', 'sha256'), 'hex'),
       'final', timestamptz '2026-08-19 08:00-07' - n * interval '5 hours',
       timestamptz '2026-08-19 08:00-07' - n * interval '5 hours', source_decision_id,
       'sha256:' || encode(digest(application_id || ':decision:v2', 'sha256'), 'hex'),
       jsonb_build_object('principal_id', 'robert_ellis', 'role', 'senior_underwriter', 'authority_version', 'mortgage-authority-2026.08', 'assurance_level', 'AAL2')
FROM final_cases;

WITH decisions AS (
    SELECT d.decision_id, d.application_id, d.disposition, a.application_id AS app_id,
           tc.representative_score, lr.calculated_dti_bps, lr.calculated_ltv_bps,
           ap.appraised_value_cents
    FROM apta_decisioning.underwriting_decisions d
    JOIN apta_core.applications a USING (application_id)
    JOIN apta_credit.tri_merge_credit tc USING (application_id)
    JOIN apta_core.loan_requests lr USING (application_id)
    JOIN apta_collateral.appraisals ap USING (application_id)
    WHERE d.application_id LIKE 'app_ops_%'
)
INSERT INTO apta_decisioning.decision_factors
    (decision_id, factor_sequence, factor_code, factor_category,
     factor_description, policy_rule_id, observed_value, threshold_value,
     evidence_refs, adverse_action_reason)
SELECT decision_id, f.sequence, f.code, f.category,
       CASE f.code
           WHEN 'CREDIT_SCORE' THEN 'Representative middle score evaluated against the selected conventional product minimum.'
           WHEN 'TOTAL_DTI' THEN 'Verified monthly obligations evaluated against accepted qualifying income.'
           WHEN 'COLLATERAL_LTV' THEN 'Purchase LTV calculated using the lower of contract price or accepted appraised value.'
           WHEN 'PRICING_APOR' THEN 'APR compared with the date-appropriate APOR and rate-sheet controls.'
           ELSE 'Protected monitoring attributes were isolated from underwriting and pricing inputs.'
       END,
       f.rule_id,
       CASE f.code WHEN 'CREDIT_SCORE' THEN representative_score::text
                   WHEN 'TOTAL_DTI' THEN calculated_dti_bps::text || ' bps'
                   WHEN 'COLLATERAL_LTV' THEN calculated_ltv_bps::text || ' bps'
                   WHEN 'PRICING_APOR' THEN 'calculated in pricing assessment'
                   ELSE 'false' END,
       f.threshold,
       jsonb_build_array(
           CASE f.code WHEN 'CREDIT_SCORE' THEN 'apta_credit.bureau_reports'
                       WHEN 'TOTAL_DTI' THEN 'apta_core.income_sources + apta_core.liabilities'
                       WHEN 'COLLATERAL_LTV' THEN 'apta_collateral.appraisals'
                       WHEN 'PRICING_APOR' THEN 'apta_compliance.pricing_compliance_assessments'
                       ELSE 'apta_compliance.hmda_records firewall' END
       ),
       disposition = 'decline' AND (
           (f.code = 'CREDIT_SCORE' AND representative_score < 660) OR
           (f.code = 'TOTAL_DTI' AND calculated_dti_bps > 5000) OR
           (f.code = 'COLLATERAL_LTV' AND calculated_ltv_bps > 9500)
       )
FROM decisions CROSS JOIN (VALUES
    (1, 'CREDIT_SCORE', 'credit', 'CR-101', '660 minimum'),
    (2, 'TOTAL_DTI', 'capacity', 'CAP-204', '4500 bps standard / 5000 bps exception maximum'),
    (3, 'COLLATERAL_LTV', 'collateral', 'COL-224', '9500 bps maximum for selected matrix'),
    (4, 'PRICING_APOR', 'pricing', 'HPML-102', 'applicable APOR spread threshold'),
    (5, 'PROTECTED_DATA_FIREWALL', 'compliance', 'PRIV-022', 'protected attributes absent from decision payload')
) f(sequence, code, category, rule_id, threshold);

INSERT INTO apta_agent.human_tasks
    (task_id, workflow_id, application_id, task_type, required_role,
     assigned_user_id, task_status, reason, due_at, created_at, claimed_at,
     decided_at, decision_code, rationale_commitment_sha256, expected_decision_version)
SELECT format('human_task_ops_%s', lpad(n::text, 3, '0')),
       format('workflow_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')), 'underwriting_authority',
       CASE WHEN n % 5 = 0 OR n % 7 = 0 OR n >= 66 THEN 'senior_underwriter' ELSE 'underwriter' END,
       'robert_ellis', CASE WHEN n <= 55 THEN CASE WHEN n % 3 = 0 THEN 'claimed' ELSE 'open' END ELSE 'approved' END,
       CASE WHEN n % 5 = 0 OR n % 7 = 0 OR n >= 66 THEN 'Review proposed decline, source evidence, policy citations, and adverse-action reasons.'
            ELSE 'Review agent recommendation, conditions, evidence, and policy findings before final determination.' END,
       timestamptz '2026-08-22 17:00-07' - (n % 5) * interval '4 hours',
       timestamptz '2026-08-18 18:05-07' - n * interval '5 hours',
       CASE WHEN n <= 55 AND n % 3 = 0 THEN timestamptz '2026-08-19 08:30-07' END,
       CASE WHEN n >= 56 THEN timestamptz '2026-08-19 08:00-07' - n * interval '5 hours' END,
       CASE WHEN n >= 66 THEN 'DECLINE' WHEN n >= 56 THEN 'APPROVE_WITH_CONDITIONS' END,
       CASE WHEN n >= 56 THEN encode(digest(format('ops:%s:human-rationale', n), 'sha256'), 'hex') END,
       1
FROM generate_series(36, 73) n;

WITH cases AS (SELECT n FROM generate_series(26, 73) n),
checks(ordinal, check_type, regulation_reference, rule_id) AS (VALUES
    (1, 'ofac', '31 CFR Chapter V', 'BSA-OFAC-010'),
    (2, 'identity', 'Institution identity policy', 'IDENTITY-022'),
    (3, 'ecoa', '12 CFR Part 1002', 'ECOA-DECISION-210'),
    (4, 'fcra', '15 USC 1681 et seq.', 'FCRA-PURPOSE-115'),
    (5, 'fair_lending', 'ECOA / Fair Housing Act', 'FAIR-LENDING-501'),
    (6, 'state_high_cost', '12 CFR 1026.32/.35 + state matrix', 'HPML-102'),
    (7, 'privacy', 'GLBA / institutional privacy policy', 'PRIV-022'),
    (8, 'hmda', '12 CFR Part 1003', 'HMDA-DATA-410')
)
INSERT INTO apta_compliance.compliance_checks
    (compliance_check_id, application_id, check_type, check_status,
     regulation_reference, policy_rule_id, result_summary, blocking,
     performed_by, performed_at, evidence_refs, expires_at)
SELECT format('compliance_ops_%s_%s', lpad(n::text, 3, '0'), ordinal),
       format('app_ops_%s', lpad(n::text, 3, '0')), check_type,
       CASE WHEN n = 69 AND check_type IN ('fair_lending','state_high_cost') THEN 'warning' ELSE 'pass' END,
       regulation_reference, rule_id,
       CASE check_type
           WHEN 'ecoa' THEN 'Specific decision factors and applicant-facing reason candidates trace to facts actually evaluated.'
           WHEN 'fcra' THEN 'Permissible purpose and three-bureau disclosure inputs are present.'
           WHEN 'fair_lending' THEN 'Protected monitoring fields were unavailable to decision and pricing agents; comparator review is available.'
           WHEN 'state_high_cost' THEN 'APR-to-APOR spread and high-cost triggers evaluated using the effective rate sheet and jurisdiction matrix.'
           WHEN 'privacy' THEN 'Decision payload inspection found no HMDA protected monitoring attributes.'
           ELSE 'Synthetic control completed against versioned evidence.' END,
       n = 69 AND check_type = 'state_high_cost', 'compliance_agent',
       timestamptz '2026-08-18 17:40-07' - n * interval '5 hours',
       jsonb_build_array(format('app_ops_%s', lpad(n::text, 3, '0')), rule_id), NULL
FROM cases CROSS JOIN checks;

WITH seed AS (
    SELECT n, q.quote_id, q.application_id, q.apr_bps,
           CASE WHEN n % 6 IN (1,2,0) THEN 250 ELSE 150 END AS hpml_threshold_bps,
           560 + (n % 3) * 5 AS apor_bps
    FROM generate_series(26, 73) n
    JOIN apta_decisioning.pricing_quotes q ON q.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
)
INSERT INTO apta_compliance.pricing_compliance_assessments
    (assessment_id, application_id, quote_id, apor_bps, apor_as_of, apor_source,
     apor_spread_bps, hpml_threshold_bps, hpml_status, hoepa_status,
     comparator_population_ref, comparator_median_rate_bps, comparator_delta_bps,
     state_review_status, calculation_version, assessment_commitment_sha256, assessed_at)
SELECT format('pricing_assessment_ops_%s', lpad(n::text, 3, '0')), application_id, quote_id,
       apor_bps, date '2026-08-18', 'Synthetic APOR fixture modeled on CFPB/FFIEC weekly table format',
       apr_bps - apor_bps, hpml_threshold_bps,
       CASE WHEN apr_bps - apor_bps >= hpml_threshold_bps THEN 'hpml' ELSE 'not_hpml' END,
       CASE WHEN apr_bps - apor_bps >= 650 THEN 'manual_review' ELSE 'not_high_cost' END,
       format('cohort-%s-%s-2026q3', lower((ARRAY['west','west','central','southeast','southeast','northeast'])[1 + ((n - 1) % 6)]), CASE WHEN n % 6 IN (1,2,0) THEN 'high-balance' ELSE 'conforming' END),
       625 + (n % 5) * 12, (610 + (n % 7) * 25) - (625 + (n % 5) * 12),
       CASE WHEN n = 69 THEN 'manual_review' ELSE 'pass' END,
       'pricing-compliance-rust-2026.08', encode(digest(format('ops:%s:pricing-assessment', n), 'sha256'), 'hex'),
       timestamptz '2026-08-18 17:42-07' - n * interval '5 hours'
FROM seed;

WITH processed AS (SELECT n FROM generate_series(26, 73) n),
retrieval(ordinal, agent_code, query_text, policy_section_id, relevance_bps) AS (VALUES
    (1, 'credit_agent', 'What representative credit score rule applies to this conventional mortgage?', 'section_credit_score', 9940),
    (2, 'income_agent', 'What verified capacity and debt-to-income requirements apply?', 'section_atr_factors', 9820),
    (3, 'pricing_agent', 'How must APR be compared with APOR for this first-lien transaction?', 'section_hpml_spread', 9890),
    (4, 'compliance_agent', 'What evidence is required for specific adverse-action reasons and comparative review?', 'section_ecoa_specific_reasons', 9960),
    (5, 'compliance_agent', 'How are similarly situated applicants compared for fair-lending review?', 'section_fair_comparator', 9780),
    (6, 'decision_agent', 'Which protected monitoring attributes are excluded from the decision payload?', 'section_privacy_isolation', 9910)
)
INSERT INTO apta_compliance.policy_retrievals
    (retrieval_id, application_id, agent_code, query_text, policy_section_id,
     rank, relevance_bps, retrieval_engine_version, query_commitment_sha256,
     result_commitment_sha256, retrieved_at)
SELECT format('retrieval_ops_%s_%s', lpad(n::text, 3, '0'), ordinal),
       format('app_ops_%s', lpad(n::text, 3, '0')), agent_code, query_text,
       policy_section_id, 1, relevance_bps, 'apta-policy-retrieval-rust-2026.08',
       encode(digest(format('ops:%s:retrieval:%s:query', n, ordinal), 'sha256'), 'hex'),
       encode(digest(format('ops:%s:retrieval:%s:result', n, ordinal), 'sha256'), 'hex'),
       timestamptz '2026-08-18 17:30-07' - n * interval '5 hours' + ordinal * interval '45 seconds'
FROM processed CROSS JOIN retrieval;

INSERT INTO apta_compliance.hmda_records
    (application_id, action_taken_code, action_taken_date, loan_purpose_code,
     occupancy_code, property_type_code, loan_amount_cents, census_tract,
     ethnicity_reported, race_reported, sex_reported, age, income_thousands,
     denial_reasons, reporting_year, validation_status)
SELECT a.application_id,
       CASE WHEN n >= 66 THEN 3 WHEN n >= 56 THEN 1 ELSE 2 END,
       date '2026-08-19', 1, 1, 1, lr.loan_amount_cents,
       format('%011s', 60000000000 + n),
       (ARRAY['Not Hispanic or Latino','Hispanic or Latino','Information not provided'])[1 + ((n - 1) % 3)],
       (ARRAY['Asian','White','Black or African American','Information not provided'])[1 + ((n - 1) % 4)],
       (ARRAY['Female','Male','Information not provided'])[1 + ((n - 1) % 3)],
       28 + n % 35, (inc.qualifying_monthly_cents * 12 / 100000)::integer,
       CASE WHEN n >= 66 THEN jsonb_build_array(
           CASE WHEN tc.representative_score < 660 THEN 'CREDIT_HISTORY'
                WHEN lr.calculated_dti_bps > 5000 THEN 'EXCESSIVE_OBLIGATIONS'
                ELSE 'INADEQUATE_COLLATERAL' END
       ) ELSE '[]'::jsonb END,
       2026, 'valid'
FROM generate_series(1, 73) n
JOIN apta_core.applications a ON a.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
JOIN apta_core.loan_requests lr USING (application_id)
JOIN apta_core.income_sources inc USING (application_id)
JOIN apta_credit.tri_merge_credit tc USING (application_id);

WITH review_cases AS (
    SELECT n FROM generate_series(36, 73) n
    WHERE n % 5 = 0 OR n % 7 = 0 OR n >= 66
)
INSERT INTO apta_compliance.fair_lending_reviews
    (review_id, application_id, trigger_type, protected_class_data_used_in_decision,
     comparator_population_ref, pricing_delta_bps, matched_policy_result,
     review_status, reviewed_by_user_id, agent_decision_reproducible,
     evidence_chain_status, conclusion, opened_at, closed_at)
SELECT format('fair_lending_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       CASE WHEN n >= 66 THEN 'decline_complaint' ELSE 'portfolio_monitoring' END,
       FALSE, format('matched-cohort-ops-%s-v1', n),
       CASE WHEN n % 3 = 0 THEN 25 ELSE 0 END,
       'Decision and pricing reproduce from credit, capacity, collateral, product, and rate-sheet facts recorded outside the protected monitoring dataset.',
       CASE WHEN n IN (67,69,72) THEN 'open' ELSE 'cleared' END,
       'ada_brooks', TRUE, 'conventional_logs',
       CASE WHEN n IN (67,69,72) THEN 'Comparator and policy review is in progress. Institution-controlled logs support replay but are not independently finalized.'
            ELSE 'Matched-file analysis found the outcome explained by consistently applied, non-protected policy factors. Conventional logs remain institution-custodied evidence.' END,
       timestamptz '2026-08-19 09:00-07' - n * interval '3 hours',
       CASE WHEN n IN (67,69,72) THEN NULL ELSE timestamptz '2026-08-20 11:00-07' END
FROM review_cases;

INSERT INTO apta_compliance.fair_lending_comparators
    (comparator_id, review_id, subject_application_id, comparator_application_id,
     match_score_bps, legitimate_factor_differences, outcome_difference_explained,
     comparison_summary, analysis_version, created_at)
SELECT format('comparator_ops_%s_%s', lpad(subject_n::text, 3, '0'), ordinal),
       format('fair_lending_ops_%s', lpad(subject_n::text, 3, '0')),
       format('app_ops_%s', lpad(subject_n::text, 3, '0')),
       format('app_ops_%s', lpad((56 + ((subject_n + ordinal) % 10))::text, 3, '0')),
       9300 - ordinal * 180,
       jsonb_build_object(
           'representative_score_delta', CASE WHEN subject_n IN (66,68,70,72) THEN 'comparator met the 660 minimum' ELSE 'within same policy band' END,
           'dti_delta', CASE WHEN subject_n IN (67,71,73) THEN 'comparator remained within capacity maximum' ELSE 'within tolerance' END,
           'ltv_delta', CASE WHEN subject_n = 69 THEN 'comparator collateral supported product maximum' ELSE 'within tolerance' END,
           'rate_sheet', 'same effective rate sheet'
       ), TRUE,
       'The matched approval used the same product and effective policy. The observed outcome difference is attributable to documented credit, capacity, or collateral facts rather than protected monitoring attributes.',
       'matched-file-rust-2026.08', timestamptz '2026-08-20 10:00-07'
FROM (VALUES (66),(67),(68),(69),(70),(71),(72),(73)) s(subject_n)
CROSS JOIN (VALUES (1),(2),(3)) c(ordinal)
JOIN apta_compliance.fair_lending_reviews fl
  ON fl.review_id = format('fair_lending_ops_%s', lpad(subject_n::text, 3, '0'));

INSERT INTO apta_compliance.applicant_complaints
    (complaint_id, application_id, complaint_type, allegation_summary,
     received_at, channel, investigation_status, assigned_compliance_user_id,
     response_due_at, conclusion, closed_at)
VALUES
    ('complaint_ops_067', 'app_ops_067', 'unfair_decline',
     'Applicant alleges the decline was inconsistent with treatment of similarly situated borrowers and requests the specific evidence and policy basis.',
     '2026-08-20 09:18-07', 'consumer_response_portal', 'in_review', 'ada_brooks', '2026-09-04 17:00-07', NULL, NULL),
    ('complaint_ops_069', 'app_ops_069', 'appraisal_bias',
     'Applicant disputes the accepted valuation and alleges that the collateral decision relied on inappropriate comparable properties.',
     '2026-08-20 10:42-07', 'branch_escalation', 'in_review', 'ada_brooks', '2026-09-04 17:00-07', NULL, NULL),
    ('complaint_ops_072', 'app_ops_072', 'adverse_action_accuracy',
     'Applicant requests verification that the stated credit-history reason exactly reflects the factors used by the automated workflow.',
     '2026-08-20 11:07-07', 'consumer_response_portal', 'open', 'ada_brooks', '2026-09-04 17:00-07', NULL, NULL);

INSERT INTO apta_compliance.adverse_action_notices
    (notice_id, application_id, decision_id, notice_status, principal_reasons,
     credit_score_disclosure, cra_contact_snapshot, generated_at, approved_at,
     delivered_at, delivery_channel, delivery_receipt_ref)
SELECT format('notice_ops_%s', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')),
       format('decision_ops_%s_v2', lpad(n::text, 3, '0')), 'delivered',
       jsonb_build_array(jsonb_build_object(
           'reason_code', CASE WHEN tc.representative_score < 660 THEN 'CREDIT_HISTORY'
                               WHEN lr.calculated_dti_bps > 5000 THEN 'EXCESSIVE_OBLIGATIONS'
                               ELSE 'INADEQUATE_COLLATERAL' END,
           'customer_text', CASE WHEN tc.representative_score < 660 THEN 'Your credit history did not meet the requirements for the mortgage product requested.'
                                 WHEN lr.calculated_dti_bps > 5000 THEN 'Your current monthly obligations were too high in relation to verified income.'
                                 ELSE 'The property value did not support the requested loan amount under the selected product.' END,
           'source_factor', CASE WHEN tc.representative_score < 660 THEN 'CREDIT_SCORE'
                                 WHEN lr.calculated_dti_bps > 5000 THEN 'TOTAL_DTI'
                                 ELSE 'COLLATERAL_LTV' END
       )),
       jsonb_build_object('representative_score', tc.representative_score, 'score_model', 'FICO Classic', 'key_factors', jsonb_build_array('payment history', 'revolving utilization')),
       jsonb_build_array(
           jsonb_build_object('bureau', 'Experian', 'report_reference', format('EXP-SYN-%s', lpad(n::text, 6, '0'))),
           jsonb_build_object('bureau', 'Equifax', 'report_reference', format('EQU-SYN-%s', lpad(n::text, 6, '0'))),
           jsonb_build_object('bureau', 'TransUnion', 'report_reference', format('TRA-SYN-%s', lpad(n::text, 6, '0')))
       ),
       timestamptz '2026-08-19 08:10-07' - n * interval '5 hours',
       timestamptz '2026-08-19 08:30-07' - n * interval '5 hours',
       timestamptz '2026-08-19 09:00-07' - n * interval '5 hours',
       'secure_borrower_portal', format('institution-delivery-log-ops-%s', n)
FROM generate_series(66, 73) n
JOIN apta_credit.tri_merge_credit tc ON tc.application_id = format('app_ops_%s', lpad(n::text, 3, '0'))
JOIN apta_core.loan_requests lr ON lr.application_id = tc.application_id;

INSERT INTO apta_evidence.evidence_manifests
    (manifest_id, application_id, manifest_version, manifest_sha256,
     item_count, created_by, created_at, frozen)
SELECT format('manifest_app_ops_%s_v1', lpad(n::text, 3, '0')),
       format('app_ops_%s', lpad(n::text, 3, '0')), 1,
       encode(digest(format('app_ops_%s:manifest:v1', lpad(n::text, 3, '0')), 'sha256'), 'hex'),
       CASE WHEN n <= 25 THEN 5 ELSE 11 END, 'apta_service',
       timestamptz '2026-08-18 17:50-07' - n * interval '5 hours', n >= 36
FROM generate_series(1, 73) n;

CREATE OR REPLACE VIEW apta_demo.operational_queue AS
SELECT
    a.application_id,
    a.loan_number,
    concat(p.first_name, ' ', p.last_name) AS borrower_name,
    pr.city,
    pr.state_code,
    concat(left(pr.line1, greatest(length(pr.line1) - 4, 1)), '••••') AS property_address_masked,
    lr.loan_amount_cents,
    tc.representative_score,
    lr.calculated_dti_bps,
    lr.calculated_ltv_bps,
    pq.note_rate_bps,
    a.workflow_stage,
    a.application_status,
    a.risk_tier,
    su.display_name AS assigned_owner,
    wi.workflow_status,
    latest_decision.disposition AS proposed_disposition,
    latest_decision.decision_status,
    CASE
        WHEN a.application_status = 'declined' THEN 'final_declined'
        WHEN a.application_status = 'approved' THEN 'final_approved'
        WHEN latest_decision.decision_status IN ('pending_review', 'proposed') THEN 'human_review'
        WHEN wi.workflow_status = 'queued' THEN 'unprocessed'
        WHEN wi.workflow_status = 'running' THEN 'processing'
        ELSE 'processing'
    END AS queue_category,
    (SELECT count(*) FROM apta_agent.human_tasks ht
     WHERE ht.application_id = a.application_id AND ht.task_status IN ('open','claimed','escalated')) AS open_human_tasks,
    (SELECT count(*) FROM apta_decisioning.conditions c
     WHERE c.application_id = a.application_id AND c.condition_status NOT IN ('cleared','waived')) AS open_conditions,
    (SELECT count(*) FROM apta_compliance.compliance_checks cc
     WHERE cc.application_id = a.application_id AND cc.check_status IN ('warning','fail')) AS compliance_flags,
    (SELECT min(ht.due_at) FROM apta_agent.human_tasks ht
     WHERE ht.application_id = a.application_id AND ht.task_status IN ('open','claimed','escalated')) AS due_at,
    EXISTS (
        SELECT 1 FROM apta_compliance.fair_lending_reviews fl
        WHERE fl.application_id = a.application_id AND fl.review_status IN ('open','escalated','remediation')
    ) AS compliance_review_open,
    greatest(0, floor(extract(epoch FROM (timestamptz '2026-08-20 12:00-07' - a.stage_entered_at)) / 3600))::bigint AS stage_age_hours
FROM apta_core.applications a
JOIN apta_core.application_parties party ON party.application_id = a.application_id AND party.is_primary
JOIN apta_core.applicants p ON p.applicant_id = party.applicant_id
JOIN apta_core.properties pr ON pr.application_id = a.application_id
JOIN apta_core.loan_requests lr ON lr.application_id = a.application_id
JOIN apta_core.staff_users su ON su.user_id = a.assigned_owner_id
LEFT JOIN apta_credit.tri_merge_credit tc
  ON tc.application_id = a.application_id AND tc.applicant_id = party.applicant_id
LEFT JOIN apta_agent.workflow_instances wi ON wi.application_id = a.application_id
LEFT JOIN LATERAL (
    SELECT d.disposition, d.decision_status
    FROM apta_decisioning.underwriting_decisions d
    WHERE d.application_id = a.application_id
    ORDER BY d.decision_version DESC LIMIT 1
) latest_decision ON TRUE
LEFT JOIN LATERAL (
    SELECT q.note_rate_bps FROM apta_decisioning.pricing_quotes q
    WHERE q.application_id = a.application_id ORDER BY q.generated_at DESC LIMIT 1
) pq ON TRUE;

COMMENT ON VIEW apta_demo.operational_queue IS
    'Database-derived work queue projection for Apta loan officers, underwriters, and compliance reviewers.';
