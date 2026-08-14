# Apta live Weilliptic integration

This branch adds three external proof paths to the same Apta mortgage control plane. It
does not replace the mortgage domain rules, deterministic calculations, evidence lineage,
or authenticated human lending authority implemented on `main`.

| Capability | Apta implementation | Success condition |
| --- | --- | --- |
| Execution receipts | Official WADK wallet client `audit_with_result` (or direct execution of the active official auditor address) | The wallet-authorized audit transaction is finalized and its block, batch, transaction index, result commitment, and receipt identifier are returned |
| Agent handoff protection | Deployed TCrypt `mask(text)` and `unmask(hash, location)` | Every selected field is tokenized, the protected JSON contains the returned token, and an authorized-edge unmask round trip matches |
| Durable human gate | Apta mortgage StepAgent plus Cerebrum FlowRegistry | The applet pauses at `HumanUnderwritingAuthority`, the commitment-only context is persisted, and a later human attachment resumes to `Done` |

There is no local receipt signer, TCrypt substitute, fabricated chain response, or sandbox
fallback. `GET /api/weilliptic/status` reports a capability as live-verified only after a
real call succeeds in the current API process.

Current public contracts on reprovisioned us-west pod
`POD_83d8d0a1ecd94978afd1c7725580bcbe` (verified 2026-08-14):

| Contract | Address |
| --- | --- |
| Official auditor | `aaaaaa34vnaoz7awnqlufeiddszlsagshs6kxi7n7qnr7nkgiwxgibky5m` (normally SDK-resolved) |
| Apta mortgage StepAgent | `aaaaaazbus5sfz7sj65s3kfyje7x6h3cgoi4z5me3c6iaubiroool54x3y` |
| Apta FlowRegistry | `aaaaaaz6gpj4fhca3yj5h3fjmekqh7yhfyjo4ndo4j2wtued73glpjd3c4` |
| TCrypt | `aaaaaa4vfhlzns5j45jheptzcedljf7ms77svqt7an3xovbks2rn3b5sii` |

Marauder derives its visible **Name** column from the WIDL interface name rather than the
deployment record's `name` field. The Apta-owned mortgage contracts therefore publish the
distinct interface names `AnviaMortgageStepAgent` and `AnviaMortgageFlowRegistry`. Their
method signatures and stable contract addresses are unchanged.

The StepAgent's inspected public owner is the address in the supplied `gaccount0.wc`
export: `d9290afd2aee7943a1250ff256ad5961968767df8cfbbcfeadc9b4907b17f9020c4c9752`.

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

The current platform generation exposes TCrypt by direct public contract address even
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

On 2026-08-14, the interfaces were upgraded in place to the Marauder-visible names
`AnviaMortgageStepAgent` and `AnviaMortgageFlowRegistry`, with Organization set to `Anvia`
and mortgage-specific descriptions. The FlowRegistry display-name upgrade finalized at
block `884997` (batch
`affeae347ae2187995440111e56ebe20f24c2d8d3ca174ff9b69f68d23e48af8`), and the
StepAgent display-name upgrade finalized at block `885136` (batch
`4380ad3b84d91ff13cf1329fade1ee7ac6f47ed8fcc8026223946cf7a9337899`). Their
contract addresses and callable method signatures remained unchanged.

Post-upgrade direct tests passed for the auditor, TCrypt, and FlowRegistry. The final
PostgreSQL-backed preflight also reported `PASS`: its receipt finalized at block `886122`
(batch `5f11390386c1bca3b6f7680cba1be73fd042b5a61cc8008a727d8ed6677ede0c`), TCrypt
protected ten fields across four handoffs through twenty finalized mask/unmask calls, the
StepAgent paused at block `886178`, and the human attachment and completed-context
deletion finalized at blocks `886189` and `886202`.

## Pinned SDK and bounded compatibility patch

The official public WADK is a submodule pinned to release `0.1.4`, commit
`f919974d94ada6f42c30b14f87fb5c3827741afd`, at `vendor/weilliptic-wadk`.

WADK 0.1.4 does not expose the transaction result returned by every operation used here.
`vendor/weilliptic-wallet-patched` is a bounded copy of its Rust wallet crate. The exact
changes are recorded in `APTA_PATCHES.md`: preserve the minted wallet address, improve
HTTP errors, return the already-received audit transaction result, and return the
already-received FlowRegistry transaction results. Wallet parsing, signing, WIDL encoding,
contract invocation, and network transport remain Weilliptic code.

## Data boundary

The receipt request contains only canonical control facts: opaque application/event
references, actor and authority commitments, policy/workflow versions, evidence
commitments, input/output commitments, timestamps, and predecessor references. Names,
SSNs, bureau values, income and asset values, property details, document bodies, and free
form reviewer rationale are excluded.

The TCrypt route reads a current synthetic Apta case and protects ten fields over four
representative boundaries:

1. application intake to credit agent;
2. document agent to income agent;
3. credit agent to decision agent; and
4. appraisal agent to actuarial pricing agent.

The browser receives the tokenized payload, commitments, finalized contract-result
commitments, and round-trip result. TCrypt's query calls do not return a non-zero block
height, so Apta does not present one. The browser never receives TCrypt recovery keys, persistence identifiers, or
unmasked values from the proof endpoint.

The Cerebrum `ExecutionContext` is commitment-only. It contains the opaque application and
approval references, decision version, workflow/policy versions, and evidence-manifest
commitment. It contains no borrower, property, credit, income, asset, or document data.

## Live API

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `GET` | `/api/weilliptic/status` | Return the SDK pin, public contract IDs, wallet address, and process-local live-verification state |
| `POST` | `/api/applications/{id}/run` | Run the same bounded Apta workflow and issue its provider-independent receipt through WeilChain |
| `POST` | `/api/applications/{id}/weilliptic/handoffs` | TCrypt-protect and round-trip-verify four current application handoffs |
| `POST` | `/api/applications/{id}/weilliptic/cerebrum/start` | Execute the mortgage StepAgent and persist the pending human gate |
| `POST` | `/api/applications/{id}/weilliptic/cerebrum/resume` | Attach a human-decision commitment and resume the durable flow |
| `GET` | `/api/applications/{id}/weilliptic/cerebrum/{flow_id}` | Read the commitment-only persisted context |

The UI's **Under the hood** screen calls these endpoints directly. It presents no receipt,
TCrypt block, or Cerebrum persistence block before the corresponding external call succeeds.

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
