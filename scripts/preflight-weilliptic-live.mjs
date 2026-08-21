#!/usr/bin/env node

import { createHash } from "node:crypto";

const base = process.env.APTA_WEILLIPTIC_API_BASE ?? "http://127.0.0.1:8311";
const applicationId = process.env.APTA_DEMO_APPLICATION_ID ?? "app_demo_001";

function requireGate(condition, message) {
  if (!condition) throw new Error(`PREFLIGHT FAILED: ${message}`);
}

async function json(path, init) {
  const response = await fetch(`${base}${path}`, {
    ...init,
    signal: init?.signal ?? AbortSignal.timeout(10 * 60 * 1000),
  });
  const body = await response.json().catch(() => null);
  if (!response.ok) {
    throw new Error(`PREFLIGHT FAILED: ${path} returned HTTP ${response.status}: ${JSON.stringify(body)}`);
  }
  return body;
}

const statusBefore = await json("/api/weilliptic/status");
requireGate(statusBefore.sandbox_fallback === false, "sandbox fallback must be disabled");
requireGate(statusBefore.receipts.configured === true, "Weilliptic receipt provider is not configured");
requireGate(statusBefore.runtime.tcrypt.state === "configured", "TCrypt is not configured");
requireGate(statusBefore.runtime.cerebrum.state === "configured", "Cerebrum is not configured");

const workflow = await json(`/api/applications/${applicationId}/run`, { method: "POST" });
const receiptRecord = workflow.receipt;
const receipt = receiptRecord.receipt;
const proof = receipt?.provider_proof;
requireGate(receiptRecord.status === "issued", `workflow receipt status is ${receiptRecord.status}`);
requireGate(receiptRecord.verification?.verified === true, "workflow receipt did not verify");
requireGate(receiptRecord.provider === "weilliptic-weilchain", `unexpected provider ${receiptRecord.provider}`);
requireGate(proof?.transaction_status === "Finalized", "receipt transaction was not finalized");
requireGate(proof?.block_height > 0, "receipt has no finalized block height");
requireGate(Boolean(proof?.chain_receipt_id), "receipt has no chain receipt identifier");
requireGate(receipt.receipt_id === proof.chain_receipt_id, "displayed receipt ID is not the auditor-returned receipt ID");
requireGate(!receipt.receipt_id.startsWith("weilchain-receipt:"), "receipt ID was locally synthesized");

const handoffResponse = await json(`/api/applications/${applicationId}/weilliptic/handoffs`, { method: "POST" });
const handoffs = handoffResponse.protected_handoffs;
const fieldProofs = handoffs.flatMap((handoff) => handoff.field_protections);
requireGate(handoffs.length === 4, `expected 4 protected handoffs, got ${handoffs.length}`);
requireGate(fieldProofs.length === 10, `expected 10 protected fields, got ${fieldProofs.length}`);
requireGate(handoffs.every((handoff) => handoff.roundtrip_verified), "a TCrypt handoff failed round-trip verification");
requireGate(fieldProofs.every((field) => field.roundtrip_verified), "a TCrypt field failed round-trip verification");
requireGate(fieldProofs.every((field) => field.mask_chain.status === "Finalized" && field.unmask_chain.status === "Finalized"), "a TCrypt contract result was not finalized");
requireGate(fieldProofs.every((field) => field.mask_chain.result_sha256?.length === 64 && field.unmask_chain.result_sha256?.length === 64), "a TCrypt contract result lacks its commitment");
requireGate(handoffs.every((handoff) => {
  const protectedPayload = JSON.parse(handoff.protected_json);
  return handoff.field_protections.every((field) => String(protectedPayload[field.field]) === field.tokenized_value);
}), "a protected handoff does not contain its returned TCrypt token");

const pending = await json(`/api/applications/${applicationId}/weilliptic/cerebrum/start`, { method: "POST" });
requireGate(pending.status === "Pending", `Cerebrum returned ${pending.status} instead of Pending`);
requireGate(pending.context.step === "HumanUnderwritingAuthority", `unexpected pending step ${pending.context.step}`);
requireGate(pending.chain.status === "Finalized" && pending.chain.result_sha256?.length === 64, "StepAgent query result lacks finalized commitment evidence");
requireGate((pending.flow_registry_chain?.block_height ?? 0) > 0, "pending context has no FlowRegistry block");

const rationale = "Preflight reviewed the current evidence manifest, policy snapshot, calculation outputs, conditions, and human authority.";
const completed = await json(`/api/applications/${applicationId}/weilliptic/cerebrum/resume`, {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({
    flow_id: pending.flow_id,
    decision: "approve",
    reviewer_ref: "reviewer_robert_ellis",
    reviewer_role: "senior_underwriter",
    rationale_sha256: `sha256:${createHash("sha256").update(rationale).digest("hex")}`,
    decided_at: new Date().toISOString(),
  }),
});
requireGate(completed.status === "Done", `Cerebrum returned ${completed.status} instead of Done`);
requireGate((completed.context_attachment_chain?.block_height ?? 0) > 0, "human decision attachment has no chain block");
requireGate((completed.flow_registry_chain?.block_height ?? 0) > 0, "completed context deletion has no FlowRegistry block");

const statusAfter = await json("/api/weilliptic/status");
requireGate(statusAfter.receipts.live_verified === true, "receipt status did not become live verified");
requireGate(statusAfter.runtime.tcrypt.live_verified === true, "TCrypt status did not become live verified");
requireGate(statusAfter.runtime.cerebrum.live_verified === true, "Cerebrum status did not become live verified");

console.log(JSON.stringify({
  result: "PASS",
  application: applicationId,
  receipt: {
    receipt_id: receipt.receipt_id,
    chain_receipt_id: proof.chain_receipt_id,
    block: proof.block_height,
    batch: proof.batch_id,
    transaction_index: proof.transaction_index,
  },
  tcrypt: {
    handoffs: handoffs.length,
    protected_fields: fieldProofs.length,
    finalized_mask_unmask_calls: fieldProofs.length * 2,
  },
  cerebrum: {
    flow_id: pending.flow_id,
    paused: pending.status,
    pending_context_block: pending.flow_registry_chain.block_height,
    resumed: completed.status,
    human_attachment_block: completed.context_attachment_chain.block_height,
    completed_context_block: completed.flow_registry_chain.block_height,
  },
  note: "Restart the API before a recorded demo to reset process-local proof status and the receipt idempotency cache.",
}, null, 2));
