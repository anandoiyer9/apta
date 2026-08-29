import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import test from "node:test";

const previewRoot = new URL("../app/_sites-preview/", import.meta.url);

async function render() {
  const workerUrl = new URL("../dist/server/index.js", import.meta.url);
  workerUrl.searchParams.set("test", `${process.pid}-${Date.now()}`);
  const { default: worker } = await import(workerUrl.href);

  return worker.fetch(
    new Request("http://localhost/", {
      headers: { accept: "text/html" },
    }),
    {
      ASSETS: {
        fetch: async () => new Response("Not found", { status: 404 }),
      },
    },
    {
      waitUntil() {},
      passThroughOnException() {},
    },
  );
}

test("server-renders the mortgage operations workbench", async () => {
  const response = await render();
  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type") ?? "", /^text\/html\b/i);

  const html = await response.text();
  assert.match(html, /<title>Apta — Mortgage Operations Control Plane<\/title>/i);
  assert.match(html, /Mortgage operations/);
  assert.match(html, /Portfolio provenance: deterministic synthetic/i);
  assert.match(html, /Retail mortgage work queues/);
  assert.match(html, /normalized PostgreSQL application/i);
  assert.match(html, /Proof plane: Weilliptic receipts/i);
  assert.match(html, /Loan pipeline/);
  assert.doesNotMatch(html, /codex-preview|react-loading-skeleton/i);
});

test("renders the operational workbench and live Weilliptic evidence controls without voice", async () => {
  const [css, page, operations, ledger, layout, packageJson] = await Promise.all([
    readFile(new URL("../app/globals.css", import.meta.url), "utf8"),
    readFile(new URL("../app/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/operational-mortgage.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/agent-communication-ledger.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/layout.tsx", import.meta.url), "utf8"),
    readFile(new URL("../package.json", import.meta.url), "utf8"),
  ]);

  assert.doesNotMatch(packageJson, /react-loading-skeleton/);
  assert.match(page, /Approval center/);
  assert.match(page, /Application intake/);
  assert.match(page, /Submit mortgage application/);
  assert.match(page, /Identity resolved server-side/);
  assert.match(page, /Corrections create amendments/);
  assert.match(page, /Transactional outbox/);
  assert.match(page, /Reconcile receipt/);
  assert.match(page, /Evidence graph/);
  assert.match(page, /No specialist can approve/);
  assert.match(page, /Weilliptic proof layer/);
  assert.match(page, /Live Weilliptic proof plane/);
  assert.match(page, /Open durable human gate/);
  assert.match(page, /sandbox_fallback: false/);
  assert.match(ledger, /agent-communications/);
  assert.match(ledger, /Agent communication ledger/);
  assert.match(ledger, /Protect \+ receipt every handoff/);
  assert.match(ledger, /Bank-controlled encrypted envelope/);
  assert.match(ledger, /Weilliptic receipt/);
  assert.match(ledger, /ciphertext/);
  assert.match(page, /Current architecture/);
  assert.match(operations, /Not processed/);
  assert.match(operations, /Awaiting sign-off/);
  assert.match(operations, /Three-bureau credit agent review/i);
  assert.match(operations, /Start agent review/);
  assert.match(operations, /Separation of duties enforced/);
  assert.match(operations, /Specific reasons delivered to the applicant/);
  assert.match(operations, /MATCHED-FILE ANALYSIS/);
  assert.match(operations, /CONVENTIONAL EVIDENCE CUSTODY/);
  assert.match(operations, /INSTITUTIONAL RECORD \+ EXTERNAL PROOF PLANE/);
  assert.match(operations, /<AgentCommunicationLedgerView/);
  assert.match(operations, /Independent evidence is claimed only after envelope verification and live Weilliptic Auditor calls return successfully/);
  assert.match(operations, /CHALLENGED LENDING DECISION/);
  assert.match(operations, /Modify a copied material field after the lending decision/);
  assert.match(operations, /No independent proof resolves which version existed/);
  assert.match(operations, /Independent Weilliptic proof plane/);
  assert.match(ledger, /agent-communications/);
  assert.match(ledger, /Agent communication ledger/);
  assert.match(ledger, /Readable task payload/);
  assert.match(ledger, /Application log record/);
  assert.match(ledger, /Institution-custodied logs/);
  assert.doesNotMatch(ledger, /wrcpt-|tcrypt:v1:apt-/);
  assert.doesNotMatch(page, /microphone|speech-to-text|text-to-speech|voice agent/i);
  assert.match(css, /--navy-950/);
  assert.match(css, /prefers-reduced-motion:\s*reduce/);
  assert.match(layout, /Apta — Mortgage Operations Control Plane/);
  assert.doesNotMatch(layout, /Starter Project|codex-preview/);
  await assert.rejects(access(previewRoot));
});
