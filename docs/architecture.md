# Architecture plan

## 1. Design goals

1. Make every application decision replayable from immutable inputs, evidence, rules, models, approvals, and timestamps.
2. Minimize PII exposure by replacing broad data access with purpose-bound references and audited retrieval.
3. Keep calculations, eligibility, pricing, and decision reason selection deterministic and versioned.
4. Let AI accelerate document work and human comprehension without granting it unbounded decision authority.
5. Make the workflow legible to an applicant, processor, underwriter, compliance officer, auditor, and model validator—at different disclosure levels.
6. Survive retries, vendor outages, duplicate messages, and long-running human pauses without losing state.

## Core demo boundary

This is a web application and background workflow system, not a voice or chatbot demo. Do not add telephony, microphones, STT, TTS, audio dependencies, voice lifecycle state, filler generation, or a conversational primary agent to the core build. Users operate through application screens, document/evidence views, workflow controls, and approval queues. See [Core demo](core-demo.md).

## 2. Recommended deployment shape

Start with a modular monolith and two processes:

- `apta-api`: Axum REST/SSE boundary, authentication integration, redacted view models, and commands.
- `apta-worker`: Tokio workflow runner, agent/tool execution, deadline scheduling, and transactional outbox publisher.

Internal Rust crates should own domain boundaries:

- `domain`: application, borrower, workflow, decision, condition, evidence, and approval types.
- `workflow`: explicit state machine, commands, idempotency, retries, deadlines, and compensation.
- `agents`: bounded agent implementations and structured message schemas.
- `policy`: bank overlays, eligibility rules, reason-code ordering, and policy snapshots.
- `calculators`: income, DTI, LTV/CLTV/HCLTV, reserves, and tolerance calculations using decimal arithmetic.
- `pii`: tokenization, masking, data classification, purpose grants, and KMS integration.
- `storage`: PostgreSQL repositories, encrypted object metadata, outbox, and audit ledger.
- `integrations`: credit bureau, verification, fraud, AUS, appraisal/AVM, title, flood, insurance, e-sign, and LOS adapters.
- `observability`: redacted domain events and OpenTelemetry correlation.

Split services later only for isolation or independent scaling: document processing, vendor connectivity, PII broker, model serving, and reporting are the likely first candidates.

### Charaka-derived execution loop

The inner execution loop follows Charaka's proven constellation shape: select only eligible specialists, run independent specialists concurrently, validate strict structured outputs, apply effects through deterministic Rust code, emit every handoff through one trace choke point, and apply post-model output guardrails. The mortgage version persists every step and treats mandatory control failures as workflow blockers. See [Charaka constellation lineage](charaka-lineage.md).

## 3. Control plane and data plane

```mermaid
flowchart TB
    subgraph Control["Control plane"]
        CAT["Agent and tool registry"]
        POL["Versioned policy registry"]
        MOD["Model inventory and approvals"]
        RBAC["Roles, entitlements, purpose grants"]
        CFG["Workflow definitions and feature flags"]
    end

    subgraph Data["Application data plane"]
        CMD["Commands"] --> SM["Durable state machine"]
        SM --> TASK["Purpose-scoped tasks"]
        TASK --> TOOL["Agents and deterministic tools"]
        TOOL --> EVID["Evidence and findings"]
        EVID --> GATE["Approval gates"]
        GATE --> DEC["Decision package"]
    end

    Control --> Data
    Data --> PG[("PostgreSQL + outbox")]
    Data --> OBJ["Encrypted object store"]
    Data --> AUD["Append-only audit export"]
```

Each run pins `workflow_definition_id`, `policy_snapshot_id`, `model_snapshot_id`, `prompt_template_id` where applicable, tool build SHA, and vendor response version. Configuration changes cannot silently alter an in-flight decision.

## 4. Agent contract

Agents exchange typed tasks, not unconstrained chat transcripts. A task contains:

```json
{
  "schema": "apta.agent-task/v1",
  "task_id": "task_...",
  "correlation_id": "corr_...",
  "application_ref": "app_...",
  "from": "mortgage-orchestrator",
  "to": "income-employment",
  "purpose": "calculate_qualifying_income",
  "data_grants": ["grant_timeboxed_..."],
  "evidence_refs": ["evidence_..."],
  "policy_snapshot_id": "policy_...",
  "model_snapshot_id": null,
  "classification": "restricted",
  "required_output_schema": "apta.income-findings/v1",
  "deadline": "..."
}
```

The PII broker resolves a grant only for the named service identity, purpose, fields, application, and time window. The result is returned over an authenticated channel and must not be written to general traces. Agent output carries facts, provenance, confidence, exceptions, and requested approvals—not a hidden final credit opinion.

## 5. Data architecture

Use PostgreSQL as the transactional system of record. It offers strong constraints, transactions across workflow and outbox records, row-level security, mature audit tooling, and straightforward point-in-time recovery. Use JSONB only for immutable vendor payload snapshots and versioned schemas, not as a substitute for a domain model.

Recommended stores:

- PostgreSQL: applications, typed facts, workflow state, tasks, conditions, approvals, decisions, deadlines, policy/model versions, evidence metadata, access logs, outbox, and audit chain.
- Encrypted S3-compatible object store: original documents, rendered pages, generated disclosures, appraisal packages, and exported decision packages. PostgreSQL retains content hash, classification, encryption context, retention class, and object version.
- Optional analytical warehouse: de-identified operations/model monitoring and ring-fenced fair-lending analysis.
- Optional search index: derived, redacted operational search fields only. Never index raw SSNs or full document text.

MongoDB/GridFS can be supported as a demo adapter to mirror Ganak, but it should not be the default production authority. If the requirement is literally “all bytes in a database,” PostgreSQL large objects or Mongo GridFS can work; object storage plus transactional metadata is operationally cleaner for bank-scale immutable documents.

### Core tables

| Area | Tables |
| --- | --- |
| Application | `applications`, `applicants`, `properties`, `loan_requests`, `consents` |
| PII | `pii_tokens`, `pii_access_grants`, `pii_access_events` in a separately controlled schema/service |
| Documents | `documents`, `document_versions`, `document_pages`, `extractions`, `extraction_fields` |
| Verification | `credit_reports`, `employment_verifications`, `income_findings`, `asset_findings`, `fraud_findings`, `valuations` |
| Workflow | `workflow_instances`, `workflow_steps`, `tasks`, `deadlines`, `outbox_events`, `idempotency_keys` |
| Decision | `aus_submissions`, `rule_evaluations`, `decision_candidates`, `decision_factors`, `conditions`, `adverse_action_notices` |
| Human control | `review_cases`, `review_items`, `approval_decisions`, `overrides`, `segregation_checks` |
| Governance | `policy_snapshots`, `model_snapshots`, `prompt_snapshots`, `agent_versions`, `tool_versions` |
| Evidence/audit | `evidence_items`, `evidence_edges`, `trace_spans_redacted`, `audit_events`, `access_events` |

## 6. Durable orchestration

The orchestrator processes commands inside a PostgreSQL transaction:

1. Lock the workflow row by expected version.
2. Validate the command against the explicit state machine and approval policy.
3. Write domain events, state changes, task records, deadlines, and outbox messages atomically.
4. Commit, then let workers claim tasks with `FOR UPDATE SKIP LOCKED`.
5. Require an idempotency key at every external boundary and store the request/response hash.
6. Retry transport failures with bounded backoff; never automatically retry a semantic decline, consent failure, or contradictory evidence.

This provides durable execution without selecting a workflow vendor prematurely. A later Temporal, Restate, or managed-workflow adoption should preserve the same domain commands and event contracts.

## 7. Decision architecture

```mermaid
flowchart LR
    FACTS["Validated facts + evidence"] --> CALC["Deterministic calculators"]
    CALC --> RULES["Versioned eligibility and bank-overlay rules"]
    FACTS --> AUS["Approved external AUS"]
    FACTS --> MODELS["Validated bank models"]
    RULES --> CAND["Decision candidate"]
    AUS --> CAND
    MODELS --> CAND
    CAND --> REASONS["Actual factor / reason-code mapper"]
    CAND --> GATE["Human approval gate"]
    REASONS --> GATE
    GATE --> SIGNED["Signed decision package"]
```

An LLM may turn the signed package into plain-language internal summaries, but it cannot add, remove, or reorder material reasons. Adverse-action text is generated from approved templates and the actual principal reasons persisted by the decision pipeline.

## 8. Web workbench

Use React and TypeScript, retaining Ganak’s productive separation between **Work view** and **Under the hood**.

### Primary views

1. **Pipeline** — applications by stage, SLA/compliance clocks, owner, blockers, and risk/exception count.
2. **Application workspace** — borrower summary with masked PII, document checklist, verified facts, calculations, conditions, and decision status.
3. **Workflow map** — live DAG of agents/tools/handoffs; nodes show status, elapsed time, retries, and safe summaries.
4. **Evidence graph (Pramana)** — click any fact, calculation, condition, or reason to see source document/page/field, extraction version, transformation, and reviewer action.
5. **Approval center** — policy-based queue, conflicts, required role, separation-of-duties check, approve/return/escalate, and signed comment.
6. **Decision explanation** — requested product versus candidate terms, eligibility/AUS output, actual principal reasons, notice preview, and version hashes.
7. **Compliance console** — disclosure clocks, appraisal delivery, adverse-action deadline, consent status, HMDA readiness, and control failures.
8. **Under the hood (Samvada)** — redacted message envelopes, tool calls, model calls, database writes, policy evaluations, and audit receipts.

### Disclosure modes

- Applicant: plain-language status, requested items, disclosures, conditions, notices, and document access.
- Processor: operational facts and documents, masked high-risk PII by default.
- Underwriter: full decision evidence needed for the assigned case, with audited just-in-time unmasking.
- Compliance/Fair Lending: ring-fenced monitoring data and population-level tests; protected-class monitoring data is not exposed to decision agents.
- Auditor/Model Validator: immutable replay package, versions, approvals, and controlled samples.

Stream only redacted domain events to the browser through SSE. A UI click requesting raw evidence is a separate authorized command with purpose capture and an access event.

## 9. Threat and failure boundaries

- Prompt injection: documents are untrusted data; tool access is allow-listed and document text cannot alter system policy.
- Data exfiltration: egress-deny by default, field-level prompt allow-list, DLP inspection, no general internet tool for agents handling applicant data.
- Cross-application leakage: per-application authorization checks, tenant/institution keys, row-level security, and cache partitioning.
- Hallucinated evidence: every extracted or generated claim must point to evidence; unsupported claims fail schema validation.
- Duplicate vendor calls: idempotency keys and stored request hashes.
- Stale data: each fact has `as_of`, source, version, expiration policy, and supersession link.
- Human automation bias: reviewers see contradictory/negative evidence, must select a rationale, and cannot approve their own prohibited override.
- Invisible policy drift: immutable snapshots and champion/challenger testing before activation.

## 10. Production boundary

Do not connect real customer data until the bank has approved the data inventory, threat model, retention schedule, vendor agreements, model classification, validation plan, incident response, fair-lending testing, and human authority matrix. Development and demos use synthetic applicants only.
