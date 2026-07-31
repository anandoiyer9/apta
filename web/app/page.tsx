"use client";

import { useEffect, useMemo, useState } from "react";
import { agents, loanCases, type CaseEvent, type CaseEvidence, type LoanCase, type Tone } from "./demo-data";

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
  comparison: { eyebrow: "Control evidence", title: "Baseline vs. Weilliptic", description: "Run the same mortgage workflow and compare what each control plane can independently prove." },
  evidence: { eyebrow: "Evidence lineage", title: "Evidence graph", description: "Trace each material fact from source location through transformations to its decision use." },
  approvals: { eyebrow: "Human authority", title: "Approval center", description: "Review the current decision snapshot, unresolved warnings, evidence, and separation-of-duties result." },
  compliance: { eyebrow: "Control calendar", title: "Compliance & delivery", description: "Disclosure clocks, changed circumstances, valuation delivery, QC, HMDA, and investor readiness." },
  audit: { eyebrow: "Operations telemetry", title: "Under the hood", description: "Safe handoffs, policy effects, version pins, and receipt commitments without applicant PII." },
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
      tcrypt?: { envelope_id?: string; algorithm?: string };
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
    setToast("Receipt comparison complete · six trust boundaries verified");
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
          {view === "audit" && <Audit loan={selected} events={events} />}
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
    title: "Application snapshot",
    baseline: "Versioned case row and local event hash",
    baselineProof: "Shows which application version the bank processed",
    weilliptic: "Content commitment signed by a workload wallet",
    weillipticProof: "Proves signer identity and detects changed content",
    artifact: "Agent Trace receipt",
  },
  {
    title: "Specialist fan-out",
    baseline: "Typed Rust request and response events",
    baselineProof: "Reconstructs bounded agent effects inside Apta",
    weilliptic: "Each handoff extends a linked receipt chain",
    weillipticProof: "Makes missing, reordered, or substituted handoffs evident",
    artifact: "Receipt chain",
  },
  {
    title: "Restricted evidence",
    baseline: "PII and document bodies excluded from browser telemetry",
    baselineProof: "Reduces exposure but cannot prove protected content later",
    weilliptic: "Restricted facts sealed behind the TCrypt adapter boundary",
    weillipticProof: "Authenticated reveal verifies the committed private payload",
    artifact: "TCrypt envelope",
  },
  {
    title: "Decision assembly",
    baseline: "Policy, AUS, evidence, pricing, and workflow versions pinned",
    baselineProof: "Supports deterministic replay in the bank environment",
    weilliptic: "Version manifest included in the signed content commitment",
    weillipticProof: "Binds the result to the exact control inputs",
    artifact: "Signed manifest",
  },
  {
    title: "Human authority",
    baseline: "Approval record blocks the workflow until a reviewer acts",
    baselineProof: "Enforces role, rationale, version, and separation of duties",
    weilliptic: "Cerebrum context enters Pending at the underwriting checkpoint",
    weillipticProof: "Preserves durable pause state for an authorized resume",
    artifact: "StepAgent context",
  },
  {
    title: "Independent anchor",
    baseline: "Application-local commitments remain in the bank audit store",
    baselineProof: "Strong internal evidence under bank custody",
    weilliptic: "Final chain commitment prepared for WeilChain submission",
    weillipticProof: "Adds independently verifiable anchoring after submission",
    artifact: "Anchor request",
  },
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
      <div><span>Same application · same deterministic decision path</span><h2>{loan.id} control-evidence run</h2><p>The business outcome is intentionally identical. The right lane adds portable proof around each material handoff; it does not give an agent lending authority.</p></div>
      <div className="comparison-run-card"><small>Comparison state</small><strong>{running ? `Verifying boundary ${Math.min(completed + 1, 6)} of 6` : "Ready for review"}</strong><span>{receiptCount} receipt commitments · human gate retained</span><button className="primary-button" onClick={onRun} disabled={running}>{running ? "Running…" : "Run both lanes"}</button></div>
    </section>

    <section className="panel compare-board">
      <div className="compare-lane-head baseline"><div><span>Current architecture</span><h2>Apta baseline</h2><p>Versioned PostgreSQL events, evidence lineage, deterministic controls, and accountable human approvals.</p></div><Pill tone="info">Main branch</Pill></div>
      <div className="compare-lane-head weilliptic"><div><span>Verifiable architecture</span><h2>Apta + Weilliptic</h2><p>Baseline controls plus Agent Trace receipts, TCrypt protection, Cerebrum pause state, and WeilChain anchoring.</p></div><Pill tone="good">Weilliptic branch</Pill></div>
      {comparisonStages.map((stage, index) => {
        const active = running && completed === index;
        const done = completed > index;
        return <div className={`compare-stage-row ${active ? "active" : ""} ${done ? "done" : ""}`} key={stage.title}>
          <div className="compare-stage baseline-stage"><div className="stage-number">{String(index + 1).padStart(2, "0")}</div><div><span>{stage.title}</span><strong>{stage.baseline}</strong><p>{stage.baselineProof}</p><code>{index === 0 ? loan.loan.decisionVersion : index === 3 ? loan.loan.manifest : `event-${108 + index}`}</code></div></div>
          <div className="proof-bridge"><span>{done ? "✓" : active ? "•••" : "→"}</span><small>{stage.artifact}</small></div>
          <div className="compare-stage weilliptic-stage"><div className="stage-number">{String(index + 1).padStart(2, "0")}</div><div><span>{stage.title}</span><strong>{stage.weilliptic}</strong><p>{stage.weillipticProof}</p><code>{index === 0 ? shortWallet : index === 2 ? latest?.tcrypt?.envelope_id ?? "tcrypt-7e5cf29a42c0b2de" : index === 4 ? "RunStatus::Pending" : index === 5 ? anchorSubmitted ? "AnchorState::Anchored" : "ReadyForWeilChain" : shortCommitment}</code></div><Pill tone={index === 5 && !anchorSubmitted ? "warn" : done ? "good" : "neutral"}>{index === 5 && !anchorSubmitted ? "Ready" : done ? "Verified" : "Queued"}</Pill></div>
        </div>;
      })}
    </section>

    <div className="comparison-bottom">
      <section className="panel proof-panel"><SectionTitle title="Receipt inspection" kicker="Latest signed workflow artifact" action={<Pill tone="good">Signature valid</Pill>} /><div className="proof-grid"><Manifest label="Receipt" value={latest?.receipt_id ?? "wrcpt-72e18b8d4c31f2a90a4d"} /><Manifest label="Wallet" value={shortWallet} /><Manifest label="Commitment" value={shortCommitment} /><Manifest label="TCrypt" value={`${latest?.tcrypt?.algorithm ?? "XChaCha20-Poly1305"} · reveal verified`} /><Manifest label="Cerebrum" value={`${latest?.cerebrum?.run_status ?? "Pending"} · human_underwriting_authority`} /><Manifest label="WeilChain" value={anchorSubmitted ? `Anchored · ${latest?.anchor?.transaction_hash}` : "Ready for submission · no transaction hash asserted"} /></div></section>
      <section className="panel difference-panel"><SectionTitle title="What materially changes" kicker="Control-owner interpretation" /><div className="difference-list"><div><span>Signer attribution</span><strong>Recorded identity → cryptographically verifiable wallet signature</strong></div><div><span>Private payload</span><strong>Omitted from telemetry → sealed and reveal-verifiable</strong></div><div><span>Human pause</span><strong>Database state → portable durable execution context</strong></div><div><span>Audit custody</span><strong>Bank-local evidence → independently anchorable commitment</strong></div></div><div className="sandbox-note"><span>Integration sandbox</span><p>The Rust branch exercises real authenticated encryption, signatures, chain links, and the documented receipt/Cerebrum contract shape. Network submission remains disabled until official TCrypt bindings and live contract configuration are supplied.</p></div></section>
    </div>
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

function Audit({ loan, events }: { loan: LoanCase; events: CaseEvent[] }) {
  return <div className="audit-layout"><section className="panel"><SectionTitle title="Redacted message envelopes" kicker="Allow-listed browser event schema · application reference only" action={<Pill tone="good">DLP passing</Pill>} /><div className="audit-table"><div className="audit-row audit-head"><span>Seq / time</span><span>Event</span><span>Actor</span><span>Safe effect</span><span>Receipt</span></div>{events.map((event, index) => <div className="audit-row" key={`${event.receipt}-${index}`}><span><strong>#{108 - index}</strong><small>{event.time}</small></span><span><code>{event.kind}</code><Pill tone={event.tone}>{event.tone === "good" ? "passed" : "review"}</Pill></span><span><strong>{event.actor}</strong><small>Service identity pinned</small></span><span><strong>{event.title}</strong><small>{event.detail}</small></span><span><code>{event.receipt}</code><small>SHA-256 commitment</small></span></div>)}</div></section>
    <aside className="audit-side"><section className="panel"><SectionTitle title="Version manifest" kicker={`Frozen for ${loan.id} · ${loan.loan.decisionVersion}`} /><Manifest label="Workflow" value="mortgage-conventional@1.5.0" /><Manifest label="Policy" value={loan.loan.policy} /><Manifest label="Product" value={loan.product} /><Manifest label="Pricing" value={`${loan.loan.rate} · ${loan.loan.apr} APR`} /><Manifest label="AUS adapter" value="agency-aus-adapter@3.4.2" /><Manifest label="Document models" value="document-suite@2026.07-approved" /><Manifest label="Rust tool build" value="apta-engine@demo.4" /></section><section className="panel guardrail-panel"><SectionTitle title="PII & authority guardrails" kicker="Code-enforced boundaries" /><Check label="Raw SSN in event stream" value="Denied" /><Check label="Document body in prompt trace" value="Denied" /><Check label="Agent final disposition" value="Denied" /><Check label="Unversioned policy" value="Denied" /><Check label="Self-approval" value="Denied" /><Check label="Unsupported evidence claim" value="Denied" /></section></aside></div>;
}

function Manifest({ label, value }: { label: string; value: string }) { return <div className="manifest-row"><span>{label}</span><code>{value}</code></div>; }
