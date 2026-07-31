# Apta + Weilliptic executive demo

## Core message

Same regulated agents. Same deterministic lending controls. Same accountable human decision. Weilliptic changes the quality, portability, and independent verifiability of the evidence produced by the workflow.

Avoid saying that the current production pattern is non-compliant or insecure. Banks already deploy strong IAM, encryption, monitoring, retention, and approval controls. The distinction is that evidence is commonly fragmented across systems, controlled by the institution that produced it, and expensive to reconstruct.

Avoid promising “total compliance.” Say: **continuous, independently verifiable compliance evidence for the scoped agent workflow**. Legal compliance still depends on bank policy, validation, governance, monitoring, and accountable people.

## Three-minute talk track

### 0:00 — Establish the controlled comparison

Open **Trust comparison**.

> “Both sides run the same nine mortgage agents against the same synthetic application. The policy, model versions, agency AUS, deterministic Rust calculations, and human underwriting authority are identical. We are changing only the evidence architecture.”

Point to the unchanged controls in the hero and the identical agent constellation.

### 0:25 — Explain the left lane honestly

> “This is a credible production pattern today: service identities in IAM, TLS and KMS, tokenization, application and SIEM logs, WORM retention, SSO, and an approval database. A well-governed bank can operate compliantly this way.”

> “The proof gap appears during an examination, incident, dispute, model change, or vendor migration. Who acted, what exact private data was used, whether a record changed, and which package a human approved must be reconstructed across multiple institution-controlled systems.”

### 1:05 — Run both lanes

Select **Run the comparison**.

For each aligned row, use one sentence:

1. **Identity:** “A log records an agent identity; a receipt cryptographically proves the workload identity.”
2. **PII:** “Encryption protects storage and transport; TCrypt also commits to the protected input and supports authorized verification without publishing PII.”
3. **Handoffs:** “Trace IDs help reconstruct calls; linked receipts make missing, reordered, replayed, or substituted actions evident.”
4. **Decision:** “Version rows support replay; a signed manifest binds the outcome to the exact evidence, policy, model, pricing, and AUS result.”
5. **Human:** “An approval row records the reviewer; a human receipt binds identity, authority, rationale, package version, and resume transition.”
6. **Audit:** “The left produces an evidence project; the right produces a verifiable evidence packet.”

### 2:10 — Land the value

Point to **The Weilliptic difference** and **Four questions from an examiner**.

> “Weilliptic does not replace the bank’s controls and it does not make the credit decision. It makes the controls prove themselves while the workflow runs.”

> “That gives the institution portable agent identity, private-input integrity, end-to-end auditability, stronger non-repudiation, faster examinations, and evidence that survives changes in models, vendors, and infrastructure.”

### 2:45 — Close

> “The difference is not more autonomous agents. The difference is accountable agents whose material actions can be verified without asking the operator to prove its own logs.”

## Questions to anticipate

- **Does Weilliptic guarantee compliance?** No. It strengthens the evidence layer for defined controls; institutional governance and legal obligations remain.
- **Does PII go on-chain?** No. The design commits to protected content and exposes only the proof artifact; authorized reveal remains controlled.
- **Does Weilliptic approve the loan?** No. The human authority gate and deterministic bank policy are unchanged.
- **Is the demo submitting to WeilChain?** The current repository exercises local cryptographic verification and shows anchor readiness. It does not display a transaction hash until a configured submission succeeds.
- **Why not just use immutable logs?** Immutable logs are useful. Receipts add workload signatures, portable content commitments, linked cross-agent evidence, selective private-input verification, and independent anchoring.
