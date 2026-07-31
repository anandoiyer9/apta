# Charaka constellation lineage

The concrete reference is the private repository `weilliptic-charaka-rust-voice-agent-constellation-demo`, including its `main` and `WEILLIPTIC` branches. Apta (whose repository and internal packages retain the original Rina identifiers) preserves selected orchestration, privacy, trace, receipt, and testing patterns. It does **not** port or use Charaka's voice, audio, telephony, speech, or conversational-agent stack.

## Patterns to carry forward

| Charaka pattern | Mortgage adaptation |
| --- | --- |
| Deterministic orchestrator selects relevant specialists | A durable orchestrator selects eligible agents from workflow state, prerequisites, consent, product, and unresolved conditions |
| Specialists run concurrently with Tokio | Independent identity, document, income, asset, credit, and collateral tasks fan out concurrently after their gates open |
| “Specialists extract; code judges” | AI proposes structured facts; approved Rust calculators, rules, validated models/AUS, and human authorities determine outcomes |
| Hard PHI gate before identity verification | Code-enforced consent, permissible-purpose, identity, role, and field-level PII grants before any agent/tool access |
| Strict closed JSON schemas with bounded retry | Versioned agent input/output schemas; malformed or unsupported findings retry once, then become explicit task failures |
| `apply()` deterministically folds specialist output into state | Validated findings become commands evaluated by the mortgage state machine; agents cannot mutate application state directly |
| Central `TraceBus` is the choke point for every handoff | One persisted event/evidence bus emits a redacted observable event and stores restricted payloads separately by encrypted reference |
| `specialist.effects` records the actual state delta | `deterministic_effect` records facts accepted/rejected, conditions/tasks created, gates changed, and evidence links |
| Post-LLM guardrail can replace an unsafe reply | Output policy can block unsupported claims, PII disclosure, invented conditions, or reasons inconsistent with the signed decision package |
| Escalation is monotonic | Credit/compliance authority can rise but not be silently lowered; fraud, overrides, adverse action, and control failures require named release authority |
| Specialist failures degrade without crashing the turn | Optional summarization can degrade; mandatory identity, consent, credit, disclosure, AUS/policy, or compliance failures block the workflow safely |
| `ScriptedClient` drives the full loop offline | Scripted model and vendor adapters run synthetic applications end-to-end with zero API calls and deterministic golden assertions |
| Dashboard observes the same trace bus as the live workflow | React UI consumes the same redacted persisted events as operators and auditors, using SSE plus replay cursor |
| WEILLIPTIC branch seals trace PII and hash-chains receipts | Restricted payloads are encrypted before persistence; canonical events receive commitments/hash links, with optional external anchoring of non-sensitive commitments |

## Deliberate differences

### Per-turn memory becomes multi-day durable state

Charaka's `ConversationState` is appropriate for a bounded call. A mortgage can run for weeks, pause for people and vendors, cross disclosure deadlines, and reopen after changed circumstances. Every transition, retry, timer, approval, and external response therefore persists transactionally in PostgreSQL with an outbox.

### A primary conversational agent is not the decision authority

Apta has no conversational primary agent and no LLM “lead underwriter.” Its lead component is a Rust workflow orchestrator. An LLM may write a grounded internal summary or applicant-friendly written explanation only after the authoritative facts, disposition, terms, conditions, and reason codes exist.

### The trace UI cannot receive full prompts

Charaka's base trace can show full prompts/messages, and its WEILLIPTIC mode later seals sensitive fields. For mortgage PII, the safe contract is stricter by construction:

- The ordinary event never has a free-form `data: Value` field.
- Observable events contain allow-listed metadata such as agent, stage, outcome, duration, counts, approval requirement, and commitments.
- Full prompts, vendor responses, document extractions, and state deltas are restricted evidence objects, not browser trace fields.
- Authorized detail retrieval is a separate purpose-bound request that creates an access event.
- Encryption is mandatory for restricted persistence, not an optional demo mode.

### Required controls block rather than “gracefully skip”

Charaka can skip a failed support specialist and still complete a conversational turn. Mortgage agents are classified by criticality. A narrative summary can fail open; identity/consent, credit, policy, decision explanation, disclosure, and approval controls fail closed. The failure taxonomy is explicit and testable.

### Source adapters and the system of record are separate

Charaka reads embedded JSON or a PostgreSQL EHR into one record shape and intentionally writes nothing back. Apta keeps that adapter pattern for LOS, customer, bureau, and document sources, but it also owns a transactional workflow/evidence database. Source snapshots are immutable and linked to the originating system/version.

## Mortgage trace vocabulary

The initial redacted vocabulary extends Charaka's event grammar:

- `workflow.transition`
- `pii.gate`
- `agent.request`
- `agent.response`
- `deterministic.effect`
- `policy.evaluation`
- `external_tool.call`
- `approval.gate`
- `guardrail.override`
- `receipt.anchored`

Each event has correlation/application/task references, monotonic sequence, workflow stage, actor, outcome, duration, evidence count, approval requirement, restricted payload reference, and optional receipt commitment. It never contains raw applicant values.

## Test strategy inherited from Charaka

Build the real orchestration path around narrow provider traits, then supply scripted zero-network implementations for tests. Golden scenarios must assert not only business outcomes but also:

- Which agents were eligible and which were denied data access.
- Exact workflow transitions and gates.
- Deterministic calculations and policy results.
- Evidence lineage completeness.
- Required human authority and separation of duties.
- Actual adverse-action reasons.
- No PII in redacted events, logs, prompts, URLs, or metrics.
- Receipt-chain verification and pinpointed tamper detection.
- Idempotency under duplicated vendor responses and commands.
- Fail-open versus fail-closed behavior by agent/control classification.
