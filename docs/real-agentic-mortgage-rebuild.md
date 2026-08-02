# Apta real-agentic mortgage rebuild

Status: approved product direction. This document defines the target implementation and the minimum standard for any future demo. It does not describe the current scripted prototype as complete.

## Product objective

Build one deep, credible mortgage-processing vertical slice in which a small number of real agents perform consequential work against synthetic but realistic applicant data and documents. The agents must use actual models, retrieval, database queries, and deterministic mortgage tools. Their validated outputs must become durable inputs to downstream tasks.

The same mortgage workflow must run in two deployments:

- Conventional protected infrastructure, with institution-custodied logs and readable data inside authorized runtime boundaries.
- Weilliptic-protected execution, with TCrypt applied to the actual sensitive handoffs and wallet-signed, predecessor-linked receipts for the actual execution events.

The purpose is not to portray banks as careless. The comparison demonstrates two remaining gaps in otherwise mature infrastructure:

1. Sensitive values can remain readable inside authorized queues, tool calls, orchestrator state, and internal agent handoffs.
2. Operational logs are useful but remain within the operator's administrative domain; a later investigator benefits from independently finalized evidence of what was committed at execution time.

## Non-negotiable truthfulness standard

Apta must not use prewritten agent outcomes, artificial progress timers, browser-generated execution events, or a replay button as the core demonstration.

The live workflow begins with a genuine operational event such as a newly submitted application or an updated document. Every displayed status must be derived from backend state. Every claimed agent output must correspond to an actual model, retrieval, database, or tool execution. Nothing is filmed until a cold-start run completes without precomputed outcomes.

## Focus case

Use one difficult, realistic synthetic high-balance purchase case rather than many shallow cases. The anchor case should contain:

- Three bureau credit scores and realistic synthetic tradelines.
- Salary and restricted-stock income with documents that require reconciliation.
- A San Francisco property with market-calibrated comparable sales.
- An appraisal or automated valuation below the purchase price.
- A resulting LTV and DTI change.
- A versioned product policy and pricing matrix.
- A human underwriting gate.
- A possible complaint concerning denial, approval terms, appraisal treatment, or mortgage rate.

## Small, real agent constellation

### 1. Document and income evidence agent

- Reads actual synthetic PDFs stored in controlled object storage.
- Classifies documents and extracts typed fields through a real model call.
- Returns page-level and bounding-box provenance, confidence, and conflicts.
- Reconciles paystubs, W-2s, verification of employment, tax documents, and restricted-stock history.
- Invokes deterministic Rust income and DTI calculators.
- Produces a validated evidence package; it does not approve or price the loan.

### 2. Credit and liabilities agent

- Verifies consent and permissible purpose.
- Queries a local synthetic bureau table containing Experian, Equifax, and TransUnion scores plus report metadata.
- Selects the representative mortgage score through a versioned deterministic rule.
- Reconciles tradelines and monthly obligations against the application.
- Detects freezes, fraud alerts, disputes, inquiries, and newly opened debt.
- Produces validated credit facts for income/DTI, eligibility, pricing, and underwriting.

The LLM must not invent or calculate a bureau score. It may classify or explain report exceptions; deterministic code selects and reconciles scores.

### 3. Collateral valuation agent

- Queries synthetic but market-calibrated subject-property and comparable-sales tables.
- Selects comparable sales using geography, recency, property type, size, condition, lot, and market-area similarity.
- Applies deterministic, versioned adjustments.
- Produces an estimated value, confidence range, selected-comparable rationale, and exceptions.
- Routes weak comparable sets, material value gaps, and possible valuation-bias concerns to human review.

The UI must call this an automated collateral valuation or appraisal-review result. It must not misrepresent the system as a licensed human appraiser.

### 4. Credit risk and pricing agent

- Waits for validated income, credit, and collateral outputs.
- Queries versioned market rate sheets, product rules, loan limits, LLPA matrices, bank overlays, lock adjustments, and lender-margin data.
- Uses deterministic Rust calculations for every financial result.
- Produces multiple rate/points/lender-credit options with a complete adjustment stack.
- Excludes protected-class attributes and prohibited proxies from pricing.
- Escalates unsupported adjustments and discretionary overrides.

Expected-loss or actuarial analysis may supplement internal risk reporting, but it must not independently invent the consumer's mortgage rate. The customer rate must be reproducible from the rate sheet and approved pricing inputs.

### 5. Independent fair-lending assurance agent

This agent has no authority to approve, deny, or price the loan.

- Verifies that protected characteristics were unavailable to decisioning agents.
- Tests whether prohibited proxy features entered underwriting, appraisal, or pricing.
- Replays deterministic calculations and verifies that stated reasons match the factors actually used.
- Checks discretionary underwriting and pricing overrides.
- Performs similarly-situated, matched-pair, cohort, and counterfactual analysis under approved compliance methodology.
- Detects appraisal, geographic, denial, pricing, and terms disparities for compliance review.
- Builds a complaint-investigation and decision-defense package.

Protected demographic information required for HMDA and fair-lending monitoring must reside in a separately controlled compliance store. Decisioning agents must not receive it. The assurance agent receives purpose-limited access only for approved post-decision monitoring and investigation.

## Meaningful dependency graph

The agents must not merely run alongside each other and return summaries. Their outputs form an enforceable dependency graph:

```text
Application + documents
        |
        +--> Document/income evidence ----+
        |                                  |
        +--> Credit and liabilities -------+--> Credit risk and pricing
        |                                  |            |
        +--> Collateral valuation ----------+            v
                                                 Human underwriting gate
                                                          |
                                                          v
                                              Fair-lending assurance
```

Pricing cannot execute until the required upstream artifacts are validated. A document conflict, stale policy retrieval, missing bureau response, low-confidence valuation, or failed deterministic control must block or route the workflow. Downstream tasks consume artifact identifiers and typed outputs, not human-authored summaries.

## Data and persistence

PostgreSQL is the transactional system of record. The web UI must load its portfolio, application, tasks, evidence, decisions, and approvals from the API; TypeScript fixtures are not an authoritative data source.

Minimum data domains:

- Applicants, applications, borrower roles, properties, products, and application versions.
- Bureau reports, three-bureau scores, tradelines, liabilities, consent, and permissible-purpose records.
- Documents, versions, pages, extracted fields, bounding boxes, confidence, and content hashes.
- Income sources, calculations, DTI, assets, reserves, and reconciliation exceptions.
- Comparable sales, property features, valuation adjustments, value ranges, and appraisal-review findings.
- Rate sheets, LLPAs, product and eligibility rules, overlays, margins, lock terms, and pricing options.
- Workflow runs, durable tasks, dependencies, attempts, timeouts, retries, errors, and idempotency keys.
- Model, prompt, retrieval-index, policy, tool, calculator, and deployment versions.
- Human reviews, authority, attestations, rationales, overrides, and separation-of-duties results.
- Safe operational events, Weilliptic receipt references, chain results, and run manifests.

Actual synthetic PDFs and other artifacts must be stored in encrypted S3-compatible object storage or an explicitly controlled database artifact store. Document metadata and hashes remain in PostgreSQL.

## Real model, retrieval, and tool execution

Each model-backed agent must have:

- A narrow provider-agnostic model-client trait and at least one real implementation.
- A specialist-specific system prompt and strict structured-output schema.
- Bounded context assembled from authorized evidence.
- Schema validation, refusal handling, timeout, retry, and terminal-failure behavior.
- Deterministic application of validated output to domain state.
- Prompt, model, schema, input-manifest, output, latency, and error evidence.

Policy retrieval must operate over a versioned local corpus. Each result records the exact provision identifiers, text hashes, ranking scores, index version, retrieval query, and effective date. Deterministic rules—not model recall—perform eligibility and financial calculations.

## Weilliptic protection and proof

### TCrypt

TCrypt protects the actual sensitive fields crossing agent, queue, orchestrator, and tool boundaries, including:

- Applicant identity and SSN.
- Bureau scores, tradelines, account identifiers, and liabilities.
- Income, employer, assets, and DTI.
- Property address, valuation, comparable details, and loan amount.
- Pricing inputs and customer-specific rate results.

The UI may display tokens, commitments, contract calls, and verification status. It must never expose encryption keys, persistence identifiers, or unmasked plaintext returned for another service.

### Receipts

Every material execution event has a wallet-signed, predecessor-linked receipt committing to:

- Workflow run, task, agent, purpose, and application snapshot.
- Authorized input and evidence manifests.
- Database query/result, document, and tool-response hashes.
- Model, prompt, schema, retrieval index, policy, rate-sheet, LLPA, and calculator versions.
- Structured output, deterministic effect, reason codes, and downstream artifact.
- Human identity, authority, rationale, and override, when present.
- Previous receipt and finalized chain transaction.

The workflow must fail closed if a required receipt is not acknowledged. A final run-manifest receipt commits to the complete expected task and receipt set, allowing missing, substituted, altered, or reordered events to be detected.

Receipts prove what was committed. They do not make an incorrect extraction, biased policy, invalid comparable, stale retrieval, or wrong calculation correct. Legal non-repudiation also depends on identity binding, bank-controlled key custody, time, retention, access control, and governance.

## Complaint and decision-defense package

For a complaint involving denial, approval, rate, fees, appraisal, or possible discrimination, Apta reconstructs:

- The three bureau scores and representative-score selection.
- Income sources, excluded income, DTI, liabilities, and calculation versions.
- Property facts, selected comparable sales, adjustments, valuation, confidence, and LTV.
- Retrieved policy provisions and product eligibility rules.
- Rate sheet, LLPA cells, product adjustments, margin, lock period, points, credits, and final options.
- Exact decision and adverse-action factors actually considered.
- Decision-agent data grants demonstrating which attributes were and were not available.
- All human reviews, overrides, and rationales—or proof that none occurred.
- Fair-lending matched-pair, cohort, counterfactual, pricing-residual, and override analyses.
- Complete receipt-chain and run-manifest verification.

The defensible claim is not that AI cannot discriminate. The claim is that the bank can reconstruct and independently verify the executed decision path, demonstrate policy-consistent treatment, identify whether human discretion occurred, and detect alteration of the presented record.

## Live experience

The core demo is a live web application, not a narrated montage.

1. A new application or updated document is submitted.
2. The backend creates durable tasks from the workflow definition.
3. The UI streams actual database-backed task events over SSE or WebSocket.
4. Viewers watch documents being processed, bureau scores queried, comps selected, income and pricing calculated, and exceptions created.
5. Each task exposes its real inputs, evidence, model/tool call, structured result, deterministic effect, and downstream handoff at an appropriate disclosure level.
6. The workflow stops at a real human authority gate.
7. The reviewer acts through the backend and durable state changes.
8. The fair-lending assurance package executes after the decision.
9. Conventional and Weilliptic deployments process the same application and workflow definition.
10. A controlled alteration of a copied historical event demonstrates the difference between operator-custodied evidence and externally finalized commitments.

Narration is sparse. The product behavior provides the explanation.

## Acceptance gates before another video

- A fresh database and artifact store can be seeded and survive process restarts.
- The UI has no authoritative application or outcome fixtures.
- Real synthetic documents are processed from stored bytes.
- Every material extraction opens to its source page and coordinates.
- Real model requests and schema-validated responses exist.
- Real policy retrieval results and versioned provisions exist.
- Deterministic calculations and tool calls drive the displayed outcomes.
- Agent outputs become durable downstream inputs.
- Timeouts, retries, conflicts, corrections, and resumptions work.
- Human approval changes durable backend state and obeys authority rules.
- TCrypt protects the actual live sensitive handoffs.
- Receipts correspond to actual model, retrieval, tool, calculation, and human events.
- The receipt run manifest detects altered, missing, substituted, or reordered events.
- A complete cold-start workflow can be demonstrated without precomputed outcomes.
- The same workflow runs conventionally and with Weilliptic protection.

Only after these gates pass should a side-by-side video be recorded.
