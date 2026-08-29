# Apta live dual-path video demo

This runbook records the same regulated mortgage workflow in two live Apta instances:

- **Left — conventional:** readable agent task payloads and institution-controlled application logs.
- **Right — Weilliptic-enabled:** bank-controlled encrypted handoffs, live Weilliptic Auditor receipts, and a live Cerebrum human-approval gate.

Both paths use synthetic applicants and the same bounded mortgage-agent roles. Human lending authority remains outside the agents.

## Verified integration boundary

The Weilliptic path currently verifies these capabilities against the configured platform:

- Weilliptic Auditor returns a real receipt ID and storage location for every recorded handoff.
- Cerebrum persists and returns the durable human-approval gate.
- Apta protects handoffs with its bank-controlled AES-256-GCM secure envelope, using HKDF-SHA256, a fresh nonce, authenticated context, and recipient-side verification.

TCrypt is not available on the current pod. The application reports that capability as `blocked`; the video and narration do not label Apta's secure envelope as TCrypt. When TCrypt becomes available, replace the secure-envelope adapter at the existing handoff-protection boundary and rerun the same verification.

## Source revisions

Use separate worktrees so both branches can run at the same time without switching a branch beneath a process:

```bash
cd /Users/anandr/Documents/GitHub
git -C apta fetch --all --tags
git -C apta worktree add ../apta-main origin/main
git -C apta worktree add ../apta-weilliptic-v2 origin/weilliptic-v2
```

If a worktree already exists, update it normally rather than adding it again.

## Start the conventional path

Use a dedicated database so the conventional screen cannot inherit Weilliptic proof rows from another run.

Terminal 1:

```bash
createdb apta_conventional_demo
cd /Users/anandr/Documents/GitHub/apta-main
DATABASE_URL=postgresql:///apta_conventional_demo \
APP_BIND=127.0.0.1:8310 \
APP_CORS_ORIGINS=http://127.0.0.1:4310,http://localhost:4310 \
cargo run -p apta-api
```

`createdb` is needed only once. Apta applies its migrations when the API starts.

Terminal 2:

```bash
cd /Users/anandr/Documents/GitHub/apta-main/web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8310 \
npm run dev -- --hostname 127.0.0.1 --port 4310
```

Open `http://127.0.0.1:4310`.

## Start the Weilliptic-enabled path

Use only the designated wallet. Keep the wallet and encryption key outside the repository and never print either secret.

Terminal 3:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-v2
DATABASE_URL=postgresql:///apta \
APP_BIND=127.0.0.1:8311 \
APP_CORS_ORIGINS=http://127.0.0.1:4311,http://localhost:4311 \
WEILLIPTIC_ACCOUNT_FILE=/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc \
WEILLIPTIC_WALLET_FORMAT=account_export \
WEILLIPTIC_CEREBRUM_NAMESPACE=apta-mortgage \
WEILLIPTIC_STEP_AGENT_CONTRACT_ID=aaaaaa2d2dmrhohkngsi7fxwecbpiwmdflfants552ltuvuytnd3y7xaou \
WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID=aaaaaa7mlyzggthb3qcbqpwf34b6idzsi75stiezfkq26nsyqtvpbpj3ui \
APTA_HANDOFF_PROTECTION_MODE=secure_envelope \
APTA_ENVELOPE_MASTER_KEY_FILE=/Users/anandr/Downloads/apta-secure-envelope.key \
cargo run -p apta-api
```

Terminal 4:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-v2/web
NEXT_PUBLIC_APTA_API_BASE=http://127.0.0.1:8311 \
npm run dev -- --hostname localhost --port 4311
```

Open `http://localhost:4311`.

## Pre-recording verification

Do not record until all of these checks pass:

```bash
curl -fsS http://127.0.0.1:8310/api/health
curl -fsS http://127.0.0.1:8311/api/health
curl -fsS http://127.0.0.1:8311/api/weilliptic/status
```

On the Weilliptic status response, confirm:

- receipts: live and verified;
- handoff protection: live and verified;
- Cerebrum: live and verified;
- TCrypt: blocked/unavailable, never represented as live.

Then open both UIs and confirm the selected conventional case has no external receipts while the selected Weilliptic case has a protected, recipient-verified handoff and an Auditor receipt for every ledger record.

## Record the live browser paths

Install web dependencies once, then invoke the recorder from the Weilliptic worktree root:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-v2/web
npm ci
cd ..
npm --prefix web run record:dual-live
```

The recorder navigates the running applications. It does not replay screenshots. It visits the queue, case workspaces, agent workflows, readable conventional handoffs, encrypted Weilliptic handoffs, receipt details, and a newly opened Cerebrum gate.

The default raw recordings are written to:

```text
artifacts/videos/apta-dual-live-2026-08-28/conventional-live.webm
artifacts/videos/apta-dual-live-2026-08-28/weilliptic-live.webm
```

The narration source is `scripts/apta-dual-demo-narration.txt`. Generate a voice track with the approved speech provider, saving it as `narration-deepgram-jupiter.mp3`, and render the final composition with:

```bash
scripts/render-dual-live-demo.sh
```

The renderer uses `scripts/apta-dual-live-filter.txt` and produces a 1920×1080, 30 fps H.264/AAC MP4. Generated media stays under the ignored `artifacts/` directory and is not committed to Git.

## Narration guardrails

Use:

- “On the left, the current architecture passes readable task data between authorized agents.”
- “On the right, the same handoffs travel as bank-controlled encrypted envelopes.”
- “Every recorded action is bound to a live Weilliptic Auditor receipt.”
- “Cerebrum persists the human-approval gate.”
- “The difference between the conventional workflow on the left and the protected workflow on the right is Weilliptic.”

Avoid:

- claiming banks have no security controls;
- calling institution-controlled logs useless;
- calling the secure-envelope adapter TCrypt;
- claiming any proof layer guarantees total compliance;
- claiming an unanchored local hash chain is independently non-repudiable.

## Challenged-decision receipt film

Use this workflow when the central story is a disputed mortgage decline rather than a broad product tour. It opens the same synthetic case, `APT-20067`, in both running applications and shows:

- the applicant's unfair-decline allegation;
- the specific adverse-action reason, three matched approvals, retrieved policy passages, and protected-attribute firewall;
- the same six persisted agent handoffs in both architectures;
- readable, institution-custodied application records on the conventional side;
- recipient-encrypted handoffs with finalized Weilliptic Auditor receipt IDs and platform locations on the Weilliptic side; and
- a non-destructive alteration of copied evidence, producing an unresolved custody conflict on the left and a receipt-verification failure on the right.

Before recording, verify that both UIs and APIs are running on the ports above. The conventional ledger must have six handoffs and zero external receipts. The Weilliptic ledger must have six handoffs, six finalized Auditor receipts, and a non-null platform location for each receipt. The recorder aborts if these preconditions are not true.

Record the live applications:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-v2
npm --prefix web run record:receipt-dispute
```

Generate the approved conversational narration without committing or printing the credential:

```bash
export DEEPGRAM_API_KEY='set this in the current shell only'
node scripts/synthesize-deepgram-narration.mjs \
  scripts/apta-receipt-dispute-narration.txt \
  artifacts/videos/apta-receipt-dispute-2026-08-29/narration-deepgram-jupiter.mp3
unset DEEPGRAM_API_KEY
```

Render the 1920×1080, 30 fps H.264/AAC master:

```bash
scripts/render-receipt-dispute-demo.sh
```

The final film is written to `artifacts/videos/apta-receipt-dispute-2026-08-29/Apta-Challenged-Decision-Receipts-Conventional-vs-Weilliptic-HD.mp4`. The alteration exercise changes only an in-memory copy used by the challenge view; it never mutates the source mortgage record or its receipt. The narration states the proof boundary explicitly: a receipt does not prove that a policy is fair, but it does establish which evidence, policy references, agent actions, and decision artifacts existed at decision time.

## Demo boundary

All identities, SSNs, documents, properties, bureau values, and decisions are synthetic. Auditor and Cerebrum evidence shown by the Weilliptic path comes from the configured live platform. Apta's secure envelope is an explicit alternate protection mechanism while TCrypt is unavailable, not a substitute presented under the TCrypt name.

## Longer live-product proof cut

The executive comparison is intentionally concise. Use the product-proof workflow when the audience also needs to see that Apta is a running application with real services, persistence, queues, agents, documents, calculations, and authority controls.

The proof cut adds:

- terminal-native recordings that actually start `apta-api` from `main` and `weilliptic-v2` on isolated proof ports;
- live health responses from both Rust APIs;
- direct PostgreSQL counts for applications, completed steps, handoffs, protected fields, and receipt references;
- continuous browser navigation through the 80-file portfolio, queue filters, the same applicant on both branches, source-document details, three-bureau credit, appraisal comparables, the agent constellation, and human sign-off;
- the conventional readable handoff beside its protected, receipt-backed Weilliptic equivalent;
- a newly persisted Cerebrum human-authority gate.

With the four normal demo services already running, create the proof footage with:

```bash
mkdir -p artifacts/videos/apta-product-proof-2026-08-28
vhs scripts/terminal-proof-conventional.tape
vhs scripts/terminal-proof-weilliptic.tape
npm --prefix web run record:product-proof
```

Generate the narration without putting the API key in Git or the command history:

```bash
export DEEPGRAM_API_KEY='set this in the current shell only'
node scripts/synthesize-deepgram-narration.mjs
unset DEEPGRAM_API_KEY
```

Render the final 1920×1080 proof cut:

```bash
scripts/render-product-proof-demo.sh
```

The narration source, terminal tapes, browser recorder, synthesis utility, composition filter, and renderer are committed. All generated media remains under the ignored `artifacts/` directory.
