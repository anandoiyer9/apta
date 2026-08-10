# Delivery roadmap

## Reference implementation status — August 2026

The repository now delivers a database-backed application-submission and underwriting-decision vertical slice. Implemented capabilities include immutable submission versions, transactional event/outbox records, bounded credit/capacity/collateral/policy/AUS/decision tasks, deterministic mortgage calculations, separately persisted agent recommendation and human determination, stable denial reasons, elevated overrides, provider-independent receipts, and a stored-lineage evidence explorer with verification, audit challenges, and selective disclosure.

The remaining phases below describe the work required to turn the reference demo into an institution-controlled pilot or production system. In particular, the repository does not yet include a real LOS, DU/LPA, bureau, verification, pricing, document-model, SSO/KMS, WORM archive, or customer-data connection. The current specialist implementations are typed deterministic Rust and synthetic provider adapters; they perform real persisted work but do not claim live vendor or production model integrations.

## Recommended first vertical slice

Build one synthetic conventional purchase application from submitted intake through conditional approval or adverse action. Avoid production integrations initially; vendor adapters return signed fixture responses. The demonstration succeeds when a reviewer can replay every fact, calculation, reason, agent handoff, and approval from the web UI.

## Phase 0 — Governance and contracts (2–3 weeks)

- Name executive, Credit Risk, Compliance/Fair Lending, Legal, Model Risk, Information Security, Operations, and Product owners.
- Define intended/prohibited AI uses and the human authority matrix.
- Choose the first loan product, channel, investor/AUS, jurisdictions, and applicant archetypes.
- Complete data inventory/classification, threat model, record classes, and vendor boundary.
- Approve workflow, evidence, agent-task, finding, reason-code, approval, and audit schemas.
- Create 20–30 synthetic scenarios including incomplete, low-confidence, fraud alert, self-employed, appraisal issue, counteroffer, adverse action, override, and vendor outage cases.

Exit: signed architecture/control review and a frozen v1 synthetic scenario pack.

## Phase 1 — Replayable skeleton (3–4 weeks)

- PostgreSQL schema, migrations, row-level-security design, outbox, and object metadata.
- Durable Rust state machine with idempotent commands, retries, deadlines, and pause/resume.
- PII token/grant interface with a local encrypted development implementation.
- Rust domain events, evidence graph, approval records, policy/model version records, and redaction library.
- Axum command/query API and SSE redacted event stream.
- React shell with Pipeline, Application, Workflow Map, Evidence, Approval Center, and Under the Hood.

Exit: an application can move through a fake workflow, stop at gates, resume, and replay without losing or leaking state.

## Phase 2 — Mortgage domain tools (4–6 weeks)

- TRID trigger and business-calendar deadline service.
- Document classifier/extraction adapter with field/page evidence.
- Deterministic decimal calculators for income, DTI, LTV/CLTV/HCLTV, funds to close, and reserves.
- Versioned product/overlay rules and actual factor-to-reason mapping.
- Fixture adapters for credit, VOE/VOI, fraud, AUS, appraisal/AVM, title, flood, and insurance.
- Conditions engine and decision-package generator.

Exit: all synthetic happy-path and exception scenarios produce controlled, explainable outputs.

## Phase 3 — Human workflow and notices (3–4 weeks)

- Role-based review queues, assignment, SLA, escalation, and dual-control checks.
- Evidence comparison and source-document viewer with audited just-in-time unmask.
- Approve/return/escalate/counteroffer/decline/override actions.
- Controlled Loan Estimate, appraisal-copy, incompleteness, condition, and adverse-action templates for the demo scope.
- Immutable decision package and review replay.

Exit: Operations, Underwriting, and Compliance can complete the synthetic workflow without engineering help.

## Phase 4 — AI-assisted tasks (3–5 weeks)

- Approved LLM gateway with purpose policy, structured outputs, DLP, provider controls, and egress deny.
- Document extraction comparison against deterministic/vendor baseline.
- Evidence-grounded summaries and handoffs.
- Prompt injection, unsupported-claim, cross-application leakage, and refusal evaluations.
- Champion/challenger evaluation and kill switch.

Exit: AI improves measured handling time/quality without changing decision authority or reason accuracy.

## Phase 5 — Pilot integrations and assurance (6–10 weeks)

- Connect one lower-environment LOS/application source and selected sandbox vendors.
- Add SSO, MFA integration, entitlements, secrets/KMS, SIEM, WORM audit export, and data retention/legal hold.
- Independent security testing, model validation, compliance testing, accessibility review, and operational resilience tests.
- HMDA lineage/export checks and fair-lending monitoring pipeline.
- Run shadow mode: humans perform the existing process while the system produces non-operative comparisons.

Exit: governance committee authorizes a tightly scoped pilot with explicit limits, monitoring, rollback, and incident ownership.

## Phase 6 — Controlled production expansion

- Start with decision support, not autonomous adverse action.
- Define volume caps, eligible products/channels, mandatory human gates, and daily monitoring.
- Compare outcomes, overrides, defects, turn time, disparities, complaints, and reason codes against the control process.
- Expand only after independent evidence supports safety, compliance, performance, and operational readiness.

## First twelve engineering issues

1. Create PostgreSQL migrations for applications, workflow, outbox, evidence, approval, and versions.
2. Implement application command API with expected-version and idempotency headers.
3. Persist the state machine and transactional outbox.
4. Add redaction-aware event serialization and tests seeded with fake SSNs/account numbers.
5. Implement local PII token/grant broker.
6. Add encrypted synthetic document objects and evidence hashes.
7. Implement TRID six-piece trigger and deadline tasks.
8. Add structured agent runner with allow-listed tools and capability grants.
9. Implement income/DTI/LTV calculators with decimal math and golden tests.
10. Implement review/approval records and segregation-of-duties policy.
11. Build Pipeline, Workflow Map, Evidence, and Approval Center UI routes.
12. Add end-to-end synthetic happy-path and adverse-action replay tests.

## Success measures

- 100% of material facts, calculations, conditions, and reason codes have resolvable evidence lineage.
- 0 raw restricted identifiers in application logs, traces, metrics, URLs, browser events, or prompts.
- 100% deterministic replay of a signed decision against frozen versions.
- 100% of required gates enforce reviewer authority and separation rules.
- Deadline and disclosure test suite covers weekends, holidays, revisions, withdrawals, and re-openings.
- Extraction precision/recall and material-field error thresholds are defined and monitored by document type.
- Decision reasons exactly match factors actually used.
- Vendor outages and retries produce no duplicate bureau pulls, orders, notices, or decisions.
