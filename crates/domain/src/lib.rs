use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An opaque business identifier. Raw applicant PII must not be embedded in IDs.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct ApplicationId(pub String);

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStage {
    Intake,
    AwaitingConsent,
    CompletenessReview,
    Disclosures,
    Verification,
    Underwriting,
    DecisionReview,
    ConditionalApproval,
    ConditionsReview,
    FinalApproval,
    ClosingDisclosure,
    ClearToClose,
    Funded,
    AdverseAction,
    Withdrawn,
}
impl WorkflowStage {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Funded | Self::AdverseAction | Self::Withdrawn)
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
pub struct EvidenceRef {
    pub id: String,
    pub sha256: String,
    pub source_kind: String,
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
        (Intake, AwaitingConsent)
            | (AwaitingConsent, CompletenessReview)
            | (CompletenessReview, Disclosures)
            | (CompletenessReview, Withdrawn)
            | (Disclosures, Verification)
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

#[cfg(test)]
mod tests {
    use super::{ApplicationId, TransitionError, WorkflowSnapshot, WorkflowStage};

    #[test]
    fn follows_the_happy_path() {
        let mut workflow = WorkflowSnapshot {
            application_id: ApplicationId("app_demo_001".into()),
            stage: WorkflowStage::Intake,
            version: 1,
        };

        for next in [
            WorkflowStage::AwaitingConsent,
            WorkflowStage::CompletenessReview,
            WorkflowStage::Disclosures,
            WorkflowStage::Verification,
            WorkflowStage::Underwriting,
            WorkflowStage::DecisionReview,
            WorkflowStage::ConditionalApproval,
            WorkflowStage::ConditionsReview,
            WorkflowStage::FinalApproval,
            WorkflowStage::ClosingDisclosure,
            WorkflowStage::ClearToClose,
            WorkflowStage::Funded,
        ] {
            workflow.transition_to(next).expect("valid transition");
        }

        assert_eq!(workflow.stage, WorkflowStage::Funded);
        assert_eq!(workflow.version, 13);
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
