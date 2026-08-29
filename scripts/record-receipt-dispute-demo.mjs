#!/usr/bin/env node

import { createRequire } from "node:module";
import { copyFile, mkdir } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(scriptDirectory, "..");
const requireFromWeb = createRequire(path.join(repositoryRoot, "web", "package.json"));
const { chromium } = requireFromWeb("playwright-core");

const outputDirectory = path.resolve(
  process.argv[2] ?? path.join(repositoryRoot, "artifacts", "videos", "apta-receipt-dispute-2026-08-29"),
);
const chromeExecutable = process.env.CHROME_EXECUTABLE
  ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const leftUrl = process.env.APTA_BASELINE_URL ?? "http://127.0.0.1:4310/";
const rightUrl = process.env.APTA_WEILLIPTIC_URL ?? "http://127.0.0.1:4311/";
const leftApi = process.env.APTA_BASELINE_API ?? "http://127.0.0.1:8310";
const rightApi = process.env.APTA_WEILLIPTIC_API ?? "http://127.0.0.1:8311";
const applicationId = "app_ops_067";

const delay = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

async function readJson(url) {
  const response = await fetch(url);
  const body = await response.json();
  if (!response.ok) throw new Error(`${url} returned HTTP ${response.status}`);
  return body;
}

async function preflight() {
  const [leftLedger, rightLedger] = await Promise.all([
    readJson(`${leftApi}/api/applications/${applicationId}/agent-communications`),
    readJson(`${rightApi}/api/applications/${applicationId}/agent-communications`),
  ]);
  if (leftLedger.loan_number !== "APT-20067" || rightLedger.loan_number !== "APT-20067") {
    throw new Error("The challenged-decision recording requires APT-20067 on both paths");
  }
  if (leftLedger.communications.length !== 6 || leftLedger.communications.some((item) => item.evidence.external_receipt_id)) {
    throw new Error("The conventional path must expose six handoffs and zero external receipts");
  }
  if (rightLedger.communications.length !== 6 || rightLedger.communications.some((item) => !item.evidence.external_receipt_id || item.evidence.receipt_location === null)) {
    throw new Error("Issue and persist all six live Weilliptic handoff receipts before recording");
  }
}

async function installRecordingStyles(page) {
  await page.addStyleTag({
    content: `
      html { scroll-behavior: smooth !important; }
      body { cursor: default !important; }
      * { scrollbar-width: none !important; }
      *::-webkit-scrollbar { display: none !important; }
      .recording-focus {
        outline: 3px solid #59b5a9 !important;
        outline-offset: 3px !important;
        transition: outline-color 220ms ease !important;
      }
    `,
  });
}

async function focus(locator) {
  await locator.evaluate((element) => {
    document.querySelectorAll(".recording-focus").forEach((candidate) => candidate.classList.remove("recording-focus"));
    element.classList.add("recording-focus");
  });
}

async function reveal(locator) {
  await locator.scrollIntoViewIfNeeded();
  await delay(700);
  await focus(locator);
}

await preflight();
await mkdir(outputDirectory, { recursive: true });
const rawDirectory = path.join(outputDirectory, "raw");
await mkdir(rawDirectory, { recursive: true });

const browser = await chromium.launch({
  executablePath: chromeExecutable,
  headless: true,
  args: ["--hide-scrollbars", "--disable-infobars", "--font-render-hinting=none"],
});
const videoOptions = { dir: rawDirectory, size: { width: 960, height: 1034 } };
const leftContext = await browser.newContext({ viewport: { width: 960, height: 1034 }, recordVideo: videoOptions, colorScheme: "light" });
const rightContext = await browser.newContext({ viewport: { width: 960, height: 1034 }, recordVideo: videoOptions, colorScheme: "light" });
const left = await leftContext.newPage();
const right = await rightContext.newPage();
left.setDefaultTimeout(30_000);
right.setDefaultTimeout(30_000);
const leftVideo = left.video();
const rightVideo = right.video();

try {
  await Promise.all([left.goto(leftUrl, { waitUntil: "networkidle" }), right.goto(rightUrl, { waitUntil: "networkidle" })]);
  await Promise.all([installRecordingStyles(left), installRecordingStyles(right)]);

  await Promise.all([
    left.getByRole("button", { name: /Compliance 4/ }).click(),
    right.getByRole("button", { name: /Compliance 4/ }).click(),
  ]);
  await Promise.all([
    left.getByRole("heading", { name: "Isabella Carter · APT-20067" }).waitFor(),
    right.getByRole("heading", { name: "Isabella Carter · APT-20067" }).waitFor(),
  ]);
  await Promise.all([focus(left.locator(".op-complaint")), focus(right.locator(".op-complaint"))]);
  await delay(12_000);

  await Promise.all([reveal(left.locator(".op-notice")), reveal(right.locator(".op-notice"))]);
  await delay(12_000);
  await Promise.all([reveal(left.locator(".op-comparator-table")), reveal(right.locator(".op-comparator-table"))]);
  await delay(12_000);
  await Promise.all([reveal(left.locator(".op-firewall")), reveal(right.locator(".op-firewall"))]);
  await delay(10_000);

  await Promise.all([
    left.getByRole("button", { name: /Under the hood/ }).click(),
    right.getByRole("button", { name: /Under the hood/ }).click(),
  ]);
  await Promise.all([
    left.getByRole("heading", { name: "Isabella Carter · APT-20067" }).waitFor(),
    right.getByRole("heading", { name: "Isabella Carter · APT-20067" }).waitFor(),
  ]);
  await Promise.all([focus(left.locator(".op-audit-brief")), focus(right.locator(".op-audit-brief"))]);
  await delay(12_000);

  await Promise.all([reveal(left.locator(".communication-block").first()), reveal(right.locator(".communication-block").first())]);
  await delay(12_000);
  await Promise.all([focus(left.locator(".record-evidence").first()), focus(right.locator(".record-evidence").first())]);
  await delay(18_000);

  await Promise.all([reveal(left.locator(".op-evidence-challenge")), reveal(right.locator(".op-evidence-challenge"))]);
  await delay(10_000);
  await Promise.all([
    left.getByRole("button", { name: "Modify copied evidence" }).click(),
    right.getByRole("button", { name: "Modify copied evidence" }).click(),
  ]);
  await Promise.all([
    left.getByText("No independent proof resolves which version existed", { exact: true }).waitFor(),
    right.getByText("Receipt verification fails — alteration exposed", { exact: true }).waitFor(),
  ]);
  await Promise.all([focus(left.locator(".op-challenge-result")), focus(right.locator(".op-challenge-result"))]);
  await delay(25_000);
} finally {
  await Promise.all([left.close(), right.close()]);
  await Promise.all([leftContext.close(), rightContext.close()]);
  await browser.close();
}

const leftPath = await leftVideo.path();
const rightPath = await rightVideo.path();
await copyFile(leftPath, path.join(outputDirectory, "dispute-conventional.webm"));
await copyFile(rightPath, path.join(outputDirectory, "dispute-weilliptic.webm"));
console.log(JSON.stringify({
  outputDirectory,
  conventional: path.join(outputDirectory, "dispute-conventional.webm"),
  weilliptic: path.join(outputDirectory, "dispute-weilliptic.webm"),
}));
