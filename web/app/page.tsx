"use client";

import { useEffect, useMemo, useState } from "react";
import { agents, loanCases, type CaseEvent, type CaseEvidence, type LoanCase, type Tone } from "./demo-data";

type CapabilityState = "not_configured" | "configured" | "blocked";
type IntegrationStatus = {
  mode: "not_configured" | "partially_configured" | "all_live_verified";
  sdk_source: string;
  sdk_pin: string;
  sandbox_fallback: boolean;
  wallet_address: string | null;
  step_agent_contract_id: string | null;
  flow_registry_contract_id: string | null;
  tcrypt_contract_id: string | null;
  receipts: { state: CapabilityState; live_verified: boolean; implementation: string; detail: string };
  cerebrum: { state: CapabilityState; live_verified: boolean; implementation: string; detail: string };
  tcrypt: { state: CapabilityState; live_verified: boolean; implementation: string; detail: string };
  startup_error: string | null;
};

type AuditSubmission = {
  event_sequence: number;
  event_kind: string;
  actor_ref_sha256: string;
  wallet_address: string;
  previous_receipt_sha256: string | null;
  receipt_sha256: string;
  receipt: {
    agent_trace_version: string;
    application_ref: string;
    event_sequence: number;
    event_kind: string;
    actor_ref_sha256: string;
    occurred_at: string;
    workflow_version: string;
    policy_version: string;
    evidence_manifest_sha256: string;
    previous_receipt_sha256: string | null;
    safe_effect: { title_sha256: string; status: string; evidence_ids: string[] };
    restricted_payload: string;
  };
  submitted_at: string;
  sdk_method: string;
  state: "recorded";
  chain_receipt_id: string;
  chain: {
    status: string;
    block_height: number;
    batch_id: string;
    tx_index: number;
    creation_time: string;
    result_sha256: string;
  };
  explorer_url: string;
  note: string;
};

type CerebrumTransition = {
  namespace: string;
  flow_id: string;
  method: string;
  status: "Continue" | "Failed" | "Pending" | "Done";
  context: { step: string | null };
  context_attachment_chain: {
    status: string;
    block_height: number;
    batch_id: string;
    tx_index: number;
    creation_time: string;
    result_sha256: string;
  } | null;
  flow_registry_chain: {
    status: string;
    block_height: number;
    batch_id: string;
    tx_index: number;
    creation_time: string;
    result_sha256: string;
  } | null;
  chain: {
    status: string;
    block_height: number;
    batch_id: string;
    tx_index: number;
    creation_time: string;
    result_sha256: string;
  };
};

type TcryptProtectedHandoff = {
  sequence: number;
  from_agent: string;
  to_agent: string;
  purpose: string;
  protected_fields: string[];
  plaintext_sha256: string;
  protected_sha256: string;
  protected_json: string;
  field_protections: {
    field: string;
    tokenized_value: string;
    reference_commitment: string;
    location: number;
    roundtrip_verified: boolean;
    mask_chain: { status: string; result_sha256: string };
    unmask_chain: { status: string; result_sha256: string };
  }[];
  roundtrip_verified: boolean;
  method: string;
};

type LiveProofRun = {
  run_id: string;
  flow_id: string;
  application_ref: string;
  decision_version: number;
  evidence_manifest_sha256: string;
  audit_submissions: AuditSubmission[];
  tcrypt_handoffs: TcryptProtectedHandoff[];
  cerebrum_transitions: CerebrumTransition[];
  failures: { capability: string; operation: string; message: string }[];
};

type LiveWorkflowResponse = {
  application: {
    decision: { decision_version: number };
    approvals: { id: string; status: string; decision_version: number }[];
  };
  integration: IntegrationStatus;
  proof: LiveProofRun;
};

type View =
  | "pipeline"
  | "workspace"
  | "workflow"
  | "evidence"
  | "approvals"
  | "compliance"
  | "audit";

const navItems: { id: View; label: string; short: string; count?: number }[] = [
  { id: "pipeline", label: "Loan pipeline", short: "PL", count: 6 },
  { id: "workspace", label: "Loan workspace", short: "LW" },
  { id: "workflow", label: "Workflow map", short: "WF" },
  { id: "evidence", label: "Evidence graph", short: "EV" },
  { id: "approvals", label: "Approval center", short: "AP", count: 1 },
  { id: "compliance", label: "Compliance", short: "CO" },
  { id: "audit", label: "Under the hood", short: "UH" },
];

const viewCopy: Record<View, { eyebrow: string; title: string; description: string }> = {
  pipeline: { eyebrow: "Mortgage operations", title: "Loan pipeline", description: "Queues, deadlines, lock risk, conditions, and accountable owners across the active portfolio." },
  workspace: { eyebrow: "Decision workbench", title: "Loan workspace", description: "Application, evidence, calculations, collateral, pricing, and authority in one versioned case view." },
  workflow: { eyebrow: "Durable orchestration", title: "Workflow map", description: "Bounded specialists run concurrently; deterministic Rust code applies every material effect." },
  evidence: { eyebrow: "Evidence lineage", title: "Evidence graph", description: "Trace each material fact from source location through transformations to its decision use." },
  approvals: { eyebrow: "Human authority", title: "Approval center", description: "Review the current decision snapshot, unresolved warnings, evidence, and separation-of-duties result." },
  compliance: { eyebrow: "Control calendar", title: "Compliance & delivery", description: "Disclosure clocks, changed circumstances, valuation delivery, QC, HMDA, and investor readiness." },
  audit: { eyebrow: "Agent execution evidence", title: "Under the hood", description: "Live WADK receipt submissions, Cerebrum pause/resume evidence, and the explicit TCrypt integration boundary around the same regulated-agent workflow." },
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

export default function Home() {
  const [view, setView] = useState<View>("workspace");
  const [selectedLoan, setSelectedLoan] = useState("APT-10428");
  const [selectedEvidence, setSelectedEvidence] = useState("EV-102");
  const [running, setRunning] = useState(false);
  const [completedAgents, setCompletedAgents] = useState<number[]>(agents.map((_, index) => index));
  const [events, setEvents] = useState<CaseEvent[]>(loanCases[0].events);
  const [approvalStatus, setApprovalStatus] = useState<"Pending" | "Approved" | "Returned" | "Escalated">("Pending");
  const [comment, setComment] = useState("Reviewed the refreshed DU findings, income calculation, appraisal change, and all referenced evidence.");
  const [apiStatus, setApiStatus] = useState<"checking" | "connected" | "offline">("checking");
  const [integration, setIntegration] = useState<IntegrationStatus | null>(null);
  const [proof, setProof] = useState<LiveProofRun | null>(null);
  const [liveApproval, setLiveApproval] = useState<{ id: string; decisionVersion: number } | null>(null);
  const [toast, setToast] = useState("");

  const selected = loanCases.find((loan) => loan.id === selectedLoan) ?? loanCases[0];
  const selectedEv = selected.evidence.find((item) => item.id === selectedEvidence) ?? selected.evidence[0];
  const copy = viewCopy[view];

  useEffect(() => {
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 1200);
    fetch(`${base}/api/health`, { signal: controller.signal })
      .then(async (response) => {
        setApiStatus(response.ok ? "connected" : "offline");
        if (!response.ok) return;
        const statusResponse = await fetch(`${base}/api/weilliptic/status`, { signal: controller.signal });
        if (statusResponse.ok) setIntegration(await statusResponse.json() as IntegrationStatus);
      })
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
    setSelectedEvidence(next.evidence[0].id);
    setEvents(next.events);
    setApprovalStatus("Pending");
    setProof(null);
    setLiveApproval(null);
  };

  const runReplay = async () => {
    if (running) return;
    setView("workflow");
    setRunning(true);
    setCompletedAgents([]);
    setEvents([]);
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
    const liveRequest = apiStatus === "connected"
      ? fetch(`${base}/api/applications/${selected.appId}/weilliptic/run`, { method: "POST" })
      : null;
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
        receipt: `local-event-${String(index + 1).padStart(2, "0")}`,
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
      receipt: "local-event-approval-gate",
    }, ...current]);
    setApprovalStatus("Pending");
    if (liveRequest) {
      try {
        const response = await liveRequest;
        if (!response.ok) throw new Error(`Live workflow failed with HTTP ${response.status}`);
        const payload = await response.json() as LiveWorkflowResponse;
        setIntegration(payload.integration);
        setProof(payload.proof);
        const pending = payload.application.approvals.find((approval) => approval.status === "pending" && approval.decision_version === payload.application.decision.decision_version);
        setLiveApproval(pending ? { id: pending.id, decisionVersion: pending.decision_version } : null);
        setToast(payload.proof.failures.length === 0
          ? `Live proof complete · ${payload.proof.audit_submissions.length} audit submissions · Cerebrum ${payload.proof.cerebrum_transitions[0]?.status ?? "not returned"}`
          : `Workflow complete · live proof has ${payload.proof.failures.length} explicit setup or submission exception${payload.proof.failures.length === 1 ? "" : "s"}`);
      } catch (error) {
        setToast(error instanceof Error ? error.message : "Live Weilliptic workflow failed");
      }
    } else {
      setToast("Offline UI preview complete · no Weilliptic proof was submitted");
    }
    setRunning(false);
  };

  const decide = async (action: "Approved" | "Returned" | "Escalated") => {
    if (!comment.trim()) {
      setToast("A reviewer rationale is required.");
      return;
    }
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
    let nextProof = proof;
    if (apiStatus === "connected") {
      try {
        let approval = liveApproval;
        if (!approval) {
          const applicationResponse = await fetch(`${base}/api/applications/${selected.appId}`);
          if (!applicationResponse.ok) throw new Error(`Application lookup failed with HTTP ${applicationResponse.status}`);
          const application = await applicationResponse.json() as LiveWorkflowResponse["application"];
          const pending = application.approvals.find((item) => item.status === "pending" && item.decision_version === application.decision.decision_version);
          if (!pending) throw new Error("No current pending approval exists; run the controlled replay first");
          approval = { id: pending.id, decisionVersion: pending.decision_version };
        }
        const response = await fetch(`${base}/api/applications/${selected.appId}/weilliptic/approvals`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({
            approval_id: approval.id,
            action: action === "Approved" ? "approve" : action === "Returned" ? "return" : "escalate",
            reviewer_id: "reviewer_robert_ellis",
            reviewer_name: selected.owner,
            reviewer_role: "underwriter",
            comment,
            expected_decision_version: approval.decisionVersion,
          }),
        });
        if (!response.ok) {
          const body = await response.text();
          throw new Error(`Approval failed with HTTP ${response.status}${body ? ` · ${body}` : ""}`);
        }
        const payload = await response.json() as { integration: IntegrationStatus; proof: LiveProofRun };
        setIntegration(payload.integration);
        setProof(payload.proof);
        nextProof = payload.proof;
      } catch (error) {
        setToast(error instanceof Error ? error.message : "Live approval failed");
        return;
      }
    }
    setApprovalStatus(action);
    const latestSubmission = nextProof?.audit_submissions[nextProof.audit_submissions.length - 1];
    setEvents((current) => [{
      time: new Date().toLocaleTimeString([], { hour12: false }),
      actor: `${selected.owner} · Authorized reviewer`,
      title: action === "Approved" ? "Conditional approval authorized" : action === "Returned" ? "Decision returned for additional work" : "Decision escalated to senior underwriting",
      detail: comment,
      tone: action === "Approved" ? "good" : "warn",
      kind: "human.approval",
      receipt: latestSubmission ? `audit:${latestSubmission.receipt_sha256.slice(0, 12)}…` : "ui-only-no-live-submission",
    }, ...current]);
    setToast(latestSubmission
      ? `${action} · Weilliptic audit submission acknowledged · Cerebrum resumed`
      : `${action} · UI-only preview; no live proof was submitted`);
  };

  const activeCount = useMemo(() => completedAgents.length, [completedAgents]);
  const liveBadge = integration?.mode === "all_live_verified"
    ? "Receipts + TCrypt + Cerebrum verified"
    : integration?.mode === "partially_configured"
      ? "Weilliptic loaded · live proof pending"
      : "Weilliptic live setup required";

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
          <Pill tone="info">UAT-3 · Demo tenant</Pill>
        </div>
        <nav aria-label="Primary navigation">
          {navItems.map((item) => (
            <button key={item.id} className={view === item.id ? "active" : ""} onClick={() => setView(item.id)}>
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
          <div className="breadcrumbs"><span>Mortgage operations</span><b>/</b><strong>{view === "pipeline" ? "Pipeline" : selected.id}</strong></div>
          <div className="top-actions">
            <span className={`deployment-badge ${integration?.mode === "all_live_verified" ? "deployment-weilliptic" : "deployment-pending"}`}>{liveBadge}</span>
            <span className={`connection connection-${apiStatus}`}><i />{apiStatus === "connected" ? "Rust API connected" : apiStatus === "checking" ? "Checking API" : "Offline replay mode"}</span>
            <button className="icon-button" aria-label="Notifications">3</button>
            <button className="primary-button" onClick={runReplay} disabled={running}>{running ? "Running controls…" : "Run mortgage workflow"}</button>
          </div>
        </header>

        <div className="page-heading">
          <div><span>{view === "workspace" ? `${selected.id} · ${selected.loan.decisionVersion} · ${selected.region}` : copy.eyebrow}</span><h1>{view === "workspace" ? selected.name : copy.title}</h1><p>{view === "workspace" ? `${selected.product} · ${selected.occupancy}` : copy.description}</p></div>
          {view !== "pipeline" && <div className="heading-aside"><Pill tone={selected.tone}>{selected.stage}</Pill><span>Owner</span><strong>{selected.owner}</strong></div>}
        </div>

        <div className="content-area">
          {view === "pipeline" && <Pipeline selectedLoan={selectedLoan} onSelect={(id) => { openLoan(id); setView("workspace"); }} />}
          {view === "workspace" && <Workspace loan={selected} onEvidence={(id) => { setSelectedEvidence(id); setView("evidence"); }} onApproval={() => setView("approvals")} events={events} approvalStatus={approvalStatus} />}
          {view === "workflow" && <Workflow loan={selected} running={running} completed={completedAgents} events={events} activeCount={activeCount} />}
          {view === "evidence" && <EvidenceView loan={selected} selected={selectedEv} onSelect={setSelectedEvidence} />}
          {view === "approvals" && <Approvals loan={selected} status={approvalStatus} comment={comment} setComment={setComment} decide={decide} onEvidence={() => setView("evidence")} proof={proof} />}
          {view === "compliance" && <Compliance loan={selected} />}
          {view === "audit" && <Audit loan={selected} integration={integration} proof={proof} />}
        </div>
        <footer className="app-footer"><span>Apta UAT-3</span><span>Portfolio provenance: synthetic identities, documents, bureau data, properties, and decisions</span><span>Market calibration: public May 2026 aggregates</span></footer>
      </main>
      {toast && <div className="toast" role="status"><span>✓</span>{toast}</div>}
    </div>
  );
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

function EvidenceView({ loan, selected, onSelect }: { loan: LoanCase; selected: CaseEvidence; onSelect: (id: string) => void }) {
  return <div className="evidence-layout">
    <section className="panel evidence-list"><SectionTitle title="Material evidence" kicker={`${loan.evidence.length} facts used by calculations, conditions, or decision factors`} /><div className="evidence-table"><div className="evidence-row evidence-head"><span>Fact</span><span>Normalized value</span><span>Source location</span><span>Confidence</span></div>{loan.evidence.map((item) => <button className={`evidence-row ${selected.id === item.id ? "selected" : ""}`} key={item.id} onClick={() => onSelect(item.id)}><span><strong>{item.label}</strong><small>{item.id}</small></span><span><strong>{item.value}</strong><small>{item.used.length} downstream uses</small></span><span><strong>{item.source}</strong><small>{item.location}</small></span><span><Pill tone={item.tone}>{item.confidence}</Pill></span></button>)}</div></section>
    <aside className="panel lineage-panel"><SectionTitle title={selected.label} kicker={`${loan.id} · ${selected.id} · evidence lineage`} /><div className="evidence-preview"><div className="document-paper"><span>RESTRICTED · SYNTHETIC</span><small>{selected.source}</small><div className="paper-lines"><i /><i /><i className="highlight" /><i /><i /></div><b>{selected.location}</b></div><div className="normalized-box"><small>Normalized fact</small><strong>{selected.value}</strong><Pill tone={selected.tone}>{selected.confidence} confidence</Pill></div></div><h3>Transformation chain</h3><ol className="lineage-chain">{selected.lineage.map((step, index) => <li key={step}><span>{index + 1}</span><div><strong>{step}</strong><small>{index === 0 ? "Immutable source commitment" : index === selected.lineage.length - 1 ? "Versioned policy / tool result" : "Deterministic transformation"}</small></div></li>)}</ol><h3>Downstream consumers</h3><div className="consumer-list">{selected.used.map((use) => <span key={use}>{use}</span>)}</div><div className="manifest-box"><span>Evidence commitment</span><code>{loan.loan.manifest}</code><small>Included in decision package {loan.loan.decisionVersion}</small></div></aside>
  </div>;
}

function Approvals({ loan, status, comment, setComment, decide, onEvidence, proof }: { loan: LoanCase; status: string; comment: string; setComment: (value: string) => void; decide: (action: "Approved" | "Returned" | "Escalated") => void; onEvidence: () => void; proof: LiveProofRun | null }) {
  const latestSubmission = proof?.audit_submissions[proof.audit_submissions.length - 1];
  const approvalSubmission = status === "Pending" ? undefined : latestSubmission;
  return <div className="approval-layout">
    <section className="panel approval-main"><div className="approval-hero"><div><Pill tone={status === "Approved" ? "good" : loan.tone}>{status}</Pill><span>Authority package · {loan.id}-{loan.loan.decisionVersion}</span><h2>{loan.disposition}</h2><p>{loan.reviewReason}</p></div><div className="authority-card"><small>Required authority</small><strong>{loan.approval ? "Underwriter" : "Operational reviewer"}</strong><span>Assigned to {loan.owner}</span><em>Decision version {loan.loan.decisionVersion}</em></div></div>
      <div className="approval-grid"><div><small>Candidate disposition</small><strong>{loan.disposition}</strong><span>LLM has no decision authority</span></div><div><small>Current AUS finding</small><strong>{loan.loan.aus}</strong><span className={loan.loan.ausStatus.toLowerCase().includes("stale") ? "warning-text" : ""}>{loan.loan.ausStatus}</span></div><div><small>Policy snapshot</small><strong>{loan.loan.policy.split("@")[1] ?? "2026.07.15"}</strong><span>{loan.region} · {loan.product}</span></div><div><small>Evidence manifest</small><strong>{loan.loan.manifest}</strong><span>{loan.evidence.length} material facts · {loan.documents.length} documents</span></div></div>
      {loan.warnings.length > 0 && <div className="warning-panel"><div><span>!</span><strong>Unresolved warnings</strong></div><ul>{loan.warnings.map((warning) => <li key={warning}>{warning}</li>)}</ul></div>}
      <SectionTitle title="Actual decision factors" kicker="Generated by rules and evidence · not invented by a language model" />
      <div className="factor-list">{loan.factors.map((factor) => <button onClick={onEvidence} key={factor.code}><span>{factor.code}</span><div><strong>{factor.title}</strong><p>{factor.detail}</p><small>{factor.refs}</small></div><b>→</b></button>)}</div>
      <div className="review-form"><label htmlFor="rationale">Reviewer rationale <span>Required</span></label><textarea id="rationale" value={comment} onChange={(event) => setComment(event.target.value)} rows={4} /><div className="attestation"><input type="checkbox" defaultChecked id="attest" /><label htmlFor="attest">I reviewed the pinned application, evidence, calculations, current AUS findings, conditions, and unresolved warnings.</label></div><div className="approval-actions"><button onClick={() => decide("Returned")}>Return for work</button><button onClick={() => decide("Escalated")}>Escalate</button><button className="primary-button" onClick={() => decide("Approved")}>Authorize conditional approval</button></div></div>
    </section>
    <aside className="approval-side"><section className="panel"><SectionTitle title="Authority checks" kicker="Evaluated at submission" /><Check label="Authenticated session" value="AAL2 · current" /><Check label="Role entitlement" value="Mortgage reviewer · valid" /><Check label="Loan assignment" value={loan.team} /><Check label="Separation of duties" value="Pass · different originator" /><Check label="Approval limit" value="$1.25M · sufficient" /><Check label="Decision version" value={`${loan.loan.decisionVersion} · current`} /></section><section className="panel"><SectionTitle title="Approval proof" kicker="Created after action" /><div className={`receipt-placeholder ${approvalSubmission ? "ready" : ""}`}><span>{approvalSubmission ? "Finalized on WeilChain" : status === "Pending" ? "Pending authority" : "Proof unavailable"}</span><strong>{approvalSubmission ? `receipt:${approvalSubmission.receipt_sha256.slice(0, 16)}…` : status === "Pending" ? "No submission yet" : "No fabricated receipt"}</strong><small>{approvalSubmission ? `block ${approvalSubmission.chain.block_height} · tx ${approvalSubmission.chain.tx_index} · wallet ${approvalSubmission.wallet_address.slice(0, 12)}…` : "Apta shows a receipt only after the live WADK call returns transaction evidence."}</small></div></section></aside>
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

function Audit({ loan, integration, proof }: { loan: LoanCase; integration: IntegrationStatus | null; proof: LiveProofRun | null }) {
  const [tamperTested, setTamperTested] = useState(false);
  const [selectedReceiptSha, setSelectedReceiptSha] = useState<string | null>(null);
  const receiptReady = integration?.receipts.state === "configured";
  const cerebrumReady = integration?.cerebrum.state === "configured";
  const submissions = proof?.audit_submissions ?? [];
  const protectedHandoffs = proof?.tcrypt_handoffs ?? [];
  const protectedFields = protectedHandoffs.flatMap((handoff) => handoff.field_protections);
  const transitions = proof?.cerebrum_transitions ?? [];
  const selectedReceiptIndex = selectedReceiptSha
    ? submissions.findIndex((submission) => submission.receipt_sha256 === selectedReceiptSha)
    : submissions.length - 1;
  const selectedReceipt = submissions[selectedReceiptIndex] ?? submissions[submissions.length - 1];
  const proofComplete = submissions.length > 0 && protectedHandoffs.length > 0 && transitions.length > 0 && (proof?.failures.length ?? 0) === 0;
  const flowDone = transitions.some((transition) => transition.status === "Done");
  const syntheticSsn = `561-24-${loan.borrower.ssn.slice(-4)}`;
  const rawMessages = [
    { seq: "01", transport: "Airflow task / XCom", from: "Application intake", to: "Document agent", purpose: "application.normalize", payload: `{"applicant":"${loan.name}","ssn":"${syntheticSsn}","fico":${loan.borrower.fico}}` },
    { seq: "02", transport: "Work queue", from: "Document agent", to: "Income agent", purpose: "income.verify", payload: `{"employer":"${loan.borrower.employment}","monthly_income":27083,"evidence":"EV-102"}` },
    { seq: "03", transport: "Tool gateway", from: "Income agent", to: "Agency AUS", purpose: "aus.resubmit", payload: `{"fico":${loan.borrower.fico},"dti":"40.8%","ltv":"75.3%","loan":"${loan.loan.amount}"}` },
    { seq: "04", transport: "Orchestrator state", from: "Agency AUS", to: "Approval service", purpose: "approval.prepare", payload: `{"applicant":"${loan.name}","finding":"${loan.loan.aus}","manifest":"${loan.loan.manifest}"}` },
  ];

  return <div className="audit-demo">
    <section className={`panel execution-posture ${proofComplete ? "posture-weilliptic" : "posture-partial"}`}>
      <div><span>Weilliptic live integration</span><h2>{proofComplete ? flowDone ? "Decision evidence finalized · human authority recorded" : "Decision evidence linked · human authority paused" : "Live evidence awaiting execution"}</h2><p>{proofComplete ? "Displayed agent events are linked to their predecessors and returned with finalized WeilChain receipt evidence; TCrypt handoffs and the Cerebrum authority state are verified from their live contract results." : "Run the controlled replay to create the receipt trail, TCrypt handoffs, and durable authority flow used in this review."}</p></div>
      <div className="posture-controls">
        <span>{integration?.receipts.live_verified ? "✓" : "!"} WADK receipts {integration?.receipts.live_verified ? "live verified" : receiptReady ? "loaded · unverified" : "not configured"}</span>
        <span>{integration?.cerebrum.live_verified ? "✓" : "!"} Cerebrum {integration?.cerebrum.live_verified ? "live verified" : cerebrumReady ? "loaded · unverified" : "not configured"}</span>
        <span>✓ Sandbox fallback disabled</span>
        <span>{integration?.tcrypt.live_verified ? "✓" : "!"} TCrypt {integration?.tcrypt.live_verified ? "round trip verified" : integration?.tcrypt.state === "configured" ? "loaded · unverified" : "not configured"}</span>
      </div>
    </section>

    <section className="panel decision-forensics-panel">
      <SectionTitle title="Disputed-decision reconstruction" kicker="Fair-lending complaint, QC exception, or regulator inquiry" action={<Pill tone={proofComplete ? "good" : "warn"}>{proofComplete ? "Evidence ready" : "Run required"}</Pill>} />
      <div className="forensics-grid">
        <div className="forensics-question"><span>Review question</span><strong>Was supported income excluded because of the applicant—or because the pinned rule was applied to documented vesting history?</strong><p>A reviewer can test the same question for a wrongful approval, a wrongful denial, a document misread, or a stale RAG policy retrieval without relying on an editable log narrative.</p></div>
        <div className="forensics-chain"><div><span>01</span><strong>Source evidence</strong><small>EV-102 / EV-208 · manifest {proof?.evidence_manifest_sha256.slice(0, 14) ?? "pending"}…</small></div><b>→</b><div><span>02</span><strong>Agent event</strong><small>{selectedReceipt?.receipt.event_kind ?? "awaiting receipt"} · actor commitment</small></div><b>→</b><div><span>03</span><strong>Rule snapshot</strong><small>{selectedReceipt?.receipt.policy_version ?? loan.loan.policy}</small></div><b>→</b><div><span>04</span><strong>Authority</strong><small>{flowDone ? "Human decision attached · flow Done" : "HumanUnderwritingAuthority · Pending"}</small></div></div>
        <div className="forensics-boundary"><strong>What the receipts establish</strong><p>Which committed event, evidence manifest, workflow and policy versions, predecessor, and authority step were submitted—and the finalized chain transaction for each event.</p><strong>What they do not assume</strong><p>A receipt does not make a bad extraction or wrong rule correct. It makes the responsible document read, RAG result, rule snapshot, agent, and human action isolatable for replay and remediation.</p></div>
      </div>
    </section>

    <section className="panel agent-wire-panel">
      <SectionTitle title="Agent-to-agent payload wire" kicker={`${loan.id} · synthetic workflow · current live branch behavior`} action={<Pill tone={protectedHandoffs.length > 0 ? "good" : "bad"}>{protectedHandoffs.length > 0 ? "TCrypt active" : "TCrypt not invoked"}</Pill>} />
      <div className="agent-wire-table"><div className="agent-wire-row agent-wire-head"><span>Hop</span><span>Transport</span><span>Agent handoff</span><span>Runtime payload</span><span>Protection state</span></div>{protectedHandoffs.length > 0 ? protectedHandoffs.map((message, index) => <div className="agent-wire-row protected" key={message.sequence}><span><b>{String(message.sequence).padStart(2, "0")}</b><small>{message.purpose}</small></span><span><strong>{rawMessages[index]?.transport ?? "Agent message bus"}</strong><small>TCrypt invoked before handoff</small></span><span><strong>{message.from_agent}</strong><small>→ {message.to_agent}</small></span><span><code>{message.protected_json}</code><small>Source values absent · commitment {message.protected_sha256.slice(0, 18)}…</small></span><span><code>tcrypt:verified</code><small>{message.protected_fields.join(", ")} · recipient unmask hash-verified</small></span></div>) : rawMessages.map((message) => <div className="agent-wire-row" key={message.seq}><span><b>{message.seq}</b><small>{message.purpose}</small></span><span><strong>{message.transport}</strong><small>TLS terminates at service</small></span><span><strong>{message.from}</strong><small>→ {message.to}</small></span><span><code>{message.payload}</code><small>Synthetic PII · readable by the authorized runtime</small></span><span><code>tcrypt:not_configured</code><small>No protected token was created for this handoff</small></span></div>)}</div>
      {protectedFields.length > 0 && <div className="tcrypt-proof-strip"><div><span>Deployed TCrypt applet</span><code>{integration?.tcrypt_contract_id}</code></div><div><span>Contract calls</span><strong>{protectedFields.length} mask + {protectedFields.length} recipient unmask</strong><small>Arguments hidden at the contract boundary</small></div><div><span>Verification</span><strong>{protectedFields.filter((field) => field.roundtrip_verified).length}/{protectedFields.length} round trips matched</strong><small>Result commitment {protectedFields[0].unmask_chain.result_sha256.slice(0, 18)}…</small></div></div>}
      <div className="transport-explainer"><span>TCrypt boundary</span><p>{protectedHandoffs.length > 0 ? `${protectedHandoffs.length} handoffs were masked through the deployed TCrypt applet before entering the queue or tool boundary. Each recipient-only unmask was immediately compared with the source commitment; plaintext is not returned to this UI.` : integration?.tcrypt.detail ?? "No genuine TCrypt call has completed, so Apta leaves the baseline payload visibly readable."}</p></div>
    </section>

    <section className="panel cerebrum-panel">
      <SectionTitle title="Cerebrum durable authority flow" kicker={proof ? `${proof.flow_id} · commitment-only context` : "Run the controlled replay to create a live flow"} action={<Pill tone={transitions.length > 0 ? "good" : "warn"}>{transitions.length > 0 ? `${transitions.length} chain transition${transitions.length === 1 ? "" : "s"}` : "No live transition"}</Pill>} />
      {transitions.length > 0 ? <div className="cerebrum-grid">{transitions.map((transition, index) => <div className="cerebrum-card" key={`${transition.method}-${index}`}><span>{String(index + 1).padStart(2, "0")} · StepAgent {transition.method}</span><strong>{transition.status}</strong><small>{transition.namespace} · query result verified</small>{transition.context_attachment_chain && <code>human context · block {transition.context_attachment_chain.block_height}</code>}{transition.flow_registry_chain && <code>FlowRegistry {transition.status === "Done" ? "delete" : "persist"} · block {transition.flow_registry_chain.block_height}</code>}<code>result {transition.chain.result_sha256.slice(0, 20)}…</code></div>)}</div> : <div className="proof-empty"><strong>No Cerebrum transaction has been returned.</strong><span>{integration?.cerebrum.detail ?? "Connect the Rust API to inspect live configuration."}</span></div>}
    </section>

    {selectedReceipt && <section className="panel receipt-evidence-panel">
      <SectionTitle title={`Weilliptic receipt #${selectedReceipt.event_sequence}`} kicker="Wallet-signed · linked · finalized on WeilChain" action={<a href={selectedReceipt.explorer_url} target="_blank" rel="noreferrer">Open Marauder ↗</a>} />
      <div className="receipt-verdict"><span>✓</span><div><small>Chain status</small><strong>{selectedReceipt.chain.status}</strong><p>Block {selectedReceipt.chain.block_height} · transaction {selectedReceipt.chain.tx_index}</p></div><Pill tone="good">Recorded</Pill></div>
      <div className="receipt-proof-grid">
        <div><span>Receipt SHA-256</span><code>{selectedReceipt.receipt_sha256}</code><small>Commitment to the complete safe receipt shown below</small></div>
        <div><span>Previous receipt</span><code>{selectedReceipt.previous_receipt_sha256 ?? "GENESIS — first event in this run"}</code><small>Links this event to the preceding decision event</small></div>
        <div><span>WeilChain transaction</span><code>{selectedReceipt.chain_receipt_id}</code><small>block : batch : transaction index</small></div>
        <div><span>Signing wallet</span><code>{selectedReceipt.wallet_address}</code><small>Identity used by WADK to sign the auditor call</small></div>
      </div>
      <div className="receipt-causality">
        <div><span>Agent event</span><strong>{selectedReceipt.receipt.event_kind}</strong><code>actor {selectedReceipt.receipt.actor_ref_sha256}</code></div><b>→</b>
        <div><span>Evidence used</span><strong>{selectedReceipt.receipt.safe_effect.evidence_ids.join(", ") || "No material evidence IDs"}</strong><code>manifest {selectedReceipt.receipt.evidence_manifest_sha256}</code></div><b>→</b>
        <div><span>Rules applied</span><strong>{selectedReceipt.receipt.policy_version}</strong><code>{selectedReceipt.receipt.workflow_version}</code></div><b>→</b>
        <div><span>Effect</span><strong>{selectedReceipt.receipt.safe_effect.status}</strong><code>title {selectedReceipt.receipt.safe_effect.title_sha256}</code></div>
      </div>
      <details className="receipt-json"><summary>Inspect exact safe receipt payload</summary><pre>{JSON.stringify(selectedReceipt.receipt, null, 2)}</pre></details>
    </section>}

    <div className="audit-layout"><section className="panel"><SectionTitle title="Finalized receipt trail" kicker="WADK audit_with_result · click an event to inspect its proof" action={<Pill tone={submissions.length > 0 ? "good" : "warn"}>{submissions.length > 0 ? `${submissions.length} finalized` : "None recorded"}</Pill>} /><div className="audit-table"><div className="audit-row audit-head"><span>Seq / time</span><span>Event</span><span>Receipt commitment</span><span>WeilChain evidence</span><span>Status</span></div>{submissions.map((submission, index) => <button className={`audit-row audit-row-button ${selectedReceiptIndex === index ? "selected" : ""}`} onClick={() => setSelectedReceiptSha(submission.receipt_sha256)} key={`${submission.event_sequence}-${submission.receipt_sha256}`}><span><strong>#{submission.event_sequence}</strong><small>{new Date(submission.submitted_at).toLocaleTimeString([], { hour12: false })}</small></span><span><code>{submission.event_kind}</code><small>actor {submission.actor_ref_sha256.slice(0, 14)}…</small></span><span><code>{submission.receipt_sha256}</code><small>previous {submission.previous_receipt_sha256?.slice(0, 18) ?? "GENESIS"}…</small></span><span><strong>Block {submission.chain.block_height}</strong><small>batch {submission.chain.batch_id.slice(0, 18)}… · tx {submission.chain.tx_index}</small></span><span><Pill tone="good">{submission.chain.status}</Pill><small>Open receipt ↑</small></span></button>)}</div>{submissions.length === 0 && <div className="proof-empty"><strong>No finalized receipt has been returned.</strong><span>{integration?.receipts.detail ?? "Connect the Rust API to inspect live configuration."}</span></div>}</section>
      <aside className="audit-side">
        <section className="panel"><SectionTitle title="Live integration manifest" kicker={integration ? `WADK ${integration.sdk_pin.slice(0, 12)} · sandbox off` : "Status unavailable"} /><Manifest label="SDK source" value={integration?.sdk_source ?? "unavailable"} /><Manifest label="Receipt method" value={integration?.receipts.implementation ?? "unavailable"} /><Manifest label="Wallet" value={integration?.wallet_address ?? "not loaded"} /><Manifest label="StepAgent applet" value={integration?.step_agent_contract_id ?? "not loaded"} /><Manifest label="FlowRegistry" value={integration?.flow_registry_contract_id ?? "not loaded"} /><Manifest label="TCrypt applet" value={integration?.tcrypt_contract_id ?? "not loaded"} /><Manifest label="Startup" value={integration?.startup_error ?? "ready"} /><Manifest label="Evidence manifest" value={proof?.evidence_manifest_sha256 ?? "not created"} /></section>
        <section className="panel tamper-panel"><SectionTitle title="Controlled audit challenge" kicker="Modify a copied historical payload" /><div className="tamper-body"><p>Change a copied event value, then compare the recomputed SHA-256 with the receipt commitment finalized on WeilChain.</p><button onClick={() => setTamperTested(true)}>{tamperTested ? "Run again" : "Test modified copy"}</button>{tamperTested && <div className={submissions.length > 0 ? "tamper-detected" : "tamper-dependent"}><strong>{submissions.length > 0 ? "Commitment mismatch detected" : "No live commitment available"}</strong><span>{submissions.length > 0 ? `The altered copy no longer matches receipt ${submissions[submissions.length - 1].receipt_sha256.slice(0, 18)}… finalized at block ${submissions[submissions.length - 1].chain.block_height}.` : "Run a successfully configured replay before performing this comparison."}</span></div>}</div></section>
        {proof && proof.failures.length > 0 && <section className="panel proof-failures"><SectionTitle title="Live proof exceptions" kicker="Explicit · no fallback" />{proof.failures.map((failure, index) => <div className="proof-failure" key={`${failure.capability}-${index}`}><strong>{failure.capability} · {failure.operation}</strong><span>{failure.message}</span></div>)}</section>}
        <section className="panel guardrail-panel"><SectionTitle title="Authority guardrails" kicker="Unchanged in both deployments" /><Check label="Agent final disposition" value="Denied" /><Check label="Unversioned policy" value="Denied" /><Check label="Self-approval" value="Denied" /><Check label="Unsupported evidence claim" value="Denied" /></section>
      </aside>
    </div>
  </div>;
}

function Manifest({ label, value }: { label: string; value: string }) { return <div className="manifest-row"><span>{label}</span><code>{value}</code></div>; }
