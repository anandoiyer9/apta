# Apta dual-instance video demo

This is the repeatable side-by-side presentation for the conventional `main` deployment and the Weilliptic-protected `weilliptic` deployment. Both sides use the same Apta mortgage workflow, synthetic applicant, deterministic controls, and human authority gate. Only the payload-protection and proof layers differ.

## Screen arrangement

- Left browser: **Current architecture** — `http://localhost:4310`
- Right browser: **Weilliptic proof layer** — `http://localhost:4311`
- Keep both browsers at the same dimensions and 80–90% zoom.
- Start both on `APT-10428`, Meera Shah, in **Loan workspace**.

The data is intentionally synthetic but operationally realistic. Do not introduce the contrast as a claim that banks have no security. The comparison starts from TLS, IAM, KMS, RBAC, DLP, service identities, and centralized logging on both sides.

## One-time worktrees

From the repository parent directory:

```bash
git -C rina-nirnaya fetch origin
git -C rina-nirnaya worktree add ../apta-main origin/main
git -C rina-nirnaya worktree add ../apta-weilliptic origin/weilliptic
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
cd /Users/anandr/Documents/GitHub/apta-weilliptic
APP_BIND=127.0.0.1:8311 APP_CORS_ORIGINS=http://localhost:4311 cargo run -p rina-api
```

Terminal 4:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

## Two-minute choreography

1. **0:00–0:15 — Establish equivalence.** Show the same loan, dollar amounts, applicant facts, evidence manifest, workflow version, and human approval posture on both sides.
2. **0:15–0:42 — Run the same workflow.** Select **Run controlled replay** on the left, then on the right. Let the specialists complete and point out that neither deployment gives an agent lending authority.
3. **0:42–1:12 — Inspect the internal wire.** Open **Under the hood** on the left. The Airflow/XCom, queue, tool-gateway, and orchestrator hops carry readable synthetic fields after TLS terminates. Open the same view on the right. The intermediaries route TCrypt envelopes; plaintext is available only at the authorized execution edge.
4. **1:12–1:42 — Compare evidence.** On the left, show centralized logs, correlation IDs, service principals, and institutional custody. On the right, show wallet identity, content commitments, signatures, previous-receipt links, and anchor readiness.
5. **1:42–1:57 — Run the same challenge.** Select **Test modified copy** on both sides. The conventional copy remains structurally valid and requires reconciliation with another control. The signed receipt fails verification at the changed event and invalidates the subsequent chain.
6. **1:57–2:06 — Land the message.** Close on the right-side trust comparison: “TCrypt protects what agents exchange. Weilliptic receipts prove what agents did.”

## Narration guardrails

Use:

- “TLS protects the connection. TCrypt protects the payload through intermediaries.”
- “Conventional logs are essential, but their integrity generally depends on operator custody, retention controls, and reconciliation.”
- “A signed, linked receipt is tamper-evident. When independently anchored, it supports non-repudiable, third-party-verifiable evidence.”
- “The proof layer strengthens auditability and control evidence; it does not by itself make a mortgage program compliant.”

Avoid:

- “Banks send everything insecurely.”
- “Logs are useless.”
- “This guarantees total compliance.”
- “A locally linked chain is immutable or non-repudiable without an independent anchor.”

## Demo boundary

All identities, SSNs, documents, properties, bureau values, and decisions in both deployments are synthetic. The branch-level Weilliptic integration is an adapter-backed sandbox that demonstrates the receipt and TCrypt contracts. A live deployment must use approved Cerebrum/TCrypt APIs, bank-controlled key and wallet policies, independently verified anchors, retention controls, privacy review, model validation, and the institution’s complete mortgage compliance program.
