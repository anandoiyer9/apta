-- Apta's local demonstration portfolio is deterministic and wholly synthetic.
-- The records are intentionally realistic enough to exercise mortgage operations,
-- but no row represents a real applicant, tradeline, property, or credit decision.

INSERT INTO apta_core.staff_users
    (user_id, employee_number, display_name, role_code, team_name, branch_code)
VALUES
    ('robert_ellis', 'APT10087', 'Robert Ellis', 'senior_underwriter', 'West Retail · Pod 4', 'SFO-014'),
    ('nina_patel', 'APT10214', 'Nina Patel', 'closing_specialist', 'Central Retail · Pod 2', 'DAL-022'),
    ('luis_romero', 'APT10306', 'Luis Romero', 'processor', 'Southeast Retail · Pod 7', 'MIA-017'),
    ('maya_chen', 'APT10432', 'Maya Chen', 'loan_officer', 'Northeast Retail · Pod 3', 'NYC-031'),
    ('qc_west', 'APT10641', 'QC West', 'qc_analyst', 'Southeast QC · Team 1', 'TPA-009'),
    ('ada_brooks', 'APT10712', 'Ada Brooks', 'compliance_officer', 'Enterprise Fair Lending', 'HQ-001'),
    ('apta_service', 'APT90001', 'Apta Orchestration Service', 'system_service', 'Mortgage Technology', 'SYS-001');

INSERT INTO apta_core.applicants
    (applicant_id, first_name, last_name, date_of_birth, citizenship_status,
     marital_status, dependents_count, ssn_token, ssn_last4, email, phone)
VALUES
    ('borrower_app_demo_001', 'Meera', 'Shah', '1984-03-18', 'us_citizen', 'married', 1, 'tok_ssn_apta_001', '4821', 'meera.shah@borrower.example', '+1-415-555-0148'),
    ('borrower_app_demo_002', 'Daniel', 'Kim', '1987-11-02', 'us_citizen', 'married', 2, 'tok_ssn_apta_002', '1037', 'daniel.kim@borrower.example', '+1-214-555-0182'),
    ('borrower_app_demo_003', 'Avery', 'Morgan', '1979-06-24', 'us_citizen', 'unmarried', 0, 'tok_ssn_apta_003', '7744', 'avery.morgan@borrower.example', '+1-305-555-0129'),
    ('borrower_app_demo_004', 'Priya', 'Nair', '1990-09-12', 'permanent_resident', 'unmarried', 0, 'tok_ssn_apta_004', '9158', 'priya.nair@borrower.example', '+1-718-555-0166'),
    ('borrower_app_demo_005', 'Jordan', 'Lee', '1982-01-29', 'us_citizen', 'married', 2, 'tok_ssn_apta_005', '6612', 'jordan.lee@borrower.example', '+1-813-555-0194'),
    ('borrower_app_demo_006', 'Elena', 'Garcia', '1985-07-07', 'us_citizen', 'married', 1, 'tok_ssn_apta_006', '3049', 'elena.garcia@borrower.example', '+1-408-555-0117');

INSERT INTO apta_core.applicant_addresses
    (address_id, applicant_id, address_type, line1, city, state_code, postal_code, occupancy_start)
VALUES
    ('addr_001', 'borrower_app_demo_001', 'current', '742 Presidio Vista Way', 'San Francisco', 'CA', '94118', '2021-05-01'),
    ('addr_002', 'borrower_app_demo_002', 'current', '4816 Mockingbird Terrace', 'Dallas', 'TX', '75205', '2020-02-01'),
    ('addr_003', 'borrower_app_demo_003', 'current', '1187 Brickell Harbor Lane', 'Miami', 'FL', '33131', '2018-08-01'),
    ('addr_004', 'borrower_app_demo_004', 'current', '528 Dean Street', 'Brooklyn', 'NY', '11217', '2022-09-01'),
    ('addr_005', 'borrower_app_demo_005', 'current', '2041 Palma Ceia Court', 'Tampa', 'FL', '33629', '2019-03-01'),
    ('addr_006', 'borrower_app_demo_006', 'current', '1568 Willow Glen Place', 'San Jose', 'CA', '95125', '2017-11-01');

INSERT INTO apta_core.applications
    (application_id, loan_number, application_channel, loan_purpose,
     application_status, workflow_stage, stage_entered_at, submitted_at, received_at,
     assigned_owner_id, assigned_team, branch_code, risk_tier, campaign_code)
VALUES
    ('app_demo_001', 'APT-10428', 'digital', 'purchase', 'active', 'decision_review', '2026-07-29 09:42-07', '2026-07-18 14:06-07', '2026-07-18 13:58-07', 'robert_ellis', 'West Retail · Pod 4', 'SFO-014', 'elevated', 'WEST-HB-26Q3'),
    ('app_demo_002', 'APT-10431', 'branch', 'purchase', 'approved', 'clear_to_close', '2026-07-31 08:20-05', '2026-07-11 10:42-05', '2026-07-11 10:34-05', 'nina_patel', 'Central Retail · Pod 2', 'DAL-022', 'low', 'CENTRAL-PURCHASE'),
    ('app_demo_003', 'APT-10419', 'retail', 'purchase', 'active', 'verification', '2026-07-30 11:14-04', '2026-07-09 16:18-04', '2026-07-09 16:11-04', 'luis_romero', 'Southeast Retail · Pod 7', 'MIA-017', 'moderate', 'SE-CONDO-26'),
    ('app_demo_004', 'APT-10436', 'digital', 'purchase', 'active', 'disclosures', '2026-08-03 09:05-04', '2026-08-03 08:51-04', '2026-08-03 08:43-04', 'maya_chen', 'Northeast Retail · Pod 3', 'NYC-031', 'elevated', 'NE-DIGITAL-26'),
    ('app_demo_005', 'APT-10407', 'retail', 'purchase', 'funded', 'post_close_qc', '2026-07-28 07:40-04', '2026-06-20 12:22-04', '2026-06-20 12:16-04', 'qc_west', 'Southeast QC · Team 1', 'TPA-009', 'moderate', 'SE-PURCHASE-26'),
    ('app_demo_006', 'APT-10439', 'digital', 'purchase', 'active', 'underwriting', '2026-08-01 13:27-07', '2026-07-21 15:33-07', '2026-07-21 15:26-07', 'robert_ellis', 'West Retail · Pod 4', 'SJC-018', 'low', 'WEST-HB-26Q3');

INSERT INTO apta_core.application_parties
    (application_id, applicant_id, party_role, is_primary, ownership_percentage)
SELECT application_id, 'borrower_' || application_id, 'primary_borrower', TRUE, 100.00
FROM apta_core.applications;

INSERT INTO apta_core.consents
    (consent_id, application_id, applicant_id, consent_type, consent_status,
     granted_at, expires_at, channel, disclosure_version, electronic_signature_ref, ip_address_hash)
SELECT
    'consent_' || right(a.application_id, 3) || '_' || c.ordinal,
    a.application_id,
    'borrower_' || a.application_id,
    c.consent_type,
    'granted',
    a.submitted_at - interval '15 minutes',
    CASE WHEN c.consent_type = 'credit_pull' THEN a.submitted_at + interval '90 days' END,
    a.application_channel,
    'consent-2026.2',
    'esign_' || a.application_id || '_' || c.ordinal,
    encode(digest(a.application_id || ':synthetic-ip', 'sha256'), 'hex')
FROM apta_core.applications a
CROSS JOIN (VALUES
    (1, 'credit_pull'),
    (2, 'electronic_disclosures'),
    (3, 'income_verification'),
    (4, 'employment_verification'),
    (5, 'asset_verification')
) AS c(ordinal, consent_type);

INSERT INTO apta_core.properties
    (property_id, application_id, line1, city, state_code, postal_code, county_name,
     census_tract, property_type, occupancy_type, units, bedrooms, bathrooms,
     living_area_sqft, year_built, monthly_hoa_cents, contract_price_cents,
     borrower_estimated_value_cents, latitude, longitude)
VALUES
    ('property_001', 'app_demo_001', '2847 Presidio Crest Avenue', 'San Francisco', 'CA', '94118', 'San Francisco County', '06075045102', 'single_family', 'primary_residence', 1, 4, 3.0, 2280, 1926, 0, 158000000, 158000000, 37.782910, -122.459120),
    ('property_002', 'app_demo_002', '6124 Palo Verde Drive', 'Dallas', 'TX', '75230', 'Dallas County', '48113008001', 'single_family', 'primary_residence', 1, 4, 3.0, 2642, 2017, 0, 65500000, 65500000, 32.905410, -96.793710),
    ('property_003', 'app_demo_003', '2901 Biscayne Bay Drive Unit 1806', 'Miami', 'FL', '33137', 'Miami-Dade County', '12086002712', 'condominium', 'primary_residence', 1, 2, 2.0, 1438, 2009, 128400, 75500000, 75500000, 25.804720, -80.188540),
    ('property_004', 'app_demo_004', '382 Bergen Street Unit 5B', 'Brooklyn', 'NY', '11217', 'Kings County', '36047012901', 'condominium', 'primary_residence', 1, 2, 2.0, 1192, 2018, 103600, 130000000, 130000000, 40.683610, -73.979910),
    ('property_005', 'app_demo_005', '1428 Bayshore Vista Lane', 'Tampa', 'FL', '33629', 'Hillsborough County', '12057005701', 'single_family', 'primary_residence', 1, 4, 3.0, 2718, 2008, 0, 73000000, 73000000, 27.921730, -82.505880),
    ('property_006', 'app_demo_006', '868 Orchard Crest Avenue', 'San Jose', 'CA', '95125', 'Santa Clara County', '06085502704', 'townhome', 'primary_residence', 1, 3, 2.5, 1612, 2016, 42800, 134000000, 134000000, 37.296180, -121.896420);

INSERT INTO apta_core.loan_requests
    (loan_id, application_id, product_code, loan_amount_cents, down_payment_cents,
     term_months, amortization_type, agency, requested_rate_bps, locked_rate_bps,
     apr_bps, points_bps, rate_lock_status, rate_lock_expires_at, calculated_ltv_bps,
     calculated_dti_bps, calculated_housing_ratio_bps, verified_reserves_months,
     cash_to_close_cents)
VALUES
    ('loan_001', 'app_demo_001', 'CONF-HB-30FX', 114500000, 43500000, 360, 'fixed', 'Fannie Mae', 675, 675, 689, 25, 'locked', '2026-08-14 17:00-07', 7533, 4080, 2970, 11.4, 47280000),
    ('loan_002', 'app_demo_002', 'CONF-30FX', 51500000, 14000000, 360, 'fixed', 'Freddie Mac', 638, 638, 649, 25, 'locked', '2026-08-07 17:00-05', 7779, 3460, 2640, 7.1, 15620000),
    ('loan_003', 'app_demo_003', 'CONF-CONDO-30FX', 60400000, 15100000, 360, 'fixed', 'Fannie Mae', 650, 650, 666, 25, 'locked', '2026-08-19 17:00-04', 7947, 4310, 3220, 9.6, 16940000),
    ('loan_004', 'app_demo_004', 'CONF-HB-CONDO-30FX', 97500000, 32500000, 360, 'fixed', 'Fannie Mae', 663, NULL, NULL, 0, 'floating', NULL, 7500, 3840, 2860, 20.7, 34480000),
    ('loan_005', 'app_demo_005', 'CONF-30FX', 58400000, 14600000, 360, 'fixed', 'Freddie Mac', 663, 663, 678, 25, 'funded', '2026-07-25 17:00-04', 7913, 3780, 2910, 6.8, 15890000),
    ('loan_006', 'app_demo_006', 'CONF-HB-30FX', 99500000, 34500000, 360, 'fixed', 'Fannie Mae', 625, 625, 637, 25, 'locked', '2026-08-15 17:00-07', 7316, 3690, 2710, 14.8, 36760000);

INSERT INTO apta_core.employment_records
    (employment_id, application_id, applicant_id, employer_name, employer_phone,
     position_title, employment_type, start_date, verification_status,
     verification_method, verified_at)
VALUES
    ('employment_001', 'app_demo_001', 'borrower_app_demo_001', 'Northstar Cloud Systems', '+1-650-555-0120', 'Vice President, Product', 'salaried', '2019-02-11', 'verified', 'The Work Number', '2026-07-24 10:12-07'),
    ('employment_002', 'app_demo_002', 'borrower_app_demo_002', 'Trinity Infrastructure Partners', '+1-214-555-0133', 'Engineering Director', 'salaried', '2021-11-08', 'verified', 'written VOE', '2026-07-22 09:20-05'),
    ('employment_003', 'app_demo_003', 'borrower_app_demo_003', 'Morgan Design Studio LLC', '+1-305-555-0157', 'Managing Member', 'self_employed', '2020-10-01', 'exception', 'CPA letter and tax transcript', '2026-07-29 14:31-04'),
    ('employment_004', 'app_demo_004', 'borrower_app_demo_004', 'Harborline Analytics', '+1-212-555-0175', 'Principal Data Scientist', 'salaried', '2022-01-17', 'pending', 'The Work Number', NULL),
    ('employment_005', 'app_demo_005', 'borrower_app_demo_005', 'Suncoast Medical Group', '+1-813-555-0108', 'Clinical Operations Director', 'salaried', '2019-06-03', 'verified', 'written VOE', '2026-07-09 11:04-04'),
    ('employment_006', 'app_demo_006', 'borrower_app_demo_006', 'Sierra Semiconductor Labs', '+1-408-555-0190', 'Senior Finance Director', 'salaried', '2018-04-16', 'verified', 'The Work Number', '2026-07-30 13:38-07');

INSERT INTO apta_core.income_sources
    (income_id, application_id, applicant_id, employment_id, income_type,
     gross_monthly_cents, qualifying_monthly_cents, months_history,
     calculation_method, status, evidence_manifest_ref, calculated_at)
VALUES
    ('income_001_base', 'app_demo_001', 'borrower_app_demo_001', 'employment_001', 'base_salary', 2708300, 2708300, 89, 'current base salary / 12', 'accepted', 'manifest_app_demo_001_v1', '2026-07-29 09:12-07'),
    ('income_001_rsu', 'app_demo_001', 'borrower_app_demo_001', 'employment_001', 'bonus', 416700, 0, 17, 'restricted stock vesting history below 24-month policy minimum', 'excluded', 'manifest_app_demo_001_v1', '2026-07-29 09:12-07'),
    ('income_002_base', 'app_demo_002', 'borrower_app_demo_002', 'employment_002', 'base_salary', 1392000, 1392000, 56, 'current base salary / 12', 'accepted', 'manifest_app_demo_002_v1', '2026-07-23 10:00-05'),
    ('income_003_self', 'app_demo_003', 'borrower_app_demo_003', 'employment_003', 'self_employment', 2014000, 1846000, 69, '24-month cash-flow analysis with declining-income adjustment', 'needs_review', 'manifest_app_demo_003_v1', '2026-07-30 11:02-04'),
    ('income_004_base', 'app_demo_004', 'borrower_app_demo_004', 'employment_004', 'base_salary', 2475000, 2475000, 43, 'current base salary / 12', 'pending', 'manifest_app_demo_004_v1', '2026-08-03 09:03-04'),
    ('income_005_base', 'app_demo_005', 'borrower_app_demo_005', 'employment_005', 'base_salary', 1568000, 1568000, 85, 'current base salary / 12', 'accepted', 'manifest_app_demo_005_v1', '2026-07-10 09:15-04'),
    ('income_006_base', 'app_demo_006', 'borrower_app_demo_006', 'employment_006', 'base_salary', 2542000, 2542000, 99, 'current base salary / 12', 'accepted', 'manifest_app_demo_006_v1', '2026-07-30 13:40-07');

WITH asset_seed(application_id, checking_cents, reserves_cents) AS (VALUES
    ('app_demo_001', 18442000::bigint, 35680000::bigint),
    ('app_demo_002', 9810000, 9641000),
    ('app_demo_003', 21370000, 18824000),
    ('app_demo_004', 17490000, 51288000),
    ('app_demo_005', 12160000, 12422000),
    ('app_demo_006', 29130000, 38260000)
)
INSERT INTO apta_core.asset_accounts
    (asset_id, application_id, applicant_id, institution_name, account_type,
     account_token, current_balance_cents, eligible_balance_cents,
     verification_status, as_of_date, large_deposit_review)
SELECT 'asset_' || right(application_id, 3) || '_checking', application_id,
       'borrower_' || application_id, 'First Meridian Bank', 'checking',
       'tok_acct_' || right(application_id, 3) || '_01', checking_cents,
       checking_cents, 'verified', date '2026-07-28', FALSE
FROM asset_seed
UNION ALL
SELECT 'asset_' || right(application_id, 3) || '_brokerage', application_id,
       'borrower_' || application_id, 'Crescent Brokerage', 'brokerage',
       'tok_acct_' || right(application_id, 3) || '_02', reserves_cents,
       reserves_cents, CASE WHEN application_id = 'app_demo_004' THEN 'pending' ELSE 'verified' END,
       date '2026-07-28', application_id = 'app_demo_003'
FROM asset_seed;

WITH debt_seed(application_id, revolving_cents, installment_cents) AS (VALUES
    ('app_demo_001', 142000::bigint, 276000::bigint),
    ('app_demo_002', 68000, 187000),
    ('app_demo_003', 214000, 329000),
    ('app_demo_004', 104000, 246000),
    ('app_demo_005', 196000, 308000),
    ('app_demo_006', 79000, 218000)
)
INSERT INTO apta_core.liabilities
    (liability_id, application_id, applicant_id, creditor_name, liability_type,
     account_token, unpaid_balance_cents, monthly_payment_cents, remaining_months,
     source_bureau)
SELECT 'liability_' || right(application_id, 3) || '_revolving', application_id,
       'borrower_' || application_id, 'National Card Services', 'revolving',
       'tok_trade_' || right(application_id, 3) || '_rv', revolving_cents * 18,
       revolving_cents, NULL, 'tri_merge'
FROM debt_seed
UNION ALL
SELECT 'liability_' || right(application_id, 3) || '_installment', application_id,
       'borrower_' || application_id, 'Auto Finance Cooperative', 'installment',
       'tok_trade_' || right(application_id, 3) || '_in', installment_cents * 24,
       installment_cents, 24, 'tri_merge'
FROM debt_seed;

INSERT INTO apta_decisioning.product_catalog
    (product_code, product_name, agency, term_months, amortization_type,
     min_credit_score, max_ltv_bps, max_dti_bps, min_loan_cents, max_loan_cents,
     occupancy_rules, effective_from, policy_version)
VALUES
    ('CONF-30FX', 'Conventional Conforming 30-Year Fixed', 'Fannie Mae / Freddie Mac', 360, 'fixed', 620, 9700, 5000, 5000000, 83275000, '{"primary_residence":true,"second_home":true,"investment":true}', '2026-01-01', 'credit-policy-2026.3'),
    ('CONF-CONDO-30FX', 'Conventional Condominium 30-Year Fixed', 'Fannie Mae', 360, 'fixed', 620, 9500, 5000, 5000000, 83275000, '{"primary_residence":true,"project_review_required":true}', '2026-01-01', 'credit-policy-2026.3'),
    ('CONF-HB-30FX', 'Conventional High-Balance 30-Year Fixed', 'Fannie Mae', 360, 'fixed', 680, 9000, 4500, 83275001, 120975000, '{"primary_residence":true,"second_home":true}', '2026-01-01', 'credit-policy-2026.3'),
    ('CONF-HB-CONDO-30FX', 'Conventional High-Balance Condominium 30-Year Fixed', 'Fannie Mae', 360, 'fixed', 700, 8500, 4500, 83275001, 120975000, '{"primary_residence":true,"project_review_required":true}', '2026-01-01', 'credit-policy-2026.3');

WITH scores(application_id, ex, eq, tu, debt, accounts, utilization, inquiries, lates) AS (VALUES
    ('app_demo_001', 783, 776, 781, 418000::bigint, 18, 1240, 1, 0),
    ('app_demo_002', 768, 761, 764, 255000, 16, 1810, 1, 0),
    ('app_demo_003', 742, 734, 738, 543000, 21, 2940, 3, 0),
    ('app_demo_004', 756, 748, 752, 350000, 14, 2160, 1, 0),
    ('app_demo_005', 731, 722, 726, 504000, 24, 3470, 2, 1),
    ('app_demo_006', 796, 788, 792, 297000, 19, 980, 0, 0)
)
INSERT INTO apta_credit.bureau_reports
    (report_id, application_id, applicant_id, bureau, score, score_model,
     pulled_at, report_reference, total_accounts, open_accounts,
     revolving_utilization_bps, monthly_debt_cents, hard_inquiries_12m,
     late_payments_24m, raw_report_sha256, freeze_status)
SELECT 'report_' || right(s.application_id, 3) || '_' || b.bureau,
       s.application_id, 'borrower_' || s.application_id, b.bureau, b.score,
       'FICO Classic 04', '2026-07-29 08:45-07',
       upper(left(b.bureau, 2)) || '-SYN-' || right(s.application_id, 3) || '-202607',
       s.accounts, greatest(s.accounts - 5, 1), s.utilization, s.debt,
       s.inquiries, s.lates,
       encode(digest(s.application_id || ':' || b.bureau || ':synthetic-report', 'sha256'), 'hex'),
       'clear'
FROM scores s
CROSS JOIN LATERAL (VALUES
    ('experian', s.ex), ('equifax', s.eq), ('transunion', s.tu)
) AS b(bureau, score);

INSERT INTO apta_credit.tri_merge_credit
    (application_id, applicant_id, experian_score, equifax_score,
     transunion_score, representative_score, selection_method,
     combined_monthly_debt_cents, generated_at)
VALUES
    ('app_demo_001', 'borrower_app_demo_001', 783, 776, 781, 781, 'middle_of_three', 418000, '2026-07-29 08:46-07'),
    ('app_demo_002', 'borrower_app_demo_002', 768, 761, 764, 764, 'middle_of_three', 255000, '2026-07-23 09:11-05'),
    ('app_demo_003', 'borrower_app_demo_003', 742, 734, 738, 738, 'middle_of_three', 543000, '2026-07-24 10:26-04'),
    ('app_demo_004', 'borrower_app_demo_004', 756, 748, 752, 752, 'middle_of_three', 350000, '2026-08-03 09:01-04'),
    ('app_demo_005', 'borrower_app_demo_005', 731, 722, 726, 726, 'middle_of_three', 504000, '2026-06-24 08:42-04'),
    ('app_demo_006', 'borrower_app_demo_006', 796, 788, 792, 792, 'middle_of_three', 297000, '2026-07-24 10:07-07');

INSERT INTO apta_credit.credit_findings
    (finding_id, application_id, applicant_id, finding_code, severity,
     description, policy_rule_id, status, evidence_ref, created_at)
VALUES
    ('credit_finding_001', 'app_demo_001', 'borrower_app_demo_001', 'SCORE_STRONG', 'info', 'Representative score 781 exceeds high-balance threshold.', 'CREDIT-SCORE-014', 'accepted', 'report_001_experian', '2026-07-29 08:47-07'),
    ('credit_finding_002', 'app_demo_002', 'borrower_app_demo_002', 'CREDIT_CLEAR', 'info', 'No material delinquency, bankruptcy, or fraud alert reported.', 'CREDIT-HISTORY-022', 'accepted', 'report_002_transunion', '2026-07-23 09:12-05'),
    ('credit_finding_003', 'app_demo_003', 'borrower_app_demo_003', 'INQUIRY_REVIEW', 'warning', 'Three inquiries require confirmation that no undisclosed debt was opened.', 'CREDIT-INQUIRY-007', 'open', 'report_003_equifax', '2026-07-24 10:27-04'),
    ('credit_finding_004', 'app_demo_004', 'borrower_app_demo_004', 'CREDIT_CLEAR', 'info', 'Credit profile meets preliminary high-balance condominium eligibility.', 'CREDIT-SCORE-014', 'accepted', 'report_004_experian', '2026-08-03 09:02-04'),
    ('credit_finding_005', 'app_demo_005', 'borrower_app_demo_005', 'PRIOR_LATE', 'warning', 'One isolated 30-day revolving delinquency is seasoned and accepted by AUS.', 'CREDIT-HISTORY-031', 'cleared', 'report_005_transunion', '2026-06-24 08:43-04'),
    ('credit_finding_006', 'app_demo_006', 'borrower_app_demo_006', 'SCORE_STRONG', 'info', 'Representative score 792 and low utilization support eligibility.', 'CREDIT-SCORE-014', 'accepted', 'report_006_experian', '2026-07-24 10:08-07');

INSERT INTO apta_collateral.appraisals
    (appraisal_id, application_id, property_id, appraisal_type, order_status,
     ordered_at, completed_at, effective_date, appraiser_name, appraisal_company,
     appraiser_license_token, appraised_value_cents, confidence_score_bps,
     quality_risk_score, condition_rating, market_trend, review_status, report_sha256)
VALUES
    ('appraisal_001', 'app_demo_001', 'property_001', 'full_1004', 'received', '2026-07-20 09:15-07', '2026-07-28 16:42-07', '2026-07-27', 'Cameron Price', 'Bay Valuation Partners', 'tok_lic_ca_48319', 152000000, 9120, 2, 'C3', 'stable', 'exception', encode(digest('appraisal_001', 'sha256'), 'hex')),
    ('appraisal_002', 'app_demo_002', 'property_002', 'full_1004', 'accepted', '2026-07-14 08:30-05', '2026-07-21 14:08-05', '2026-07-20', 'Morgan Fields', 'Lone Star Valuation', 'tok_lic_tx_11642', 66200000, 9510, 1, 'C2', 'stable', 'pass', encode(digest('appraisal_002', 'sha256'), 'hex')),
    ('appraisal_003', 'app_demo_003', 'property_003', 'condo_1073', 'review', '2026-07-13 10:10-04', '2026-07-26 12:18-04', '2026-07-25', 'Alexis Bennett', 'Atlantic Coast Appraisal', 'tok_lic_fl_29408', 76000000, 8740, 3, 'C3', 'stable', 'exception', encode(digest('appraisal_003', 'sha256'), 'hex')),
    ('appraisal_004', 'app_demo_004', 'property_004', 'condo_1073', 'ordered', '2026-08-03 11:40-04', NULL, NULL, NULL, 'Metro Valuation Network', NULL, NULL, NULL, NULL, NULL, 'unknown', 'pending', NULL),
    ('appraisal_005', 'app_demo_005', 'property_005', 'full_1004', 'accepted', '2026-06-23 09:20-04', '2026-07-01 15:26-04', '2026-06-30', 'Taylor Owens', 'Gulf Residential Analytics', 'tok_lic_fl_30774', 73800000, 9360, 1, 'C2', 'stable', 'pass', encode(digest('appraisal_005', 'sha256'), 'hex')),
    ('appraisal_006', 'app_demo_006', 'property_006', 'full_1004', 'accepted', '2026-07-23 08:55-07', '2026-07-29 15:34-07', '2026-07-28', 'Riley Chen', 'Silicon Valley Appraisal Group', 'tok_lic_ca_52603', 136000000, 9580, 1, 'C2', 'stable', 'pass', encode(digest('appraisal_006', 'sha256'), 'hex'));

WITH comparable_seed(appraisal_id, city, state_code, postal_code, base_value, sqft) AS (VALUES
    ('appraisal_001', 'San Francisco', 'CA', '94118', 152000000::bigint, 2280),
    ('appraisal_002', 'Dallas', 'TX', '75230', 66200000, 2642),
    ('appraisal_003', 'Miami', 'FL', '33137', 76000000, 1438),
    ('appraisal_005', 'Tampa', 'FL', '33629', 73800000, 2718),
    ('appraisal_006', 'San Jose', 'CA', '95125', 136000000, 1612)
)
INSERT INTO apta_collateral.appraisal_comparables
    (comparable_id, appraisal_id, line1, city, state_code, postal_code,
     sale_date, sale_price_cents, distance_miles, living_area_sqft,
     price_per_sqft_cents, gross_adjustment_bps, adjusted_value_cents, source)
SELECT 'comp_' || right(c.appraisal_id, 3) || '_' || g.n,
       c.appraisal_id, (110 + g.n * 37)::text || ' Synthetic Comparable ' || chr(64 + g.n) || ' Way',
       c.city, c.state_code, c.postal_code, date '2026-06-18' - g.n * 11,
       (c.base_value * (100 + (g.n - 2) * 2) / 100)::bigint,
       (0.31 + g.n * 0.24)::numeric(5,2), c.sqft + (g.n - 2) * 84,
       greatest((c.base_value / c.sqft), 1), 320 + g.n * 85,
       (c.base_value * (100 + (2 - g.n)) / 100)::bigint,
       'Synthetic MLS / public-record composite'
FROM comparable_seed c
CROSS JOIN generate_series(1, 3) AS g(n);

INSERT INTO apta_collateral.property_checks
    (check_id, application_id, property_id, check_type, provider_name,
     status, result_summary, reference_id, completed_at, expires_at)
SELECT 'property_check_' || right(a.application_id, 3) || '_' || c.ordinal,
       a.application_id, p.property_id, c.check_type, c.provider,
       CASE
           WHEN a.application_id = 'app_demo_003' AND c.check_type IN ('insurance', 'condo_project') THEN 'exception'
           WHEN a.application_id = 'app_demo_004' THEN 'pending'
           ELSE 'clear'
       END,
       CASE c.check_type
           WHEN 'flood' THEN CASE WHEN p.state_code = 'FL' THEN 'Flood determination complete; coverage requirements evaluated.' ELSE 'Zone X determination; mandatory flood coverage not required.' END
           WHEN 'title' THEN 'Ownership, vesting, tax, and lien search completed against synthetic records.'
           WHEN 'insurance' THEN 'Hazard and applicable master-policy coverage reviewed.'
           ELSE 'Project eligibility reviewed against current condominium policy.'
       END,
       upper(left(c.check_type, 3)) || '-SYN-' || right(a.application_id, 3),
       CASE WHEN a.application_id = 'app_demo_004' THEN NULL ELSE a.submitted_at + interval '8 days' END,
       a.submitted_at + interval '120 days'
FROM apta_core.applications a
JOIN apta_core.properties p USING (application_id)
CROSS JOIN (VALUES
    (1, 'flood', 'National Flood Determination Service'),
    (2, 'title', 'Meridian Title Services'),
    (3, 'insurance', 'Apta Coverage Review'),
    (4, 'condo_project', 'Apta Project Eligibility')
) AS c(ordinal, check_type, provider)
WHERE c.check_type <> 'condo_project' OR p.property_type = 'condominium';

INSERT INTO apta_documents.documents
    (document_id, application_id, applicant_id, document_type, document_status,
     classification, source_channel, requested_at, received_at, accepted_at,
     retention_class, created_at)
SELECT 'document_' || right(a.application_id, 3) || '_' || d.ordinal,
       a.application_id,
       CASE WHEN d.document_type IN ('credit_report', 'appraisal_report', 'title_commitment', 'insurance_binder')
            THEN NULL ELSE 'borrower_' || a.application_id END,
       d.document_type,
       CASE
           WHEN a.application_id = 'app_demo_004' AND d.ordinal >= 6 THEN 'requested'
           WHEN a.application_id = 'app_demo_003' AND d.document_type = 'insurance_binder' THEN 'processing'
           ELSE 'accepted'
       END,
       CASE WHEN d.document_type IN ('credit_report', 'paystub', 'w2', 'bank_statement')
            THEN 'restricted_pii' ELSE 'confidential' END,
       d.source_channel,
       a.received_at + interval '2 hours',
       CASE WHEN a.application_id = 'app_demo_004' AND d.ordinal >= 6 THEN NULL
            ELSE a.received_at + (d.ordinal || ' hours')::interval END,
       CASE WHEN a.application_id = 'app_demo_004' AND d.ordinal >= 6 THEN NULL
            WHEN a.application_id = 'app_demo_003' AND d.document_type = 'insurance_binder' THEN NULL
            ELSE a.received_at + ((d.ordinal + 4) || ' hours')::interval END,
       'MORTGAGE-LOAN-FILE-7Y',
       a.received_at + interval '2 hours'
FROM apta_core.applications a
CROSS JOIN (VALUES
    (1, 'paystub', 'borrower_portal'),
    (2, 'w2', 'borrower_portal'),
    (3, 'bank_statement', 'provider_api'),
    (4, 'purchase_contract', 'borrower_portal'),
    (5, 'credit_report', 'provider_api'),
    (6, 'appraisal_report', 'provider_api'),
    (7, 'title_commitment', 'provider_api'),
    (8, 'insurance_binder', 'email_ingest')
) AS d(ordinal, document_type, source_channel);

INSERT INTO apta_documents.document_versions
    (document_id, version, file_name, content_type, page_count, storage_uri,
     sha256, malware_scan_status, ocr_status, created_at)
SELECT d.document_id, 1,
       replace(d.document_type, '_', '-') || '-' || a.loan_number || '.pdf',
       'application/pdf',
       CASE d.document_type WHEN 'bank_statement' THEN 8 WHEN 'purchase_contract' THEN 24
            WHEN 'appraisal_report' THEN 38 WHEN 'credit_report' THEN 19 ELSE 3 END,
       'apta://synthetic-mortgage-documents/' || a.application_id || '/' || d.document_id || '/v1',
       encode(digest(d.document_id || ':v1:synthetic-document', 'sha256'), 'hex'),
       'clean', 'complete', coalesce(d.received_at, d.created_at)
FROM apta_documents.documents d
JOIN apta_core.applications a USING (application_id)
WHERE d.document_status <> 'requested';

INSERT INTO apta_documents.extraction_jobs
    (extraction_id, document_id, document_version, model_version,
     extraction_status, started_at, completed_at, overall_confidence_bps,
     exception_code)
SELECT 'extraction_' || right(d.application_id, 3) || '_' || split_part(d.document_id, '_', 3),
       d.document_id, 1, 'apta-doc-intelligence-2026.07',
       CASE WHEN d.document_status = 'processing' THEN 'needs_review' ELSE 'complete' END,
       v.created_at + interval '30 seconds',
       v.created_at + interval '2 minutes 15 seconds',
       CASE d.document_type WHEN 'paystub' THEN 9870 WHEN 'w2' THEN 9810
            WHEN 'bank_statement' THEN 9720 WHEN 'purchase_contract' THEN 9630
            WHEN 'credit_report' THEN 9940 WHEN 'appraisal_report' THEN 9580
            ELSE 9460 END,
       CASE WHEN d.document_status = 'processing' THEN 'COVERAGE_FIELD_REVIEW' END
FROM apta_documents.documents d
JOIN apta_documents.document_versions v ON v.document_id = d.document_id AND v.version = 1;

INSERT INTO apta_documents.extracted_fields
    (extraction_id, field_name, field_value_masked, normalized_value,
     page_number, bounding_box, confidence_bps, validation_status)
SELECT e.extraction_id,
       f.field_name,
       f.masked_value,
       f.normalized_value,
       1,
       jsonb_build_object('x', 0.12 + f.ordinal * 0.03, 'y', 0.18 + f.ordinal * 0.07, 'w', 0.31, 'h', 0.04),
       greatest(coalesce(e.overall_confidence_bps, 9000) - f.ordinal * 35, 8000),
       CASE WHEN e.extraction_status = 'needs_review' THEN 'needs_review' ELSE 'accepted' END
FROM apta_documents.extraction_jobs e
JOIN apta_documents.documents d USING (document_id)
CROSS JOIN LATERAL (VALUES
    (1, d.document_type || '_subject', 'Verified synthetic subject', d.application_id),
    (2, d.document_type || '_effective_date', '••/••/2026', '2026-07-28'),
    (3, d.document_type || '_source_reference', 'SYN-•••-' || right(d.application_id, 3), d.document_id)
) AS f(ordinal, field_name, masked_value, normalized_value);

INSERT INTO apta_decisioning.pricing_quotes
    (quote_id, application_id, product_code, quote_status, note_rate_bps,
     apr_bps, points_bps, lender_credit_cents, base_price_bps, adjustments,
     risk_price_adjustment_bps, generated_at, expires_at,
     pricing_engine_version, rate_sheet_id)
VALUES
    ('quote_001', 'app_demo_001', 'CONF-HB-30FX', 'locked', 675, 689, 25, 0, 650, '{"high_balance":12,"ltv":6,"fico":-3,"occupancy":0,"market":10}', 25, '2026-07-29 09:21-07', '2026-08-14 17:00-07', 'apta-pricing-4.8.2', 'WEST-20260729-0900'),
    ('quote_002', 'app_demo_002', 'CONF-30FX', 'locked', 638, 649, 25, 0, 625, '{"ltv":9,"fico":-5,"occupancy":0,"market":9}', 13, '2026-07-23 10:14-05', '2026-08-07 17:00-05', 'apta-pricing-4.8.2', 'CENTRAL-20260723-1000'),
    ('quote_003', 'app_demo_003', 'CONF-CONDO-30FX', 'locked', 650, 666, 25, 0, 625, '{"condominium":12,"ltv":8,"fico":5,"market":0}', 25, '2026-07-24 10:42-04', '2026-08-19 17:00-04', 'apta-pricing-4.8.2', 'EAST-20260724-1030'),
    ('quote_004', 'app_demo_004', 'CONF-HB-CONDO-30FX', 'eligible', 663, 680, 0, 0, 625, '{"high_balance":12,"condominium":14,"ltv":3,"fico":4,"market":5}', 38, '2026-08-03 09:04-04', '2026-08-03 17:00-04', 'apta-pricing-4.8.2', 'EAST-20260803-0900'),
    ('quote_005', 'app_demo_005', 'CONF-30FX', 'funded', 663, 678, 25, 0, 625, '{"ltv":10,"fico":9,"prior_late":8,"market":11}', 38, '2026-06-24 09:17-04', '2026-07-25 17:00-04', 'apta-pricing-4.7.9', 'EAST-20260624-0900'),
    ('quote_006', 'app_demo_006', 'CONF-HB-30FX', 'locked', 625, 637, 25, 0, 625, '{"high_balance":9,"ltv":2,"fico":-8,"reserves":-3}', 0, '2026-07-30 14:02-07', '2026-08-15 17:00-07', 'apta-pricing-4.8.2', 'WEST-20260730-1400');

INSERT INTO apta_decisioning.aus_submissions
    (aus_submission_id, application_id, aus_system, casefile_id,
     submission_number, recommendation, submitted_at, data_snapshot_sha256,
     findings, stale)
VALUES
    ('aus_001', 'app_demo_001', 'du', 'DU-SYN-10428', 2, 'Approve/Eligible — superseded after material income change', '2026-07-28 15:16-07', encode(digest('app_demo_001:aus:2', 'sha256'), 'hex'), '[{"code":"INCOME","message":"Income must be documented"},{"code":"ASSET","message":"Assets verified"}]', TRUE),
    ('aus_002', 'app_demo_002', 'lpa', 'LPA-SYN-10431', 3, 'Accept', '2026-07-30 09:44-05', encode(digest('app_demo_002:aus:3', 'sha256'), 'hex'), '[{"code":"ELIGIBLE","message":"Loan is eligible for sale"}]', FALSE),
    ('aus_003', 'app_demo_003', 'du', 'DU-SYN-10419', 2, 'Approve/Eligible — project review required', '2026-07-27 13:08-04', encode(digest('app_demo_003:aus:2', 'sha256'), 'hex'), '[{"code":"CONDO","message":"Project eligibility review required"},{"code":"INCOME","message":"Self-employment analysis required"}]', FALSE),
    ('aus_004', 'app_demo_004', 'manual', 'MAN-SYN-10436', 1, 'Not submitted — awaiting intent to proceed', '2026-08-03 09:05-04', encode(digest('app_demo_004:aus:1', 'sha256'), 'hex'), '[{"code":"EARLY_STAGE","message":"Credit decisioning has not begun"}]', FALSE),
    ('aus_005', 'app_demo_005', 'lpa', 'LPA-SYN-10407', 4, 'Accept — final feedback archived', '2026-07-23 11:22-04', encode(digest('app_demo_005:aus:4', 'sha256'), 'hex'), '[{"code":"FUNDED","message":"Final eligible feedback retained"}]', FALSE),
    ('aus_006', 'app_demo_006', 'du', 'DU-SYN-10439', 3, 'Approve/Eligible', '2026-07-31 10:58-07', encode(digest('app_demo_006:aus:3', 'sha256'), 'hex'), '[{"code":"ELIGIBLE","message":"High-balance eligibility satisfied"}]', FALSE);

INSERT INTO apta_decisioning.underwriting_decisions
    (decision_id, application_id, decision_version, disposition, authority_type,
     recommended_by_agent_run_id, decided_by_user_id, decision_summary,
     policy_version, evidence_manifest_sha256, decision_status, decided_at, created_at)
VALUES
    ('decision_001_v2', 'app_demo_001', 2, 'approve_with_conditions', 'agent_recommendation', 'run_001_11', NULL, 'Material income change increased DTI to 40.8%; collateral variance and RSU eligibility require senior-underwriter authority.', 'credit-policy-2026.3', encode(digest('manifest_app_demo_001_v1', 'sha256'), 'hex'), 'pending_review', NULL, '2026-07-29 09:42-07'),
    ('decision_002_v3', 'app_demo_002', 3, 'approve', 'dual_control', 'run_002_11', 'nina_patel', 'All approval conditions cleared; final closing package is ready for dual control.', 'credit-policy-2026.3', encode(digest('manifest_app_demo_002_v1', 'sha256'), 'hex'), 'final', '2026-07-30 15:12-05', '2026-07-30 14:58-05'),
    ('decision_003_v2', 'app_demo_003', 2, 'suspend', 'human_underwriter', 'run_003_11', 'robert_ellis', 'Borrower credit is supportable; project eligibility awaits condominium, structural-reserve, and insurance evidence.', 'credit-policy-2026.3', encode(digest('manifest_app_demo_003_v1', 'sha256'), 'hex'), 'final', '2026-07-30 11:14-04', '2026-07-30 10:46-04'),
    ('decision_004_v1', 'app_demo_004', 1, 'suspend', 'agent_recommendation', NULL, NULL, 'Six-piece application received; disclosures must complete before credit decisioning begins.', 'credit-policy-2026.3', encode(digest('manifest_app_demo_004_v1', 'sha256'), 'hex'), 'proposed', NULL, '2026-08-03 09:05-04'),
    ('decision_005_v4', 'app_demo_005', 4, 'approve', 'dual_control', 'run_005_11', 'robert_ellis', 'Loan was approved and funded; post-close delivery remains blocked by a UCD fee-mapping exception.', 'credit-policy-2026.2', encode(digest('manifest_app_demo_005_v1', 'sha256'), 'hex'), 'final', '2026-07-22 13:37-04', '2026-07-22 13:20-04'),
    ('decision_006_v3', 'app_demo_006', 3, 'approve_with_conditions', 'agent_recommendation', 'run_006_11', NULL, 'High-balance request is AUS eligible with strong credit, verified income, acceptable collateral, and sufficient reserves.', 'credit-policy-2026.3', encode(digest('manifest_app_demo_006_v1', 'sha256'), 'hex'), 'pending_review', NULL, '2026-08-01 13:27-07');

INSERT INTO apta_decisioning.decision_factors
    (decision_id, factor_sequence, factor_code, factor_category,
     factor_description, policy_rule_id, observed_value, threshold_value,
     evidence_refs, adverse_action_reason)
SELECT d.decision_id, 1, 'REPRESENTATIVE_SCORE', 'credit',
       'Representative credit score is evaluated against the selected product floor.',
       'CREDIT-SCORE-014', tc.representative_score::text,
       pc.min_credit_score::text,
       jsonb_build_array('report_' || right(d.application_id, 3) || '_experian', 'report_' || right(d.application_id, 3) || '_equifax', 'report_' || right(d.application_id, 3) || '_transunion'),
       FALSE
FROM apta_decisioning.underwriting_decisions d
JOIN apta_credit.tri_merge_credit tc USING (application_id)
JOIN apta_core.loan_requests lr USING (application_id)
JOIN apta_decisioning.product_catalog pc USING (product_code)
UNION ALL
SELECT d.decision_id, 2, 'TOTAL_DTI', 'capacity',
       CASE WHEN lr.calculated_dti_bps > 4300 THEN 'Total debt-to-income ratio requires documented compensating factors or additional review.' ELSE 'Total debt-to-income ratio is within the applicable product threshold.' END,
       'CAPACITY-DTI-021', (lr.calculated_dti_bps::numeric / 100)::text || '%',
       (pc.max_dti_bps::numeric / 100)::text || '%',
       jsonb_build_array('income_' || right(d.application_id, 3) || '_base', 'tri_merge_' || d.application_id),
       FALSE
FROM apta_decisioning.underwriting_decisions d
JOIN apta_core.loan_requests lr USING (application_id)
JOIN apta_decisioning.product_catalog pc USING (product_code)
UNION ALL
SELECT d.decision_id, 3, 'COLLATERAL_LTV', 'collateral',
       CASE WHEN d.application_id = 'app_demo_001' THEN 'Appraised value below contract price increases LTV and requires collateral variance review.' ELSE 'LTV is calculated using the lower of contract price or appraised value.' END,
       'COLLATERAL-LTV-009', (lr.calculated_ltv_bps::numeric / 100)::text || '%',
       (pc.max_ltv_bps::numeric / 100)::text || '%',
       jsonb_build_array('appraisal_' || right(d.application_id, 3)),
       FALSE
FROM apta_decisioning.underwriting_decisions d
JOIN apta_core.loan_requests lr USING (application_id)
JOIN apta_decisioning.product_catalog pc USING (product_code);

INSERT INTO apta_decisioning.conditions
    (condition_id, application_id, decision_id, condition_code, title,
     description, timing, condition_status, owner_role, due_at, cleared_at,
     waiver_authority, source_rule_id, evidence_refs, resubmission_required)
VALUES
    ('condition_001_rsu', 'app_demo_001', 'decision_001_v2', 'INC-237', 'Restricted-stock income history', 'Validate 24 months of vesting history or exclude restricted-stock income from qualifying income.', 'prior_to_approval', 'in_review', 'senior_underwriter', '2026-08-05 17:00-07', NULL, 'credit policy officer', 'INCOME-RSU-237', '["document_001_1","document_001_2"]', TRUE),
    ('condition_001_appraisal', 'app_demo_001', 'decision_001_v2', 'COL-118', 'Collateral variance review', 'Review the appraisal shortfall and confirm the revised LTV remains eligible.', 'prior_to_approval', 'requested', 'senior_underwriter', '2026-08-05 17:00-07', NULL, 'chief appraiser', 'COLLATERAL-VARIANCE-118', '["appraisal_001"]', TRUE),
    ('condition_003_project', 'app_demo_003', 'decision_003_v2', 'PRJ-412', 'Condominium project eligibility', 'Complete full project eligibility and structural-reserve review.', 'prior_to_approval', 'in_review', 'condo_desk', '2026-08-06 17:00-04', NULL, 'condo credit officer', 'CONDO-PROJECT-412', '["document_003_6"]', TRUE),
    ('condition_003_insurance', 'app_demo_003', 'decision_003_v2', 'INS-330', 'Master wind and flood coverage', 'Validate master policy limits, deductibles, and flood coverage.', 'prior_to_approval', 'received', 'insurance_desk', '2026-08-06 17:00-04', NULL, 'insurance risk officer', 'INSURANCE-330', '["document_003_8"]', FALSE),
    ('condition_003_structural', 'app_demo_003', 'decision_003_v2', 'STR-219', 'Structural reserve study', 'Confirm building structural reserve study and remediation status.', 'prior_to_approval', 'requested', 'condo_desk', '2026-08-07 17:00-04', NULL, 'condo credit officer', 'CONDO-STRUCTURAL-219', '[]', TRUE),
    ('condition_004_disclosure', 'app_demo_004', 'decision_004_v1', 'DISC-101', 'Initial Loan Estimate', 'Generate and deliver the initial Loan Estimate within the applicable business-day clock.', 'prior_to_approval', 'requested', 'disclosure_desk', '2026-08-06 23:59-04', NULL, 'compliance officer', 'TRID-LE-101', '["document_004_4"]', FALSE),
    ('condition_005_ucd', 'app_demo_005', 'decision_005_v4', 'QC-641', 'Correct UCD fee mapping', 'Correct the delivery XML fee mapping and revalidate the UCD package.', 'post_close', 'in_review', 'delivery_desk', '2026-08-05 17:00-04', NULL, 'post-close qc manager', 'DELIVERY-UCD-641', '["document_005_4"]', FALSE),
    ('condition_006_insurance', 'app_demo_006', 'decision_006_v3', 'INS-311', 'Final PUD master policy', 'Validate final master policy and individual HO-6 coverage.', 'prior_to_funding', 'in_review', 'insurance_desk', '2026-08-07 17:00-07', NULL, 'insurance risk officer', 'INSURANCE-PUD-311', '["document_006_8"]', FALSE),
    ('condition_006_assets', 'app_demo_006', 'decision_006_v3', 'AST-205', 'Final funds-to-close verification', 'Refresh verified assets and confirm funds to close and reserves.', 'prior_to_funding', 'requested', 'processor', '2026-08-10 17:00-07', NULL, 'senior underwriter', 'ASSETS-REFRESH-205', '["document_006_3"]', TRUE);

UPDATE apta_decisioning.underwriting_decisions
SET recommended_by_agent_run_id = replace(recommended_by_agent_run_id, '_11', '_12')
WHERE recommended_by_agent_run_id IS NOT NULL;

INSERT INTO apta_agent.agent_definitions
    (agent_code, display_name, responsibility, implementation_kind,
     model_provider, model_name, model_version, prompt_version,
     tool_policy_version, data_access_scope, final_decision_authority)
VALUES
    ('intake_agent', 'Application Intake Agent', 'Validates the submitted application envelope and creates the canonical case.', 'deterministic_rust', NULL, NULL, NULL, NULL, 'tools-2026.3', '["application.write","consent.read"]', FALSE),
    ('disclosure_agent', 'Disclosure Timing Agent', 'Determines disclosure triggers and tracks regulated delivery clocks.', 'rules_engine', NULL, NULL, NULL, NULL, 'tools-2026.3', '["application.read","disclosure.write"]', FALSE),
    ('identity_agent', 'Identity & Fraud Agent', 'Coordinates identity, OFAC, fraud, and consent checks.', 'external_adapter', NULL, NULL, NULL, NULL, 'tools-2026.3', '["identity.minimum","consent.read","compliance.write"]', FALSE),
    ('document_agent', 'Document Intelligence Agent', 'Classifies evidence and proposes field-level extractions with provenance.', 'deterministic_rust', NULL, NULL, '2026.07', 'doc-extract-2026.4', 'tools-2026.3', '["documents.read","extractions.write"]', FALSE),
    ('credit_agent', 'Three-Bureau Credit Agent', 'Pulls and reconciles Experian, Equifax, and TransUnion synthetic reports.', 'external_adapter', NULL, NULL, NULL, NULL, 'tools-2026.3', '["credit.read","credit.write","consent.credit_pull"]', FALSE),
    ('income_agent', 'Income & Employment Agent', 'Reconciles employment evidence and produces policy-bounded qualifying income.', 'deterministic_rust', NULL, NULL, NULL, NULL, 'tools-2026.3', '["income.read","documents.income","calculations.write"]', FALSE),
    ('asset_agent', 'Assets & Liabilities Agent', 'Verifies funds to close, reserves, liabilities, and large-deposit exceptions.', 'deterministic_rust', NULL, NULL, NULL, NULL, 'tools-2026.3', '["assets.read","credit.liabilities","calculations.write"]', FALSE),
    ('appraisal_agent', 'Collateral & Appraisal Agent', 'Orders valuation work, evaluates comparable sales, and controls collateral exceptions.', 'external_adapter', NULL, NULL, NULL, NULL, 'tools-2026.3', '["property.read","appraisal.read","collateral.write"]', FALSE),
    ('pricing_agent', 'Risk & Pricing Agent', 'Calculates product eligibility and rate adjustments from approved risk inputs.', 'rules_engine', NULL, NULL, NULL, NULL, 'tools-2026.3', '["credit.score","ratios.read","product.read","pricing.write"]', FALSE),
    ('aus_agent', 'Agency AUS Adapter', 'Submits controlled data snapshots to DU, LPA, or the manual lane.', 'external_adapter', NULL, NULL, NULL, NULL, 'tools-2026.3', '["aus.submit","findings.write"]', FALSE),
    ('compliance_agent', 'Compliance Control Agent', 'Runs ECOA, FCRA, TRID, HMDA, privacy, and fair-lending control checks.', 'rules_engine', NULL, NULL, NULL, NULL, 'tools-2026.3', '["compliance.read","compliance.write","protected_monitoring.read"]', FALSE),
    ('decision_agent', 'Decision Explanation Agent', 'Assembles a grounded recommendation, reasons, and evidence references for human authority.', 'deterministic_rust', NULL, NULL, NULL, NULL, 'tools-2026.3', '["decision.inputs","evidence.read","recommendation.write"]', FALSE),
    ('condition_agent', 'Conditions Agent', 'Creates, routes, and validates evidence needed to clear decision conditions.', 'deterministic_rust', NULL, NULL, NULL, NULL, 'tools-2026.3', '["conditions.write","evidence.read"]', FALSE),
    ('closing_agent', 'Closing Readiness Agent', 'Validates closing, rate-lock, disclosure, and funding prerequisites.', 'rules_engine', NULL, NULL, NULL, NULL, 'tools-2026.3', '["closing.read","closing.write"]', FALSE),
    ('funding_agent', 'Funding Control Agent', 'Enforces funding authorization and wire-control prerequisites.', 'rules_engine', NULL, NULL, NULL, NULL, 'tools-2026.3', '["funding.read","funding.write"]', FALSE),
    ('qc_agent', 'Post-Close Quality Agent', 'Tests data, document, UCD, delivery, and saleability consistency.', 'deterministic_rust', NULL, NULL, NULL, NULL, 'tools-2026.3', '["loanfile.read","qc.write","delivery.write"]', FALSE);

WITH workflow_seed(application_id, current_step, current_sequence, workflow_status, started_at) AS (VALUES
    ('app_demo_001', 'human_authority', 13, 'paused', '2026-07-18 14:07-07'::timestamptz),
    ('app_demo_002', 'closing', 15, 'running', '2026-07-11 10:43-05'::timestamptz),
    ('app_demo_003', 'conditions', 14, 'paused', '2026-07-09 16:19-04'::timestamptz),
    ('app_demo_004', 'disclosures', 2, 'running', '2026-08-03 08:52-04'::timestamptz),
    ('app_demo_005', 'post_close_qc', 17, 'running', '2026-06-20 12:23-04'::timestamptz),
    ('app_demo_006', 'human_authority', 13, 'paused', '2026-07-21 15:34-07'::timestamptz)
)
INSERT INTO apta_agent.workflow_instances
    (workflow_id, application_id, workflow_definition, workflow_version,
     workflow_status, current_step, correlation_id, started_at, completed_at,
     last_heartbeat_at, execution_mode)
SELECT 'workflow_' || right(application_id, 3), application_id,
       'retail_conventional_purchase', 'mortgage-flow-2026.3', workflow_status,
       current_step, 'corr_' || application_id, started_at, NULL,
       '2026-08-04 09:00-07', 'conventional'
FROM workflow_seed;

WITH workflow_seed(application_id, current_sequence) AS (VALUES
    ('app_demo_001', 13), ('app_demo_002', 15), ('app_demo_003', 14),
    ('app_demo_004', 2), ('app_demo_005', 17), ('app_demo_006', 13)
), step_catalog(step_sequence, step_code, agent_code) AS (VALUES
    (1, 'intake', 'intake_agent'),
    (2, 'disclosures', 'disclosure_agent'),
    (3, 'identity_fraud', 'identity_agent'),
    (4, 'document_intelligence', 'document_agent'),
    (5, 'three_bureau_credit', 'credit_agent'),
    (6, 'income_employment', 'income_agent'),
    (7, 'assets_liabilities', 'asset_agent'),
    (8, 'collateral_appraisal', 'appraisal_agent'),
    (9, 'product_pricing', 'pricing_agent'),
    (10, 'agency_aus', 'aus_agent'),
    (11, 'compliance_controls', 'compliance_agent'),
    (12, 'decision_explanation', 'decision_agent'),
    (13, 'human_authority', NULL),
    (14, 'conditions', 'condition_agent'),
    (15, 'closing', 'closing_agent'),
    (16, 'funding', 'funding_agent'),
    (17, 'post_close_qc', 'qc_agent')
)
INSERT INTO apta_agent.workflow_steps
    (step_id, workflow_id, step_sequence, step_code, assigned_agent_code,
     step_status, attempt_count, started_at, completed_at,
     input_commitment_sha256, output_commitment_sha256)
SELECT 'step_' || right(w.application_id, 3) || '_' || lpad(s.step_sequence::text, 2, '0'),
       'workflow_' || right(w.application_id, 3), s.step_sequence, s.step_code,
       s.agent_code,
       CASE
           WHEN s.step_sequence < w.current_sequence THEN 'completed'
           WHEN s.step_sequence > w.current_sequence THEN 'queued'
           WHEN w.application_id IN ('app_demo_001', 'app_demo_006') THEN 'needs_review'
           WHEN w.application_id = 'app_demo_003' THEN 'blocked'
           ELSE 'running'
       END,
       CASE WHEN s.step_sequence <= w.current_sequence THEN 1 ELSE 0 END,
       CASE WHEN s.step_sequence <= w.current_sequence
            THEN timestamptz '2026-07-20 09:00-07' + (s.step_sequence * interval '47 minutes') END,
       CASE WHEN s.step_sequence < w.current_sequence
            THEN timestamptz '2026-07-20 09:00-07' + (s.step_sequence * interval '47 minutes') + interval '3 minutes 18 seconds' END,
       CASE WHEN s.step_sequence <= w.current_sequence
            THEN encode(digest(w.application_id || ':step:' || s.step_sequence || ':input', 'sha256'), 'hex') END,
       CASE WHEN s.step_sequence < w.current_sequence
            THEN encode(digest(w.application_id || ':step:' || s.step_sequence || ':output', 'sha256'), 'hex') END
FROM workflow_seed w
CROSS JOIN step_catalog s;

INSERT INTO apta_agent.agent_runs
    (agent_run_id, workflow_id, step_id, agent_code, run_status,
     started_at, completed_at, duration_ms, input_evidence_manifest_sha256,
     output_sha256, policy_snapshot_id, model_snapshot_id, prompt_snapshot_id,
     safe_summary)
SELECT 'run_' || right(wi.application_id, 3) || '_' || lpad(ws.step_sequence::text, 2, '0'),
       wi.workflow_id, ws.step_id, ws.assigned_agent_code,
       CASE ws.step_status
           WHEN 'completed' THEN 'completed'
           WHEN 'running' THEN 'running'
           WHEN 'blocked' THEN 'needs_review'
           ELSE 'needs_review'
       END,
       ws.started_at,
       ws.completed_at,
       CASE WHEN ws.completed_at IS NOT NULL THEN 820 + ws.step_sequence * 173 END,
       encode(digest(wi.application_id || ':manifest:v1', 'sha256'), 'hex'),
       ws.output_commitment_sha256,
       'credit-policy-2026.3',
       CASE WHEN ws.assigned_agent_code = 'document_agent' THEN 'apta-doc-intelligence-2026.07'
            ELSE 'deterministic-rust-1.0' END,
       CASE WHEN ws.assigned_agent_code = 'document_agent' THEN 'doc-extract-2026.4' END,
       CASE ws.step_code
           WHEN 'three_bureau_credit' THEN 'Reconciled three independent bureau reports and selected the middle score.'
           WHEN 'collateral_appraisal' THEN 'Evaluated subject valuation, comparable sales, title, flood, and insurance evidence.'
           WHEN 'product_pricing' THEN 'Calculated eligible product and risk-based price from approved, non-protected attributes.'
           WHEN 'decision_explanation' THEN 'Assembled a policy-grounded recommendation; no final lending authority exercised.'
           ELSE 'Completed bounded ' || replace(ws.step_code, '_', ' ') || ' responsibilities.'
       END
FROM apta_agent.workflow_instances wi
JOIN apta_agent.workflow_steps ws USING (workflow_id)
WHERE ws.assigned_agent_code IS NOT NULL
  AND ws.step_status NOT IN ('queued', 'skipped');

INSERT INTO apta_agent.tool_calls
    (tool_call_id, agent_run_id, tool_name, tool_version, operation_name,
     request_sha256, response_sha256, response_status, started_at,
     completed_at, duration_ms, idempotency_key, safe_result_summary)
SELECT 'tool_' || ar.agent_run_id, ar.agent_run_id,
       CASE ar.agent_code
           WHEN 'credit_agent' THEN 'synthetic_tri_bureau_adapter'
           WHEN 'appraisal_agent' THEN 'synthetic_valuation_gateway'
           WHEN 'aus_agent' THEN 'agency_aus_gateway'
           WHEN 'document_agent' THEN 'document_object_store'
           ELSE 'apta_policy_and_evidence_service'
       END,
       '2026.3', 'execute_bounded_task',
       encode(digest(ar.agent_run_id || ':request', 'sha256'), 'hex'),
       CASE WHEN ar.run_status = 'running' THEN NULL ELSE encode(digest(ar.agent_run_id || ':response', 'sha256'), 'hex') END,
       CASE WHEN ar.run_status = 'needs_review' THEN 'business_exception' ELSE 'success' END,
       ar.started_at + interval '140 milliseconds', ar.completed_at,
       ar.duration_ms, 'idem_' || ar.agent_run_id,
       ar.safe_summary
FROM apta_agent.agent_runs ar;

WITH handoff_catalog(sequence_number, from_agent, to_agent, purpose, required_step) AS (VALUES
    (1, 'document_agent', 'credit_agent', 'Provide verified identity and consent references for the authorized bureau pull.', 5),
    (2, 'credit_agent', 'pricing_agent', 'Provide representative score, monthly debt, and credit-policy findings for pricing.', 9),
    (3, 'income_agent', 'decision_agent', 'Provide accepted qualifying income, excluded income, and supporting evidence references.', 12),
    (4, 'appraisal_agent', 'decision_agent', 'Provide final appraised value, LTV impact, and collateral exceptions.', 12)
), current_steps(application_id, current_sequence) AS (VALUES
    ('app_demo_001', 13), ('app_demo_002', 15), ('app_demo_003', 14),
    ('app_demo_004', 2), ('app_demo_005', 17), ('app_demo_006', 13)
)
INSERT INTO apta_agent.agent_handoffs
    (handoff_id, workflow_id, sequence_number, from_agent_code, to_agent_code,
     purpose, transport, payload_mode, payload_safe_view, payload_sha256,
     contains_restricted_fields, sent_at, acknowledged_at)
SELECT 'handoff_' || right(c.application_id, 3) || '_' || h.sequence_number,
       'workflow_' || right(c.application_id, 3), h.sequence_number,
       h.from_agent, h.to_agent, h.purpose, 'internal_event_bus',
       'conventional_readable',
       CASE h.sequence_number
           WHEN 1 THEN jsonb_build_object('applicant_ref', p.applicant_id, 'ssn_last4', p.ssn_last4, 'credit_pull_consent', 'granted')
           WHEN 2 THEN jsonb_build_object('representative_score', tc.representative_score, 'monthly_debt_cents', tc.combined_monthly_debt_cents, 'finding_count', (SELECT count(*) FROM apta_credit.credit_findings cf WHERE cf.application_id = c.application_id))
           WHEN 3 THEN jsonb_build_object('qualifying_monthly_cents', (SELECT sum(i.qualifying_monthly_cents) FROM apta_core.income_sources i WHERE i.application_id = c.application_id), 'excluded_income_present', EXISTS (SELECT 1 FROM apta_core.income_sources i WHERE i.application_id = c.application_id AND i.status = 'excluded'))
           ELSE jsonb_build_object('appraised_value_cents', ap.appraised_value_cents, 'ltv_bps', lr.calculated_ltv_bps, 'review_status', ap.review_status)
       END,
       encode(digest(c.application_id || ':handoff:' || h.sequence_number, 'sha256'), 'hex'),
       TRUE,
       timestamptz '2026-07-29 09:00-07' + h.sequence_number * interval '4 minutes',
       timestamptz '2026-07-29 09:00-07' + h.sequence_number * interval '4 minutes' + interval '240 milliseconds'
FROM current_steps c
JOIN apta_core.application_parties party ON party.application_id = c.application_id AND party.is_primary
JOIN apta_core.applicants p USING (applicant_id)
JOIN apta_credit.tri_merge_credit tc ON tc.application_id = c.application_id AND tc.applicant_id = p.applicant_id
JOIN apta_core.loan_requests lr ON lr.application_id = c.application_id
LEFT JOIN apta_collateral.appraisals ap ON ap.application_id = c.application_id
CROSS JOIN handoff_catalog h
WHERE c.current_sequence >= h.required_step;

INSERT INTO apta_agent.human_tasks
    (task_id, workflow_id, application_id, task_type, required_role,
     assigned_user_id, task_status, reason, due_at, created_at, claimed_at,
     decision_code, rationale_commitment_sha256, expected_decision_version)
VALUES
    ('human_task_001', 'workflow_001', 'app_demo_001', 'underwriting_authority', 'senior_underwriter', 'robert_ellis', 'claimed', 'Material income and collateral changes require authority review before conditional approval.', '2026-08-05 17:00-07', '2026-07-29 09:43-07', '2026-07-29 09:51-07', NULL, NULL, 2),
    ('human_task_003', 'workflow_003', 'app_demo_003', 'document_exception', 'senior_underwriter', 'robert_ellis', 'returned', 'Condominium project and insurance evidence remain incomplete.', '2026-08-06 17:00-04', '2026-07-30 10:47-04', '2026-07-30 10:55-04', 'SUSPEND_FOR_INFORMATION', encode(digest('human_task_003:rationale', 'sha256'), 'hex'), 2),
    ('human_task_006', 'workflow_006', 'app_demo_006', 'underwriting_authority', 'senior_underwriter', 'robert_ellis', 'open', 'Agent recommendation is eligible but cannot exercise final lending authority.', '2026-08-05 17:00-07', '2026-08-01 13:28-07', NULL, NULL, NULL, 3);

INSERT INTO apta_compliance.compliance_checks
    (compliance_check_id, application_id, check_type, check_status,
     regulation_reference, policy_rule_id, result_summary, blocking,
     performed_by, performed_at, evidence_refs, expires_at)
SELECT 'compliance_' || right(a.application_id, 3) || '_' || c.ordinal,
       a.application_id, c.check_type,
       CASE
           WHEN a.application_id = 'app_demo_004' AND c.check_type NOT IN ('identity', 'ofac', 'trid') THEN 'pending'
           WHEN a.application_id = 'app_demo_003' AND c.check_type = 'fair_lending' THEN 'warning'
           ELSE 'pass'
       END,
       c.regulation_reference, c.policy_rule_id,
       CASE c.check_type
           WHEN 'ofac' THEN 'Synthetic applicant returned no sanctions-list match.'
           WHEN 'identity' THEN 'Identity evidence and consent references reconciled without a blocking mismatch.'
           WHEN 'trid' THEN 'Disclosure trigger and delivery clock evaluated from the six-piece application timestamp.'
           WHEN 'ecoa' THEN 'Decision reasons, notice timing, and equal-treatment controls evaluated.'
           WHEN 'fcra' THEN 'Permissible purpose and credit-score disclosure controls evaluated.'
           WHEN 'hmda' THEN 'LAR fields populated in the segregated monitoring record and schema validation performed.'
           WHEN 'fair_lending' THEN CASE WHEN a.application_id = 'app_demo_003' THEN 'Pricing outlier routed for comparator and policy review.' ELSE 'Decision inputs exclude protected monitoring attributes.' END
           ELSE 'Minimum-necessary data handling and retention classification evaluated.'
       END,
       a.application_id = 'app_demo_003' AND c.check_type = 'fair_lending',
       'compliance_agent',
       a.submitted_at + interval '10 days',
       jsonb_build_array('manifest_' || a.application_id || '_v1'),
       CASE WHEN c.check_type IN ('ofac', 'identity') THEN a.submitted_at + interval '90 days' END
FROM apta_core.applications a
CROSS JOIN (VALUES
    (1, 'ofac', '31 CFR Chapter V', 'BSA-OFAC-010'),
    (2, 'identity', 'CIP / institutional identity policy', 'IDENTITY-022'),
    (3, 'trid', '12 CFR 1026.19', 'TRID-TIMING-101'),
    (4, 'ecoa', '12 CFR Part 1002', 'ECOA-DECISION-210'),
    (5, 'fcra', '15 USC 1681 et seq.', 'FCRA-PURPOSE-115'),
    (6, 'hmda', '12 CFR Part 1003', 'HMDA-DATA-410'),
    (7, 'fair_lending', 'ECOA / Fair Housing Act', 'FAIR-LENDING-501'),
    (8, 'privacy', 'GLBA / institutional privacy policy', 'PRIVACY-MINIMUM-022')
) AS c(ordinal, check_type, regulation_reference, policy_rule_id);

INSERT INTO apta_compliance.fair_lending_reviews
    (review_id, application_id, trigger_type, protected_class_data_used_in_decision,
     comparator_population_ref, pricing_delta_bps, matched_policy_result,
     review_status, reviewed_by_user_id, agent_decision_reproducible,
     evidence_chain_status, conclusion, opened_at, closed_at)
VALUES
    ('fair_lending_001', 'app_demo_001', 'manual_referral', FALSE, 'cohort-west-high-balance-2026q3-v2', 25, 'Matched published high-balance, LTV, score, and lock-date adjustments.', 'cleared', 'ada_brooks', TRUE, 'conventional_logs', 'No protected monitoring attribute was available to decision or pricing agents. The outcome reproduces from non-protected facts and policy, but conventional institution-controlled logs remain mutable operational evidence.', '2026-07-29 10:12-07', '2026-07-30 14:44-07'),
    ('fair_lending_003', 'app_demo_003', 'pricing_outlier', FALSE, 'cohort-southeast-condo-2026q3-v4', 25, 'Condominium, score-band, LTV, and market adjustments reproduce the quoted rate.', 'open', 'ada_brooks', TRUE, 'conventional_logs', 'Comparator analysis found a explainable policy match; review remains open while project-risk evidence is incomplete. Conventional logs support replay but do not provide third-party-finalized non-repudiation.', '2026-07-30 11:20-04', NULL);

INSERT INTO apta_compliance.hmda_records
    (application_id, action_taken_code, action_taken_date, loan_purpose_code,
     occupancy_code, property_type_code, loan_amount_cents, census_tract,
     ethnicity_reported, race_reported, sex_reported, age, income_thousands,
     denial_reasons, reporting_year, validation_status)
VALUES
    ('app_demo_001', 2, '2026-07-29', 1, 1, 1, 114500000, '06075045102', 'Not Hispanic or Latino', 'Asian', 'Female', 42, 325, '[]', 2026, 'valid'),
    ('app_demo_002', 1, '2026-07-30', 1, 1, 1, 51500000, '48113008001', 'Not Hispanic or Latino', 'Asian', 'Male', 38, 167, '[]', 2026, 'valid'),
    ('app_demo_003', 2, '2026-07-30', 1, 1, 1, 60400000, '12086002712', 'Information not provided', 'Information not provided', 'Information not provided', 47, 222, '[]', 2026, 'warning'),
    ('app_demo_004', 2, '2026-08-03', 1, 1, 1, 97500000, '36047012901', 'Not Hispanic or Latino', 'Asian', 'Female', 35, 297, '[]', 2026, 'valid'),
    ('app_demo_005', 1, '2026-07-25', 1, 1, 1, 58400000, '12057005701', 'Information not provided', 'Information not provided', 'Information not provided', 44, 188, '[]', 2026, 'valid'),
    ('app_demo_006', 2, '2026-08-01', 1, 1, 1, 99500000, '06085502704', 'Hispanic or Latino', 'White', 'Female', 41, 305, '[]', 2026, 'valid');

INSERT INTO apta_evidence.evidence_manifests
    (manifest_id, application_id, manifest_version, manifest_sha256,
     item_count, created_by, created_at, frozen)
SELECT 'manifest_' || application_id || '_v1', application_id, 1,
       encode(digest(application_id || ':manifest:v1', 'sha256'), 'hex'),
       6, 'apta_service', submitted_at + interval '10 days',
       application_status IN ('approved', 'funded', 'delivered')
FROM apta_core.applications;

WITH evidence_catalog(ordinal, evidence_type, source_system, source_suffix, masked_value, normalized_kind, confidence_bps) AS (VALUES
    (1, 'qualifying_income', 'apta-income', 'income', '$••,••• monthly', 'income', 9820),
    (2, 'representative_credit_score', 'tri-bureau-adapter', 'credit', '•••', 'score', 9980),
    (3, 'verified_assets', 'asset-verification-adapter', 'assets', '$•••,••• eligible', 'assets', 9740),
    (4, 'appraised_value', 'valuation-gateway', 'appraisal', '$•,•••,•••', 'appraisal', 9580),
    (5, 'product_policy', 'apta-policy', 'policy', 'credit-policy-2026.3', 'policy', 10000),
    (6, 'pricing_quote', 'apta-pricing', 'pricing', '•.•••%', 'pricing', 10000)
)
INSERT INTO apta_evidence.evidence_items
    (evidence_id, manifest_id, application_id, evidence_type, source_system,
     source_reference, observed_value_masked, normalized_value, confidence_bps,
     content_sha256, collected_at, valid_as_of, expires_at, status)
SELECT 'evidence_' || right(a.application_id, 3) || '_' || e.ordinal,
       'manifest_' || a.application_id || '_v1', a.application_id,
       e.evidence_type, e.source_system,
       e.source_suffix || '_' || right(a.application_id, 3), e.masked_value,
       CASE e.normalized_kind
           WHEN 'income' THEN coalesce((SELECT sum(i.qualifying_monthly_cents)::text FROM apta_core.income_sources i WHERE i.application_id = a.application_id), '0')
           WHEN 'score' THEN (SELECT t.representative_score::text FROM apta_credit.tri_merge_credit t WHERE t.application_id = a.application_id)
           WHEN 'assets' THEN coalesce((SELECT sum(x.eligible_balance_cents)::text FROM apta_core.asset_accounts x WHERE x.application_id = a.application_id), '0')
           WHEN 'appraisal' THEN coalesce((SELECT ap.appraised_value_cents::text FROM apta_collateral.appraisals ap WHERE ap.application_id = a.application_id), 'pending')
           WHEN 'policy' THEN 'credit-policy-2026.3'
           ELSE coalesce((SELECT q.note_rate_bps::text FROM apta_decisioning.pricing_quotes q WHERE q.application_id = a.application_id ORDER BY q.generated_at DESC LIMIT 1), 'pending')
       END,
       e.confidence_bps,
       encode(digest(a.application_id || ':evidence:' || e.ordinal, 'sha256'), 'hex'),
       a.submitted_at + interval '10 days',
       (a.submitted_at + interval '10 days')::date,
       CASE WHEN e.evidence_type IN ('qualifying_income', 'verified_assets', 'pricing_quote') THEN a.submitted_at + interval '120 days' END,
       CASE WHEN a.application_id = 'app_demo_004' AND e.evidence_type = 'appraised_value' THEN 'needs_review' ELSE 'accepted' END
FROM apta_core.applications a
CROSS JOIN evidence_catalog e;

INSERT INTO apta_evidence.lineage_edges
    (edge_id, application_id, from_evidence_id, to_object_type,
     to_object_id, relationship, created_at)
SELECT 'edge_' || right(d.application_id, 3) || '_' || f.factor_sequence,
       d.application_id,
       CASE f.factor_category
           WHEN 'credit' THEN 'evidence_' || right(d.application_id, 3) || '_2'
           WHEN 'capacity' THEN 'evidence_' || right(d.application_id, 3) || '_1'
           WHEN 'collateral' THEN 'evidence_' || right(d.application_id, 3) || '_4'
           ELSE 'evidence_' || right(d.application_id, 3) || '_5'
       END,
       'decision_factor', d.decision_id || ':' || f.factor_sequence,
       'supports', d.created_at
FROM apta_decisioning.underwriting_decisions d
JOIN apta_decisioning.decision_factors f USING (decision_id);

INSERT INTO apta_evidence.execution_records
    (execution_record_id, application_id, workflow_id, sequence_number,
     event_type, actor_ref, safe_payload, payload_sha256,
     previous_record_sha256, record_type, custody_model, created_at)
SELECT 'execution_' || right(wi.application_id, 3) || '_' || ws.step_sequence,
       wi.application_id, wi.workflow_id, ws.step_sequence,
       'workflow.step.' || ws.step_status,
       coalesce(ws.assigned_agent_code, 'human_authority'),
       jsonb_build_object(
           'step_code', ws.step_code,
           'status', ws.step_status,
           'input_commitment', ws.input_commitment_sha256,
           'output_commitment', ws.output_commitment_sha256
       ),
       encode(digest(wi.application_id || ':execution:' || ws.step_sequence, 'sha256'), 'hex'),
       CASE WHEN ws.step_sequence > 1
            THEN encode(digest(wi.application_id || ':execution:' || (ws.step_sequence - 1), 'sha256'), 'hex') END,
       'application_log', 'institution_controlled', coalesce(ws.completed_at, ws.started_at)
FROM apta_agent.workflow_instances wi
JOIN apta_agent.workflow_steps ws USING (workflow_id)
WHERE ws.step_status NOT IN ('queued', 'skipped');

INSERT INTO apta_evidence.protected_handoffs
    (envelope_id, handoff_id, protection_provider, protected_fields,
     plaintext_commitment_sha256, protected_payload_commitment_sha256,
     recipient_ref, roundtrip_verified, platform_contract_id, created_at)
SELECT 'envelope_' || h.handoff_id, h.handoff_id, 'none', '[]'::jsonb,
       h.payload_sha256, NULL, h.to_agent_code, NULL, NULL, h.sent_at
FROM apta_agent.agent_handoffs h;

COMMENT ON TABLE apta_core.applicants IS 'Wholly synthetic applicant identities used only for the local Apta demonstration.';
COMMENT ON TABLE apta_credit.bureau_reports IS 'Wholly synthetic three-bureau response records; no consumer reporting agency was contacted.';
COMMENT ON TABLE apta_compliance.hmda_records IS 'Synthetic, segregated monitoring attributes unavailable to credit and pricing agents.';
