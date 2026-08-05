# Apta → Weilliptic deployment record

Status: historical execution record plus current reproduction guide  
Prepared: 2026-08-04  
Audience: Weilliptic engineering, developer relations, platform operations, and Apta maintainers

## Executive summary

Apta was deployed as a Rust WebAssembly applet through the official Weilliptic CLI. The
deployed artifact is a pausable Cerebrum-compatible `StepAgent`, not an LLM prompt bundle.
It implements a deterministic mortgage control state machine and uses FlowRegistry for
durable pause/resume around human underwriting authority.

The current deployment is:

| Item | Current value |
| --- | --- |
| Applet name | `apta_mortgage_step_agent` |
| Contract address | `aaaaaazpuwpposoe3dglhxa7ql4afj2fify6scbbolxvedm3ve2htgnafu` |
| Deployment status | `Finalized` |
| Deployment block | `44548` |
| Transaction index | `0` |
| Deployment batch | `88f6fba5e930f7680b4b7a784a8eaf5a9b373c546c576d90fd3b3db02f6fac7f` |
| Transaction ticket | `aaaaaa3jty32celpd2iqxcfknzxlqkmoidqhh4uznxow3frpu3yq4ozdzq` |
| Deployment time | `2026-08-05T00:54:17Z` |
| WeilPod | `POD_82eb83708a294c569aeb463514ef1e40` |
| Batch author | `p-guw1m-2.us-west1.main.weilliptic.net-8000` |
| Applet owner | `d9290afd2aee7943a1250ff256ad5961968767df8cfbbcfeadc9b4907b17f9020c4c9752` |
| Source commit used for applet | `23c354198ae9558c5fa0bc5b9c6d4f84d09850fd` |
| Previous configuration/documentation commit | `09a10eee3f06440dcdb5818089eea30beb7e9557` |
| August 5 deployment record | Recorded in this checkpoint |
| WADK release | `0.1.4` |
| WADK source pin | `f919974d94ada6f42c30b14f87fb5c3827741afd` |

The live Apta application also depends on Weilliptic platform applets. FlowRegistry was
discovered and verified on the current network; TCrypt is still awaiting restoration:

| Platform capability | Contract address | Published interface used by Apta |
| --- | --- | --- |
| TCrypt | Awaiting restoration after the August 5 restart | `mask(text)` and `unmask(hash, location)` |
| FlowRegistry | `aaaaaa5zf7gnqm3lu5pgvd6q5zlmm5kv6jyg4vvxmuxbpdme4hcayr6dzy` | `get_execution_context`, `persist_execution_context`, and `delete_context` |

The auditor used for receipts is resolved by the WADK wallet client; Apta does not hard-code
an auditor contract address.

## Important distinction: prompts versus deployment commands

There were three different things that could be called a “prompt.” They should not be
conflated.

### 1. Product instructions from the user

The material instructions that drove the Weilliptic implementation were:

- Inspect the working Charaka Weilliptic branch for integration shape, but do not copy it
  blindly and do not bring over the voice-agent layer.
- Use the actual Weilliptic Cerebrum SDK/API and TCrypt documented by Weilliptic; do not
  fabricate local receipts or an encryption substitute.
- Use the supplied `/Users/anandr/Downloads/gaccount0.wc` account export.
- Show conventional agent communications and mutable application logs beside a live
  Weilliptic path with TCrypt-protected handoffs and finalized receipts.
- Do not record or claim success until both paths pass real preflight checks.

### 2. LLM prompts sent to the deployed Apta applet

None were sent. The WIDL includes `PromptPlan` and `Model` because Apta follows the
published StepAgent interface, but Apta initializes:

```rust
PromptPlan {
    prompts: BTreeMap::new(),
}
```

It also sets no model key. The deployed applet performs deterministic control transitions;
it does not call an LLM, MCP tool, or mortgage data source. Mortgage business calculations
and synthetic specialist outputs stay in the Rust application service.

### 3. Weilliptic CLI prompt

The deployment was executed interactively at the `Weilliptic$$$>` CLI prompt. The exact
material commands are recorded below.

## Sources inspected before implementation

### Official Weilliptic material

The following official pages were read and then rechecked on 2026-08-04:

- `https://docs.weilliptic.ai/docs/explainers/receipts/`
- `https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/`
- `https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/`
- `https://docs.weilliptic.ai/docs/tutorials/deploy_applets/`
- `https://github.com/weilliptic-public/wadk/releases/tag/0.1.4`

The material points taken from those sources were:

- Bind audit actions to a wallet and submit them with the Rust wallet client.
- Compile Rust applets to `wasm32-unknown-unknown` and deploy the WASM together with WIDL.
- Connect the CLI to `sentinel.weilliptic.ai`, load/select the signing account, then use
  `deploy`.
- Model human-in-the-loop execution as an explicit `Pending` state backed by durable
  `ExecutionContext`, then attach human context and `resume`.
- Use FlowRegistry for `get`, `persist`, and `delete` of durable execution context.
- Preserve explicit `run`, `resume`, `get_context`, and `attach_context` WIDL signatures.

### Official WADK source inspected

The public WADK was pinned at commit
`f919974d94ada6f42c30b14f87fb5c3827741afd` and inspected at these material paths:

- `vendor/weilliptic-wadk/README.md`
- `vendor/weilliptic-wadk/adk/rust/weil_wallet/src/lib.rs`
- `vendor/weilliptic-wadk/adk/rust/weil_wallet/src/wallet.rs`
- `vendor/weilliptic-wadk/adk/rust/weil_wallet/src/transaction.rs`
- `vendor/weilliptic-wadk/adk/rust/weil_wallet/src/flow_registry.rs`
- `vendor/weilliptic-wadk/adk/rust/weil_rs/src/ai/agents/flow_registry.rs`
- `vendor/weilliptic-wadk/adk/rust/weil_rs/src/ai/agents/base.rs`
- `vendor/weilliptic-wadk/adk/rust/weil_rs/src/ai/agents/models.rs`
- WADK's Rust StepAgent example and its WIDL/build configuration
- CLI `help`, `help deploy`, `help upgrade`, `help wallet`, and wallet subcommand help

### Charaka implementation inspected

The `main` and `WEILLIPTIC` branches of
`anandoiyer9/weilliptic-charaka-rust-voice-agent-constellation-demo` were inspected through
GitHub and local clones. Material files included:

- `README.md`
- `src/main.rs`
- `src/orchestrator.rs`
- `src/state.rs`
- `src/web.rs`
- `src/cli.rs`
- `src/receipts.rs`
- `src/trace.rs`
- `vendor/wadk-adk-rust/weil_wallet/src/lib.rs`
- `vendor/wadk-adk-rust/weil_wallet/src/wallet.rs`
- `vendor/wadk-adk-rust/weil_wallet/src/flow_registry.rs`
- `vendor/wadk-adk-rust/weil_rs/src/ai/agents/flow_registry.rs`

What was reused conceptually: wallet loading, WADK audit submission, FlowRegistry client
shape, centralized trace/receipt boundaries, and deterministic pause/resume. Voice,
telephony, speech, conversational orchestration, and Charaka-specific domain code were not
ported.

### Apta files inspected and implemented

- `applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl`
- `applets/apta_mortgage_step_agent/src/lib.rs`
- `crates/weilliptic/src/lib.rs`
- `vendor/weilliptic-wallet-patched/APTA_PATCHES.md`
- `vendor/weilliptic-wallet-patched/src/lib.rs`
- `vendor/weilliptic-wallet-patched/src/flow_registry.rs`
- `apps/api/src/lib.rs`
- `crates/orchestrator/src/lib.rs`
- `scripts/demo-weilliptic-live.sh`
- `scripts/preflight-weilliptic-live.mjs`
- `docs/weilliptic-live-integration.md`

## What was built before deployment

### WIDL contract

The published interface contains:

```widl
@pausable
interface StepAgent {
    query func run(namespace: string, flow_id: string, execution_context: ExecutionContext)
        -> tuple<RunStatus, ExecutionContext>;
    query func resume(namespace: string, flow_id: string)
        -> tuple<RunStatus, ExecutionContext>;
    query func get_context(namespace: string, flow_id: string) -> ExecutionContext;
    mutate func attach_context(namespace: string, flow_id: string, key: string, value: string)
        -> result<(), string>
}
```

The four mortgage steps are:

1. `ApplicationSnapshot`
2. `SpecialistControlExecution`
3. `HumanUnderwritingAuthority`
4. `DecisionFinalization`

### Deterministic execution behavior

- `ApplicationSnapshot` refuses to proceed unless opaque application, decision, workflow,
  policy, evidence-manifest, and approval-request references are present.
- `SpecialistControlExecution` records completion and returns `Pending` at human authority.
- `HumanUnderwritingAuthority` accepts only `approve`, `return`, or `escalate`, with an
  approval reference, reviewer reference/role, rationale commitment, and decision time.
- `DecisionFinalization` records completion, clears the step, and returns `Done`.
- Raw borrower, property, income, asset, credit, document, and free-form reviewer data is
  intentionally excluded from the StepAgent context.

### Apta runtime integration

The Rust runtime:

- loads the supplied account export with the WADK wallet APIs;
- calls `WeilClient::audit_with_result` for safe, canonical receipt payloads;
- invokes TCrypt `mask` and `unmask` with hidden method arguments;
- commits to the plaintext, method result, and tokenized handoff without returning recovery
  material to the browser;
- starts the StepAgent with a commitment-only `ExecutionContext`;
- persists the `Pending` context through FlowRegistry;
- attaches the human decision commitment, resumes the applet, then deletes completed
  context through FlowRegistry; and
- exposes only returned transaction evidence and safe commitments to the UI.

### Bounded WADK compatibility patch

The repository carries a bounded copy of the WADK 0.1.4 Rust wallet crate. The exact patch
is documented in `vendor/weilliptic-wallet-patched/APTA_PATCHES.md`:

1. use the address minted in the supplied wallet export in transaction headers;
2. retain HTTP error status/body;
3. add `audit_with_result` so the already-returned `TransactionResult` is exposed; and
4. add FlowRegistry `*_with_result` variants for the same reason.

Signing, wallet parsing, WIDL encoding, contract execution, and network transport were not
reimplemented. These patches should be reviewed by Weilliptic and removed when equivalent
behavior is available upstream.

## Original deployment on 2026-07-31 / 2026-08-01

This deployment matters historically, but its addresses are no longer current because the
network was later reprovisioned.

### CLI acquisition

The original CLI was downloaded from the official WADK `0.1.4` release:

```bash
mkdir -p /tmp/apta-weilliptic-cli
gh release download 0.1.4 \
  --repo weilliptic-public/wadk \
  --pattern 'weil-cli-aarch64-darwin-apple.zip' \
  --dir /tmp/apta-weilliptic-cli \
  --clobber

unzip -oq /tmp/apta-weilliptic-cli/weil-cli-aarch64-darwin-apple.zip \
  -d /tmp/apta-weilliptic-cli/nested
unzip -oq /tmp/apta-weilliptic-cli/nested/weil-cli-aarch64-darwin-apple.zip \
  -d /tmp/apta-weilliptic-cli/bin
chmod 700 /tmp/apta-weilliptic-cli/bin/cli
/tmp/apta-weilliptic-cli/bin/cli --help
```

### Build

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
rustup target add wasm32-unknown-unknown
cargo fmt --manifest-path applets/apta_mortgage_step_agent/Cargo.toml
cargo test --manifest-path applets/apta_mortgage_step_agent/Cargo.toml
cargo build --manifest-path applets/apta_mortgage_step_agent/Cargo.toml \
  --target wasm32-unknown-unknown \
  --release
```

### Initial deploy

The CLI was connected, the us-west pod was selected, and the following command was run:

```text
connect --host sentinel.unweil.me
list_weilpods

deploy \
  --file-path /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  --widl-file /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --name apta_mortgage_step_agent \
  --weilpod POD_0f19e3bf40384753b6cfea0982c05f44 \
  --author Weilliptic \
  --organization Weilliptic \
  --description "Apta mortgage human-authority StepAgent"
```

That produced contract
`aaaaaa7ww6b7cwikkb4xvrwc422dqbcnv6ghoox4qg26b7rqec7jztjmoe` at block `954910`.

### WIDL argument-name correction and upgrade

The first runtime call exposed a generated-argument mismatch because the Rust method used
`_namespace` and `_flow_id`, while the published WIDL required `namespace` and `flow_id`.
The Rust method was corrected to use the published names, rebuilt, and upgraded:

```text
connect --host sentinel.unweil.me
help upgrade

upgrade \
  --file-path /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  --widl-file /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --contract_address aaaaaa7ww6b7cwikkb4xvrwc422dqbcnv6ghoox4qg26b7rqec7jztjmoe \
  --organization Weilliptic \
  --description "Apta mortgage human-authority StepAgent"
```

The upgrade finalized at block `956402`. The runtime then passed the full TCrypt,
receipt-chain, FlowRegistry, pause, attach, and resume path.

## Current redeployment on 2026-08-03

### Why a redeploy was required

The older Apta, TCrypt, and FlowRegistry addresses began returning missing-contract errors.
Current contract discovery showed that the Weilliptic network had been reprovisioned. No
application code fallback was used. Instead, the current TCrypt and FlowRegistry contracts
were discovered, their WIDLs were inspected, and Apta was deployed again.

### Step 1: inspect and verify the current CLI release

The release metadata was queried directly:

```bash
curl -fsSL \
  https://api.github.com/repos/weilliptic-public/wadk/releases/tags/0.1.4
```

The current Apple Silicon CLI asset advertised SHA-256:

```text
7b3914da1ce7f7d246311eca5c4c3bd74e4a569d6d2a61579a50a091cd7578df
```

The exact verified download command was:

```bash
tmp_dir=$(mktemp -d /tmp/apta-weil-cli.XXXXXX)
curl -fsSL \
  https://github.com/weilliptic-public/wadk/releases/download/0.1.4/weil-cli-aarch64-darwin-apple.zip \
  -o "$tmp_dir/weil-cli.zip"

actual=$(shasum -a 256 "$tmp_dir/weil-cli.zip" | awk '{print $1}')
test "$actual" = "7b3914da1ce7f7d246311eca5c4c3bd74e4a569d6d2a61579a50a091cd7578df"

unzip -q "$tmp_dir/weil-cli.zip" -d "$tmp_dir"
unzip -q "$tmp_dir/weil-cli-aarch64-darwin-apple.zip" -d "$tmp_dir/bin"
chmod 700 "$tmp_dir/bin/cli"
"$tmp_dir/bin/cli" --help
```

The generated directory in this run was `/tmp/apta-weil-cli.rGu6IA`.

### Step 2: connect and discover current contracts

The CLI was started and connected:

```bash
WC_PATH=/Users/anandr/Downloads /tmp/apta-weil-cli.rGu6IA/bin/cli
```

At the CLI prompt:

```text
connect --host sentinel.weilliptic.ai
help list_smartcontracts
list_weilpods
list_smartcontracts -w POD_fabcfd6bcceb46b983a07c43be343e56 -s 100
get_contract_details --address aaaaaa6l3gfeyp43iqr5yb733v3iwar4pomxpiecpeoafcpkkieuhl75xy
get_contract_details --address aaaaaaycxwcvoulggddmbyhiosqtz2gosagjbqkw6dml73ker7bcanxidm
help deploy
```

The two `get_contract_details` calls verified:

- `aaaaaa6l3...75xy` was named `tcrypt` and published `mask(text)` plus
  `unmask(hash, location)`.
- `aaaaaayc...nxxidm` was named `flow_registry::weil` and published the expected get,
  persist, and delete methods.

### Step 3: rebuild the exact applet

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent
cargo build --release --target wasm32-unknown-unknown
file target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm
```

The build completed successfully. The current reproducible artifact facts are:

| Artifact | Size | SHA-256 |
| --- | ---: | --- |
| `apta_mortgage_step_agent.wasm` | 420,154 bytes | `27d0c2bd6947bbf4b2807547939586ab5bdb27c1088bec69d53f48c383f7defd` |
| `apta_mortgage_step_agent.widl` | — | `c90de43bfdcab8febb9549918d067e493943aed2df0c699b1960bd3df1fb2684` |
| `src/lib.rs` | — | `c398d9f6d00465186a8a5f3b75b4d6434c16606f5cf781b6cfc3d8faa9fb5c77` |

### Step 4: resolve wallet loading

The first deployment attempt used the correct deploy command but returned:

```text
No wallet set up.
```

The supplied `gaccount0.wc` is a single-account export. The CLI expected its own wallet
directory/container. Several non-destructive wallet-load/import/help attempts were made.
The final historical workaround was:

1. Create a temporary CLI wallet directory outside the repository.
2. Generate a CLI wallet container.
3. Add/select the supplied exported account as external account index `0`.
4. Keep every resulting wallet file at mode `0600`.
5. Launch the CLI with that temporary directory as `WC_PATH`.

The conceptual CLI sequence was:

```text
wallet setup --generate_mnemonic
wallet add-account --private_key <REDACTED_FROM_GACCOUNT0_WC> --region us-west1
wallet select-account --external 0
```

The raw private key, generated mnemonic/xprv, and wallet contents are intentionally omitted.
They were never committed or included in receipts/UI output. On 2026-08-04, all remaining
temporary wallet copies, symlinks, and conversion scripts were deleted. The original
`/Users/anandr/Downloads/gaccount0.wc` was not changed.

This workaround should not be treated as a recommended deployment pattern. The Weilliptic
team should provide or confirm the supported direct import path for a `gaccount0.wc`
single-account export. Current documentation says `ACCOUNT_PATH`; the 0.1.4 CLI run used
`WC_PATH`. That discrepancy should also be resolved upstream.

### Step 5: deploy Apta

The final signing CLI was launched with its temporary wallet directory:

```bash
WC_PATH=/tmp/apta-wallet-deploy /tmp/apta-weil-cli.rGu6IA/bin/cli
```

Then:

```text
connect --host sentinel.weilliptic.ai

deploy \
  --file-path /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent/target/wasm32-unknown-unknown/release/apta_mortgage_step_agent.wasm \
  --widl-file /Users/anandr/Documents/GitHub/apta-weilliptic-live/applets/apta_mortgage_step_agent/apta_mortgage_step_agent.widl \
  --name apta_mortgage_step_agent \
  --weilpod POD_fabcfd6bcceb46b983a07c43be343e56 \
  --author "Weilliptic Demo" \
  --organization "Apta Mortgage" \
  --description "Apta mortgage human-underwriting StepAgent"
```

The exact public response was:

```json
{
  "batch_author": "p-guw1m-1.us-west1.main.weilliptic.net-8000",
  "batch_id": "e24de824d9fe16dc232343d7d4ae543b6e0218dcf2dbffce84c31645025062f3",
  "block_height": 581628,
  "contract_address": "aaaaaa4pk6ip5ksrpcefo2ul2kriolx4nlyb4bckbfwful2g6viinlxvua",
  "creation_time": "2026-08-03T19:52:06Z",
  "method_kind": "Mutate",
  "status": "Finalized",
  "tx_idx": 0,
  "txn_result": "{\"Ok\":\"null\"}",
  "txn_ticket": "aaaaaazw47hjsqjbviudbhtwn2wcjrnrhc4uc3ab6peo6ht3ooor5vnjwu"
}
```

### Step 6: inspect the deployed contract

```text
get_contract_details --address aaaaaa4pk6ip5ksrpcefo2ul2kriolx4nlyb4bckbfwful2g6viinlxvua
```

The response verified:

- name `apta_mortgage_step_agent`;
- the expected owner address;
- all four mortgage steps;
- `RunStatus::{Continue, Failed, Pending, Done}`;
- the `ExecutionContext` schema; and
- the complete `@pausable StepAgent` interface with exact published parameter names.

### Step 7: bind the application to current contracts

The first validation run used explicit environment overrides:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live

WEILLIPTIC_STEP_AGENT_CONTRACT_ID=aaaaaa4pk6ip5ksrpcefo2ul2kriolx4nlyb4bckbfwful2g6viinlxvua \
WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID=aaaaaaycxwcvoulggddmbyhiosqtz2gosagjbqkw6dml73ker7bcanxidm \
WEILLIPTIC_TCRYPT_CONTRACT_ID=aaaaaa6l3gfeyp43iqr5yb733v3iwar4pomxpiecpeoafcpkkieuhl75xy \
APP_BIND=127.0.0.1:8331 \
APP_CORS_ORIGINS=http://localhost:4331 \
./scripts/demo-weilliptic-live.sh
```

After validation, those three current public IDs became the defaults in
`scripts/demo-weilliptic-live.sh` and were documented in
`docs/weilliptic-live-integration.md`.

## End-to-end live preflight

With the API running, the material command was:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
APTA_WEILLIPTIC_API_BASE=http://127.0.0.1:8331 \
  node scripts/preflight-weilliptic-live.mjs
```

The preflight did not merely check configuration. It performed real external operations:

1. `GET /api/weilliptic/status` and require receipts, Cerebrum, and TCrypt configured with
   `sandbox_fallback=false`.
2. `POST /api/applications/app_demo_001/weilliptic/run`.
3. Execute four real TCrypt-protected handoffs covering ten selected fields.
4. Require all ten `mask`/recipient-`unmask` round trips to match source commitments.
5. Require at least nine receipts, every one finalized and predecessor-linked.
6. Require StepAgent `run` to return `Pending` at human underwriting authority.
7. Require finalized FlowRegistry evidence for the pending context.
8. Submit a real Apta human-approval command for reviewer `reviewer_robert_ellis`.
9. Invoke StepAgent `attach_context` and `resume`.
10. Require `Done`, finalized human-context evidence, finalized FlowRegistry completion,
    and a finalized human-decision receipt linked to its predecessor.

The final verified run produced:

- 4 protected handoffs;
- 10 protected fields;
- 10/10 verified TCrypt round trips;
- 10 finalized receipts after the human decision;
- Cerebrum `Pending → Done`;
- no proof failures; and
- latest recorded final receipt block `582998` during the video preflight cycle.

The API was restarted after preflight so the synthetic application returned to its initial
pending state before recording.

## Source and UI verification

After the network ID update, the exact repository state was checked with:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
git diff --check
cargo test --workspace

cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/web
npm test
npm run build
```

Results:

- Rust: all non-live unit/integration tests passed; two external live tests remain ignored
  unless `WEILLIPTIC_LIVE_TEST=1` is deliberately set.
- UI: both rendered-HTML tests passed.
- Production web build passed.
- The live HTTP preflight passed separately, so ignored unit-test status was not used as a
  substitute for platform verification.

## Git preservation

The finished current state was committed and pushed:

```text
branch: weilliptic-live
commit: 09a10eee3f06440dcdb5818089eea30beb7e9557
message: fix: refresh live Weilliptic network references
tag: v0.7.1-weilliptic-live-demo
```

The earlier complete live-integration implementation is:

```text
commit: 23c354198ae9558c5fa0bc5b9c6d4f84d09850fd
tag: v0.7.0-weilliptic-live-evidence
message: feat: complete live Weilliptic mortgage evidence flow
```

## Reproduction commands for the current branch

These commands use the already-deployed applet. They do not redeploy or expose wallet
secrets.

Terminal 1 — API:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
./scripts/demo-weilliptic-live.sh
```

Terminal 2 — UI:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

Terminal 3 — destructive-to-demo-state but safe synthetic preflight:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
./scripts/preflight-weilliptic-live.mjs
```

Restart the API after preflight before demonstrating the pending human gate again.

## Redeployment after the 2026-08-05 network restart

The restarted public network exposed a new us-west WeilPod and invalidated the August 3
contract addresses. The official 0.1.4 CLI was re-downloaded, its published SHA-256 was
verified, and the unchanged applet artifact was rebuilt and tested before deployment.

| Item | Redeployed value |
| --- | --- |
| WeilPod | `POD_82eb83708a294c569aeb463514ef1e40` |
| Apta StepAgent | `aaaaaazpuwpposoe3dglhxa7ql4afj2fify6scbbolxvedm3ve2htgnafu` |
| FlowRegistry | `aaaaaa5zf7gnqm3lu5pgvd6q5zlmm5kv6jyg4vvxmuxbpdme4hcayr6dzy` |
| Deployment status | `Finalized` |
| Deployment block | `44548` |
| Deployment batch | `88f6fba5e930f7680b4b7a784a8eaf5a9b373c546c576d90fd3b3db02f6fac7f` |
| Deployment ticket | `aaaaaa3jty32celpd2iqxcfknzxlqkmoidqhh4uznxow3frpu3yq4ozdzq` |

Post-deployment validation used real network calls:

- `get_contract_details` returned the expected Apta WIDL and supplied-wallet owner;
- StepAgent `run` returned `Pending` at `HumanUnderwritingAuthority`;
- FlowRegistry persistence finalized at block `49085` and cleanup finalized at block `49236`;
- `weil_wallet::WeilClient::audit_with_result` finalized a smoke receipt at block `48799`.

TCrypt was not present in the smart-contract inventory on either current public WeilPod,
and the former address returned `No Contract Metadata found`. No TCrypt replacement was
fabricated or deployed from unofficial source. The demo launcher therefore requires the
current platform TCrypt ID explicitly once Weilliptic restores that service.

## Security and operational notes for Weilliptic

1. **Wallet import:** direct, documented import of a single-account `.wc` export would have
   avoided the temporary CLI wallet bridge. Please confirm the intended 0.1.4 command.
2. **Environment variable:** current docs say `ACCOUNT_PATH`; the historical 0.1.4 CLI was
   operated with `WC_PATH`. Please clarify the supported variable and compatibility aliases.
3. **SDK evidence return:** upstream Rust `audit()` did not expose the final
   `TransactionResult` needed by the UI. Apta added `audit_with_result` without changing
   signing or transport. Returning transaction evidence upstream would remove this patch.
4. **Wallet address:** upstream transaction-header derivation differed from the address
   minted in the supplied export. Apta used the exported wallet address. This should be
   validated and fixed upstream.
5. **FlowRegistry evidence:** the same issue applied to persist/delete helpers; Apta exposed
   already-returned results through additive methods.
6. **Network reprovisioning:** the reset invalidated prior public contract IDs. Stable
   service discovery, network identity/version reporting, or explicit migration notice
   would prevent stale integrations from silently pointing to absent contracts.
7. **Query evidence:** TCrypt and StepAgent query calls can report `Finalized` with block
   height `0`; Apta treats their returned results as commitment-verified query evidence and
   uses mutating FlowRegistry/audit operations for non-zero durable block evidence.
8. **Receipt claim boundary:** Apta says a receipt proves what was committed and submitted;
   it does not claim that a mortgage fact, policy retrieval, model interpretation, or
   lending conclusion was correct.
9. **PII boundary:** raw PII is absent from receipt payloads and StepAgent context. TCrypt
   plaintext and recovery material are not returned to the browser.

## Temporary-artifact cleanup performed on 2026-08-04

During preparation of this record, old temporary deployment artifacts were found. The
following were explicitly removed:

- temporary CLI wallet copies;
- an account-file symlink;
- a generated wallet/xprv container;
- the historical Expect deployment script; and
- the wallet-conversion helper.

These deletions are not recoverable from `/tmp`. The source wallet at
`/Users/anandr/Downloads/gaccount0.wc`, the deployed applet, source repository, and public
deployment evidence were not removed or modified.

## Truthfulness statement

- The Apta WASM deployment and its returned block/batch/ticket are real platform results.
- TCrypt, receipt, StepAgent, and FlowRegistry acceptance gates used real platform calls.
- The mortgage applications and people are synthetic.
- The mortgage specialist behavior in this version is deterministic Rust demo behavior,
  not a production bank underwriting system and not a live LLM/RAG deployment.
- No private wallet key, mnemonic, xprv, Deepgram key, applicant PII, or recovered TCrypt
  plaintext is included in this record.
