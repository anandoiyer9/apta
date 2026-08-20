# Apta local PostgreSQL demo

The local operational database is named `apta`. It is already created and seeded
on the Postgres.app instance at `127.0.0.1:5432` for local user `anandr`.

All borrower identities, account tokens, bureau records, documents, addresses,
properties, and decisions are deterministic synthetic demonstration data. The
relationships and calculations are designed to behave like a mortgage loan file.

## Connect with DBeaver

Use a PostgreSQL connection with:

| Setting | Value |
| --- | --- |
| Host | `127.0.0.1` |
| Port | `5432` |
| Database | `apta` |
| Username | `anandr` |
| Password | Leave blank for the current local Postgres.app trust configuration |

After connecting, refresh the database and expand **Schemas**. The application
schemas are:

- `apta_core` — applicants, applications, consent, property, requested loan,
  employment, income, assets, and liabilities.
- `apta_credit` — the three individual bureau reports, tri-merge score, and credit
  agent findings.
- `apta_collateral` — appraisals, comparable sales, title, flood, insurance, and
  project checks.
- `apta_documents` — document inventory, versions, extraction jobs, and
  field-level provenance. `document_contents` holds the synthetic source text
  and extracted fields displayed by the controlled document viewer.
- `apta_decisioning` — immutable decision inputs, verified facts, deterministic
  calculations, product policy findings, AUS-style outputs, agent
  recommendations, human determinations, stable reasons, and conditions.
- `apta_agent` — agent definitions, workflow steps, real run records, tool calls,
  handoffs, and human-authority tasks.
- `apta_compliance` — ECOA/FCRA/TRID/HMDA/privacy checks, versioned policy
  documents and sections, policy retrievals, APOR/HPML pricing assessments,
  complaints, matched-file comparators, protected monitoring data, and
  fair-lending investigations.
- `apta_evidence` — frozen evidence manifests, lineage, receipt lifecycle,
  graph-verification runs, selective-disclosure packages, conventional execution
  records, and handoff protection metadata.
- `apta_demo` — presentation-friendly read-only views, including
  `operational_queue`, the source for every default work-queue row.

The `public` schema retains compatibility portfolio snapshots and document bytes.
The live `APT-10502` submission, underwriting, human determination, and evidence
graph use the normalized `apta_*` schemas transactionally.

## Start Apta against PostgreSQL

From the repository directory:

```bash
DATABASE_URL=postgres://anandr@127.0.0.1:5432/apta \
APP_BIND=127.0.0.1:8310 \
APP_CORS_ORIGINS=http://127.0.0.1:4310 \
cargo run -p apta-api
```

In a second terminal:

```bash
cd web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8310 npm run dev -- --hostname 127.0.0.1 --port 4310
```

Open `http://127.0.0.1:4310`.

The default workflow demonstration starts in **Loan pipeline**. The seed contains
exactly 80 normalized applications distributed across not-processed, processing,
human-review, approved, and declined queues. As Maya Chen, start a not-processed
file; the API persists seven agent runs, six handoffs, conventional execution
records, a recommendation, decision factors, policy retrievals, compliance
checks, and a human-authority task. Use **Approval center** as Robert Ellis to
record the final determination. Use **Compliance** to open the seeded challenged
decline for `app_ops_067`.

For a clean end-to-end run, open **Application intake**, submit `APT-10502`,
continue to **Decision workspace**, run the specialist evaluation, switch to
Robert Ellis to issue the human determination, and finish in **Evidence graph**.
The seeded local row intentionally starts at `application_in_progress` so every
material record shown in that demonstration is created by the live actions.

## Useful DBeaver demo queries

Operational queue counts:

```sql
SELECT queue_category, count(*)
FROM apta_demo.operational_queue
GROUP BY queue_category
ORDER BY queue_category;
```

Applications awaiting human sign-off:

```sql
SELECT loan_number, borrower_name, city, state_code, loan_amount_cents / 100.0 AS loan_amount,
       representative_score, calculated_dti_bps / 100.0 AS dti_percent,
       calculated_ltv_bps / 100.0 AS ltv_percent, proposed_disposition,
       assigned_owner, due_at
FROM apta_demo.operational_queue
WHERE queue_category = 'human_review'
ORDER BY due_at, loan_number;
```

Applications not yet processed:

```sql
SELECT application_id, loan_number, borrower_name, property_address_masked,
       loan_amount_cents / 100.0 AS loan_amount, risk_tier, assigned_owner
FROM apta_demo.operational_queue
WHERE queue_category = 'unprocessed'
ORDER BY stage_age_hours DESC;
```

Portfolio summary:

```sql
SELECT
    loan_number,
    borrower_name,
    workflow_stage,
    property_address,
    city,
    state_code,
    round(loan_amount_cents / 100.0, 2) AS loan_amount,
    round(contract_price_cents / 100.0, 2) AS purchase_price,
    round(appraised_value_cents / 100.0, 2) AS appraised_value,
    representative_score,
    calculated_dti_bps / 100.0 AS dti_percent,
    calculated_ltv_bps / 100.0 AS ltv_percent,
    note_rate_bps / 100.0 AS note_rate_percent,
    disposition,
    open_conditions,
    open_human_tasks
FROM apta_demo.application_360
ORDER BY loan_number;
```

Three-bureau credit-agent result:

```sql
SELECT *
FROM apta_credit.v_tri_merge_scores
ORDER BY loan_number;
```

Agent workflow for the San Francisco high-balance case:

```sql
SELECT
    step_sequence,
    step_code,
    agent_name,
    step_status,
    agent_run_id,
    duration_ms,
    safe_summary,
    policy_snapshot_id,
    model_snapshot_id
FROM apta_demo.agent_workflow
WHERE application_id = 'app_demo_001'
ORDER BY step_sequence;
```

Readable inter-agent payloads in the conventional path:

```sql
SELECT
    sequence_number,
    from_agent_code,
    to_agent_code,
    purpose,
    payload_mode,
    payload_safe_view,
    contains_restricted_fields,
    tcrypt_envelope_id,
    sent_at
FROM apta_agent.agent_handoffs
WHERE workflow_id = 'workflow_001'
ORDER BY sequence_number;
```

Decision rationale and policy evidence:

```sql
SELECT *
FROM apta_demo.decision_audit
WHERE application_id = 'app_demo_001';
```

Fair-lending reproducibility review:

```sql
SELECT *
FROM apta_demo.fair_lending_cases
ORDER BY opened_at;
```

Conventional mutable operational log chain:

```sql
SELECT
    sequence_number,
    event_type,
    actor_ref,
    record_type,
    custody_model,
    left(previous_record_sha256, 12) AS previous_hash,
    left(payload_sha256, 12) AS payload_hash,
    external_receipt_id,
    signature_algorithm,
    created_at
FROM apta_evidence.execution_records
WHERE application_id = 'app_demo_001'
ORDER BY sequence_number;
```

Provider-independent receipt lifecycle records created by live workflow replay
requests:

```sql
SELECT
    receipt_request_id,
    application_id,
    action,
    provider_code,
    handling_mode,
    failure_policy,
    receipt_status,
    receipt_id,
    verification_result ->> 'verified' AS verified,
    created_at,
    updated_at
FROM apta_evidence.receipt_records
ORDER BY created_at DESC;
```

The live underwriting layers for `APT-10502`:

```sql
SELECT 'verified_fact' AS layer, fact_code AS artifact, fact_status AS status,
       fact_commitment_sha256 AS commitment, verified_by AS principal
FROM apta_decisioning.verified_facts
WHERE application_id = 'app_submit_001'
UNION ALL
SELECT 'calculation', calculation_code, result_integer::text,
       calculation_commitment_sha256, calculation_version
FROM apta_decisioning.calculation_results
WHERE application_id = 'app_submit_001'
UNION ALL
SELECT 'policy', finding_code, finding_result,
       evaluation_commitment_sha256, policy_bundle_version
FROM apta_decisioning.policy_evaluations
WHERE application_id = 'app_submit_001'
ORDER BY layer, artifact;
```

Agent recommendation and accountable human determination:

```sql
SELECT r.recommendation_id,
       r.recommended_outcome,
       r.agent_code,
       r.policy_bundle_version,
       r.model_manifest_version,
       h.determination_id,
       h.outcome AS human_outcome,
       h.authority_snapshot -> 'principal' ->> 'id' AS human_principal,
       h.override_applied,
       rr.receipt_id,
       rr.verification_result ->> 'verified' AS receipt_verified
FROM apta_decisioning.agent_recommendations r
JOIN apta_decisioning.human_determinations h
  ON h.recommendation_id = r.recommendation_id
JOIN apta_evidence.receipt_records rr
  ON rr.decision_id = h.decision_id
WHERE r.application_id = 'app_submit_001';
```

Evidence-graph verification and selective-disclosure history:

```sql
SELECT verification_run_id, challenge_mode, verification_status,
       node_count, edge_count, failures, graph_commitment_sha256, checked_at
FROM apta_evidence.graph_verification_runs
WHERE application_id = 'app_submit_001'
ORDER BY checked_at;

SELECT disclosure_id, purpose, recipient, disclosed_node_ids,
       omitted_node_count, package_commitment_sha256, created_at
FROM apta_evidence.selective_disclosure_packages
WHERE application_id = 'app_submit_001'
ORDER BY created_at;
```

On `main`, `provider_code = 'mock-local'` is deterministic test infrastructure.
Its `mock_sha256_not_a_signature` value is not a production signature or an
externally finalized Weilliptic receipt.

Document extraction provenance:

```sql
SELECT
    d.document_type,
    d.document_status,
    v.file_name,
    v.page_count,
    e.extraction_status,
    e.overall_confidence_bps / 100.0 AS confidence_percent,
    f.field_name,
    f.field_value_masked,
    f.validation_status
FROM apta_documents.documents d
JOIN apta_documents.document_versions v USING (document_id)
JOIN apta_documents.extraction_jobs e ON e.document_id = v.document_id
                                      AND e.document_version = v.version
JOIN apta_documents.extracted_fields f USING (extraction_id)
WHERE d.application_id = 'app_demo_001'
ORDER BY d.document_type, f.field_name;
```

## Verification

Run the checked-in verification query:

```bash
/Applications/Postgres.app/Contents/Versions/latest/bin/psql \
  --host=127.0.0.1 --username=anandr --dbname=apta \
  --file=scripts/verify-apta-database.sql
```

The legacy database has deliberately not been deleted. It is a recovery copy
only; all new Apta work should use database `apta`.
