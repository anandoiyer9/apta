# Apta Mortgage Operations

**Apta** is a Rust-first, explainable mortgage loan-manufacturing control plane. The name is derived from Sanskrit *āpta*—trusted, reliable, or authoritative—while reading as a compact enterprise product name. It demonstrates how bounded AI specialists, deterministic policy and calculation services, approved agency AUS integrations, and accountable humans can cooperate without turning a language model into a lender.

The banker-facing operating surface follows an **80-application retail conventional purchase portfolio** across unprocessed, processing, human-review, approved, declined, and compliance-investigation queues. Cases span conforming and high-balance properties in San Francisco, San Jose, Dallas, Miami, Tampa, and Brooklyn. Every applicant, address, document, bureau response, identifier, and decision is deterministic synthetic data stored in PostgreSQL.

> This is a reference implementation and demonstration—not a production LOS, lender policy, credit decision, compliance conclusion, or legal advice. Production deployment requires bank Credit Risk, Compliance, Fair Lending, Legal, Information Security, Model Risk Management, third-party risk, and independent validation.

## What is implemented

- A typed Rust mortgage domain model covering application facts, pricing, appraisal/title/flood, AUS findings, calculations, conditions, deadlines, approvals, evidence lineage, closing/delivery readiness, and QC.
- A durable state machine that prevents required control gates from being skipped.
- Concurrent Tokio specialist execution with strict task/outcome schemas and graceful degradation.
- Deterministic material-change propagation, stale-finding invalidation, decision-version pinning, and replay.
- Human approval commands with optimistic concurrency, role authority, required rationale, and separation of duties.
- Provider-independent principal, authority, evidence-commitment, receipt, verification, and lifecycle contracts with a deterministic `mock-local` provider. The mock algorithm is explicitly non-cryptographic.
- A live mortgage-application submission slice with server-resolved borrower authority, required-section and consent validation, active permissible purpose, optimistic concurrency, command idempotency, immutable application versions, a transactional `ApplicationSubmitted` event/outbox, frozen evidence, and commit-then-reconcile receipt handling.
- A live underwriting-decision slice that persists verified facts, deterministic LTV/DTI/housing/reserve calculations, versioned policy findings, an AUS-style simulation, a non-authoritative agent recommendation, and an authorized human determination as separate immutable layers.
- Human determination controls for approve, approve-with-conditions, suspend, and deny; stable customer-facing adverse-action reason codes; senior-authority overrides; and fail-closed receipt issuance before the final lending event can commit.
- A database-derived evidence explorer that traverses source artifacts through claims, calculations, policy/model outputs, the agent recommendation, human authority, domain events, and both verified receipts. It includes non-mutating tamper, missing-receipt, and broken-link challenges plus persisted purpose-bound selective disclosure.
- PostgreSQL JSONB snapshots, append-only safe audit events, and automatic migrations; an in-memory seeded mode runs without infrastructure.
- Axum REST endpoints and a server-sent-event stream for redacted case activity.
- A responsive mortgage operations workbench with pipeline, loan workspace, workflow map, evidence graph, approval center, compliance/delivery console, and under-the-hood event wire.
- On `weilliptic-v2`, a live Weilliptic adapter issues wallet-authorized WeilChain receipt transactions and persists a commitment-only Cerebrum StepAgent pause at human underwriting authority. Handoff protection is provider-neutral: it can use TCrypt when the applet exists, or a separately identified bank-controlled AES-256-GCM/HKDF-SHA256 envelope when TCrypt is unavailable. There is no local receipt fallback.
- A Charaka-style agent communication ledger on the operational workflow screen. Its live proof action encrypts every persisted handoff field, obtains a real Weilliptic Auditor receipt for every ciphertext-bound handoff, and durably projects the protected payload, receipt ID/location, and cryptographic commitments into PostgreSQL. A fresh repository read must reproduce the proof before the UI labels it finalized.
- Database-derived work queues for 80 applications, with search, pagination, assignment, stage age, SLA, credit, ratios, conditions, and compliance signals.
- A live seven-agent operational workflow covering document intelligence, three-bureau credit, income and employment, appraisal and local comparables, actuarial risk/pricing, compliance, and grounded decision explanation. Six persisted handoffs lead to a separate human-authority step.
- Loan-officer and senior-underwriter workspaces with source-document inspection, three individual bureau reports, deterministic DTI/LTV, appraisal comparables, APOR/HPML context, applied policy retrievals, separation of duties, and final approve/decline/suspend controls.
- Compliance investigations for challenged declines, including the consumer allegation, specific adverse-action reasons, decision factors, source evidence, policy/RAG results, protected-monitoring-data isolation, similarly situated approved comparators, pricing deltas, and conventional evidence-custody limitations.
- Offline, deterministic synthetic scenarios—no third-party credentials or model spend required.
- No voice, phone, microphone, audio, speech, or conversational primary-agent surface.

## Product boundary

Language models may classify documents, propose typed extractions, reconcile evidence, and draft grounded reviewer summaries. They cannot approve, decline, counteroffer, price, waive conditions, or create material adverse-action reasons.

```mermaid
flowchart LR
    UI["Mortgage operations workbench"] --> API["Rust / Axum control plane"]
    API --> WF["Durable orchestrator"]
    WF --> AG["Bounded specialists"]
    AG --> CALC["Deterministic calculators & policy"]
    AG --> AUS["Controlled DU adapter"]
    CALC --> GATE["Human authority gate"]
    AUS --> GATE
    WF --> EVT["Redacted event & evidence ledger"]
    EVT --> UI
    WF --> PG[("PostgreSQL")]
```

## Run it

Prerequisites: Rust 1.97.1, Node.js 22.13+, npm, and PostgreSQL 15+ for the full operating portfolio.

Initialize the pinned WADK submodule after cloning the Weilliptic branch:

```bash
git submodule update --init --recursive
```

Terminal 1:

```bash
cargo run -p apta-api
```

Without `DATABASE_URL`, the API starts in a limited in-memory development mode. The operational queues, document corpus, agent communications, decisions, and compliance investigations require PostgreSQL:

```bash
export DATABASE_URL=postgres://anandr@127.0.0.1:5432/apta
cargo run -p apta-api
```

Terminal 2:

```bash
cd web
npm install
npm run dev
```

Open the local URL printed by the web development server. The workbench reports whether it reached the Rust API at `http://127.0.0.1:8080`; operational actions fail visibly if the API is unavailable and are never synthesized in the browser.

If the default ports are occupied, run the API and UI on a dedicated pair:

```bash
APP_BIND=127.0.0.1:8310 APP_CORS_ORIGINS=http://127.0.0.1:4310 cargo run -p apta-api
cd web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8310 npm run dev -- --hostname 127.0.0.1 --port 4310
```

Alternatively, with Docker available:

```bash
docker compose up --build
```

## Demonstration script

1. Open **Application intake** and review synthetic application `APT-10502` as borrower Maya Thompson. Show all nine completed sections, five active consents, FCRA permissible purpose, masked identity fields, the Oakland property, and committed document versions. Certify and submit it, then inspect the immutable application version, evidence manifest, `ApplicationSubmitted` event, transactional outbox, and verified receipt. Switch to loan officer Maya Chen to show server-resolved staff authority and the receipt-reconciliation control.
2. Open **Decision workspace** as Maya Chen and run underwriting. Show the six persisted specialist runs, three-bureau representative score, deterministic `75.00%` LTV and DTI, five policy findings, current AUS-style output, and the decision agent stopping at human authority.
3. Switch to **Decision agent** and show that the server rejects a final determination. Switch to senior underwriter Robert Ellis, review the pinned versions and condition, then commit the human conditional approval. The action cannot commit until its synchronous fail-closed receipt verifies.
4. Open **Evidence graph**. Traverse the stored path from restricted source commitments through verified claims, calculations and policy, the model output, recommendation, human determination, domain events, and both receipt signatures. Run the modified-copy, missing-receipt, and broken-link challenges, then create a regulator disclosure package that omits restricted applicant values.
5. Start in **Loan pipeline** as Maya Chen. Contrast the database-backed **Not processed** and **Awaiting sign-off** queues. Open an unprocessed application and select **Start review**; the workflow executes seven bounded agents, persists six communications, and creates a human-authority task.
6. In **Loan workspace**, inspect the three bureau reports, DTI/LTV, appraisal and local comparables, pricing/APOR assessment, source documents, decision factors, and the exact versioned policy sections retrieved for the file.
7. In **Workflow map**, open the agent communication blocks. Run live protection so each real handoff replaces its readable representation with a ciphertext envelope and gains a Weilliptic Auditor receipt that binds the protected-payload commitment.
8. In **Approval center**, switch between Maya Chen and Robert Ellis to demonstrate separation of duties. Only Robert can issue the final credit determination; a decline requires a cataloged, applicant-facing adverse-action reason.
9. Open **Compliance** to investigate Isabella Carter's challenged decline. Review the allegation, source-linked adverse reason, policy retrievals, protected-attribute firewall, three matched approvals, document corpus, and the receipt-backed evidence chain.
10. Finish in **Under the hood**. Contrast the main branch's institution-custodied logs and readable authorized-runtime handoffs with this branch's encrypted payloads, real Weilliptic receipts, and durable Cerebrum human gate.

On `weilliptic-v2`, **Under the hood** is a live evidence workspace rather than a static
comparison. Its actions call the Rust API to issue Weilliptic receipts around encrypted
current agent handoffs and open the durable Cerebrum human gate. Values remain in an
awaiting state until those external operations return successfully.

For the two-browser presentation, use the exact worktree and port commands in the
[branch comparison guide](docs/branch-comparison.md).

## HTTP surface

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `GET` | `/api/health` | Service and persistence status |
| `GET` | `/api/platform` | Product boundary and authority principles |
| `GET` | `/api/weilliptic/status` | Weilliptic SDK pin, configured public contracts, wallet identity, and process-local live-verification state |
| `GET` | `/api/portfolio` | Pipeline metrics and case summaries |
| `GET` | `/api/operations/queues` | Paginated operational queues and portfolio counts; requires principal identity |
| `GET` | `/api/operations/applications/{id}` | Loan-officer decision file with documents, bureaus, agents, policy, pricing, and evidence custody |
| `POST` | `/api/operations/applications/{id}/process` | Execute the live bounded-agent workflow and open human review |
| `POST` | `/api/operations/applications/{id}/determine` | Authorized final human determination with specific decline reasons |
| `GET` | `/api/operations/applications/{id}/compliance` | Compliance investigation, fair-lending comparators, complaint, and adverse-action review |
| `GET` | `/api/applications/{id}` | Complete synthetic case workspace |
| `GET` | `/api/applications/{id}/agent-communications` | Database projection of agent-to-agent handoffs, data-in-flight posture, and action evidence |
| `POST` | `/api/applications/{id}/agent-communications` | Protect and Weilliptic-receipt every persisted handoff; persist only after the complete proof set finalizes |
| `GET` | `/api/applications/{id}/submission` | Borrower/operator submission workspace; requires `X-Apta-Principal-Id` |
| `POST` | `/api/applications/{id}/submission` | Idempotent borrower submission; requires principal, expected-version, idempotency, and correlation headers |
| `POST` | `/api/applications/{id}/submission/receipt/reconcile` | Authorized operator receipt reconciliation |
| `GET` | `/api/applications/{id}/underwriting` | Authorized underwriting workspace with persisted analysis and determination |
| `POST` | `/api/applications/{id}/underwriting/evaluate` | Idempotent bounded-agent evaluation against an expected aggregate version |
| `POST` | `/api/applications/{id}/underwriting/determine` | Authorized human determination; overrides require senior authority and final receipt is fail-closed |
| `POST` | `/api/applications/{id}/underwriting/receipt/reconcile` | Authorized recommendation-receipt reconciliation |
| `GET` | `/api/applications/{id}/evidence-graph` | PII-withheld graph projected from stored decision lineage |
| `POST` | `/api/applications/{id}/evidence-graph/verify` | Persist a live graph verification result |
| `POST` | `/api/applications/{id}/evidence-graph/challenge` | Persist a non-mutating tamper, missing-receipt, or broken-link challenge result |
| `POST` | `/api/applications/{id}/evidence-graph/disclosures` | Create a persisted purpose-bound selective-disclosure package |
| `POST` | `/api/applications/{id}/run` | Concurrent deterministic constellation replay |
| `POST` | `/api/applications/{id}/weilliptic/handoffs` | Protect and authorized-edge round-trip-verify the current application handoffs with the configured provider |
| `POST` | `/api/applications/{id}/weilliptic/cerebrum/start` | Run the mortgage StepAgent and persist its pending human-authority context |
| `POST` | `/api/applications/{id}/weilliptic/cerebrum/resume` | Attach a human-decision commitment and resume the durable flow |
| `GET` | `/api/applications/{id}/weilliptic/cerebrum/{flow_id}` | Read the commitment-only persisted Cerebrum context |
| `POST` | `/api/applications/{id}/approvals` | Versioned human approval command |
| `GET` | `/api/events` | Redacted SSE event stream |

The workflow-run response includes the persisted receipt lifecycle for
`mortgage.workflow.replay_requested.v1`. On `main`, the provider is `mock-local`
and the algorithm is labeled `mock_sha256_not_a_signature`; it demonstrates
canonical binding, idempotency, verification, failure status, and provider
substitution without claiming external finality or legal non-repudiation. See
[ADR 0002](docs/decisions/0002-receipt-issuance-policy.md).

On `weilliptic-v2`, the same provider-independent receipt contract is fulfilled by
`weilliptic-weilchain`; issuance completes only after WADK returns finalized Auditor evidence,
including its receipt ID and storage location. See the
[live Weilliptic integration guide](docs/weilliptic-live-integration.md).

## Repository map

```text
apps/api/                 Axum HTTP/SSE control plane
crates/domain/            Mortgage types and explicit state machine
crates/orchestrator/      Specialist contracts, replay, gates, approvals
crates/storage/           In-memory and PostgreSQL repositories
crates/weilliptic/        Live receipts, provider-neutral handoff protection, and Cerebrum adapter
applets/                  Deployable Apta mortgage StepAgent
migrations/               PostgreSQL schema migrations
web/                      Non-voice mortgage operations workbench
fixtures/synthetic/       Synthetic-only scenario boundary
docs/                     Architecture, workflow, security, and roadmap
```

## Verify it

```bash
cargo fmt --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
WEILLIPTIC_LIVE_TEST=1 cargo test -p apta-weilliptic -- --ignored --nocapture
cd web
npm test
npm run lint
```

The key design documents are [real-agentic mortgage rebuild](docs/real-agentic-mortgage-rebuild.md), [core demo](docs/core-demo.md), [mortgage workflow](docs/mortgage-workflow.md), [architecture](docs/architecture.md), [security and compliance](docs/security-and-compliance.md), [live Weilliptic integration](docs/weilliptic-live-integration.md), [branch comparison](docs/branch-comparison.md), and [Charaka lineage](docs/charaka-lineage.md).

For the normalized local PostgreSQL schemas, DBeaver connection, verification,
and presentation queries, see the [Apta database demo guide](docs/database-demo.md).

The product, Rust packages, API service, environment variables, and active PostgreSQL database use the Apta identity. Historical Git references may still contain the former project name.

## Security stance

- Raw SSNs, full account numbers, bureau payloads, document bodies, and unbounded prompts do not belong in agent envelopes, browser events, logs, metrics, or audit summaries.
- Agents receive opaque application/evidence references and minimum purpose-scoped data grants.
- Documents are untrusted input. Their contents cannot expand tool access or alter system policy.
- Protected-class monitoring data belongs in a separately permissioned fair-lending environment and is unavailable to decision agents.
- Every material decision pins workflow, policy, product, pricing, AUS adapter, model/tool, data snapshot, evidence manifest, human authority, and receipt commitments.
- Real customer data must not be connected until the institution completes its data inventory, threat model, access model, retention/legal-hold plan, vendor review, model validation, fair-lending testing, and incident-response work.
