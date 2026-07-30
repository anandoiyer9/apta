# Rina Nirnaya

**Rina Nirnaya** (Sanskrit: *ṛṇa*, loan/debt; *nirṇaya*, decision) is a Rust-first, explainable mortgage loan-manufacturing control plane. It demonstrates how bounded AI specialists, deterministic policy and calculation services, an approved agency AUS, and accountable humans can cooperate without turning a language model into a lender.

The included banker-facing demo follows one deliberately narrow lane: **retail conventional conforming purchase, primary residence, one-unit property, first lien, 30-year fixed, Fannie Mae Desktop Underwriter**. Every applicant, document, vendor response, identifier, and decision is synthetic.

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

Alternatively, with Docker available:

```bash
docker compose up --build
```

## Demonstration script

1. Start in **Loan pipeline** and call out real operational signals: owner, stage, condition count, approvals, compliance SLA, and lock exposure.
2. Open synthetic loan `RN-10428`. Its appraisal came in at `$768,000` rather than `$800,000`, changing LTV from `80.0%` to `83.3%` and creating a mortgage-insurance condition.
3. Show that only 11 months of bonus history are supported. Approved income policy excludes the bonus, changes monthly qualifying income, and recalculates DTI from `38.1%` to `42.7%`.
4. Open **Evidence graph** and trace both facts to a precise document/provider location, typed field, transformation, policy, and downstream consumers.
5. Select **Run controlled replay**. Independent specialists execute concurrently, Rust applies effects, the previous DU/decision snapshot is invalidated, and the current package stops at a human gate.
6. In **Approval center**, review actual factors, unresolved warnings, policy/AUS/evidence versions, authority, and separation-of-duties checks. Return, escalate, or authorize conditional approval with a required rationale.
7. In **Compliance**, show TRID and valuation clocks, the changed-circumstance review, rate lock, pre-funding/post-close QC, HMDA, UCD, ULDD, saleability, and servicing readiness.
8. Finish in **Under the hood**: the browser sees structured safe effects and receipt commitments—not raw prompts, document bodies, account numbers, or SSNs.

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

## Repository map

```text
apps/api/                 Axum HTTP/SSE control plane
crates/domain/            Mortgage types and explicit state machine
crates/orchestrator/      Specialist contracts, replay, gates, approvals
crates/storage/           In-memory and PostgreSQL repositories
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
cd web
npm test
npm run lint
```

The key design documents are [core demo](docs/core-demo.md), [mortgage workflow](docs/mortgage-workflow.md), [architecture](docs/architecture.md), [security and compliance](docs/security-and-compliance.md), and [Charaka lineage](docs/charaka-lineage.md).

## Security stance

- Raw SSNs, full account numbers, bureau payloads, document bodies, and unbounded prompts do not belong in agent envelopes, browser events, logs, metrics, or audit summaries.
- Agents receive opaque application/evidence references and minimum purpose-scoped data grants.
- Documents are untrusted input. Their contents cannot expand tool access or alter system policy.
- Protected-class monitoring data belongs in a separately permissioned fair-lending environment and is unavailable to decision agents.
- Every material decision pins workflow, policy, product, pricing, AUS adapter, model/tool, data snapshot, evidence manifest, human authority, and receipt commitments.
- Real customer data must not be connected until the institution completes its data inventory, threat model, access model, retention/legal-hold plan, vendor review, model validation, fair-lending testing, and incident-response work.
