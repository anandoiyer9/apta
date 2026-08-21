# Apta Weilliptic deployment readiness — 2026-08-21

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
`POD_76b6a70fd2f342c8bd7f22bba09ac498`. The designated Vistara account signed both
deployments through the official CLI, and the platform inventory now reports both applets
with audit logging enabled:

| Applet name | Contract address | Finalized deployment evidence |
| --- | --- | --- |
| `apta_mortgage_flow_registry_v2` | `aaaaaayd2osz7cpmnjl4ekvai77udimjmgi2z2zojs67vpqj73dezsdrpm` | block `240881`; batch `84cebc2da1ed45871d0874f1784401e559b4193be1677b6dbd7fd4f94f971996` |
| `apta_mortgage_step_agent_v2` | `aaaaaazl7i4l3ps22ijiekduwkkm3ps5xvtnwo4jpscono7a5cxytckywy` | block `241270`; batch `d9ee8e30d5e782f9b15257e3af254ffd5f68386cb97746fa2b1b6baa67525442` |

A live FlowRegistry integration test then persisted, read back, and deleted an opaque
human-authority context. The persist finalized at block `243972`, batch
`365fc625f56de40bfcb6969ceea8e010f728b360cc875db37744e30090449a24`; deletion
finalized at block `243991`, batch
`a53abf7907c0170fc702f01840379ecaab748d14b75a3399ef003c7a5bd88082`.

## Remaining external blockers

1. The designated account export at
   `/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc` loads
   correctly and contains the public organization metadata `vistara / engineering`, but
   the restarted chain reports no organization membership for its public account
   fingerprint `d9290afd2aee`.
2. A live auditor smoke test reached the current `auditor::weil` applet but returned HTTP
   417: `User not part of this organization`. No receipt was accepted or displayed.
3. The current pod inventory contains 24 contracts: the 22 platform contracts plus the
   two Apta applets. It contains no TCrypt applet, and the official documentation publishes
   no TCrypt deployment artifact or provisioning procedure.
4. Direct invocation of the retired TCrypt address from the prior platform generation,
   `aaaaaa4vfhlzns5j45jheptzcedljf7ms77svqt7an3xovbks2rn3b5sii`, returns
   `No ContractMetadata Found`; it cannot be reused.

These are platform identity/service prerequisites, not conditions Apta can safely work
around. Local encryption or locally generated receipt identifiers are prohibited.

## What the Weilliptic team needs to restore

- Enroll the designated public account in the active Vistara organization and subgroup
  with permission to call the auditor and deploy/execute Apta applets.
- Restore TCrypt on the target regular pod, or provide its current public contract address
  and WIDL-compatible `mask(text)` / `unmask(hash, location)` methods.
- Keep Sentinel certified data available for the current target pod; it is working in this
  generation and was used for the finalized deployments above.
- Confirm whether the single-account export can now be selected directly for CLI
  deployment. The runtime already supports that official export format; the CLI release
  tested here expected a multi-account wallet container.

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
  --weilpod POD_76b6a70fd2f342c8bd7f22bba09ac498 \
  --author Apta \
  --organization Vistara \
  --description "Apta mortgage durable human-authority flow registry"

deploy --file-path applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  --widl-file applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --name apta_mortgage_step_agent_v2 \
  --weilpod POD_76b6a70fd2f342c8bd7f22bba09ac498 \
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
export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID=<FRESH_FLOW_REGISTRY_ADDRESS>
export WEILLIPTIC_STEP_AGENT_CONTRACT_ID=<FRESH_STEP_AGENT_ADDRESS>
export WEILLIPTIC_TCRYPT_CONTRACT_ID=<CURRENT_TCRYPT_ADDRESS>
./scripts/demo-weilliptic-live.sh
```

In another terminal, select a conventional workflow that has not already been proven:

```bash
APTA_PROOF_APPLICATION_ID=app_ops_055 node scripts/preflight-weilliptic-live.mjs
```

The preflight must prove all of the following before recording a demo:

- the auditor returns its own receipt ID and storage location;
- every persisted agent handoff completes TCrypt mask/unmask round-trip verification;
- every agent handoff receives a distinct finalized auditor receipt;
- tokenized payloads, field transaction commitments, receipt IDs, and block/batch evidence
  survive a fresh PostgreSQL repository read;
- the mortgage StepAgent pauses at human authority, FlowRegistry persists the context, and
  a human attachment resumes it;
- `GET /api/weilliptic/status` reports receipts, TCrypt, and Cerebrum as live verified.

Any failure leaves the UI in a visible unverified/pending state. It must not be edited out
of the logs or replaced with a screenshot claiming live proof.

## Official references

- [Deploy and use an applet via CLI](https://docs.weilliptic.ai/docs/tutorials/deploy_applets/)
- [StepAgent with human in the loop](https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/)
- [Receipts for custom agent frameworks](https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/)
