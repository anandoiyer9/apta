use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationalQueueKind {
    Unprocessed,
    Processing,
    HumanReview,
    FinalApproved,
    FinalDeclined,
    ComplianceReview,
    All,
}

impl OperationalQueueKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unprocessed => "unprocessed",
            Self::Processing => "processing",
            Self::HumanReview => "human_review",
            Self::FinalApproved => "final_approved",
            Self::FinalDeclined => "final_declined",
            Self::ComplianceReview => "compliance_review",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OperationalActor {
    pub principal_id: String,
    pub display_name: String,
    pub role: String,
    pub team: String,
    pub can_start_workflow: bool,
    pub can_review: bool,
    pub can_determine: bool,
    pub can_review_compliance: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, Default)]
pub struct OperationalQueueCounts {
    pub all: u32,
    pub unprocessed: u32,
    pub processing: u32,
    pub human_review: u32,
    pub final_approved: u32,
    pub final_declined: u32,
    pub compliance_review: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OperationalCaseSummary {
    pub application_id: String,
    pub loan_number: String,
    pub borrower_name: String,
    pub city: String,
    pub state_code: String,
    pub property_address_masked: String,
    pub loan_amount_cents: i64,
    pub representative_score: Option<i32>,
    pub dti_bps: Option<i32>,
    pub ltv_bps: Option<i32>,
    pub note_rate_bps: Option<i32>,
    pub queue_category: String,
    pub workflow_stage: String,
    pub workflow_status: Option<String>,
    pub proposed_disposition: Option<String>,
    pub decision_status: Option<String>,
    pub risk_tier: String,
    pub assigned_owner: String,
    pub open_human_tasks: u32,
    pub open_conditions: u32,
    pub compliance_flags: u32,
    pub stage_age_hours: i64,
    pub due_at: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OperationalQueuePage {
    pub generated_at: String,
    pub synthetic_data: bool,
    pub actor: OperationalActor,
    pub selected_queue: String,
    pub counts: OperationalQueueCounts,
    pub page: u32,
    pub page_size: u32,
    pub total_items: u32,
    pub total_pages: u32,
    pub items: Vec<OperationalCaseSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BureauReviewItem {
    pub bureau: String,
    pub score: i32,
    pub score_model: String,
    pub report_reference: String,
    pub pulled_at: String,
    pub monthly_debt_cents: i64,
    pub utilization_bps: i32,
    pub late_payments_24m: i32,
    pub bankruptcies: i32,
    pub fraud_alert: bool,
    pub source_commitment: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DocumentReviewItem {
    pub document_id: String,
    pub document_type: String,
    pub status: String,
    pub classification: String,
    pub file_name: String,
    pub version: i32,
    pub page_count: i32,
    pub sha256: String,
    pub received_at: Option<String>,
    pub content_preview: String,
    pub extracted_fields: Value,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentStepReviewItem {
    pub sequence: i32,
    pub step_code: String,
    pub agent_code: Option<String>,
    pub agent_name: Option<String>,
    pub implementation_kind: Option<String>,
    pub status: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub duration_ms: Option<i64>,
    pub safe_summary: Option<String>,
    pub policy_snapshot_id: Option<String>,
    pub model_snapshot_id: Option<String>,
    pub prompt_snapshot_id: Option<String>,
    pub input_commitment: Option<String>,
    pub output_commitment: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentHandoffReviewItem {
    pub sequence: i32,
    pub handoff_id: String,
    pub from_agent: String,
    pub from_agent_name: String,
    pub to_agent: String,
    pub to_agent_name: String,
    pub purpose: String,
    pub payload_mode: String,
    pub safe_payload: Value,
    pub contains_restricted_fields: bool,
    pub payload_commitment: String,
    pub sent_at: String,
    pub acknowledged_at: Option<String>,
    pub custody_model: String,
    pub record_id: Option<String>,
    pub previous_record_commitment: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DecisionFactorReviewItem {
    pub sequence: i32,
    pub code: String,
    pub category: String,
    pub description: String,
    pub policy_rule_id: String,
    pub observed_value: Option<String>,
    pub threshold_value: Option<String>,
    pub adverse_action_reason: bool,
    pub evidence_refs: Value,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PolicyRetrievalReviewItem {
    pub retrieval_id: String,
    pub agent_code: String,
    pub query_text: String,
    pub policy_document_id: String,
    pub policy_title: String,
    pub policy_version: String,
    pub section_reference: String,
    pub section_title: String,
    pub retrieved_text: String,
    pub relevance_bps: i32,
    pub retrieval_engine_version: String,
    pub query_commitment: String,
    pub result_commitment: String,
    pub retrieved_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PricingReview {
    pub note_rate_bps: Option<i32>,
    pub apr_bps: Option<i32>,
    pub apor_bps: Option<i32>,
    pub apor_spread_bps: Option<i32>,
    pub hpml_threshold_bps: Option<i32>,
    pub hpml_status: String,
    pub hoepa_status: String,
    pub rate_sheet_id: Option<String>,
    pub pricing_engine_version: Option<String>,
    pub base_price_bps: Option<i32>,
    pub risk_adjustment_bps: Option<i32>,
    pub pricing_adjustments: Value,
    pub comparator_median_rate_bps: Option<i32>,
    pub comparator_delta_bps: Option<i32>,
    pub state_review_status: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ComplianceCheckReviewItem {
    pub check_type: String,
    pub status: String,
    pub regulation_reference: String,
    pub policy_rule_id: String,
    pub summary: String,
    pub blocking: bool,
    pub performed_by: String,
    pub performed_at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OperationalCaseReview {
    pub generated_at: String,
    pub synthetic_data: bool,
    pub actor: OperationalActor,
    pub application: Value,
    pub borrower: Value,
    pub property: Value,
    pub loan: Value,
    pub credit_reports: Vec<BureauReviewItem>,
    pub documents: Vec<DocumentReviewItem>,
    pub agent_steps: Vec<AgentStepReviewItem>,
    pub agent_handoffs: Vec<AgentHandoffReviewItem>,
    pub decision: Option<Value>,
    pub decision_factors: Vec<DecisionFactorReviewItem>,
    pub pricing: PricingReview,
    pub compliance_checks: Vec<ComplianceCheckReviewItem>,
    pub policy_retrievals: Vec<PolicyRetrievalReviewItem>,
    pub human_task: Option<Value>,
    pub evidence_custody: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComplianceCaseReview {
    pub case: OperationalCaseReview,
    pub fair_lending_review: Option<Value>,
    pub complaint: Option<Value>,
    pub adverse_action_notice: Option<Value>,
    pub comparators: Vec<Value>,
    pub protected_attribute_control: Value,
    pub investigation_findings: Vec<Value>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkflowProcessingResult {
    pub application_id: String,
    pub workflow_id: String,
    pub prior_queue: String,
    pub new_queue: String,
    pub completed_agent_steps: u32,
    pub recorded_handoffs: u32,
    pub proposed_disposition: String,
    pub decision_id: String,
    pub human_task_id: String,
    pub evidence_custody: String,
    pub idempotent_replay: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OperationalDeterminationCommand {
    pub outcome: String,
    pub rationale: String,
    #[serde(default)]
    pub adverse_action_reason_codes: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OperationalDeterminationResult {
    pub application_id: String,
    pub decision_id: String,
    pub decision_version: i32,
    pub outcome: String,
    pub application_status: String,
    pub workflow_stage: String,
    pub decided_by: String,
    pub decided_at: String,
    pub adverse_action_notice_id: Option<String>,
    pub decision_commitment: String,
    pub evidence_custody: String,
}
