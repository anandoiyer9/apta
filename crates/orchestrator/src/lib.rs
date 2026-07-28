use async_trait::async_trait;
use rina_domain::{
    AgentKind, ApplicationId, ApprovalRequirement, DecisionFactor, Disposition, EvidenceRef,
    WorkflowSnapshot, WorkflowStage,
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

/// Mortgage equivalent of Charaka's TraceBus event. The observable event has
/// an allow-listed schema and cannot carry prompts, messages, document text,
/// extracted values, or arbitrary JSON. Restricted detail is stored separately
/// and addressed by an encrypted evidence reference.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RedactedTraceEvent {
    pub sequence: u64,
    pub task_id: String,
    pub application_ref: ApplicationId,
    pub kind: TraceKind,
    pub actor: TraceActor,
    pub stage: WorkflowStage,
    pub outcome: TraceOutcome,
    pub duration_ms: Option<u64>,
    pub evidence_count: u32,
    pub approval: ApprovalRequirement,
    pub restricted_payload_ref: Option<EvidenceRef>,
    pub receipt_sha256: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "agent", rename_all = "snake_case")]
pub enum TraceActor {
    Orchestrator,
    Agent(AgentKind),
    PolicyEngine,
    ApprovalService,
    Guardrail,
    ExternalSystem,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceKind {
    WorkflowTransition,
    PiiGate,
    AgentRequest,
    AgentResponse,
    DeterministicEffect,
    PolicyEvaluation,
    ExternalToolCall,
    ApprovalGate,
    GuardrailOverride,
    ReceiptAnchored,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceOutcome {
    Started,
    Passed,
    Blocked,
    NeedsReview,
    FailedRetryable,
    FailedTerminal,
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
    use rina_domain::{AgentKind, ApplicationId, ApprovalRequirement, Disposition, WorkflowStage};

    use super::{
        ApprovalContext, RedactedTraceEvent, TraceActor, TraceKind, TraceOutcome, required_approval,
    };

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

    #[test]
    fn observable_trace_contract_has_no_freeform_sensitive_payload() {
        let event = RedactedTraceEvent {
            sequence: 7,
            task_id: "task_demo_007".into(),
            application_ref: ApplicationId("app_demo_001".into()),
            kind: TraceKind::AgentResponse,
            actor: TraceActor::Agent(AgentKind::IncomeAndEmployment),
            stage: WorkflowStage::Verification,
            outcome: TraceOutcome::NeedsReview,
            duration_ms: Some(212),
            evidence_count: 3,
            approval: ApprovalRequirement::Underwriter,
            restricted_payload_ref: None,
            receipt_sha256: Some("demo_commitment".into()),
        };

        let json = serde_json::to_string(&event).expect("serialize trace event");
        for prohibited_field in ["ssn", "prompt", "messages", "document_text", "raw_payload"] {
            assert!(!json.contains(prohibited_field));
        }
    }
}
