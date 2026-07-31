export type Tone = "good" | "warn" | "bad" | "info" | "neutral";

export type CaseEvent = {
  time: string;
  actor: string;
  title: string;
  detail: string;
  tone: Tone;
  kind: string;
  receipt: string;
};

export type CaseEvidence = {
  id: string;
  label: string;
  value: string;
  source: string;
  location: string;
  confidence: string;
  tone: Tone;
  used: string[];
  lineage: string[];
};

export type CaseCondition = {
  code: string;
  title: string;
  timing: string;
  status: string;
  owner: string;
  due: string;
  tone: Tone;
  resubmit: boolean;
};

export type CaseDocument = readonly [string, string, string, string, Tone];

export type LoanCase = {
  id: string;
  appId: string;
  name: string;
  amount: string;
  stage: string;
  owner: string;
  team: string;
  risk: string;
  tone: Tone;
  openConditions: number;
  approval: number;
  deadline: string;
  lock: string;
  purpose: string;
  product: string;
  occupancy: string;
  region: string;
  market: {
    label: string;
    median: string;
    perSqFt: string;
    asOf: string;
    source: string;
  };
  borrower: {
    ssn: string;
    fico: string;
    employment: string;
    income: string;
    email: string;
  };
  loan: {
    amount: string;
    purchasePrice: string;
    downPayment: string;
    rate: string;
    apr: string;
    agency: string;
    policy: string;
    lockExpiration: string;
    aus: string;
    ausStatus: string;
    manifest: string;
    decisionVersion: string;
  };
  property: {
    address: string;
    type: string;
    details: string;
    appraisedValue: string;
    valueChanged: boolean;
    flood: string;
    title: string;
    insurance: string;
  };
  metrics: { label: string; value: string; detail: string; tone: Tone }[];
  disposition: string;
  decisionSummary: string;
  reviewReason: string;
  warnings: string[];
  factors: { code: string; title: string; detail: string; refs: string }[];
  conditions: CaseCondition[];
  documents: CaseDocument[];
  evidence: CaseEvidence[];
  events: CaseEvent[];
  deadlines: { label: string; due: string; completed: string; anchor: string; status: string; tone: Tone }[];
};

export const agents = [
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

const standardDeadlines: LoanCase["deadlines"] = [
  { label: "Loan Estimate delivered", due: "Jul 25 · 11:59 PM", completed: "Jul 24 · 9:14 AM", anchor: "TRID / Regulation Z", status: "Satisfied", tone: "good" },
  { label: "Intent to proceed", due: "Open", completed: "Jul 24 · 3:06 PM", anchor: "TRID delivery evidence", status: "Satisfied", tone: "good" },
  { label: "Valuation copy delivery", due: "Aug 7 · 11:59 PM", completed: "—", anchor: "Regulation B §1002.14", status: "Open", tone: "info" },
  { label: "Underwriter decision SLA", due: "Today · 1:00 PM", completed: "—", anchor: "Retail lending service level", status: "Due soon", tone: "warn" },
  { label: "Rate lock expiration", due: "Aug 12 · 5:00 PM", completed: "—", anchor: "Pricing control", status: "14 days", tone: "neutral" },
];

const anchorEvidence: CaseEvidence[] = [
  { id: "EV-101", label: "Monthly base salary", value: "$27,083 / month", source: "Paystub_Jul15_APT10428.pdf", location: "Page 1 · earnings table", confidence: "99.6%", tone: "good", used: ["Qualifying income", "DTI", "DU submission 3"], lineage: ["Document SHA 44f5…8622", "Typed field pay.current.base", "Semi-monthly × 2 calculator", "Income policy INC-101"] },
  { id: "EV-102", label: "RSU income history", value: "$0 eligible", source: "Equity_Vesting_History_APT10428.pdf", location: "Award history · vesting section", confidence: "98.2%", tone: "warn", used: ["Qualifying income", "Condition INC-118"], lineage: ["Equity statement typed extraction", "VOE provider response v2", "17-month history reconciliation", "High-balance overlay INC-118"] },
  { id: "EV-103", label: "Opinion of market value", value: "$1,520,000", source: "Appraisal_APT10428.pdf", location: "Page 2 · final reconciliation", confidence: "99.9%", tone: "warn", used: ["LTV", "Collateral review", "Pricing review"], lineage: ["Appraisal SHA 37ed…0e9c", "UAD field mapping", "Comparable-sale consistency checks", "LTV calculator v1.8.2"] },
  { id: "EV-104", label: "Monthly liabilities", value: "$6,982 / month", source: "Tri-merge credit response", location: "Tradeline liability summary", confidence: "100%", tone: "good", used: ["DTI", "DU submission 3"], lineage: ["Vendor response commitment", "Tradeline deduplication", "URLA liability reconciliation", "DTI calculator v2.2.0"] },
  { id: "EV-105", label: "Eligible liquid assets", value: "$418,740", source: "Brokerage_Jun_APT10428.pdf", location: "Pages 1–9 · balances & vesting", confidence: "99.1%", tone: "good", used: ["Cash to close", "Reserves"], lineage: ["Statement field extraction", "Restricted-stock exclusion", "Cash-to-close subtraction", "Reserve calculator v1.3.4"] },
];

const anchorConditions: CaseCondition[] = [
  { code: "INC-118", title: "Restricted-stock income history", timing: "Prior to approval", status: "In review", owner: "Income desk", due: "Today · 12:30 PM", tone: "warn", resubmit: true },
  { code: "COL-224", title: "Appraisal variance review", timing: "Prior to documents", status: "Requested", owner: "Collateral desk", due: "Aug 1 · 5:00 PM", tone: "info", resubmit: true },
  { code: "CLS-308", title: "Hazard insurance binder", timing: "Prior to funding", status: "Requested", owner: "Closing desk", due: "Aug 8 · 3:00 PM", tone: "neutral", resubmit: false },
  { code: "AST-202", title: "Large deposit source", timing: "Prior to approval", status: "Cleared", owner: "Processor", due: "Jul 28 · 5:00 PM", tone: "good", resubmit: false },
];

const anchorDocuments: CaseDocument[] = [
  ["URLA / Form 1003", "URLA_APT10428_v3.pdf", "12 pages", "Reconciled", "good"],
  ["Loan Estimate", "LE_APT10428_v2.pdf", "3 pages", "Delivered", "good"],
  ["Pay stub", "Paystub_Jul15_APT10428.pdf", "2 pages", "Verified", "good"],
  ["Equity compensation", "Equity_Vesting_History_APT10428.pdf", "11 pages", "Review", "warn"],
  ["Asset statement", "Brokerage_Jun_APT10428.pdf", "9 pages", "Verified", "good"],
  ["Tri-merge credit", "Credit_APT10428_20260725.json", "8 sections", "Current", "good"],
  ["Uniform appraisal", "Appraisal_APT10428.pdf", "41 pages", "Material change", "warn"],
  ["Preliminary title", "Title_APT10428.pdf", "22 pages", "Running", "info"],
];

const anchorEvents: CaseEvent[] = [
  { time: "10:42:18", actor: "Approval service", title: "Human underwriting review required", detail: "Decision package v19 queued with separation-of-duties enforcement.", tone: "warn", kind: "approval.gate", receipt: "rcpt-006c…7e" },
  { time: "10:39:50", actor: "Orchestrator", title: "Dependent findings marked stale", detail: "DU submission 2 and decision candidate v18 invalidated after qualifying income changed.", tone: "bad", kind: "state.invalidate", receipt: "rcpt-006b…7e" },
  { time: "10:39:49", actor: "Income calculator", title: "RSU income removed", detail: "Qualifying income changed to $27,083; total DTI recalculated to 40.8%.", tone: "good", kind: "calculation.effect", receipt: "rcpt-006a…7e" },
  { time: "10:39:48", actor: "Income agent", title: "Equity-income history conflict", detail: "Seventeen months of vesting history does not satisfy policy INC-118.", tone: "warn", kind: "evidence.conflict", receipt: "rcpt-0069…7e" },
  { time: "10:36:11", actor: "AUS integration", title: "DU submission 2 received", detail: "Approve/Eligible returned and pinned to loan-data-v18.", tone: "good", kind: "external.aus", receipt: "rcpt-0068…7e" },
  { time: "10:35:04", actor: "Policy engine", title: "Condition COL-224 created", detail: "Collateral review required after appraisal variance exceeded threshold.", tone: "info", kind: "condition.create", receipt: "rcpt-0067…7e" },
  { time: "10:35:03", actor: "LTV calculator", title: "LTV recalculated", detail: "LTV changed from 72.5% to 75.3% using the lower appraised value.", tone: "good", kind: "calculation.effect", receipt: "rcpt-0066…7e" },
  { time: "10:35:02", actor: "Collateral agent", title: "Appraisal changed collateral value", detail: "$1,520,000 value replaced expected $1,580,000; dependencies marked stale.", tone: "warn", kind: "material.change", receipt: "rcpt-0065…7e" },
];

function marketEvidence(prefix: string, appraisal: string, income: string, debt: string, asset: string, special: { label: string; value: string; source: string; tone: Tone }): CaseEvidence[] {
  return [
    { id: `${prefix}-101`, label: "Verified qualifying income", value: income, source: `Income_Package_${prefix}.pdf`, location: "Verified income worksheet", confidence: "99.4%", tone: "good", used: ["Qualifying income", "DTI", "AUS"], lineage: ["Source document commitment", "Typed extraction", "Income calculator", "Versioned product policy"] },
    { id: `${prefix}-102`, label: special.label, value: special.value, source: special.source, location: "Specialized review section", confidence: "98.7%", tone: special.tone, used: ["Condition engine", "Human review"], lineage: ["Source commitment", "Specialist normalization", "Deterministic rule evaluation", "Condition linkage"] },
    { id: `${prefix}-103`, label: "Opinion of market value", value: appraisal, source: `Appraisal_${prefix}.pdf`, location: "Final value reconciliation", confidence: "99.9%", tone: "good", used: ["LTV", "Product eligibility", "Pricing"], lineage: ["Appraisal commitment", "UAD mapping", "Collateral checks", "LTV calculator"] },
    { id: `${prefix}-104`, label: "Monthly liabilities", value: debt, source: "Tri-merge credit response", location: "Tradeline summary", confidence: "100%", tone: "good", used: ["DTI", "AUS"], lineage: ["Vendor response commitment", "Tradeline deduplication", "URLA reconciliation"] },
    { id: `${prefix}-105`, label: "Eligible verified assets", value: asset, source: `Asset_Statements_${prefix}.pdf`, location: "Funds-to-close worksheet", confidence: "99.2%", tone: "good", used: ["Cash to close", "Reserves"], lineage: ["Statement commitment", "Deposit review", "Cash-to-close calculator"] },
  ];
}

function marketEvents(prefix: string, specialTitle: string, specialDetail: string, tone: Tone = "warn"): CaseEvent[] {
  return [
    { time: "11:18:42", actor: "Orchestration service", title: "Current case snapshot assembled", detail: "Evidence, calculations, conditions, policy, and AUS response pinned to one decision version.", tone: "good", kind: "snapshot.pin", receipt: `${prefix.toLowerCase()}-rcpt-91…5b` },
    { time: "11:17:28", actor: "Specialist control", title: specialTitle, detail: specialDetail, tone, kind: "specialist.finding", receipt: `${prefix.toLowerCase()}-rcpt-90…a2` },
    { time: "11:16:04", actor: "AUS integration", title: "AUS feedback received", detail: "Feedback certificate normalized and linked to the submitted loan-data snapshot.", tone: "good", kind: "external.aus", receipt: `${prefix.toLowerCase()}-rcpt-8f…33` },
    { time: "11:14:31", actor: "Compliance controls", title: "Mandatory clocks evaluated", detail: "Disclosure, valuation-delivery, and decision-service clocks evaluated with no blocking breach.", tone: "good", kind: "control.evaluate", receipt: `${prefix.toLowerCase()}-rcpt-8e…11` },
  ];
}

export const loanCases: LoanCase[] = [
  {
    id: "APT-10428", appId: "app_demo_001", name: "Meera Shah", amount: "$1,145,000", stage: "Decision review", owner: "Robert Ellis", team: "West Retail · Pod 4", risk: "Elevated", tone: "warn", openConditions: 3, approval: 1, deadline: "Underwriter · 2h 18m", lock: "14d", purpose: "Purchase", product: "High-balance conventional · 30-year fixed", occupancy: "Primary residence", region: "San Francisco, CA",
    market: { label: "San Francisco city", median: "$1,698,983 median sale", perSqFt: "$1,140 / sq ft", asOf: "May 2026", source: "Redfin Data Center / MLS and public records" },
    borrower: { ssn: "•••-••-4821", fico: "781", employment: "Salaried + RSU · 6y 2m", income: "$27,083 / month", email: "m••••@example.test" },
    loan: { amount: "$1,145,000", purchasePrice: "$1,580,000", downPayment: "$435,000 · 27.5%", rate: "6.250%", apr: "6.391%", agency: "Fannie Mae · Desktop Underwriter", policy: "retail-high-balance-ca@2026.07.15", lockExpiration: "Aug 12 · 5:00 PM PT", aus: "DU Approve/Eligible", ausStatus: "Submission 2 stale", manifest: "a91d5b77…c048", decisionVersion: "v19" },
    property: { address: "24•• Twin Peaks Blvd · San Francisco, CA 941••", type: "1-unit single-family", details: "3 bd · 2.5 ba · 1,486 sq ft · built 1941", appraisedValue: "$1,520,000", valueChanged: true, flood: "Zone X · not required", title: "Preliminary report · exceptions under review", insurance: "Binder requested · replacement cost pending" },
    metrics: [
      { label: "Qualifying income", value: "$27,083", detail: "Was $31,250 · RSU excluded", tone: "warn" },
      { label: "Total DTI", value: "40.8%", detail: "Was 35.4% · recalculated", tone: "warn" },
      { label: "LTV", value: "75.3%", detail: "Was 72.5% · lower value", tone: "warn" },
      { label: "Verified reserves", value: "11.2 mo", detail: "$418,740 eligible assets", tone: "good" },
    ],
    disposition: "Approve with conditions", decisionSummary: "High-balance purchase remains eligible subject to refreshed DU findings, collateral variance review, and documented base-only qualification.", reviewReason: "Restricted-stock income was removed and the appraisal came in below the purchase contract. Review recalculated DTI/LTV and refreshed AUS findings.", warnings: ["DU submission 2 is stale; submit loan-data-v19 before approval.", "Appraisal variance review COL-224 remains outstanding."], factors: [
      { code: "INC-RSU", title: "Restricted-stock history", detail: "RSU income excluded because the documented vesting history does not satisfy approved policy INC-118.", refs: "3 evidence references · materially changed DTI" },
      { code: "COL-VAR", title: "Collateral value variance", detail: "Appraised value is 3.8% below contract and increased LTV to 75.3%.", refs: "1 evidence reference · condition COL-224" },
    ], conditions: anchorConditions, documents: anchorDocuments, evidence: anchorEvidence, events: anchorEvents, deadlines: standardDeadlines,
  },
  {
    id: "APT-10431", appId: "app_demo_002", name: "Daniel Kim", amount: "$515,000", stage: "Clear to close", owner: "Nina Patel", team: "Central Retail · Pod 2", risk: "Low", tone: "good", openConditions: 0, approval: 0, deadline: "Closing · Jul 31", lock: "9d", purpose: "Purchase", product: "Conventional conforming · 30-year fixed", occupancy: "Primary residence", region: "Dallas, TX",
    market: { label: "Dallas city", median: "$498,702 median sale", perSqFt: "$245 / sq ft", asOf: "May 2026", source: "Redfin Data Center / MLS and public records" },
    borrower: { ssn: "•••-••-1037", fico: "764", employment: "Salaried · 4y 8m", income: "$13,920 / month", email: "d••••@example.test" },
    loan: { amount: "$515,000", purchasePrice: "$655,000", downPayment: "$140,000 · 21.4%", rate: "6.375%", apr: "6.491%", agency: "Freddie Mac · Loan Product Advisor", policy: "retail-conforming-tx@2026.07.15", lockExpiration: "Aug 7 · 5:00 PM CT", aus: "LPA Accept", ausStatus: "Current · feedback v4", manifest: "1b8aa632…0d21", decisionVersion: "v23" },
    property: { address: "61•• Palo Verde Dr · Dallas, TX 752••", type: "1-unit single-family", details: "4 bd · 3 ba · 2,642 sq ft · built 2017", appraisedValue: "$662,000", valueChanged: false, flood: "Zone X · not required", title: "Clear · tax certificate received", insurance: "Binder accepted · escrow established" },
    metrics: [{ label: "Qualifying income", value: "$13,920", detail: "W-2 + direct VOE verified", tone: "good" }, { label: "Total DTI", value: "34.6%", detail: "Within product tolerance", tone: "good" }, { label: "LTV", value: "78.6%", detail: "MI not required", tone: "good" }, { label: "Verified reserves", value: "7.1 mo", detail: "$96,410 after close", tone: "good" }],
    disposition: "Clear to close", decisionSummary: "All approval conditions cleared; final closing package and funding authorization are ready for dual control.", reviewReason: "Final title, insurance, property-tax escrow, and closing figures were reconciled without material variance.", warnings: [], factors: [{ code: "CLS-READY", title: "Closing package reconciled", detail: "Final terms match the approved credit and most recent Loan Estimate within tolerance.", refs: "12 document references · 4 control checks" }],
    conditions: [{ code: "CLS-401", title: "Final title policy", timing: "Prior to funding", status: "Cleared", owner: "Closing desk", due: "Jul 30 · 12:00 PM", tone: "good", resubmit: false }],
    documents: [["URLA / Form 1003", "URLA_APT10431_v4.pdf", "11 pages", "Reconciled", "good"], ["Closing Disclosure", "CD_APT10431_v1.pdf", "5 pages", "Delivered", "good"], ["Asset statement", "Assets_APT10431.pdf", "7 pages", "Verified", "good"], ["Tri-merge credit", "Credit_APT10431.json", "8 sections", "Current", "good"], ["Uniform appraisal", "Appraisal_APT10431.pdf", "37 pages", "Accepted", "good"], ["Final title", "Title_APT10431.pdf", "24 pages", "Clear", "good"]],
    evidence: marketEvidence("DAL", "$662,000", "$13,920 / month", "$4,816 / month", "$96,410", { label: "Annual property-tax escrow", value: "$11,728 / year", source: "Dallas_County_Tax_Certificate.pdf", tone: "good" }),
    events: marketEvents("DAL", "Closing figures reconciled", "Final CD, title charges, prepaid items, and escrow setup are within approved tolerances.", "good"), deadlines: standardDeadlines,
  },
  {
    id: "APT-10419", appId: "app_demo_003", name: "Avery Morgan", amount: "$604,000", stage: "Processing", owner: "Luis Romero", team: "Southeast Retail · Pod 7", risk: "Moderate", tone: "info", openConditions: 3, approval: 0, deadline: "Condo review · 4h 06m", lock: "21d", purpose: "Purchase", product: "Conventional condo · 30-year fixed", occupancy: "Primary residence", region: "Miami, FL",
    market: { label: "Miami city", median: "$652,110 median sale", perSqFt: "$522 / sq ft", asOf: "May 2026", source: "Redfin Data Center / MLS and public records" },
    borrower: { ssn: "•••-••-7744", fico: "738", employment: "Self-employed · 5y 9m", income: "$18,460 / month", email: "a••••@example.test" },
    loan: { amount: "$604,000", purchasePrice: "$755,000", downPayment: "$151,000 · 20.0%", rate: "6.500%", apr: "6.662%", agency: "Fannie Mae · Desktop Underwriter", policy: "retail-condo-fl@2026.07.15", lockExpiration: "Aug 19 · 5:00 PM ET", aus: "DU Approve/Eligible", ausStatus: "Current · subject to project review", manifest: "76fc9401…ad88", decisionVersion: "v14" },
    property: { address: "29•• Biscayne Bay Dr · Miami, FL 331••", type: "High-rise condominium", details: "2 bd · 2 ba · 1,438 sq ft · HOA $1,284/mo", appraisedValue: "$760,000", valueChanged: false, flood: "Zone AE · master + contents coverage review", title: "Search complete · assessment lien cleared", insurance: "Wind + flood master policies in review" },
    metrics: [{ label: "Qualifying income", value: "$18,460", detail: "24-month business cash flow", tone: "good" }, { label: "Total DTI", value: "43.1%", detail: "Includes HOA + flood premium", tone: "warn" }, { label: "LTV", value: "80.0%", detail: "Contract price controls", tone: "good" }, { label: "Verified reserves", value: "9.6 mo", detail: "$188,240 eligible assets", tone: "good" }],
    disposition: "Suspend for information", decisionSummary: "Borrower credit is supportable; the case remains in processing pending condo project, structural reserve, and insurance review.", reviewReason: "Florida condominium eligibility cannot be completed until master insurance, structural inspection, and reserve-study evidence are reconciled.", warnings: ["Master wind deductible exceeds the initial project-review threshold.", "Structural reserve study is received but not yet indexed to project review."], factors: [{ code: "PRJ-INS", title: "Master insurance review", detail: "Wind, flood, and deductible terms require project-specialist validation.", refs: "4 policy references · 3 insurance documents" }, { code: "PRJ-RSV", title: "Condominium reserve review", detail: "Reserve study and structural inspection must be reconciled before project eligibility.", refs: "2 documents · condition PRJ-412" }],
    conditions: [{ code: "PRJ-412", title: "Condominium project eligibility", timing: "Prior to approval", status: "In review", owner: "Condo desk", due: "Today · 3:30 PM", tone: "warn", resubmit: true }, { code: "INS-330", title: "Master wind and flood coverage", timing: "Prior to approval", status: "Received", owner: "Insurance desk", due: "Today · 5:00 PM", tone: "info", resubmit: false }, { code: "STR-219", title: "Structural reserve study", timing: "Prior to approval", status: "Received", owner: "Condo desk", due: "Aug 1 · 12:00 PM", tone: "info", resubmit: false }],
    documents: [["URLA / Form 1003", "URLA_APT10419_v2.pdf", "12 pages", "Reconciled", "good"], ["Business returns", "Business_Returns_APT10419.pdf", "82 pages", "Verified", "good"], ["Condo questionnaire", "Condo_Questionnaire_APT10419.pdf", "9 pages", "Review", "warn"], ["Reserve study", "Reserve_Study_APT10419.pdf", "68 pages", "Indexed", "info"], ["Master insurance", "Master_Insurance_APT10419.pdf", "43 pages", "Review", "warn"], ["Uniform appraisal", "Appraisal_APT10419.pdf", "39 pages", "Accepted", "good"]],
    evidence: marketEvidence("MIA", "$760,000", "$18,460 / month", "$7,956 / month", "$188,240", { label: "Master wind deductible", value: "5% named-storm deductible", source: "Master_Insurance_APT10419.pdf", tone: "warn" }),
    events: marketEvents("MIA", "Condo insurance exception routed", "Wind deductible, flood zone, and master-policy coverage routed to the project insurance desk."), deadlines: standardDeadlines,
  },
  {
    id: "APT-10436", appId: "app_demo_004", name: "Priya Nair", amount: "$975,000", stage: "Disclosures", owner: "Maya Chen", team: "Northeast Retail · Pod 3", risk: "Elevated", tone: "bad", openConditions: 1, approval: 0, deadline: "Loan Estimate · 6h", lock: "Open", purpose: "Purchase", product: "High-balance condo · 30-year fixed", occupancy: "Primary residence", region: "Brooklyn, NY",
    market: { label: "Brooklyn borough", median: "$1.1M median sale", perSqFt: "$813 / sq ft", asOf: "May 2026", source: "Redfin Data Center / MLS and public records" },
    borrower: { ssn: "•••-••-9158", fico: "752", employment: "Salaried · 3y 7m", income: "$24,750 / month", email: "p••••@example.test" },
    loan: { amount: "$975,000", purchasePrice: "$1,300,000", downPayment: "$325,000 · 25.0%", rate: "Float", apr: "Pending selection", agency: "Fannie Mae · Desktop Underwriter", policy: "retail-high-balance-ny@2026.07.15", lockExpiration: "Not locked", aus: "Not submitted", ausStatus: "Awaiting intent to proceed", manifest: "40be213c…72f0", decisionVersion: "v6" },
    property: { address: "38•• Bergen Street · Brooklyn, NY 112••", type: "Mid-rise condominium", details: "2 bd · 2 ba · 1,192 sq ft · HOA $1,036/mo", appraisedValue: "$1,300,000 expected", valueChanged: false, flood: "Zone X · map determination ordered", title: "Order accepted · municipal search pending", insurance: "Project policy not yet requested" },
    metrics: [{ label: "Application trigger", value: "6 of 6", detail: "TRID application complete", tone: "warn" }, { label: "LE clock", value: "6h 12m", detail: "Business-day deadline", tone: "bad" }, { label: "Proposed LTV", value: "75.0%", detail: "High-balance eligible", tone: "good" }, { label: "Verified assets", value: "$512,880", detail: "Initial aggregation", tone: "info" }],
    disposition: "Disclosure review", decisionSummary: "Credit decisioning is not active; the application-completeness trigger started the Loan Estimate delivery clock.", reviewReason: "Validate fees, transfer taxes, lender credits, and high-balance product selection before releasing the initial Loan Estimate.", warnings: ["Loan Estimate must be delivered or placed in the mail by the current TRID deadline."], factors: [{ code: "TRID-LE", title: "Six-piece application complete", detail: "Name, income, SSN for credit, property address, estimated value, and loan amount are present.", refs: "6 required elements · timestamped intake event" }],
    conditions: [{ code: "DISC-101", title: "Initial Loan Estimate", timing: "Disclosure gate", status: "In review", owner: "Disclosure desk", due: "Today · 5:00 PM ET", tone: "bad", resubmit: false }],
    documents: [["Application intake", "URLA_APT10436_draft.pdf", "10 pages", "Complete", "good"], ["Purchase contract", "Contract_APT10436.pdf", "31 pages", "Indexed", "good"], ["Fee worksheet", "Fees_APT10436_v2.json", "64 fields", "Review", "warn"], ["Loan Estimate", "LE_APT10436_draft.pdf", "3 pages", "Pending release", "bad"]],
    evidence: marketEvidence("BKN", "$1,300,000 expected", "$24,750 / month", "$7,840 / month", "$512,880", { label: "TRID application timestamp", value: "Jul 28 · 10:48 AM ET", source: "Application intake event", tone: "warn" }),
    events: marketEvents("BKN", "Loan Estimate clock started", "All six application elements were submitted; disclosure deadline is now code-enforced.", "bad"), deadlines: standardDeadlines,
  },
  {
    id: "APT-10407", appId: "app_demo_005", name: "Jordan Lee", amount: "$584,000", stage: "Post-close QC", owner: "QC Southeast", team: "Southeast QC · Team 1", risk: "Moderate", tone: "warn", openConditions: 1, approval: 1, deadline: "UCD correction · 1d", lock: "Funded", purpose: "Purchase", product: "Conventional conforming · 30-year fixed", occupancy: "Primary residence", region: "Tampa, FL",
    market: { label: "Tampa city", median: "$442,585 median sale", perSqFt: "$272 modeled / sq ft", asOf: "May 2026", source: "Redfin Data Center / MLS and public records" },
    borrower: { ssn: "•••-••-6612", fico: "726", employment: "Salaried · 7y 1m", income: "$15,680 / month", email: "j••••@example.test" },
    loan: { amount: "$584,000", purchasePrice: "$730,000", downPayment: "$146,000 · 20.0%", rate: "6.625%", apr: "6.779%", agency: "Freddie Mac · Loan Product Advisor", policy: "retail-conforming-fl@2026.07.15", lockExpiration: "Funded Jul 25", aus: "LPA Accept", ausStatus: "Final feedback archived", manifest: "551a8db9…fe73", decisionVersion: "v31" },
    property: { address: "14•• Bayshore Vista · Tampa, FL 336••", type: "1-unit single-family", details: "4 bd · 3 ba · 2,718 sq ft · built 2008", appraisedValue: "$738,000", valueChanged: false, flood: "Zone AE · flood policy active", title: "Final policy pending", insurance: "Homeowners + flood coverage active" },
    metrics: [{ label: "Funding", value: "$584,000", detail: "Disbursed Jul 25", tone: "good" }, { label: "UCD validation", value: "1 error", detail: "Fee-type mapping mismatch", tone: "warn" }, { label: "Final LTV", value: "80.0%", detail: "Purchase price controls", tone: "good" }, { label: "QC sample", value: "Targeted", detail: "Coastal insurance stratum", tone: "info" }],
    disposition: "Post-close remediation", decisionSummary: "Credit remains approved and funded; delivery is blocked by a UCD fee mapping error and final title-policy receipt.", reviewReason: "Correct the UCD fee-type mapping, obtain the final title policy, and re-run delivery edit checks.", warnings: ["UCD fee type does not match the signed Closing Disclosure.", "Final title policy is outstanding after funding."], factors: [{ code: "UCD-VAL", title: "UCD delivery edit", detail: "Document-preparation fee is mapped to an invalid MISMO fee type.", refs: "Signed CD page 2 · UCD message 641" }],
    conditions: [{ code: "QC-641", title: "Correct UCD fee mapping", timing: "Post close", status: "In review", owner: "Delivery desk", due: "Tomorrow · 12:00 PM", tone: "warn", resubmit: false }, { code: "TTL-902", title: "Final title policy", timing: "Post close", status: "Requested", owner: "Post-close desk", due: "Aug 8 · 5:00 PM", tone: "info", resubmit: false }],
    documents: [["Signed Closing Disclosure", "CD_Signed_APT10407.pdf", "5 pages", "Verified", "good"], ["Closing package", "Closing_APT10407.pdf", "126 pages", "Indexed", "good"], ["UCD export", "UCD_APT10407_v2.xml", "1 payload", "Failed edit", "warn"], ["Flood policy", "Flood_APT10407.pdf", "18 pages", "Active", "good"], ["Final title", "Title_APT10407_pending.pdf", "1 page", "Outstanding", "info"]],
    evidence: marketEvidence("TPA", "$738,000", "$15,680 / month", "$5,932 / month", "$124,220", { label: "UCD edit message", value: "Error 641 · fee type", source: "UCD_APT10407_v2.xml", tone: "warn" }),
    events: marketEvents("TPA", "Post-close delivery defect opened", "UCD schema validation failed on a fee-type mapping; investor delivery remains blocked."), deadlines: standardDeadlines,
  },
  {
    id: "APT-10439", appId: "app_demo_006", name: "Elena Garcia", amount: "$995,000", stage: "Underwriting", owner: "Robert Ellis", team: "West Retail · Pod 4", risk: "Low", tone: "good", openConditions: 2, approval: 0, deadline: "Underwriter · 1d 4h", lock: "17d", purpose: "Purchase", product: "High-balance conventional · 30-year fixed", occupancy: "Primary residence", region: "San Jose, CA",
    market: { label: "San Jose / Bay Area", median: "$1.4M modeled market anchor", perSqFt: "$860 modeled / sq ft", asOf: "May 2026", source: "Synthetic calibration from Redfin Bay Area market series" },
    borrower: { ssn: "•••-••-3049", fico: "792", employment: "Salaried · 8y 3m", income: "$25,420 / month", email: "e••••@example.test" },
    loan: { amount: "$995,000", purchasePrice: "$1,340,000", downPayment: "$345,000 · 25.7%", rate: "6.250%", apr: "6.374%", agency: "Fannie Mae · Desktop Underwriter", policy: "retail-high-balance-ca@2026.07.15", lockExpiration: "Aug 15 · 5:00 PM PT", aus: "DU Approve/Eligible", ausStatus: "Current · submission 3", manifest: "d3a8120f…5ec9", decisionVersion: "v16" },
    property: { address: "8•• Orchard Crest Ave · San Jose, CA 951••", type: "1-unit townhome · PUD", details: "3 bd · 2.5 ba · 1,612 sq ft · HOA $428/mo", appraisedValue: "$1,360,000", valueChanged: false, flood: "Zone X · not required", title: "PUD covenants accepted", insurance: "HO-6 + master policy verified" },
    metrics: [{ label: "Qualifying income", value: "$25,420", detail: "Base + eligible bonus", tone: "good" }, { label: "Total DTI", value: "36.9%", detail: "Includes HOA assessment", tone: "good" }, { label: "LTV", value: "74.3%", detail: "Contract price controls", tone: "good" }, { label: "Verified reserves", value: "14.8 mo", detail: "$382,600 eligible assets", tone: "good" }],
    disposition: "Approve with conditions", decisionSummary: "High-balance loan is AUS eligible with strong credit, verified income, and sufficient reserves; two standard prior-to-funding conditions remain.", reviewReason: "Review the current DU feedback and confirm PUD master policy and final source of funds before conditional approval.", warnings: [], factors: [{ code: "PRD-HB", title: "High-balance eligibility", detail: "Loan amount is within the 2026 county high-cost limit and satisfies the selected product matrix.", refs: "FHFA limit table · product rule PRD-204" }, { code: "AST-FTC", title: "Funds to close", detail: "Verified liquid assets cover cash to close and required reserves after exclusions.", refs: "4 account statements · reserve worksheet" }],
    conditions: [{ code: "INS-311", title: "Final PUD master policy", timing: "Prior to funding", status: "Received", owner: "Insurance desk", due: "Aug 5 · 5:00 PM", tone: "info", resubmit: false }, { code: "AST-205", title: "Final funds-to-close verification", timing: "Prior to funding", status: "Requested", owner: "Processor", due: "Aug 8 · 12:00 PM", tone: "info", resubmit: false }],
    documents: [["URLA / Form 1003", "URLA_APT10439_v3.pdf", "12 pages", "Reconciled", "good"], ["Loan Estimate", "LE_APT10439_v2.pdf", "3 pages", "Delivered", "good"], ["Income package", "Income_APT10439.pdf", "28 pages", "Verified", "good"], ["Asset statements", "Assets_APT10439.pdf", "34 pages", "Verified", "good"], ["Uniform appraisal", "Appraisal_APT10439.pdf", "42 pages", "Accepted", "good"], ["PUD master policy", "PUD_Insurance_APT10439.pdf", "49 pages", "Review", "info"]],
    evidence: marketEvidence("SJC", "$1,360,000", "$25,420 / month", "$9,380 / month", "$382,600", { label: "2026 high-cost loan limit", value: "$1,249,125 ceiling", source: "FHFA 2026 county limit table", tone: "good" }),
    events: marketEvents("SJC", "High-balance eligibility confirmed", "$995,000 loan amount is within the applicable 2026 high-cost limit and selected product matrix.", "good"), deadlines: standardDeadlines,
  },
];
