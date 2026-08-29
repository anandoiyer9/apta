"use client";

import { useEffect, useMemo, useState } from "react";

type ApiStatus = "checking" | "connected" | "offline";
type DeploymentMode = "baseline" | "weilliptic";

type CommunicationAgent = {
  code: string;
  display_name: string;
  responsibility: string;
  implementation_kind: string;
};

type AgentCommunication = {
  handoff_id: string;
  sequence_number: number;
  purpose: string;
  transport: string;
  sent_at: string;
  acknowledged_at: string | null;
  from: CommunicationAgent;
  to: CommunicationAgent;
  payload: {
    mode: string;
    safe_view: Record<string, unknown>;
    payload_commitment_sha256: string;
    contains_restricted_fields: boolean;
    envelope_id: string | null;
    protection_provider: string;
    protection_method: string | null;
    key_reference: string | null;
    protected_fields: string[];
    protected_payload_commitment_sha256: string | null;
    recipient_ref: string;
    roundtrip_verified: boolean | null;
    platform_contract_id: string | null;
    protection_evidence: {
      field: string;
      reference_commitment: string;
      location: number;
      roundtrip_verified: boolean;
      mask_block_height: number;
      mask_batch_id: string;
      mask_result_sha256: string;
      unmask_block_height: number;
      unmask_batch_id: string;
      unmask_result_sha256: string;
      algorithm: string | null;
      key_id: string | null;
      nonce_sha256: string | null;
      aad_sha256: string | null;
      ciphertext_sha256: string | null;
    }[];
  };
  evidence: {
    record_id: string;
    event_type: string;
    actor_ref: string;
    record_type: string;
    custody_model: string;
    created_at: string;
    payload_sha256: string;
    previous_record_sha256: string | null;
    external_receipt_id: string | null;
    receipt_location: number | null;
    signature_algorithm: string | null;
    block_height: number | null;
    batch_id: string | null;
    verification_status: string;
  };
};

type AgentCommunicationLedger = {
  application_id: string;
  loan_number: string;
  workflow_id: string;
  proof_context: {
    workflow_version: string;
    policy_version: string;
    evidence_manifest_sha256: string;
  };
  execution_mode: string;
  generated_at: string;
  source: {
    projection: string;
    handoff_relation: string;
    protection_relation: string;
    evidence_relation: string;
  };
  communications: AgentCommunication[];
};

export type AgentCommunicationProofSummary = {
  communicationCount: number;
  externalReceiptCount: number;
  proofPersisted: boolean;
  challengePayload: Record<string, unknown> | null;
  committedPayloadSha256: string | null;
  externalReceiptId: string | null;
  receiptLocation: number | null;
};

function formatTime(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.valueOf())) return value;
  return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function shortHash(value: string | null) {
  if (!value) return "—";
  if (value.length < 24) return value;
  return `${value.slice(0, 12)}…${value.slice(-10)}`;
}

function label(value: string) {
  return value.replaceAll("_", " ");
}

export function AgentCommunicationLedgerView({
  applicationId,
  loanNumber,
  apiStatus,
  deploymentMode,
  onProofComplete,
  onLedgerState,
}: {
  applicationId: string;
  loanNumber: string;
  apiStatus: ApiStatus;
  deploymentMode: DeploymentMode;
  onProofComplete?: () => void | Promise<void>;
  onLedgerState?: (summary: AgentCommunicationProofSummary) => void;
}) {
  const [ledger, setLedger] = useState<AgentCommunicationLedger | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [proofError, setProofError] = useState("");
  const [proving, setProving] = useState(false);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? (deploymentMode === "weilliptic" ? "http://127.0.0.1:8311" : "http://127.0.0.1:8310");
  const proofPersisted = ledger?.execution_mode === "weilliptic"
    && ledger.communications.length > 0
    && ledger.communications.every((communication) => (
      communication.payload.protection_provider !== "none"
      && communication.payload.roundtrip_verified === true
      && Boolean(communication.evidence.external_receipt_id)
      && (
        communication.evidence.verification_status.includes("persisted")
        || communication.evidence.verification_status.includes("finalized")
      )
    ));

  useEffect(() => {
    if (!ledger) return;
    const challengeCommunication = ledger.communications[0] ?? null;
    onLedgerState?.({
      communicationCount: ledger.communications.length,
      externalReceiptCount: ledger.communications.filter((communication) => communication.evidence.external_receipt_id).length,
      proofPersisted,
      challengePayload: challengeCommunication?.payload.safe_view ?? null,
      committedPayloadSha256: challengeCommunication?.payload.protected_payload_commitment_sha256
        ?? challengeCommunication?.payload.payload_commitment_sha256
        ?? null,
      externalReceiptId: challengeCommunication?.evidence.external_receipt_id ?? null,
      receiptLocation: challengeCommunication?.evidence.receipt_location ?? null,
    });
  }, [ledger, onLedgerState, proofPersisted]);

  useEffect(() => {
    const controller = new AbortController();
    fetch(`${base}/api/applications/${applicationId}/agent-communications`, { signal: controller.signal })
      .then(async (response) => {
        const body = await response.json();
        if (!response.ok) throw new Error(body?.error?.message ?? "Unable to load agent communications.");
        const next = body as AgentCommunicationLedger;
        setLedger(next);
        setExpanded(new Set(next.communications.map((communication) => communication.handoff_id)));
      })
      .catch((reason) => {
        if (reason instanceof DOMException && reason.name === "AbortError") return;
        setError(reason instanceof Error ? reason.message : "Unable to load agent communications.");
      })
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [applicationId, base]);

  const metrics = useMemo(() => {
    const communications = ledger?.communications ?? [];
    return {
      restricted: communications.filter((item) => item.payload.contains_restricted_fields).length,
      protected: communications.filter((item) => item.payload.protection_provider !== "none").length,
      receipts: communications.filter((item) => item.evidence.external_receipt_id).length,
    };
  }, [ledger]);

  const toggle = (id: string) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const proveCommunications = async () => {
    if (proving) return;
    setProving(true);
    setProofError("");
    try {
      const response = await fetch(`${base}/api/applications/${applicationId}/agent-communications`, { method: "POST" });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Weilliptic proof execution failed.");
      const next = body as AgentCommunicationLedger;
      setLedger(next);
      setExpanded(new Set(next.communications.map((communication) => communication.handoff_id)));
      await onProofComplete?.();
    } catch (reason) {
      setProofError(reason instanceof Error ? reason.message : "Weilliptic proof execution failed.");
    } finally {
      setProving(false);
    }
  };
  return (
    <section className={`panel communication-ledger-panel ledger-mode-${deploymentMode}`}>
      <div className="communication-ledger-heading">
        <div>
          <span>LIVE WORKFLOW PROJECTION · {loanNumber}</span>
          <h2>Agent communication ledger</h2>
          <p>Each block is assembled from the Rust API&apos;s persisted handoff and evidence records.</p>
        </div>
        <div className="ledger-heading-actions">
          <span className={`ledger-live-state ledger-live-${loading ? "loading" : error || proofError ? "error" : "ready"}`}>
            <i />{loading ? "Reading records" : error ? "Source unavailable" : proofPersisted ? "Live proof returned" : "Live records"}
          </span>
          {deploymentMode === "weilliptic" && (
            <button className="ledger-proof-button" type="button" disabled={loading || Boolean(error) || proving || proofPersisted} onClick={() => void proveCommunications()}>
              {proving ? "Encryption + receipts executing…" : proofPersisted ? "Protected evidence persisted" : "Protect + receipt every handoff"}
            </button>
          )}
        </div>
      </div>

      {ledger && (
        <div className="ledger-metrics">
          <div><small>Recorded handoffs</small><strong>{ledger.communications.length}</strong><span>{ledger.workflow_id}</span></div>
          <div><small>Restricted-data hops</small><strong>{metrics.restricted}</strong><span>Purpose-scoped agent tasks</span></div>
          <div><small>Encrypted envelopes</small><strong>{metrics.protected}</strong><span>{metrics.protected ? "Payload protection recorded" : "Transport controls only"}</span></div>
          <div><small>External receipts</small><strong>{metrics.receipts}</strong><span>{metrics.receipts ? "Auditor-issued persisted evidence" : "Institution-custodied logs"}</span></div>
        </div>
      )}

      {loading && <div className="ledger-loading"><span /><span /><span /></div>}
      {!loading && error && (
        <div className="ledger-error">
          <strong>Agent records are not available from the Rust API.</strong>
          <p>{error}</p>
          <small>API status: {apiStatus}. Start Apta with PostgreSQL to display the persisted workflow ledger.</small>
        </div>
      )}
      {!loading && proofError && (
        <div className="ledger-error">
          <strong>Live Weilliptic evidence did not complete.</strong>
          <p>{proofError}</p>
          <small>No protected payload or receipt is claimed for an incomplete run.</small>
        </div>
      )}

      {ledger && !loading && !error && (
        <>
          <div className="communication-chain" aria-label="Recorded agent-to-agent communications">
            {ledger.communications.map((communication, index) => {
              const isExpanded = expanded.has(communication.handoff_id);
              const protectedHandoff = communication.payload.protection_provider !== "none";
              const protectedByTcrypt = communication.payload.protection_provider === "tcrypt";
              const secureEnvelope = communication.payload.protection_provider === "apta_secure_envelope";
              const hasReceipt = Boolean(communication.evidence.external_receipt_id);
              const receiptVerified = hasReceipt && (
                communication.evidence.verification_status.includes("persisted")
                || communication.evidence.verification_status.includes("finalized")
              );
              return (
                <article className={`communication-block ${protectedHandoff ? "communication-protected" : "communication-conventional"}`} key={communication.handoff_id}>
                  <div className="communication-step-rail">
                    <span>{String(communication.sequence_number).padStart(2, "0")}</span>
                    {index < ledger.communications.length - 1 && <i />}
                  </div>
                  <div className="communication-card">
                    <header>
                      <div>
                        <span className="communication-purpose-code">{label(communication.evidence.event_type)}</span>
                        <h3>{communication.purpose}</h3>
                      </div>
                      <div className="communication-card-badges">
                        <span>{label(communication.transport)}</span>
                        <span>{formatTime(communication.sent_at)}</span>
                      </div>
                    </header>

                    <div className="agent-route">
                      <div className="agent-endpoint">
                        <small>SENDER</small>
                        <strong>{communication.from.display_name}</strong>
                        <code>{communication.from.code}</code>
                        <span>{label(communication.from.implementation_kind)}</span>
                      </div>
                      <div className="route-arrow"><span>handoff</span><b>→</b><small>{communication.acknowledged_at ? "acknowledged" : "pending"}</small></div>
                      <div className="agent-endpoint">
                        <small>RECIPIENT</small>
                        <strong>{communication.to.display_name}</strong>
                        <code>{communication.to.code}</code>
                        <span>{label(communication.to.implementation_kind)}</span>
                      </div>
                    </div>

                    <div className="communication-evidence-grid">
                      <section className="payload-evidence">
                        <div className="evidence-box-title">
                          <div><small>DATA IN FLIGHT</small><strong>{protectedByTcrypt ? "TCrypt-protected payload" : secureEnvelope ? "Bank-controlled encrypted envelope" : "Readable task payload"}</strong></div>
                          <span className={protectedHandoff ? "evidence-good" : "evidence-warn"}>{protectedHandoff ? "PROTECTED" : "CONVENTIONAL"}</span>
                        </div>
                        <pre>{JSON.stringify(communication.payload.safe_view, null, 2)}</pre>
                        <p>{protectedHandoff ? "Routing infrastructure handles ciphertext; decryption is limited to the authorized recipient edge. The ciphertext commitment is bound into the Weilliptic action receipt." : "TLS protects the connection. The authorized service receives this synthetic restricted payload in readable form."}</p>
                      </section>

                      <section className="record-evidence">
                        <div className="evidence-box-title">
                          <div><small>ACTION EVIDENCE</small><strong>{hasReceipt ? "Weilliptic receipt" : "Application log record"}</strong></div>
                          <span className={receiptVerified ? "evidence-good" : "evidence-neutral"}>{receiptVerified ? "PERSISTED" : hasReceipt ? "UNVERIFIED" : "MUTABLE"}</span>
                        </div>
                        <dl>
                          <div><dt>{hasReceipt ? "Receipt ID" : "Log record"}</dt><dd>{communication.evidence.external_receipt_id ?? communication.evidence.record_id}</dd></div>
                          <div><dt>Custody</dt><dd>{label(communication.evidence.custody_model)}</dd></div>
                          <div><dt>Payload hash</dt><dd>{shortHash(communication.evidence.payload_sha256)}</dd></div>
                          {hasReceipt && <div><dt>Auditor storage</dt><dd>{communication.evidence.receipt_location !== null ? `Location ${communication.evidence.receipt_location}` : "Persisted"}</dd></div>}
                          {hasReceipt && <div><dt>Chain position</dt><dd>{communication.evidence.block_height ? `Block ${communication.evidence.block_height}` : "Finalization recorded"}{communication.evidence.batch_id ? ` · ${communication.evidence.batch_id}` : ""}</dd></div>}
                        </dl>
                        <p>{hasReceipt ? "The Weilliptic Auditor receipt binds this action to its actor and protected-payload commitment; its ID and storage location come from the live platform response." : "This record supports observability and replay, but remains under the institution&apos;s administrative custody."}</p>
                      </section>
                    </div>

                    <button className="communication-detail-toggle" type="button" aria-expanded={isExpanded} onClick={() => toggle(communication.handoff_id)}>
                      <span>{isExpanded ? "Hide technical evidence" : "Show technical evidence"}</span><b>{isExpanded ? "−" : "+"}</b>
                    </button>
                    {isExpanded && (
                      <div className="communication-technical">
                        <div><small>Handoff ID</small><code>{communication.handoff_id}</code></div>
                        <div><small>Payload mode</small><code>{communication.payload.mode}</code></div>
                        <div><small>Payload commitment</small><code>{communication.payload.payload_commitment_sha256}</code></div>
                        <div><small>Previous record</small><code>{communication.evidence.previous_record_sha256 ?? "No independently enforced link"}</code></div>
                        <div><small>Protection provider</small><code>{communication.payload.protection_provider}{communication.payload.envelope_id ? ` · ${communication.payload.envelope_id}` : ""}</code></div>
                        {communication.payload.protection_method && <div><small>Protection method</small><code>{communication.payload.protection_method}</code></div>}
                        {communication.payload.key_reference && <div><small>Non-secret key reference</small><code>{communication.payload.key_reference}</code></div>}
                        <div><small>Verification</small><code>{label(communication.evidence.verification_status)}</code></div>
                        {communication.payload.protected_fields.length > 0 && <div><small>Protected fields</small><code>{communication.payload.protected_fields.join(", ")}</code></div>}
                        {communication.payload.platform_contract_id && <div><small>TCrypt contract</small><code>{communication.payload.platform_contract_id}</code></div>}
                        {communication.evidence.signature_algorithm && <div><small>Signature</small><code>{communication.evidence.signature_algorithm}</code></div>}
                        {communication.payload.protection_evidence.map((field) => <div className="tcrypt-field-proof" key={`${communication.handoff_id}-${field.field}`}><small>{protectedByTcrypt ? "TCrypt" : "Secure envelope"} · {field.field}</small><code>ref {shortHash(field.reference_commitment)} · {field.algorithm ?? communication.payload.protection_method ?? "protected"}</code>{protectedByTcrypt ? <><code>mask block {field.mask_block_height} / {field.mask_batch_id} · {shortHash(field.mask_result_sha256)}</code><code>unmask block {field.unmask_block_height} / {field.unmask_batch_id} · {shortHash(field.unmask_result_sha256)}</code></> : <><code>ciphertext {shortHash(field.ciphertext_sha256)} · nonce {shortHash(field.nonce_sha256)}</code><code>AAD {shortHash(field.aad_sha256)} · recipient boundary {field.roundtrip_verified ? "verified" : "failed"}</code></>}</div>)}
                      </div>
                    )}
                  </div>
                </article>
              );
            })}
          </div>
          <footer className="ledger-provenance">
            <div><small>Workflow version</small><code>{ledger.proof_context.workflow_version}</code></div>
            <div><small>Policy version</small><code>{ledger.proof_context.policy_version}</code></div>
            <div><small>Evidence manifest</small><code>{shortHash(ledger.proof_context.evidence_manifest_sha256)}</code></div>
            <div><small>Projection</small><code>{ledger.source.projection}</code></div>
            <div><small>Handoffs</small><code>{ledger.source.handoff_relation}</code></div>
            <div><small>Protection</small><code>{ledger.source.protection_relation}</code></div>
            <div><small>Evidence</small><code>{ledger.source.evidence_relation}</code></div>
          </footer>
        </>
      )}
    </section>
  );
}
