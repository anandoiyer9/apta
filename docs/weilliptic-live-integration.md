# Apta live Weilliptic integration

This branch adds three external proof paths to the same Apta mortgage control plane. It
does not replace the mortgage domain rules, deterministic calculations, evidence lineage,
or authenticated human lending authority implemented on `main`.

| Capability | Apta implementation | Success condition |
| --- | --- | --- |
| Execution receipts | Official WADK wallet client executing the auditor applet's `validate_and_persist_receipt` method | The auditor validates the safe content hash and returns its platform-issued receipt ID and storage location |
| Agent handoff protection | Provider-neutral adapter: TCrypt when available, otherwise an explicitly labeled bank-controlled AES-256-GCM envelope with HKDF-SHA256 field keys | Every selected field is encrypted, route/purpose is authenticated as AAD, and the authorized recipient boundary verifies decryption |
| Durable human gate | Apta mortgage StepAgent plus Cerebrum FlowRegistry | The applet pauses at `HumanUnderwritingAuthority`, the commitment-only context is persisted, and a later human attachment resumes to `Done` |

Apta uses that auditor-returned identifier verbatim as both the domain receipt ID and the
provider proof's chain receipt ID. It does not construct a local display identifier from the
request hash or transaction metadata. The provider-proof commitment binds the exact metadata
returned by the SDK: receipt ID, storage location, status, result commitment, and any optional
chain-position fields actually present. It does not pretend to be the wallet's raw signature.

There is no local receipt signer, fabricated chain response, or sandbox fallback. The secure
envelope is not called or represented as TCrypt. `GET /api/weilliptic/status` reports each
capability and provider independently and marks it live-verified only after a real operation
succeeds in the current API process.

## Current platform readiness — 2026-08-27

The branch is locally complete and fail-closed. The current us-west pod is
`POD_99d6f40fa51d4ff69796388bc0f5ed2e`, and the designated Vistara wallet successfully
deployed the current Apta applets:

- Apta FlowRegistry: `aaaaaa7mlyzggthb3qcbqpwf34b6idzsi75stiezfkq26nsyqtvpbpj3ui`;
- Apta mortgage StepAgent: `aaaaaa2d2dmrhohkngsi7fxwecbpiwmdflfants552ltuvuytnd3y7xaou`.

The complete Cerebrum path is live-verified in this generation: StepAgent pause,
FlowRegistry persistence and reload, human-decision attachment, resume, and finalization
all succeeded with no applicant PII in the persisted context.

The designated Vistara account is now enrolled. A live Auditor test finalized and returned
receipt ID
`engineering.vistara_d9290afd2aee7943a1250ff256ad5961968767df8cfbbcfeadc9b4907b17f9020c4c9752_1944a6eb6fb666d312d35c400d3b9f6a1622e8ba825b2b83f27081c0997933e0`
at storage location `131073`. The receipt identifier is the platform response, not a locally
constructed display value.

TCrypt remains unavailable in the current pod: it does not resolve through Sentinel, the prior real TCrypt address no longer has
  contract metadata, and the official documentation publishes neither a current address
  nor a deployable TCrypt artifact.

Apta therefore uses the real Weilliptic Auditor and Cerebrum paths, while the data-in-flight
control is the separately identified Apta secure-envelope provider. It does not claim TCrypt
protection for this generation. The exact handoff and verification procedure is in
[`weilliptic-deployment-readiness-2026-08-21.md`](weilliptic-deployment-readiness-2026-08-21.md).

The complete alternative-path preflight passed on 2026-08-27 against `app_ops_056`:

- six persisted handoffs encrypted 19 fields with AES-256-GCM and HKDF-SHA256;
- all 19 recipient-boundary decrypt checks passed;
- six distinct Auditor-issued receipt IDs were returned at storage location `131073`;
- the protected payloads, field commitments, receipt IDs, and locations survived a fresh
  PostgreSQL repository read;
- the StepAgent paused at human authority, FlowRegistry persisted at block `3343842`, the
  human attachment finalized at `3343856`, and the completed context finalized at `3343874`;
- `/api/weilliptic/status` reported `all_live_verified` for receipts, configured handoff
  protection, and Cerebrum while reporting TCrypt independently as `blocked`.

The current Auditor SDK response supplies its persisted receipt ID and storage location but
does not populate block, batch, transaction-index, or creation-time fields. Apta's receipt
contract models those chain-position fields as optional and never fabricates them. The
provider-proof commitment binds exactly the metadata the platform actually returned.

Historical public contracts on the retired us-west pod
`POD_83d8d0a1ecd94978afd1c7725580bcbe` (verified 2026-08-14; do not reuse after restart):

| Contract | Address |
| --- | --- |
| Official auditor | `aaaaaa34vnaoz7awnqlufeiddszlsagshs6kxi7n7qnr7nkgiwxgibky5m` (normally SDK-resolved) |
| Apta mortgage StepAgent | `aaaaaazbus5sfz7sj65s3kfyje7x6h3cgoi4z5me3c6iaubiroool54x3y` |
| Apta FlowRegistry | `aaaaaaz6gpj4fhca3yj5h3fjmekqh7yhfyjo4ndo4j2wtued73glpjd3c4` |
| TCrypt | `aaaaaa4vfhlzns5j45jheptzcedljf7ms77svqt7an3xovbks2rn3b5sii` |

Marauder derives its visible **Name** column from the WIDL interface name rather than the
deployment record's `name` field. The Apta-owned mortgage contracts therefore publish the
distinct interface names `AptaMortgageStepAgent` and `AptaMortgageFlowRegistry`. Their
method signatures and stable contract addresses are unchanged.

The 2026-08-14 StepAgent owner shown below was created with the then-designated
`gaccount0.wc` export. That is historical deployment evidence, not the wallet authorized
for the current generation.

All current deployment, SDK, receipt, TCrypt, and platform operations use the designated
Vistara wallet at
`/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc`. The wallet
is a platform single-account export. Apta's bounded loader retains its minted address and
active organization/subgroup; deployment tooling selects the same exported account as the
signer. Key material is used only from a permission-restricted runtime file and is never
copied into the repository or printed by Apta.

## Historical platform proof — do not reuse after a restart

The platform FlowRegistry build tested before reprovisioning used the documented
`namespace:flow_id` composite key, but its collection runtime rejected `:` as reserved.
This was reproduced directly against both regional deployments on 2026-08-12.
`applets/apta_flow_registry`
publishes the same three WIDL methods with a validated `_`-joined key. Its current direct
registry smoke test persisted and deleted context at blocks `30435` and `30448`. The Apta
StepAgent resolves this registry by its deployed name, `apta_flow_registry_v2`.

On the 2026-08-13 pod generation, applet-internal cross-contract calls to the registry
returned a platform `Connection refused` error while direct typed WIDL calls to both
contracts succeeded. The host adapter therefore performs context persistence and the
human-decision attachment through `FlowRegistryClient`, then executes the resulting
commitment-only context through the mortgage StepAgent. Both sides remain real WeilChain
contract calls; no context or proof is replaced with local state.

The platform generation active at that time exposed TCrypt by direct public contract address even
though `tcrypt` does not resolve through WNS. Apta therefore pins that observed address
for this generation and still fails closed if the contract call cannot be completed. It
never substitutes local encryption or a fabricated proof.

The final database-backed preflight on 2026-08-13 reported `all_live_verified`: the audit
receipt finalized at block `35789` (batch
`315c328d64a59cae15e4f825c98d94cba49bf720eb2b1760690cd2557ef81dd2`), TCrypt
protected ten fields across four agent handoffs through twenty mask/unmask calls, the
StepAgent paused at the human gate with its context at block `35840`, and the human
attachment and completed-context deletion finalized at blocks `35852` and `35873`.

## Current live deployment proof

On 2026-08-14, both Apta-owned applets were upgraded in place so their public contract
addresses remained stable. The Apta FlowRegistry upgrade finalized at block `759871`
(batch `ca051016b9ab0ae4f6b08acb81ad4a1023b6809e2d755753ce696f246283f6ac`), and the
Apta mortgage StepAgent upgrade finalized at block `759964` (batch
`200eb708176d6c4aea30eb40a9aad5d6511b930a8cfe5c21f33a3f965e97fa08`). The
Weilliptic-owned auditor and TCrypt system applets were verified as present and were not
replaced by Apta-owned copies.

Direct post-upgrade live tests passed for all three integrations. The audit test finalized
at block `760214` (batch
`6eb58383b01ef9b16c0bc13d3f489220f6c0c1be5a25feda9377836aab364f8c`); TCrypt
masked and unmasked the focused smoke-test fields without exposing their plaintext in the
protected payload; and the FlowRegistry persist/delete test finalized at blocks `760214`
and `760229`.

The subsequent PostgreSQL-backed end-to-end preflight reported `PASS`. Its application
receipt finalized at block `760982` (batch
`2ffeb677662845c630ab6f32dc1cfec9e86aaec28b3ff1fd2911606c8d67febf`), TCrypt
protected ten fields across four agent handoffs through twenty finalized mask/unmask
calls, the StepAgent paused at `Pending` with its context at block `761036`, and the human
attachment and completed-context deletion finalized at blocks `761051` and `761069`.

The current Marauder display labels were finalized as `AptaMortgageStepAgent` and
`AptaMortgageFlowRegistry`, with Author and Organization both set to `Apta`. The
FlowRegistry identity correction finalized at block `896425` (batch
`a4288ebb5dc79e2d055f8787b59be7808910fa2c44e3dcdb412959e4f714d45d`), and the
StepAgent identity correction finalized at block `896546` (batch
`62252541513bd511559eba51502d70bc11ae4e717ba524b25572beee65569681`). The stable
contract addresses and callable method signatures were preserved.

The corrective PostgreSQL-backed preflight reported `PASS`: its receipt finalized at block
`896802` (batch `c3e1ac5ae123186473f3bb53afc0e08e403281b19fd85bc79fe56bc57e3ace38`), TCrypt
protected ten fields across four handoffs through twenty finalized mask/unmask calls, the
StepAgent paused at block `896858`, and the human attachment and completed-context
deletion finalized at blocks `896878` and `896897`.

On 2026-08-15, the current auditor interface was inspected through the official CLI. Apta
switched the visual handoff ledger from the generic `audit(log)` mutation to
`validate_and_persist_receipt(org, subgroup, hash, content)`. A live PostgreSQL-backed
run protected all four displayed handoffs with TCrypt and received four distinct auditor
receipt IDs. The auditor returned storage location `131073` for each receipt. The API now
fails closed unless every TCrypt round trip is verified and every auditor call returns a
non-empty platform receipt ID.


## Pinned SDK and bounded compatibility patch

The official public WADK is a submodule pinned to commit
`d9783cc53fe41ecfd1685bb9dadd7f15684a5e94` at `vendor/weilliptic-wadk`.
That revision adds current wallet organization/subgroup handling and resolves the auditor
through its current `auditor::weil` service name.

The current WADK does not expose the transaction result returned by every operation used here.
`vendor/weilliptic-wallet-patched` is a bounded copy of its Rust wallet crate. The exact
changes are recorded in `APTA_PATCHES.md`: improve HTTP errors, expose the auditor's
persisted receipt response with the official wallet's organization identity, and return
the already-received FlowRegistry transaction results. The bounded copy also retains the
single-account export loader present in earlier official WADK revisions because the
designated platform export is not a multi-account wallet container. Address semantics,
organization fields, signing, WIDL encoding, contract invocation, and network transport
remain Weilliptic code.

## Data boundary

The receipt request contains only canonical control facts: opaque application/event
references, actor and authority commitments, policy/workflow versions, evidence
commitments, input/output commitments, timestamps, and predecessor references. Names,
SSNs, bureau values, income and asset values, property details, document bodies, and free
form reviewer rationale are excluded.

The handoff-protection route reads a current synthetic Apta case and protects the fields on
six persisted workflow boundaries, including:

1. document intelligence agent to three-bureau credit agent;
2. three-bureau credit agent to pricing agent;
3. income agent to decision agent; and
4. appraisal agent to decision agent.

With the current secure-envelope provider, the browser receives ciphertext, the non-secret
key reference, nonce/AAD/ciphertext commitments, and recipient-boundary verification. It
never receives the master key or decrypted values from the proof endpoint. If TCrypt is
restored, the dormant provider adapter can instead return its tokens and mask/unmask evidence.

The Cerebrum `ExecutionContext` is commitment-only. It contains the opaque application and
approval references, decision version, workflow/policy versions, and evidence-manifest
commitment. It contains no borrower, property, credit, income, asset, or document data.

## Live API

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `GET` | `/api/weilliptic/status` | Return the SDK pin, public contract IDs, wallet address, and process-local live-verification state |
| `GET` | `/api/applications/{id}/agent-communications` | Reload the PostgreSQL-backed handoff and proof projection |
| `POST` | `/api/applications/{id}/agent-communications` | Protect every persisted handoff with the configured provider, issue one Auditor receipt per handoff, and atomically persist the returned evidence projection |
| `POST` | `/api/applications/{id}/run` | Run the same bounded Apta workflow and issue its provider-independent receipt through WeilChain |
| `POST` | `/api/applications/{id}/weilliptic/handoffs` | Protect and recipient-boundary-verify the current application handoffs |
| `POST` | `/api/applications/{id}/weilliptic/cerebrum/start` | Execute the mortgage StepAgent and persist the pending human gate |
| `POST` | `/api/applications/{id}/weilliptic/cerebrum/resume` | Attach a human-decision commitment and resume the durable flow |
| `GET` | `/api/applications/{id}/weilliptic/cerebrum/{flow_id}` | Read the commitment-only persisted context |

The UI's **Under the hood** screen calls these endpoints directly. It presents no receipt,
provider evidence, receipt identifier, or Cerebrum persistence block before the corresponding
operation succeeds.

## Run and verify

API:

```bash
cd /Users/anandr/Documents/GitHub/apta
./scripts/demo-weilliptic-live.sh
```

The launcher defaults to the populated local `apta` PostgreSQL database at
`postgres://anandr@127.0.0.1:5432/apta`; override `DATABASE_URL` if the local role or
server differs.

UI:

```bash
cd /Users/anandr/Documents/GitHub/apta/web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

Preflight, after the API is ready:

```bash
cd /Users/anandr/Documents/GitHub/apta
node scripts/preflight-weilliptic-live.mjs
```

Preflight performs real receipt, TCrypt, StepAgent, FlowRegistry, human-context attachment,
and resume calls. It stops immediately if any capability—including TCrypt—is not configured.
Restart the API after preflight to reset its process-local proof status and receipt
idempotency cache before a recorded demo.

## Compliance claim boundary

Receipts strengthen evidence that a wallet-authorized action and committed payload were
submitted and accepted. TCrypt reduces disclosure at selected intermediate boundaries.
Neither proves that a source document was true, a retrieval result was correct, a lending
policy was lawful, a model was unbiased, or a decision was compliant. Bank governance,
fair-lending analysis, model validation, access control, retention, legal hold, incident
response, and independent assurance remain required.

## Official references

- [Weilliptic receipts](https://docs.weilliptic.ai/docs/explainers/receipts/)
- [Receipts for custom agent frameworks](https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/)
- [Cerebrum agents](https://docs.weilliptic.ai/docs/tutorials/cerebrum-agents/)
- [StepAgent human-in-the-loop](https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/)
- [Deploying applets](https://docs.weilliptic.ai/docs/tutorials/deploy_applets/)
- [Client SDK](https://docs.weilliptic.ai/docs/explainers/client-sdk/)
