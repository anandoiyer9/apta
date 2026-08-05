# Live Weilliptic integration

This branch implements three genuine Weilliptic paths and has no local receipt, encryption,
or chain fallback. After the August 5 network restart, receipts and Cerebrum are live again;
TCrypt remains intentionally unconfigured until the platform applet is restored.

| Capability | Live implementation | Deployed reference |
| --- | --- | --- |
| Agent receipts | `weil_wallet::WeilClient::audit_with_result` | Weilliptic auditor resolved by WADK |
| TCrypt payload protection | Published `mask` and `unmask` WIDL methods | Awaiting platform restoration after the August 5 restart; set `WEILLIPTIC_TCRYPT_CONTRACT_ID` explicitly when available |
| Cerebrum authority flow | Apta StepAgent `run`, `attach_context`, and `resume` | `aaaaaazpuwpposoe3dglhxa7ql4afj2fify6scbbolxvedm3ve2htgnafu` |
| Durable execution context | Cerebrum FlowRegistry persist/delete | `aaaaaa5zf7gnqm3lu5pgvd6q5zlmm5kv6jyg4vvxmuxbpdme4hcayr6dzy` |

`GET /api/weilliptic/status` reports `live_verified: true` only after that capability completes a real call in the current API process. `sandbox_fallback` is always false.

## Pinned SDK and compatibility boundary

The official public WADK is pinned at commit `f919974d94ada6f42c30b14f87fb5c3827741afd` (tag `0.1.4`) in `vendor/weilliptic-wadk`.

WADK 0.1.4 does not expose all transaction evidence needed by this demo for the supplied single-account export. `vendor/weilliptic-wallet-patched` is a bounded copy of that exact pin. `APTA_PATCHES.md` records its four changes:

1. use the wallet's minted 36-byte address in transaction headers;
2. retain HTTP error status and body;
3. add blocking `audit_with_result` while leaving upstream `audit` unchanged; and
4. add FlowRegistry `*_with_result` variants that return the already-received `TransactionResult`.

The patch does not replace signing, wallet parsing, WIDL encoding, contract execution, or WeilChain transport.

## Receipt contents

Each audit submission excludes applicant names, SSNs, income, credit values, document bodies, and reviewer rationale. Its safe payload contains:

- opaque application reference and event sequence/type;
- committed actor and title;
- workflow and policy versions;
- evidence-manifest commitment and safe evidence IDs;
- predecessor receipt SHA-256; and
- safe control status.

The API returns the complete safe payload plus receipt SHA-256, wallet address, finalized block height, batch ID, transaction index, and Marauder link. A receipt establishes what was committed and submitted; it does not assert that a document extraction, retrieved rule, or lending conclusion was correct.

## TCrypt handoffs

The live workflow invokes the deployed TCrypt applet before four representative agent/tool boundaries:

1. application intake → document agent;
2. document agent → income agent;
3. income agent → agency AUS; and
4. agency AUS → approval service.

Ten selected fields are passed through `mask`; the intended recipient is immediately verified with `unmask`. Contract arguments are submitted with WADK's hidden-argument option. The browser receives tokenized JSON, SHA-256 commitments, method/result commitments, and round-trip status—never the TCrypt cipher key, persistence ID, path, or recovered plaintext.

## Cerebrum human authority

`applets/apta_mortgage_step_agent` is the deployed mortgage StepAgent. It receives only opaque references and commitments, then advances through:

1. `ApplicationSnapshot`;
2. `SpecialistControlExecution`;
3. `HumanUnderwritingAuthority` (`Pending`); and
4. `DecisionFinalization` (`Done`) after a human decision is attached.

FlowRegistry persistence/deletion returns finalized transaction evidence. The StepAgent query result itself is commitment-checked; its durable context transaction supplies the non-zero block evidence.

After the August 5, 2026 network restart, the Apta applet was redeployed and finalized at block `44548` with its published argument names revalidated. A live `run` returned `Pending` at `HumanUnderwritingAuthority`; FlowRegistry persistence and cleanup finalized at blocks `49085` and `49236`. Its owner is the wallet selected from `gaccount0.wc`.

## Run the right-hand instance

Terminal 3:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
./scripts/demo-weilliptic-live.sh
```

The script defaults to API port `8311`, UI origin `4311`, the supplied wallet path, and the current Apta and FlowRegistry contract IDs. Until Weilliptic restores TCrypt on the restarted network, supply its current public ID through `WEILLIPTIC_TCRYPT_CONTRACT_ID`; the API reports TCrypt as unconfigured rather than accepting the dead pre-restart address.

Terminal 4:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

## Preflight before recording

With the right-hand API running, execute:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
./scripts/preflight-weilliptic-live.mjs
```

Preflight performs real external calls. It fails unless all TCrypt round trips, receipt links/finalizations, the Cerebrum pause, human context attachment, resume, and FlowRegistry finalization pass. Restart the API after preflight so the synthetic application returns to its initial pending state for recording.

## Live HTTP surface

| Method | Endpoint | Purpose |
| --- | --- | --- |
| `GET` | `/api/weilliptic/status` | SDK pin, public contract IDs, wallet address, and live verification state |
| `POST` | `/api/applications/{id}/weilliptic/run` | Run Apta, protect handoffs, submit receipts, and start the durable human gate |
| `POST` | `/api/applications/{id}/weilliptic/approvals` | Attach the human decision, resume Cerebrum, and submit the linked decision receipt |
| `GET` | `/api/applications/{id}/weilliptic/proof` | Return proof collected in the current API process |

The proof cache is process-local for this demo. A bank deployment would persist submission records transactionally and reconcile them against auditor and chain history.

## Official references

- Receipts: `https://docs.weilliptic.ai/docs/explainers/receipts/`
- Agent-framework receipts: `https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/`
- StepAgent human-in-the-loop: `https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/`
- Deploy applets: `https://docs.weilliptic.ai/docs/tutorials/deploy_applets/`

The complete historical command record, current deployment evidence, wallet-workaround
notes, source hashes, and reproduction checklist are in
[`apta-weilliptic-deployment-runbook.md`](apta-weilliptic-deployment-runbook.md).
