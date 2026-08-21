# Apta Weilliptic deployment readiness — 2026-08-21

This is the current, secret-free deployment handoff for the Apta mortgage application.
It supersedes retired contract addresses in historical demo notes. Never copy the wallet
into this repository, print its contents, or paste private key material into a command.

## Artifacts ready to deploy

| Applet | Marauder-facing interface | WASM SHA-256 |
| --- | --- | --- |
| Apta mortgage FlowRegistry | `AptaMortgageFlowRegistry` | `330ef738e387ebcc393fa4f453043ce52727db4021dd13edcd21b8b7d10b3262` |
| Apta mortgage StepAgent | `AptaMortgageStepAgent` | `24c42994e843c4493484dc274fd2edc87fb6bc1d203d2a598c9b8a8d59c01466` |

Both applets compile for `wasm32-unknown-unknown` and both WIDL files pass the current
official WIDL checker. Their names intentionally contain `apta_mortgage`; Apta is the
mortgage product, not Anvia.

The runtime uses the official public WADK pinned at
`d9783cc53fe41ecfd1685bb9dadd7f15684a5e94`. The small compatibility surface in
`vendor/weilliptic-wallet-patched` is documented in its `APTA_PATCHES.md` and retains the
official signing, WIDL, organization, address, and transport semantics.

## Current external blockers

1. The designated account export at
   `/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc` loads
   correctly and identifies Vistara locally, but the restarted network reports no
   organization membership for its public account fingerprint `d9290afd2aee`.
2. A live auditor smoke test reached the current auditor but returned HTTP 417:
   `User not part of this organization`. No receipt was accepted or displayed.
3. The us-west pod observed through Sentinel is
   `POD_6319ebed61784e72a03e7db6ec9e6ffc`. Its smart-contract inventory contains the
   auditor and platform FlowRegistry but no TCrypt applet; WNS lookup for `tcrypt` also
   fails.
4. Official CLI deployment attempts, including an explicit `--organization Vistara`,
   failed before transaction submission with `Failed to retrieve the WeilPod Certified
   data`. No Apta applet was deployed in this platform generation.

These are platform identity/service prerequisites, not conditions Apta can safely work
around. Local encryption or locally generated receipt identifiers are prohibited.

## What the Weilliptic team needs to restore

- Enroll the designated public account in the active Vistara organization and subgroup
  with permission to call the auditor and deploy/execute Apta applets.
- Restore TCrypt on the target regular pod, or provide its current public contract address
  and WIDL-compatible `mask(text)` / `unmask(hash, location)` methods.
- Confirm that Sentinel returns certified data for the target pod to the current official
  CLI.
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

## Official CLI sequence after enrollment is confirmed

Start the CLI with a private `ACCOUNT_PATH`, then issue the following at the
`Weilliptic$$$>` prompt. Re-run `list_weilpods`; do not assume the snapshot pod ID remains
current.

```text
connect --host sentinel.weilliptic.ai
wallet import --file /Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc
wallet select-account --external <DESIGNATED_VISTARA_ACCOUNT_INDEX>
wallet link-org
wallet select-org --org Vistara --subgroup <CURRENT_VISTARA_SUBGROUP>
list_weilpods

deploy --file-path applets/apta_flow_registry/target/wasm32-unknown-unknown/release/apta_flow_registry.wasm \
  --widl-file applets/apta_flow_registry/apta_flow_registry.widl \
  --name apta_mortgage_flow_registry_v2 \
  --weilpod <CURRENT_REGULAR_POD_ID> \
  --author Apta \
  --organization Vistara \
  --description "Apta mortgage durable human-authority flow registry"

deploy --file-path applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  --widl-file applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --name apta_mortgage_step_agent_v2 \
  --weilpod <CURRENT_REGULAR_POD_ID> \
  --author Apta \
  --organization Vistara \
  --description "Apta mortgage Cerebrum StepAgent with human underwriting authority"
```

Use this import sequence only after the Weilliptic team confirms that the installed CLI
accepts the designated single-account export directly. The release tested on 2026-08-21
did not; do not hand-convert or copy the key into a repository file. Use `help wallet
select-org` if the syntax changes, and select the exact Vistara membership returned by
`wallet link-org`. Do not deploy until the CLI shows the designated account and active
Vistara membership without revealing key material.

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
