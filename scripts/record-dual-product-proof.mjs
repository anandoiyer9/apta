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
  process.argv[2] ?? path.join(repositoryRoot, "artifacts", "videos", "apta-product-proof-2026-08-28"),
);
const chromeExecutable = process.env.CHROME_EXECUTABLE
  ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const leftUrl = process.env.APTA_BASELINE_URL ?? "http://127.0.0.1:4310/";
const rightUrl = process.env.APTA_WEILLIPTIC_URL ?? "http://localhost:4311/";

const delay = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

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
    document.querySelectorAll(".recording-focus").forEach((candidate) => {
      candidate.classList.remove("recording-focus");
    });
    element.classList.add("recording-focus");
  });
}

async function reveal(locator) {
  await locator.scrollIntoViewIfNeeded();
  await delay(900);
  await focus(locator);
}

await mkdir(outputDirectory, { recursive: true });
const rawDirectory = path.join(outputDirectory, "raw");
await mkdir(rawDirectory, { recursive: true });

const browser = await chromium.launch({
  executablePath: chromeExecutable,
  headless: true,
  args: ["--hide-scrollbars", "--disable-infobars", "--font-render-hinting=none"],
});

const videoOptions = { dir: rawDirectory, size: { width: 960, height: 1034 } };
const leftContext = await browser.newContext({
  viewport: { width: 960, height: 1034 },
  recordVideo: videoOptions,
  colorScheme: "light",
});
const rightContext = await browser.newContext({
  viewport: { width: 960, height: 1034 },
  recordVideo: videoOptions,
  colorScheme: "light",
});
const left = await leftContext.newPage();
const right = await rightContext.newPage();
left.setDefaultTimeout(20_000);
right.setDefaultTimeout(20_000);

const leftVideo = left.video();
const rightVideo = right.video();

try {
  await Promise.all([
    left.goto(leftUrl, { waitUntil: "networkidle" }),
    right.goto(rightUrl, { waitUntil: "networkidle" }),
  ]);
  await Promise.all([installRecordingStyles(left), installRecordingStyles(right)]);
  await Promise.all([
    left.getByRole("button", { name: /Awaiting sign-off 23/ }).waitFor(),
    right.getByRole("button", { name: /Awaiting sign-off 23/ }).waitFor(),
  ]);
  await Promise.all([
    focus(left.getByRole("heading", { name: "Retail mortgage work queues" })),
    focus(right.getByRole("heading", { name: "Retail mortgage work queues" })),
  ]);
  await delay(6_000);

  await Promise.all([
    left.getByRole("button", { name: /Not processed/ }).click(),
    right.getByRole("button", { name: /Not processed/ }).click(),
  ]);
  await delay(5_000);
  await Promise.all([
    left.getByRole("button", { name: /Awaiting sign-off 23/ }).click(),
    right.getByRole("button", { name: /Awaiting sign-off 23/ }).click(),
  ]);
  await delay(5_000);

  await Promise.all([
    left.getByRole("button", { name: /Meera Shah APT-10428/ }).click(),
    right.getByRole("button", { name: /Meera Shah APT-10428/ }).click(),
  ]);
  await delay(5_000);
  await Promise.all([reveal(left.locator(".op-metrics")), reveal(right.locator(".op-metrics"))]);
  await delay(6_000);

  await Promise.all([reveal(left.locator(".op-credit-grid")), reveal(right.locator(".op-credit-grid"))]);
  await delay(7_000);
  await Promise.all([
    left.getByRole("button", { name: /PDF appraisal-report-APT-10428/ }).click(),
    right.getByRole("button", { name: /PDF appraisal-report-APT-10428/ }).click(),
  ]);
  await delay(7_000);
  await Promise.all([
    left.getByRole("dialog").getByRole("button", { name: "×" }).click(),
    right.getByRole("dialog").getByRole("button", { name: "×" }).click(),
  ]);
  await Promise.all([reveal(left.locator(".op-comps")), reveal(right.locator(".op-comps"))]);
  await delay(7_000);

  await Promise.all([
    left.getByRole("button", { name: "Agent workflow" }).click(),
    right.getByRole("button", { name: "Agent workflow" }).click(),
  ]);
  await delay(4_000);
  await Promise.all([reveal(left.locator(".op-step-track")), reveal(right.locator(".op-step-track"))]);
  await delay(8_000);
  await Promise.all([reveal(left.locator(".op-handoff").first()), reveal(right.locator(".op-handoff").first())]);
  await delay(9_000);
  await Promise.all([reveal(left.locator(".op-control-gap")), reveal(right.locator(".op-control-gap"))]);
  await delay(7_000);

  await Promise.all([
    left.getByRole("button", { name: "Human sign-off" }).click(),
    right.getByRole("button", { name: "Human sign-off" }).click(),
  ]);
  await delay(4_000);
  await Promise.all([reveal(left.locator(".op-approval-hero")), reveal(right.locator(".op-approval-hero"))]);
  await delay(7_000);
  await Promise.all([reveal(left.locator(".op-determination-form")), reveal(right.locator(".op-determination-form"))]);
  await delay(7_000);

  await Promise.all([
    left.getByRole("button", { name: /Under the hood/ }).click(),
    right.getByRole("button", { name: /Under the hood/ }).click(),
  ]);
  await delay(5_000);
  await Promise.all([
    focus(left.getByRole("heading", { name: "Infrastructure protected · payloads readable" })),
    focus(right.getByRole("heading", { name: "Weilliptic control plane" })),
  ]);
  await delay(7_000);
  await Promise.all([
    reveal(left.locator(".communication-block").first()),
    reveal(right.locator(".communication-block").first()),
  ]);
  await Promise.all([
    focus(left.locator(".record-evidence").first()),
    focus(right.locator(".record-evidence").first()),
  ]);
  await delay(11_000);

  await right.getByRole("button", { name: "Open durable human gate" }).click();
  await right.locator(".cerebrum-proof").waitFor({ state: "visible", timeout: 120_000 });
  await Promise.all([
    reveal(left.getByRole("heading", { name: "Authority guardrails" })),
    reveal(right.locator(".cerebrum-panel")),
  ]);
  await delay(9_000);

  await Promise.all([
    left.evaluate(() => window.scrollTo({ top: 0, behavior: "smooth" })),
    right.evaluate(() => window.scrollTo({ top: 0, behavior: "smooth" })),
  ]);
  await delay(5_000);
} finally {
  await Promise.all([left.close(), right.close()]);
  await Promise.all([leftContext.close(), rightContext.close()]);
  await browser.close();
}

const leftPath = await leftVideo.path();
const rightPath = await rightVideo.path();
await copyFile(leftPath, path.join(outputDirectory, "product-conventional.webm"));
await copyFile(rightPath, path.join(outputDirectory, "product-weilliptic.webm"));

console.log(JSON.stringify({
  outputDirectory,
  conventional: path.join(outputDirectory, "product-conventional.webm"),
  weilliptic: path.join(outputDirectory, "product-weilliptic.webm"),
}));
