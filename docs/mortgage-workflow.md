# Mortgage workflow and approval process

This workflow targets a conventional first-lien purchase mortgage demonstration. FHA/VA/USDA, jumbo, home equity, reverse mortgage, construction, correspondent, and state-specific variants should be added as separately versioned workflow/product modules.

## Stage 0 — Pre-application

- Capture an inquiry without prematurely treating it as a submitted application.
- Record channel, permitted contact methods, privacy notice status, language/accessibility preferences, and consent provenance.
- Keep marketing/prescreen and application workflows distinct.
- Do not request protected-class monitoring data outside the authorized regulatory collection path.

Human gate: none for ordinary inquiry; compliance escalation for consent or accessibility exceptions.

## Stage 1 — Application intake and trigger detection

The Intake Agent validates structure and records when the six TRID application elements have been submitted: name, income, SSN for obtaining a credit report, property address, estimated property value, and loan amount sought. This starts a compliance clock; the system must not wait for extra bank-preferred fields before recognizing it.

Outputs:

- Immutable submitted-application snapshot.
- Completeness state for credit decisioning, which is distinct from the TRID six-piece trigger.
- Loan Estimate deadline and appraisal-rights notice deadline.
- Missing-information tasks and provenance.

Human gate: processor reviews identity collisions, joint-applicant ambiguity, consent gaps, and conflicting submissions.

## Stage 2 — Initial disclosures and consent

- Generate the Loan Estimate from controlled fee/rate/product sources.
- Deliver disclosures through an evidence-producing delivery adapter.
- Record E-SIGN consent where electronic delivery is used.
- Record authorization before a hard credit pull or third-party verification.
- Start, pause, or complete deadline records using an approved business-calendar service.

Human gate: disclosure desk handles tolerance, fee, delivery, and product exceptions.

## Stage 3 — Parallel verification

The orchestrator fans out bounded tasks after prerequisites are satisfied.

### Identity and fraud

- Resolve identity through approved vendors.
- Run sanctions, synthetic-identity, device, occupancy, and fraud controls as bank policy requires.
- Represent vendor alerts as findings with codes and evidence; do not expose vendor secrets broadly.

### Documents

- Classify pay stubs, W-2s, tax returns, bank statements, purchase contracts, identification, and other supporting documents.
- OCR and extract typed candidate fields with bounding boxes, page references, confidence, parser/model version, and hashes.
- Validate cross-document consistency and flag alteration indicators.
- Require human confirmation below the policy threshold or for material conflicting fields.

### Income and employment

- Gather VOE/VOI and source documents under consent.
- Calculate qualifying income with approved program-specific deterministic calculators.
- Treat self-employment, variable income, leave, public-assistance income, and other complex cases according to approved policy; never infer protected status.

### Assets and liabilities

- Reconcile statements, earnest money, reserves, large deposits, gifts, and source of funds.
- Reconcile application debts to bureau and verified obligations.
- Preserve calculation inputs, formulas, rounding rules, and evidence edges.

### Credit

- Pull the approved report after authorization.
- Store the vendor payload encrypted and produce a normalized, versioned view.
- Flag freezes, fraud alerts, disputes, thin files, mortgage history, liabilities, and score/model metadata.

### Collateral

- Order eligible appraisal/valuation products through an independence-preserving adapter.
- Track appraisal/valuation delivery to the applicant.
- Run appraisal, AVM, title, flood, condo/project, insurance, and property-eligibility controls.
- Version all valuation and revision events.

Human gates:

- Fraud alert or identity mismatch: specialist plus dual control.
- Low-confidence material extraction: processor/underwriter confirmation.
- Conflicting source documents: underwriter.
- Valuation/property exception: collateral specialist or appraisal review.

## Stage 4 — Eligibility, calculations, and AUS

Deterministic tools calculate:

- Qualifying income and monthly obligations.
- DTI and housing ratio.
- LTV, CLTV, and HCLTV.
- Funds to close and reserves.
- Loan limits, product parameters, and pricing inputs.

The Product Eligibility Agent evaluates versioned product rules and bank overlays. The AUS Integration Agent submits the exact controlled data snapshot to the approved GSE/investor system and records request hash, findings, messages, conditions, and version metadata.

The system should integrate with—not imitate—Desktop Underwriter, Loan Product Advisor, or government/investor underwriting where those systems govern eligibility.

Human gate: underwriter owns data accuracy, conditions, and any manual underwriting or policy exception.

## Stage 5 — Independent control pass

Before a candidate decision reaches a human:

- Reconcile every material fact to current evidence.
- Check stale, missing, conflicting, or superseded inputs.
- Run policy and model version controls.
- Verify the decision can produce accurate, specific principal reasons if adverse.
- Run prohibited-feature and proxy-risk tests appropriate to the approved model/control design.
- Run case-level compliance checks and route population-level fair-lending monitoring to a segregated environment.
- Check required notices, clocks, and valuation delivery.
- Confirm reviewer role and segregation of duties.

The Compliance Agent may block or escalate. It must not silently “fix” a credit outcome.

## Stage 6 — Human decision gate

The approval card contains:

- Requested loan and proposed disposition/terms.
- Validated key facts and calculations.
- AUS recommendation and messages.
- Bank-policy results and any overlays.
- Unresolved contradictions, fraud/valuation flags, and uncertainty.
- Conditions.
- Actual principal reason codes and evidence preview where adverse or counteroffered.
- Policy, model, tool, and evidence version hashes.

Available reviewer actions:

- Approve with conditions.
- Return for correction or more information.
- Escalate to senior underwriting, fraud, collateral, compliance, or legal.
- Counteroffer through a separately controlled workflow.
- Decline and approve the adverse-action package.
- Record a policy exception with named authority, rationale, compensating factors, expiration, and dual approval.

Baseline prototype policy:

| Scenario | Minimum authority |
| --- | --- |
| Clean approve/eligible case | Underwriter |
| Material evidence conflict or uncertain extraction | Underwriter |
| Counteroffer, manual underwrite, or adverse action | Senior underwriter |
| Fraud alert or policy override | Dual control; relevant specialist included |
| Compliance control failure | Compliance release plus credit authority where applicable |

No reviewer can approve an override they originated where bank separation-of-duties policy prohibits it.

## Stage 7 — Outcome branches

### Incomplete or suspended

- Generate a controlled missing-information notice where required.
- Set a reasonable response deadline, task owner, and delivery evidence.
- Resume from the persisted state without rerunning unchanged external checks.

### Conditional approval

- Publish conditions with owner, due date, satisfaction criteria, source requirement, and approval authority.
- Distinguish prior-to-doc, prior-to-funding, and post-closing conditions.
- Re-underwrite only the affected calculations/rules and any dependencies.

### Counteroffer

- Preserve the originally requested terms, reasons the request was not approved, offered terms, acceptance/expiration, and notice requirements.
- Do not rewrite a decline as an informal product recommendation.

### Adverse action

- Select principal reasons from factors actually used in the decision.
- Include required credit-report/score information when applicable.
- Render from approved templates, require the designated approval, deliver, and preserve the exact notice and evidence package.
- Keep LLM-generated prose outside the legal reason-selection path.

## Stage 8 — Final approval and closing

- Revalidate condition satisfaction, expiration dates, material changes, fraud controls, employment/assets where required, and final terms.
- Produce the Closing Disclosure and enforce the applicable waiting period/re-disclosure rules.
- Track appraisal/valuation delivery, title, insurance, closing protection, and funding authorization.
- Require clear-to-close approval separate from mere completion of tasks.

Human gates: final underwriter approval and closing/funding authority.

## Stage 9 — Post-close and monitoring

- Assemble the immutable loan decision and closing package.
- Run post-close QC sampling, defect severity, suspense/cure, and investor-delivery controls.
- Produce HMDA-ready data with validation and certification workflows.
- Monitor overrides, reason-code distribution, approval/denial outcomes, drift, extraction quality, vendor performance, and fair-lending indicators.
- Route complaints, disputes, and corrections back to traceable cases.

## State-machine rules

- Every command has actor, purpose, expected workflow version, idempotency key, and correlation ID.
- Every material output has evidence references and a producer/version.
- A task may complete while the workflow remains blocked at a gate.
- “Agent completed” never means “loan approved.”
- Retryable technical failures and non-retryable semantic failures have separate states.
- Reopened decisions create a new decision version; they never overwrite the signed prior decision.
- Deadline calculations are typed business-calendar operations, not prompt instructions.
