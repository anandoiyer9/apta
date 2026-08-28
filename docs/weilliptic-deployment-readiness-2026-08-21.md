# Apta Weilliptic deployment readiness — updated 2026-08-27

This is the current, secret-free deployment handoff for the Apta mortgage application.
It supersedes retired contract addresses in historical demo notes. Never copy the wallet
into this repository, print its contents, or paste private key material into a command.

## Artifacts ready to deploy

| Applet | Marauder-facing interface | WASM SHA-256 |
| --- | --- | --- |
| Apta mortgage FlowRegistry | `AptaMortgageFlowRegistry` | `330ef738e387ebcc393fa4f453043ce52727db4021dd13edcd21b8b7d10b3262` |
| Apta mortgage StepAgent | `AptaMortgageStepAgent` | `ae1970431c7e1b6e5e785ffbb7d6c5b9356327e668a1bfda87faf9b461f4480d` |

Both applets compile for `wasm32-unknown-unknown` and both WIDL files pass the current
official WIDL checker. Their names intentionally contain `apta_mortgage`; Apta is the
mortgage product, not Anvia.

The StepAgent artifact above resolves its durable context dependency by the deployed
name `apta_mortgage_flow_registry_v2`. This prevents a stale generic service name from
breaking the human-authority resume path after deployment.

The runtime uses the official public WADK pinned at
`d9783cc53fe41ecfd1685bb9dadd7f15684a5e94`. The small compatibility surface in
`vendor/weilliptic-wallet-patched` is documented in its `APTA_PATCHES.md` and retains the
official signing, WIDL, organization, address, and transport semantics.

## Live deployment completed on the current generation

The current us-west regular pod is
`POD_99d6f40fa51d4ff69796388bc0f5ed2e`. The designated Vistara account signed both
deployments through the official CLI:

| Applet name | Contract address | Finalized deployment evidence |
| --- | --- | --- |
| `apta_mortgage_flow_registry_v2` | `aaaaaa7mlyzggthb3qcbqpwf34b6idzsi75stiezfkq26nsyqtvpbpj3ui` | block `3320253`; batch `aa9ca3610b8006afc486f7afcc781680a5a689df92af3baa4d4e63a9d97603b9` |
| `apta_mortgage_step_agent_v2` | `aaaaaa2d2dmrhohkngsi7fxwecbpiwmdflfants552ltuvuytnd3y7xaou` | block `3320634`; batch `f71999e711e8014157b01ab186b899ffeab3d6dcb60c63bdc1d25184a04bae6b` |

A live FlowRegistry integration test then persisted, read back, and deleted an opaque
human-authority context. The persist finalized at block `3321018`, batch
`ddc247245557eeab10f1fbb58d4ca81a893c227c21fad936ca9d754eae03d49f`; deletion
finalized at block `3321037`, batch
`49409866063721833698a1e5dc2e5470b03000afc265aecaef75c4805d27e6f5`.

The complete Apta API path then ran the StepAgent, paused at
`HumanUnderwritingAuthority`, persisted and reloaded the PII-free execution context, and
resumed only after a human decision attachment. The pause persisted at block `3321340`,
the human attachment at block `3321354`, and finalization at block `3321374`.

## Current external limitation and implemented alternative

The user completed Vistara enrollment for the designated account. A subsequent live Auditor
smoke test passed and returned a platform receipt ID at storage location `131073`; the real
receipt path is no longer blocked.

TCrypt does not resolve through Sentinel as `tcrypt`, `tcrypt::weil`, or
   `TCrypt::weil`, and the official documentation publishes no TCrypt deployment artifact
   or provisioning procedure. The CLI smart-contract listing endpoint also times out in
   this generation, so the deployment handoff does not infer an address from inventory.
Direct invocation of the retired TCrypt address from the prior platform generation,
   `aaaaaa4vfhlzns5j45jheptzcedljf7ms77svqt7an3xovbks2rn3b5sii`, returns
   `No ContractMetadata Found`; it cannot be reused.

Apta does not fabricate TCrypt or receipt identifiers. The implemented alternative is an
explicitly labeled bank-controlled AES-256-GCM envelope with HKDF-SHA256 field keys, fresh
nonces, route/purpose AAD, and recipient-boundary verification. Every ciphertext commitment
is then bound into a real Weilliptic Auditor receipt. The key file remains outside the
repository and must be mode `0600`.

The full preflight passed against `app_ops_056`: 19 fields across six handoffs were encrypted
and recipient-verified; six real Auditor receipts survived a PostgreSQL reload; and the
Cerebrum human gate completed at blocks `3343842`, `3343856`, and `3343874`. The Auditor
response returned storage location `131073` and intentionally absent chain-position fields;
Apta records those fields as absent rather than substituting zeroes in the proof contract.

## What the Weilliptic team needs to restore

- Enroll the designated public account in the active Vistara organization and subgroup
  with permission to call the auditor and deploy/execute Apta applets.
- Restore TCrypt on the target regular pod, or provide its current public contract address
  and WIDL-compatible `mask(text)` / `unmask(hash, location)` methods.
- Keep Sentinel certified data available for the current target pod; it is working in this
  generation and was used for the finalized deployments above.
- Fix the official `0.1.4` CLI account importer: it documents browser/account export
  support but rejects the designated export with `missing field xprv`. Apta used a private,
  ephemeral compatibility container solely to select that same account as the external
  signer; the runtime already supports the official single-account export directly.

## Build and validate after the platform fix

From the repository root:

```bash
git submodule update --init --recursive
cargo build --manifest-path applets/apta_flow_registry/Cargo.toml --target wasm32-unknown-unknown --release
cargo build --manifest-path applets/apta_mortgage_step_agent/Cargo.toml --target wasm32-unknown-unknown --release
widl check applets/apta_flow_registry/apta_flow_registry.widl
widl check applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl
shasum -a 256 \
  applets/apta_flow_registry/target/wasm32-unknown-unknown/release/apta_flow_registry.wasm \
  applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm
```

Use the WIDL binary from the current official Weilliptic CLI release. The expected hashes
are in the artifact table above; rebuild and checkpoint any intentional change before
deployment.

## Official CLI sequence used for this deployment

The current CLI release required a temporary private multi-account wallet container to
select the designated single-account export as its external signer. No private material
was printed or placed in this repository. The following public deployment sequence was
issued at the `Weilliptic$$$>` prompt. Re-run `list_weilpods` before a future deployment;
pod IDs are generation-specific.

```text
connect --host sentinel.weilliptic.ai
wallet load
wallet select-account --external 0
wallet link-org
list_weilpods

deploy --file-path applets/apta_flow_registry/target/wasm32-unknown-unknown/release/apta_flow_registry.wasm \
  --widl-file applets/apta_flow_registry/apta_flow_registry.widl \
  --name apta_mortgage_flow_registry_v2 \
  --weilpod POD_99d6f40fa51d4ff69796388bc0f5ed2e \
  --author Apta \
  --organization Vistara \
  --description "Apta mortgage durable human-authority flow registry"

deploy --file-path applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  --widl-file applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --name apta_mortgage_step_agent_v2 \
  --weilpod POD_99d6f40fa51d4ff69796388bc0f5ed2e \
  --author Apta \
  --organization Vistara \
  --description "Apta mortgage Cerebrum StepAgent with human underwriting authority"
```

`wallet link-org` returned no membership, so the receipt gate remains closed even though
the platform accepted both deployment transactions. For future receipt execution, select
the exact Vistara membership returned after an administrator re-enrolls the wallet. Never
hand-convert or copy the key into a repository file.

Record each finalized response's full contract address, block height, batch ID, and
transaction status. Marauder should display `AptaMortgageFlowRegistry` and
`AptaMortgageStepAgent` from the WIDL interfaces.

## Runtime verification

Set only the freshly returned public identifiers:

```bash
export WEILLIPTIC_ACCOUNT_FILE=/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc
export WEILLIPTIC_WALLET_FORMAT=account_export
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID=aaaaaa7mlyzggthb3qcbqpwf34b6idzsi75stiezfkq26nsyqtvpbpj3ui
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID=aaaaaa2d2dmrhohkngsi7fxwecbpiwmdflfants552ltuvuytnd3y7xaou
export APTA_HANDOFF_PROTECTION_MODE=secure_envelope
export APTA_ENVELOPE_MASTER_KEY_FILE=/Users/anandr/Downloads/apta-secure-envelope.key
./scripts/demo-weilliptic-live.sh
```

In another terminal, select a conventional workflow that has not already been proven:

```bash
APTA_PROOF_APPLICATION_ID=app_ops_055 node scripts/preflight-weilliptic-live.mjs
```

The preflight must prove all of the following before recording a demo:

- the auditor returns its own receipt ID and storage location;
- every persisted agent handoff completes secure-envelope recipient-boundary verification;
- every agent handoff receives a distinct finalized auditor receipt;
- encrypted payloads, field cryptographic commitments, receipt IDs, and block/batch evidence
  survive a fresh PostgreSQL repository read;
- the mortgage StepAgent pauses at human authority, FlowRegistry persists the context, and
  a human attachment resumes it;
- `GET /api/weilliptic/status` reports receipts, handoff protection, and Cerebrum as live verified while TCrypt remains separately labeled unavailable.

Any failure leaves the UI in a visible unverified/pending state. It must not be edited out
of the logs or replaced with a screenshot claiming live proof.

## Official references

- [Deploy and use an applet via CLI](https://docs.weilliptic.ai/docs/tutorials/deploy_applets/)
- [StepAgent with human in the loop](https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/)
- [Receipts for custom agent frameworks](https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/)
