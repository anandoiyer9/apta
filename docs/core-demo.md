# Core mortgage demo

## Product boundary

The demo is a desktop/browser mortgage operations application. It demonstrates multi-agent work through visible workflow state, evidence, handoffs, control decisions, and human approvals.

It does not contain:

- Voice agents or phone calls.
- Microphone or speaker access.
- Speech-to-text or text-to-speech.
- Audio files, filler speech, silence detection, or voice latency controls.
- A conversational primary agent.
- A chatbot as the main interface.
- Autonomous approval, counteroffer, pricing, or adverse action by an LLM.

## Demo inputs

- Synthetic mortgage applications loaded from PostgreSQL.
- Synthetic W-2s, pay stubs, bank statements, purchase contracts, credit responses, appraisal reports, and verification responses.
- Encrypted document objects plus metadata, hashes, and page/field evidence.
- Versioned synthetic bank policy, product, AUS, vendor, and model snapshots.

No real customer PII is used in development or demonstration.

## Demo screens

1. **Application pipeline** — select a synthetic application and see current stage, owner, deadlines, blockers, conditions, and open approvals.
2. **Application workspace** — masked borrower facts, requested loan, documents, verified financial facts, calculations, property, and conditions.
3. **Workflow map** — watch background agents and deterministic tools fan out, complete, block, retry, and hand off work.
4. **Under the hood** — inspect redacted agent requests/responses, policy evaluations, tool calls, database writes, effects, timings, and receipt commitments.
5. **Evidence graph** — follow a fact or decision factor back to its document version, page, field, extraction, transformation, and reviewer action.
6. **Approval center** — approve, return, or escalate underwriting items with role and separation-of-duties controls.
7. **Decision explanation** — compare requested versus proposed terms and show actual policy/AUS/model factors, conditions, and notice preview.
8. **Compliance console** — show application/disclosure clocks, valuation delivery, adverse-action readiness, HMDA lineage, and blocking controls.

## Demo sequence

1. Open a synthetic conventional purchase application.
2. Show the six-piece application trigger and disclosure deadlines.
3. Start processing from the UI.
4. Watch identity, documents, income, assets, credit, and collateral agents run concurrently.
5. Click a document extraction and trace it to the source page/field.
6. Show deterministic income, DTI, LTV, eligibility, and AUS outputs.
7. Introduce one material conflict or low-confidence extraction and watch the workflow create a human review gate.
8. Resolve the issue in the Approval Center with an attributable reviewer decision.
9. Produce either conditional approval or a synthetic adverse-action branch with actual reason codes.
10. Replay the complete application from persisted events, evidence hashes, policy/model versions, and approval records.

## Technical shape

- Rust/Axum API and workflow worker.
- Tokio concurrency for independent background agents.
- PostgreSQL state, evidence metadata, timers, approvals, audit events, and transactional outbox.
- Encrypted S3-compatible object storage for source documents and generated artifacts.
- React/TypeScript web workbench with SSE updates and replay cursor.
- Scripted model and vendor adapters by default, so the demo is deterministic, offline-capable, and free of third-party API cost.

Charaka's reusable contribution is the constellation execution discipline: select bounded specialists, run eligible work concurrently, validate structured findings, apply effects deterministically, route every handoff through one trace choke point, and test the full path with scripted providers. The voice layer is intentionally excluded.
