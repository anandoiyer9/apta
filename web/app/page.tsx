"use client";

import { useEffect, useMemo, useState } from "react";

type View =
  | "pipeline"
  | "workspace"
  | "workflow"
  | "evidence"
  | "approvals"
  | "compliance"
  | "audit";

type Tone = "good" | "warn" | "bad" | "info" | "neutral";

const navItems: { id: View; label: string; short: string; count?: number }[] = [
  { id: "pipeline", label: "Loan pipeline", short: "PL", count: 6 },
  { id: "workspace", label: "Loan workspace", short: "LW" },
  { id: "workflow", label: "Workflow map", short: "WF" },
  { id: "evidence", label: "Evidence graph", short: "EV" },
  { id: "approvals", label: "Approval center", short: "AP", count: 1 },
  { id: "compliance", label: "Compliance", short: "CO" },
  { id: "audit", label: "Under the hood", short: "UH" },
];

const loans = [
  { id: "RN-10428", name: "Meera Shah", amount: "$640,000", stage: "Decision review", owner: "Robert Ellis", risk: "Elevated", tone: "warn" as Tone, conditions: 3, approval: 1, deadline: "Underwriter · 2h 18m", lock: "14d" },
  { id: "RN-10431", name: "Daniel Kim", amount: "$515,000", stage: "Clear to close", owner: "Nina Patel", risk: "Low", tone: "good" as Tone, conditions: 0, approval: 0, deadline: "Closing · Jul 31", lock: "9d" },
  { id: "RN-10419", name: "Avery Morgan", amount: "$438,000", stage: "Processing", owner: "Luis Romero", risk: "Moderate", tone: "info" as Tone, conditions: 3, approval: 0, deadline: "VOE · 4h 06m", lock: "21d" },
  { id: "RN-10436", name: "Priya Nair", amount: "$722,500", stage: "Disclosures", owner: "Maya Chen", risk: "Elevated", tone: "bad" as Tone, conditions: 1, approval: 0, deadline: "Loan Estimate · 6h", lock: "Open" },
  { id: "RN-10407", name: "Jordan Lee", amount: "$584,000", stage: "Post-close QC", owner: "QC West", risk: "Moderate", tone: "warn" as Tone, conditions: 1, approval: 1, deadline: "UCD correction · 1d", lock: "Funded" },
  { id: "RN-10439", name: "Elena Garcia", amount: "$395,000", stage: "Underwriting", owner: "Robert Ellis", risk: "Low", tone: "good" as Tone, conditions: 2, approval: 0, deadline: "Underwriter · 1d 4h", lock: "17d" },
];

const agents = [
  { name: "Identity & fraud", role: "Identity, consent, OFAC, fraud", ms: 482, status: "Complete", tone: "good" as Tone, evidence: 3, model: "Rules + vendor" },
  { name: "Document intelligence", role: "Classify and extract typed fields", ms: 811, status: "Complete", tone: "good" as Tone, evidence: 37, model: "Approved model" },
  { name: "Income & employment", role: "Qualifying-income calculator", ms: 734, status: "Needs review", tone: "warn" as Tone, evidence: 8, model: "Model + rules" },
  { name: "Assets & liabilities", role: "Funds, reserves, large deposits", ms: 601, status: "Complete", tone: "good" as Tone, evidence: 11, model: "Model + rules" },
  { name: "Credit", role: "Bureau normalization, liabilities", ms: 529, status: "Complete", tone: "good" as Tone, evidence: 14, model: "Vendor + rules" },
  { name: "Collateral", role: "Appraisal, title, flood, insurance", ms: 922, status: "Needs review", tone: "warn" as Tone, evidence: 9, model: "Model + vendor" },
  { name: "Product eligibility", role: "Product, limits, bank overlays", ms: 96, status: "Complete", tone: "good" as Tone, evidence: 6, model: "Deterministic" },
  { name: "AUS integration", role: "Controlled DU submission", ms: 1288, status: "Stale", tone: "bad" as Tone, evidence: 12, model: "External AUS" },
  { name: "Compliance controls", role: "TRID, ECOA, valuation clocks", ms: 84, status: "Complete", tone: "good" as Tone, evidence: 5, model: "Deterministic" },
];

const evidence = [
  { id: "EV-101", label: "Monthly base salary", value: "$10,417 / month", source: "Paystub_Jul15_SYNTHETIC.pdf", location: "Page 1 · earnings table", confidence: "99.6%", tone: "good" as Tone, used: ["Qualifying income", "DTI", "DU submission 3"], lineage: ["Document SHA 44f5…8622", "Typed field pay.current.base", "Semi-monthly × 2 calculator", "Income policy INC-101"] },
  { id: "EV-102", label: "Bonus income history", value: "$0 eligible", source: "W-2 2025 + VOE response", location: "VOE · variable compensation", confidence: "98.2%", tone: "warn" as Tone, used: ["Qualifying income", "Condition INC-104"], lineage: ["W-2 typed extraction", "VOE provider response v2", "11-month history reconciliation", "Bank overlay INC-104"] },
  { id: "EV-103", label: "Opinion of market value", value: "$768,000", source: "Appraisal_RN10428_SYNTHETIC.pdf", location: "Page 2 · final reconciliation", confidence: "99.9%", tone: "warn" as Tone, used: ["LTV", "MI requirement", "Pricing review"], lineage: ["Appraisal SHA 37ed…0e9c", "UAD field mapping", "Collateral consistency checks", "LTV calculator v1.8.2"] },
  { id: "EV-104", label: "Monthly liabilities", value: "$4,446 / month", source: "Tri-merge credit response", location: "Tradeline liability summary", confidence: "100%", tone: "good" as Tone, used: ["DTI", "DU submission 3"], lineage: ["Vendor response commitment", "Tradeline deduplication", "URLA liability reconciliation", "DTI calculator v2.2.0"] },
  { id: "EV-105", label: "Eligible liquid assets", value: "$223,106", source: "Checking_Jun_SYNTHETIC.pdf", location: "Pages 1–6 · balances & deposits", confidence: "99.1%", tone: "good" as Tone, used: ["Cash to close", "Reserves"], lineage: ["Statement field extraction", "Large-deposit review", "Cash-to-close subtraction", "Reserve calculator v1.3.4"] },
];

const conditions = [
  { code: "INC-104", title: "Variable income history", timing: "Prior to approval", status: "In review", owner: "Income desk", due: "Today · 12:30 PM", tone: "warn" as Tone, resubmit: true },
  { code: "COL-212", title: "Mortgage insurance certificate", timing: "Prior to documents", status: "Requested", owner: "Processor", due: "Aug 1 · 5:00 PM", tone: "info" as Tone, resubmit: false },
  { code: "CLS-308", title: "Hazard insurance binder", timing: "Prior to funding", status: "Requested", owner: "Closing desk", due: "Aug 8 · 3:00 PM", tone: "neutral" as Tone, resubmit: false },
  { code: "AST-202", title: "Large deposit source", timing: "Prior to approval", status: "Cleared", owner: "Processor", due: "Jul 28 · 5:00 PM", tone: "good" as Tone, resubmit: false },
];

const documents = [
  ["URLA / Form 1003", "URLA_RN10428_v3.pdf", "12 pages", "Reconciled", "good"],
  ["Loan Estimate", "LE_RN10428_v2.pdf", "3 pages", "Delivered", "good"],
  ["Pay stub", "Paystub_Jul15_SYNTHETIC.pdf", "2 pages", "Review", "warn"],
  ["W-2", "W2_2025_SYNTHETIC.pdf", "2 pages", "Verified", "good"],
  ["Asset statement", "Checking_Jun_SYNTHETIC.pdf", "6 pages", "Verified", "good"],
  ["Tri-merge credit", "Credit_Synthetic_20260725.json", "8 sections", "Current", "good"],
  ["Uniform appraisal", "Appraisal_RN10428_SYNTHETIC.pdf", "38 pages", "Material change", "warn"],
  ["Preliminary title", "Title_RN10428_SYNTHETIC.pdf", "19 pages", "Running", "info"],
] as const;

const initialEvents = [
  { time: "10:42:18", actor: "Approval service", title: "Human underwriting review required", detail: "Decision package v19 queued with separation-of-duties enforcement.", tone: "warn" as Tone, kind: "approval.gate", receipt: "rcpt-006c…7e" },
  { time: "10:39:50", actor: "Orchestrator", title: "Dependent findings marked stale", detail: "DU submission 2 and decision candidate v18 invalidated after income changed.", tone: "bad" as Tone, kind: "state.invalidate", receipt: "rcpt-006b…7e" },
  { time: "10:39:49", actor: "Income calculator", title: "Bonus removed from qualifying income", detail: "Income changed to $10,417; total DTI recalculated to 42.7%.", tone: "good" as Tone, kind: "calculation.effect", receipt: "rcpt-006a…7e" },
  { time: "10:39:48", actor: "Income agent", title: "Variable income history conflict", detail: "VOE supports 11 months; policy INC-104 requires additional history.", tone: "warn" as Tone, kind: "evidence.conflict", receipt: "rcpt-0069…7e" },
  { time: "10:36:11", actor: "AUS integration", title: "DU submission 2 received", detail: "Approve/Eligible returned and pinned to loan-data-v18.", tone: "good" as Tone, kind: "external.aus", receipt: "rcpt-0068…7e" },
  { time: "10:35:04", actor: "Policy engine", title: "Condition COL-212 created", detail: "Mortgage insurance certificate required prior to documents.", tone: "info" as Tone, kind: "condition.create", receipt: "rcpt-0067…7e" },
  { time: "10:35:03", actor: "LTV calculator", title: "LTV recalculated", detail: "LTV changed from 80.0% to 83.3%; MI rule activated.", tone: "good" as Tone, kind: "calculation.effect", receipt: "rcpt-0066…7e" },
  { time: "10:35:02", actor: "Collateral agent", title: "Appraisal changed collateral value", detail: "$768,000 value replaced expected $800,000; dependencies marked stale.", tone: "warn" as Tone, kind: "material.change", receipt: "rcpt-0065…7e" },
];

const deadlines = [
  { label: "Loan Estimate delivered", due: "Jul 25 · 11:59 PM", completed: "Jul 24 · 9:14 AM", anchor: "TRID / Regulation Z", status: "Satisfied", tone: "good" as Tone },
  { label: "Intent to proceed", due: "Open", completed: "Jul 24 · 3:06 PM", anchor: "TRID evidence", status: "Satisfied", tone: "good" as Tone },
  { label: "Valuation copy delivery", due: "Aug 7 · 11:59 PM", completed: "—", anchor: "Regulation B §1002.14", status: "Open", tone: "info" as Tone },
  { label: "Underwriter decision SLA", due: "Today · 1:00 PM", completed: "—", anchor: "Bank service level", status: "Due soon", tone: "warn" as Tone },
  { label: "Rate lock expiration", due: "Aug 12 · 5:00 PM", completed: "—", anchor: "Pricing control", status: "14 days", tone: "neutral" as Tone },
];

const viewCopy: Record<View, { eyebrow: string; title: string; description: string }> = {
  pipeline: { eyebrow: "Mortgage operations", title: "Loan pipeline", description: "Queues, deadlines, lock risk, conditions, and accountable owners across the active portfolio." },
  workspace: { eyebrow: "Loan RN-10428 · Decision v19", title: "Meera Shah", description: "Conventional purchase · primary residence · synthetic demonstration file" },
  workflow: { eyebrow: "Durable orchestration", title: "Workflow map", description: "Bounded specialists run concurrently; deterministic Rust code applies every material effect." },
  evidence: { eyebrow: "Pramāṇa · Evidence lineage", title: "Evidence graph", description: "Trace each material fact from source location through transformations to its decision use." },
  approvals: { eyebrow: "Human authority", title: "Approval center", description: "Review the current decision snapshot, unresolved warnings, evidence, and separation-of-duties result." },
  compliance: { eyebrow: "Control calendar", title: "Compliance & delivery", description: "Disclosure clocks, changed circumstances, valuation delivery, QC, HMDA, and investor readiness." },
  audit: { eyebrow: "Saṃvāda · Redacted event wire", title: "Under the hood", description: "Safe handoffs, policy effects, version pins, and receipt commitments without applicant PII." },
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
  const [selectedLoan, setSelectedLoan] = useState("RN-10428");
  const [selectedEvidence, setSelectedEvidence] = useState("EV-102");
  const [running, setRunning] = useState(false);
  const [completedAgents, setCompletedAgents] = useState<number[]>(agents.map((_, index) => index));
  const [events, setEvents] = useState(initialEvents);
  const [approvalStatus, setApprovalStatus] = useState<"Pending" | "Approved" | "Returned" | "Escalated">("Pending");
  const [comment, setComment] = useState("Reviewed the refreshed DU findings, income calculation, appraisal change, and all referenced evidence.");
  const [apiStatus, setApiStatus] = useState<"checking" | "connected" | "offline">("checking");
  const [toast, setToast] = useState("");

  const selected = loans.find((loan) => loan.id === selectedLoan) ?? loans[0];
  const selectedEv = evidence.find((item) => item.id === selectedEvidence) ?? evidence[0];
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

  const runReplay = async () => {
    if (running) return;
    setView("workflow");
    setRunning(true);
    setCompletedAgents([]);
    setEvents([]);
    const base = process.env.NEXT_PUBLIC_RINA_API_BASE ?? "http://127.0.0.1:8080";
    if (apiStatus === "connected") {
      fetch(`${base}/api/applications/app_demo_001/run`, { method: "POST" }).catch(() => undefined);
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
      detail: "Loan-data-v20, refreshed DU findings, policy snapshot, and evidence manifest pinned.",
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
      actor: "Robert Ellis · Underwriter",
      title: action === "Approved" ? "Conditional approval authorized" : action === "Returned" ? "Decision returned for additional work" : "Decision escalated to senior underwriting",
      detail: comment,
      tone: action === "Approved" ? "good" : "warn",
      kind: "human.approval",
      receipt: "rcpt-human-v19…31",
    }, ...current]);
    setToast(`${action} · signed reviewer event recorded`);
  };

  const activeCount = useMemo(() => completedAgents.length, [completedAgents]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark"><span>ऋ</span></div>
          <div><strong>Rina Nirnaya</strong><small>Mortgage control plane</small></div>
        </div>
        <div className="institution">
          <small>Operating entity</small>
          <span>Rina Demonstration Bank</span>
          <Pill tone="info">Synthetic sandbox</Pill>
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
          <small>Demonstration lane</small>
          <strong>Retail conventional purchase</strong>
          <p>Primary residence · 1 unit · 30-year fixed · Fannie Mae DU</p>
        </div>
        <div className="user-card">
          <span className="avatar">RE</span>
          <div><strong>Robert Ellis</strong><small>Underwriter · West Retail</small></div>
          <button aria-label="Open user menu">•••</button>
        </div>
      </aside>

      <main>
        <div className="synthetic-banner"><span>SYNTHETIC DATA ONLY</span> No production applicant data, lender policy, or live credit decisioning.</div>
        <header className="topbar">
          <div className="breadcrumbs"><span>Mortgage operations</span><b>/</b><strong>{view === "pipeline" ? "Pipeline" : selected.id}</strong></div>
          <div className="top-actions">
            <span className={`connection connection-${apiStatus}`}><i />{apiStatus === "connected" ? "Rust API connected" : apiStatus === "checking" ? "Checking API" : "Offline replay mode"}</span>
            <button className="icon-button" aria-label="Notifications">3</button>
            <button className="primary-button" onClick={runReplay} disabled={running}>{running ? "Running controls…" : "Run controlled replay"}</button>
          </div>
        </header>

        <div className="page-heading">
          <div><span>{copy.eyebrow}</span><h1>{view === "workspace" && selectedLoan !== "RN-10428" ? selected.name : copy.title}</h1><p>{copy.description}</p></div>
          {view !== "pipeline" && <div className="heading-aside"><Pill tone={selected.tone}>{selected.stage}</Pill><span>Owner</span><strong>{selected.owner}</strong></div>}
        </div>

        <div className="content-area">
          {view === "pipeline" && <Pipeline selectedLoan={selectedLoan} onSelect={(id) => { setSelectedLoan(id); setView("workspace"); }} />}
          {view === "workspace" && <Workspace onEvidence={(id) => { setSelectedEvidence(id); setView("evidence"); }} onApproval={() => setView("approvals")} events={events} approvalStatus={approvalStatus} />}
          {view === "workflow" && <Workflow running={running} completed={completedAgents} events={events} activeCount={activeCount} />}
          {view === "evidence" && <EvidenceView selected={selectedEv} onSelect={setSelectedEvidence} />}
          {view === "approvals" && <Approvals status={approvalStatus} comment={comment} setComment={setComment} decide={decide} onEvidence={() => setView("evidence")} />}
          {view === "compliance" && <Compliance />}
          {view === "audit" && <Audit events={events} />}
        </div>
      </main>
      {toast && <div className="toast" role="status"><span>✓</span>{toast}</div>}
    </div>
  );
}

function Pipeline({ selectedLoan, onSelect }: { selectedLoan: string; onSelect: (id: string) => void }) {
  return <>
    <div className="metrics-grid seven">
      <Metric label="Active pipeline" value="6" detail="$3.29M unpaid principal" tone="info" />
      <Metric label="Awaiting underwriting" value="2" detail="1 due within 4 hours" tone="warn" />
      <Metric label="Open approvals" value="2" detail="Underwriting + QC" tone="warn" />
      <Metric label="Locks at risk" value="1" detail="Expires within 7 days" tone="bad" />
      <Metric label="Compliance blocks" value="0" detail="All mandatory clocks passing" tone="good" />
      <Metric label="Median cycle" value="24d" detail="↓ 3 days vs. last month" tone="good" />
      <Metric label="Touchless work" value="61%" detail="Human gates excluded" tone="info" />
    </div>
    <section className="panel pipeline-panel">
      <SectionTitle title="Active applications" kicker="West Retail · All work queues" action={<div className="table-tools"><button>Filters <b>2</b></button><button>Export</button></div>} />
      <div className="loan-table" role="table" aria-label="Active mortgage applications">
        <div className="loan-row loan-head" role="row"><span>Application</span><span>Amount</span><span>Stage</span><span>Owner</span><span>Conditions</span><span>Next deadline</span><span>Lock</span></div>
        {loans.map((loan) => <button className={`loan-row ${selectedLoan === loan.id ? "selected" : ""}`} key={loan.id} onClick={() => onSelect(loan.id)}>
          <span><strong>{loan.name}</strong><small>{loan.id} · Conventional purchase</small></span>
          <span><strong>{loan.amount}</strong><small>30-year fixed</small></span>
          <span><Pill tone={loan.tone}>{loan.stage}</Pill><small>{loan.risk} attention</small></span>
          <span><strong>{loan.owner}</strong><small>West Retail</small></span>
          <span><strong>{loan.conditions}</strong><small>{loan.approval ? `${loan.approval} approval` : "No approvals"}</small></span>
          <span><strong>{loan.deadline}</strong><small>SLA / compliance</small></span>
          <span><strong>{loan.lock}</strong><small>{loan.lock === "Open" ? "Not locked" : "Remaining"}</small></span>
        </button>)}
      </div>
    </section>
  </>;
}

function Workspace({ onEvidence, onApproval, events, approvalStatus }: { onEvidence: (id: string) => void; onApproval: () => void; events: typeof initialEvents; approvalStatus: string }) {
  return <div className="workspace-layout">
    <div className="workspace-main">
      <div className="metrics-grid four">
        <Metric label="Qualifying income" value="$10,417" detail="Was $11,667 · bonus excluded" tone="warn" />
        <Metric label="Total DTI" value="42.7%" detail="Was 38.1% · recalculated" tone="warn" />
        <Metric label="LTV" value="83.3%" detail="Was 80.0% · MI required" tone="warn" />
        <Metric label="Verified reserves" value="8.4 mo" detail="$223,106 eligible assets" tone="good" />
      </div>
      <section className="panel decision-card">
        <div className="decision-head"><div><span>Current decision candidate</span><h2>Approve with conditions</h2><p>Human underwriting required · Decision package v19</p></div><Pill tone={approvalStatus === "Approved" ? "good" : "warn"}>{approvalStatus === "Approved" ? "Signed" : "Awaiting authority"}</Pill></div>
        <div className="decision-grid">
          <div><small>Agency AUS</small><strong>DU Approve/Eligible</strong><span className="warning-text">Submission 2 is stale</span></div>
          <div><small>Requested terms</small><strong>$640,000 · 6.375%</strong><span>30-year fixed · first lien</span></div>
          <div><small>Rate lock</small><strong>Locked · 14 days</strong><span>Expires Aug 12 · 5:00 PM PT</span></div>
          <div><small>Evidence manifest</small><strong>a91d5b77…c048</strong><span>Policy 2026.07.15</span></div>
        </div>
        <div className="decision-actions"><button onClick={() => onEvidence("EV-102")}>Review actual factors</button><button className="dark-button" onClick={onApproval}>Open approval</button></div>
      </section>
      <section className="panel">
        <SectionTitle title="Borrower, loan & property" kicker="URLA-aligned snapshot · loan-data-v19" />
        <div className="fact-columns">
          <div><h3>Borrower</h3><Fact label="Applicant" value="Meera Shah" /><Fact label="SSN" value="•••-••-4821" protectedValue /><Fact label="Representative FICO" value="748" /><Fact label="Employment" value="Salaried · 5y 4m" /><Fact label="Occupancy" value="Primary residence" /></div>
          <div><h3>Loan request</h3><Fact label="Purpose" value="Purchase" /><Fact label="Product" value="Conventional 30-year fixed" /><Fact label="Loan amount" value="$640,000" /><Fact label="Purchase price" value="$800,000" /><Fact label="Channel / agency" value="Retail · Fannie Mae DU" /></div>
          <div><h3>Property</h3><Fact label="Address" value="18•• Cedar Glen Ave · San Jose, CA" /><Fact label="Type" value="1-unit SFR" /><Fact label="Appraised value" value="$768,000" changed /><Fact label="Flood" value="Zone X · not required" /><Fact label="Title" value="Exceptions under review" /></div>
        </div>
      </section>
      <section className="panel">
        <SectionTitle title="Underwriting conditions" kicker="4 total · 3 open · ordered by timing" action={<button className="text-button">View condition history</button>} />
        <div className="condition-list">
          {conditions.map((condition) => <div className="condition-row" key={condition.code}>
            <span className="condition-code">{condition.code}</span><div><strong>{condition.title}</strong><small>{condition.timing} · {condition.owner}</small></div><Pill tone={condition.tone}>{condition.status}</Pill><div><strong>{condition.due}</strong><small>{condition.resubmit ? "AUS resubmission required" : "No resubmission"}</small></div><button aria-label={`Open ${condition.code}`}>→</button>
          </div>)}
        </div>
      </section>
      <section className="panel">
        <SectionTitle title="Document package" kicker="8 documents · 90 pages · immutable versions" />
        <div className="document-grid">{documents.map(([kind, name, pages, status, tone]) => <button className="document-card" key={name}><span className="doc-icon">PDF</span><div><strong>{kind}</strong><small>{name}</small><em>{pages}</em></div><Pill tone={tone as Tone}>{status}</Pill></button>)}</div>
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

function Workflow({ running, completed, events, activeCount }: { running: boolean; completed: number[]; events: typeof initialEvents; activeCount: number }) {
  return <div className="workflow-layout">
    <section className="panel workflow-board">
      <SectionTitle title="Loan manufacturing control path" kicker={`Run status · ${running ? "executing" : "human gate"} · ${activeCount}/${agents.length} specialists complete`} action={<Pill tone={running ? "info" : "warn"}>{running ? "Running" : "Review required"}</Pill>} />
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

function EvidenceView({ selected, onSelect }: { selected: typeof evidence[number]; onSelect: (id: string) => void }) {
  return <div className="evidence-layout">
    <section className="panel evidence-list"><SectionTitle title="Material evidence" kicker="5 facts used by calculations, conditions, or decision factors" /><div className="evidence-table"><div className="evidence-row evidence-head"><span>Fact</span><span>Normalized value</span><span>Source location</span><span>Confidence</span></div>{evidence.map((item) => <button className={`evidence-row ${selected.id === item.id ? "selected" : ""}`} key={item.id} onClick={() => onSelect(item.id)}><span><strong>{item.label}</strong><small>{item.id}</small></span><span><strong>{item.value}</strong><small>{item.used.length} downstream uses</small></span><span><strong>{item.source}</strong><small>{item.location}</small></span><span><Pill tone={item.tone}>{item.confidence}</Pill></span></button>)}</div></section>
    <aside className="panel lineage-panel"><SectionTitle title={selected.label} kicker={`${selected.id} · evidence lineage`} /><div className="evidence-preview"><div className="document-paper"><span>SYNTHETIC DOCUMENT</span><small>{selected.source}</small><div className="paper-lines"><i /><i /><i className="highlight" /><i /><i /></div><b>{selected.location}</b></div><div className="normalized-box"><small>Normalized fact</small><strong>{selected.value}</strong><Pill tone={selected.tone}>{selected.confidence} confidence</Pill></div></div><h3>Transformation chain</h3><ol className="lineage-chain">{selected.lineage.map((step, index) => <li key={step}><span>{index + 1}</span><div><strong>{step}</strong><small>{index === 0 ? "Immutable source commitment" : index === selected.lineage.length - 1 ? "Versioned policy / tool result" : "Deterministic transformation"}</small></div></li>)}</ol><h3>Downstream consumers</h3><div className="consumer-list">{selected.used.map((use) => <span key={use}>{use}</span>)}</div><div className="manifest-box"><span>Evidence commitment</span><code>a91d5b77c831…c048</code><small>Included in decision package v19</small></div></aside>
  </div>;
}

function Approvals({ status, comment, setComment, decide, onEvidence }: { status: string; comment: string; setComment: (value: string) => void; decide: (action: "Approved" | "Returned" | "Escalated") => void; onEvidence: () => void }) {
  return <div className="approval-layout">
    <section className="panel approval-main"><div className="approval-hero"><div><Pill tone={status === "Approved" ? "good" : "warn"}>{status}</Pill><span>Approval UW-10428-V19</span><h2>Material-change underwriting review</h2><p>Qualifying bonus income was removed and the appraisal reduced collateral value. Review the recalculated DTI/LTV, MI condition, and refreshed AUS requirement.</p></div><div className="authority-card"><small>Required authority</small><strong>Underwriter</strong><span>Assigned to Robert Ellis</span><em>Decision version 19</em></div></div>
      <div className="approval-grid"><div><small>Candidate disposition</small><strong>Approve with conditions</strong><span>LLM has no decision authority</span></div><div><small>Current AUS finding</small><strong>Approve/Eligible</strong><span className="warning-text">Submission 2 stale</span></div><div><small>Policy snapshot</small><strong>2026.07.15</strong><span>Retail conforming · California</span></div><div><small>Evidence manifest</small><strong>a91d5b77…c048</strong><span>19 facts · 8 documents</span></div></div>
      <div className="warning-panel"><div><span>!</span><strong>Unresolved warnings</strong></div><ul><li>DU submission 2 is stale; submit loan-data-v19 before approval.</li><li>Mortgage insurance certificate remains outstanding.</li></ul></div>
      <SectionTitle title="Actual decision factors" kicker="Generated by rules and evidence · not invented by a language model" />
      <div className="factor-list"><button onClick={onEvidence}><span>INC-HISTORY</span><div><strong>Variable-income history</strong><p>Bonus excluded because the documented history does not satisfy approved policy INC-104.</p><small>2 evidence references · materially changed DTI</small></div><b>→</b></button><button onClick={onEvidence}><span>LTV-CHANGE</span><div><strong>Collateral value change</strong><p>Appraised value increased LTV to 83.3% and introduced a mortgage-insurance condition.</p><small>1 evidence reference · condition COL-212</small></div><b>→</b></button></div>
      <div className="review-form"><label htmlFor="rationale">Reviewer rationale <span>Required</span></label><textarea id="rationale" value={comment} onChange={(event) => setComment(event.target.value)} rows={4} /><div className="attestation"><input type="checkbox" defaultChecked id="attest" /><label htmlFor="attest">I reviewed the pinned application, evidence, calculations, current AUS findings, conditions, and unresolved warnings.</label></div><div className="approval-actions"><button onClick={() => decide("Returned")}>Return for work</button><button onClick={() => decide("Escalated")}>Escalate</button><button className="primary-button" onClick={() => decide("Approved")}>Authorize conditional approval</button></div></div>
    </section>
    <aside className="approval-side"><section className="panel"><SectionTitle title="Authority checks" kicker="Evaluated at submission" /><Check label="Authenticated session" value="AAL2 · current" /><Check label="Role entitlement" value="Underwriter · valid" /><Check label="Loan assignment" value="West Retail · Pod 4" /><Check label="Separation of duties" value="Pass · different originator" /><Check label="Approval limit" value="$1.25M · sufficient" /><Check label="Decision version" value="v19 · current" /></section><section className="panel"><SectionTitle title="Approval receipt" kicker="Created after action" /><div className={`receipt-placeholder ${status !== "Pending" ? "ready" : ""}`}><span>{status === "Pending" ? "Pending signature" : "Signed"}</span><strong>{status === "Pending" ? "No receipt yet" : "rcpt-human-v19…31"}</strong><small>{status === "Pending" ? "A receipt will pin identity, role, rationale, versions, and evidence manifest." : "Robert Ellis · Underwriter · decision v19"}</small></div></section></aside>
  </div>;
}

function Check({ label, value }: { label: string; value: string }) { return <div className="check-row"><span>✓</span><div><small>{label}</small><strong>{value}</strong></div></div>; }

function Compliance() {
  return <div className="compliance-layout">
    <section className="panel"><SectionTitle title="Control calendar" kicker="Mandatory deadlines and delivery evidence" /><div className="deadline-list">{deadlines.map((item) => <div className="deadline-row" key={item.label}><Dot tone={item.tone} /><div><strong>{item.label}</strong><small>{item.anchor}</small></div><div><small>Due</small><strong>{item.due}</strong></div><div><small>Satisfied</small><strong>{item.completed}</strong></div><Pill tone={item.tone}>{item.status}</Pill></div>)}</div></section>
    <section className="panel change-chain"><SectionTitle title="Changed-circumstance chain" kicker="Versioned disclosure and data effects" /><div className="change-timeline"><div className="done"><span>1</span><strong>Application complete</strong><small>Six-piece trigger · Jul 23</small></div><b>→</b><div className="done"><span>2</span><strong>Loan Estimate v1</strong><small>Delivered Jul 24</small></div><b>→</b><div className="done"><span>3</span><strong>Intent to proceed</strong><small>Received Jul 24</small></div><b>→</b><div className="warn"><span>4</span><strong>Appraisal change</strong><small>Value ↓ 4.0% · Jul 29</small></div><b>→</b><div><span>5</span><strong>Fee / MI review</strong><small>In progress</small></div></div><div className="change-note"><span>i</span><p>The collateral change activated mortgage insurance review. The fee engine has not yet asserted a permissible changed circumstance; disclosure staff must review before any revised Loan Estimate.</p></div></section>
    <section className="panel"><SectionTitle title="Closing, delivery & quality readiness" kicker="Funding is not the end of the lifecycle" /><div className="readiness-grid"><Readiness title="Pre-funding QC" status="Pending" tone="warn" detail="2 open findings" /><Readiness title="Closing Disclosure" status="Not started" tone="neutral" detail="Waiting on final approval" /><Readiness title="HMDA data" status="Ready" tone="good" detail="Edit checks passing" /><Readiness title="UCD" status="Not started" tone="neutral" detail="CD data required" /><Readiness title="ULDD" status="Draft" tone="info" detail="12 fields pending" /><Readiness title="Saleability" status="Review" tone="warn" detail="MI evidence required" /><Readiness title="Post-close QC" status="Queued" tone="neutral" detail="After funding" /><Readiness title="Servicing boarding" status="Mapped" tone="good" detail="Interface contract valid" /></div></section>
    <section className="panel"><SectionTitle title="Compliance isolation" kicker="Protected monitoring data never enters decision tasks" /><div className="isolation-diagram"><div><span>Decision plane</span><strong>Application facts · credit · income · collateral</strong><small>No protected-class monitoring fields</small></div><b>Physically and logically separated</b><div><span>Fair-lending monitoring</span><strong>Authorized portfolio analysis environment</strong><small>Restricted compliance access · population level</small></div></div></section>
  </div>;
}

function Readiness({ title, status, tone, detail }: { title: string; status: string; tone: Tone; detail: string }) { return <div className="readiness"><div><Dot tone={tone} /><span>{title}</span></div><strong>{status}</strong><small>{detail}</small></div>; }

function Audit({ events }: { events: typeof initialEvents }) {
  return <div className="audit-layout"><section className="panel"><SectionTitle title="Redacted message envelopes" kicker="Allow-listed browser event schema · application reference only" action={<Pill tone="good">DLP passing</Pill>} /><div className="audit-table"><div className="audit-row audit-head"><span>Seq / time</span><span>Event</span><span>Actor</span><span>Safe effect</span><span>Receipt</span></div>{events.map((event, index) => <div className="audit-row" key={`${event.receipt}-${index}`}><span><strong>#{108 - index}</strong><small>{event.time}</small></span><span><code>{event.kind}</code><Pill tone={event.tone}>{event.tone === "good" ? "passed" : "review"}</Pill></span><span><strong>{event.actor}</strong><small>Service identity pinned</small></span><span><strong>{event.title}</strong><small>{event.detail}</small></span><span><code>{event.receipt}</code><small>SHA-256 commitment</small></span></div>)}</div></section>
    <aside className="audit-side"><section className="panel"><SectionTitle title="Version manifest" kicker="Frozen for decision v19" /><Manifest label="Workflow" value="mortgage-conventional@1.4.0" /><Manifest label="Policy" value="retail-conforming-ca@2026.07.15" /><Manifest label="Product" value="conv-30fxd-first-lien@42" /><Manifest label="Pricing" value="2026.07.29-0915PT" /><Manifest label="AUS adapter" value="du-adapter@3.4.2" /><Manifest label="Document models" value="document-suite@2026.07-approved" /><Manifest label="Rust tool build" value="rina-engine@demo.3" /></section><section className="panel guardrail-panel"><SectionTitle title="PII & authority guardrails" kicker="Code-enforced boundaries" /><Check label="Raw SSN in event stream" value="Denied" /><Check label="Document body in prompt trace" value="Denied" /><Check label="Agent final disposition" value="Denied" /><Check label="Unversioned policy" value="Denied" /><Check label="Self-approval" value="Denied" /><Check label="Unsupported evidence claim" value="Denied" /></section></aside></div>;
}

function Manifest({ label, value }: { label: string; value: string }) { return <div className="manifest-row"><span>{label}</span><code>{value}</code></div>; }
