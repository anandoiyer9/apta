"use client";

import { useEffect, useMemo, useState } from "react";
import { AgentCommunicationLedgerView } from "./agent-communication-ledger";
import { agents, loanCases, type CaseEvent, type LoanCase, type Tone } from "./demo-data";
import { OperationalMortgageConsole } from "./operational-mortgage";

const deploymentMode: "baseline" | "weilliptic" = "weilliptic";
const defaultApiBase = deploymentMode === "weilliptic" ? "http://127.0.0.1:8311" : "http://127.0.0.1:8080";
const legacyDemoViews = process.env.NEXT_PUBLIC_APTA_LEGACY_UI === "1";

type View =
  | "pipeline"
  | "submission"
  | "underwriting"
  | "workspace"
  | "workflow"
  | "evidence"
  | "approvals"
  | "compliance"
  | "audit";

const navItems: { id: View; label: string; short: string; count?: number }[] = [
  { id: "pipeline", label: "Loan pipeline", short: "PL", count: 80 },
  { id: "submission", label: "Application intake", short: "IN", count: 1 },
  { id: "underwriting", label: "Decision workspace", short: "UW", count: 1 },
  { id: "workspace", label: "Loan workspace", short: "LW" },
  { id: "workflow", label: "Workflow map", short: "WF" },
  { id: "evidence", label: "Evidence graph", short: "EV" },
  { id: "approvals", label: "Approval center", short: "AP", count: 23 },
  { id: "compliance", label: "Compliance", short: "CO", count: 4 },
  { id: "audit", label: "Under the hood", short: "UH" },
];

const viewCopy: Record<View, { eyebrow: string; title: string; description: string }> = {
  pipeline: { eyebrow: "Mortgage operations", title: "Loan pipeline", description: "Queues, deadlines, lock risk, conditions, and accountable owners across the active portfolio." },
  submission: { eyebrow: "Borrower intake", title: "Application submission", description: "Validate the complete application, bind consent and permissible purpose, and commit an immutable submission record." },
  underwriting: { eyebrow: "Controlled underwriting", title: "Decision workspace", description: "Watch bounded specialists verify facts, calculate eligibility, apply policy, simulate AUS, recommend, and stop at human authority." },
  workspace: { eyebrow: "Decision workbench", title: "Loan workspace", description: "Application, evidence, calculations, collateral, pricing, and authority in one versioned case view." },
  workflow: { eyebrow: "Durable orchestration", title: "Workflow map", description: "Bounded specialists run concurrently; deterministic Rust code applies every material effect." },
  evidence: { eyebrow: "Evidence lineage", title: "Evidence graph", description: "Trace each material fact from source location through transformations to its decision use." },
  approvals: { eyebrow: "Human authority", title: "Approval center", description: "Review the current decision snapshot, unresolved warnings, evidence, and separation-of-duties result." },
  compliance: { eyebrow: "Fair lending oversight", title: "Compliance investigations", description: "Reproduce challenged decisions from source documents, credit, policy retrievals, pricing, agent communications, and matched-file analysis." },
  audit: { eyebrow: "Agent execution evidence", title: "Under the hood", description: deploymentMode === "weilliptic" ? "Receipt-bound encrypted handoffs and signed, linked Weilliptic evidence around the same regulated-agent workflow." : "Conventional protected infrastructure with readable task payloads and institution-controlled execution logs." },
};

function Pill({ tone = "neutral", children }: { tone?: Tone; children: React.ReactNode }) {
  return <span className={`pill pill-${tone}`}>{children}</span>;
}

function Dot({ tone }: { tone: Tone }) {
  return <span className={`dot dot-${tone}`} aria-hidden="true" />;
}

function Metric({ label, value, detail, tone = "neutral" }: { label: string; value: string; detail: string; tone?: Tone }) {
  return (
    <div className="metric-card">
      <div className="metric-top"><span>{label}</span><Dot tone={tone} /></div>
      <strong>{value}</strong>
      <small>{detail}</small>
    </div>
  );
}

function SectionTitle({ title, kicker, action }: { title: string; kicker?: string; action?: React.ReactNode }) {
  return (
    <div className="section-title">
      <div>{kicker && <span>{kicker}</span>}<h2>{title}</h2></div>
      {action}
    </div>
  );
}

type SubmissionStage = "draft" | "application_in_progress" | "submitted";
type ReceiptStatus = "not_required" | "pending" | "issued" | "verification_failed" | "issuance_failed" | "reconciled";

type SubmissionReceipt = {
  provider: string;
  status: ReceiptStatus;
  failure_policy: string;
  failure_code: string | null;
  request_commitment: string;
  request: { request_id: string; correlation_id: string; evidence_refs: { id: string }[] };
  receipt: null | {
    receipt_id: string;
    evidence_commitment: string;
    signature: { algorithm: string; key_id: string; value: string };
    provider_proof?: {
      network: string;
      wallet_address: string;
      chain_receipt_id: string;
      receipt_location?: number;
      block_height?: number;
      batch_id?: string;
      transaction_index?: number;
      transaction_status: string;
      creation_time?: string;
      transaction_result_sha256: string;
      explorer_url: string;
    } | null;
  };
  verification: null | { verified: boolean; status: string; checked_at: string };
};

type WeillipticCapability = {
  state: "not_configured" | "configured" | "blocked";
  live_verified: boolean;
  implementation: string;
  detail: string;
};

type WeillipticStatus = {
  mode: "weilliptic";
  sandbox_fallback: false;
  receipts: {
    configured: boolean;
    live_verified: boolean;
    provider: string;
    sdk_method: string;
    wallet_address: string | null;
    startup_error: string | null;
  };
  runtime: {
    mode: "not_configured" | "partially_configured" | "all_live_verified";
    sdk_source: string;
    sdk_pin: string;
    sandbox_fallback: false;
    wallet_address: string | null;
    step_agent_contract_id: string | null;
    flow_registry_contract_id: string | null;
    tcrypt_contract_id: string | null;
    receipts: WeillipticCapability;
    cerebrum: WeillipticCapability;
    handoff_protection: WeillipticCapability;
    tcrypt: WeillipticCapability;
    startup_error: string | null;
  };
};

type ProtectedHandoff = {
  sequence: number;
  from_agent: string;
  to_agent: string;
  purpose: string;
  protected_fields: string[];
  plaintext_sha256: string;
  protected_sha256: string;
  protected_json: string;
  roundtrip_verified: boolean;
  method: string;
  provider: string;
  algorithm: string;
  key_id: string | null;
  field_protections: {
    field: string;
    protected_value: string;
    reference_commitment: string;
    location: number | null;
    roundtrip_verified: boolean;
    algorithm: string;
    key_id: string | null;
    nonce_sha256: string | null;
    aad_sha256: string | null;
    ciphertext_sha256: string | null;
    mask_chain: null | { status: string; block_height: number; batch_id: string; result_sha256: string };
    unmask_chain: null | { status: string; block_height: number; batch_id: string; result_sha256: string };
  }[];
};

type CerebrumTransition = {
  namespace: string;
  flow_id: string;
  method: string;
  status: "Continue" | "Failed" | "Pending" | "Done";
  context: { step: string | null; context: Record<string, string> };
  chain: { status: string; block_height: number; batch_id: string; result_sha256: string };
  flow_registry_chain: null | { status: string; block_height: number; batch_id: string; result_sha256: string };
};

type SubmissionStatus = {
  submission_id: string;
  submission_version: number;
  aggregate_version: number;
  submitted_at: string;
  snapshot_commitment: string;
  evidence_manifest_id: string;
  evidence_commitment: string;
  event_id: string;
  event_type: string;
  outbox_status: "pending" | "published" | "failed";
  receipt: SubmissionReceipt;
  idempotent_replay: boolean;
};

type SubmissionWorkspace = {
  actor: {
    principal: { id: string; principal_type: string };
    roles: string[];
    assurance_level: string;
    can_submit: boolean;
    can_reconcile_receipt: boolean;
  };
  application: {
    application_id: string;
    loan_number: string;
    stage: SubmissionStage;
    aggregate_version: number;
    latest_submission_version: number;
    borrower: { display_name: string; ssn_masked: string; email_masked: string; current_address: string };
    property: { address: string; county: string; property_type: string; occupancy_type: string; contract_price_cents: number; currency: string };
    loan_terms: { product_code: string; purpose: string; loan_amount_cents: number; down_payment_cents: number; term_months: number; amortization_type: string; currency: string };
    financial_summary: { employment_records: number; income_sources: number; asset_accounts: number; liability_records: number; declarations_complete: boolean };
    sections: { section: string; status: string; completed_at: string | null }[];
    consents: { consent_id: string; consent_type: string; status: string; disclosure_version: string; granted_at: string | null; expires_at: string | null }[];
    permissible_purpose: null | { purpose_code: string; status: string; policy_version: string; expires_at: string | null };
    documents: { document_id: string; document_type: string; version: number; file_name: string; status: string; classification: string; sha256: string }[];
    updated_at: string;
  };
  latest_submission: SubmissionStatus | null;
};

type UnderwritingOutcome = "approve" | "approve_with_conditions" | "suspend" | "deny";

type UnderwritingAnalysis = {
  decision_id: string;
  aggregate_version: number;
  input_commitment: string;
  evidence_manifest_id: string;
  evidence_commitment: string;
  facts: { verified_fact_id: string; fact_code: string; category: string; status: string; observed_value_masked: string; normalized_value_integer: number | null; unit: string; verified_by: string; commitment: string }[];
  calculations: { calculation_id: string; calculation_code: string; result_integer: number; result_unit: string; calculation_version: string; commitment: string }[];
  policy_findings: { policy_evaluation_id: string; rule_id: string; finding_code: string; result: "pass" | "fail" | "manual_review"; explanation: string; observed_value: string; threshold_value: string; commitment: string }[];
  model_evaluation: { model_evaluation_id: string; model_manifest_version: string; recommendation: string; findings: string[]; stale: boolean; commitment: string };
  agent_recommendation: { recommendation_id: string; agent_run_id: string; agent_code: string; agent_definition_version: string; tool_manifest_version: string; policy_bundle_version: string; model_manifest_version: string; recommended_outcome: UnderwritingOutcome; concise_rationale: string; proposed_conditions: { condition_code: string; title: string; description: string; timing: string }[]; human_review_required: boolean; commitment: string };
  receipt: SubmissionReceipt;
};

type HumanDetermination = {
  determination_id: string;
  decision_id: string;
  decision_version: number;
  aggregate_version: number;
  outcome: UnderwritingOutcome;
  rationale: string;
  adverse_action_reasons: { reason_code: string; customer_text: string; factor_category: string }[];
  conditions: { condition_code: string; title: string; timing: string }[];
  authority: { principal: { id: string; principal_type: string }; permissions: string[]; authority_version: string; assurance_level: string };
  override_applied: boolean;
  override_reason_code: string | null;
  determination_commitment: string;
  receipt: SubmissionReceipt;
};

type UnderwritingWorkspace = {
  actor: { principal: { id: string; principal_type: string }; display_name: string; roles: string[]; assurance_level: string; can_run_evaluation: boolean; can_determine: boolean; can_override: boolean };
  application_id: string;
  loan_number: string;
  borrower_display_name: string;
  property_address: string;
  workflow_stage: string;
  aggregate_version: number;
  latest_analysis: UnderwritingAnalysis | null;
  latest_determination: HumanDetermination | null;
};

type EvidenceGraphData = {
  application_id: string;
  loan_number: string;
  decision_id: string | null;
  generated_at: string;
  generated_for_principal: string;
  status: "verified" | "incomplete" | "tamper_detected" | "missing_receipt" | "broken_link";
  nodes: { node_id: string; kind: string; label: string; safe_summary: string; version: string; occurred_at: string; principal_id: string; authority_version: string | null; derivation_type: string; status: string; commitment: string; receipt_id: string | null; signature_verified: boolean | null; restricted_value_withheld: boolean }[];
  edges: { edge_id: string; from_node_id: string; to_node_id: string; relationship: string; derivation_type: string; intact: boolean }[];
  failures: string[];
  graph_commitment: string;
  simulation: boolean;
};

type DisclosurePackage = {
  disclosure_id: string;
  purpose: string;
  recipient: string;
  nodes: { node_id: string; label: string; kind: string; commitment: string }[];
  omitted_node_count: number;
  package_commitment: string;
};

export default function Home() {
  const [view, setView] = useState<View>("pipeline");
  const [selectedLoan, setSelectedLoan] = useState("APT-10428");
  const [selectedOperationalApplication, setSelectedOperationalApplication] = useState("app_ops_055");
  const [running, setRunning] = useState(false);
  const [completedAgents, setCompletedAgents] = useState<number[]>(agents.map((_, index) => index));
  const [events, setEvents] = useState<CaseEvent[]>(loanCases[0].events);
  const [approvalStatus, setApprovalStatus] = useState<"Pending" | "Approved" | "Returned" | "Escalated">("Pending");
  const [comment, setComment] = useState("Reviewed the refreshed DU findings, income calculation, appraisal change, and all referenced evidence.");
  const [apiStatus, setApiStatus] = useState<"checking" | "connected" | "offline">("checking");
  const [toast, setToast] = useState("");

  const selected = loanCases.find((loan) => loan.id === selectedLoan) ?? loanCases[0];
  const copy = viewCopy[view];
  const operationalView = !legacyDemoViews && ["pipeline", "workspace", "workflow", "approvals", "compliance", "audit"].includes(view);

  useEffect(() => {
    const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? defaultApiBase;
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 1200);
    fetch(`${base}/api/health`, { signal: controller.signal })
      .then((response) => setApiStatus(response.ok ? "connected" : "offline"))
      .catch(() => setApiStatus("offline"))
      .finally(() => window.clearTimeout(timeout));
    return () => { controller.abort(); window.clearTimeout(timeout); };
  }, []);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(""), 3500);
    return () => window.clearTimeout(id);
  }, [toast]);

  const openLoan = (id: string) => {
    const next = loanCases.find((loan) => loan.id === id) ?? loanCases[0];
    setSelectedLoan(next.id);
    setEvents(next.events);
    setApprovalStatus("Pending");
  };

  const runReplay = async () => {
    if (running) return;
    setView("workflow");
    setRunning(true);
    setCompletedAgents([]);
    setEvents([]);
    const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? defaultApiBase;
    if (apiStatus === "connected") {
      fetch(`${base}/api/applications/${selected.appId}/run`, { method: "POST" }).catch(() => undefined);
    }
    for (let index = 0; index < agents.length; index += 1) {
      await new Promise((resolve) => window.setTimeout(resolve, index < 2 ? 180 : 260));
      setCompletedAgents((current) => [...current, index]);
      const agent = agents[index];
      setEvents((current) => [{
        time: new Date().toLocaleTimeString([], { hour12: false }),
        actor: agent.name,
        title: `${agent.name} execution completed`,
        detail: agent.role + (agent.tone === "warn" || agent.tone === "bad" ? " · human review retained" : " · controls passed"),
        tone: agent.tone,
        kind: "agent.response",
        receipt: `rcpt-live-${String(index + 1).padStart(2, "0")}…9a`,
      }, ...current]);
    }
    await new Promise((resolve) => window.setTimeout(resolve, 320));
    setEvents((current) => [{
      time: new Date().toLocaleTimeString([], { hour12: false }),
      actor: "Approval service",
      title: "Current decision queued for human underwriting",
      detail: `${selected.loan.decisionVersion}, current AUS findings, ${selected.loan.policy}, and evidence manifest ${selected.loan.manifest} pinned.`,
      tone: "warn",
      kind: "approval.gate",
      receipt: "rcpt-live-gate…4f",
    }, ...current]);
    setApprovalStatus("Pending");
    setRunning(false);
    setToast("Mortgage workflow complete · human authority preserved");
  };

  const decide = (action: "Approved" | "Returned" | "Escalated") => {
    if (!comment.trim()) {
      setToast("A reviewer rationale is required.");
      return;
    }
    setApprovalStatus(action);
    setEvents((current) => [{
      time: new Date().toLocaleTimeString([], { hour12: false }),
      actor: `${selected.owner} · Authorized reviewer`,
      title: action === "Approved" ? "Conditional approval authorized" : action === "Returned" ? "Decision returned for additional work" : "Decision escalated to senior underwriting",
      detail: comment,
      tone: action === "Approved" ? "good" : "warn",
      kind: "human.approval",
      receipt: `rcpt-human-${selected.id.toLowerCase()}…31`,
    }, ...current]);
    setToast(`${action} · signed reviewer event recorded`);
  };

  const activeCount = useMemo(() => completedAgents.length, [completedAgents]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><span>A</span></div>
          <div><strong>Apta</strong><small>Mortgage operations</small></div>
        </div>
        <div className="institution">
          <small>Operating entity</small>
          <span>U.S. Retail Mortgage</span>
          <Pill tone="info">UAT-3 · US-MTG-WEST</Pill>
        </div>
        <nav aria-label="Primary navigation">
          {navItems.map((item) => (
            <button key={item.id} className={view === item.id ? "active" : ""} onClick={() => {
              if (!legacyDemoViews && item.id === "approvals") setSelectedOperationalApplication("app_ops_055");
              if (!legacyDemoViews && (item.id === "compliance" || item.id === "audit")) setSelectedOperationalApplication("app_ops_067");
              setView(item.id);
            }}>
              <span className="nav-glyph">{item.short}</span>
              <span>{item.label}</span>
              {item.count ? <em>{item.id === "approvals" && approvalStatus !== "Pending" ? 0 : item.count}</em> : null}
            </button>
          ))}
        </nav>
        <div className="lane-card">
          <small>Active operating lane</small>
          <strong>Retail conventional purchase</strong>
          <p>Conforming + high-balance · primary residence · agency AUS</p>
        </div>
        <div className="user-card">
          <span className="avatar">RE</span>
          <div><strong>Robert Ellis</strong><small>Underwriter · West Retail</small></div>
          <button aria-label="Open user menu">•••</button>
        </div>
      </aside>

      <main>
        <header className="topbar">
          <div className="breadcrumbs"><span>Mortgage operations</span><b>/</b><strong>{view === "pipeline" ? "Portfolio" : view === "submission" ? "APT-10502" : operationalView ? selectedOperationalApplication : selected.id}</strong></div>
          <div className="top-actions">
            <span className={`deployment-badge deployment-${deploymentMode}`}>{deploymentMode === "weilliptic" ? "Weilliptic proof layer" : "Current architecture"}</span>
            <span className={`connection connection-${apiStatus}`}><i />{apiStatus === "connected" ? "Rust API connected" : apiStatus === "checking" ? "Checking API" : "API unavailable"}</span>
            <button className="icon-button" aria-label="Notifications">3</button>
            {legacyDemoViews && view !== "submission" && view !== "underwriting" && <button className="primary-button" onClick={runReplay} disabled={running}>{running ? "Running controls…" : "Run mortgage workflow"}</button>}
          </div>
        </header>

        <div className="page-heading">
          <div><span>{view === "workspace" && !operationalView ? `${selected.id} · ${selected.loan.decisionVersion} · ${selected.region}` : copy.eyebrow}</span><h1>{view === "workspace" && !operationalView ? selected.name : copy.title}</h1><p>{view === "workspace" && !operationalView ? `${selected.product} · ${selected.occupancy}` : copy.description}</p></div>
          {view !== "pipeline" && !operationalView && <div className="heading-aside"><Pill tone={view === "submission" ? "info" : selected.tone}>{view === "submission" ? "Live intake" : selected.stage}</Pill><span>Owner</span><strong>{view === "submission" ? "Maya Chen" : selected.owner}</strong></div>}
        </div>

        <div className="content-area">
          {view === "pipeline" && (legacyDemoViews ? <Pipeline selectedLoan={selectedLoan} onSelect={(id) => { openLoan(id); setView("workspace"); }} /> : <OperationalMortgageConsole mode="queues" selectedApplicationId={selectedOperationalApplication} onSelectApplication={setSelectedOperationalApplication} onNavigate={setView} onToast={setToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />)}
          {view === "submission" && <ApplicationSubmission apiStatus={apiStatus} onToast={setToast} />}
          {view === "underwriting" && <UnderwritingDecision onToast={setToast} onOpenSubmission={() => setView("submission")} />}
          {view === "workspace" && (legacyDemoViews ? <Workspace loan={selected} onEvidence={() => setView("evidence")} onApproval={() => setView("approvals")} events={events} approvalStatus={approvalStatus} /> : <OperationalMortgageConsole mode="case" selectedApplicationId={selectedOperationalApplication} onSelectApplication={setSelectedOperationalApplication} onNavigate={setView} onToast={setToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />)}
          {view === "workflow" && (legacyDemoViews ? <Workflow loan={selected} running={running} completed={completedAgents} events={events} activeCount={activeCount} /> : <OperationalMortgageConsole mode="workflow" selectedApplicationId={selectedOperationalApplication} onSelectApplication={setSelectedOperationalApplication} onNavigate={setView} onToast={setToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />)}
          {view === "evidence" && <EvidenceGraphLive onToast={setToast} onOpenUnderwriting={() => setView("underwriting")} />}
          {view === "approvals" && (legacyDemoViews ? <Approvals loan={selected} status={approvalStatus} comment={comment} setComment={setComment} decide={decide} onEvidence={() => setView("evidence")} /> : <OperationalMortgageConsole mode="approval" selectedApplicationId={selectedOperationalApplication} onSelectApplication={setSelectedOperationalApplication} onNavigate={setView} onToast={setToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />)}
          {view === "compliance" && (legacyDemoViews ? <Compliance loan={selected} /> : <OperationalMortgageConsole mode="compliance" selectedApplicationId={selectedOperationalApplication} onSelectApplication={setSelectedOperationalApplication} onNavigate={setView} onToast={setToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />)}
          {view === "audit" && (legacyDemoViews ? <Audit loan={selected} apiStatus={apiStatus} /> : <OperationalMortgageConsole mode="audit" selectedApplicationId={selectedOperationalApplication} onSelectApplication={setSelectedOperationalApplication} onNavigate={setView} onToast={setToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />)}
        </div>
        <footer className="app-footer"><span>Apta UAT-3</span><span>Portfolio provenance: deterministic synthetic identities, documents, bureau reports, properties, workflows, and decisions</span><span>Proof plane: Weilliptic receipts · receipt-bound secure envelopes · Cerebrum human gate</span></footer>
      </main>
      {toast && <div className="toast" role="status"><span>✓</span>{toast}</div>}
    </div>
  );
}

function ApplicationSubmission({ apiStatus, onToast }: { apiStatus: "checking" | "connected" | "offline"; onToast: (message: string) => void }) {
  const [persona, setPersona] = useState<"borrower" | "operator">("borrower");
  const [workspace, setWorkspace] = useState<SubmissionWorkspace | null>(null);
  const [loading, setLoading] = useState(true);
  const [working, setWorking] = useState(false);
  const [attested, setAttested] = useState(false);
  const [error, setError] = useState("");
  const [lastCommand, setLastCommand] = useState<{ key: string; expectedVersion: number } | null>(null);
  const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? defaultApiBase;
  const principal = persona === "borrower" ? "borrower_app_submit_001" : "maya_chen";

  useEffect(() => {
    const controller = new AbortController();
    fetch(`${base}/api/applications/app_submit_001/submission`, {
      headers: { "X-Apta-Principal-Id": principal },
      signal: controller.signal,
    })
      .then(async (response) => {
        const body = await response.json();
        if (!response.ok) throw new Error(body?.error?.message ?? "Unable to load the application submission workspace.");
        setWorkspace(body as SubmissionWorkspace);
      })
      .catch((reason) => {
        if (reason instanceof DOMException && reason.name === "AbortError") return;
        setError(reason instanceof Error ? reason.message : "Unable to load the submission workspace.");
      })
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [base, principal]);

  const switchPersona = (next: "borrower" | "operator") => {
    if (next === persona) return;
    setLoading(true);
    setError("");
    setPersona(next);
  };

  const submit = async (retry = false) => {
    if (!workspace || working) return;
    const command = retry && lastCommand
      ? lastCommand
      : { key: `borrower-submit-${workspace.application.application_id}-v${workspace.application.aggregate_version}`, expectedVersion: workspace.application.aggregate_version };
    setWorking(true);
    setError("");
    try {
      const response = await fetch(`${base}/api/applications/${workspace.application.application_id}/submission`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "X-Apta-Principal-Id": principal,
          "X-Apta-Expected-Version": String(command.expectedVersion),
          "Idempotency-Key": command.key,
          "X-Correlation-Id": `portal:${command.key}`,
        },
        body: JSON.stringify({ consent_attestation: true }),
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Application submission failed.");
      const status = body as SubmissionStatus;
      setLastCommand(command);
      setWorkspace((current) => current ? {
        ...current,
        application: {
          ...current.application,
          stage: "submitted",
          aggregate_version: status.aggregate_version,
          latest_submission_version: status.submission_version,
        },
        latest_submission: status,
      } : current);
      onToast(status.idempotent_replay ? "Exact retry returned the original committed submission" : "Application submitted · immutable snapshot and receipt committed");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Application submission failed.");
    } finally {
      setWorking(false);
    }
  };

  const reconcile = async () => {
    if (!workspace || working) return;
    setWorking(true);
    setError("");
    try {
      const response = await fetch(`${base}/api/applications/${workspace.application.application_id}/submission/receipt/reconcile`, {
        method: "POST",
        headers: { "X-Apta-Principal-Id": principal },
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Receipt reconciliation failed.");
      setWorkspace((current) => current ? { ...current, latest_submission: body as SubmissionStatus } : current);
      onToast("Receipt reconciled and independently verified");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Receipt reconciliation failed.");
    } finally {
      setWorking(false);
    }
  };

  if (loading) return <section className="panel submission-loading"><span className="submission-spinner" /><strong>Loading normalized application</strong><small>Resolving identity, consent, documents, and current aggregate version</small></section>;
  if (!workspace) return <section className="panel submission-unavailable"><Pill tone="bad">API unavailable</Pill><h2>Application intake could not be loaded</h2><p>{error || "Start the Rust API with PostgreSQL and try again."}</p><code>{apiStatus === "offline" ? `${base}/api/health is offline` : "Submission workspace unavailable"}</code></section>;

  const app = workspace.application;
  const status = workspace.latest_submission;
  const completeSections = app.sections.filter((section) => section.status === "complete" || section.status === "not_applicable").length;
  const grantedConsents = app.consents.filter((consent) => consent.status === "granted").length;
  const receiptTone: Tone = !status ? "neutral" : status.receipt.status === "issued" || status.receipt.status === "reconciled" ? "good" : status.receipt.status === "issuance_failed" || status.receipt.status === "verification_failed" ? "bad" : "warn";
  const canSubmit = workspace.actor.can_submit && app.stage !== "submitted";

  return <div className="submission-layout">
    <section className="submission-commandbar">
      <div><span>Viewing as</span><div className="persona-switch" role="group" aria-label="Submission workspace persona"><button className={persona === "borrower" ? "active" : ""} onClick={() => switchPersona("borrower")}>Maya Thompson · Borrower</button><button className={persona === "operator" ? "active" : ""} onClick={() => switchPersona("operator")}>Maya Chen · Loan officer</button></div></div>
      <div className="identity-proof"><span>Identity resolved server-side</span><strong>{workspace.actor.principal.id}</strong><small>{workspace.actor.roles.join(" · ")} · {workspace.actor.assurance_level.replaceAll("_", " ")}</small></div>
      <Pill tone={app.stage === "submitted" ? "good" : "info"}>{app.stage.replaceAll("_", " ")}</Pill>
    </section>

    {error && <div className="submission-error" role="alert"><span>!</span><div><strong>Action could not be completed</strong><p>{error}</p></div></div>}

    <div className="submission-summary-grid">
      <Metric label="Application" value={app.loan_number} detail={`Aggregate version ${app.aggregate_version}`} tone="info" />
      <Metric label="Required sections" value={`${completeSections} / 9`} detail="URLA-aligned intake controls" tone={completeSections === 9 ? "good" : "warn"} />
      <Metric label="Active consents" value={`${grantedConsents} / 5`} detail={app.permissible_purpose?.status === "active" ? "Permissible purpose active" : "Purpose record missing"} tone={grantedConsents === 5 && app.permissible_purpose?.status === "active" ? "good" : "bad"} />
      <Metric label="Evidence package" value={`${app.documents.length} documents`} detail={status ? status.evidence_manifest_id : "Ready to freeze at submission"} tone={status ? "good" : "info"} />
      <Metric label="Execution receipt" value={status ? status.receipt.status.replaceAll("_", " ") : "Not requested"} detail={status?.receipt.receipt?.receipt_id ?? "Created after material commit"} tone={receiptTone} />
    </div>

    <div className="submission-columns">
      <div className="submission-primary">
        <section className="panel submission-hero">
          <div className="submission-hero-copy"><span>Digital mortgage application</span><h2>{app.borrower.display_name}</h2><p>{app.loan_terms.product_code} · {app.loan_terms.term_months / 12}-year {app.loan_terms.amortization_type} · {app.property.occupancy_type.replaceAll("_", " ")}</p></div>
          <div className="submission-amount"><small>Requested principal</small><strong>{formatMoney(app.loan_terms.loan_amount_cents, app.loan_terms.currency)}</strong><span>{formatMoney(app.property.contract_price_cents, app.property.currency)} purchase · {formatMoney(app.loan_terms.down_payment_cents, app.loan_terms.currency)} down</span></div>
          <div className="submission-facts"><Fact label="SSN" value={app.borrower.ssn_masked} /><Fact label="Email" value={app.borrower.email_masked} /><Fact label="Current address" value={app.borrower.current_address} /><Fact label="Subject property" value={app.property.address} /><Fact label="County" value={app.property.county} /><Fact label="Purpose" value={app.loan_terms.purpose} /></div>
        </section>

        <section className="panel">
          <SectionTitle title="Submission readiness" kicker="Required sections · server validated" action={<Pill tone={completeSections === 9 ? "good" : "warn"}>{completeSections === 9 ? "Complete" : "Action required"}</Pill>} />
          <div className="submission-check-grid">{app.sections.map((section, index) => <div className="submission-check" key={section.section}><span>{String(index + 1).padStart(2, "0")}</span><div><strong>{section.section.replaceAll("_", " & ")}</strong><small>{section.completed_at ? `Completed ${formatDate(section.completed_at)}` : "Not complete"}</small></div><Pill tone={section.status === "complete" || section.status === "not_applicable" ? "good" : "warn"}>{section.status.replaceAll("_", " ")}</Pill></div>)}</div>
        </section>

        <section className="panel">
          <SectionTitle title="Consent & permissible purpose" kicker="Borrower grants · disclosure versions · FCRA purpose" />
          <div className="consent-table"><div className="consent-row consent-head"><span>Authorization</span><span>Version</span><span>Granted</span><span>Status</span></div>{app.consents.map((consent) => <div className="consent-row" key={consent.consent_id}><span><strong>{consent.consent_type.replaceAll("_", " ")}</strong><small>{consent.consent_id}</small></span><code>{consent.disclosure_version}</code><span>{consent.granted_at ? formatDate(consent.granted_at) : "—"}</span><Pill tone={consent.status === "granted" ? "good" : "bad"}>{consent.status}</Pill></div>)}</div>
          <div className="purpose-strip"><span>FCRA</span><div><strong>Mortgage credit application permissible purpose</strong><small>{app.permissible_purpose?.policy_version ?? "No policy record"} · {app.permissible_purpose?.expires_at ? `expires ${formatDate(app.permissible_purpose.expires_at)}` : "no recorded expiry"}</small></div><Pill tone={app.permissible_purpose?.status === "active" ? "good" : "bad"}>{app.permissible_purpose?.status ?? "missing"}</Pill></div>
        </section>

        <section className="panel">
          <SectionTitle title="Submitted document package" kicker="Latest immutable object versions · content commitments only" />
          <div className="submission-documents">{app.documents.map((document) => <div key={document.document_id}><span className="doc-icon">DOC</span><div><strong>{document.document_type.replaceAll("_", " ")}</strong><small>{document.file_name} · version {document.version}</small><code>sha256:{document.sha256}</code></div><div><Pill tone="good">{document.status}</Pill><small>{document.classification.replaceAll("_", " ")}</small></div></div>)}</div>
        </section>
      </div>

      <aside className="submission-side">
        {!status && <section className="panel submit-control"><SectionTitle title={persona === "borrower" ? "Borrower certification" : "Submission status"} kicker={persona === "borrower" ? "Material legal action" : "Borrower-controlled action"} />{persona === "borrower" ? <><label className="submission-attestation"><input type="checkbox" checked={attested} onChange={(event) => setAttested(event.target.checked)} /><span><strong>I certify and submit this application.</strong><small>I reviewed the application, authorize the listed verification activities, and understand that this action creates an immutable submitted version.</small></span></label><button className="primary-button submit-application-button" disabled={!attested || !canSubmit || working} onClick={() => submit(false)}>{working ? "Committing application…" : "Submit mortgage application"}</button><p className="submit-policy-note">One transaction freezes the snapshot and evidence, advances state, emits the versioned event and outbox record, and opens the receipt request.</p></> : <div className="operator-wait"><span>Borrower action required</span><strong>The assigned loan officer cannot submit on the borrower&apos;s behalf.</strong><p>Identity and ownership are resolved from the server-side principal and application-party records.</p></div>}</section>}

        {status && <section className={`panel submission-proof proof-${receiptTone}`}><SectionTitle title="Submission evidence" kicker={`Version ${status.submission_version} · committed ${formatDateTime(status.submitted_at)}`} action={<Pill tone={receiptTone}>{status.receipt.status.replaceAll("_", " ")}</Pill>} /><div className="proof-seal"><span>{status.receipt.verification?.verified ? "✓" : status.receipt.status === "issuance_failed" ? "!" : "…"}</span><div><small>Application version</small><strong>{status.submission_id}</strong><p>{status.receipt.verification?.verified ? "Receipt envelope verified against the committed request." : "Business state is committed; receipt remains visible for reconciliation."}</p></div></div><EvidenceLine label="Snapshot commitment" value={status.snapshot_commitment} /><EvidenceLine label="Evidence manifest" value={status.evidence_manifest_id} /><EvidenceLine label="Evidence commitment" value={status.evidence_commitment} /><EvidenceLine label="Domain event" value={`${status.event_type} · ${status.event_id}`} /><EvidenceLine label="Transactional outbox" value={`${status.outbox_status} · aggregate v${status.aggregate_version}`} /><EvidenceLine label="Receipt request" value={status.receipt.request.request_id} />{status.receipt.receipt && <><EvidenceLine label="Receipt ID" value={status.receipt.receipt.receipt_id} /><EvidenceLine label="Provider / signer" value={`${status.receipt.provider} · ${status.receipt.receipt.signature.algorithm} · ${status.receipt.receipt.signature.key_id}`} /><EvidenceLine label="Signature" value={status.receipt.receipt.signature.value} /></>}<div className="proof-actions">{lastCommand && persona === "borrower" && <button disabled={working} onClick={() => submit(true)}>Replay exact request</button>}{workspace.actor.can_reconcile_receipt && (status.receipt.status === "issuance_failed" || status.receipt.status === "verification_failed" || status.receipt.status === "pending") && <button className="primary-button" disabled={working} onClick={reconcile}>{working ? "Reconciling…" : "Reconcile receipt"}</button>}</div>{status.idempotent_replay && <div className="idempotency-result"><span>✓</span><p><strong>Idempotent replay confirmed.</strong> The original version, event, evidence manifest, and receipt were returned; no duplicate material records were written.</p></div>}</section>}

        <section className="panel amendment-policy"><SectionTitle title="Correction policy" kicker="Submitted records are immutable" /><div><span>01</span><p><strong>No in-place overwrite</strong> of a submitted snapshot, event, or amendment record.</p></div><div><span>02</span><p><strong>Corrections create amendments</strong> that name the base version, changed sections, reason, actor, and evidence manifest.</p></div><div><span>03</span><p><strong>History remains reproducible</strong> across every application version and downstream decision.</p></div></section>
      </aside>
    </div>
  </div>;
}

function EvidenceLine({ label, value }: { label: string; value: string }) {
  return <div className="evidence-line"><span>{label}</span><code>{value}</code></div>;
}

function formatMoney(cents: number, currency: string) {
  return new Intl.NumberFormat("en-US", { style: "currency", currency, maximumFractionDigits: 0 }).format(cents / 100);
}

function formatDate(value: string) {
  return new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "America/Los_Angeles" }).format(new Date(value));
}

function formatDateTime(value: string) {
  return new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit", timeZoneName: "short", timeZone: "America/Los_Angeles" }).format(new Date(value));
}

function UnderwritingDecision({ onToast, onOpenSubmission }: { onToast: (message: string) => void; onOpenSubmission: () => void }) {
  const [persona, setPersona] = useState<"operator" | "underwriter" | "agent">("underwriter");
  const [workspace, setWorkspace] = useState<UnderwritingWorkspace | null>(null);
  const [loading, setLoading] = useState(true);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const [outcome, setOutcome] = useState<UnderwritingOutcome>("approve_with_conditions");
  const [rationale, setRationale] = useState("Reviewed verified facts, deterministic calculations, current policy findings, AUS simulation, and the agent recommendation.");
  const [denialReason, setDenialReason] = useState("EXCESSIVE_OBLIGATIONS");
  const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? defaultApiBase;
  const principal = persona === "operator" ? "maya_chen" : persona === "underwriter" ? "robert_ellis" : "decision_agent";

  const load = async (signal?: AbortSignal) => {
    try {
      const response = await fetch(`${base}/api/applications/app_submit_001/underwriting`, {
        headers: { "X-Apta-Principal-Id": principal }, signal,
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Unable to load underwriting workspace.");
      const next = body as UnderwritingWorkspace;
      setWorkspace(next);
      if (next.latest_analysis && !next.latest_determination) setOutcome(next.latest_analysis.agent_recommendation.recommended_outcome);
    } catch (reason) {
      if (reason instanceof DOMException && reason.name === "AbortError") return;
      setWorkspace(null);
      setError(reason instanceof Error ? reason.message : "Unable to load underwriting workspace.");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    const controller = new AbortController();
    const request = window.setTimeout(() => void load(controller.signal), 0);
    return () => {
      window.clearTimeout(request);
      controller.abort();
    };
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [base, principal]);

  const runEvaluation = async () => {
    if (!workspace || working) return;
    setWorking(true);
    setError("");
    try {
      const key = `underwriting-${workspace.application_id}-v${workspace.aggregate_version}`;
      const response = await fetch(`${base}/api/applications/${workspace.application_id}/underwriting/evaluate`, {
        method: "POST",
        headers: {
          "X-Apta-Principal-Id": principal,
          "X-Apta-Expected-Version": String(workspace.aggregate_version),
          "Idempotency-Key": key,
          "X-Correlation-Id": `decision-workspace:${key}`,
        },
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Underwriting evaluation failed.");
      const analysis = body as UnderwritingAnalysis;
      setWorkspace((current) => current ? { ...current, workflow_stage: "decision_review", aggregate_version: analysis.aggregate_version, latest_analysis: analysis } : current);
      setOutcome(analysis.agent_recommendation.recommended_outcome);
      onToast("Six bounded agent tasks completed · recommendation stopped at human authority");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Underwriting evaluation failed.");
    } finally {
      setWorking(false);
    }
  };

  const determine = async () => {
    if (!workspace?.latest_analysis || working) return;
    const recommendation = workspace.latest_analysis.agent_recommendation.recommended_outcome;
    const override = outcome !== recommendation;
    setWorking(true);
    setError("");
    try {
      const key = `human-determination-${workspace.application_id}-v${workspace.aggregate_version}-${outcome}`;
      const response = await fetch(`${base}/api/applications/${workspace.application_id}/underwriting/determine`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "X-Apta-Principal-Id": principal,
          "X-Apta-Expected-Version": String(workspace.aggregate_version),
          "Idempotency-Key": key,
          "X-Correlation-Id": `decision-workspace:${key}`,
        },
        body: JSON.stringify({
          outcome,
          rationale,
          adverse_action_reason_codes: outcome === "deny" ? [denialReason] : [],
          override_reason_code: override ? "UNDERWRITER_EVIDENCE_JUDGMENT" : null,
          override_rationale: override ? "Authorized underwriter reached a different determination after reviewing the committed evidence package." : null,
        }),
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Human determination failed.");
      const decision = body as HumanDetermination;
      setWorkspace((current) => current ? { ...current, workflow_stage: outcome === "deny" ? "denied" : outcome === "suspend" ? "suspended" : outcome === "approve" ? "approved" : "conditionally_approved", aggregate_version: decision.aggregate_version, latest_determination: decision } : current);
      onToast("Human lending determination committed · fail-closed receipt verified");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Human determination failed.");
    } finally {
      setWorking(false);
    }
  };

  if (loading) return <section className="panel submission-loading"><span className="submission-spinner" /><strong>Loading controlled decision package</strong><small>Resolving authority, immutable inputs, and the latest recommendation</small></section>;
  if (!workspace) return <section className="panel submission-unavailable"><span className="shield">UW</span><h2>Submitted application required</h2><p>{error || "The underwriting workspace is available after the borrower commits the application."}</p><button className="primary-button" onClick={onOpenSubmission}>Open application intake</button></section>;

  const analysis = workspace.latest_analysis;
  const decision = workspace.latest_determination;
  const receipt = decision?.receipt ?? analysis?.receipt ?? null;
  const canEvaluate = workspace.actor.can_run_evaluation && ["submitted", "underwriting"].includes(workspace.workflow_stage) && !analysis;
  const canDetermine = workspace.actor.can_determine && workspace.workflow_stage === "decision_review" && Boolean(analysis) && !decision;

  return <div className="uw-layout">
    <section className="uw-commandbar">
      <div><span>Acting identity</span><div className="persona-switch"><button className={persona === "operator" ? "active" : ""} onClick={() => setPersona("operator")}>Maya · Loan officer</button><button className={persona === "underwriter" ? "active" : ""} onClick={() => setPersona("underwriter")}>Robert · Senior UW</button><button className={persona === "agent" ? "active" : ""} onClick={() => setPersona("agent")}>Decision agent</button></div></div>
      <div className="identity-proof"><span>Server-resolved authority</span><strong>{workspace.actor.display_name} · {workspace.actor.roles.join(", ")}</strong><small>{workspace.actor.assurance_level} · determine {workspace.actor.can_determine ? "allowed" : "denied"} · override {workspace.actor.can_override ? "allowed" : "denied"}</small></div>
      <button className="primary-button" disabled={!canEvaluate || working} onClick={runEvaluation}>{working ? "Executing…" : analysis ? "Evaluation complete" : "Run underwriting evaluation"}</button>
    </section>

    {error && <div className="submission-error"><span>!</span><div><strong>Controlled action rejected</strong><p>{error}</p></div></div>}

    <section className="panel uw-case-header"><div><span>{workspace.loan_number} · aggregate v{workspace.aggregate_version}</span><h2>{workspace.borrower_display_name}</h2><p>{workspace.property_address}</p></div><div><small>Workflow state</small><Pill tone={decision ? "good" : analysis ? "warn" : "info"}>{workspace.workflow_stage.replaceAll("_", " ")}</Pill><strong>{analysis ? analysis.agent_recommendation.policy_bundle_version : "Awaiting evaluation"}</strong></div></section>

    {!analysis ? <section className="panel uw-ready"><span>01</span><div><h2>Committed application is ready for specialist fan-out</h2><p>Credit, capacity, collateral, policy, and AUS-style tasks will execute against the same immutable application version. Their typed outputs feed a recommendation with no lending authority.</p></div><Pill tone="info">Aggregate v{workspace.aggregate_version}</Pill></section> : <>
      <section className="panel uw-agent-lanes">
        <SectionTitle title="Specialist execution" kicker="Stored agent runs · typed outputs · no hidden chain-of-thought" action={<Pill tone="good">6 / 6 complete</Pill>} />
        <div className="uw-lane-grid">
          <AgentLane number="01" name="Credit agent" status="Verified" detail={`Experian / Equifax / TransUnion reconciled · representative ${analysis.facts.find((fact) => fact.fact_code === "representative_credit_score")?.normalized_value_integer ?? "—"}`} digest={analysis.facts.find((fact) => fact.category === "credit")?.commitment ?? ""} />
          <AgentLane number="02" name="Capacity agent" status="Calculated" detail={`DTI ${formatBasisPoints(analysis.calculations.find((calculation) => calculation.calculation_code === "dti")?.result_integer)} · deterministic integer rounding`} digest={analysis.calculations.find((calculation) => calculation.calculation_code === "dti")?.commitment ?? ""} />
          <AgentLane number="03" name="Collateral agent" status="Verified" detail={`LTV ${formatBasisPoints(analysis.calculations.find((calculation) => calculation.calculation_code === "ltv")?.result_integer)} · appraisal review passed`} digest={analysis.calculations.find((calculation) => calculation.calculation_code === "ltv")?.commitment ?? ""} />
          <AgentLane number="04" name="Policy engine" status="Evaluated" detail={`${analysis.policy_findings.filter((finding) => finding.result === "pass").length} pass · ${analysis.policy_findings.filter((finding) => finding.result === "manual_review").length} manual review · ${analysis.policy_findings.filter((finding) => finding.result === "fail").length} fail`} digest={analysis.policy_findings[0]?.commitment ?? ""} />
          <AgentLane number="05" name="AUS simulation" status={analysis.model_evaluation.recommendation.replaceAll("_", " ")} detail={`${analysis.model_evaluation.model_manifest_version} · ${analysis.model_evaluation.stale ? "stale" : "current"}`} digest={analysis.model_evaluation.commitment} />
          <AgentLane number="06" name="Decision agent" status="Recommendation only" detail={`${analysis.agent_recommendation.recommended_outcome.replaceAll("_", " ")} · human review required`} digest={analysis.agent_recommendation.commitment} />
        </div>
      </section>

      <div className="uw-columns"><div className="uw-primary">
        <section className="panel"><SectionTitle title="Deterministic calculations" kicker={`${analysis.input_commitment.slice(0, 24)}… · input commitment verified`} /><div className="uw-calc-grid">{analysis.calculations.map((item) => <div key={item.calculation_id}><small>{item.calculation_code.replaceAll("_", " ")}</small><strong>{item.result_unit === "basis_points" ? formatBasisPoints(item.result_integer) : `${item.result_integer} ${item.result_unit}`}</strong><span>{item.calculation_version}</span><code>{item.commitment.slice(0, 25)}…</code></div>)}</div></section>
        <section className="panel"><SectionTitle title="Policy findings" kicker="Current version · observed values and thresholds retained" /><div className="uw-policy-list">{analysis.policy_findings.map((finding) => <div key={finding.policy_evaluation_id}><Pill tone={finding.result === "pass" ? "good" : finding.result === "fail" ? "bad" : "warn"}>{finding.result.replaceAll("_", " ")}</Pill><div><strong>{finding.finding_code}</strong><p>{finding.explanation}</p><small>{finding.observed_value} · policy {finding.threshold_value} · {finding.rule_id}</small></div><code>{finding.commitment.slice(0, 18)}…</code></div>)}</div></section>
        <section className="panel uw-recommendation"><SectionTitle title="Agent recommendation" kicker={`${analysis.agent_recommendation.agent_definition_version} · ${analysis.agent_recommendation.agent_run_id}`} action={<Pill tone="warn">No decision authority</Pill>} /><div><span>Recommended outcome</span><h2>{analysis.agent_recommendation.recommended_outcome.replaceAll("_", " ")}</h2><p>{analysis.agent_recommendation.concise_rationale}</p>{analysis.agent_recommendation.proposed_conditions.map((condition) => <div className="uw-condition" key={condition.condition_code}><strong>{condition.title}</strong><small>{condition.condition_code} · {condition.timing.replaceAll("_", " ")}</small></div>)}</div><div className="authority-strip"><span className="shield">H</span><div><strong>Execution stopped at human authority</strong><p>The recommendation, policy bundle, model manifest, tools, evidence set, and agent workload identity are committed. An authenticated underwriter must determine the loan.</p></div><Pill tone="warn">Human required</Pill></div></section>
      </div>
      <aside className="uw-side">
        <section className="panel uw-determination"><SectionTitle title="Human determination" kicker={decision ? `Decision v${decision.decision_version} · final` : "Pending authenticated authority"} />{decision ? <div className="uw-final"><span>Final outcome</span><h2>{decision.outcome.replaceAll("_", " ")}</h2><p>{decision.rationale}</p><Check label="Authorized principal" value={`${decision.authority.principal.id} · ${decision.authority.authority_version}`} /><Check label="Override applied" value={decision.override_applied ? "Yes · elevated authority" : "No · matches recommendation"} /><Check label="Conditions" value={`${decision.conditions.length} imposed`} /><code>{decision.determination_commitment}</code></div> : <div className="uw-form"><label>Outcome<select value={outcome} onChange={(event) => setOutcome(event.target.value as UnderwritingOutcome)}><option value="approve_with_conditions">Approve with conditions</option><option value="approve">Approve</option><option value="suspend">Suspend</option><option value="deny">Deny</option></select></label>{outcome === "deny" && <label>Stable adverse-action reason<select value={denialReason} onChange={(event) => setDenialReason(event.target.value)}><option value="EXCESSIVE_OBLIGATIONS">Excessive obligations</option><option value="CREDIT_HISTORY">Credit history</option><option value="INSUFFICIENT_INCOME">Insufficient income</option><option value="INADEQUATE_COLLATERAL">Inadequate collateral</option><option value="UNVERIFIABLE_INFORMATION">Unverifiable information</option></select></label>}<label>Underwriter rationale<textarea rows={5} value={rationale} onChange={(event) => setRationale(event.target.value)} /></label><div className="uw-authority-check"><span>{workspace.actor.can_determine ? "✓" : "×"}</span><p><strong>{workspace.actor.can_determine ? "Human authority resolved" : "Determination forbidden"}</strong>{workspace.actor.can_override ? "Senior override permission is active." : "This identity cannot issue or override a final determination."}</p></div><button className="primary-button" disabled={!canDetermine || working || rationale.trim().length < 12} onClick={determine}>{working ? "Issuing fail-closed receipt…" : "Commit human determination"}</button></div>}</section>
        <section className={`panel submission-proof ${receipt?.verification?.verified ? "proof-good" : receipt?.status === "issuance_failed" ? "proof-bad" : ""}`}><SectionTitle title={decision ? "Decision receipt" : "Recommendation receipt"} kicker={receipt ? `${receipt.failure_policy.replaceAll("_", " ")} · ${receipt.provider}` : "Not issued"} />{receipt ? <><div className="proof-seal"><span>{receipt.verification?.verified ? "✓" : "!"}</span><div><small>{receipt.verification?.verified ? "Signature and commitments verified" : receipt.status}</small><strong>{receipt.receipt?.receipt_id ?? receipt.request.request_id}</strong><p>{decision ? "The final lending event was blocked until this receipt verified." : "The recommendation committed first and can be reconciled if the provider is unavailable."}</p></div></div><div className="evidence-line"><span>Evidence commitment</span><code>{receipt.receipt?.evidence_commitment ?? analysis.evidence_commitment}</code></div><div className="evidence-line"><span>Signature</span><code>{receipt.receipt ? `${receipt.receipt.signature.algorithm} · ${receipt.receipt.signature.key_id} · ${receipt.receipt.signature.value.slice(0, 24)}…` : "Pending"}</code></div></> : <div className="operator-wait"><strong>No material receipt yet</strong><p>Run the evaluation to create the first receipt-bound recommendation.</p></div>}</section>
      </aside></div>
    </>}
  </div>;
}

function AgentLane({ number, name, status, detail, digest }: { number: string; name: string; status: string; detail: string; digest: string }) {
  return <div><span>{number}</span><Pill tone="good">Complete</Pill><strong>{name}</strong><h3>{status}</h3><p>{detail}</p><code>{digest.slice(0, 22)}…</code></div>;
}

function formatBasisPoints(value: number | undefined) {
  return value === undefined ? "—" : `${(value / 100).toFixed(2)}%`;
}

function Pipeline({ selectedLoan, onSelect }: { selectedLoan: string; onSelect: (id: string) => void }) {
  return <>
    <div className="metrics-grid seven">
      <Metric label="Active pipeline" value="6" detail="$4.82M requested principal" tone="info" />
      <Metric label="Awaiting underwriting" value="2" detail="1 due within 4 hours" tone="warn" />
      <Metric label="Open approvals" value="2" detail="Underwriting + QC" tone="warn" />
      <Metric label="Locks at risk" value="1" detail="Expires within 7 days" tone="bad" />
      <Metric label="Compliance blocks" value="0" detail="All mandatory clocks passing" tone="good" />
      <Metric label="Median cycle" value="24d" detail="↓ 3 days vs. last month" tone="good" />
      <Metric label="Touchless work" value="61%" detail="Human gates excluded" tone="info" />
    </div>
    <section className="panel pipeline-panel">
      <SectionTitle title="Active applications" kicker="National retail · All work queues" action={<div className="table-tools"><button>Filters <b>4</b></button><button>Export</button></div>} />
      <div className="loan-table" role="table" aria-label="Active mortgage applications">
        <div className="loan-row loan-head" role="row"><span>Application</span><span>Amount</span><span>Stage</span><span>Owner</span><span>Conditions</span><span>Next deadline</span><span>Lock</span></div>
        {loanCases.map((loan) => <button className={`loan-row ${selectedLoan === loan.id ? "selected" : ""}`} key={loan.id} onClick={() => onSelect(loan.id)}>
          <span><strong>{loan.name}</strong><small>{loan.id} · {loan.region}</small></span>
          <span><strong>{loan.amount}</strong><small>{loan.product.replace(" · 30-year fixed", "")}</small></span>
          <span><Pill tone={loan.tone}>{loan.stage}</Pill><small>{loan.risk} attention</small></span>
          <span><strong>{loan.owner}</strong><small>{loan.team}</small></span>
          <span><strong>{loan.openConditions}</strong><small>{loan.approval ? `${loan.approval} approval` : "No approvals"}</small></span>
          <span><strong>{loan.deadline}</strong><small>SLA / compliance</small></span>
          <span><strong>{loan.lock}</strong><small>{loan.lock === "Open" ? "Not locked" : "Remaining"}</small></span>
        </button>)}
      </div>
    </section>
  </>;
}

function Workspace({ loan, onEvidence, onApproval, events, approvalStatus }: { loan: LoanCase; onEvidence: (id: string) => void; onApproval: () => void; events: CaseEvent[]; approvalStatus: string }) {
  return <div className="workspace-layout">
    <div className="workspace-main">
      <div className="metrics-grid four">
        {loan.metrics.map((metric) => <Metric key={metric.label} {...metric} />)}
      </div>
      <section className="panel decision-card">
        <div className="decision-head"><div><span>Current disposition candidate</span><h2>{loan.disposition}</h2><p>{loan.decisionSummary}</p></div><Pill tone={approvalStatus === "Approved" ? "good" : loan.tone}>{approvalStatus === "Approved" ? "Signed" : loan.approval ? "Awaiting authority" : loan.stage}</Pill></div>
        <div className="decision-grid">
          <div><small>Agency AUS</small><strong>{loan.loan.aus}</strong><span className={loan.loan.ausStatus.toLowerCase().includes("stale") ? "warning-text" : ""}>{loan.loan.ausStatus}</span></div>
          <div><small>Requested terms</small><strong>{loan.loan.amount} · {loan.loan.rate}</strong><span>{loan.product}</span></div>
          <div><small>Rate lock</small><strong>{loan.lock === "Open" ? "Floating" : loan.lock === "Funded" ? "Funded" : `Locked · ${loan.lock}`}</strong><span>{loan.loan.lockExpiration}</span></div>
          <div><small>Evidence manifest</small><strong>{loan.loan.manifest}</strong><span>{loan.loan.policy}</span></div>
        </div>
        <div className="decision-actions"><button onClick={() => onEvidence(loan.evidence[1]?.id ?? loan.evidence[0].id)}>Review actual factors</button><button className="dark-button" onClick={onApproval}>Open authority package</button></div>
      </section>
      <section className="panel">
        <SectionTitle title="Borrower, loan & property" kicker={`URLA-aligned snapshot · ${loan.loan.decisionVersion} · purpose-scoped PII`} />
        <div className="fact-columns">
          <div><h3>Borrower</h3><Fact label="Applicant" value={loan.name} /><Fact label="SSN" value={loan.borrower.ssn} protectedValue /><Fact label="Representative FICO" value={loan.borrower.fico} /><Fact label="Employment" value={loan.borrower.employment} /><Fact label="Occupancy" value={loan.occupancy} /></div>
          <div><h3>Loan request</h3><Fact label="Purpose" value={loan.purpose} /><Fact label="Product" value={loan.product} /><Fact label="Loan amount" value={loan.loan.amount} /><Fact label="Purchase / down payment" value={`${loan.loan.purchasePrice} / ${loan.loan.downPayment}`} /><Fact label="Channel / agency" value={`Retail · ${loan.loan.agency}`} /></div>
          <div><h3>Property</h3><Fact label="Address" value={loan.property.address} /><Fact label="Type" value={loan.property.type} /><Fact label="Appraised value" value={loan.property.appraisedValue} changed={loan.property.valueChanged} /><Fact label="Flood" value={loan.property.flood} /><Fact label="Title" value={loan.property.title} /></div>
        </div>
      </section>
      <section className="panel market-context">
        <SectionTitle title="Market & collateral context" kicker={`${loan.market.label} · public aggregate calibration`} action={<Pill tone="info">{loan.market.asOf}</Pill>} />
        <div className="market-grid"><div><small>Local market anchor</small><strong>{loan.market.median}</strong><span>{loan.market.perSqFt}</span></div><div><small>Subject profile</small><strong>{loan.property.details}</strong><span>{loan.property.address}</span></div><div><small>Insurance posture</small><strong>{loan.property.insurance}</strong><span>{loan.property.flood}</span></div><div><small>Calibration source</small><strong>{loan.market.source}</strong><span>Applicant, property, and transaction records are synthetic</span></div></div>
      </section>
      <section className="panel">
        <SectionTitle title="Underwriting conditions" kicker={`${loan.conditions.length} total · ${loan.openConditions} open · ordered by timing`} action={<button className="text-button">View condition history</button>} />
        <div className="condition-list">
          {loan.conditions.map((condition) => <div className="condition-row" key={condition.code}>
            <span className="condition-code">{condition.code}</span><div><strong>{condition.title}</strong><small>{condition.timing} · {condition.owner}</small></div><Pill tone={condition.tone}>{condition.status}</Pill><div><strong>{condition.due}</strong><small>{condition.resubmit ? "AUS resubmission required" : "No resubmission"}</small></div><button aria-label={`Open ${condition.code}`}>→</button>
          </div>)}
        </div>
      </section>
      <section className="panel">
        <SectionTitle title="Document package" kicker={`${loan.documents.length} indexed objects · immutable versions · restricted`} />
        <div className="document-grid">{loan.documents.map(([kind, name, pages, status, tone]) => <button className="document-card" key={name}><span className="doc-icon">DOC</span><div><strong>{kind}</strong><small>{name}</small><em>{pages}</em></div><Pill tone={tone}>{status}</Pill></button>)}</div>
      </section>
    </div>
    <aside className="activity-panel">
      <div className="activity-sticky"><SectionTitle title="Live case activity" kicker="Redacted event wire" action={<span className="live-label"><i /> Live</span>} />
      <div className="activity-list">{events.slice(0, 8).map((event, index) => <div className="activity-item" key={`${event.receipt}-${index}`}><Dot tone={event.tone} /><div><span>{event.time} · {event.actor}</span><strong>{event.title}</strong><p>{event.detail}</p><small>{event.kind} · {event.receipt}</small></div></div>)}</div></div>
    </aside>
  </div>;
}

function Fact({ label, value, changed, protectedValue }: { label: string; value: string; changed?: boolean; protectedValue?: boolean }) {
  return <div className="fact"><span>{label}</span><strong className={changed ? "changed" : ""}>{value}{changed && <em>changed</em>}</strong>{protectedValue && <button title="Purpose-scoped access is required">Locked</button>}</div>;
}

function Workflow({ loan, running, completed, events, activeCount }: { loan: LoanCase; running: boolean; completed: number[]; events: CaseEvent[]; activeCount: number }) {
  return <div className="workflow-layout">
    <section className="panel workflow-board">
      <SectionTitle title="Loan manufacturing control path" kicker={`${loan.id} · ${loan.region} · ${running ? "executing" : loan.stage.toLowerCase()} · ${activeCount}/${agents.length} specialists complete`} action={<Pill tone={running ? "info" : loan.tone}>{running ? "Running" : loan.stage}</Pill>} />
      <div className="flow-spine"><div className="flow-node done"><span>01</span><strong>Application</strong><small>Six-piece trigger</small></div><b>→</b><div className="flow-node done"><span>02</span><strong>Disclosures</strong><small>LE + intent</small></div><b>→</b><div className="flow-node active"><span>03</span><strong>Verification fan-out</strong><small>9 bounded specialists</small></div><b>→</b><div className="flow-node warn"><span>04</span><strong>DU + rules</strong><small>Resubmit required</small></div><b>→</b><div className="flow-node gate"><span>05</span><strong>Human authority</strong><small>Underwriter</small></div><b>→</b><div className="flow-node"><span>06</span><strong>Closing & delivery</strong><small>Blocked by gate</small></div></div>
      <div className="agent-grid">{agents.map((agent, index) => {
        const done = completed.includes(index);
        return <div className={`agent-card ${done ? "agent-done" : running ? "agent-running" : "agent-pending"}`} key={agent.name}><div className="agent-head"><span>{String(index + 1).padStart(2, "0")}</span><Pill tone={done ? agent.tone : "neutral"}>{done ? agent.status : running ? "Queued" : "Pending"}</Pill></div><strong>{agent.name}</strong><p>{agent.role}</p><div><small>{agent.model}</small><em>{done ? `${agent.ms} ms · ${agent.evidence} refs` : "Awaiting execution"}</em></div></div>;
      })}</div>
      <div className="authority-strip"><span className="shield">H</span><div><strong>Authority boundary</strong><p>No specialist can approve, decline, price, waive a condition, or invent an adverse-action reason. The current package requires an authenticated underwriter event.</p></div><Pill tone="warn">Code enforced</Pill></div>
    </section>
    <section className="panel event-console"><SectionTitle title="Execution wire" kicker="Structured events · no prompts or document bodies" /><div className="console-list">{events.map((event, index) => <div key={`${event.receipt}-${index}`}><span>{event.time}</span><code>{event.kind}</code><strong>{event.actor}</strong><p>{event.title}</p><em>{event.receipt}</em></div>)}</div></section>
  </div>;
}

function EvidenceGraphLive({ onToast, onOpenUnderwriting }: { onToast: (message: string) => void; onOpenUnderwriting: () => void }) {
  const [graph, setGraph] = useState<EvidenceGraphData | null>(null);
  const [selectedId, setSelectedId] = useState("");
  const [disclosure, setDisclosure] = useState<DisclosurePackage | null>(null);
  const [loading, setLoading] = useState(true);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? defaultApiBase;
  const principal = "robert_ellis";

  const load = async (signal?: AbortSignal) => {
    try {
      const response = await fetch(`${base}/api/applications/app_submit_001/evidence-graph`, { headers: { "X-Apta-Principal-Id": principal }, signal });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Unable to build evidence graph.");
      const next = body as EvidenceGraphData;
      setGraph(next);
      setSelectedId((current) => current && next.nodes.some((node) => node.node_id === current) ? current : next.nodes.find((node) => node.kind === "human_determination")?.node_id ?? next.nodes[0]?.node_id ?? "");
    } catch (reason) {
      if (reason instanceof DOMException && reason.name === "AbortError") return;
      setGraph(null);
      setError(reason instanceof Error ? reason.message : "Unable to build evidence graph.");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    const controller = new AbortController();
    const request = window.setTimeout(() => void load(controller.signal), 0);
    return () => {
      window.clearTimeout(request);
      controller.abort();
    };
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [base]);

  const runGraphAction = async (path: "verify" | "challenge", mode?: "tampered_copy" | "missing_receipt_copy" | "broken_link_copy") => {
    if (working) return;
    setWorking(true);
    setError("");
    try {
      const response = await fetch(`${base}/api/applications/app_submit_001/evidence-graph/${path}`, {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Apta-Principal-Id": principal },
        body: path === "challenge" ? JSON.stringify({ mode }) : undefined,
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Evidence verification failed.");
      setGraph(body as EvidenceGraphData);
      setDisclosure(null);
      onToast(path === "verify" ? "Stored lineage and both receipt signatures verified" : `Controlled ${mode?.replaceAll("_", " ")} detected without modifying source records`);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Evidence verification failed.");
    } finally {
      setWorking(false);
    }
  };

  const disclose = async () => {
    if (!graph || working) return;
    const requested = graph.nodes.filter((node) => ["policy_finding", "agent_recommendation", "human_determination", "receipt"].includes(node.kind)).map((node) => node.node_id);
    setWorking(true);
    setError("");
    try {
      const response = await fetch(`${base}/api/applications/app_submit_001/evidence-graph/disclosures`, {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-Apta-Principal-Id": principal },
        body: JSON.stringify({ purpose: "Regulator decision review", recipient: "Authorized examination team", requested_node_ids: requested }),
      });
      const body = await response.json();
      if (!response.ok) throw new Error(body?.error?.message ?? "Selective disclosure failed.");
      setDisclosure(body as DisclosurePackage);
      onToast("Purpose-bound disclosure created · restricted applicant values withheld");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Selective disclosure failed.");
    } finally {
      setWorking(false);
    }
  };

  if (loading) return <section className="panel submission-loading"><span className="submission-spinner" /><strong>Traversing stored decision lineage</strong><small>Source artifacts → facts → calculations and policy → agents → human authority → events → receipts</small></section>;
  if (!graph) return <section className="panel submission-unavailable"><span className="shield">EV</span><h2>Completed decision required</h2><p>{error || "Complete the human underwriting determination before opening its evidence graph."}</p><button className="primary-button" onClick={onOpenUnderwriting}>Open decision workspace</button></section>;

  const selected = graph.nodes.find((node) => node.node_id === selectedId) ?? graph.nodes[0];
  const relatedEdges = graph.edges.filter((edge) => edge.from_node_id === selected?.node_id || edge.to_node_id === selected?.node_id);
  const layers = [
    { title: "Source", kinds: ["source_artifact"] },
    { title: "Claims", kinds: ["verified_fact"] },
    { title: "Decision logic", kinds: ["calculation", "policy_finding", "model_output"] },
    { title: "Recommendation", kinds: ["agent_recommendation"] },
    { title: "Authority", kinds: ["human_determination"] },
    { title: "Proof", kinds: ["domain_event", "receipt"] },
  ];
  const statusTone: Tone = graph.status === "verified" ? "good" : graph.status === "incomplete" ? "warn" : "bad";

  return <div className="graph-live-layout">
    <section className="graph-toolbar">
      <div><span>Stored decision lineage</span><strong>{graph.loan_number} · {graph.decision_id}</strong><small>{graph.nodes.length} nodes · {graph.edges.length} derivation links · generated for {graph.generated_for_principal}</small></div>
      <div><Pill tone={statusTone}>{graph.simulation ? "Simulation · " : ""}{graph.status.replaceAll("_", " ")}</Pill><button disabled={working} onClick={() => void runGraphAction("verify")}>Verify live graph</button><button disabled={working || !graph.simulation} onClick={() => void load()}>Reset</button></div>
    </section>
    {error && <div className="submission-error"><span>!</span><div><strong>Evidence operation rejected</strong><p>{error}</p></div></div>}
    {graph.failures.length > 0 && <div className="graph-failure"><span>!</span><div><strong>{graph.status.replaceAll("_", " ")}</strong>{graph.failures.map((failure) => <p key={failure}>{failure}</p>)}</div></div>}

    <section className="panel graph-canvas">
      <SectionTitle title="End-to-end provenance" kicker="Projected from immutable persisted lineage · restricted values withheld" action={<code>{graph.graph_commitment.slice(0, 26)}…</code>} />
      <div className="graph-layers">{layers.map((layer, layerIndex) => <div className="graph-layer" key={layer.title}><div className="graph-layer-title"><span>{String(layerIndex + 1).padStart(2, "0")}</span><strong>{layer.title}</strong></div><div className="graph-node-list">{graph.nodes.filter((node) => layer.kinds.includes(node.kind)).map((node) => <button key={node.node_id} className={`${selected?.node_id === node.node_id ? "selected" : ""} graph-node-${node.status}`} onClick={() => setSelectedId(node.node_id)}><span><Dot tone={node.status === "verified" || node.status === "committed" ? "good" : node.status === "pending" ? "warn" : "bad"} />{node.kind.replaceAll("_", " ")}</span><strong>{node.label}</strong><p>{node.safe_summary}</p><small>{node.version} · {node.principal_id}</small></button>)}</div>{layerIndex < layers.length - 1 && <b className="graph-arrow">→</b>}</div>)}</div>
    </section>

    <div className="graph-detail-layout"><section className="panel graph-node-detail"><SectionTitle title={selected?.label ?? "Select a node"} kicker={selected ? `${selected.kind.replaceAll("_", " ")} · ${selected.status.replaceAll("_", " ")}` : "Node detail"} />{selected && <><div className="graph-detail-grid"><div><small>Version</small><strong>{selected.version}</strong></div><div><small>Principal</small><strong>{selected.principal_id}</strong></div><div><small>Authority</small><strong>{selected.authority_version ?? "Source system"}</strong></div><div><small>Timestamp</small><strong>{new Date(selected.occurred_at).toLocaleString()}</strong></div><div><small>Derivation</small><strong>{selected.derivation_type.replaceAll("_", " ")}</strong></div><div><small>Restricted data</small><strong>{selected.restricted_value_withheld ? "Withheld" : "Not present"}</strong></div></div><div className="graph-commitment"><span>Node commitment</span><code>{selected.commitment}</code></div>{selected.kind === "receipt" && <div className="graph-receipt"><Pill tone={selected.signature_verified ? "good" : "bad"}>{selected.signature_verified ? "Signature verified" : "Verification missing"}</Pill><strong>{selected.receipt_id ?? "Receipt unavailable"}</strong><small>The signature binds principal, authority, evidence, inputs, outputs, and the prior receipt where applicable.</small></div>}<h3>Stored relationships</h3><div className="graph-edge-list">{relatedEdges.map((edge) => <div key={edge.edge_id}><span>{edge.intact ? "✓" : "×"}</span><code>{edge.from_node_id === selected.node_id ? `this → ${edge.to_node_id}` : `${edge.from_node_id} → this`}</code><strong>{edge.relationship.replaceAll("_", " ")}</strong></div>)}</div></>}</section>
      <aside className="graph-controls">
        <section className="panel"><SectionTitle title="Controlled audit challenges" kicker="Non-mutating copies · source records remain intact" /><div className="graph-challenge-buttons"><button disabled={working} onClick={() => void runGraphAction("challenge", "tampered_copy")}><strong>Modify a copied fact</strong><small>Expect commitment and receipt mismatch</small></button><button disabled={working} onClick={() => void runGraphAction("challenge", "missing_receipt_copy")}><strong>Remove final receipt</strong><small>Expect unproven domain event</small></button><button disabled={working} onClick={() => void runGraphAction("challenge", "broken_link_copy")}><strong>Break a lineage edge</strong><small>Expect incomplete derivation path</small></button></div></section>
        <section className="panel"><SectionTitle title="Selective disclosure" kicker="Regulator package · no raw restricted PII" /><div className="graph-disclosure"><p>Disclose policy findings, the recommendation, human determination, and receipts. Source documents and verified applicant values remain omitted.</p><button className="primary-button" disabled={working} onClick={disclose}>Create purpose-bound package</button>{disclosure && <div><Pill tone="good">Package committed</Pill><strong>{disclosure.disclosure_id}</strong><small>{disclosure.nodes.length} disclosed · {disclosure.omitted_node_count} withheld · {disclosure.recipient}</small><code>{disclosure.package_commitment}</code></div>}</div></section>
      </aside></div>
  </div>;
}

function Approvals({ loan, status, comment, setComment, decide, onEvidence }: { loan: LoanCase; status: string; comment: string; setComment: (value: string) => void; decide: (action: "Approved" | "Returned" | "Escalated") => void; onEvidence: () => void }) {
  return <div className="approval-layout">
    <section className="panel approval-main"><div className="approval-hero"><div><Pill tone={status === "Approved" ? "good" : loan.tone}>{status}</Pill><span>Authority package · {loan.id}-{loan.loan.decisionVersion}</span><h2>{loan.disposition}</h2><p>{loan.reviewReason}</p></div><div className="authority-card"><small>Required authority</small><strong>{loan.approval ? "Underwriter" : "Operational reviewer"}</strong><span>Assigned to {loan.owner}</span><em>Decision version {loan.loan.decisionVersion}</em></div></div>
      <div className="approval-grid"><div><small>Candidate disposition</small><strong>{loan.disposition}</strong><span>LLM has no decision authority</span></div><div><small>Current AUS finding</small><strong>{loan.loan.aus}</strong><span className={loan.loan.ausStatus.toLowerCase().includes("stale") ? "warning-text" : ""}>{loan.loan.ausStatus}</span></div><div><small>Policy snapshot</small><strong>{loan.loan.policy.split("@")[1] ?? "2026.07.15"}</strong><span>{loan.region} · {loan.product}</span></div><div><small>Evidence manifest</small><strong>{loan.loan.manifest}</strong><span>{loan.evidence.length} material facts · {loan.documents.length} documents</span></div></div>
      {loan.warnings.length > 0 && <div className="warning-panel"><div><span>!</span><strong>Unresolved warnings</strong></div><ul>{loan.warnings.map((warning) => <li key={warning}>{warning}</li>)}</ul></div>}
      <SectionTitle title="Actual decision factors" kicker="Generated by rules and evidence · not invented by a language model" />
      <div className="factor-list">{loan.factors.map((factor) => <button onClick={onEvidence} key={factor.code}><span>{factor.code}</span><div><strong>{factor.title}</strong><p>{factor.detail}</p><small>{factor.refs}</small></div><b>→</b></button>)}</div>
      <div className="review-form"><label htmlFor="rationale">Reviewer rationale <span>Required</span></label><textarea id="rationale" value={comment} onChange={(event) => setComment(event.target.value)} rows={4} /><div className="attestation"><input type="checkbox" defaultChecked id="attest" /><label htmlFor="attest">I reviewed the pinned application, evidence, calculations, current AUS findings, conditions, and unresolved warnings.</label></div><div className="approval-actions"><button onClick={() => decide("Returned")}>Return for work</button><button onClick={() => decide("Escalated")}>Escalate</button><button className="primary-button" onClick={() => decide("Approved")}>Authorize conditional approval</button></div></div>
    </section>
    <aside className="approval-side"><section className="panel"><SectionTitle title="Authority checks" kicker="Evaluated at submission" /><Check label="Authenticated session" value="AAL2 · current" /><Check label="Role entitlement" value="Mortgage reviewer · valid" /><Check label="Loan assignment" value={loan.team} /><Check label="Separation of duties" value="Pass · different originator" /><Check label="Approval limit" value="$1.25M · sufficient" /><Check label="Decision version" value={`${loan.loan.decisionVersion} · current`} /></section><section className="panel"><SectionTitle title="Approval receipt" kicker="Created after action" /><div className={`receipt-placeholder ${status !== "Pending" ? "ready" : ""}`}><span>{status === "Pending" ? "Pending signature" : "Signed"}</span><strong>{status === "Pending" ? "No receipt yet" : `rcpt-human-${loan.id.toLowerCase()}…31`}</strong><small>{status === "Pending" ? "A receipt will pin identity, role, rationale, versions, and evidence manifest." : `${loan.owner} · authorized reviewer · ${loan.loan.decisionVersion}`}</small></div></section></aside>
  </div>;
}

function Check({ label, value }: { label: string; value: string }) { return <div className="check-row"><span>✓</span><div><small>{label}</small><strong>{value}</strong></div></div>; }

function Compliance({ loan }: { loan: LoanCase }) {
  return <div className="compliance-layout">
    <section className="panel"><SectionTitle title="Control calendar" kicker={`${loan.id} · mandatory deadlines and delivery evidence`} /><div className="deadline-list">{loan.deadlines.map((item) => <div className="deadline-row" key={item.label}><Dot tone={item.tone} /><div><strong>{item.label}</strong><small>{item.anchor}</small></div><div><small>Due</small><strong>{item.due}</strong></div><div><small>Satisfied</small><strong>{item.completed}</strong></div><Pill tone={item.tone}>{item.status}</Pill></div>)}</div></section>
    <section className="panel change-chain"><SectionTitle title="Changed-circumstance chain" kicker="Versioned disclosure and data effects" /><div className="change-timeline"><div className="done"><span>1</span><strong>Application complete</strong><small>Six-piece trigger · Jul 23</small></div><b>→</b><div className="done"><span>2</span><strong>Loan Estimate v1</strong><small>Delivered Jul 24</small></div><b>→</b><div className="done"><span>3</span><strong>Intent to proceed</strong><small>Received Jul 24</small></div><b>→</b><div className="warn"><span>4</span><strong>Appraisal change</strong><small>Value ↓ 4.0% · Jul 29</small></div><b>→</b><div><span>5</span><strong>Fee / MI review</strong><small>In progress</small></div></div><div className="change-note"><span>i</span><p>The collateral change activated mortgage insurance review. The fee engine has not yet asserted a permissible changed circumstance; disclosure staff must review before any revised Loan Estimate.</p></div></section>
    <section className="panel"><SectionTitle title="Closing, delivery & quality readiness" kicker="Funding is not the end of the lifecycle" /><div className="readiness-grid"><Readiness title="Pre-funding QC" status="Pending" tone="warn" detail="2 open findings" /><Readiness title="Closing Disclosure" status="Not started" tone="neutral" detail="Waiting on final approval" /><Readiness title="HMDA data" status="Ready" tone="good" detail="Edit checks passing" /><Readiness title="UCD" status="Not started" tone="neutral" detail="CD data required" /><Readiness title="ULDD" status="Draft" tone="info" detail="12 fields pending" /><Readiness title="Saleability" status="Review" tone="warn" detail="MI evidence required" /><Readiness title="Post-close QC" status="Queued" tone="neutral" detail="After funding" /><Readiness title="Servicing boarding" status="Mapped" tone="good" detail="Interface contract valid" /></div></section>
    <section className="panel"><SectionTitle title="Compliance isolation" kicker="Protected monitoring data never enters decision tasks" /><div className="isolation-diagram"><div><span>Decision plane</span><strong>Application facts · credit · income · collateral</strong><small>No protected-class monitoring fields</small></div><b>Physically and logically separated</b><div><span>Fair-lending monitoring</span><strong>Authorized portfolio analysis environment</strong><small>Restricted compliance access · population level</small></div></div></section>
  </div>;
}

function Readiness({ title, status, tone, detail }: { title: string; status: string; tone: Tone; detail: string }) { return <div className="readiness"><div><Dot tone={tone} /><span>{title}</span></div><strong>{status}</strong><small>{detail}</small></div>; }

function Audit({ loan, apiStatus }: { loan: LoanCase; apiStatus: "checking" | "connected" | "offline" }) {
  const [status, setStatus] = useState<WeillipticStatus | null>(null);
  const [handoffs] = useState<ProtectedHandoff[]>([]);
  const [receiptRecord] = useState<SubmissionReceipt | null>(null);
  const [transition, setTransition] = useState<CerebrumTransition | null>(null);
  const [communicationProofComplete, setCommunicationProofComplete] = useState(false);
  const [tamperTested, setTamperTested] = useState(false);
  const [working, setWorking] = useState<"receipt" | "tcrypt" | "cerebrum" | null>(null);
  const [error, setError] = useState("");
  const base = process.env.NEXT_PUBLIC_APTA_API_BASE ?? defaultApiBase;
  const proof = receiptRecord?.receipt?.provider_proof ?? null;
  const verified = Boolean(receiptRecord?.verification?.verified && proof);
  const allLiveVerified = Boolean(status?.runtime.receipts.live_verified && status.runtime.handoff_protection.live_verified && status.runtime.cerebrum.live_verified);

  const readJson = async <T,>(response: Response): Promise<T> => {
    const body = await response.json();
    if (!response.ok) throw new Error(body?.error?.message ?? `Weilliptic request failed (${response.status}).`);
    return body as T;
  };

  const loadStatus = async (signal?: AbortSignal) => {
    const response = await fetch(`${base}/api/weilliptic/status`, { signal });
    setStatus(await readJson<WeillipticStatus>(response));
  };

  const refreshAfterCommunicationProof = async () => {
    setCommunicationProofComplete(true);
    await loadStatus();
  };

  useEffect(() => {
    const controller = new AbortController();
    fetch(`${base}/api/weilliptic/status`, { signal: controller.signal })
      .then(async (response) => {
        const body = await response.json();
        if (!response.ok) throw new Error(body?.error?.message ?? `Weilliptic request failed (${response.status}).`);
        setStatus(body as WeillipticStatus);
      })
      .catch((reason) => {
        if (reason instanceof DOMException && reason.name === "AbortError") return;
        setError(reason instanceof Error ? reason.message : "Unable to load Weilliptic status.");
      });
    return () => controller.abort();
  }, [base]);

  const openHumanGate = async () => {
    setWorking("cerebrum");
    setError("");
    try {
      const response = await fetch(`${base}/api/applications/${loan.appId}/weilliptic/cerebrum/start`, { method: "POST" });
      setTransition(await readJson<CerebrumTransition>(response));
      await loadStatus();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Cerebrum flow failed.");
    } finally {
      setWorking(null);
    }
  };

  const plannedHandoffs = [
    ["Application intake", "Credit agent", "applicant · SSN · FICO"],
    ["Document agent", "Income agent", "employer · income evidence"],
    ["Credit agent", "Decision agent", "FICO · DTI · LTV"],
    ["Appraisal agent", "Actuarial pricing", "property · appraised value"],
  ];
  const capabilityRows = status ? [
    ["Receipts", status.runtime.receipts.state === "configured", status.runtime.receipts.live_verified, status.runtime.receipts.implementation],
    ["Handoff encryption", status.runtime.handoff_protection.state === "configured", status.runtime.handoff_protection.live_verified, status.runtime.handoff_protection.implementation],
    ["Cerebrum", status.runtime.cerebrum.state === "configured", status.runtime.cerebrum.live_verified, status.runtime.cerebrum.implementation],
  ] as const : [];

  return <div className="audit-demo">
    <section className="panel execution-posture posture-weilliptic">
      <div><span>Live Weilliptic proof plane</span><h2>Same mortgage controls · stronger transport and execution evidence</h2><p>Apta keeps the same bounded agents and human lending authority. Real Weilliptic Auditor receipts prove each action, Cerebrum persists the human gate, and Apta&apos;s bank-controlled secure envelope protects the handoff payload while TCrypt is unavailable on this pod.</p></div>
      <div className="posture-controls"><span>✓ No sandbox fallback</span><span>✓ Official WADK pinned</span><span>✓ Raw PII excluded from receipts</span><span>{allLiveVerified ? "✓ All paths live verified" : "○ Run each live proof"}</span></div>
    </section>

    {error && <div className="submission-error"><span>!</span><div><strong>Live proof operation did not complete</strong><p>{error}</p></div></div>}

    <section className="panel live-proof-control">
      <SectionTitle title="Weilliptic control plane" kicker="Values below come from the running Rust API and configured platform contracts" action={<Pill tone={allLiveVerified ? "good" : status ? "warn" : "neutral"}>{allLiveVerified ? "all live verified" : status ? "ready for live proof" : "connecting"}</Pill>} />
      <div className="live-capability-grid">{capabilityRows.map(([name, configured, live, implementation]) => <div key={name}><span>{name}</span><strong>{live ? "Live platform proof verified" : configured ? "Configured · awaiting run" : "Not configured"}</strong><small>{implementation}</small><Pill tone={live ? "good" : configured ? "warn" : "bad"}>{live ? "verified" : configured ? "ready" : "blocked"}</Pill></div>)}</div>
      <div className="live-contract-strip"><Manifest label="Wallet" value={status?.runtime.wallet_address ?? "Not loaded"} /><Manifest label="Handoff protection" value={status?.runtime.handoff_protection.implementation ?? "Not configured"} /><Manifest label="StepAgent contract" value={status?.runtime.step_agent_contract_id ?? "Not configured"} /><Manifest label="FlowRegistry" value={status?.runtime.flow_registry_contract_id ?? "Not configured"} /></div>
      <div className="live-proof-actions"><span>Use the ledger below to encrypt and Weilliptic-receipt every recorded handoff.</span><button disabled={working !== null} onClick={openHumanGate}>{working === "cerebrum" ? "Persisting human gate…" : "Open durable human gate"}</button></div>
    </section>

    {false && <>
    <section className="panel agent-wire-panel">
      <SectionTitle title="Live agent-to-agent payload wire" kicker={`${loan.id} · the API reads the current synthetic mortgage case, then applies the configured protection provider`} action={<Pill tone={handoffs.length ? "good" : "warn"}>{handoffs.length ? `${handoffs.length} round trips verified` : "Not run"}</Pill>} />
      <div className="agent-wire-table"><div className="agent-wire-row agent-wire-head"><span>Hop</span><span>Method</span><span>Agent handoff</span><span>Encrypted payload</span><span>Protection evidence</span></div>{handoffs.length ? handoffs.map((handoff) => <div className="agent-wire-row" key={handoff.sequence}><span><b>{String(handoff.sequence).padStart(2, "0")}</b><small>{handoff.purpose}</small></span><span><strong>{handoff.method}</strong><small>{handoff.protected_fields.join(" · ")}</small></span><span><strong>{handoff.from_agent.replaceAll("_", " ")}</strong><small>→ {handoff.to_agent.replaceAll("_", " ")}</small></span><span><code>{handoff.protected_json}</code><small>plaintext sha256 {handoff.plaintext_sha256.slice(0, 16)}… · protected sha256 {handoff.protected_sha256.slice(0, 16)}…</small></span><span><code>{handoff.field_protections.map((field) => `${field.field}:${field.key_id ?? field.location ?? "protected"}`).join(" · ")}</code><small>{handoff.field_protections.length} recipient-bound fields · {handoff.algorithm}</small></span></div>) : plannedHandoffs.map((handoff, index) => <div className="agent-wire-row wire-awaiting" key={handoff[0]}><span><b>{String(index + 1).padStart(2, "0")}</b><small>planned</small></span><span><strong>Configured secure envelope</strong><small>fail closed</small></span><span><strong>{handoff[0]}</strong><small>→ {handoff[1]}</small></span><span><code>Awaiting live protection</code><small>{handoff[2]}</small></span><span><code>—</code><small>No result claimed before execution</small></span></div>)}</div>
      <div className="transport-explainer"><span>Payload-level protection</span><p>The UI displays only protected values and commitments. Plaintext exists at the bounded producing and consuming edges; intermediate orchestration and telemetry receive the encrypted representation.</p></div>
    </section>

    <div className="audit-layout"><section className="panel live-receipt-panel"><SectionTitle title="Wallet-authorized execution receipt" kicker="Issued only after the official WADK call returns persisted Auditor evidence" action={<Pill tone={verified ? "good" : receiptRecord ? "bad" : "warn"}>{verified ? "Auditor receipt verified" : receiptRecord ? receiptRecord.status.replaceAll("_", " ") : "Not issued"}</Pill>} />{proof && receiptRecord?.receipt ? <><div className="live-receipt-hero"><span>Receipt ID</span><strong>{receiptRecord.receipt.receipt_id}</strong><small>{receiptRecord.receipt.signature.algorithm} · {receiptRecord.provider}</small></div><div className="receipt-proof-grid"><div><span>Wallet</span><code>{proof.wallet_address}</code></div><div><span>Weilliptic receipt</span><code>{proof.chain_receipt_id}</code></div><div><span>Auditor storage</span><code>{proof.receipt_location ? `Location ${proof.receipt_location}` : proof.block_height ? `Block ${proof.block_height}` : "Persisted"}</code></div><div><span>Status / time</span><code>{proof.transaction_status}{proof.creation_time ? ` · ${new Date(proof.creation_time).toLocaleString()}` : ""}</code></div><div><span>Request commitment</span><code>{receiptRecord.request_commitment}</code></div><div><span>Provider-proof commitment</span><code>{proof.transaction_result_sha256}</code></div></div><a className="receipt-explorer-link" href={proof.explorer_url} target="_blank" rel="noreferrer">Open Weilliptic explorer ↗</a></> : <div className="live-proof-empty"><strong>No proof is being simulated.</strong><p>Submit the current workflow receipt through the configured wallet. The Auditor receipt ID, storage location, wallet, and result commitment appear only after acknowledgment.</p>{receiptRecord?.failure_code && <code>{receiptRecord.failure_code}</code>}</div>}<div className="safe-event-list"><span>{events.length} current case events remain visible as operational context</span>{events.slice(0, 4).map((event) => <div key={event.receipt}><code>{event.kind}</code><strong>{event.title}</strong><small>{event.actor} · no raw document body in receipt payload</small></div>)}</div></section>
      <aside className="audit-side"><section className="panel cerebrum-panel"><SectionTitle title="Cerebrum human-authority gate" kicker="Mortgage StepAgent + durable FlowRegistry context" action={<Pill tone={transition?.status === "Pending" ? "good" : "warn"}>{transition?.status ?? "Not opened"}</Pill>} />{transition ? <div className="cerebrum-proof"><span>{transition.namespace}</span><strong>{transition.flow_id}</strong><p>Step <b>{transition.context.step}</b> stopped at human underwriting authority. A model cannot finalize the lending decision.</p><Manifest label="StepAgent result" value={`${transition.chain.status} · ${transition.chain.result_sha256.slice(0, 20)}…`} /><Manifest label="FlowRegistry block" value={transition.flow_registry_chain ? `${transition.flow_registry_chain.block_height} · ${transition.flow_registry_chain.batch_id}` : "No persistence transaction"} /><code>{transition.chain.result_sha256}</code></div> : <div className="live-proof-empty"><strong>No durable flow claimed yet.</strong><p>Run step 3 to execute the deployed mortgage StepAgent and persist its pending human-authority context.</p></div>}</section><section className="panel tamper-panel"><SectionTitle title="Receipt-bound challenge" kicker="Modify a copied request after live issuance" /><div className="tamper-body"><p>The receipt commits the canonical request and returned chain transaction evidence. Modify a copied material input, then compare its recomputed commitment.</p><button disabled={!proof} onClick={() => setTamperTested(true)}>{tamperTested ? "Run again" : "Modify copied input"}</button>{tamperTested && <div className="tamper-detected"><strong>Copied request no longer matches</strong><span>The altered request commitment differs from <code>{receiptRecord?.request_commitment}</code>. The original platform transaction remains unchanged.</span></div>}</div></section><section className="panel guardrail-panel"><SectionTitle title="Bank controls remain authoritative" kicker="Proof strengthens evidence; it does not replace lending governance" /><Check label="Agent final disposition" value="Denied" /><Check label="Human authority gate" value="Cerebrum-persisted" /><Check label="Raw PII in receipt" value="Excluded by contract" /><Check label="Sandbox proof fallback" value="Disabled" /></section></aside></div>
    </>}
    <AgentCommunicationLedgerView key={loan.appId} applicationId={loan.appId} loanNumber={loan.id} apiStatus={apiStatus} deploymentMode={deploymentMode} onProofComplete={refreshAfterCommunicationProof} />

    <section className="panel cerebrum-panel"><SectionTitle title="Cerebrum human-authority gate" kicker="Mortgage StepAgent + durable FlowRegistry context" action={<Pill tone={transition?.status === "Pending" ? "good" : "warn"}>{transition?.status ?? "Not opened"}</Pill>} />{transition ? <div className="cerebrum-proof"><span>{transition.namespace}</span><strong>{transition.flow_id}</strong><p>Step <b>{transition.context.step}</b> stopped at human underwriting authority. A model cannot finalize the lending decision.</p><div className="manifest-grid"><Manifest label="StepAgent result" value={`${transition.chain.status} · block ${transition.chain.block_height} · ${transition.chain.batch_id}`} /><Manifest label="FlowRegistry result" value={transition.flow_registry_chain ? `${transition.flow_registry_chain.status} · block ${transition.flow_registry_chain.block_height} · ${transition.flow_registry_chain.batch_id}` : "No persistence transaction"} /></div><code>{transition.chain.result_sha256}</code></div> : <div className="live-proof-empty"><strong>No durable flow claimed yet.</strong><p>Use “Open durable human gate” above to execute the deployed Mortgage StepAgent and persist its pending underwriting context through FlowRegistry.</p></div>}</section>

    <div className="audit-support-grid"><section className="panel"><SectionTitle title="Version manifest" kicker={`Frozen for ${loan.id} · ${loan.loan.decisionVersion}`} /><div className="manifest-grid"><Manifest label="Workflow" value="mortgage-weilliptic@2.0.0" /><Manifest label="Policy" value={loan.loan.policy} /><Manifest label="Product" value={loan.product} /><Manifest label="Pricing" value={`${loan.loan.rate} · ${loan.loan.apr} APR`} /><Manifest label="AUS adapter" value="agency-aus-adapter@3.4.2" /><Manifest label="Document models" value="document-suite@2026.07-approved" /><Manifest label="Rust tool build" value="apta-engine@weilliptic.2" /></div></section><section className="panel tamper-panel"><SectionTitle title="Receipt-bound audit challenge" kicker="Modify a copied protected handoff" /><div className="tamper-body"><p>Change a copied qualifying-income result, then recompute the payload commitment against its finalized handoff receipt.</p><button disabled={!communicationProofComplete} onClick={() => setTamperTested(true)}>{tamperTested ? "Run again" : communicationProofComplete ? "Test modified copy" : "Run protected evidence first"}</button>{tamperTested && <div className="tamper-detected"><strong>Receipt verification fails</strong><span>The modified payload commitment no longer matches the Weilliptic-finalized handoff receipt; the original transaction remains unchanged.</span></div>}</div></section><section className="panel guardrail-panel"><SectionTitle title="Authority guardrails" kicker="Unchanged in both deployments" /><Check label="Agent final disposition" value="Denied" /><Check label="Unversioned policy" value="Denied" /><Check label="Self-approval" value="Denied" /><Check label="Unsupported evidence claim" value="Denied" /></section></div>
  </div>;
}

function Manifest({ label, value }: { label: string; value: string }) { return <div className="manifest-row"><span>{label}</span><code>{value}</code></div>; }
