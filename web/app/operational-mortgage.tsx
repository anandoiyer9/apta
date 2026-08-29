"use client";

import { useCallback, useEffect, useState } from "react";
import { AgentCommunicationLedgerView, type AgentCommunicationProofSummary } from "./agent-communication-ledger";

export type OperationalView = "queues" | "case" | "workflow" | "approval" | "compliance" | "audit";
type ApiStatus = "checking" | "connected" | "offline";
type DeploymentMode = "baseline" | "weilliptic";

type JsonRecord = Record<string, unknown>;
type Actor = {
  principal_id: string;
  display_name: string;
  role: string;
  team: string;
  can_start_workflow: boolean;
  can_review: boolean;
  can_determine: boolean;
  can_review_compliance: boolean;
};
type QueueCounts = Record<"all" | "unprocessed" | "processing" | "human_review" | "final_approved" | "final_declined" | "compliance_review", number>;
type QueueItem = {
  application_id: string;
  loan_number: string;
  borrower_name: string;
  city: string;
  state_code: string;
  property_address_masked: string;
  loan_amount_cents: number;
  representative_score: number | null;
  dti_bps: number | null;
  ltv_bps: number | null;
  note_rate_bps: number | null;
  queue_category: string;
  workflow_stage: string;
  proposed_disposition: string | null;
  decision_status: string | null;
  risk_tier: string;
  assigned_owner: string;
  open_human_tasks: number;
  open_conditions: number;
  compliance_flags: number;
  stage_age_hours: number;
  due_at: string | null;
};
type QueuePage = {
  actor: Actor;
  counts: QueueCounts;
  selected_queue: string;
  page: number;
  page_size: number;
  total_items: number;
  total_pages: number;
  items: QueueItem[];
};
type BureauItem = {
  bureau: string;
  score: number;
  score_model: string;
  report_reference: string;
  pulled_at: string;
  monthly_debt_cents: number;
  utilization_bps: number;
  late_payments_24m: number;
  bankruptcies: number;
  fraud_alert: boolean;
  source_commitment: string;
};
type DocumentItem = {
  document_id: string;
  document_type: string;
  status: string;
  classification: string;
  file_name: string;
  version: number;
  page_count: number;
  sha256: string;
  received_at: string | null;
  content_preview: string;
  extracted_fields: JsonRecord;
};
type AgentStep = {
  sequence: number;
  step_code: string;
  agent_code: string | null;
  agent_name: string | null;
  implementation_kind: string | null;
  status: string;
  started_at: string | null;
  completed_at: string | null;
  duration_ms: number | null;
  safe_summary: string | null;
  policy_snapshot_id: string | null;
  model_snapshot_id: string | null;
  prompt_snapshot_id: string | null;
  input_commitment: string | null;
  output_commitment: string | null;
};
type Handoff = {
  sequence: number;
  handoff_id: string;
  from_agent: string;
  from_agent_name: string;
  to_agent: string;
  to_agent_name: string;
  purpose: string;
  payload_mode: string;
  safe_payload: JsonRecord;
  contains_restricted_fields: boolean;
  payload_commitment: string;
  sent_at: string;
  acknowledged_at: string | null;
  custody_model: string;
  record_id: string | null;
  previous_record_commitment: string | null;
};
type DecisionFactor = {
  sequence: number;
  code: string;
  category: string;
  description: string;
  policy_rule_id: string;
  observed_value: string | null;
  threshold_value: string | null;
  adverse_action_reason: boolean;
  evidence_refs: unknown;
};
type PolicyRetrieval = {
  retrieval_id: string;
  agent_code: string;
  query_text: string;
  policy_document_id: string;
  policy_title: string;
  policy_version: string;
  section_reference: string;
  section_title: string;
  retrieved_text: string;
  relevance_bps: number;
  retrieval_engine_version: string;
  query_commitment: string;
  result_commitment: string;
  retrieved_at: string;
};
type ComplianceCheck = {
  check_type: string;
  status: string;
  regulation_reference: string;
  policy_rule_id: string;
  summary: string;
  blocking: boolean;
  performed_by: string;
  performed_at: string;
};
type Pricing = {
  note_rate_bps: number | null;
  apr_bps: number | null;
  apor_bps: number | null;
  apor_spread_bps: number | null;
  hpml_threshold_bps: number | null;
  hpml_status: string;
  hoepa_status: string;
  rate_sheet_id: string | null;
  pricing_engine_version: string | null;
  base_price_bps: number | null;
  risk_adjustment_bps: number | null;
  pricing_adjustments: unknown;
  comparator_median_rate_bps: number | null;
  comparator_delta_bps: number | null;
  state_review_status: string;
};
type CaseReview = {
  actor: Actor;
  application: JsonRecord;
  borrower: JsonRecord;
  property: JsonRecord;
  loan: JsonRecord;
  credit_reports: BureauItem[];
  documents: DocumentItem[];
  agent_steps: AgentStep[];
  agent_handoffs: Handoff[];
  decision: JsonRecord | null;
  decision_factors: DecisionFactor[];
  pricing: Pricing;
  compliance_checks: ComplianceCheck[];
  policy_retrievals: PolicyRetrieval[];
  human_task: JsonRecord | null;
  evidence_custody: JsonRecord;
};
type ComplianceReview = {
  case: CaseReview;
  fair_lending_review: JsonRecord | null;
  complaint: JsonRecord | null;
  adverse_action_notice: JsonRecord | null;
  comparators: JsonRecord[];
  protected_attribute_control: JsonRecord;
  investigation_findings: JsonRecord[];
};

const principals = {
  maya_chen: { name: "Maya Chen", role: "Loan officer" },
  robert_ellis: { name: "Robert Ellis", role: "Senior underwriter" },
  ada_brooks: { name: "Ada Brooks", role: "Compliance officer" },
} as const;
type PrincipalId = keyof typeof principals;
const queueLabels: Record<keyof QueueCounts, string> = {
  all: "All files",
  unprocessed: "Not processed",
  processing: "In processing",
  human_review: "Awaiting sign-off",
  final_approved: "Approved",
  final_declined: "Declined",
  compliance_review: "Compliance review",
};

const apiBase = () => process.env.NEXT_PUBLIC_APTA_API_BASE ?? "http://127.0.0.1:8080";
const money = (cents: unknown) => typeof cents === "number" ? new Intl.NumberFormat("en-US", { style: "currency", currency: "USD", maximumFractionDigits: 0 }).format(cents / 100) : "—";
const pct = (bps: unknown, digits = 2) => typeof bps === "number" ? `${(bps / 100).toFixed(digits)}%` : "—";
const shortDate = (value: unknown) => typeof value === "string" ? new Date(value).toLocaleString([], { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) : "—";
const textValue = (record: JsonRecord | null | undefined, key: string, fallback = "—") => {
  const value = record?.[key];
  return typeof value === "string" || typeof value === "number" ? String(value) : fallback;
};
const numberValue = (record: JsonRecord | null | undefined, key: string) => typeof record?.[key] === "number" ? record[key] as number : null;
const toneFor = (value: string | null | undefined) => {
  const normalized = value?.toLowerCase() ?? "";
  if (normalized.includes("declin") || normalized.includes("fail") || normalized.includes("gap")) return "bad";
  if (normalized.includes("review") || normalized.includes("pending") || normalized.includes("condition") || normalized.includes("suspend")) return "warn";
  if (normalized.includes("approv") || normalized.includes("pass") || normalized.includes("complete")) return "good";
  return "info";
};

async function requestJson<T>(path: string, principal: PrincipalId, init?: RequestInit): Promise<T> {
  const response = await fetch(`${apiBase()}${path}`, {
    ...init,
    headers: { "X-Apta-Principal-Id": principal, ...(init?.headers ?? {}) },
  });
  const payload = await response.json() as T & { error?: { message?: string } };
  if (!response.ok) throw new Error(payload.error?.message ?? `Request failed (${response.status})`);
  return payload;
}

function StatusPill({ value }: { value: string | null | undefined }) {
  return <span className={`op-pill op-${toneFor(value)}`}>{value?.replaceAll("_", " ") ?? "not available"}</span>;
}

function PersonaSwitch({ value, onChange, allowed }: { value: PrincipalId; onChange: (value: PrincipalId) => void; allowed: PrincipalId[] }) {
  return (
    <div className="op-persona" aria-label="Operating role">
      {allowed.map((id) => <button key={id} className={value === id ? "active" : ""} onClick={() => onChange(id)}><strong>{principals[id].name}</strong><small>{principals[id].role}</small></button>)}
    </div>
  );
}

function LoadingState({ label }: { label: string }) {
  return <div className="op-empty"><span className="op-spinner" /><strong>{label}</strong><small>Reading the live PostgreSQL operational record.</small></div>;
}

function ErrorState({ error, retry }: { error: string; retry: () => void }) {
  return <div className="op-empty op-error"><strong>Unable to load this operational record</strong><small>{error}</small><button onClick={retry}>Retry</button></div>;
}

export function OperationalMortgageConsole({
  mode,
  selectedApplicationId,
  onSelectApplication,
  onNavigate,
  onToast,
  apiStatus,
  deploymentMode,
}: {
  mode: OperationalView;
  selectedApplicationId: string;
  onSelectApplication: (id: string) => void;
  onNavigate: (view: "workspace" | "workflow" | "approvals" | "compliance") => void;
  onToast: (message: string) => void;
  apiStatus: ApiStatus;
  deploymentMode: DeploymentMode;
}) {
  if (mode === "queues") return <OperationalQueues onSelectApplication={onSelectApplication} onNavigate={onNavigate} onToast={onToast} />;
  if (mode === "compliance") return <ComplianceWorkspace applicationId={selectedApplicationId} onSelectApplication={onSelectApplication} onToast={onToast} />;
  if (mode === "audit") return <OperationalAuditWorkspace applicationId={selectedApplicationId} apiStatus={apiStatus} deploymentMode={deploymentMode} onToast={onToast} />;
  return <CaseWorkspace key={mode} mode={mode} applicationId={selectedApplicationId} onNavigate={onNavigate} onToast={onToast} apiStatus={apiStatus} deploymentMode={deploymentMode} />;
}

function OperationalQueues({ onSelectApplication, onNavigate, onToast }: {
  onSelectApplication: (id: string) => void;
  onNavigate: (view: "workspace" | "workflow" | "approvals" | "compliance") => void;
  onToast: (message: string) => void;
}) {
  const [principal, setPrincipal] = useState<PrincipalId>("maya_chen");
  const [queue, setQueue] = useState<keyof QueueCounts>("human_review");
  const [page, setPage] = useState(1);
  const [search, setSearch] = useState("");
  const [committedSearch, setCommittedSearch] = useState("");
  const [data, setData] = useState<QueuePage | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [workingId, setWorkingId] = useState("");

  const load = useCallback(async () => {
    setLoading(true); setError("");
    try {
      const query = new URLSearchParams({ queue, page: String(page), page_size: "20" });
      if (committedSearch) query.set("search", committedSearch);
      setData(await requestJson<QueuePage>(`/api/operations/queues?${query}`, principal));
    } catch (cause) { setError(cause instanceof Error ? cause.message : "Unknown queue error"); }
    finally { setLoading(false); }
  }, [committedSearch, page, principal, queue]);
  // Queue state is synchronized with the external mortgage operations API.
  // eslint-disable-next-line react-hooks/set-state-in-effect
  useEffect(() => { void load(); }, [load]);

  const startWorkflow = async (item: QueueItem) => {
    setWorkingId(item.application_id);
    try {
      const result = await requestJson<{ completed_agent_steps: number; recorded_handoffs: number; proposed_disposition: string }>(`/api/operations/applications/${item.application_id}/process`, principal, { method: "POST" });
      onToast(`${item.loan_number}: ${result.completed_agent_steps} agents completed · ${result.recorded_handoffs} handoffs recorded · human review opened`);
      onSelectApplication(item.application_id);
      await load();
      onNavigate("workflow");
    } catch (cause) { onToast(cause instanceof Error ? cause.message : "Workflow could not start"); }
    finally { setWorkingId(""); }
  };

  return (
    <div className="op-stack">
      <div className="panel op-command-bar">
        <div><span>OPERATING AS</span><h2>Retail mortgage work queues</h2><p>Every row is a normalized PostgreSQL application, not a front-end fixture.</p></div>
        <PersonaSwitch value={principal} onChange={(value) => { setPrincipal(value); setPage(1); }} allowed={["maya_chen", "robert_ellis", "ada_brooks"]} />
      </div>
      {data && <div className="op-queue-tabs">
        {(Object.keys(queueLabels) as (keyof QueueCounts)[]).map((key) => <button key={key} className={queue === key ? "active" : ""} onClick={() => { setQueue(key); setPage(1); }}><span>{queueLabels[key]}</span><strong>{data.counts[key]}</strong></button>)}
      </div>}
      <div className="panel">
        <div className="op-table-toolbar">
          <div><strong>{queueLabels[queue]}</strong><small>{data ? `${data.total_items} applications · page ${data.page} of ${Math.max(data.total_pages, 1)}` : "Loading portfolio"}</small></div>
          <form onSubmit={(event) => { event.preventDefault(); setPage(1); setCommittedSearch(search.trim()); }}><input value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search borrower, loan number, city…" /><button>Search</button></form>
        </div>
        {loading ? <LoadingState label="Loading mortgage queue" /> : error ? <ErrorState error={error} retry={() => void load()} /> : <div className="op-loan-table">
          <div className="op-loan-row op-head"><span>Borrower / loan</span><span>Property</span><span>Request</span><span>Credit / ratios</span><span>Stage / risk</span><span>Owner / SLA</span><span>Action</span></div>
          {data?.items.map((item) => <div className="op-loan-row" key={item.application_id}>
            <button className="op-cell-link" onClick={() => { onSelectApplication(item.application_id); onNavigate("workspace"); }}><strong>{item.borrower_name}</strong><small>{item.loan_number} · {item.application_id}</small></button>
            <span><strong>{item.city}, {item.state_code}</strong><small>{item.property_address_masked}</small></span>
            <span><strong>{money(item.loan_amount_cents)}</strong><small>{item.open_conditions} open conditions</small></span>
            <span><strong>{item.representative_score ?? "—"} FICO</strong><small>{pct(item.dti_bps)} DTI · {pct(item.ltv_bps)} LTV</small></span>
            <span><StatusPill value={item.queue_category} /><small>{item.workflow_stage.replaceAll("_", " ")} · {item.risk_tier}</small></span>
            <span><strong>{item.assigned_owner}</strong><small>{item.stage_age_hours}h in stage{item.due_at ? ` · due ${shortDate(item.due_at)}` : ""}</small></span>
            <span className="op-row-actions">{item.queue_category === "unprocessed" && data?.actor.can_start_workflow ? <button className="op-primary" disabled={workingId === item.application_id} onClick={() => void startWorkflow(item)}>{workingId === item.application_id ? "Processing…" : "Start review"}</button> : <button onClick={() => { onSelectApplication(item.application_id); onNavigate(item.queue_category === "compliance_review" ? "compliance" : item.queue_category === "human_review" ? "approvals" : "workspace"); }}>Open file</button>}</span>
          </div>)}
          {!data?.items.length && <div className="op-empty"><strong>No applications match this queue</strong><small>Try a different status or clear the search.</small></div>}
        </div>}
        {data && data.total_pages > 1 && <div className="op-pagination"><button disabled={page <= 1} onClick={() => setPage((value) => value - 1)}>Previous</button><span>Page {page} of {data.total_pages}</span><button disabled={page >= data.total_pages} onClick={() => setPage((value) => value + 1)}>Next</button></div>}
      </div>
    </div>
  );
}

function CaseWorkspace({ mode, applicationId, onNavigate, onToast, apiStatus, deploymentMode }: {
  mode: "case" | "workflow" | "approval";
  applicationId: string;
  onNavigate: (view: "workspace" | "workflow" | "approvals" | "compliance") => void;
  onToast: (message: string) => void;
  apiStatus: ApiStatus;
  deploymentMode: DeploymentMode;
}) {
  const [principal, setPrincipal] = useState<PrincipalId>(mode === "approval" ? "robert_ellis" : "maya_chen");
  const [data, setData] = useState<CaseReview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [document, setDocument] = useState<DocumentItem | null>(null);
  const [working, setWorking] = useState(false);
  const [rationale, setRationale] = useState("I reviewed the source documents, bureau reports, calculated ratios, appraisal, applicable policy findings, and agent recommendation against the current decision snapshot.");
  const [declineReasons, setDeclineReasons] = useState<string[]>([]);

  const load = useCallback(async () => {
    setLoading(true); setError("");
    try { setData(await requestJson<CaseReview>(`/api/operations/applications/${applicationId}`, principal)); }
    catch (cause) { setError(cause instanceof Error ? cause.message : "Unknown case error"); }
    finally { setLoading(false); }
  }, [applicationId, principal]);
  // Case state is synchronized with the external mortgage operations API.
  // eslint-disable-next-line react-hooks/set-state-in-effect
  useEffect(() => { void load(); }, [load]);

  const process = async () => {
    setWorking(true);
    try {
      const result = await requestJson<{ completed_agent_steps: number; recorded_handoffs: number }>(`/api/operations/applications/${applicationId}/process`, principal, { method: "POST" });
      onToast(`${result.completed_agent_steps} agents completed with ${result.recorded_handoffs} persisted handoffs`);
      await load();
    } catch (cause) { onToast(cause instanceof Error ? cause.message : "Workflow failed"); }
    finally { setWorking(false); }
  };
  const determine = async (outcome: string) => {
    if (outcome === "decline" && declineReasons.length === 0) { onToast("Select at least one specific adverse-action reason."); return; }
    setWorking(true);
    try {
      const result = await requestJson<{ outcome: string; decision_id: string; adverse_action_notice_id: string | null }>(`/api/operations/applications/${applicationId}/determine`, principal, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ outcome, rationale, adverse_action_reason_codes: outcome === "decline" ? declineReasons : [] }),
      });
      onToast(`${result.outcome.replaceAll("_", " ")} recorded · decision ${result.decision_id}${result.adverse_action_notice_id ? " · adverse-action draft created" : ""}`);
      await load();
    } catch (cause) { onToast(cause instanceof Error ? cause.message : "Decision failed"); }
    finally { setWorking(false); }
  };

  if (loading) return <LoadingState label="Loading the decision file" />;
  if (error || !data) return <ErrorState error={error || "Case not found"} retry={() => void load()} />;
  const app = data.application;
  const borrower = data.borrower;
  const loan = data.loan;
  const property = data.property;
  const queue = textValue(app, "application_status") === "active" && data.decision?.decision_status === "pending_human" ? "human_review" : textValue(app, "workflow_stage");
  const allowed: PrincipalId[] = mode === "approval" ? ["maya_chen", "robert_ellis"] : ["maya_chen", "robert_ellis", "ada_brooks"];

  return <div className="op-stack">
    <div className="panel op-case-header">
      <div className="op-case-title"><span>{textValue(app, "loan_number")} · {applicationId}</span><h2>{textValue(borrower, "display_name")}</h2><p>{textValue(property, "address")} · {textValue(loan, "product_code")}</p></div>
      <div className="op-case-controls"><StatusPill value={queue} /><PersonaSwitch value={principal} onChange={setPrincipal} allowed={allowed} /></div>
      <div className="op-case-nav"><button className={mode === "case" ? "active" : ""} onClick={() => onNavigate("workspace")}>Decision file</button><button className={mode === "workflow" ? "active" : ""} onClick={() => onNavigate("workflow")}>Agent workflow</button><button className={mode === "approval" ? "active" : ""} onClick={() => onNavigate("approvals")}>Human sign-off</button><button onClick={() => onNavigate("compliance")}>Compliance review</button></div>
    </div>
    {mode === "case" && <DecisionFile data={data} onDocument={setDocument} />}
    {mode === "workflow" && <WorkflowFile data={data} working={working} onProcess={() => void process()} apiStatus={apiStatus} deploymentMode={deploymentMode} onProofComplete={async () => { onToast("Weilliptic returned protected handoff evidence and auditor receipt identifiers"); await load(); }} />}
    {mode === "approval" && <ApprovalFile data={data} rationale={rationale} setRationale={setRationale} declineReasons={declineReasons} setDeclineReasons={setDeclineReasons} working={working} determine={determine} />}
    {document && <DocumentModal document={document} close={() => setDocument(null)} />}
  </div>;
}

function DecisionFile({ data, onDocument }: { data: CaseReview; onDocument: (document: DocumentItem) => void }) {
  const app = data.application, borrower = data.borrower, loan = data.loan, property = data.property, decision = data.decision;
  const comparables = Array.isArray(property.comparables) ? property.comparables as JsonRecord[] : [];
  return <>
    <div className="op-metrics">
      <div><small>Loan request</small><strong>{money(numberValue(loan, "loan_amount_cents"))}</strong><span>{textValue(loan, "agency")} · 30-year fixed</span></div>
      <div><small>Tri-merge score</small><strong>{data.credit_reports.length ? [...data.credit_reports].sort((a,b) => a.score-b.score)[1]?.score : "—"}</strong><span>{data.credit_reports.length} bureau reports</span></div>
      <div><small>DTI / LTV</small><strong>{pct(numberValue(loan, "calculated_dti_bps"))} / {pct(numberValue(loan, "calculated_ltv_bps"))}</strong><span>Deterministic Rust calculations</span></div>
      <div><small>Appraised value</small><strong>{money(numberValue(property, "appraised_value_cents"))}</strong><span>{comparables.length} local comparables</span></div>
      <div><small>Proposed decision</small><strong>{textValue(decision, "disposition").replaceAll("_", " ")}</strong><span>{textValue(decision, "decision_status")}</span></div>
    </div>
    <div className="op-two-column">
      <div className="op-stack">
        <section className="panel"><div className="op-section-title"><div><span>UNDERWRITING BASIS</span><h3>Decision factors and policy thresholds</h3></div><StatusPill value={textValue(decision, "decision_status")} /></div>
          <div className="op-factor-list">{data.decision_factors.map((factor) => <div key={`${factor.sequence}-${factor.code}`}><span className={`op-factor-mark ${factor.adverse_action_reason ? "bad" : "good"}`}>{factor.adverse_action_reason ? "!" : "✓"}</span><div><strong>{factor.description}</strong><small>{factor.code} · {factor.category} · {factor.policy_rule_id}</small></div><div><b>{factor.observed_value ?? "—"}</b><small>threshold {factor.threshold_value ?? "—"}</small></div></div>)}</div>
        </section>
        <section className="panel"><div className="op-section-title"><div><span>INDEPENDENT CREDIT SOURCES</span><h3>Three-bureau credit agent review</h3></div><span className="op-source-count">3 source commitments</span></div>
          <div className="op-credit-grid">{data.credit_reports.map((report) => <div key={report.bureau}><span>{report.bureau}</span><strong>{report.score}</strong><small>{report.score_model}</small><dl><div><dt>Utilization</dt><dd>{pct(report.utilization_bps)}</dd></div><div><dt>Monthly debt</dt><dd>{money(report.monthly_debt_cents)}</dd></div><div><dt>Late pays</dt><dd>{report.late_payments_24m}</dd></div></dl><code>{report.report_reference}</code></div>)}</div>
        </section>
        <section className="panel"><div className="op-section-title"><div><span>COLLATERAL REVIEW</span><h3>Appraisal and local comparables</h3></div><StatusPill value={textValue(property, "appraisal_status")} /></div>
          <div className="op-comps">{comparables.map((comp, index) => <div key={index}><strong>{textValue(comp, "address")}</strong><span>{shortDate(comp.sale_date)} · {textValue(comp, "distance_miles")} mi</span><b>{money(numberValue(comp, "sale_price_cents"))}</b><small>Adjusted {money(numberValue(comp, "adjusted_value_cents"))}</small></div>)}</div>
        </section>
      </div>
      <aside className="op-stack">
        <section className="panel"><div className="op-section-title"><div><span>APPLICATION</span><h3>Verified applicant record</h3></div></div><div className="op-key-values">
          <div><span>Applicant</span><strong>{textValue(borrower, "display_name")}</strong></div><div><span>SSN</span><strong>{textValue(borrower, "ssn_masked")}</strong></div><div><span>Email</span><strong>{textValue(borrower, "email_masked")}</strong></div><div><span>Owner</span><strong>{textValue(app, "assigned_owner")}</strong></div><div><span>Received</span><strong>{shortDate(app.received_at)}</strong></div><div><span>Risk tier</span><strong>{textValue(app, "risk_tier")}</strong></div>
        </div></section>
        <section className="panel"><div className="op-section-title"><div><span>SOURCE DOCUMENTS</span><h3>Application file</h3></div><b>{data.documents.length}</b></div><div className="op-doc-list">{data.documents.map((doc) => <button key={doc.document_id} onClick={() => onDocument(doc)}><span>PDF</span><div><strong>{doc.file_name}</strong><small>{doc.document_type.replaceAll("_", " ")} · v{doc.version} · {doc.page_count} pages</small></div><StatusPill value={doc.status} /></button>)}</div></section>
        <section className="panel"><div className="op-section-title"><div><span>PRICING</span><h3>Rate and compliance context</h3></div></div><div className="op-key-values"><div><span>Note rate / APR</span><strong>{pct(data.pricing.note_rate_bps)} / {pct(data.pricing.apr_bps)}</strong></div><div><span>APOR spread</span><strong>{pct(data.pricing.apor_spread_bps)}</strong></div><div><span>HPML / HOEPA</span><strong>{data.pricing.hpml_status} / {data.pricing.hoepa_status}</strong></div><div><span>Rate sheet</span><strong>{data.pricing.rate_sheet_id ?? "—"}</strong></div></div></section>
      </aside>
    </div>
    <PolicyPanel policies={data.policy_retrievals} />
  </>;
}

function WorkflowFile({ data, working, onProcess, apiStatus, deploymentMode, onProofComplete }: {
  data: CaseReview;
  working: boolean;
  onProcess: () => void;
  apiStatus: ApiStatus;
  deploymentMode: DeploymentMode;
  onProofComplete: () => void | Promise<void>;
}) {
  const hasExecution = data.agent_handoffs.length > 0;
  const applicationId = textValue(data.application, "application_id");
  const loanNumber = textValue(data.application, "loan_number");
  const externalProofReturned = deploymentMode === "weilliptic"
    && hasExecution
    && data.agent_handoffs.every((handoff) => handoff.record_id?.startsWith("weilliptic:"));
  return <>
    <section className="panel op-workflow-summary"><div><span>BOUNDED AGENT CONSTELLATION</span><h3>{hasExecution ? `${data.agent_steps.filter((step) => step.status === "completed").length} completed steps · ${data.agent_handoffs.length} persisted handoffs` : "This application has not entered agent processing"}</h3><p>Agents verify bounded facts and recommend. Deterministic Rust services calculate material ratios and preserve human decision authority.</p></div>{!hasExecution && data.actor.can_start_workflow && <button className="op-primary" disabled={working} onClick={onProcess}>{working ? "Running live workflow…" : "Start agent review"}</button>}</section>
    <div className="op-step-track">{data.agent_steps.map((step, index) => <div key={step.step_code} className={`op-step ${step.status}`}><span>{String(step.sequence).padStart(2,"0")}</span><strong>{step.agent_name ?? step.step_code.replaceAll("_", " ")}</strong><small>{step.implementation_kind ?? "human authority"}</small><StatusPill value={step.status} />{index < data.agent_steps.length - 1 && <i>→</i>}</div>)}</div>
    {hasExecution ? <div className="op-handoff-list">{data.agent_handoffs.map((handoff) => <article className="panel op-handoff" key={handoff.handoff_id}>
      <div className="op-handoff-route"><span>{String(handoff.sequence).padStart(2,"0")}</span><div><strong>{handoff.from_agent_name}</strong><small>{handoff.from_agent}</small></div><b>→</b><div><strong>{handoff.to_agent_name}</strong><small>{handoff.to_agent}</small></div><StatusPill value="recorded" /></div>
      <div className="op-handoff-body"><div><small>PURPOSE</small><p>{handoff.purpose}</p><dl><div><dt>Sent</dt><dd>{shortDate(handoff.sent_at)}</dd></div><div><dt>Payload mode</dt><dd>{externalProofReturned ? "encrypted envelope" : handoff.payload_mode.replaceAll("_", " ")}</dd></div><div><dt>Restricted fields</dt><dd>{handoff.contains_restricted_fields ? "Present" : "None detected"}</dd></div></dl></div><pre>{externalProofReturned ? JSON.stringify({ protected_projection: "Ciphertext and field evidence in the receipt-bound ledger below", payload_commitment: handoff.payload_commitment }, null, 2) : JSON.stringify(handoff.safe_payload, null, 2)}</pre></div>
      <div className="op-custody-line"><span>{externalProofReturned ? "Auditor receipt" : "Institution log"}</span><code>{handoff.record_id ?? "no execution record"}</code><span>Payload commitment</span><code>{handoff.payload_commitment}</code></div>
    </article>)}</div> : <div className="panel op-empty"><strong>No synthesized replay</strong><small>Start the workflow to execute the real Rust orchestration and persist each agent step and communication.</small></div>}
    <section className="panel op-control-gap"><div><span>{deploymentMode === "weilliptic" ? "INSTITUTIONAL RECORD + EXTERNAL PROOF PLANE" : "CONVENTIONAL EVIDENCE CUSTODY"}</span><h3>{textValue(data.evidence_custody, "record_count", "0")} execution records under institution control</h3><p>{deploymentMode === "weilliptic" ? "These operational records remain the system of record. Independent evidence is claimed only after envelope verification and live Weilliptic Auditor calls return successfully." : textValue(data.evidence_custody, "warning")}</p></div><div><strong>Reproducible</strong><span>Yes</span><strong>External proof</strong><span>{externalProofReturned ? "Auditor receipts persisted" : deploymentMode === "weilliptic" ? "Pending live execution" : "Not available"}</span><strong>Custody model</strong><span>{textValue(data.evidence_custody, "model")}</span></div></section>
    {hasExecution && <AgentCommunicationLedgerView applicationId={applicationId} loanNumber={loanNumber} apiStatus={apiStatus} deploymentMode={deploymentMode} onProofComplete={onProofComplete} />}
  </>;
}

function ApprovalFile({ data, rationale, setRationale, declineReasons, setDeclineReasons, working, determine }: {
  data: CaseReview;
  rationale: string;
  setRationale: (value: string) => void;
  declineReasons: string[];
  setDeclineReasons: (value: string[]) => void;
  working: boolean;
  determine: (outcome: string) => Promise<void>;
}) {
  const decision = data.decision;
  const isPending = ["pending_human", "pending_review"].includes(textValue(decision, "decision_status"));
  const reasonOptions = [
    ["CREDIT_HISTORY", "Credit history did not meet product requirements"],
    ["EXCESSIVE_OBLIGATIONS", "Monthly obligations were too high for verified income"],
    ["INADEQUATE_COLLATERAL", "Collateral did not support the requested amount"],
    ["INSUFFICIENT_INCOME", "Sufficient qualifying income could not be verified"],
    ["UNVERIFIABLE_INFORMATION", "Required information could not be verified"],
  ];
  return <div className="op-approval-layout">
    <div className="op-stack">
      <section className="panel op-approval-hero"><div><span>AGENT RECOMMENDATION · NOT A FINAL DECISION</span><h2>{textValue(decision, "disposition").replaceAll("_", " ")}</h2><p>{textValue(decision, "summary")}</p></div><div><small>Decision snapshot</small><strong>v{textValue(decision, "decision_version")}</strong><span>{textValue(decision, "policy_version")}</span><StatusPill value={textValue(decision, "decision_status")} /></div></section>
      <section className="panel"><div className="op-section-title"><div><span>MATERIAL FACTORS</span><h3>Evidence and policy findings requiring human judgment</h3></div></div><div className="op-factor-list">{data.decision_factors.map((factor) => <div key={factor.code}><span className={`op-factor-mark ${factor.adverse_action_reason ? "bad" : "good"}`}>{factor.adverse_action_reason ? "!" : "✓"}</span><div><strong>{factor.description}</strong><small>{factor.policy_rule_id} · evidence {JSON.stringify(factor.evidence_refs)}</small></div><div><b>{factor.observed_value}</b><small>{factor.threshold_value}</small></div></div>)}</div></section>
      {isPending ? <section className="panel op-determination-form"><div className="op-section-title"><div><span>HUMAN AUTHORITY</span><h3>Record a final credit determination</h3></div><StatusPill value={data.actor.can_determine ? "authorized" : "review only"} /></div>
        {!data.actor.can_determine && <div className="op-authority-warning"><strong>Separation of duties enforced</strong><p>{data.actor.display_name} may review this file but cannot issue a credit determination. Switch to an authorized underwriter to sign.</p></div>}
        <label>Reviewer rationale <span>required</span><textarea rows={5} value={rationale} onChange={(event) => setRationale(event.target.value)} /></label>
        <fieldset><legend>Specific reasons if declining</legend>{reasonOptions.map(([code, label]) => <label key={code}><input type="checkbox" checked={declineReasons.includes(code)} onChange={(event) => setDeclineReasons(event.target.checked ? [...declineReasons, code] : declineReasons.filter((value) => value !== code))} /><span><strong>{label}</strong><small>{code}</small></span></label>)}</fieldset>
        <div className="op-decision-actions"><button disabled={!data.actor.can_determine || working} onClick={() => void determine("suspend")}>Suspend for evidence</button><button disabled={!data.actor.can_determine || working} onClick={() => void determine("decline")} className="op-decline">Decline</button><button disabled={!data.actor.can_determine || working} onClick={() => void determine("approve_with_conditions")} className="op-primary">Approve with conditions</button></div>
      </section> : <section className="panel op-final-decision"><span>FINAL HUMAN DETERMINATION</span><h3>{textValue(decision, "disposition").replaceAll("_", " ")}</h3><p>{textValue(decision, "summary")}</p><div><strong>{textValue(decision, "decided_by")}</strong><small>{shortDate(decision?.decided_at)} · {textValue(decision, "authority_type")}</small><code>{textValue(decision, "decision_commitment")}</code></div></section>}
    </div>
    <aside className="op-stack"><section className="panel"><div className="op-section-title"><div><span>CONTROL GATES</span><h3>Pre-decision checks</h3></div></div>{data.compliance_checks.map((check) => <div className="op-check-row" key={check.check_type}><span>{check.status === "pass" ? "✓" : "!"}</span><div><strong>{check.summary}</strong><small>{check.regulation_reference} · {check.policy_rule_id}</small></div><StatusPill value={check.status} /></div>)}</section><PolicyPanel policies={data.policy_retrievals} compact /></aside>
  </div>;
}

function ComplianceWorkspace({ applicationId, onSelectApplication, onToast }: { applicationId: string; onSelectApplication: (id: string) => void; onToast: (message: string) => void }) {
  const [principal, setPrincipal] = useState<PrincipalId>("ada_brooks");
  const [data, setData] = useState<ComplianceReview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const [document, setDocument] = useState<DocumentItem | null>(null);
  const load = useCallback(async () => { setLoading(true); setError(""); try { setData(await requestJson<ComplianceReview>(`/api/operations/applications/${applicationId}/compliance`, principal)); } catch (cause) { setError(cause instanceof Error ? cause.message : "Unknown compliance error"); } finally { setLoading(false); } }, [applicationId, principal]);
  // Investigation state is synchronized with the external compliance API.
  // eslint-disable-next-line react-hooks/set-state-in-effect
  useEffect(() => { void load(); }, [load]);
  if (loading) return <LoadingState label="Loading fair-lending investigation" />;
  if (error || !data) return <ErrorState error={error || "Review not found"} retry={() => void load()} />;
  const review = data.fair_lending_review, complaint = data.complaint, notice = data.adverse_action_notice, caseData = data.case;
  return <div className="op-stack">
    <div className="panel op-command-bar"><div><span>COMPLIANCE INVESTIGATION</span><h2>{textValue(caseData.borrower, "display_name")} · {textValue(caseData.application, "loan_number")}</h2><p>Reproduce the decision from source evidence, applied policy, pricing, and matched-file analysis.</p></div><PersonaSwitch value={principal} onChange={setPrincipal} allowed={["ada_brooks", "robert_ellis"]} /></div>
    <div className="op-investigation-banner"><div><span>CASE TRIGGER</span><strong>{textValue(review, "trigger_type", complaint ? "consumer complaint" : "targeted monitoring").replaceAll("_", " ")}</strong><small>{textValue(complaint, "complaint_id", "No consumer complaint")}</small></div><div><span>REVIEW STATUS</span><strong>{textValue(review, "review_status", "monitoring")}</strong><small>Due {shortDate(complaint?.response_due_at)}</small></div><div><span>DECISION REPRODUCIBLE</span><strong>{String(review?.agent_decision_reproducible ?? false)}</strong><small>{textValue(review, "evidence_chain_status")}</small></div><div><span>PROTECTED DATA USED</span><strong>{String(review?.protected_class_data_used_in_decision ?? false)}</strong><small>Decision payload scan {textValue(data.protected_attribute_control, "decision_payload_scan")}</small></div></div>
    {complaint && <section className="panel op-complaint"><div><span>CONSUMER ALLEGATION</span><h3>{textValue(complaint, "complaint_type").replaceAll("_", " ")}</h3><p>{textValue(complaint, "allegation_summary")}</p></div><div><small>Received</small><strong>{shortDate(complaint.received_at)}</strong><small>Response due</small><strong>{shortDate(complaint.response_due_at)}</strong><StatusPill value={textValue(complaint, "investigation_status")} /></div></section>}
    <div className="op-findings">{data.investigation_findings.map((finding, index) => <div className="panel" key={index}><StatusPill value={textValue(finding, "status")} /><strong>{textValue(finding, "finding")}</strong><p>{textValue(finding, "detail")}</p></div>)}</div>
    <div className="op-two-column op-compliance-columns"><div className="op-stack">
      <section className="panel"><div className="op-section-title"><div><span>ADVERSE ACTION</span><h3>Specific reasons delivered to the applicant</h3></div><StatusPill value={textValue(notice, "notice_status")} /></div><div className="op-notice">{Array.isArray(notice?.principal_reasons) ? (notice.principal_reasons as JsonRecord[]).map((reason, index) => <div key={index}><span>{index + 1}</span><div><strong>{textValue(reason, "customer_text")}</strong><small>{textValue(reason, "reason_code")} · source {textValue(reason, "source_factor")}</small></div></div>) : <p>No adverse-action notice exists for this file.</p>}<footer><span>Generated {shortDate(notice?.generated_at)}</span><span>Delivered {shortDate(notice?.delivered_at)}</span><code>{textValue(notice, "delivery_receipt_ref")}</code></footer></div></section>
      <section className="panel"><div className="op-section-title"><div><span>MATCHED-FILE ANALYSIS</span><h3>Similarly situated approved applications</h3></div><b>{data.comparators.length} comparators</b></div><div className="op-comparator-table"><div className="op-comparator-row op-head"><span>Matched file</span><span>Credit</span><span>DTI / LTV</span><span>Rate</span><span>Match</span><span>Outcome explanation</span></div>{data.comparators.map((item) => <button className="op-comparator-row" key={textValue(item,"comparator_id")} onClick={() => { onSelectApplication(textValue(item,"application_id")); onToast(`Selected comparator ${textValue(item,"loan_number")} for review`); }}><span><strong>{textValue(item,"borrower_name")}</strong><small>{textValue(item,"loan_number")}</small></span><span>{textValue(item,"representative_score")}</span><span>{pct(numberValue(item,"dti_bps"))} / {pct(numberValue(item,"ltv_bps"))}</span><span>{pct(numberValue(item,"note_rate_bps"))}</span><span>{pct(numberValue(item,"match_score_bps"))}</span><span><strong>{String(item.outcome_difference_explained)}</strong><small>{textValue(item,"comparison_summary")}</small></span></button>)}</div></section>
      <PolicyPanel policies={caseData.policy_retrievals} />
    </div><aside className="op-stack">
      <section className="panel op-firewall"><div className="op-section-title"><div><span>PROTECTED ATTRIBUTE FIREWALL</span><h3>HMDA monitoring isolation</h3></div><StatusPill value={textValue(data.protected_attribute_control, "decision_payload_scan")} /></div><div className="op-firewall-diagram"><div><strong>Compliance monitoring</strong><span>{Array.isArray(data.protected_attribute_control.monitoring_attributes) ? data.protected_attribute_control.monitoring_attributes.join(" · ") : "restricted attributes"}</span></div><b>DENY TO DECISION PATH →</b><div><strong>Underwriting & pricing agents</strong><span>No monitoring access</span></div></div><p>{textValue(data.protected_attribute_control, "control_explanation")}</p></section>
      <section className="panel"><div className="op-section-title"><div><span>SOURCE DOCUMENT REVIEW</span><h3>Inspect the complete file</h3></div></div><div className="op-doc-list">{caseData.documents.map((doc) => <button key={doc.document_id} onClick={() => setDocument(doc)}><span>PDF</span><div><strong>{doc.file_name}</strong><small>{doc.document_type.replaceAll("_", " ")} · sha256 {doc.sha256.slice(0,12)}…</small></div><StatusPill value={doc.status} /></button>)}</div></section>
      <section className="panel op-log-custody"><span>CONVENTIONAL LOG CUSTODY</span><h3>{textValue(caseData.evidence_custody, "record_count")} records</h3><p>{textValue(caseData.evidence_custody, "warning")}</p><dl><div><dt>First commitment</dt><dd>{textValue(caseData.evidence_custody,"first_record_commitment")}</dd></div><div><dt>Last commitment</dt><dd>{textValue(caseData.evidence_custody,"last_record_commitment")}</dd></div></dl></section>
    </aside></div>
    {document && <DocumentModal document={document} close={() => setDocument(null)} />}
  </div>;
}

type EvidenceChallengeResult = {
  committed: string;
  modified: string;
};

async function sha256Hex(value: string) {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(value));
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function OperationalAuditWorkspace({ applicationId, apiStatus, deploymentMode, onToast }: {
  applicationId: string;
  apiStatus: ApiStatus;
  deploymentMode: DeploymentMode;
  onToast: (message: string) => void;
}) {
  const [data, setData] = useState<ComplianceReview | null>(null);
  const [ledger, setLedger] = useState<AgentCommunicationProofSummary | null>(null);
  const [challenge, setChallenge] = useState<EvidenceChallengeResult | null>(null);
  const [loading, setLoading] = useState(true);
  const [challenging, setChallenging] = useState(false);
  const [error, setError] = useState("");
  const handleLedgerState = useCallback((summary: AgentCommunicationProofSummary) => setLedger(summary), []);

  const load = useCallback(async () => {
    setLoading(true);
    setError("");
    try {
      setData(await requestJson<ComplianceReview>(`/api/operations/applications/${applicationId}/compliance`, "ada_brooks"));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : "Unable to load challenged decision evidence");
    } finally {
      setLoading(false);
    }
  }, [applicationId]);

  useEffect(() => { void load(); }, [load]);

  const runChallenge = async () => {
    if (!ledger?.challengePayload || !ledger.committedPayloadSha256 || challenging) return;
    setChallenging(true);
    const modifiedCopy = { ...ledger.challengePayload, audit_copy_change: "qualifying_income_changed_after_decision" };
    const modified = await sha256Hex(JSON.stringify(modifiedCopy));
    setChallenge({ committed: ledger.committedPayloadSha256, modified });
    onToast(deploymentMode === "weilliptic"
      ? "Receipt mismatch detected · original Weilliptic evidence remains unchanged"
      : "Copied record changed · no independent receipt exists to adjudicate the versions");
    setChallenging(false);
  };

  if (loading) return <LoadingState label="Loading challenged decision evidence" />;
  if (error || !data) return <ErrorState error={error || "Investigation not found"} retry={() => void load()} />;

  const caseData = data.case;
  const complaint = data.complaint;
  const decision = caseData.decision;
  const loanNumber = textValue(caseData.application, "loan_number");
  const borrower = textValue(caseData.borrower, "display_name");
  const reason = Array.isArray(data.adverse_action_notice?.principal_reasons)
    ? data.adverse_action_notice.principal_reasons[0] as JsonRecord | undefined
    : undefined;
  const receiptReady = deploymentMode === "baseline" || Boolean(ledger?.proofPersisted);

  return <div className="op-stack op-dispute-audit">
    <div className="panel op-command-bar"><div><span>CHALLENGED LENDING DECISION</span><h2>{borrower} · {loanNumber}</h2><p>Reconstruct the decision, identify the evidence that existed at decision time, and test whether a modified record can be detected independently.</p></div><StatusPill value={textValue(complaint, "investigation_status", "open investigation")} /></div>

    <div className="op-audit-brief">
      <section className="panel"><span>CONSUMER ALLEGATION</span><strong>{textValue(complaint, "complaint_type", "unfair decline").replaceAll("_", " ")}</strong><p>{textValue(complaint, "allegation_summary")}</p></section>
      <section className="panel"><span>DECISION BEING DEFENDED</span><strong>{textValue(decision, "disposition", "decline").replaceAll("_", " ")}</strong><p>{textValue(reason, "customer_text", "Specific adverse-action reason retained with the decision.")}</p></section>
      <section className={`panel ${deploymentMode === "weilliptic" ? "op-proof-plane" : ""}`}><span>EVIDENCE AUTHORITY</span><strong>{deploymentMode === "weilliptic" ? "Independent Weilliptic proof plane" : "Institution-administered logs"}</strong><p>{deploymentMode === "weilliptic" ? "Receipt IDs and Auditor storage references are returned by the external platform." : "Application records, hashes, and access controls remain within the bank's administrative trust boundary."}</p></section>
    </div>

    <AgentCommunicationLedgerView applicationId={applicationId} loanNumber={loanNumber} apiStatus={apiStatus} deploymentMode={deploymentMode} onLedgerState={handleLedgerState} />

    <section className={`panel op-evidence-challenge ${deploymentMode === "weilliptic" ? "op-evidence-challenge-weilliptic" : "op-evidence-challenge-conventional"}`}>
      <div className="op-section-title"><div><span>CONTROLLED EVIDENCE CHALLENGE</span><h3>Modify a copied material field after the lending decision</h3></div><StatusPill value={challenge ? deploymentMode === "weilliptic" ? "tamper detected" : "custody conflict" : "ready"} /></div>
      <div className="op-challenge-grid">
        <div><small>Challenge action</small><strong>Change the copied qualifying-income payload</strong><p>The source workflow remains intact. A new SHA-256 commitment is computed for the altered copy and compared with the commitment retained at decision time.</p><button className="op-primary" disabled={!ledger || !receiptReady || challenging} onClick={() => void runChallenge()}>{challenging ? "Recomputing commitment…" : challenge ? "Run challenge again" : deploymentMode === "weilliptic" && !receiptReady ? "Issue receipts before challenge" : "Modify copied evidence"}</button></div>
        <div className="op-challenge-authority"><small>{deploymentMode === "weilliptic" ? "INDEPENDENT AUTHORITY" : "EVIDENCE CUSTODY"}</small><strong>{deploymentMode === "weilliptic" ? "Weilliptic Auditor receipt" : "Institution-controlled application log"}</strong><dl><div><dt>Recorded handoffs</dt><dd>{ledger?.communicationCount ?? "—"}</dd></div><div><dt>External receipts</dt><dd>{ledger?.externalReceiptCount ?? 0}</dd></div><div><dt>Receipt ID</dt><dd>{ledger?.externalReceiptId ?? "None"}</dd></div><div><dt>Auditor storage</dt><dd>{ledger?.receiptLocation === null || ledger?.receiptLocation === undefined ? "Not available" : `Location ${ledger.receiptLocation}`}</dd></div></dl></div>
      </div>
      {challenge && <div className={deploymentMode === "weilliptic" ? "tamper-detected op-challenge-result" : "tamper-dependent op-challenge-result"}><strong>{deploymentMode === "weilliptic" ? "Receipt verification fails — alteration exposed" : "No independent proof resolves which version existed"}</strong><span>{deploymentMode === "weilliptic" ? "The recomputed commitment no longer matches the receipt-bound commitment. The original Auditor record remains unchanged on the Weilliptic platform." : "The copied payload and its internal log can both be altered by an administrator with sufficient control. Without an external receipt, an independent reviewer must rely on institutional custody and secondary controls."}</span><code>committed {challenge.committed}</code><code>modified&nbsp;&nbsp; {challenge.modified}</code></div>}
    </section>
  </div>;
}

function PolicyPanel({ policies, compact = false }: { policies: PolicyRetrieval[]; compact?: boolean }) {
  return <section className={`panel ${compact ? "op-policy-compact" : ""}`}><div className="op-section-title"><div><span>VERSIONED POLICY RETRIEVALS</span><h3>Rules actually supplied to the agents</h3></div><b>{policies.length} retrievals</b></div><div className="op-policy-list">{policies.map((policy) => <details key={policy.retrieval_id}><summary><span>{policy.section_reference}</span><div><strong>{policy.policy_title}</strong><small>{policy.section_title} · {policy.policy_version} · relevance {pct(policy.relevance_bps)}</small></div><b>+</b></summary><div><p>{policy.retrieved_text}</p><dl><div><dt>Agent query</dt><dd>{policy.query_text}</dd></div><div><dt>Retrieval engine</dt><dd>{policy.retrieval_engine_version}</dd></div><div><dt>Result commitment</dt><dd>{policy.result_commitment}</dd></div></dl></div></details>)}</div></section>;
}

function DocumentModal({ document, close }: { document: DocumentItem; close: () => void }) {
  return <div className="op-modal-backdrop" role="dialog" aria-modal="true" aria-label={`Review ${document.file_name}`} onMouseDown={(event) => { if (event.currentTarget === event.target) close(); }}><div className="op-modal"><header><div><span>CONTROLLED DOCUMENT VIEWER</span><h2>{document.file_name}</h2><p>{document.document_type.replaceAll("_", " ")} · version {document.version} · {document.page_count} pages</p></div><button onClick={close}>×</button></header><div className="op-document-paper"><div><span>SYNTHETIC TRAINING RECORD</span><strong>{document.file_name}</strong><small>Received {shortDate(document.received_at)} · classification {document.classification}</small><p>{document.content_preview}</p><h4>Extracted fields used by bounded agents</h4><pre>{JSON.stringify(document.extracted_fields, null, 2)}</pre></div><aside><span>INTEGRITY</span><dl><div><dt>Document ID</dt><dd>{document.document_id}</dd></div><div><dt>Status</dt><dd>{document.status}</dd></div><div><dt>SHA-256</dt><dd>{document.sha256}</dd></div></dl><p>The displayed content is stored in PostgreSQL and linked to the source document version used by the workflow.</p></aside></div></div></div>;
}
