use async_trait::async_trait;
use rina_domain::{
    AgentKind, ApprovalRequirement, DecisionFactor, Disposition, EvidenceRef, WorkflowSnapshot,
};
use serde::{Deserialize, Serialize};

/// The message contract is structured and reference-based. It deliberately cannot carry
/// an SSN, raw document bytes, or an unbounded prompt transcript.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentTask {
    pub task_id: String,
    pub workflow: WorkflowSnapshot,
    pub agent: AgentKind,
    pub purpose: String,
    pub evidence: Vec<EvidenceRef>,
    pub policy_snapshot_id: String,
    pub model_snapshot_id: Option<String>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentOutcome {
    pub summary: String,
    pub evidence: Vec<EvidenceRef>,
    pub findings: Vec<DecisionFactor>,
    pub confidence_basis_points: u16,
    pub requested_approval: ApprovalRequirement,
}

#[async_trait]
pub trait Agent: Send + Sync {
    fn kind(&self) -> AgentKind;
    async fn execute(&self, task: AgentTask) -> Result<AgentOutcome, AgentError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovalContext {
    pub disposition: Disposition,
    pub has_policy_override: bool,
    pub has_fraud_alert: bool,
    pub has_conflicting_evidence: bool,
    pub extraction_confidence_basis_points: u16,
}

pub fn required_approval(context: &ApprovalContext) -> ApprovalRequirement {
    if context.has_fraud_alert || context.has_policy_override {
        return ApprovalRequirement::DualControl;
    }
    if matches!(context.disposition, Disposition::Decline) {
        return ApprovalRequirement::SeniorUnderwriter;
    }
    if context.has_conflicting_evidence || context.extraction_confidence_basis_points < 9_500 {
        return ApprovalRequirement::Underwriter;
    }
    match context.disposition {
        Disposition::Approve | Disposition::ApproveWithConditions => {
            ApprovalRequirement::Underwriter
        }
        Disposition::Counteroffer | Disposition::SuspendForInformation => {
            ApprovalRequirement::SeniorUnderwriter
        }
        Disposition::Decline => unreachable!("declines are handled above"),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentError {
    pub code: String,
    pub safe_message: String,
    pub retryable: bool,
}

#[cfg(test)]
mod tests {
    use rina_domain::{ApprovalRequirement, Disposition};

    use super::{ApprovalContext, required_approval};

    #[test]
    fn decline_requires_senior_underwriter() {
        let context = ApprovalContext {
            disposition: Disposition::Decline,
            has_policy_override: false,
            has_fraud_alert: false,
            has_conflicting_evidence: false,
            extraction_confidence_basis_points: 9_900,
        };
        assert_eq!(
            required_approval(&context),
            ApprovalRequirement::SeniorUnderwriter
        );
    }

    #[test]
    fn fraud_alert_requires_dual_control() {
        let context = ApprovalContext {
            disposition: Disposition::ApproveWithConditions,
            has_policy_override: false,
            has_fraud_alert: true,
            has_conflicting_evidence: false,
            extraction_confidence_basis_points: 9_900,
        };
        assert_eq!(
            required_approval(&context),
            ApprovalRequirement::DualControl
        );
    }
}
