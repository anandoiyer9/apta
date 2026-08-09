# Apta current-state assessment

Assessment date: 2026-08-04

Repository: `https://github.com/anandoiyer9/apta`

Baseline: `main` at `4ce7fc1a9627` (`checkpoint-main-2026-08-04-apta-postgres`, `v0.8.0-apta-postgres`)

This report compares the implementation with the supplied `CODEX.md`, `ARCHITECTURE.md`, `APTA_PRODUCT_SPEC.md`, and `IMPLEMENTATION_PLAN.md`. It describes behavior verified in the repository; target-state documents are not treated as implemented behavior.

## Executive decision: keep this repository

Continue Apta in this repository. Do not start a replacement repository.

The existing `main` branch contains useful, coherent foundations: a Rust workspace, explicit mortgage workflow states, bounded agent interfaces, Axum APIs, PostgreSQL migrations, a realistic-looking operator workbench, synthetic cases, and a passing test/build baseline. Those assets align with the supplied product specification closely enough to evolve in place. A new repository would discard working presentation and domain scaffolding without removing the actual work: replacing fixtures with authoritative data, making workflow execution durable, implementing real tools and model calls, and enforcing security and trust contracts.

The implementation should proceed on short feature branches created from `main`, merged back after each complete vertical slice. Once the conventional Apta build is complete and tagged, create the requested Weilliptic comparison branch from that exact tag. The Weilliptic branch should add a provider implementation, not fork mortgage policy, commands, or workflow behavior. The supplied architecture's `ReceiptProvider` boundary is the appropriate seam.

A separate repository would be appropriate for Anvia, because the supplied architecture defines it as a separate bounded product. It is not appropriate for rebuilding Apta.

## Overall finding

Apta is currently a polished reference prototype, not yet a live agentic mortgage-origination application.

The strongest implemented pieces are the Rust domain vocabulary, a basic state machine, a narrow agent task/outcome interface, a human-review concept, normalized PostgreSQL schemas, realistic synthetic records, and the operator UI design. The central weakness is that these pieces do not form one authoritative execution path:

1. The browser renders hard-coded TypeScript cases and creates progress, decisions, events, and receipt-like identifiers locally.
2. The Rust API executes eight delayed, prewritten specialists and stores a serialized aggregate in `public.application_snapshots`.
3. The normalized `apta_*` tables contain a second, richer seeded representation, but the API and workflow do not read or update it.

That three-way split is the first credibility problem to remove.

## 1. Actual technology stack and run commands

### Stack

| Area | Actual implementation | Evidence |
| --- | --- | --- |
| Language/toolchain | Rust 1.97.1, edition 2024, Cargo workspace | [`Cargo.toml`](Cargo.toml), [`rust-toolchain.toml`](rust-toolchain.toml) |
| HTTP runtime | Axum 0.8 on Tokio; JSON REST and broadcast-based SSE | [`apps/api/src/lib.rs`](apps/api/src/lib.rs#L24) |
| Domain/orchestration | Rust crates for domain, orchestrator, and storage | [`Cargo.toml`](Cargo.toml), [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs), [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs) |
| Persistence | SQLx 0.8 with PostgreSQL; in-memory fallback when `DATABASE_URL` is absent | [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs#L30), [`apps/api/src/lib.rs`](apps/api/src/lib.rs#L24) |
| Database | PostgreSQL 17 in Docker; the verified local instance is PostgreSQL 18.3 via Postgres.app | [`docker-compose.yml`](docker-compose.yml#L1), [`docs/database-demo.md`](docs/database-demo.md) |
| Web | React 19.2, TypeScript 5.9, Tailwind 4; Vinext 0.0.50/Vite-based Next-compatible build | [`web/package.json`](web/package.json) |
| Deployment | Local processes or Docker Compose; no infrastructure-as-code or production deployment manifests | [`README.md`](README.md#L40), [`docker-compose.yml`](docker-compose.yml) |
| External systems | No live LOS, bureau, AUS, appraisal, pricing, object store, KMS, identity provider, model provider, or Weilliptic provider on `main` | [`.env.example`](.env.example), [`docs/roadmap.md`](docs/roadmap.md) |

There is one executable server process, `apta-api`. The target `apta-worker` process described in [`docs/architecture.md`](docs/architecture.md) does not exist yet.

### Local run commands

Memory-backed API:

```bash
cd /Users/anandr/Documents/GitHub/apta
cargo run -p apta-api
```

PostgreSQL-backed API on the established Apta demo port:

```bash
cd /Users/anandr/Documents/GitHub/apta
DATABASE_URL=postgres://anandr@127.0.0.1:5432/apta \
APP_BIND=127.0.0.1:8310 \
APP_CORS_ORIGINS=http://localhost:4310 \
cargo run -p apta-api
```

Web workbench:

```bash
cd /Users/anandr/Documents/GitHub/apta/web
npm install
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8310 npm run dev -- --port 4310
```

Docker alternative:

```bash
cd /Users/anandr/Documents/GitHub/apta
docker compose up --build
```

These commands are also documented in [`README.md`](README.md#L40) and [`docs/database-demo.md`](docs/database-demo.md).

### Verification performed

The following passed against the assessed baseline:

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd web
npm test
npm run lint
psql -X -v ON_ERROR_STOP=1 \
  -d postgres://anandr@127.0.0.1:5432/apta \
  -f scripts/verify-apta-database.sql
```

Results:

- 11 Rust unit tests passed: 2 API, 2 domain, 4 orchestrator, and 3 storage tests.
- Rust formatting and warning-denying Clippy passed.
- The web production build completed; 2 rendered-HTML tests passed; ESLint passed.
- PostgreSQL migrations 1 through 5 were present and successful.
- Database verification found 6 applications, 6 applicants, 48 documents, 18 bureau reports, 15 comparables, 69 agent runs, 69 tool calls, 20 handoffs, and 74 execution records, with no orphan checks returned by the verification script.

The tests establish that the prototype is internally buildable. They do not establish that the UI uses the API, that agents perform real work, or that command/audit guarantees are durable.

## 2. Current architecture and major modules

### Actual runtime shape

```text
React/Vinext single-page workbench
  ├─ authoritative display data: web/app/demo-data.ts
  ├─ health check: GET /api/health
  ├─ optional fire-and-forget: POST /api/applications/{id}/run
  └─ browser timers/local state create visible progress, approval, and events

Axum apta-api
  ├─ GET queries and POST workflow/approval commands
  ├─ LoanEngine
  │   ├─ eight ScriptedAgent implementations
  │   ├─ in-process concurrent JoinSet
  │   ├─ in-process broadcast SSE
  │   └─ hard-coded workflow effects and approval gate
  └─ CaseRepository
      ├─ MemoryCaseRepository: hard-coded Rust aggregates
      └─ PostgresCaseRepository: public JSONB snapshots, placeholder document bytes,
         and separate audit rows

Parallel, currently non-authoritative data model
  └─ normalized apta_core / credit / collateral / documents / decisioning /
     agent / compliance / evidence schemas populated by deterministic seed SQL
```

### Major modules

| Module | What it actually owns | Current limitation |
| --- | --- | --- |
| [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs) | Workflow stages, agents, case read model, conditions, evidence, decisions, approvals, portfolio types | One large display-oriented aggregate; many financial values are strings; no currency type, command identity, authority snapshot, or application-submission aggregate |
| [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs) | Agent task/outcome contracts, portfolio projection, workflow replay, basic role/SoD checks, event broadcast | Agents return prewritten results after sleeps; state is not durable task orchestration; material effects are hard-coded |
| [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs) | Memory and PostgreSQL implementations of `CaseRepository`; hard-coded Rust cases | PostgreSQL implementation reads/writes only the JSONB compatibility aggregate and placeholder objects, not normalized mortgage tables |
| [`apps/api/src/lib.rs`](apps/api/src/lib.rs) | Health/platform/portfolio/application/run/approval endpoints and SSE | No authentication, authorization middleware, idempotency contract, correlation contract, or application-scoped event subscription |
| [`web/app/page.tsx`](web/app/page.tsx) | All seven operator views in one client route | Does not hydrate portfolio or cases from the API; does not subscribe to SSE; approvals are local-only |
| [`web/app/demo-data.ts`](web/app/demo-data.ts) | Six browser cases, nine displayed agents, evidence, conditions, events, market labels | It is the UI's real data source and duplicates both the Rust fixture and normalized database |
| [`migrations/`](migrations) | Compatibility tables, normalized schemas, and deterministic demo seed | Rich normalized data is disconnected from runtime commands; no outbox or provider reconciliation tables |

The explicit stage transition model is useful and tested, but it is narrower than the supplied lifecycle. Current stages are defined in [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs#L10). The large current aggregate is defined at [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs#L512).

### HTTP routes

The router exposes:

| Method | Path | Actual behavior |
| --- | --- | --- |
| `GET` | `/api/health` | Reports process and persistence mode |
| `GET` | `/api/platform` | Returns static product-boundary text |
| `GET` | `/api/portfolio` | Projects summaries from the repository's JSONB aggregates |
| `GET` | `/api/applications/{id}` | Returns the complete serialized aggregate |
| `POST` | `/api/applications/{id}/run` | Runs the in-process scripted replay and persists the changed aggregate |
| `POST` | `/api/applications/{id}/approvals` | Applies a client-supplied reviewer command to the aggregate |
| `GET` | `/api/events` | Streams all in-process events from one broadcast channel |

The concrete route registration is in [`apps/api/src/lib.rs`](apps/api/src/lib.rs#L37).

## 3. Existing user journeys

### Browser journeys that work today

1. **Pipeline browsing.** An operator selects one of six static synthetic cases and sees pipeline metrics and status.
2. **Application workspace.** The operator views masked borrower, loan, property, calculation, condition, deadline, document, pricing, AUS, and decision content.
3. **Workflow presentation.** Clicking “Run mortgage workflow” optionally sends a backend POST, but the visible run is generated by sequential browser timers and the static nine-agent list. The POST result is not read. See [`web/app/page.tsx`](web/app/page.tsx#L105).
4. **Evidence presentation.** The operator explores prewritten evidence and lineage strings; there is no document byte/page viewer or API lookup.
5. **Approval presentation.** The operator enters a comment and selects approve/return/escalate. The browser changes local state and fabricates a receipt-like value; it never calls the approval endpoint. See [`web/app/page.tsx`](web/app/page.tsx#L144).
6. **Compliance presentation.** The operator sees static control and deadline records.
7. **Under-the-hood presentation.** The operator sees static conventional handoffs and locally generated log identifiers. `main` is hard-coded to baseline display mode at [`web/app/page.tsx`](web/app/page.tsx#L6).
8. **Offline fallback.** If the API health check fails, the entire scripted presentation still runs. See [`web/README.md`](web/README.md#L3).

### API-only journeys that work today

1. A caller can list or load the JSONB-backed portfolio.
2. A caller can start a replay. Eight scripted agents execute concurrently, their prewritten summaries update matching run cards, the AUS recommendation is set to `Approve/Eligible`, and a hard-coded underwriter gate is created. See [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L219) and [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L538).
3. A caller can submit an approval command with an expected decision version. The orchestrator performs basic role ranking and separation-of-duties comparisons, then updates the snapshot. See [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L359).
4. A caller connected to SSE can receive events generated after that process subscribed. The web application does not currently use that stream.

### Product journeys that do not exist

- Borrower registration, identity verification, application drafting, editing, consent, six-piece submission, document upload, disclosure acknowledgment, withdrawal, or status tracking.
- Processor queues backed by durable tasks.
- Real document retrieval/extraction/review.
- Actual bureau, income, asset, collateral, product, pricing, AUS, compliance, closing, or servicing integrations.
- Backend-driven human assignment, authentication, authority resolution, or dual control.
- Immutable submission snapshots and amendments.
- Adverse-action notice generation/delivery or complaint investigation replay.

## 4. Database entities and migrations

### Migrations

| Migration | Content | Runtime use |
| --- | --- | --- |
| [`0001_application_snapshots.sql`](migrations/0001_application_snapshots.sql) | `public.application_snapshots` JSONB and `public.audit_events` | Authoritative for the current Rust repository |
| [`0002_document_objects.sql`](migrations/0002_document_objects.sql) | `public.document_objects` byte storage | Written by snapshot upsert, using generated placeholder text rather than source PDFs |
| [`0003_apta_operational_schema.sql`](migrations/0003_apta_operational_schema.sql) | Nine normalized schemas, core/credit/collateral/document/decision/agent/compliance/evidence tables, and demo views | Present and queryable, but not used by the Rust repositories or commands |
| [`0004_apta_realistic_demo_seed.sql`](migrations/0004_apta_realistic_demo_seed.sql) | Six deterministic mortgage cases and operational workflow/evidence rows | Presentation/query seed only; rows are not generated by live execution |
| [`0005_apta_seed_consistency.sql`](migrations/0005_apta_seed_consistency.sql) | Seed consistency corrections | Seed support only |

### Normalized entities present

| Schema | Tables |
| --- | --- |
| `apta_core` | `staff_users`, `applicants`, `applicant_addresses`, `applications`, `application_parties`, `consents`, `properties`, `loan_requests`, `employment_records`, `income_sources`, `asset_accounts`, `liabilities` |
| `apta_credit` | `bureau_reports`, `tri_merge_credit`, `credit_findings` |
| `apta_collateral` | `appraisals`, `appraisal_comparables`, `property_checks` |
| `apta_documents` | `documents`, `document_versions`, `extraction_jobs`, `extracted_fields` |
| `apta_decisioning` | `product_catalog`, `pricing_quotes`, `aus_submissions`, `underwriting_decisions`, `decision_factors`, `conditions` |
| `apta_agent` | `agent_definitions`, `workflow_instances`, `workflow_steps`, `agent_runs`, `agent_handoffs`, `tool_calls`, `human_tasks` |
| `apta_compliance` | `compliance_checks`, `fair_lending_reviews`, `adverse_action_notices`, `hmda_records` |
| `apta_evidence` | `evidence_manifests`, `evidence_items`, `lineage_edges`, `execution_records`, `protected_handoffs` |
| `apta_demo` | Read-only presentation views: `application_360`, `agent_workflow`, `decision_audit`, `fair_lending_cases` |

The schema is materially better than the active repository implementation. It contains useful constraints, foreign keys, workflow steps, run attempts, handoffs, tool-call idempotency, human tasks, evidence manifests, and lineage. See [`migrations/0003_apta_operational_schema.sql`](migrations/0003_apta_operational_schema.sql#L508) and [`migrations/0003_apta_operational_schema.sql`](migrations/0003_apta_operational_schema.sql#L681).

### Database gaps

- The active `PostgresCaseRepository` queries only `application_snapshots.payload`; it does not query the normalized tables. See [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs#L110).
- Snapshot writes and document placeholder writes share a transaction, but audit insertion occurs through a separate repository call and commits before the final snapshot write. A failure can therefore leave an event without its corresponding state or vice versa. See [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L290) and [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs#L136).
- There is no transactional outbox, command idempotency table, aggregate version column/compare-and-swap update, receipt request/status table, provider reconciliation table, tenant identifier, or delegated authority/grant model.
- `audit_events` has no database restriction preventing update/delete; “append-only” is an application convention, not an enforced storage property. See [`migrations/0001_application_snapshots.sql`](migrations/0001_application_snapshots.sql#L12).
- `document_objects.content` contains generated descriptive text, not the named PDFs. See [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs#L153).
- The normalized seed, Rust snapshot fixtures, and TypeScript fixtures contain overlapping but non-identical rates, versions, addresses, stages, events, and decisions. They cannot all be the authoritative record.
- Protected HMDA/fair-lending fields are separated by schema name, but there are no database roles, grants, or row-level-security policies in the migrations to enforce that boundary.

## 5. Mocked or hard-coded behavior

| Behavior presented | What actually happens | Evidence |
| --- | --- | --- |
| Agent execution | Eight `ScriptedAgent`s sleep for 16–64 ms and return fixed summaries, one fake evidence reference, empty findings, and fixed confidence | [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L509) |
| Workflow progress | Browser advances the displayed nine-agent list on timers independent of backend completion | [`web/app/page.tsx`](web/app/page.tsx#L105), [`web/app/demo-data.ts`](web/app/demo-data.ts#L107) |
| Workflow effects | Decision version, AUS submission, `Approve/Eligible`, warnings, assignee, and gate text are hard-coded | [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L305) |
| Portfolio | Cases are hard-coded in Rust and TypeScript; several aggregate metrics are constants | [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs#L205), [`web/app/demo-data.ts`](web/app/demo-data.ts#L183), [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L171) |
| Calculations | Displayed income, DTI, LTV, reserves, rate, APR, and deltas are fixture strings; no mortgage calculator service derives them at runtime | [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs#L512), [`web/app/demo-data.ts`](web/app/demo-data.ts#L183) |
| Documents/evidence | Document metadata and lineage are fixtures; PostgreSQL object bytes are generated placeholder text | [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs#L153) |
| Approval UI | Client-only state change; no backend command, durable reviewer record, or authenticated principal | [`web/app/page.tsx`](web/app/page.tsx#L144) |
| Authentication/authority display | UI claims AAL2, role entitlement, assignment, SoD, and approval limit without a session or authorization service | [`web/app/page.tsx`](web/app/page.tsx#L341) |
| Audit evidence | Rust computes a 12-hex-character display digest and labels it like a receipt; UI fabricates receipt/log strings | [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs#L481), [`web/app/page.tsx`](web/app/page.tsx#L377) |
| API integration | Browser checks health and sends the run POST without awaiting or applying the response; it never loads portfolio/application data or approval results | [`web/app/page.tsx`](web/app/page.tsx#L80) |
| Resilience | “Offline replay mode” masks the absence of the control plane by continuing the browser simulation | [`web/README.md`](web/README.md#L3) |
| External services | Object store, KMS, and LLM variables are placeholders and have no implementation on `main` | [`.env.example`](.env.example) |

The seeded operational tables contain plausible run, handoff, tool-call, decision, and evidence records, but those rows describe a scenario; they are not the output of the currently running agents.

## 6. Security and privacy risks

These findings apply to the implementation, not merely to missing production infrastructure. The data is synthetic, which limits current harm, but the same code must not be connected to real applicant data.

### Critical before any real data

1. **No authentication or server-derived identity.** Every API route is public. The approval API accepts reviewer ID, name, and role from the request body, so a caller can assert its own authority. See [`apps/api/src/lib.rs`](apps/api/src/lib.rs#L37) and [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs#L576).
2. **No authorization, tenant isolation, or application scope.** Queries, mutation commands, and the SSE stream have no principal, entitlement, purpose grant, or tenant/application filtering.
3. **No protected PII boundary.** Names, addresses, last-four values, income, bureau data, assets, liabilities, and document metadata reside together and are broadly returned in one aggregate. The normalized compliance schema is not protected by database grants or RLS.
4. **No encrypted artifact implementation.** Placeholder bytes are stored directly in PostgreSQL; `OBJECT_STORE_*` and `KMS_KEY_ID` are unused. There is no envelope encryption, key separation, or versioned immutable object implementation.

### High

1. **Audit and state are not atomic.** The orchestrator appends/broadcasts events before it upserts the changed snapshot. The supplied constitution requires state plus outbox to commit atomically.
2. **No command idempotency.** Repeated `/run` calls create new runs/approvals and increment decision versions. Only seeded `tool_calls` have an idempotency column; the live command path does not use it.
3. **Weak concurrency control.** Approval checks an expected decision version in memory, but snapshot update is last-write-wins and does not include the expected version in the SQL predicate. Competing requests can both pass against stale reads.
4. **Receipt claims are not real receipts.** A truncated SHA-256 display token has no canonical envelope, provider, signer, signature, predecessor, acknowledgment, or verification state. The UI's “Signed” and “signature valid” wording is not backed by runtime verification on `main`.
5. **Synthetic raw payload construction in the browser.** The under-the-hood view constructs readable agent payloads, including a full synthetic SSN pattern. Even synthetic restricted values should exercise the same redaction and disclosure rules expected for production. See [`web/app/page.tsx`](web/app/page.tsx#L360).
6. **Event stream disclosure.** `/api/events` broadcasts all process events to every subscriber and has no resume cursor backed by durable storage. An authorized user for one application could observe another application's events once real authorization is added unless the contract is redesigned.

### Medium

1. Request validation is limited to Serde shape; there are no business-length constraints, content classification checks, or DLP validation for reviewer comments.
2. CORS origins are bounded, but all headers are allowed and CORS is not an authorization control. See [`apps/api/src/lib.rs`](apps/api/src/lib.rs#L42).
3. The repository has a redacted trace structure and a test preventing free-form payload fields, but the active timeline/event type still carries arbitrary actor/title/detail strings and the safe trace contract is not the API/SSE contract.
4. `chatgpt-auth.ts` contains return-path helpers but is unused; its presence should not be mistaken for authentication.
5. There are no rate limits, security headers, CSRF design, secret management implementation, access-event ledger, retention/legal-hold enforcement, or deletion controls.

## 7. Mismatch against the supplied product specification

| Product requirement | Current state | Gap |
| --- | --- | --- |
| Realistic borrower and operator experiences | One polished operator SPA | No borrower portal, application drafting/submission, document upload, disclosures, status, or secure messaging |
| Full lifecycle | Partial stage enum and fixture cases at several stages | Missing or conflated draft, application-in-progress, submitted, suspended, denied, approved, closing scheduled, closed, boarding, and cancelled semantics; no lifecycle commands for most stages |
| Authoritative structured application model | Rich normalized schemas exist | Runtime authority is a giant JSONB/display aggregate; no immutable submission version or amendment model |
| Monetary and rate correctness | Some database amounts use integer cents and rates use basis points | Domain/UI calculations are largely formatted strings; no currency type, decimal calculator library, rounding rules, amortization, escrow, ARM, cash-to-close, or tolerance engine |
| Real processing | Seeded documents, extractions, credit, appraisals, and decisions exist | No real document bytes, extraction, bureau query, verification, comp selection/adjustment, rate-sheet lookup, policy retrieval, AUS adapter, or downstream dependency enforcement |
| Underwriting separation | Decision and approval concepts exist | Deterministic rules, policy retrieval, model output, AUS result, agent recommendation, and human decision are not separate durable artifacts |
| Durable workflow | In-process `JoinSet` and snapshot update | No worker, queued durable tasks, dependencies, leases, retry policy, timeout, dead-letter handling, pause/resume, or reconciliation |
| Bounded agents | Typed `AgentTask`/`AgentOutcome` interface exists | No real model client, structured-output validation, retrieval, tools, manifests, prompt/model versions, correction path, or downstream consumption of findings |
| Evidence lineage | Schema and static UI lineage exist | Live agents emit fake hashes and empty findings; UI evidence is static; no source page/bounding-box document viewer |
| Human authority | Basic role rank, SoD comparison, comment, and expected version exist | Identity/role comes from caller; no authenticated session, assignments, delegated authority, limits, dual control, step-up, attestations, or durable authority snapshot |
| Compliance/fair lending | Seeded checks and dashboards exist | No operational compliance clocks, adverse-action production, separately authorized assurance execution, matched-pair/cohort computation, or complaint replay |
| Receipt/trust abstraction | Database columns anticipate conventional/Weilliptic display | No `ReceiptProvider`, canonical commitment, request/status lifecycle, failure policy, reconciliation, signature verification, or valid Weilliptic integration on `main` |
| API contracts | Small REST/SSE surface exists | No OpenAPI, authenticated principal, command IDs, idempotency headers, expected aggregate version on all mutations, correlation IDs, field-level errors, pagination, or durable event cursor |
| UI truthfulness | Strong visual workbench | Client fixtures, timers, local decisions, and fabricated receipt identifiers can disagree with backend truth |
| Production operations | Local/Docker run path works | No observability contract implementation, backups, RLS, KMS/secrets, object store, CI configuration, deployment manifests, health dependencies, or operational runbooks |
| Golden cases | Six broad static cases exist | No end-to-end executable golden cases covering submission, corrections, retries, failures, duplicate commands, restarts, and deterministic replay |

The repository's own [`docs/real-agentic-mortgage-rebuild.md`](docs/real-agentic-mortgage-rebuild.md) already states the correct truthfulness standard and acceptance gates. The implementation does not yet satisfy those gates.

## 8. Smallest complete vertical slice to implement next

Implement **application submission with an immutable evidence snapshot and provider-independent audit/receipt lifecycle**.

This should be one thin end-to-end path, not a general refactor and not a full underwriting build. It is the smallest slice that forces the browser, API, domain, normalized database, outbox, events, and trust boundary to become one real system of record. Building real credit or pricing agents first would attach consequential logic to the current duplicate-data and non-atomic foundation and require rework.

### Slice scope

1. Seed one synthetic application in `draft`/`application_in_progress` state using normalized tables only.
2. Add a minimal borrower-facing application review page for the six-piece submission data, consent, and document inventory. It must load from the API.
3. Add an authenticated-principal abstraction suitable for local synthetic development. The request must not supply its own user role.
4. Add `POST /api/applications/{id}/submit` with:
   - command/idempotency key;
   - expected application version;
   - correlation ID;
   - explicit validation errors;
   - consent and completeness checks.
5. In one PostgreSQL transaction:
   - lock/check the application version;
   - create an immutable application version/submission snapshot;
   - freeze an evidence manifest with content commitments;
   - transition the application to `submitted`;
   - create the workflow instance and its first durable task(s);
   - append the domain event;
   - create an outbox row for the provider-independent audit/receipt request.
6. Implement the supplied `ReceiptProvider` interface with a clearly labeled local/conventional provider. It can acknowledge a canonical commitment locally, but must not claim Weilliptic finality or legal non-repudiation.
7. Add a worker/reconciler that processes the outbox and persists `pending`, `acknowledged`, or `failed` status without rolling back committed mortgage state.
8. Make the customer and operator views update only from API state and durable events. Remove browser timers and fixtures for this slice.
9. Show an auditor-safe submission record: principal, authority, consent, application version, evidence manifest, event, provider/status, and verification result—without chain-of-thought or raw restricted payloads.

### Slice acceptance criteria

- Refreshing the browser or restarting API/worker does not lose or fabricate progress.
- Two identical submissions with the same idempotency key produce one application version, one transition, one event, and one receipt request.
- A stale expected version returns a conflict containing the current version and no partial writes.
- Missing consent or required six-piece data blocks submission with field-level errors and no workflow/outbox records.
- The workbench shows the exact persisted state and never falls back to a scripted success path.
- The local provider's limitations are accurately labeled; swapping a future Weilliptic provider does not change the mortgage command or workflow.

This slice corresponds to the supplied implementation plan's trust-contract foundation plus the first Apta application-submission slice, integrated so that neither becomes unused infrastructure.

## 9. Files likely to change for that slice

Existing files:

- [`Cargo.toml`](Cargo.toml) — add only dependencies required by command IDs/canonical serialization or worker support.
- [`crates/domain/src/lib.rs`](crates/domain/src/lib.rs) — add explicit application lifecycle, submission command/result, money/currency/value types needed by the submitted data, principal/authority references, and receipt status contracts. Domain modules should be split only as the slice requires.
- [`crates/orchestrator/src/lib.rs`](crates/orchestrator/src/lib.rs) — replace replay-style mutation for this path with a submission application service and outbox/provider orchestration.
- [`crates/storage/src/lib.rs`](crates/storage/src/lib.rs) — add normalized repositories and one transactional submit operation; do not route this slice through `application_snapshots`.
- [`apps/api/src/lib.rs`](apps/api/src/lib.rs) — add authenticated command/query contracts, correlation/idempotency/version handling, explicit error responses, and application-scoped events.
- [`web/app/page.tsx`](web/app/page.tsx) — stop using local state as authority for the submission journey and link to the real customer/operator flow.
- [`web/app/demo-data.ts`](web/app/demo-data.ts) — remove authoritative data for the implemented slice; display-only fixture data must not shadow API records.
- [`web/tests/rendered-html.test.mjs`](web/tests/rendered-html.test.mjs) — retain smoke coverage but move behavioral assertions to integration/E2E tests.
- [`README.md`](README.md) and [`web/README.md`](web/README.md) — update run modes and remove the offline scripted-success claim for the completed slice.

Likely new files:

- `migrations/0006_application_submission_and_outbox.sql`
- `crates/domain/src/application.rs`
- `crates/domain/src/trust.rs`
- `crates/storage/src/application_repository.rs`
- `crates/storage/src/outbox_repository.rs`
- `crates/orchestrator/src/application_submission.rs`
- `crates/orchestrator/src/receipt_provider.rs`
- `apps/worker/Cargo.toml`
- `apps/worker/src/main.rs`
- `web/app/apply/[application_id]/page.tsx`
- `web/lib/apta-api.ts`
- integration/E2E test files for submission, persistence, API, and browser behavior

Exact file splitting should follow the repository's Rust conventions when implementation begins; the important boundary is one transactional application service, not the filenames themselves.

## 10. Tests required

### Tests required for the next vertical slice

1. **Domain unit tests**
   - complete six-piece data plus consent permits submission;
   - each missing required field produces a stable field error;
   - invalid lifecycle transitions are rejected;
   - money/rate serialization and rounding are deterministic;
   - canonical commitment bytes are stable across map/key ordering.
2. **Application-service tests**
   - submit creates one immutable version, manifest, event, workflow, task set, and outbox record;
   - duplicate command/idempotency key returns the original result;
   - stale expected version fails without writes;
   - provider unavailability leaves committed state with a visible pending/failed receipt status according to policy;
   - no downstream task is released before required evidence/receipt policy is satisfied.
3. **PostgreSQL integration tests**
   - transaction rollback leaves no partial records;
   - concurrent submissions yield one winner and one version conflict;
   - process restart resumes outbox processing;
   - foreign keys, uniqueness, and immutable-version constraints hold;
   - normalized query/read models match submitted source values.
4. **API contract tests**
   - unauthenticated and unauthorized requests fail;
   - reviewer/borrower identity cannot be supplied or escalated by request body;
   - idempotency, expected-version, and correlation headers are required and echoed correctly;
   - validation/conflict/provider errors use stable typed contracts;
   - SSE is application/tenant scoped, redacted, resumable, and authorization checked.
5. **Web integration/E2E tests**
   - borrower loads real API data, submits, and sees durable status;
   - operator sees the same application version and event;
   - refresh/restart preserves the state;
   - duplicate click does not duplicate submission;
   - stale and validation errors are visible and actionable;
   - API failure cannot produce simulated success;
   - keyboard navigation, focus, labels, contrast, reduced motion, and narrow layouts pass.
6. **Security/privacy tests**
   - seeded canary SSNs/account values do not appear in logs, traces, metrics, URLs, SSE, error bodies, or browser storage;
   - cross-application and cross-role access is denied;
   - audit/receipt safe views contain commitments and approved summaries, not raw restricted fields or hidden reasoning;
   - tampering with a canonical input causes verification failure.

### Tests still required for later agentic slices

- Actual document-byte extraction with page/bounding-box provenance and correction/supersession.
- Three-bureau credit selection, liabilities reconciliation, consent, freezes, disputes, and duplicate-pull protection.
- Comparable selection/adjustments, valuation confidence, and material value-gap escalation.
- Versioned rate-sheet, LLPA, eligibility, DTI/LTV/cash-to-close/reserve calculations with golden vectors and edge rounding.
- Agent schema validation, refusal, timeout, retry, stale retrieval, prompt-injection, unsupported evidence, and downstream dependency blocking.
- Human authority, limit, assignment, step-up, maker-checker, escalation, override, and separation-of-duties matrices.
- Adverse-action reason fidelity, notice timing/delivery, HMDA lineage, fair-lending assurance isolation, and complaint-replay package.
- Complete golden cases for approval, conditional approval, suspense, denial, withdrawal, duplicate callback, vendor outage, restart, correction, and deterministic replay.

## Conclusion

The correct next move is an in-place evolution of Apta, not a new repository and not a broad rewrite. Preserve the UI's visual quality and the useful Rust/domain/schema work, but remove the three-authority split by completing one honest, database-backed submission path. That gives every later credit, collateral, pricing, underwriting, fair-lending, and Weilliptic capability a reliable foundation and makes the eventual conventional-versus-Weilliptic comparison technically credible.
