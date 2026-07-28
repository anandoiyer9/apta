# Security, privacy, compliance, and model governance

## Control posture

Treat this as a high-risk decision-support system handling restricted financial data. The architecture should assume hostile document contents, compromised credentials, vendor outages, insider risk, mistaken automation, and later regulatory replay.

## PII boundary

1. Put identity fields, SSNs/TINs, account numbers, complete bureau reports, and raw documents behind a dedicated PII broker and separately controlled storage.
2. Tokenize applicants and accounts. Domain tables and agent messages use opaque references.
3. Grant access by service identity + human identity + application + purpose + fields + expiry.
4. Mask by default. Unmasking requires an authorized role, purpose selection, short-lived grant, and access event.
5. Encrypt in transit and at rest with envelope encryption; separate key administration from database administration.
6. Do not place restricted values in URLs, metrics labels, logs, traces, exception strings, analytics, embeddings, browser storage, or support tickets.
7. DLP-scan outbound prompts and model outputs. Deny prompt submission if prohibited fields remain.
8. Use institution-approved model endpoints, contractual no-training/no-retention terms, region controls, egress restrictions, and provider outage fallbacks.
9. Keep development, test, demo, and evaluation data synthetic. Do not “de-identify” production applications ad hoc for demos.

## LLM boundary

Allowed, after formal approval:

- Document classification and typed extraction proposals.
- Reviewer-facing summaries grounded in cited evidence.
- Drafting non-authoritative condition explanations and internal handoff summaries.
- Natural-language navigation over already-authorized, redacted case facts.

Disallowed in the decision path:

- Inventing or changing income, assets, liabilities, occupancy, property value, or credit facts.
- Selecting approval/decline/counteroffer disposition.
- Creating adverse-action reasons not emitted by the actual decision mechanisms.
- Choosing protected-class proxies or alternative data without approved feature governance.
- Browsing the public internet while holding applicant context.
- Executing arbitrary tools based on instructions embedded in uploaded documents.

All LLM outputs are schema-constrained, evidence-linked, confidence-bearing, and treated as untrusted until validated.

## Approval record

An approval is a signed business event, not a Boolean column. Persist:

- Application and decision version.
- Decision/disposition and terms.
- Reviewer identity, role, authority, and organization.
- Action, timestamp, comment/rationale, and reason codes.
- Evidence manifest hash.
- Workflow, policy, model, prompt, agent, and tool versions.
- Unresolved warnings explicitly accepted.
- Separation-of-duties result and any second approver.
- Authentication assurance/session reference.
- Prior approval superseded, if any.

## Audit and evidence

- Use append-only audit events with hash chaining and periodic immutable/WORM export.
- Keep operational traces redacted; store restricted payloads only in encrypted evidence objects.
- Link facts to source document version, page, bounding box/field, extraction method, transformation, calculator inputs, rule result, and reviewer action.
- Provide deterministic replay that can rerun calculations and rules against a frozen snapshot without calling an LLM.
- Export a portable decision package containing manifest, evidence hashes, rule/model versions, actual reasons, approvals, notices, and delivery receipts.

## Regulatory control map

This is an engineering inventory, not a legal conclusion.

| Concern | Product control | Primary anchor |
| --- | --- | --- |
| Application/Loan Estimate timing | Six-piece trigger event, business-calendar deadline, delivery evidence | [CFPB TRID FAQs](https://www.consumerfinance.gov/compliance/compliance-resources/mortgage-resources/tila-respa-integrated-disclosures/tila-respa-integrated-disclosure-faqs/) |
| Action/incompleteness notification | Separate completion definition, 30-day action clock, missing-information notice | [Regulation B §1002.9](https://www.consumerfinance.gov/rules-policy/regulations/1002/9/) |
| Specific adverse reasons | Actual factor-to-reason map, no black-box excuse, approved templates | [CFPB Circular 2022-03](https://www.consumerfinance.gov/compliance/circulars/circular-2022-03-adverse-action-notification-requirements-in-connection-with-credit-decisions-based-on-complex-algorithms/) |
| Credit-report adverse action | Preserve CRA/score metadata and required key factors for the notice | [CFPB consumer/FCRA explanation](https://www.consumerfinance.gov/ask-cfpb/my-credit-application-was-denied-because-of-my-credit-report-what-can-i-do-en-1253/) |
| Appraisal/valuation copies | Valuation versions, prompt delivery, disclosure/delivery evidence | [Regulation B §1002.14](https://www.consumerfinance.gov/rules-policy/regulations/1002/14/) |
| AVM quality controls | Confidence, manipulation, conflicts, sample testing, nondiscrimination control records | [CFPB AVM final rule](https://www.consumerfinance.gov/rules-policy/final-rules/quality-control-standards-for-automated-valuation-models/) |
| Fair lending | Prohibited-feature controls, consistent workflow, segregated monitoring, disparity tests and review | [HUD Fair Housing rights and obligations](https://www.hud.gov/program_offices/fair_housing_equal_opp/fair_housing_rights_and_obligations) |
| Record retention | Record-class policy engine and legal holds; preserve applications, action, reasons, monitoring data | [Regulation B §1002.12](https://www.consumerfinance.gov/rules-policy/regulations/1002/12/) |
| HMDA | Data lineage, edit checks, certification workflow, annual schema version | [FFIEC/CFPB HMDA](https://ffiec.cfpb.gov/) |
| Model risk | Inventory, tiering, independent validation, effective challenge, change control, monitoring | [Federal Reserve SR 11-7](https://www.federalreserve.gov/supervisionreg/srletters/sr1107.htm) and [OCC booklet](https://www.occ.treas.gov/publications-and-resources/publications/comptrollers-handbook/files/model-risk-management/pub-ch-model-risk.pdf) |
| AI governance | Govern/map/measure/manage controls across lifecycle | [NIST AI RMF](https://www.nist.gov/itl/ai-risk-management-framework) |

For a bank, map additional controls with counsel for GLBA and the institution’s implementing regulator, TILA/Reg Z, RESPA/Reg X, ECOA/Reg B, FCRA/Reg V, HMDA/Reg C, Fair Housing Act, E-SIGN, UDAAP, BSA/AML/OFAC, flood insurance, appraisal independence, state law, investor/GSE rules, accessibility, cybersecurity, records/legal holds, and third-party risk.

## Fair-lending architecture

- Decision agents do not receive race, ethnicity, sex, or other monitoring-only fields.
- A separately permissioned compliance environment may use protected-class data where authorized to monitor outcomes and controls.
- Test application flow, discouragement, documentation requests, processing time, exceptions, overrides, pricing, counteroffers, denials, and reason codes—not only final approval rate.
- Validate sample sufficiency and statistical methods with Fair Lending and legal experts; dashboards do not make legal conclusions automatically.
- Store every policy exception and compare its frequency, direction, and outcome across monitored groups.
- Require consistent treatment of income types and accessibility accommodations.

## Model and agent governance

Maintain one inventory covering statistical models, rules engines, vendor scores, AVMs, OCR/extraction models, LLMs, and agent workflows. For each item record:

- Business owner, technical owner, risk tier, intended use, prohibited use, and decision materiality.
- Training/validation data description and limitations where applicable.
- Features/input contract, output contract, thresholds, calibration, and reason-code method.
- Independent validation, approvals, conditions, effective dates, and retirement date.
- Performance, drift, stability, bias/fairness, override, and incident monitoring.
- Vendor/version changes and fallback behavior.
- Reproducible evaluation set with synthetic and properly governed test cases.

Prompt changes are code/config changes. Pin prompts, schemas, retrieval sources, tools, and model versions; evaluate before promotion; use canarying and immediate rollback.

## Security validation before real data

- Threat model and data-flow review.
- Secret and key management review.
- Dependency/SBOM, SAST, DAST, container, and IaC scans.
- Authorization, cross-tenant, and row-level-security tests.
- Prompt-injection and exfiltration red-team suite.
- Logging/trace DLP tests with seeded canary PII.
- Backup/restore and key-recovery exercise.
- Vendor outage, duplicate callback, stale response, and replay tests.
- Incident response tabletop and breach-notification mapping.
- Independent penetration test and model validation.
