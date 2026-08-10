\set ON_ERROR_STOP on
\pset pager off

SELECT current_database() AS database_name,
       current_user AS connected_as,
       current_setting('server_version') AS postgres_version;

SELECT version, description, success
FROM public._sqlx_migrations
ORDER BY version;

SELECT
    (SELECT count(*) FROM apta_core.applications) AS applications,
    (SELECT count(*) FROM apta_core.applicants) AS applicants,
    (SELECT count(*) FROM apta_documents.documents) AS documents,
    (SELECT count(*) FROM apta_credit.bureau_reports) AS bureau_reports,
    (SELECT count(*) FROM apta_collateral.appraisal_comparables) AS comparables,
    (SELECT count(*) FROM apta_agent.agent_runs) AS agent_runs,
    (SELECT count(*) FROM apta_agent.tool_calls) AS tool_calls,
    (SELECT count(*) FROM apta_agent.agent_handoffs) AS handoffs,
    (SELECT count(*) FROM apta_evidence.execution_records) AS execution_records,
    (SELECT count(*) FROM apta_evidence.receipt_records) AS receipt_records,
    (SELECT count(*) FROM apta_decisioning.verified_facts) AS verified_facts,
    (SELECT count(*) FROM apta_decisioning.calculation_results) AS calculation_results,
    (SELECT count(*) FROM apta_decisioning.agent_recommendations) AS agent_recommendations,
    (SELECT count(*) FROM apta_decisioning.human_determinations) AS human_determinations,
    (SELECT count(*) FROM apta_evidence.graph_verification_runs) AS graph_verification_runs,
    (SELECT count(*) FROM apta_evidence.selective_disclosure_packages) AS disclosure_packages;

SELECT loan_number,
       borrower_name,
       workflow_stage,
       representative_score,
       round(loan_amount_cents / 100.0, 2) AS loan_amount,
       round(contract_price_cents / 100.0, 2) AS purchase_price,
       disposition,
       execution_mode
FROM apta_demo.application_360
ORDER BY loan_number;

SELECT application_id, count(*) AS bureau_count
FROM apta_credit.bureau_reports
GROUP BY application_id
HAVING count(*) <> 3;

SELECT ws.step_id
FROM apta_agent.workflow_steps ws
LEFT JOIN apta_agent.workflow_instances wi USING (workflow_id)
WHERE wi.workflow_id IS NULL;

SELECT ar.agent_run_id
FROM apta_agent.agent_runs ar
LEFT JOIN apta_agent.workflow_steps ws USING (step_id)
WHERE ws.step_id IS NULL;

SELECT d.decision_id
FROM apta_decisioning.underwriting_decisions d
LEFT JOIN apta_evidence.evidence_manifests m
  ON m.application_id = d.application_id
 AND m.manifest_sha256 = d.evidence_manifest_sha256
WHERE m.manifest_id IS NULL;

SELECT receipt_request_id
FROM apta_evidence.receipt_records
WHERE request_envelope ->> 'request_id' <> receipt_request_id
   OR request_envelope ->> 'evidence_commitment' <> evidence_commitment_sha256
   OR request_envelope ->> 'idempotency_key' <> idempotency_key;

SELECT d.determination_id
FROM apta_decisioning.human_determinations d
LEFT JOIN apta_evidence.receipt_records r ON r.decision_id = d.decision_id
WHERE r.receipt_request_id IS NULL
   OR r.receipt_status NOT IN ('issued', 'reconciled')
   OR COALESCE((r.verification_result ->> 'verified')::boolean, FALSE) = FALSE;

SELECT g.verification_run_id
FROM apta_evidence.graph_verification_runs g
LEFT JOIN apta_decisioning.underwriting_decisions d ON d.decision_id = g.decision_id
WHERE d.decision_id IS NULL;
