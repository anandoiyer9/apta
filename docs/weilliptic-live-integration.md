# Live Weilliptic integration

This branch contains a real Weilliptic integration boundary. It does not contain a local
receipt signer, a local encryption substitute, or a sandbox fallback.

## Capability truth table

| Capability | Implementation | Current requirement |
| --- | --- | --- |
| Agent audit submissions | Official `weil_wallet::WeilClient::audit` | A readable Weilliptic wallet export |
| Cerebrum durable control | StepAgent `run`, `get_context`, `attach_context`, and `resume`, plus FlowRegistry persistence | Deployed Apta StepAgent and FlowRegistry contract IDs |
| TCrypt | Not implemented or simulated | Authoritative TCrypt SDK or WIDL and deployment details from Weilliptic |

The API exposes this exact state at `GET /api/weilliptic/status`. A capability is never
called live merely because the UI is on the `weilliptic-live` branch.

## Pinned SDK

The official public WADK is a Git submodule at `vendor/weilliptic-wadk`, pinned to commit
`f919974d94ada6f42c30b14f87fb5c3827741afd` from
`https://github.com/weilliptic-public/wadk`.

Initialize it after cloning or creating a worktree:

```bash
git submodule update --init --recursive
```

The API never places applicant names, SSNs, income, credit, property facts, document
content, or reviewer rationale in the auditor payload. It submits opaque application
references, versions, event type and sequence, SHA-256 commitments, and safe control
status. Actor and title values are themselves committed rather than copied to the chain.

`WeilClient::audit` returns `Ok(())` after a successful non-blocking submission. The
current Rust API does not return a transaction identifier, so Apta correctly displays
“SDK acknowledged” plus the wallet and payload commitment—not a fabricated receipt ID.

### Observed live compatibility result

On 2026-07-31, the official WADK `0.1.4` loader successfully opened `gaccount0.wc` and
derived its selected wallet address. A commitment-only audit smoke transaction then
reached Sentinel but was rejected with HTTP 417:

```text
Invalid Account Address Length, expected 36 bytes
```

The pinned Rust WADK transaction builder currently derives `from_addr` internally as a
32-byte SHA-256 value (64 hex characters); that code does not use the account address
stored in the wallet. Apta does not guess a 36-byte address conversion or fork the signing
format. The runtime therefore reports the wallet as configured but `live_verified: false`
until Weilliptic supplies a Sentinel-compatible Rust SDK/address rule. No audit receipt was
created by the rejected smoke attempt.

The ignored smoke test is retained for a controlled retest:

```bash
WEILLIPTIC_ACCOUNT_FILE=/Users/anandr/Downloads/gaccount0.wc \
WEILLIPTIC_WALLET_FORMAT=auto \
WEILLIPTIC_LIVE_TEST=1 \
cargo test -p rina-weilliptic tests::live_audit_smoke -- --ignored --exact
```

## Wallet

The selected runtime wallet is:

```text
/Users/anandr/Downloads/gaccount0.wc
```

Only the path is configured. The wallet is never copied into the repository, printed,
served to the browser, or committed. `*.wc` and `*.xprv` are ignored. The loader tries the
official account-export format and then the official multi-account wallet format when
`WEILLIPTIC_WALLET_FORMAT=auto`.

If macOS denies the process access to Downloads, grant the terminal running Apta access
to that folder or move the wallet to an approved secret location outside the repository
and update `WEILLIPTIC_ACCOUNT_FILE`. Do not loosen the wallet's file permissions merely
for the demo.

## Cerebrum applet

`applets/apta_mortgage_step_agent` is a deployable WADK applet with the official
pausable StepAgent interface. Its states are:

1. `ApplicationSnapshot`
2. `SpecialistControlExecution`
3. `HumanUnderwritingAuthority` — returns `Pending`
4. `DecisionFinalization` — reached only after `attach_context` and `resume`

The applet receives commitment-only context. Apta's Rust service remains the authoritative
loan data, deterministic-control, and lending-authority plane.

Validate it locally:

```bash
cargo check --manifest-path applets/apta_mortgage_step_agent/Cargo.toml
```

With the official Weilliptic deployment CLI and Rust WebAssembly target installed, build
and deploy using the WADK pattern:

```bash
rustup target add wasm32-unknown-unknown
cargo build --manifest-path applets/apta_mortgage_step_agent/Cargo.toml \
  --target wasm32-unknown-unknown --release

deploy -e \
  --widl-file applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --file-path applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  -i '{}'
```

Record the deployed applet ID and the Cerebrum FlowRegistry ID as environment variables.
The deployment CLI is not bundled with this repository.

## Run the right-hand instance

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
git submodule update --init --recursive

export WEILLIPTIC_ACCOUNT_FILE=/Users/anandr/Downloads/gaccount0.wc
export WEILLIPTIC_WALLET_FORMAT=auto
export WEILLIPTIC_CEREBRUM_NAMESPACE=apta-mortgage

# Add these only after the contracts have real deployed identifiers:
# export WEILLIPTIC_STEP_AGENT_CONTRACT_ID='<deployed-apta-step-agent-id>'
# export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID='<deployed-flow-registry-id>'

APP_BIND=127.0.0.1:8311 \
APP_CORS_ORIGINS=http://localhost:4311 \
cargo run -p rina-api
```

The wallet, bind address, and CORS values can also be started with
`./scripts/demo-weilliptic-live.sh`; export the two contract IDs first.

In another terminal:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

## Live HTTP surface

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `GET` | `/api/weilliptic/status` | SDK pin, wallet address, capability and startup state |
| `POST` | `/api/applications/{id}/weilliptic/run` | Run Apta, submit audit events, start the Cerebrum flow |
| `POST` | `/api/applications/{id}/weilliptic/approvals` | Apply human authority, attach decision commitment, resume, audit |
| `GET` | `/api/applications/{id}/weilliptic/proof` | Return live proof collected in the current API process |

The proof cache is intentionally process-local for the demo. A bank deployment would
persist submission records transactionally and reconcile them against auditor and chain
history.

## TCrypt blocker

Neither the public WADK pin nor the public documentation inspected for this branch
contains an authoritative TCrypt WIDL/client contract that can be called safely. The
existing Charaka example also uses local AES-GCM rather than a verified TCrypt client.
Apta therefore leaves the agent wire readable and marks TCrypt `blocked` until Weilliptic
provides the exact package or WIDL, contract/service ID, key lifecycle, envelope schema,
and encrypt/decrypt semantics. This is deliberate fail-closed behavior.

## Official references

- Agent Framework receipts: `https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/`
- StepAgent human-in-the-loop: `https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/`
- Client SDK and WIDL: `https://docs.weilliptic.ai/docs/explainers/client-sdk/`
