#!/usr/bin/env node

import { createHash } from "node:crypto";

const base = process.env.APTA_WEILLIPTIC_API_BASE ?? "http://127.0.0.1:8311";
const applicationId = process.env.APTA_DEMO_APPLICATION_ID ?? "app_demo_001";
const proofApplicationId = process.env.APTA_PROOF_APPLICATION_ID ?? "app_ops_055";
const expectedProtectionProvider = process.env.APTA_EXPECTED_HANDOFF_PROVIDER ?? "apta_secure_envelope";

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
requireGate(statusBefore.runtime.handoff_protection.state === "configured", "handoff protection is not configured");
requireGate(statusBefore.runtime.cerebrum.state === "configured", "Cerebrum is not configured");

const workflow = await json(`/api/applications/${applicationId}/run`, { method: "POST" });
const receiptRecord = workflow.receipt;
const receipt = receiptRecord.receipt;
const proof = receipt?.provider_proof;
requireGate(receiptRecord.status === "issued", `workflow receipt status is ${receiptRecord.status}`);
requireGate(receiptRecord.verification?.verified === true, "workflow receipt did not verify");
requireGate(receiptRecord.provider === "weilliptic-weilchain", `unexpected provider ${receiptRecord.provider}`);
requireGate(proof?.transaction_status === "Finalized", "receipt transaction was not finalized");
requireGate((proof?.receipt_location ?? 0) > 0 || (proof?.block_height ?? 0) > 0, "receipt has neither an Auditor storage location nor finalized block height");
requireGate(Boolean(proof?.chain_receipt_id), "receipt has no chain receipt identifier");
requireGate(receipt.receipt_id === proof.chain_receipt_id, "displayed receipt ID is not the auditor-returned receipt ID");
requireGate(!receipt.receipt_id.startsWith("weilchain-receipt:"), "receipt ID was locally synthesized");

const ledgerBefore = await json(`/api/applications/${proofApplicationId}/agent-communications`);
requireGate(ledgerBefore.execution_mode === "conventional", `${proofApplicationId} already contains persisted proof; select a fresh conventional workflow`);
requireGate(ledgerBefore.communications.length > 0, `${proofApplicationId} has no persisted agent handoffs`);
requireGate(ledgerBefore.communications.every((handoff) => handoff.payload.protection_provider === "none"), "preflight workflow already contains a protected handoff");
requireGate(ledgerBefore.communications.every((handoff) => !handoff.evidence.external_receipt_id), "preflight workflow already contains an external receipt");

const provenLedger = await json(`/api/applications/${proofApplicationId}/agent-communications`, { method: "POST" });
const handoffs = provenLedger.communications;
const fieldProofs = handoffs.flatMap((handoff) => handoff.payload.protection_evidence);
const expectedProtectedFields = ledgerBefore.communications.reduce(
  (count, handoff) => count + Object.keys(handoff.payload.safe_view).length,
  0,
);
requireGate(provenLedger.execution_mode === "weilliptic", "protected ledger did not enter Weilliptic execution mode");
requireGate(handoffs.length === ledgerBefore.communications.length, "protected ledger changed the recorded handoff count");
requireGate(fieldProofs.length === expectedProtectedFields, `expected ${expectedProtectedFields} protected fields, got ${fieldProofs.length}`);
requireGate(handoffs.every((handoff) => handoff.payload.protection_provider === expectedProtectionProvider && handoff.payload.roundtrip_verified), "a handoff failed provider or recipient-boundary verification");
requireGate(fieldProofs.every((field) => field.roundtrip_verified), "a protected field failed recipient-boundary verification");
if (expectedProtectionProvider === "apta_secure_envelope") {
  requireGate(handoffs.every((handoff) => handoff.payload.mode === "encrypted_envelope" && handoff.payload.protection_method === "AES-256-GCM + HKDF-SHA256"), "a secure-envelope handoff lacks the expected algorithm metadata");
  requireGate(fieldProofs.every((field) => field.key_id && field.nonce_sha256?.length === 64 && field.aad_sha256?.length === 64 && field.ciphertext_sha256?.length === 64), "a secure-envelope field lacks cryptographic commitment evidence");
} else if (expectedProtectionProvider === "tcrypt") {
  requireGate(fieldProofs.every((field) => field.mask_result_sha256?.length === 64 && field.unmask_result_sha256?.length === 64), "a TCrypt transaction result lacks its commitment");
}
requireGate(handoffs.every((handoff) => handoff.evidence.external_receipt_id && (
  handoff.evidence.verification_status.includes("persisted")
  || handoff.evidence.verification_status.includes("finalized")
)), "an agent handoff lacks its finalized Auditor receipt");
requireGate(handoffs.every((handoff) => handoff.evidence.receipt_location !== null), "an auditor receipt lacks its storage location");

const durableLedger = await json(`/api/applications/${proofApplicationId}/agent-communications`);
requireGate(durableLedger.execution_mode === "weilliptic", "Weilliptic execution mode did not survive a repository reload");
requireGate(durableLedger.communications.every((handoff, index) => (
  handoff.evidence.external_receipt_id === handoffs[index].evidence.external_receipt_id
  && handoff.payload.protected_payload_commitment_sha256 === handoffs[index].payload.protected_payload_commitment_sha256
  && handoff.payload.protection_evidence.length === handoffs[index].payload.protection_evidence.length
)), "persisted proof differs from the live Weilliptic response");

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
requireGate(statusAfter.runtime.handoff_protection.live_verified === true, "handoff-protection status did not become live verified");
requireGate(statusAfter.runtime.cerebrum.live_verified === true, "Cerebrum status did not become live verified");

console.log(JSON.stringify({
  result: "PASS",
  application: applicationId,
  proof_application: proofApplicationId,
  receipt: {
    receipt_id: receipt.receipt_id,
    chain_receipt_id: proof.chain_receipt_id,
    receipt_location: proof.receipt_location,
    block: proof.block_height,
    batch: proof.batch_id,
    transaction_index: proof.transaction_index,
  },
  handoff_protection: {
    provider: expectedProtectionProvider,
    method: handoffs[0]?.payload.protection_method,
    key_reference: handoffs[0]?.payload.key_reference,
    handoffs: handoffs.length,
    protected_fields: fieldProofs.length,
    recipient_boundary_checks: fieldProofs.length,
    auditor_receipts: handoffs.length,
    durable_reload_verified: true,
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
