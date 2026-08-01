# Apta side-by-side video demo

This is the slower, repeatable presentation for the conventional `main` deployment on the left and the fully live Weilliptic deployment on the right. Both browsers use the same synthetic mortgage, evidence, rules, and human-authority posture.

## Screen arrangement

- Left: current architecture — `http://localhost:4310`
- Right: Weilliptic live — `http://localhost:4311`
- Use equal browser widths and 80–90% zoom.
- Open `APT-10428` in both browsers.
- Keep terminals out of the recorded frame after both status checks pass.

The comparison does not imply that a bank has no TLS, IAM, KMS, DLP, service identity, access control, or centralized logging. The point is narrower: readable fields can still cross authorized runtime boundaries, conventional logs remain under operator custody, and a later disputed decision requires precise reconstruction.

## Start both deployments

Terminal 1 — left API:

```bash
cd /Users/anandr/Documents/GitHub/rina-nirnaya
APP_BIND=127.0.0.1:8310 APP_CORS_ORIGINS=http://localhost:4310 cargo run -p rina-api
```

Terminal 2 — left UI:

```bash
cd /Users/anandr/Documents/GitHub/rina-nirnaya/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8310 npm run dev -- --port 4310
```

Terminal 3 — right API:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
./scripts/demo-weilliptic-live.sh
```

Terminal 4 — right UI:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live/web
NEXT_PUBLIC_RINA_API_BASE=http://127.0.0.1:8311 npm run dev -- --port 4311
```

These `8310/4310` and `8311/4311` pairs avoid the Rupakara ports.

## Mandatory preflight

Before recording, run this against Terminal 3:

```bash
cd /Users/anandr/Documents/GitHub/apta-weilliptic-live
./scripts/preflight-weilliptic-live.mjs
```

Record only after it prints `"result": "PASS"`. Then restart Terminal 3 and refresh the right browser so the synthetic loan is pending again. Never explain an integration exception inside the video; fix it or do not record.

## Four-to-five-minute choreography

### 0:00–0:35 — Same regulated workflow

Show both browsers side by side. Establish that the borrower, loan amount, San Francisco property, evidence manifest, policy snapshot, AUS posture, and underwriter gate are identical. Say:

> “Both sides have the controls a regulated mortgage workflow expects. Neither side gives an LLM lending authority. The difference is the evidence and payload-protection layer around the agents.”

Pause long enough for the viewer to compare the two screens.

### 0:35–1:20 — The disputed-decision problem

Open **Evidence graph** for `APT-10428`. Show the 17-month RSU vesting history, exclusion of unsupported income, recalculated DTI, appraisal change, and current policy/AUS versions. Frame the bank problem:

> “Months later, suppose the applicant alleges inconsistent treatment—or QC discovers a bad document read or stale RAG policy lookup. The bank must identify the exact evidence, extraction, rule version, agent action, and human authority behind the outcome. A log narrative is useful, but the institution also needs evidence that the history was not rewritten after the complaint.”

Do not claim the receipt proves the rule was correct. It proves what was committed and makes the faulty component isolatable.

### 1:20–2:05 — Left: current production pattern

Run **Run controlled replay** on the left and open **Under the hood**. Hold on the four handoffs. Point to the synthetic name, SSN, credit score, income, and finding in Airflow/XCom, queue, tool, and orchestrator payloads.

Say:

> “TLS protects these connections and IAM protects the services. But after TLS terminates, an authorized intermediary may still handle readable fields, and conventional logs remain under the operator’s retention and mutation controls.”

Run the copied-payload challenge on the left if the main build exposes it. Describe correlation IDs and logs as essential operational evidence, not as useless or insecure.

### 2:05–3:10 — Right: TCrypt at every handoff

Run **Run controlled replay** on the right and open **Under the hood**. Wait for all three top badges to become verified. Hold on the TCrypt table for at least ten seconds.

Point out:

- the deployed TCrypt applet ID;
- four protected handoffs and ten protected fields;
- tokenized JSON in place of the name, SSN, FICO, income, DTI, loan amount, and finding;
- `10 mask + 10 recipient unmask` contract calls;
- all ten round trips matched; and
- plaintext is not returned to the browser.

Say:

> “This is the live TCrypt applet, not a local encryption stand-in. Each selected value is masked before the agent or tool boundary. The intended recipient unmask is commitment-checked, while the UI receives only tokens and proof metadata.”

### 3:10–4:15 — Right: inspect a real receipt

Scroll to **Finalized receipt trail**. Click an income, policy, AUS, and human-authority event one at a time. For the selected receipt, hold the screen for at least ten seconds and point to:

- receipt SHA-256;
- previous receipt SHA-256;
- wallet address;
- finalized block, batch, and transaction index;
- event and actor commitment;
- evidence manifest and evidence IDs;
- workflow/policy versions; and
- safe effect.

Open **Inspect exact safe receipt payload**. Optionally open Marauder in a new tab. Then use **Test modified copy** and show the mismatch against the actual finalized receipt.

Say:

> “If this decision is challenged, the bank can reconstruct which committed agent event used which evidence manifest and policy version, how it linked to the prior event, and which wallet submitted it. Changing a copied history breaks the finalized commitment.”

### 4:15–4:50 — Human authority is durable

Go to **Approval center**, enter a concise rationale, and approve with conditions. Return to **Under the hood**. Show:

- StepAgent `run` paused at `Pending`;
- the non-zero FlowRegistry persistence block;
- human `attach_context` block;
- StepAgent `resume` reached `Done`;
- FlowRegistry completion/deletion block; and
- the new linked human-decision receipt.

Close with:

> “The workflow is the same. On the right, TCrypt reduces exposed payloads, Cerebrum makes the authority pause durable, and wallet-signed receipts create externally finalized decision evidence. Those controls strengthen privacy, auditability, accountability, and future investigations without pretending that cryptography alone makes a mortgage program compliant.”

## Claims to use

- “Readable data may still exist between authorized runtimes after TLS termination.”
- “Conventional logs are essential, but their integrity depends on operator custody and controls.”
- “TCrypt masks selected payload fields before the agent or tool boundary and verifies the intended recipient round trip.”
- “Weilliptic receipts provide signed, linked, externally finalized evidence of what was committed.”
- “Receipts make a bad extraction, stale RAG lookup, wrong policy snapshot, agent action, or human action isolatable; they do not make it correct.”
- “The proof layer strengthens a bank’s compliance evidence. It is not a blanket compliance guarantee.”

Avoid saying banks transmit everything insecurely, logs are useless, or Weilliptic guarantees total compliance.

All borrower identities, SSNs, documents, properties, bureau values, and decisions shown in Apta are synthetic.
