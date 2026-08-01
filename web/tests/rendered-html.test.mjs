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
  assert.match(html, /Portfolio provenance: synthetic/i);
  assert.match(html, /Meera Shah/);
  assert.match(html, /San Francisco/);
  assert.match(html, /Approve with conditions/);
  assert.match(html, /Human underwriting review required/);
  assert.doesNotMatch(html, /codex-preview|react-loading-skeleton/i);
});

test("keeps the live Weilliptic demo explicit, non-voice, and free of fabricated proof", async () => {
  const [css, page, layout, packageJson] = await Promise.all([
    readFile(new URL("../app/globals.css", import.meta.url), "utf8"),
    readFile(new URL("../app/page.tsx", import.meta.url), "utf8"),
    readFile(new URL("../app/layout.tsx", import.meta.url), "utf8"),
    readFile(new URL("../package.json", import.meta.url), "utf8"),
  ]);

  assert.doesNotMatch(packageJson, /react-loading-skeleton/);
  assert.match(page, /Approval center/);
  assert.match(page, /Evidence graph/);
  assert.match(page, /No specialist can approve/);
  assert.match(page, /Weilliptic live setup required/);
  assert.match(page, /Weilliptic live integration/);
  assert.match(page, /Airflow task \/ XCom/);
  assert.match(page, /TCrypt not invoked/);
  assert.match(page, /TCrypt active/);
  assert.match(page, /Disputed-decision reconstruction/);
  assert.match(page, /recipient unmask/);
  assert.match(page, /FlowRegistry/);
  assert.match(page, /No fabricated receipt/);
  assert.match(page, /WADK audit_with_result/);
  assert.match(page, /Weilliptic receipt/);
  assert.match(page, /WeilChain transaction/);
  assert.match(page, /Previous receipt/);
  assert.doesNotMatch(page, /tcrypt:v1|wrcpt-/i);
  assert.doesNotMatch(page, /microphone|speech-to-text|text-to-speech|voice agent/i);
  assert.match(css, /--navy-950/);
  assert.match(css, /prefers-reduced-motion:\s*reduce/);
  assert.match(layout, /Apta — Mortgage Operations Control Plane/);
  assert.doesNotMatch(layout, /Starter Project|codex-preview/);
  await assert.rejects(access(previewRoot));
});
