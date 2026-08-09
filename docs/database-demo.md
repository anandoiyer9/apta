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
  field-level provenance.
- `apta_decisioning` — product policy, pricing, AUS results, decisions, reasons,
  and conditions.
- `apta_agent` — agent definitions, workflow steps, real run records, tool calls,
  handoffs, and human-authority tasks.
- `apta_compliance` — ECOA/FCRA/TRID/HMDA/privacy checks and fair-lending review.
- `apta_evidence` — evidence manifests, lineage, conventional execution records,
  and handoff protection metadata.
- `apta_demo` — presentation-friendly read-only views.

The `public` schema contains the compatibility snapshot/document tables currently
used by the Rust API. The normalized operational records are joined through the
same `app_demo_00N` application identifiers.

## Start Apta against PostgreSQL

From the repository directory:

```bash
DATABASE_URL=postgres://anandr@127.0.0.1:5432/apta \
APP_BIND=127.0.0.1:8310 \
APP_CORS_ORIGINS=http://localhost:4310 \
cargo run -p apta-api
```

In a second terminal:

```bash
cd web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8310 npm run dev -- --port 4310
```

Open `http://localhost:4310`.

## Useful DBeaver demo queries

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
