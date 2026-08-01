# Apta dual-instance video demo

This is the repeatable side-by-side presentation for the conventional `main` deployment and the genuine integration boundary on `weilliptic-live`. Both sides use the same Apta mortgage workflow, synthetic applicant, deterministic controls, and human authority gate. The right side displays only WADK and Cerebrum results actually returned by the API.

## Screen arrangement

- Left browser: **Current architecture** — `http://localhost:4310`
- Right browser: **Weilliptic live integration** — `http://localhost:4311`
- Keep both browsers at the same dimensions and 80–90% zoom.
- Start both on `APT-10428`, Meera Shah, in **Loan workspace**.

The data is intentionally synthetic but operationally realistic. Do not introduce the contrast as a claim that banks have no security. The comparison starts from TLS, IAM, KMS, RBAC, DLP, service identities, and centralized logging on both sides.

## One-time worktrees

From the repository parent directory:

```bash
git -C rina-nirnaya fetch origin
git -C rina-nirnaya worktree add ../apta-main origin/main
git -C rina-nirnaya worktree add ../apta-weilliptic-live origin/weilliptic-live
git -C ../apta-weilliptic-live submodule update --init --recursive
```

Refresh the detached demo worktrees before filming by removing and recreating them, or by checking out the tagged revisions documented in the release notes. Do not switch a branch underneath a running process.

## Start the left deployment

Terminal 1:

```bash
cd /Users/anandr/Documents/GitHub/apta-main
APP_BIND=127.0.0.1:8310 APP_CORS_ORIGINS=http://localhost:4310 cargo run -p rina-api
```

Terminal 2:

```bash
cd /Users/anandr/Documents/GitHub/apta-main/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8310 npm run dev -- --port 4310
```

## Start the right deployment

Terminal 3:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
export WEILLIPTIC_ACCOUNT_FILE=/Users/anandr/Downloads/gaccount0.wc
export WEILLIPTIC_WALLET_FORMAT=auto
# Export these only after both real contracts have been deployed:
# export WEILLIPTIC_STEP_AGENT_CONTRACT_ID='<deployed-apta-step-agent-id>'
# export WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID='<deployed-flow-registry-id>'
APP_BIND=127.0.0.1:8311 APP_CORS_ORIGINS=http://localhost:4311 cargo run -p rina-api
```

Terminal 4:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

## Two-minute choreography

1. **0:00–0:15 — Establish equivalence.** Show the same loan, dollar amounts, applicant facts, evidence manifest, workflow version, and human approval posture on both sides.
2. **0:15–0:42 — Run the same workflow.** Select **Run controlled replay** on the left, then on the right. Let the specialists complete and point out that neither deployment gives an agent lending authority.
3. **0:42–1:12 — Inspect the internal wire.** Open **Under the hood** on the left. The Airflow/XCom, queue, tool-gateway, and orchestrator hops carry readable synthetic fields after TLS terminates. Open the same view on the right. Until the authoritative TCrypt client is supplied, this wire remains visibly readable and marked `TCrypt not invoked`; do not narrate it as encrypted.
4. **1:12–1:42 — Compare evidence.** On the left, show centralized logs, correlation IDs, service principals, and institutional custody. On the right, narrate only the state shown by the live manifest. If the API has acknowledged audit submissions and a Cerebrum transaction, show the payload commitments, `Pending` state, and returned block/batch metadata. With the pinned WADK 0.1.4 today, show the wallet-loaded/unverified state and explain the observed sender-address incompatibility instead.
5. **1:42–1:57 — Run the same challenge conditionally.** Use **Test modified copy** only after the screen contains an acknowledged live payload commitment. Its recomputed SHA-256 should differ from that commitment. Without an acknowledgement, point out that Apta disables the proof claim rather than manufacturing a receipt. The current audit method does not return a transaction ID, so never claim an on-screen transaction lookup.
6. **1:57–2:06 — Land the message.** Close with: “Weilliptic audit submissions add externally held commitments, and Cerebrum makes the human pause durable. TCrypt is the remaining payload-protection integration and this build refuses to fake it.”

## Narration guardrails

Use:

- “TLS protects the connection. The intended TCrypt integration protects the payload through intermediaries; this screen must say configured before we claim it.”
- “Conventional logs are essential, but their integrity generally depends on operator custody, retention controls, and reconciliation.”
- “The official audit client signs and submits the payload commitment. The current Rust method acknowledges submission but does not return a transaction ID.”
- “The proof layer strengthens auditability and control evidence; it does not by itself make a mortgage program compliant.”

Avoid:

- “Banks send everything insecurely.”
- “Logs are useless.”
- “This guarantees total compliance.”
- “A locally linked chain is immutable or non-repudiable without an independent anchor.”

## Demo boundary

All identities, SSNs, documents, properties, bureau values, and decisions in both deployments are synthetic. `weilliptic-live` has no local proof or crypto fallback. It uses the official WADK for audit submission and Cerebrum contract calls, while TCrypt remains blocked pending its authoritative interface. A bank deployment still requires bank-controlled wallet/key policy, transaction reconciliation, retention controls, privacy review, model validation, fair-lending governance, and the institution's complete mortgage compliance program.

The older `/Users/anandr/Documents/GitHub/apta-weilliptic` worktree is the preserved sandbox branch. Do not use it for a live-integration recording.
