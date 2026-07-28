# Rina Nirnaya

**Rina Nirnaya** (from Sanskrit *ṛṇa*, loan/debt, and *nirṇaya*, decision) is a Rust-first reference platform for explainable, human-governed mortgage origination. It adapts Charaka's constellation architecture—concurrent extract-only specialists, code-enforced data gates, deterministic judgment, centralized traces, post-model guardrails, and offline scripted tests—and Ganak's durable evidence/reviewer workbench to the much stricter privacy, fair-lending, timing, and decision-explanation requirements of consumer mortgage lending.

> This repository is an architecture scaffold and synthetic-data prototype, not a production loan origination system, a lender policy, or legal advice. Production use requires bank counsel, Compliance, Fair Lending, Information Security, Model Risk Management, Credit Risk, and independent validation.

## Non-negotiable design rule

LLMs may classify documents, summarize evidence, and draft reviewer-facing narratives. They do **not** approve or decline a loan. A versioned rules engine, approved risk models or external automated underwriting system (AUS), and an accountable human decision authority produce the disposition and its actual reason codes.

Raw SSNs, full credit reports, bank statements, and document bodies do not travel in agent messages, prompts, browser events, logs, or traces. Agents receive opaque applicant and evidence references plus the minimum purpose-scoped facts needed for their task.

## Core demo scope: browser workflow, no voice

The core demo is a browser-based mortgage operations workbench. It has no voice agent, phone call, microphone, speech-to-text, text-to-speech, audio pipeline, or conversational turn loop. Mortgage agents are background workflow participants represented as nodes, tasks, findings, evidence, and approval requests in the web UI. Charaka contributes orchestration and safety patterns only; none of its voice stack is part of this application.

## Platform shape

```mermaid
flowchart LR
    UI["Applicant and operations UI"] --> API["Rust API / BFF"]
    API --> WF["Durable mortgage orchestrator"]
    WF --> AG["Bounded specialist agents"]
    AG --> TOOLS["Deterministic calculators, policy rules, AUS adapters"]
    WF --> GATE["Human approval service"]
    WF --> EVT["Redacted event and evidence ledger"]
    EVT --> UI

    WF --> PG[("PostgreSQL")]
    AG --> VAULT["PII broker / token vault"]
    AG --> DOCS["Encrypted document store"]
    AG --> EXT["Credit, VOE/VOI, appraisal, title, fraud, AUS"]
```

The first implementation should be a modular monolith, not a fleet of microservices. Rust boundaries become separate workers only where scale, isolation, vendor connectivity, or regulatory separation requires it.

## Suggested agent roster

| Agent | Bounded responsibility | Decision authority |
| --- | --- | --- |
| Intake | Capture application, detect the six-piece TRID trigger, validate consent and completeness | None |
| Identity & Fraud | Identity proofing, sanctions/fraud provider orchestration, mismatch detection | Escalation only |
| Document Intelligence | Classify documents and propose typed field extraction with page-level evidence | None |
| Income & Employment | Calculate qualifying income using approved calculators and verification sources | Findings only |
| Assets & Liabilities | Reconcile assets, debts, reserves, large deposits, and source-of-funds exceptions | Findings only |
| Credit | Pull and normalize bureau data after consent; surface disputes, freezes, and liabilities | Findings only |
| Product Eligibility | Evaluate bank overlays, program eligibility, limits, and pricing inputs | Deterministic rules |
| Collateral | Coordinate appraisal/AVM, title, flood, insurance, and property eligibility | Findings only |
| AUS Integration | Submit the controlled loan data snapshot to the approved AUS and retain findings | External AUS output |
| Compliance | Run timing, fair-lending, prohibited-feature, disclosure, and policy controls | Block/escalate |
| Decision Explanation | Map actual rules/model/AUS factors to specific reason codes and draft notices | No new reasons |
| Conditions & Closing | Track prior-to-doc/funding conditions, closing disclosure controls, and clear-to-close | Gated workflow |

## Mortgage lifecycle

```mermaid
flowchart TD
    A["Application intake"] --> C["Consent and six-piece completeness check"]
    C -->|"Incomplete"| N["Notice / request for information"]
    C -->|"Complete"| D["Required disclosures and compliance clocks"]
    D --> V["Parallel verification: identity, documents, income, assets, credit, collateral"]
    V --> P["Product rules and AUS"]
    P --> Q["Quality, fraud, fair-lending, and explanation controls"]
    Q --> H{"Human approval gate"}
    H -->|"Return"| V
    H -->|"Approve"| K["Conditional approval and conditions"]
    H -->|"Counteroffer"| O["Counteroffer workflow"]
    H -->|"Decline"| X["Adverse action notice and retained evidence"]
    K --> F["Final underwriting"]
    F --> CD["Closing disclosure waiting period"]
    CD --> CT["Clear to close, fund, post-close QC"]
```

See [the core demo scope](docs/core-demo.md), [Charaka lineage](docs/charaka-lineage.md), [full workflow](docs/mortgage-workflow.md), [architecture](docs/architecture.md), [security and compliance](docs/security-and-compliance.md), and [delivery roadmap](docs/roadmap.md).

## Repository status

The scaffold contains:

- A typed Rust mortgage workflow state machine with tests.
- Structured, reference-only agent contracts.
- A conservative approval-gate policy illustrating senior/dual-control escalation.
- A minimal Axum API with health and platform endpoints.
- Architecture, workflow, data, UI, compliance, and delivery plans.
- A hard rule that fixtures must be synthetic and non-identifying.

## Local verification

```bash
cargo fmt --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p rina-api
curl http://127.0.0.1:8080/api/health
```

## Repository map

```text
apps/api/                 Axum API entry point
crates/domain/            Mortgage state and evidence types
crates/orchestrator/      Agent contracts and approval gates
docs/                     Architecture, workflow, controls, and roadmap
fixtures/synthetic/       Synthetic-only demo scenarios
```

## Primary regulatory and governance anchors

The plan currently maps controls to:

- [CFPB Regulation B notifications](https://www.consumerfinance.gov/rules-policy/regulations/1002/9/) and [record retention](https://www.consumerfinance.gov/rules-policy/regulations/1002/12/).
- [CFPB TRID FAQs](https://www.consumerfinance.gov/compliance/compliance-resources/mortgage-resources/tila-respa-integrated-disclosures/tila-respa-integrated-disclosure-faqs/).
- [CFPB complex-algorithm adverse-action guidance](https://www.consumerfinance.gov/compliance/circulars/circular-2022-03-adverse-action-notification-requirements-in-connection-with-credit-decisions-based-on-complex-algorithms/).
- [CFPB automated valuation model quality-control rule](https://www.consumerfinance.gov/rules-policy/final-rules/quality-control-standards-for-automated-valuation-models/).
- [HUD fair-lending protections](https://www.hud.gov/program_offices/fair_housing_equal_opp/fair_housing_rights_and_obligations).
- [Federal Reserve SR 11-7 model-risk guidance](https://www.federalreserve.gov/supervisionreg/srletters/sr1107.htm) and the [OCC Model Risk Management booklet](https://www.occ.treas.gov/publications-and-resources/publications/comptrollers-handbook/files/model-risk-management/pub-ch-model-risk.pdf).
- [FFIEC/CFPB HMDA filing resources](https://ffiec.cfpb.gov/).
- [NIST AI Risk Management Framework](https://www.nist.gov/itl/ai-risk-management-framework).

These anchors are a starting control inventory. The applicable requirements depend on institution, regulator, product, lien, property, jurisdiction, investor, channel, and date.
