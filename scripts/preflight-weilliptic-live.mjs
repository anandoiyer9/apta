#!/usr/bin/env node

const base = process.env.APTA_WEILLIPTIC_API_BASE ?? "http://127.0.0.1:8311";
const applicationId = process.env.APTA_DEMO_APPLICATION_ID ?? "app_demo_001";

function requireGate(condition, message) {
  if (!condition) throw new Error(`PREFLIGHT FAILED: ${message}`);
}

async function json(path, init) {
  const response = await fetch(`${base}${path}`, init);
  if (!response.ok) {
    throw new Error(`PREFLIGHT FAILED: ${path} returned HTTP ${response.status}: ${await response.text()}`);
  }
  return response.json();
}

const status = await json("/api/weilliptic/status");
requireGate(status.sandbox_fallback === false, "sandbox fallback must be disabled");
for (const capability of ["receipts", "cerebrum", "tcrypt"]) {
  requireGate(status[capability]?.state === "configured", `${capability} is not configured`);
}

const run = await json(`/api/applications/${applicationId}/weilliptic/run`, { method: "POST" });
const proof = run.proof;
const receipts = proof.audit_submissions;
const handoffs = proof.tcrypt_handoffs;
const fields = handoffs.flatMap((handoff) => handoff.field_protections);
const pending = proof.cerebrum_transitions.at(-1);

requireGate(proof.failures.length === 0, `workflow proof contains ${proof.failures.length} exception(s)`);
requireGate(handoffs.length === 4, `expected 4 TCrypt handoffs, got ${handoffs.length}`);
requireGate(fields.length === 10, `expected 10 TCrypt-protected fields, got ${fields.length}`);
requireGate(fields.every((field) => field.roundtrip_verified), "a TCrypt mask/unmask round trip failed");
requireGate(handoffs.every((handoff) => {
  const payload = JSON.parse(handoff.protected_json);
  return handoff.field_protections.every((field) => String(payload[field.field]) === field.tokenized_value);
}), "a protected handoff does not contain the returned TCrypt token");
requireGate(receipts.length >= 9, `expected at least 9 receipts, got ${receipts.length}`);
requireGate(receipts.every((receipt) => receipt.chain.status === "Finalized" && receipt.chain.block_height > 0), "a receipt lacks finalized chain evidence");
requireGate(receipts.every((receipt, index) => index === 0
  ? receipt.previous_receipt_sha256 === null
  : receipt.previous_receipt_sha256 === receipts[index - 1].receipt_sha256), "receipt predecessor chain is invalid");
requireGate(pending?.status === "Pending", "Cerebrum did not pause at human authority");
requireGate((pending.flow_registry_chain?.block_height ?? 0) > 0, "Cerebrum pending context lacks FlowRegistry transaction evidence");

const approval = run.application.approvals.find((item) => item.status === "pending" && item.decision_version === run.application.decision.decision_version);
requireGate(Boolean(approval), "no current pending approval was returned");

const decided = await json(`/api/applications/${applicationId}/weilliptic/approvals`, {
  method: "POST",
  headers: { "content-type": "application/json" },
  body: JSON.stringify({
    approval_id: approval.id,
    action: "approve",
    reviewer_id: "reviewer_robert_ellis",
    reviewer_name: "Robert Ellis",
    reviewer_role: "underwriter",
    comment: "Preflight: reviewed pinned evidence, calculations, current AUS findings, conditions, and unresolved warnings.",
    expected_decision_version: approval.decision_version,
  }),
});

const finalProof = decided.proof;
const completed = finalProof.cerebrum_transitions.at(-1);
const lastReceipt = finalProof.audit_submissions.at(-1);
const priorReceipt = finalProof.audit_submissions.at(-2);
requireGate(finalProof.failures.length === 0, `approval proof contains ${finalProof.failures.length} exception(s)`);
requireGate(completed?.status === "Done", "Cerebrum did not resume to Done");
requireGate((completed.context_attachment_chain?.block_height ?? 0) > 0, "human context attachment lacks transaction evidence");
requireGate((completed.flow_registry_chain?.block_height ?? 0) > 0, "completed flow lacks FlowRegistry deletion evidence");
requireGate(lastReceipt?.chain.status === "Finalized" && lastReceipt.chain.block_height > 0, "human decision receipt was not finalized");
requireGate(lastReceipt.previous_receipt_sha256 === priorReceipt.receipt_sha256, "human decision receipt is not linked to its predecessor");

console.log(JSON.stringify({
  result: "PASS",
  application: applicationId,
  tcrypt: { handoffs: handoffs.length, protected_fields: fields.length, roundtrips_verified: fields.length },
  receipts: { count: finalProof.audit_submissions.length, final_block: lastReceipt.chain.block_height },
  cerebrum: {
    paused: pending.status,
    pending_context_block: pending.flow_registry_chain.block_height,
    resumed: completed.status,
    human_context_block: completed.context_attachment_chain.block_height,
    completed_context_block: completed.flow_registry_chain.block_height,
  },
  next: "Restart the API before recording so the synthetic application returns to its initial pending state.",
}, null, 2));
