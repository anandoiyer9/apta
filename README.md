# Apta Mortgage Operations

**Apta** is a Rust-first, explainable mortgage loan-manufacturing control plane. The name is derived from Sanskrit *āpta*—trusted, reliable, or authoritative—while reading as a compact enterprise product name. It demonstrates how bounded AI specialists, deterministic policy and calculation services, approved agency AUS integrations, and accountable humans can cooperate without turning a language model into a lender.

The banker-facing demo follows **retail conventional purchase** cases across conforming, high-balance, condominium, closing, and post-close lanes. Its six cases are calibrated to current San Francisco, San Jose, Dallas, Miami, Tampa, and Brooklyn market aggregates. Every applicant, address, document, bureau response, identifier, and decision remains synthetic.

> This is a reference implementation and demonstration—not a production LOS, lender policy, credit decision, compliance conclusion, or legal advice. Production deployment requires bank Credit Risk, Compliance, Fair Lending, Legal, Information Security, Model Risk Management, third-party risk, and independent validation.

## What is implemented

- A typed Rust mortgage domain model covering application facts, pricing, appraisal/title/flood, AUS findings, calculations, conditions, deadlines, approvals, evidence lineage, closing/delivery readiness, and QC.
- A durable state machine that prevents required control gates from being skipped.
- Concurrent Tokio specialist execution with strict task/outcome schemas and graceful degradation.
- Deterministic material-change propagation, stale-finding invalidation, decision-version pinning, and replay.
- Human approval commands with optimistic concurrency, role authority, required rationale, and separation of duties.
- PostgreSQL JSONB snapshots, append-only safe audit events, and automatic migrations; an in-memory seeded mode runs without infrastructure.
- Axum REST endpoints and a server-sent-event stream for redacted case activity.
- A responsive mortgage operations workbench with pipeline, loan workspace, workflow map, evidence graph, approval center, compliance/delivery console, and under-the-hood event wire.
- Offline, deterministic synthetic scenarios—no third-party credentials or model spend required.
- No voice, phone, microphone, audio, speech, or conversational primary-agent surface.
- On `weilliptic-live`, wallet-signed Weilliptic receipts with finalized block/batch/transaction evidence, live TCrypt mask/unmask handoffs, and a deployed mortgage-specific Cerebrum StepAgent that persists the human pause through FlowRegistry.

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

Prerequisites: Rust 1.97.1, Node.js 22.13+, and npm. PostgreSQL is optional.

Terminal 1:

```bash
cargo run -p rina-api
```

Without `DATABASE_URL`, the API starts with an in-memory synthetic portfolio. To use PostgreSQL:

```bash
export DATABASE_URL=postgres://rina:rina@127.0.0.1:5432/rina_nirnaya
cargo run -p rina-api
```

Terminal 2:

```bash
cd web
npm install
npm run dev
```

Open the local URL printed by the web development server. The workbench reports whether it reached the Rust API at `http://127.0.0.1:8080`; it retains a client-side scripted replay if the API is unavailable.

If the default ports are occupied, run the API and UI on a dedicated pair:

```bash
APP_BIND=127.0.0.1:8310 APP_CORS_ORIGINS=http://localhost:4310 cargo run -p rina-api
cd web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8310 npm run dev -- --port 4310
```

Alternatively, with Docker available:

```bash
docker compose up --build
```

## Demonstration script

1. Start in **Loan pipeline** and call out real operational signals: owner, stage, condition count, approvals, compliance SLA, and lock exposure.
2. Open synthetic high-balance loan `APT-10428`. Its San Francisco purchase is `$1,580,000`; a `$1,520,000` appraisal changes LTV from `72.5%` to `75.3%` and creates a collateral-variance review.
3. Show that only 17 months of restricted-stock vesting history are supported. Approved income policy excludes the RSU income, changes monthly qualifying income from `$31,250` to `$27,083`, and recalculates DTI from `35.4%` to `40.8%`.
4. Open **Evidence graph** and trace both facts to a precise document/provider location, typed field, transformation, policy, and downstream consumers.
5. Select **Run controlled replay**. Independent specialists execute concurrently, Rust applies effects, the previous DU/decision snapshot is invalidated, and the current package stops at a human gate.
6. In **Approval center**, review actual factors, unresolved warnings, policy/AUS/evidence versions, authority, and separation-of-duties checks. Return, escalate, or authorize conditional approval with a required rationale.
7. In **Compliance**, show TRID and valuation clocks, the changed-circumstance review, rate lock, pre-funding/post-close QC, HMDA, UCD, ULDD, saleability, and servicing readiness.
8. Finish in **Under the hood**. On `main`, show how protected infrastructure can still hand readable synthetic PII between authorized runtimes and retain conventional operator-custodied logs. On `weilliptic-live`, show the live TCrypt tokens and round-trip commitments, the Cerebrum `Pending → Done` authority flow, and a selected wallet-signed receipt with its predecessor, safe payload, block, batch, and transaction index.

For the two-browser presentation, use the exact commands and narration in the [dual-instance video demo runbook](docs/video-demo-runbook.md).

## HTTP surface

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `GET` | `/api/health` | Service and persistence status |
| `GET` | `/api/platform` | Product boundary and authority principles |
| `GET` | `/api/portfolio` | Pipeline metrics and case summaries |
| `GET` | `/api/applications/{id}` | Complete synthetic case workspace |
| `POST` | `/api/applications/{id}/run` | Concurrent deterministic constellation replay |
| `POST` | `/api/applications/{id}/approvals` | Versioned human approval command |
| `GET` | `/api/events` | Redacted SSE event stream |
| `GET` | `/api/weilliptic/status` | Live SDK, wallet, Cerebrum, and TCrypt capability state |
| `POST` | `/api/applications/{id}/weilliptic/run` | Replay plus live TCrypt, receipt, and Cerebrum evidence |
| `POST` | `/api/applications/{id}/weilliptic/approvals` | Human decision plus Cerebrum resume and audit attempt |
| `GET` | `/api/applications/{id}/weilliptic/proof` | Current-process live proof record |

## Repository map

```text
apps/api/                 Axum HTTP/SSE control plane
crates/domain/            Mortgage types and explicit state machine
crates/orchestrator/      Specialist contracts, replay, gates, approvals
crates/storage/           In-memory and PostgreSQL repositories
crates/weilliptic/        Official WADK live client boundary; no sandbox fallback
applets/                  Deployable Apta Cerebrum StepAgent + WIDL
vendor/weilliptic-wadk/   Pinned official Weilliptic public WADK submodule
vendor/weilliptic-wallet-patched/  Bounded, documented WADK 0.1.4 compatibility patch
migrations/               PostgreSQL schema migrations
web/                      Non-voice mortgage operations workbench
fixtures/synthetic/       Synthetic-only scenario boundary
docs/                     Architecture, workflow, security, and roadmap
```

## Verify it

```bash
cargo fmt --check
cargo test --workspace
cargo clippy --workspace --all-targets --no-deps -- -D warnings
cd web
npm test
npm run lint
```

The key design documents are [core demo](docs/core-demo.md), [mortgage workflow](docs/mortgage-workflow.md), [architecture](docs/architecture.md), [security and compliance](docs/security-and-compliance.md), [live Weilliptic integration](docs/weilliptic-live-integration.md), [dual-instance video demo](docs/video-demo-runbook.md), and [Charaka lineage](docs/charaka-lineage.md).

The repository and Rust package identifiers retain the original `rina-nirnaya` / `rina-*` names to preserve history and avoid a disruptive package migration. Apta is the product/display identity.

## Security stance

- Raw SSNs, full account numbers, bureau payloads, document bodies, and unbounded prompts do not belong in agent envelopes, browser events, logs, metrics, or audit summaries.
- Agents receive opaque application/evidence references and minimum purpose-scoped data grants.
- Documents are untrusted input. Their contents cannot expand tool access or alter system policy.
- Protected-class monitoring data belongs in a separately permissioned fair-lending environment and is unavailable to decision agents.
- Every material decision pins workflow, policy, product, pricing, AUS adapter, model/tool, data snapshot, evidence manifest, human authority, and receipt commitments.
- Real customer data must not be connected until the institution completes its data inventory, threat model, access model, retention/legal-hold plan, vendor review, model validation, fair-lending testing, and incident-response work.
