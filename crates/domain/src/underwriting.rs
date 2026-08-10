use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    AuthoritySnapshot, DomainEventEnvelope, EvidenceRef, PrincipalRef, ReceiptRecord,
    Sha256Commitment, SubmissionSnapshot, canonical_commitment, canonical_evidence_commitment,
};

pub const UNDERWRITING_EVALUATE_ACTION: &str = "mortgage.underwriting.recommendation_created.v1";
pub const UNDERWRITING_RECOMMENDATION_EVENT: &str =
    "mortgage.underwriting.recommendation_created.v1";
pub const HUMAN_DETERMINATION_ACTION: &str = "mortgage.underwriting.human_determined.v1";
pub const HUMAN_DETERMINATION_EVENT: &str = "mortgage.underwriting.human_determined.v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UnderwritingActor {
    pub principal: PrincipalRef,
    pub display_name: String,
    pub roles: Vec<String>,
    pub assurance_level: String,
    pub can_view: bool,
    pub can_run_evaluation: bool,
    pub can_determine: bool,
    pub can_override: bool,
    pub can_reconcile_receipt: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProductPolicySnapshot {
    pub product_code: String,
    pub product_name: String,
    pub policy_version: String,
    pub active: bool,
    pub min_credit_score: i32,
    pub max_ltv_bps: i64,
    pub max_dti_bps: i64,
    pub min_loan_cents: i64,
    pub max_loan_cents: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CreditSourceSnapshot {
    pub experian_score: i32,
    pub equifax_score: i32,
    pub transunion_score: i32,
    pub representative_score: i32,
    pub combined_monthly_debt_cents: i64,
    pub pulled_at: DateTime<Utc>,
    pub fraud_alert: bool,
    pub freeze_clear: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UnderwritingSourceData {
    pub application_id: String,
    pub loan_number: String,
    pub workflow_stage: String,
    pub aggregate_version: u64,
    pub application_version_id: String,
    pub application_snapshot: SubmissionSnapshot,
    pub application_snapshot_commitment: Sha256Commitment,
    pub submission_evidence_manifest_id: String,
    pub submission_evidence_commitment: Sha256Commitment,
    pub loan_amount_cents: i64,
    pub contract_price_cents: i64,
    pub appraised_value_cents: i64,
    pub gross_monthly_income_cents: i64,
    pub monthly_debt_cents: i64,
    pub projected_housing_expense_cents: i64,
    pub eligible_assets_cents: i64,
    pub cash_to_close_cents: i64,
    pub appraisal_review_status: String,
    pub insurance_status: String,
    pub credit: CreditSourceSnapshot,
    pub product_policy: ProductPolicySnapshot,
    pub source_evidence_refs: Vec<EvidenceRef>,
    pub conflicting_fact_codes: Vec<String>,
}

impl UnderwritingSourceData {
    pub fn validate(
        &self,
        expected_version: u64,
        evaluated_at: DateTime<Utc>,
    ) -> Result<(), UnderwritingValidationError> {
        if self.aggregate_version != expected_version {
            return Err(UnderwritingValidationError::StaleAggregateVersion {
                expected: expected_version,
                current: self.aggregate_version,
            });
        }
        if !matches!(self.workflow_stage.as_str(), "submitted" | "underwriting") {
            return Err(UnderwritingValidationError::InvalidState(
                self.workflow_stage.clone(),
            ));
        }
        let required_positive = [
            ("loan_amount", self.loan_amount_cents),
            ("contract_price", self.contract_price_cents),
            ("appraised_value", self.appraised_value_cents),
            ("gross_monthly_income", self.gross_monthly_income_cents),
            (
                "projected_housing_expense",
                self.projected_housing_expense_cents,
            ),
        ];
        let missing = required_positive
            .into_iter()
            .filter(|(_, value)| *value <= 0)
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            return Err(UnderwritingValidationError::MissingEvidence(missing));
        }
        if !self.conflicting_fact_codes.is_empty() {
            return Err(UnderwritingValidationError::ConflictingFacts(
                self.conflicting_fact_codes.clone(),
            ));
        }
        if !self.product_policy.active
            || self.product_policy.policy_version != "credit-policy-2026.3"
        {
            return Err(UnderwritingValidationError::StalePolicy(
                self.product_policy.policy_version.clone(),
            ));
        }
        if evaluated_at
            .signed_duration_since(self.credit.pulled_at)
            .num_days()
            > 120
        {
            return Err(UnderwritingValidationError::StaleEvidence(
                "tri_merge_credit".into(),
            ));
        }
        let expected_snapshot = canonical_commitment(&self.application_snapshot)
            .map_err(|error| UnderwritingValidationError::Integrity(error.to_string()))?;
        if expected_snapshot != self.application_snapshot_commitment {
            return Err(UnderwritingValidationError::TamperedDecisionInput(
                "application_snapshot".into(),
            ));
        }
        let expected_evidence = canonical_evidence_commitment(&self.source_evidence_refs)
            .map_err(|error| UnderwritingValidationError::Integrity(error.to_string()))?;
        if expected_evidence != self.submission_evidence_commitment {
            return Err(UnderwritingValidationError::TamperedDecisionInput(
                "submission_evidence_manifest".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactStatus {
    Verified,
    Conflicting,
    Missing,
    Stale,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerifiedFact {
    pub verified_fact_id: String,
    pub fact_code: String,
    pub category: String,
    pub status: FactStatus,
    pub observed_value_masked: String,
    pub normalized_value_integer: Option<i64>,
    pub unit: String,
    pub source_evidence_refs: Vec<EvidenceRef>,
    pub verified_by: String,
    pub verified_at: DateTime<Utc>,
    pub commitment: Sha256Commitment,
}

#[derive(Serialize)]
struct VerifiedFactCommitment<'a> {
    fact_code: &'a str,
    category: &'a str,
    status: &'a FactStatus,
    observed_value_masked: &'a str,
    normalized_value_integer: Option<i64>,
    unit: &'a str,
    source_evidence_refs: &'a [EvidenceRef],
    verified_by: &'a str,
    verified_at: DateTime<Utc>,
}

impl VerifiedFact {
    pub fn calculate_commitment(&self) -> Result<Sha256Commitment, UnderwritingValidationError> {
        canonical_commitment(&VerifiedFactCommitment {
            fact_code: &self.fact_code,
            category: &self.category,
            status: &self.status,
            observed_value_masked: &self.observed_value_masked,
            normalized_value_integer: self.normalized_value_integer,
            unit: &self.unit,
            source_evidence_refs: &self.source_evidence_refs,
            verified_by: &self.verified_by,
            verified_at: self.verified_at,
        })
        .map_err(|error| UnderwritingValidationError::Integrity(error.to_string()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DeterministicCalculation {
    pub calculation_id: String,
    pub calculation_code: String,
    pub calculation_version: String,
    pub result_integer: i64,
    pub result_unit: String,
    pub rounding_rule: String,
    pub input_fact_ids: Vec<String>,
    pub calculated_at: DateTime<Utc>,
    pub commitment: Sha256Commitment,
}

#[derive(Serialize)]
struct CalculationCommitment<'a> {
    calculation_code: &'a str,
    calculation_version: &'a str,
    result_integer: i64,
    result_unit: &'a str,
    rounding_rule: &'a str,
    input_fact_ids: &'a [String],
    calculated_at: DateTime<Utc>,
}

impl DeterministicCalculation {
    pub fn calculate_commitment(&self) -> Result<Sha256Commitment, UnderwritingValidationError> {
        canonical_commitment(&CalculationCommitment {
            calculation_code: &self.calculation_code,
            calculation_version: &self.calculation_version,
            result_integer: self.result_integer,
            result_unit: &self.result_unit,
            rounding_rule: &self.rounding_rule,
            input_fact_ids: &self.input_fact_ids,
            calculated_at: self.calculated_at,
        })
        .map_err(|error| UnderwritingValidationError::Integrity(error.to_string()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyFindingResult {
    Pass,
    Fail,
    ManualReview,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PolicyFinding {
    pub policy_evaluation_id: String,
    pub rule_id: String,
    pub finding_code: String,
    pub result: PolicyFindingResult,
    pub explanation: String,
    pub observed_value: String,
    pub threshold_value: String,
    pub evidence_refs: Vec<EvidenceRef>,
    pub evaluated_at: DateTime<Utc>,
    pub commitment: Sha256Commitment,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AusStyleRecommendation {
    ApproveEligible,
    ApproveIneligible,
    Refer,
    Suspend,
    Deny,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AusStyleEvaluation {
    pub model_evaluation_id: String,
    pub model_manifest_version: String,
    pub data_snapshot_commitment: Sha256Commitment,
    pub recommendation: AusStyleRecommendation,
    pub findings: Vec<String>,
    pub stale: bool,
    pub evaluated_at: DateTime<Utc>,
    pub commitment: Sha256Commitment,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ProposedCondition {
    pub condition_code: String,
    pub title: String,
    pub description: String,
    pub timing: String,
    pub owner_role: String,
    pub source_rule_id: String,
    pub evidence_refs: Vec<EvidenceRef>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnderwritingOutcome {
    Approve,
    ApproveWithConditions,
    Suspend,
    Deny,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentRecommendation {
    pub recommendation_id: String,
    pub agent_run_id: String,
    pub agent_code: String,
    pub agent_definition_version: String,
    pub tool_manifest_version: String,
    pub policy_bundle_version: String,
    pub model_manifest_version: String,
    pub recommended_outcome: UnderwritingOutcome,
    pub concise_rationale: String,
    pub proposed_conditions: Vec<ProposedCondition>,
    pub adverse_action_reason_codes: Vec<String>,
    pub unsupported_claims: Vec<String>,
    pub human_review_required: bool,
    pub created_at: DateTime<Utc>,
    pub commitment: Sha256Commitment,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UnderwritingAnalysisPackage {
    pub application_id: String,
    pub loan_number: String,
    pub decision_input_id: String,
    pub application_version_id: String,
    pub aggregate_version: u64,
    pub decision_id: String,
    pub decision_version: u32,
    pub input_commitment: Sha256Commitment,
    pub evidence_manifest_id: String,
    pub evidence_commitment: Sha256Commitment,
    pub facts: Vec<VerifiedFact>,
    pub calculations: Vec<DeterministicCalculation>,
    pub policy_findings: Vec<PolicyFinding>,
    pub model_evaluation: AusStyleEvaluation,
    pub agent_recommendation: AgentRecommendation,
    pub event_id: String,
    pub outbox_status: crate::OutboxStatus,
    pub receipt: ReceiptRecord,
    pub idempotent_replay: bool,
}

impl UnderwritingAnalysisPackage {
    pub fn validate_integrity(&self) -> Result<(), UnderwritingValidationError> {
        for fact in &self.facts {
            if fact.calculate_commitment()? != fact.commitment {
                return Err(UnderwritingValidationError::TamperedDecisionInput(
                    fact.fact_code.clone(),
                ));
            }
        }
        for calculation in &self.calculations {
            if calculation.calculate_commitment()? != calculation.commitment {
                return Err(UnderwritingValidationError::TamperedDecisionInput(
                    calculation.calculation_code.clone(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AdverseActionReason {
    pub reason_code: String,
    pub customer_text: String,
    pub factor_category: String,
}

pub fn adverse_action_reason(reason_code: &str) -> Option<AdverseActionReason> {
    let (customer_text, category) = match reason_code {
        "CREDIT_HISTORY" => (
            "Your credit history did not meet the requirements for the mortgage product requested.",
            "credit",
        ),
        "EXCESSIVE_OBLIGATIONS" => (
            "Your current monthly obligations were too high in relation to verified income.",
            "capacity",
        ),
        "INSUFFICIENT_INCOME" => (
            "We could not verify sufficient qualifying income for the mortgage payment requested.",
            "capacity",
        ),
        "INADEQUATE_COLLATERAL" => (
            "The property value or collateral characteristics did not support the requested loan amount.",
            "collateral",
        ),
        "UNVERIFIABLE_INFORMATION" => (
            "We could not verify information required to make a final credit decision.",
            "documentation",
        ),
        _ => return None,
    };
    Some(AdverseActionReason {
        reason_code: reason_code.into(),
        customer_text: customer_text.into(),
        factor_category: category.into(),
    })
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HumanDetermination {
    pub determination_id: String,
    pub decision_id: String,
    pub supersedes_decision_id: String,
    pub decision_version: u32,
    pub aggregate_version: u64,
    pub outcome: UnderwritingOutcome,
    pub rationale: String,
    pub adverse_action_reasons: Vec<AdverseActionReason>,
    pub conditions: Vec<ProposedCondition>,
    pub authority: AuthoritySnapshot,
    pub override_applied: bool,
    pub override_reason_code: Option<String>,
    pub override_rationale: Option<String>,
    pub determination_commitment: Sha256Commitment,
    pub event_id: String,
    pub outbox_status: crate::OutboxStatus,
    pub receipt: ReceiptRecord,
    pub determined_at: DateTime<Utc>,
    pub idempotent_replay: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UnderwritingWorkspaceView {
    pub actor: UnderwritingActor,
    pub application_id: String,
    pub loan_number: String,
    pub borrower_display_name: String,
    pub property_address: String,
    pub workflow_stage: String,
    pub aggregate_version: u64,
    pub latest_analysis: Option<UnderwritingAnalysisPackage>,
    pub latest_determination: Option<HumanDetermination>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RunUnderwritingCommand {
    pub application_id: String,
    pub principal_id: String,
    pub expected_version: u64,
    pub idempotency_key: String,
    pub correlation_id: String,
    pub evaluated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct RunUnderwritingCommandCommitment<'a> {
    pub action: &'static str,
    pub application_id: &'a str,
    pub principal_id: &'a str,
    pub expected_version: u64,
}

impl RunUnderwritingCommand {
    pub fn commitment_material(&self) -> RunUnderwritingCommandCommitment<'_> {
        RunUnderwritingCommandCommitment {
            action: UNDERWRITING_EVALUATE_ACTION,
            application_id: &self.application_id,
            principal_id: &self.principal_id,
            expected_version: self.expected_version,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HumanDeterminationCommand {
    pub application_id: String,
    pub principal_id: String,
    pub expected_version: u64,
    pub idempotency_key: String,
    pub correlation_id: String,
    pub outcome: UnderwritingOutcome,
    pub rationale: String,
    pub adverse_action_reason_codes: Vec<String>,
    pub override_reason_code: Option<String>,
    pub override_rationale: Option<String>,
    pub determined_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct HumanDeterminationCommandCommitment<'a> {
    pub action: &'static str,
    pub application_id: &'a str,
    pub principal_id: &'a str,
    pub expected_version: u64,
    pub outcome: &'a UnderwritingOutcome,
    pub rationale: &'a str,
    pub adverse_action_reason_codes: &'a [String],
    pub override_reason_code: &'a Option<String>,
    pub override_rationale: &'a Option<String>,
}

impl HumanDeterminationCommand {
    pub fn commitment_material(&self) -> HumanDeterminationCommandCommitment<'_> {
        HumanDeterminationCommandCommitment {
            action: HUMAN_DETERMINATION_ACTION,
            application_id: &self.application_id,
            principal_id: &self.principal_id,
            expected_version: self.expected_version,
            outcome: &self.outcome,
            rationale: &self.rationale,
            adverse_action_reason_codes: &self.adverse_action_reason_codes,
            override_reason_code: &self.override_reason_code,
            override_rationale: &self.override_rationale,
        }
    }

    pub fn validate(
        &self,
        actor: &UnderwritingActor,
        recommendation: &AgentRecommendation,
    ) -> Result<(), UnderwritingValidationError> {
        if !actor.can_determine {
            return Err(UnderwritingValidationError::UnauthorizedHumanDetermination);
        }
        if self.rationale.trim().len() < 12 {
            return Err(UnderwritingValidationError::RationaleRequired);
        }
        if self.outcome == UnderwritingOutcome::Deny {
            if self.adverse_action_reason_codes.is_empty() {
                return Err(UnderwritingValidationError::DenialReasonRequired);
            }
            for reason in &self.adverse_action_reason_codes {
                if adverse_action_reason(reason).is_none() {
                    return Err(UnderwritingValidationError::UnknownDenialReason(
                        reason.clone(),
                    ));
                }
            }
        } else if !self.adverse_action_reason_codes.is_empty() {
            return Err(UnderwritingValidationError::DenialReasonsNotAllowed);
        }

        let override_applied = self.outcome != recommendation.recommended_outcome;
        if override_applied {
            if !actor.can_override {
                return Err(UnderwritingValidationError::ElevatedAuthorityRequired);
            }
            if self
                .override_reason_code
                .as_deref()
                .is_none_or(str::is_empty)
                || self
                    .override_rationale
                    .as_deref()
                    .is_none_or(|value| value.trim().len() < 12)
            {
                return Err(UnderwritingValidationError::OverrideReasonRequired);
            }
        } else if self.override_reason_code.is_some() || self.override_rationale.is_some() {
            return Err(UnderwritingValidationError::OverrideNotApplicable);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct UnderwritingRecommendationCreatedV1 {
    pub decision_input_id: String,
    pub recommendation_id: String,
    pub recommendation_commitment: Sha256Commitment,
    pub recommended_outcome: UnderwritingOutcome,
    pub policy_bundle_version: String,
    pub model_manifest_version: String,
    pub evidence_manifest_id: String,
    pub evidence_commitment: Sha256Commitment,
    pub human_review_required: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HumanUnderwritingDeterminedV1 {
    pub determination_id: String,
    pub decision_id: String,
    pub supersedes_decision_id: String,
    pub determination_commitment: Sha256Commitment,
    pub outcome: UnderwritingOutcome,
    pub adverse_action_reason_codes: Vec<String>,
    pub condition_codes: Vec<String>,
    pub override_applied: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PreparedUnderwritingAnalysis {
    pub command: RunUnderwritingCommand,
    pub command_commitment: Sha256Commitment,
    pub requester_authority: AuthoritySnapshot,
    pub agent_authority: AuthoritySnapshot,
    pub source: UnderwritingSourceData,
    pub input_commitment: Sha256Commitment,
    pub analysis: UnderwritingAnalysisPackage,
    pub event: DomainEventEnvelope<UnderwritingRecommendationCreatedV1>,
    pub event_commitment: Sha256Commitment,
    pub outbox_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PreparedHumanDetermination {
    pub command: HumanDeterminationCommand,
    pub command_commitment: Sha256Commitment,
    pub analysis: UnderwritingAnalysisPackage,
    pub determination: HumanDetermination,
    pub event: DomainEventEnvelope<HumanUnderwritingDeterminedV1>,
    pub event_commitment: Sha256Commitment,
    pub outbox_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UnderwritingCommitOutcome {
    Committed { result_id: String },
    Duplicate { result_id: String },
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum UnderwritingValidationError {
    #[error("underwriting cannot run from application state {0}")]
    InvalidState(String),
    #[error("underwriting aggregate version conflict: expected {expected}, current {current}")]
    StaleAggregateVersion { expected: u64, current: u64 },
    #[error("required underwriting evidence is missing: {0:?}")]
    MissingEvidence(Vec<String>),
    #[error("underwriting facts conflict and require resolution: {0:?}")]
    ConflictingFacts(Vec<String>),
    #[error("policy snapshot is stale or inactive: {0}")]
    StalePolicy(String),
    #[error("underwriting evidence is stale: {0}")]
    StaleEvidence(String),
    #[error("decision input failed commitment verification: {0}")]
    TamperedDecisionInput(String),
    #[error("underwriting integrity error: {0}")]
    Integrity(String),
    #[error("principal is not authorized to run underwriting evaluation")]
    UnauthorizedEvaluation,
    #[error("an agent or unauthorized principal cannot make the human determination")]
    UnauthorizedHumanDetermination,
    #[error("human determination rationale is required")]
    RationaleRequired,
    #[error("a denial requires at least one stable adverse-action reason")]
    DenialReasonRequired,
    #[error("unknown adverse-action reason code {0}")]
    UnknownDenialReason(String),
    #[error("adverse-action reasons are only allowed for a denial")]
    DenialReasonsNotAllowed,
    #[error("the requested override requires elevated underwriting authority")]
    ElevatedAuthorityRequired,
    #[error("an override reason code and substantive rationale are required")]
    OverrideReasonRequired,
    #[error("override fields are not allowed when the determination matches the recommendation")]
    OverrideNotApplicable,
}

pub fn rounded_ratio_bps(
    numerator: i64,
    denominator: i64,
) -> Result<i64, UnderwritingValidationError> {
    if numerator < 0 || denominator <= 0 {
        return Err(UnderwritingValidationError::Integrity(
            "ratio inputs must be non-negative with a positive denominator".into(),
        ));
    }
    numerator
        .checked_mul(10_000)
        .and_then(|scaled| scaled.checked_add(denominator / 2))
        .map(|rounded| rounded / denominator)
        .ok_or_else(|| UnderwritingValidationError::Integrity("ratio overflow".into()))
}

#[cfg(test)]
mod tests {
    use crate::{PrincipalType, Sha256Commitment};

    use super::*;

    fn actor(can_determine: bool, can_override: bool) -> UnderwritingActor {
        UnderwritingActor {
            principal: PrincipalRef::new(PrincipalType::Human, "uw_test").expect("principal"),
            display_name: "Test Underwriter".into(),
            roles: vec![
                if can_override {
                    "senior_underwriter"
                } else {
                    "underwriter"
                }
                .into(),
            ],
            assurance_level: "test_aal2".into(),
            can_view: true,
            can_run_evaluation: true,
            can_determine,
            can_override,
            can_reconcile_receipt: true,
        }
    }

    fn recommendation() -> AgentRecommendation {
        AgentRecommendation {
            recommendation_id: "recommendation:test".into(),
            agent_run_id: "run:test".into(),
            agent_code: "decision_agent".into(),
            agent_definition_version: "decision-agent@2026.3".into(),
            tool_manifest_version: "tools-2026.3".into(),
            policy_bundle_version: "credit-policy-2026.3".into(),
            model_manifest_version: "aus-sim-2026.3".into(),
            recommended_outcome: UnderwritingOutcome::ApproveWithConditions,
            concise_rationale: "Verified facts satisfy policy subject to conditions.".into(),
            proposed_conditions: vec![],
            adverse_action_reason_codes: vec![],
            unsupported_claims: vec![],
            human_review_required: true,
            created_at: Utc::now(),
            commitment: Sha256Commitment::from_bytes(b"recommendation"),
        }
    }

    fn command(outcome: UnderwritingOutcome) -> HumanDeterminationCommand {
        HumanDeterminationCommand {
            application_id: "app_submit_001".into(),
            principal_id: "uw_test".into(),
            expected_version: 3,
            idempotency_key: "decision-test".into(),
            correlation_id: "correlation-test".into(),
            outcome,
            rationale: "Reviewed all verified facts and current policy findings.".into(),
            adverse_action_reason_codes: vec![],
            override_reason_code: None,
            override_rationale: None,
            determined_at: Utc::now(),
        }
    }

    #[test]
    fn ratios_use_integer_half_up_rounding() {
        assert_eq!(rounded_ratio_bps(3, 4).expect("ratio"), 7_500);
        assert_eq!(rounded_ratio_bps(1, 3).expect("ratio"), 3_333);
        assert!(rounded_ratio_bps(1, 0).is_err());
    }

    #[test]
    fn denial_requires_stable_customer_reason() {
        let mut deny = command(UnderwritingOutcome::Deny);
        deny.override_reason_code = Some("POLICY_EXCEPTION".into());
        deny.override_rationale =
            Some("Material verified evidence supports a different outcome.".into());
        assert_eq!(
            deny.validate(&actor(true, true), &recommendation()),
            Err(UnderwritingValidationError::DenialReasonRequired)
        );
        deny.adverse_action_reason_codes = vec!["NOT_A_REASON".into()];
        assert!(matches!(
            deny.validate(&actor(true, true), &recommendation()),
            Err(UnderwritingValidationError::UnknownDenialReason(_))
        ));
        deny.adverse_action_reason_codes = vec!["EXCESSIVE_OBLIGATIONS".into()];
        assert!(deny.validate(&actor(true, true), &recommendation()).is_ok());
    }

    #[test]
    fn agent_cannot_determine_and_override_requires_elevated_authority() {
        let human_command = command(UnderwritingOutcome::ApproveWithConditions);
        assert_eq!(
            human_command.validate(&actor(false, false), &recommendation()),
            Err(UnderwritingValidationError::UnauthorizedHumanDetermination)
        );
        let mut override_command = command(UnderwritingOutcome::Suspend);
        override_command.override_reason_code = Some("EVIDENCE_EXCEPTION".into());
        override_command.override_rationale =
            Some("Conflicting appraisal evidence requires review.".into());
        assert_eq!(
            override_command.validate(&actor(true, false), &recommendation()),
            Err(UnderwritingValidationError::ElevatedAuthorityRequired)
        );
    }
}
