"use client";

import { useEffect, useMemo, useState } from "react";
import { agents, loanCases, type CaseEvent, type CaseEvidence, type LoanCase, type Tone } from "./demo-data";

const deploymentMode: "baseline" | "weilliptic" = "weilliptic";

type View =
  | "pipeline"
  | "workspace"
  | "workflow"
  | "comparison"
  | "evidence"
  | "approvals"
  | "compliance"
  | "audit";

const navItems: { id: View; label: string; short: string; count?: number }[] = [
  { id: "pipeline", label: "Loan pipeline", short: "PL", count: 6 },
  { id: "workspace", label: "Loan workspace", short: "LW" },
  { id: "workflow", label: "Workflow map", short: "WF" },
  { id: "comparison", label: "Trust comparison", short: "WC" },
  { id: "evidence", label: "Evidence graph", short: "EV" },
  { id: "approvals", label: "Approval center", short: "AP", count: 1 },
  { id: "compliance", label: "Compliance", short: "CO" },
  { id: "audit", label: "Under the hood", short: "UH" },
];

const viewCopy: Record<View, { eyebrow: string; title: string; description: string }> = {
  pipeline: { eyebrow: "Mortgage operations", title: "Loan pipeline", description: "Queues, deadlines, lock risk, conditions, and accountable owners across the active portfolio." },
  workspace: { eyebrow: "Decision workbench", title: "Loan workspace", description: "Application, evidence, calculations, collateral, pricing, and authority in one versioned case view." },
  workflow: { eyebrow: "Durable orchestration", title: "Workflow map", description: "Bounded specialists run concurrently; deterministic Rust code applies every material effect." },
  comparison: { eyebrow: "Executive control comparison", title: "Same agents. Different proof.", description: "The left lane reflects how regulated agents are commonly deployed today. The right lane adds Weilliptic receipts and TCrypt without changing the decision logic." },
  evidence: { eyebrow: "Evidence lineage", title: "Evidence graph", description: "Trace each material fact from source location through transformations to its decision use." },
  approvals: { eyebrow: "Human authority", title: "Approval center", description: "Review the current decision snapshot, unresolved warnings, evidence, and separation-of-duties result." },
  compliance: { eyebrow: "Control calendar", title: "Compliance & delivery", description: "Disclosure clocks, changed circumstances, valuation delivery, QC, HMDA, and investor readiness." },
  audit: { eyebrow: "Agent execution evidence", title: "Under the hood", description: deploymentMode === "weilliptic" ? "TCrypt-protected handoffs and signed, linked receipts around the same regulated-agent workflow." : "Conventional protected infrastructure with readable task payloads and institution-controlled execution logs." },
};

type ReceiptComparisonPayload = {
  integration?: { mode?: string };
  weilliptic?: {
    receipt_count?: number;
    receipts?: Array<{
      receipt_id?: string;
      content_commitment_sha256?: string;
      wallet_address?: string;
      signature_base64url?: string;
      tcrypt?: { envelope_id?: string; algorithm?: string; ciphertext_base64url?: string; aad_sha256?: string; plaintext_sha256?: string };
      cerebrum?: { run_status?: string; current_step?: string };
      anchor?: { state?: string; transaction_hash?: string | null };
      verification?: { signature_valid?: boolean; tcrypt_reveal_valid?: boolean };
    }>;
  };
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
  const [comparisonRunning, setComparisonRunning] = useState(false);
  const [comparisonStep, setComparisonStep] = useState(6);
  const [comparisonPayload, setComparisonPayload] = useState<ReceiptComparisonPayload | null>(null);
  const [toast, setToast] = useState("");

  const selected = loanCases.find((loan) => loan.id === selectedLoan) ?? loanCases[0];
  const selectedEv = selected.evidence.find((item) => item.id === selectedEvidence) ?? selected.evidence[0];
  const copy = viewCopy[view];

  useEffect(() => {
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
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
    setSelectedEvidence(next.evidence[0].id);
    setEvents(next.events);
    setApprovalStatus("Pending");
  };

  const runReplay = async () => {
    if (running) return;
    setView("workflow");
    setRunning(true);
    setCompletedAgents([]);
    setEvents([]);
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
    const workflowRequest = apiStatus === "connected"
      ? fetch(`${base}/api/applications/${selected.appId}/run`, { method: "POST" }).catch(() => undefined)
      : null;
    for (let index = 0; index < agents.length; index += 1) {
      await new Promise((resolve) => window.setTimeout(resolve, index < 2 ? 180 : 260));
      setCompletedAgents((current) => [...current, index]);
      const agent = agents[index];
      setEvents((current) => [{
        time: new Date().toLocaleTimeString([], { hour12: false }),
        actor: agent.name,
        title: `${agent.name} replay completed`,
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
    await workflowRequest;
    if (apiStatus === "connected") {
      fetch(`${base}/api/applications/${selected.appId}/receipt-comparison`)
        .then((response) => response.ok ? response.json() : Promise.reject(new Error("receipt evidence unavailable")))
        .then((payload: ReceiptComparisonPayload) => setComparisonPayload(payload))
        .catch(() => setComparisonPayload(null));
    }
    setApprovalStatus("Pending");
    setRunning(false);
    setToast("Controlled replay complete · human authority preserved");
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

  const runComparison = async () => {
    if (comparisonRunning) return;
    setView("comparison");
    setComparisonRunning(true);
    setComparisonStep(0);
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
    if (apiStatus === "connected") {
      fetch(`${base}/api/applications/${selected.appId}/receipt-comparison`)
        .then((response) => response.ok ? response.json() : Promise.reject(new Error("comparison unavailable")))
        .then((payload: ReceiptComparisonPayload) => setComparisonPayload(payload))
        .catch(() => setComparisonPayload(null));
    }
    for (let index = 1; index <= 6; index += 1) {
      await new Promise((resolve) => window.setTimeout(resolve, 360));
      setComparisonStep(index);
    }
    setComparisonRunning(false);
    setToast("Evidence comparison complete · regulator-ready proof packet assembled");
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
            <span className={`deployment-badge deployment-${deploymentMode}`}>{deploymentMode === "weilliptic" ? "Weilliptic proof layer" : "Current architecture"}</span>
            <span className={`connection connection-${apiStatus}`}><i />{apiStatus === "connected" ? "Rust API connected" : apiStatus === "checking" ? "Checking API" : "Offline replay mode"}</span>
            <button className="icon-button" aria-label="Notifications">3</button>
            <button className="primary-button" onClick={view === "comparison" ? runComparison : runReplay} disabled={running || comparisonRunning}>{comparisonRunning ? "Verifying receipts…" : running ? "Running controls…" : view === "comparison" ? "Run comparison" : "Run controlled replay"}</button>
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
          {view === "comparison" && <ReceiptComparison loan={selected} running={comparisonRunning} completed={comparisonStep} payload={comparisonPayload} onRun={runComparison} />}
          {view === "evidence" && <EvidenceView loan={selected} selected={selectedEv} onSelect={setSelectedEvidence} />}
          {view === "approvals" && <Approvals loan={selected} status={approvalStatus} comment={comment} setComment={setComment} decide={decide} onEvidence={() => setView("evidence")} />}
          {view === "compliance" && <Compliance loan={selected} />}
          {view === "audit" && <Audit loan={selected} events={events} payload={comparisonPayload} />}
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

const comparisonStages = [
  {
    title: "Agent identity & invocation",
    agents: "Intake · Consent · Document",
    baseline: "Service accounts, IAM roles, correlation IDs, and SIEM events",
    baselineProof: "Strong operational controls, but attribution must be reconstructed across systems administered by the institution.",
    baselineStack: ["IAM", "API gateway", "SIEM"],
    weilliptic: "Every agent action is signed by its wallet-bound identity",
    weillipticProof: "The receipt proves which workload acted, what it committed to, and when—without relying on one log custodian.",
    weillipticStack: ["Agent wallet", "Signature", "Receipt"],
    artifact: "Identity proof",
  },
  {
    title: "PII & document access",
    agents: "Credit · Income · Assets",
    baseline: "TLS in transit, KMS at rest, tokenization, RBAC, and DLP",
    baselineProof: "PII can be protected well, yet proving the exact private input used later usually requires privileged database and access-log correlation.",
    baselineStack: ["TLS", "KMS", "RBAC / DLP"],
    weilliptic: "Restricted inputs are sealed through the TCrypt protection boundary",
    weillipticProof: "The public receipt carries only a commitment; an authorized reveal can verify the private payload without placing PII in the audit trail.",
    weillipticStack: ["TCrypt", "Commitment", "Selective reveal"],
    artifact: "PII proof",
  },
  {
    title: "Multi-agent handoffs",
    agents: "Fraud · Collateral · Title",
    baseline: "Typed API messages, application logs, queues, and trace IDs",
    baselineProof: "Operations can replay the workflow, but an auditor assembles the chain from multiple mutable stores and vendor-specific formats.",
    baselineStack: ["API logs", "Queue", "Trace ID"],
    weilliptic: "Every handoff extends a content-linked receipt chain",
    weillipticProof: "Missing, reordered, replayed, or substituted actions become cryptographically evident across agent and vendor boundaries.",
    weillipticStack: ["Linked receipts", "Sequence", "Replay proof"],
    artifact: "Trace proof",
  },
  {
    title: "Decision assembly",
    agents: "Policy · Pricing · Agency AUS",
    baseline: "Policy, evidence, pricing, model, and AUS versions pinned in the LOS",
    baselineProof: "Deterministic replay is possible while the source systems, retention controls, and version registry remain available and trusted.",
    baselineStack: ["LOS row", "Model registry", "WORM archive"],
    weilliptic: "The complete decision manifest is bound into a signed receipt",
    weillipticProof: "Any later change to policy, evidence, model, pricing, AUS result, or decision package breaks verification.",
    weillipticStack: ["Manifest", "Content hash", "Signature"],
    artifact: "Decision proof",
  },
  {
    title: "Human authority",
    agents: "Underwriter · Compliance",
    baseline: "SSO session, approval table, entitlement check, and reviewer rationale",
    baselineProof: "The control is enforceable, but proving the exact package approved means joining identity, workflow, evidence, and approval records.",
    baselineStack: ["SSO", "Approval DB", "Entitlement"],
    weilliptic: "The workflow pauses durably and binds the human action to the package",
    weillipticProof: "The approval receipt connects reviewer identity, authority, rationale, decision version, and resume transition in one proof chain.",
    weillipticStack: ["Pending state", "Human receipt", "Resume"],
    artifact: "Authority proof",
  },
  {
    title: "Examination & dispute",
    agents: "Audit · QC · Delivery",
    baseline: "Teams export logs, tickets, snapshots, access reports, and attestations",
    baselineProof: "A defensible package can be produced, but collection is slow, institution-custodied, schema-dependent, and difficult to verify independently.",
    baselineStack: ["Log export", "Tickets", "Attestation"],
    weilliptic: "A portable evidence packet verifies locally and can be independently anchored",
    weillipticProof: "Examiners can verify identity, integrity, order, private-input commitment, and human authority without production-system access.",
    weillipticStack: ["Verifier", "Evidence packet", "Anchor"],
    artifact: "Audit proof",
  },
];

const evidenceOutcomes = [
  ["Agentic governance", "Policies + runtime logs", "Every material action signed and attributable"],
  ["PII protection", "Encrypted + access controlled", "Protected + committed + selectively revealable"],
  ["Auditability", "Cross-system reconstruction", "One linked, machine-verifiable evidence chain"],
  ["Non-repudiation", "Depends on custodian controls", "Wallet signature + content commitment + anchor"],
  ["Compliance evidence", "Periodic collection and sampling", "Continuous evidence generated with execution"],
  ["Future-proofing", "Vendor-specific schemas", "Portable proof across agents, models, and vendors"],
];

function ReceiptComparison({ loan, running, completed, payload, onRun }: { loan: LoanCase; running: boolean; completed: number; payload: ReceiptComparisonPayload | null; onRun: () => void }) {
  const receipts = payload?.weilliptic?.receipts ?? [];
  const latest = receipts[receipts.length - 1];
  const receiptCount = payload?.weilliptic?.receipt_count ?? loan.events.length;
  const shortCommitment = latest?.content_commitment_sha256 ? `${latest.content_commitment_sha256.slice(0, 20)}…` : "72e18b8d4c31f2a90a4d…";
  const shortWallet = latest?.wallet_address ? `${latest.wallet_address.slice(0, 20)}…` : "weil1sandbox33a871c5…";
  const anchorSubmitted = Boolean(latest?.anchor?.transaction_hash);

  return <div className="comparison-layout">
    <section className="panel comparison-hero">
      <div><span>Regulated mortgage agents · controlled comparison</span><h2>Same agents. Same decision. Different proof.</h2><p>Both lanes process {loan.id} with the same nine specialists, Rust controls, policy snapshot, agency AUS result, and human underwriting gate. Only the evidence architecture changes.</p><div className="unchanged-strip"><span>Decision logic unchanged</span><span>Human authority unchanged</span><span>PII stays private</span></div></div>
      <div className="comparison-run-card"><small>Evidence run</small><strong>{running ? `Comparing control ${Math.min(completed + 1, 6)} of 6` : "Ready for the examiner"}</strong><span>{receiptCount} material events · 9 agents · 1 human gate</span><button className="primary-button" onClick={onRun} disabled={running}>{running ? "Building proof packet…" : "Run the comparison"}</button></div>
    </section>

    <section className="panel comparison-agent-strip">
      <div><span>Identical regulated-agent constellation</span><strong>Nine bounded agents run in both lanes</strong><small>No agent can approve, decline, price, waive conditions, or create adverse-action reasons.</small></div>
      <div className="agent-cast">{agents.map((agent, index) => <span key={agent.name} className={completed > Math.min(index, 5) ? "verified" : ""}><b>{String(index + 1).padStart(2, "0")}</b>{agent.name.replace(" agent", "")}</span>)}</div>
    </section>

    <section className="panel compare-board">
      <div className="compare-lane-head baseline"><div><span>Left · Current state</span><h2>Production pattern today</h2><p>Credible regulated deployment using IAM, KMS, TLS, databases, SIEM, WORM retention, and human approvals—without Weilliptic receipts or TCrypt.</p><div className="lane-posture"><b>Control posture</b><strong>Compliant controls can exist</strong><small>Proof remains fragmented and custodian-dependent</small></div></div><Pill tone="info">No Weilliptic</Pill></div>
      <div className="compare-lane-head weilliptic"><div><span>Right · Proof-native state</span><h2>Production with Weilliptic</h2><p>The identical production stack and agents, augmented with wallet-bound receipts, TCrypt-protected evidence, durable approval state, and independent anchoring.</p><div className="lane-posture"><b>Evidence posture</b><strong>Controls generate proof as they run</strong><small>Portable, cryptographic, independently verifiable</small></div></div><Pill tone="good">Receipts + TCrypt</Pill></div>
      {comparisonStages.map((stage, index) => {
        const active = running && completed === index;
        const done = completed > index;
        return <div className={`compare-stage-row ${active ? "active" : ""} ${done ? "done" : ""}`} key={stage.title}>
          <div className="compare-stage baseline-stage"><div className="stage-number">{String(index + 1).padStart(2, "0")}</div><div><span>{stage.title} · {stage.agents}</span><strong>{stage.baseline}</strong><div className="control-chips">{stage.baselineStack.map((item) => <i key={item}>{item}</i>)}</div><p><b>Evidence gap:</b> {stage.baselineProof}</p><code>{index === 0 ? "svc-agent-credit-prod · trace 7f19" : index === 3 ? loan.loan.manifest : `corr-${loan.id.toLowerCase()}-${108 + index}`}</code></div></div>
          <div className="proof-bridge"><span>{done ? "✓" : active ? "•••" : "→"}</span><small>{stage.artifact}</small></div>
          <div className="compare-stage weilliptic-stage"><div className="stage-number">{String(index + 1).padStart(2, "0")}</div><div><span>{stage.title} · {stage.agents}</span><strong>{stage.weilliptic}</strong><div className="control-chips proof-chips">{stage.weillipticStack.map((item) => <i key={item}>{item}</i>)}</div><p><b>Proof gained:</b> {stage.weillipticProof}</p><code>{index === 0 ? shortWallet : index === 1 ? latest?.tcrypt?.envelope_id ?? "tcrypt-7e5cf29a42c0b2de" : index === 4 ? "RunStatus::Pending · human_underwriting_authority" : index === 5 ? anchorSubmitted ? `Anchored · ${latest?.anchor?.transaction_hash}` : "ReadyForWeilChain · no hash asserted" : shortCommitment}</code></div><Pill tone={index === 5 && !anchorSubmitted ? "warn" : done ? "good" : "neutral"}>{index === 5 && !anchorSubmitted ? "Anchor ready" : done ? "Verified" : "Queued"}</Pill></div>
        </div>;
      })}
    </section>

    <section className="panel outcome-matrix"><SectionTitle title="The Weilliptic difference" kicker="Control coverage is not replaced · evidence quality is upgraded" action={<Pill tone="good">6 proof dimensions</Pill>} /><div className="outcome-head"><span>Regulated concern</span><span>Production pattern today</span><span>Production with Weilliptic</span></div>{evidenceOutcomes.map(([dimension, before, after]) => <div className="outcome-row" key={dimension}><span>{dimension}</span><div><i>•</i><strong>{before}</strong></div><div><i>✓</i><strong>{after}</strong></div></div>)}</section>

    <div className="comparison-bottom">
      <section className="panel examiner-panel"><SectionTitle title="Four questions from an examiner" kicker="Time-to-answer becomes time-to-verify" /><div className="examiner-grid"><div><span>01</span><strong>Which agent acted?</strong><small>Today: correlate IAM + logs</small><b>Weilliptic: verify wallet signature</b></div><div><span>02</span><strong>What exact data was used?</strong><small>Today: reconstruct snapshots</small><b>Weilliptic: verify TCrypt commitment</b></div><div><span>03</span><strong>Was anything altered?</strong><small>Today: trust retention controls</small><b>Weilliptic: recompute linked receipts</b></div><div><span>04</span><strong>Who authorized the outcome?</strong><small>Today: join SSO + approval records</small><b>Weilliptic: verify human receipt</b></div></div></section>
      <section className="panel proof-panel"><SectionTitle title="Portable evidence packet" kicker="Latest verifiable workflow artifact" action={<Pill tone="good">Signature valid</Pill>} /><div className="proof-grid"><Manifest label="Receipt" value={latest?.receipt_id ?? "wrcpt-72e18b8d4c31f2a90a4d"} /><Manifest label="Agent wallet" value={shortWallet} /><Manifest label="Content commitment" value={shortCommitment} /><Manifest label="TCrypt protection" value={`${latest?.tcrypt?.algorithm ?? "XChaCha20-Poly1305"} · reveal verified`} /><Manifest label="Human checkpoint" value={`${latest?.cerebrum?.run_status ?? "Pending"} · underwriter authority`} /><Manifest label="Independent anchor" value={anchorSubmitted ? `Anchored · ${latest?.anchor?.transaction_hash}` : "Ready for submission · no transaction hash asserted"} /></div><div className="compliance-boundary"><strong>Compliance evidence, continuously generated</strong><p>Weilliptic strengthens attribution, integrity, privacy evidence, and audit portability. Legal and regulatory compliance still depends on the institution&apos;s policies, controls, validation, and accountable people.</p></div></section>
    </div>

    <section className="value-close"><div><span>Agentic</span><strong>Every material action attributable</strong></div><div><span>PII</span><strong>Private payloads stay protected</strong></div><div><span>Audit</span><strong>Evidence verifies without system access</strong></div><div><span>Compliance</span><strong>Proof generated with execution</strong></div><div><span>Future</span><strong>Portable across models and vendors</strong></div></section>
    <p className="integration-footnote">Demo integration: local cryptographic verification is active. WeilChain submission remains disabled until live wallet, contract, and authoritative TCrypt configuration are supplied.</p>
  </div>;
}

function EvidenceView({ loan, selected, onSelect }: { loan: LoanCase; selected: CaseEvidence; onSelect: (id: string) => void }) {
  return <div className="evidence-layout">
    <section className="panel evidence-list"><SectionTitle title="Material evidence" kicker={`${loan.evidence.length} facts used by calculations, conditions, or decision factors`} /><div className="evidence-table"><div className="evidence-row evidence-head"><span>Fact</span><span>Normalized value</span><span>Source location</span><span>Confidence</span></div>{loan.evidence.map((item) => <button className={`evidence-row ${selected.id === item.id ? "selected" : ""}`} key={item.id} onClick={() => onSelect(item.id)}><span><strong>{item.label}</strong><small>{item.id}</small></span><span><strong>{item.value}</strong><small>{item.used.length} downstream uses</small></span><span><strong>{item.source}</strong><small>{item.location}</small></span><span><Pill tone={item.tone}>{item.confidence}</Pill></span></button>)}</div></section>
    <aside className="panel lineage-panel"><SectionTitle title={selected.label} kicker={`${loan.id} · ${selected.id} · evidence lineage`} /><div className="evidence-preview"><div className="document-paper"><span>RESTRICTED · SYNTHETIC</span><small>{selected.source}</small><div className="paper-lines"><i /><i /><i className="highlight" /><i /><i /></div><b>{selected.location}</b></div><div className="normalized-box"><small>Normalized fact</small><strong>{selected.value}</strong><Pill tone={selected.tone}>{selected.confidence} confidence</Pill></div></div><h3>Transformation chain</h3><ol className="lineage-chain">{selected.lineage.map((step, index) => <li key={step}><span>{index + 1}</span><div><strong>{step}</strong><small>{index === 0 ? "Immutable source commitment" : index === selected.lineage.length - 1 ? "Versioned policy / tool result" : "Deterministic transformation"}</small></div></li>)}</ol><h3>Downstream consumers</h3><div className="consumer-list">{selected.used.map((use) => <span key={use}>{use}</span>)}</div><div className="manifest-box"><span>Evidence commitment</span><code>{loan.loan.manifest}</code><small>Included in decision package {loan.loan.decisionVersion}</small></div></aside>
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

function Audit({ loan, events, payload }: { loan: LoanCase; events: CaseEvent[]; payload: ReceiptComparisonPayload | null }) {
  const [tamperTested, setTamperTested] = useState(false);
  const isWeilliptic = deploymentMode === "weilliptic";
  const receipts = payload?.weilliptic?.receipts ?? [];
  const syntheticSsn = `561-24-${loan.borrower.ssn.slice(-4)}`;
  const rawMessages = [
    { seq: "01", transport: "Airflow task / XCom", from: "Application intake", to: "Document agent", purpose: "application.normalize", payload: `{"applicant":"${loan.name}","ssn":"${syntheticSsn}","fico":${loan.borrower.fico}}` },
    { seq: "02", transport: "Work queue", from: "Document agent", to: "Income agent", purpose: "income.verify", payload: `{"employer":"${loan.borrower.employment}","monthly_income":27083,"evidence":"EV-102"}` },
    { seq: "03", transport: "Tool gateway", from: "Income agent", to: "Agency AUS", purpose: "aus.resubmit", payload: `{"fico":${loan.borrower.fico},"dti":"40.8%","ltv":"75.3%","loan":"${loan.loan.amount}"}` },
    { seq: "04", transport: "Orchestrator state", from: "Agency AUS", to: "Approval service", purpose: "approval.prepare", payload: `{"applicant":"${loan.name}","finding":"${loan.loan.aus}","manifest":"${loan.loan.manifest}"}` },
  ];

  return <div className="audit-demo">
    <section className={`panel execution-posture ${isWeilliptic ? "posture-weilliptic" : "posture-baseline"}`}>
      <div><span>{isWeilliptic ? "Production with Weilliptic" : "Production pattern today"}</span><h2>{isWeilliptic ? "Payloads protected · actions provable" : "Infrastructure protected · payloads readable"}</h2><p>{isWeilliptic ? "The same agents, tools, and human gate now exchange TCrypt envelopes and emit wallet-signed, hash-linked receipts." : "TLS, IAM, KMS, RBAC, and DLP protect the environment. Authorized services still process plaintext inside task payloads, queues, tool calls, and runtime memory."}</p></div>
      <div className="posture-controls">{(isWeilliptic ? ["TLS + IAM", "TCrypt sealed", "Signed receipts", "Anchor ready"] : ["TLS + IAM", "KMS at rest", "RBAC + DLP", "Conventional logs"]).map((control) => <span key={control}>{isWeilliptic ? "✓" : "•"} {control}</span>)}</div>
    </section>

    <section className="panel agent-wire-panel">
      <SectionTitle title="Agent-to-agent payload wire" kicker={`${loan.id} · identical synthetic workflow · internal trusted processing zone`} action={<Pill tone={isWeilliptic ? "good" : "warn"}>{isWeilliptic ? "TCrypt protected" : "Plaintext at hop"}</Pill>} />
      <div className="agent-wire-table"><div className="agent-wire-row agent-wire-head"><span>Hop</span><span>Transport</span><span>Agent handoff</span><span>{isWeilliptic ? "Protected payload" : "Readable payload"}</span><span>{isWeilliptic ? "Receipt" : "Log record"}</span></div>{rawMessages.map((message, index) => { const receipt = receipts[index]; const ciphertext = receipt?.tcrypt?.ciphertext_base64url; return <div className="agent-wire-row" key={message.seq}><span><b>{message.seq}</b><small>{message.purpose}</small></span><span><strong>{message.transport}</strong><small>{isWeilliptic ? "Routes opaque content" : "TLS terminates at service"}</small></span><span><strong>{message.from}</strong><small>→ {message.to}</small></span><span><code>{isWeilliptic ? ciphertext ? `tcrypt:v1:${receipt?.tcrypt?.envelope_id}:${ciphertext.slice(0, 28)}…` : `tcrypt:v1:apt-${message.seq}:sealed-envelope` : message.payload}</code><small>{isWeilliptic ? "Plaintext available only at authorized execution edge" : "Synthetic PII · readable by the authorized runtime"}</small></span><span><code>{isWeilliptic ? receipt?.receipt_id ?? `wrcpt-pending-${message.seq}` : `trace-${loan.id.toLowerCase()}-${message.seq}`}</code><small>{isWeilliptic ? `${index === 0 ? "genesis" : `prev #${index}`} · ${receipt?.verification?.signature_valid === false ? "signature failed" : "signature valid"}` : "Application log · institution custody"}</small></span></div>; })}</div>
      <div className="transport-explainer"><span>{isWeilliptic ? "Payload-level protection" : "Transport-level protection"}</span><p>{isWeilliptic ? "Airflow, queues, orchestrators, tool gateways, retry stores, and telemetry can route the task without receiving the applicant data." : "The connection is encrypted, but each authorized hop terminates TLS and can read the message required to perform its task."}</p></div>
    </section>

    <div className="audit-layout"><section className="panel"><SectionTitle title={isWeilliptic ? "Signed execution receipts" : "Conventional execution logs"} kicker={isWeilliptic ? "Wallet identity · linked commitments · protected content" : "Service identity · correlation IDs · centralized retention"} action={<Pill tone={isWeilliptic ? "good" : "info"}>{isWeilliptic ? receipts.length > 0 ? "Chain verified" : "Evidence pending" : "SIEM captured"}</Pill>} /><div className="audit-table"><div className="audit-row audit-head"><span>Seq / time</span><span>Event</span><span>Actor</span><span>Safe effect</span><span>{isWeilliptic ? "Signed receipt" : "Log reference"}</span></div>{events.map((event, index) => { const receipt = receipts[receipts.length - 1 - index] ?? receipts[index]; return <div className="audit-row" key={`${event.receipt}-${index}`}><span><strong>#{108 - index}</strong><small>{event.time}</small></span><span><code>{event.kind}</code><Pill tone={event.tone}>{event.tone === "good" ? "passed" : "review"}</Pill></span><span><strong>{event.actor}</strong><small>{isWeilliptic ? receipt?.wallet_address ? `${receipt.wallet_address.slice(0, 16)}… verified` : "Wallet evidence pending" : "Service principal recorded"}</small></span><span><strong>{event.title}</strong><small>{event.detail}</small></span><span><code>{isWeilliptic ? receipt?.receipt_id ?? `wrcpt-pending-${index + 1}` : event.receipt.replace("rcpt", "log")}</code><small>{isWeilliptic ? receipt ? `Ed25519 · ${receipt.tcrypt?.envelope_id ?? "TCrypt envelope"}` : "Run replay to load signed evidence" : "Correlation ID · mutable under admin authority"}</small></span></div>; })}</div></section>
      <aside className="audit-side"><section className="panel"><SectionTitle title="Version manifest" kicker={`Frozen for ${loan.id} · ${loan.loan.decisionVersion}`} /><Manifest label="Workflow" value="mortgage-conventional@1.5.0" /><Manifest label="Policy" value={loan.loan.policy} /><Manifest label="Product" value={loan.product} /><Manifest label="Pricing" value={`${loan.loan.rate} · ${loan.loan.apr} APR`} /><Manifest label="AUS adapter" value="agency-aus-adapter@3.4.2" /><Manifest label="Document models" value="document-suite@2026.07-approved" /><Manifest label="Rust tool build" value="apta-engine@demo.5" /></section><section className="panel tamper-panel"><SectionTitle title="Controlled audit challenge" kicker="Modify a copied historical event" /><div className="tamper-body"><p>Change the copied income result from <code>27083</code> to <code>29083</code>, then test whether this evidence set detects it intrinsically.</p><button onClick={() => setTamperTested(true)}>{tamperTested ? "Run again" : "Test modified copy"}</button>{tamperTested && <div className={isWeilliptic ? "tamper-detected" : "tamper-dependent"}><strong>{isWeilliptic ? "Verification failed at receipt #02" : "Copied log remains structurally valid"}</strong><span>{isWeilliptic ? "Content commitment and signature no longer match; every subsequent chain link is unverified." : "Detection depends on comparison with SIEM, WORM retention, database history, or another independent control."}</span></div>}</div></section><section className="panel guardrail-panel"><SectionTitle title="Authority guardrails" kicker="Unchanged in both deployments" /><Check label="Agent final disposition" value="Denied" /><Check label="Unversioned policy" value="Denied" /><Check label="Self-approval" value="Denied" /><Check label="Unsupported evidence claim" value="Denied" /></section></aside></div>
  </div>;
}

function Manifest({ label, value }: { label: string; value: string }) { return <div className="manifest-row"><span>{label}</span><code>{value}</code></div>; }
