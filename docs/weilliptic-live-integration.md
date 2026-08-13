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

Current public contracts on the reprovisioned us-west network (verified 2026-08-13):

| Contract | Address |
| --- | --- |
| Official auditor | `aaaaaaz4ywor5tjfpptinaaknd3ssdvn2wbk7hfaouxlazf5piwjn37y64` (normally SDK-resolved) |
| Apta mortgage StepAgent | `aaaaaaywosxbixznqnzhdf5brbkvy3d4w3s6m7bqmb5ctxr6tvozgwpetm` |
| Apta FlowRegistry | `aaaaaays4sxkkw5uyaggxyh5v43rfkfywmxmeb6s5hh55kk5gf3pfel72y` |
| TCrypt | Awaiting Weilliptic platform provisioning on the new pod generation; set `WEILLIPTIC_TCRYPT_CONTRACT_ID` when supplied |

The StepAgent's inspected public owner is the address in the supplied `gaccount0.wc`
export: `d9290afd2aee7943a1250ff256ad5961968767df8cfbbcfeadc9b4907b17f9020c4c9752`.

The platform FlowRegistry build tested before reprovisioning used the documented
`namespace:flow_id` composite key, but its collection runtime rejected `:` as reserved.
This was reproduced directly against both regional deployments on 2026-08-12.
`applets/apta_flow_registry`
publishes the same three WIDL methods with a validated `_`-joined key; its live persistence,
lookup, and deletion round trip on the current pod finalized at blocks `24761` and `24775`.
The Apta
StepAgent resolves this registry by its deployed name, `apta_flow_registry_v2`.

On the 2026-08-13 pod generation, applet-internal cross-contract calls to the registry
returned a platform `Connection refused` error while direct typed WIDL calls to both
contracts succeeded. The host adapter therefore performs context persistence and the
human-decision attachment through `FlowRegistryClient`, then executes the resulting
commitment-only context through the mortgage StepAgent. Both sides remain real WeilChain
contract calls; no context or proof is replaced with local state.

The official auditor receipt path was reverified after reprovisioning at block `23114`,
batch `c661df8f1ba295b8b21fb7e3dfcd2dddc5a907e690468dc8d62d30a2be53682d`.
TCrypt had not yet been reprovisioned in either advertised pod when this checkpoint was
created. The full preflight therefore remains intentionally fail-closed until an active
TCrypt address is configured; it never substitutes local encryption or a fabricated proof.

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
Restart the in-memory API after preflight to restore the seeded case for a recorded demo.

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
