use serde::{Deserialize, Serialize};
use thiserror::Error;

mod agent_communication;
mod evidence_graph;
mod operations;
mod submission;
mod trust;
mod underwriting;

pub use agent_communication::*;
pub use evidence_graph::*;
pub use operations::*;
pub use submission::*;
pub use trust::*;
pub use underwriting::*;

/// Opaque business identifier. Raw applicant PII must never be embedded in it.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct ApplicationId(pub String);

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStage {
    Prequalification,
    Intake,
    AwaitingConsent,
    CompletenessReview,
    Disclosures,
    ProductAndPricing,
    Verification,
    Underwriting,
    DecisionReview,
    ConditionalApproval,
    ConditionsReview,
    FinalApproval,
    ClosingDisclosure,
    ClearToClose,
    Funded,
    PostCloseQc,
    Delivered,
    AdverseAction,
    Withdrawn,
}

impl WorkflowStage {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Delivered | Self::AdverseAction | Self::Withdrawn
        )
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Prequalification => "Prequalification",
            Self::Intake => "Application intake",
            Self::AwaitingConsent => "Awaiting consent",
            Self::CompletenessReview => "Completeness review",
            Self::Disclosures => "Disclosures",
            Self::ProductAndPricing => "Product & pricing",
            Self::Verification => "Processing",
            Self::Underwriting => "Underwriting",
            Self::DecisionReview => "Decision review",
            Self::ConditionalApproval => "Conditional approval",
            Self::ConditionsReview => "Conditions review",
            Self::FinalApproval => "Final approval",
            Self::ClosingDisclosure => "Closing disclosure",
            Self::ClearToClose => "Clear to close",
            Self::Funded => "Funded",
            Self::PostCloseQc => "Post-close QC",
            Self::Delivered => "Investor delivered",
            Self::AdverseAction => "Adverse action",
            Self::Withdrawn => "Withdrawn",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    Intake,
    IdentityAndFraud,
    DocumentIntelligence,
    IncomeAndEmployment,
    AssetsAndLiabilities,
    Credit,
    ProductEligibility,
    Collateral,
    AusIntegration,
    Compliance,
    DecisionExplanation,
    ConditionsAndClosing,
    QualityControl,
}

impl AgentKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Intake => "Application intake",
            Self::IdentityAndFraud => "Identity & fraud",
            Self::DocumentIntelligence => "Document intelligence",
            Self::IncomeAndEmployment => "Income & employment",
            Self::AssetsAndLiabilities => "Assets & liabilities",
            Self::Credit => "Credit",
            Self::ProductEligibility => "Product eligibility",
            Self::Collateral => "Collateral",
            Self::AusIntegration => "AUS integration",
            Self::Compliance => "Compliance controls",
            Self::DecisionExplanation => "Decision explanation",
            Self::ConditionsAndClosing => "Conditions & closing",
            Self::QualityControl => "Quality control",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Approve,
    ApproveWithConditions,
    Counteroffer,
    SuspendForInformation,
    Decline,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalRequirement {
    None,
    Processor,
    Underwriter,
    SeniorUnderwriter,
    Compliance,
    DualControl,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Moderate,
    Elevated,
    Critical,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkStatus {
    Pending,
    Running,
    Complete,
    NeedsReview,
    Blocked,
    Failed,
    Waived,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionStatus {
    Requested,
    Received,
    InReview,
    Cleared,
    Waived,
    Rejected,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionTiming {
    PriorToApproval,
    PriorToDocuments,
    PriorToFunding,
    PostClose,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadlineStatus {
    Satisfied,
    DueSoon,
    Open,
    Blocked,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Returned,
    Escalated,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalAction {
    Approve,
    Return,
    Escalate,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DecisionFactor {
    pub code: String,
    pub description: String,
    pub policy_rule_id: String,
    pub evidence: Vec<EvidenceRef>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkflowSnapshot {
    pub application_id: ApplicationId,
    pub stage: WorkflowStage,
    pub version: u64,
}

impl WorkflowSnapshot {
    pub fn transition_to(&mut self, next: WorkflowStage) -> Result<(), TransitionError> {
        if self.stage.is_terminal() {
            return Err(TransitionError::Terminal(self.stage.clone()));
        }
        if !allowed_transition(&self.stage, &next) {
            return Err(TransitionError::Invalid {
                from: self.stage.clone(),
                to: next,
            });
        }
        self.stage = next;
        self.version += 1;
        Ok(())
    }
}

fn allowed_transition(from: &WorkflowStage, to: &WorkflowStage) -> bool {
    use WorkflowStage::*;
    matches!(
        (from, to),
        (Prequalification, Intake)
            | (Intake, AwaitingConsent)
            | (AwaitingConsent, CompletenessReview)
            | (CompletenessReview, Disclosures)
            | (CompletenessReview, Withdrawn)
            | (Disclosures, ProductAndPricing)
            | (Disclosures, Verification)
            | (ProductAndPricing, Verification)
            | (Verification, Underwriting)
            | (Verification, Withdrawn)
            | (Underwriting, DecisionReview)
            | (DecisionReview, ConditionalApproval)
            | (DecisionReview, AdverseAction)
            | (DecisionReview, Underwriting)
            | (ConditionalApproval, ConditionsReview)
            | (ConditionsReview, ConditionalApproval)
            | (ConditionsReview, FinalApproval)
            | (FinalApproval, ClosingDisclosure)
            | (ClosingDisclosure, ClearToClose)
            | (ClearToClose, Funded)
            | (Funded, PostCloseQc)
            | (PostCloseQc, Delivered)
    )
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum TransitionError {
    #[error("workflow is terminal at {0:?}")]
    Terminal(WorkflowStage),
    #[error("invalid workflow transition from {from:?} to {to:?}")]
    Invalid {
        from: WorkflowStage,
        to: WorkflowStage,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApplicationSummary {
    pub id: ApplicationId,
    pub loan_number: String,
    pub borrower_display: String,
    pub purpose: String,
    pub product: String,
    pub amount_cents: i64,
    pub stage: WorkflowStage,
    pub stage_label: String,
    pub owner: String,
    pub team: String,
    pub risk: RiskLevel,
    pub open_conditions: u32,
    pub open_approvals: u32,
    pub next_deadline: String,
    pub lock_expires: Option<String>,
    pub last_activity: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct BorrowerProfile {
    pub display_name: String,
    pub applicant_ref: String,
    pub ssn_masked: String,
    pub email_masked: String,
    pub phone_masked: String,
    pub fico: u16,
    pub employment: String,
    pub occupancy: String,
    pub first_time_buyer: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct LoanRequest {
    pub purpose: String,
    pub product: String,
    pub term_months: u16,
    pub lien_position: String,
    pub amount_cents: i64,
    pub purchase_price_cents: i64,
    pub down_payment_cents: i64,
    pub rate_basis_points: u16,
    pub rate_lock_status: String,
    pub rate_lock_expires: String,
    pub channel: String,
    pub agency: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PropertyProfile {
    pub address_masked: String,
    pub market: String,
    pub county: String,
    pub postal_code_masked: String,
    pub property_type: String,
    pub units: u8,
    pub bedrooms: u8,
    pub bathrooms_tenths: u8,
    pub living_area_sq_ft: u32,
    pub year_built: u16,
    pub monthly_hoa_cents: i64,
    pub appraised_value_cents: i64,
    pub original_expected_value_cents: i64,
    pub flood_zone: String,
    pub title_status: String,
    pub insurance_status: String,
    pub market_reference: String,
    pub market_median_sale_price_cents: i64,
    pub market_price_per_sq_ft_cents: i64,
    pub market_reference_as_of: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CalculatedMetric {
    pub id: String,
    pub label: String,
    pub value: String,
    pub previous_value: Option<String>,
    pub status: WorkStatus,
    pub rule: String,
    pub evidence_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PricingSnapshot {
    pub product: String,
    pub interest_rate: String,
    pub apr: String,
    pub points: String,
    pub lock_status: String,
    pub lock_expiration: String,
    pub extension_cost: String,
    pub price_version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AusFinding {
    pub system: String,
    pub casefile_id: String,
    pub recommendation: String,
    pub submission: u16,
    pub submitted_at: String,
    pub data_snapshot: String,
    pub messages: Vec<String>,
    pub stale: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DocumentRecord {
    pub id: String,
    pub kind: String,
    pub filename: String,
    pub version: u16,
    pub pages: u16,
    pub status: WorkStatus,
    pub received_at: String,
    pub as_of: Option<String>,
    pub expires_at: Option<String>,
    pub sha256_short: String,
    pub extraction_summary: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ConditionRecord {
    pub id: String,
    pub code: String,
    pub title: String,
    pub description: String,
    pub timing: ConditionTiming,
    pub status: ConditionStatus,
    pub owner: String,
    pub due_at: String,
    pub source: String,
    pub evidence_ids: Vec<String>,
    pub resubmission_required: bool,
    pub waiver_authority: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DeadlineRecord {
    pub id: String,
    pub label: String,
    pub due_at: String,
    pub satisfied_at: Option<String>,
    pub status: DeadlineStatus,
    pub regulation: String,
    pub blocking: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentRun {
    pub id: String,
    pub agent: AgentKind,
    pub label: String,
    pub status: WorkStatus,
    pub started_at: String,
    pub duration_ms: u64,
    pub safe_summary: String,
    pub evidence_count: u32,
    pub policy_snapshot_id: String,
    pub model_snapshot_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceItem {
    pub id: String,
    pub label: String,
    pub source: String,
    pub location: String,
    pub observed_value: String,
    pub normalized_value: String,
    pub confidence_basis_points: u16,
    pub status: WorkStatus,
    pub used_by: Vec<String>,
    pub lineage: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub title: String,
    pub requested_role: ApprovalRequirement,
    pub status: ApprovalStatus,
    pub reason: String,
    pub created_at: String,
    pub assigned_to: String,
    pub originator_actor_id: String,
    pub decision_version: u64,
    pub unresolved_warnings: Vec<String>,
    pub reviewer: Option<String>,
    pub reviewer_comment: Option<String>,
    pub decided_at: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub sequence: u64,
    pub occurred_at: String,
    pub kind: String,
    pub actor: String,
    pub title: String,
    pub safe_detail: String,
    pub status: WorkStatus,
    pub evidence_ids: Vec<String>,
    pub receipt_sha256_short: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VersionManifest {
    pub workflow: String,
    pub policy: String,
    pub product: String,
    pub pricing: String,
    pub aus_adapter: String,
    pub model: String,
    pub tool_build: String,
    pub evidence_manifest_sha256_short: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct QualityControlSummary {
    pub prefunding_status: WorkStatus,
    pub postclose_status: WorkStatus,
    pub hmda_status: WorkStatus,
    pub ucd_status: WorkStatus,
    pub uldd_status: WorkStatus,
    pub saleability_status: WorkStatus,
    pub defect_severity: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DecisionPackage {
    pub disposition: Disposition,
    pub summary: String,
    pub actual_reasons: Vec<DecisionFactor>,
    pub proposed_conditions: Vec<String>,
    pub signed: bool,
    pub decision_version: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApplicationDetail {
    pub summary: ApplicationSummary,
    pub borrower: BorrowerProfile,
    pub loan: LoanRequest,
    pub property: PropertyProfile,
    pub calculations: Vec<CalculatedMetric>,
    pub pricing: PricingSnapshot,
    pub aus: AusFinding,
    pub documents: Vec<DocumentRecord>,
    pub conditions: Vec<ConditionRecord>,
    pub deadlines: Vec<DeadlineRecord>,
    pub agent_runs: Vec<AgentRun>,
    pub evidence: Vec<EvidenceItem>,
    pub approvals: Vec<ApprovalRequest>,
    pub timeline: Vec<TimelineEvent>,
    pub versions: VersionManifest,
    pub quality_control: QualityControlSummary,
    pub decision: DecisionPackage,
    pub synthetic_data: bool,
}

impl ApplicationDetail {
    pub fn refresh_summary_counts(&mut self) {
        self.summary.open_conditions = self
            .conditions
            .iter()
            .filter(|condition| {
                !matches!(
                    condition.status,
                    ConditionStatus::Cleared | ConditionStatus::Waived
                )
            })
            .count() as u32;
        self.summary.open_approvals = self
            .approvals
            .iter()
            .filter(|approval| matches!(approval.status, ApprovalStatus::Pending))
            .count() as u32;
        self.summary.stage_label = self.summary.stage.label().to_string();
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PortfolioMetrics {
    pub active_pipeline: u32,
    pub awaiting_underwriting: u32,
    pub approvals_due: u32,
    pub locks_at_risk: u32,
    pub compliance_blocks: u32,
    pub median_cycle_days: u32,
    pub touchless_percent: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PortfolioView {
    pub generated_at: String,
    pub synthetic_data: bool,
    pub institution: String,
    pub lane: String,
    pub metrics: PortfolioMetrics,
    pub applications: Vec<ApplicationSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ApprovalCommand {
    pub approval_id: String,
    pub action: ApprovalAction,
    pub reviewer_id: String,
    pub reviewer_name: String,
    pub reviewer_role: ApprovalRequirement,
    pub comment: String,
    pub expected_decision_version: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WorkflowRunResult {
    pub application: ApplicationDetail,
    pub emitted_events: u32,
    pub degraded_agents: Vec<AgentKind>,
    pub run_id: String,
    pub receipt: ReceiptRecord,
}

#[cfg(test)]
mod tests {
    use super::{ApplicationId, TransitionError, WorkflowSnapshot, WorkflowStage};

    #[test]
    fn follows_the_full_mortgage_path() {
        let mut workflow = WorkflowSnapshot {
            application_id: ApplicationId("app_demo_001".into()),
            stage: WorkflowStage::Prequalification,
            version: 1,
        };

        for next in [
            WorkflowStage::Intake,
            WorkflowStage::AwaitingConsent,
            WorkflowStage::CompletenessReview,
            WorkflowStage::Disclosures,
            WorkflowStage::ProductAndPricing,
            WorkflowStage::Verification,
            WorkflowStage::Underwriting,
            WorkflowStage::DecisionReview,
            WorkflowStage::ConditionalApproval,
            WorkflowStage::ConditionsReview,
            WorkflowStage::FinalApproval,
            WorkflowStage::ClosingDisclosure,
            WorkflowStage::ClearToClose,
            WorkflowStage::Funded,
            WorkflowStage::PostCloseQc,
            WorkflowStage::Delivered,
        ] {
            workflow.transition_to(next).expect("valid transition");
        }

        assert_eq!(workflow.stage, WorkflowStage::Delivered);
        assert_eq!(workflow.version, 17);
    }

    #[test]
    fn prevents_skipping_control_gates() {
        let mut workflow = WorkflowSnapshot {
            application_id: ApplicationId("app_demo_002".into()),
            stage: WorkflowStage::Intake,
            version: 1,
        };

        let error = workflow
            .transition_to(WorkflowStage::Underwriting)
            .expect_err("must not skip consent and disclosures");

        assert!(matches!(error, TransitionError::Invalid { .. }));
        assert_eq!(workflow.version, 1);
    }
}
