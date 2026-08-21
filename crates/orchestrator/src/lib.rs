use std::sync::Arc;

use apta_domain::{
    AgentCommunicationLedger, AgentKind, ApplicationDetail, ApplicationId, ApprovalAction,
    ApprovalCommand, ApprovalRequest, ApprovalRequirement, ApprovalStatus, AuthoritySnapshot,
    CommitmentRef, ComplianceCaseReview, DataClassification, DecisionFactor, Disposition,
    EvidenceRef, OperationalCaseReview, OperationalDeterminationCommand,
    OperationalDeterminationResult, OperationalQueueKind, OperationalQueuePage, PortfolioMetrics,
    PortfolioView, PrincipalRef, PrincipalType, ReceiptFailurePolicy, ReceiptHandling,
    ReceiptRecord, ReceiptRequest, ReceiptSubject, SubmissionValidationError, TimelineEvent,
    TrustError, VerificationResult, VerificationStatus, WorkStatus, WorkflowProcessingResult,
    WorkflowRunResult, WorkflowSnapshot, WorkflowStage, canonical_commitment,
    canonical_evidence_commitment,
};
use apta_storage::{DynMortgageRepository, StorageError};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::{sync::broadcast, task::JoinSet, time::Duration};

mod evidence_graph;
mod receipts;
mod submission;
mod underwriting;

pub use receipts::{
    DynReceiptProvider, MockReceiptProvider, ReceiptProvider, ReceiptProviderError,
};

/// Structured, purpose-scoped work. It deliberately cannot carry raw document bytes,
/// a full SSN, an unconstrained prompt transcript, or arbitrary application JSON.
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

/// Observable trace events have a strict allow-list. Restricted detail is represented
/// by an encrypted evidence reference and never copied into the browser event stream.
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

#[derive(Debug, Error)]
pub enum OrchestratorError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("approval {0} was not found")]
    ApprovalNotFound(String),
    #[error("approval {0} has already been decided")]
    ApprovalAlreadyDecided(String),
    #[error("decision version conflict: expected {expected}, current {current}")]
    VersionConflict { expected: u64, current: u64 },
    #[error("reviewer role is not authorized for this approval")]
    UnauthorizedRole,
    #[error("separation of duties prevents the originating actor from approving this item")]
    SeparationOfDuties,
    #[error("specialist task failed: {0}")]
    Agent(String),
    #[error("receipt contract error: {0}")]
    Trust(#[from] TrustError),
    #[error("application submission validation failed: {0}")]
    SubmissionValidation(#[from] SubmissionValidationError),
    #[error("underwriting validation failed: {0}")]
    UnderwritingValidation(#[from] apta_domain::UnderwritingValidationError),
    #[error("a verified receipt is required before the human lending decision can commit: {0}")]
    ReceiptRequiredUnavailable(String),
    #[error("evidence graph operation failed: {0}")]
    EvidenceGraph(#[from] apta_domain::EvidenceGraphError),
    #[error("principal is not authorized to reconcile this receipt")]
    ReceiptReconciliationForbidden,
    #[error("receipt in state {0:?} does not require reconciliation")]
    ReceiptNotReconciliable(apta_domain::ReceiptStatus),
}

#[derive(Clone)]
pub struct LoanEngine {
    repository: DynMortgageRepository,
    receipt_provider: DynReceiptProvider,
    events: broadcast::Sender<TimelineEvent>,
}

impl LoanEngine {
    pub fn new(repository: DynMortgageRepository) -> Self {
        Self::with_receipt_provider(repository, Arc::new(MockReceiptProvider::new()))
    }

    pub fn with_receipt_provider(
        repository: DynMortgageRepository,
        receipt_provider: DynReceiptProvider,
    ) -> Self {
        let (events, _) = broadcast::channel(512);
        Self {
            repository,
            receipt_provider,
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TimelineEvent> {
        self.events.subscribe()
    }

    pub async fn portfolio(&self) -> Result<PortfolioView, OrchestratorError> {
        let applications = self.repository.list().await?;
        let summaries = applications
            .iter()
            .map(|application| application.summary.clone())
            .collect::<Vec<_>>();
        Ok(PortfolioView {
            generated_at: Utc::now().to_rfc3339(),
            synthetic_data: true,
            institution: "U.S. Retail Mortgage · UAT-3".into(),
            lane: "Retail conventional purchase · conforming + high-balance · national portfolio"
                .into(),
            metrics: PortfolioMetrics {
                active_pipeline: summaries
                    .iter()
                    .filter(|summary| !summary.stage.is_terminal())
                    .count() as u32,
                awaiting_underwriting: summaries
                    .iter()
                    .filter(|summary| {
                        matches!(
                            summary.stage,
                            WorkflowStage::Underwriting | WorkflowStage::DecisionReview
                        )
                    })
                    .count() as u32,
                approvals_due: summaries.iter().map(|summary| summary.open_approvals).sum(),
                locks_at_risk: 1,
                compliance_blocks: applications
                    .iter()
                    .filter(|application| {
                        application.deadlines.iter().any(|deadline| {
                            deadline.blocking
                                && matches!(deadline.status, apta_domain::DeadlineStatus::Blocked)
                        })
                    })
                    .count() as u32,
                median_cycle_days: 24,
                touchless_percent: 61,
            },
            applications: summaries,
        })
    }

    pub async fn application(&self, id: &str) -> Result<ApplicationDetail, OrchestratorError> {
        Ok(self.repository.get(id).await?)
    }

    pub async fn agent_communication_ledger(
        &self,
        id: &str,
    ) -> Result<AgentCommunicationLedger, OrchestratorError> {
        Ok(self.repository.agent_communication_ledger(id).await?)
    }

    pub async fn persist_agent_communication_proof(
        &self,
        ledger: &AgentCommunicationLedger,
    ) -> Result<(), OrchestratorError> {
        Ok(self
            .repository
            .persist_agent_communication_proof(ledger)
            .await?)
    }

    pub async fn operational_queue(
        &self,
        principal_id: &str,
        queue: OperationalQueueKind,
        page: u32,
        page_size: u32,
        search: Option<&str>,
    ) -> Result<OperationalQueuePage, OrchestratorError> {
        Ok(self
            .repository
            .operational_queue(principal_id, queue, page, page_size, search)
            .await?)
    }

    pub async fn operational_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<OperationalCaseReview, OrchestratorError> {
        Ok(self
            .repository
            .operational_case_review(application_id, principal_id)
            .await?)
    }

    pub async fn compliance_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<ComplianceCaseReview, OrchestratorError> {
        Ok(self
            .repository
            .compliance_case_review(application_id, principal_id)
            .await?)
    }

    pub async fn process_operational_application(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<WorkflowProcessingResult, OrchestratorError> {
        Ok(self
            .repository
            .process_operational_application(application_id, principal_id, Utc::now())
            .await?)
    }

    pub async fn determine_operational_application(
        &self,
        application_id: &str,
        principal_id: &str,
        command: OperationalDeterminationCommand,
    ) -> Result<OperationalDeterminationResult, OrchestratorError> {
        Ok(self
            .repository
            .determine_operational_application(application_id, principal_id, command, Utc::now())
            .await?)
    }
    /// Run a deterministic, offline constellation replay. Independent specialists execute
    /// concurrently, then Rust applies their typed effects and opens any required human gate.
    pub async fn run_workflow(&self, id: &str) -> Result<WorkflowRunResult, OrchestratorError> {
        let mut application = self.repository.get(id).await?;
        let occurred_at = Utc::now();
        let run_id = format!("run-{}", occurred_at.format("%Y%m%dT%H%M%S%.3fZ"));
        let receipt_request = workflow_replay_receipt_request(&application, &run_id, occurred_at)?;
        let mut receipt_record = ReceiptRecord::pending(
            application.summary.id.0.clone(),
            self.receipt_provider.provider_code(),
            ReceiptHandling::Synchronous,
            ReceiptFailurePolicy::CommitThenReconcile,
            receipt_request,
        )?;
        self.repository
            .upsert_receipt_record(receipt_record.clone())
            .await?;
        match self
            .receipt_provider
            .issue_receipt(&receipt_record.request)
            .await
        {
            Ok(receipt) => {
                let verification = match self.receipt_provider.verify_receipt(&receipt).await {
                    Ok(verification) => verification,
                    Err(error) => VerificationResult {
                        receipt_id: receipt.receipt_id.clone(),
                        provider: self.receipt_provider.provider_code().into(),
                        status: VerificationStatus::ProviderUnavailable,
                        verified: false,
                        checked_at: occurred_at,
                        failure_codes: vec![error.safe_code().into()],
                    },
                };
                receipt_record.mark_issued(receipt, verification)?;
            }
            Err(error) => {
                receipt_record.mark_issuance_failed(error.safe_code(), occurred_at)?;
            }
        }
        self.repository
            .upsert_receipt_record(receipt_record.clone())
            .await?;
        let workflow = WorkflowSnapshot {
            application_id: application.summary.id.clone(),
            stage: application.summary.stage.clone(),
            version: application.decision.decision_version,
        };

        let agents = scripted_agents();
        let mut tasks = JoinSet::new();
        for agent in agents {
            let task = AgentTask {
                task_id: format!("{}-{:?}", run_id, agent.kind()),
                workflow: workflow.clone(),
                agent: agent.kind(),
                purpose: "replay_and_validate_current_loan_snapshot".into(),
                evidence: vec![],
                policy_snapshot_id: application.versions.policy.clone(),
                model_snapshot_id: None,
            };
            tasks.spawn(async move {
                let kind = agent.kind();
                (kind, agent.execute(task).await)
            });
        }

        let mut results = Vec::new();
        while let Some(result) = tasks.join_next().await {
            let (kind, outcome) =
                result.map_err(|error| OrchestratorError::Agent(error.to_string()))?;
            results.push((kind, outcome));
        }
        results.sort_by_key(|(kind, _)| kind.label());

        let mut degraded = Vec::new();
        let mut emitted = 0;
        let mut sequence = application
            .timeline
            .iter()
            .map(|event| event.sequence)
            .max()
            .unwrap_or(0)
            + 1;

        for (kind, result) in results {
            let (status, summary, evidence_count) = match result {
                Ok(outcome) => {
                    let status = if matches!(outcome.requested_approval, ApprovalRequirement::None)
                    {
                        WorkStatus::Complete
                    } else {
                        WorkStatus::NeedsReview
                    };
                    (status, outcome.summary, outcome.evidence.len() as u32)
                }
                Err(error) => {
                    degraded.push(kind.clone());
                    (WorkStatus::Failed, error.safe_message, 0)
                }
            };
            if let Some(run) = application
                .agent_runs
                .iter_mut()
                .find(|run| run.agent == kind)
            {
                run.status = status.clone();
                run.safe_summary = summary.clone();
            }
            let event = timeline_event(
                sequence,
                "agent_response",
                kind.label(),
                &format!("{} replay completed", kind.label()),
                &summary,
                status,
                evidence_count,
            );
            self.record_event(&application.summary.id.0, &event).await?;
            application.timeline.push(event);
            sequence += 1;
            emitted += 1;
        }

        application.decision.decision_version += 1;
        application.decision.signed = false;
        application.aus.submission += 1;
        application.aus.data_snapshot =
            format!("loan-data-v{}", application.decision.decision_version);
        application.aus.stale = false;
        application.aus.submitted_at = Utc::now().to_rfc3339();
        application.aus.recommendation = "Approve/Eligible · current".into();
        application.summary.stage = WorkflowStage::DecisionReview;
        application.summary.last_activity = Utc::now().to_rfc3339();

        let approval = ApprovalRequest {
            id: format!("approval_uw_{}_v{}", id, application.decision.decision_version),
            title: "Refreshed underwriting decision".into(),
            requested_role: ApprovalRequirement::Underwriter,
            status: ApprovalStatus::Pending,
            reason: "The complete evidence snapshot was replayed and DU was resubmitted. Human underwriting authority is required before conditional approval.".into(),
            created_at: Utc::now().to_rfc3339(),
            assigned_to: "Robert Ellis · Underwriter".into(),
            originator_actor_id: "workflow_orchestrator".into(),
            decision_version: application.decision.decision_version,
            unresolved_warnings: vec![
                "Mortgage insurance certificate remains outstanding.".into(),
                "Hazard insurance binder is required prior to funding.".into(),
            ],
            reviewer: None,
            reviewer_comment: None,
            decided_at: None,
        };
        application.approvals.push(approval);
        let gate_event = timeline_event(
            sequence,
            "approval_gate",
            "Approval service",
            "Refreshed decision queued for human underwriting",
            "The current loan snapshot, evidence manifest, policy version, and DU findings are pinned to the approval request.",
            WorkStatus::NeedsReview,
            3,
        );
        self.record_event(&application.summary.id.0, &gate_event)
            .await?;
        application.timeline.push(gate_event);
        emitted += 1;
        application.refresh_summary_counts();
        self.repository.upsert(application.clone()).await?;

        Ok(WorkflowRunResult {
            application,
            emitted_events: emitted,
            degraded_agents: degraded,
            run_id,
            receipt: receipt_record,
        })
    }

    pub async fn decide_approval(
        &self,
        id: &str,
        command: ApprovalCommand,
    ) -> Result<ApplicationDetail, OrchestratorError> {
        let mut application = self.repository.get(id).await?;
        if command.expected_decision_version != application.decision.decision_version {
            return Err(OrchestratorError::VersionConflict {
                expected: command.expected_decision_version,
                current: application.decision.decision_version,
            });
        }
        let approval_index = application
            .approvals
            .iter()
            .position(|approval| approval.id == command.approval_id)
            .ok_or_else(|| OrchestratorError::ApprovalNotFound(command.approval_id.clone()))?;
        let approval = &application.approvals[approval_index];
        if !matches!(approval.status, ApprovalStatus::Pending) {
            return Err(OrchestratorError::ApprovalAlreadyDecided(
                command.approval_id,
            ));
        }
        if command.reviewer_id == approval.originator_actor_id {
            return Err(OrchestratorError::SeparationOfDuties);
        }
        if !role_satisfies(&command.reviewer_role, &approval.requested_role) {
            return Err(OrchestratorError::UnauthorizedRole);
        }

        let occurred_at = Utc::now().to_rfc3339();
        let (status, stage, signed, event_title) = match command.action {
            ApprovalAction::Approve => (
                ApprovalStatus::Approved,
                WorkflowStage::ConditionalApproval,
                true,
                "Conditional approval authorized",
            ),
            ApprovalAction::Return => (
                ApprovalStatus::Returned,
                WorkflowStage::Underwriting,
                false,
                "Decision returned for additional work",
            ),
            ApprovalAction::Escalate => (
                ApprovalStatus::Escalated,
                WorkflowStage::DecisionReview,
                false,
                "Decision escalated to senior underwriting",
            ),
        };
        let approval = &mut application.approvals[approval_index];
        approval.status = status;
        approval.reviewer = Some(command.reviewer_name.clone());
        approval.reviewer_comment = Some(command.comment.clone());
        approval.decided_at = Some(occurred_at);
        if matches!(command.action, ApprovalAction::Escalate) {
            approval.requested_role = ApprovalRequirement::SeniorUnderwriter;
            approval.assigned_to = "Senior underwriting queue".into();
        }

        application.summary.stage = stage;
        application.summary.last_activity = Utc::now().to_rfc3339();
        application.decision.signed = signed;
        let sequence = application
            .timeline
            .iter()
            .map(|event| event.sequence)
            .max()
            .unwrap_or(0)
            + 1;
        let event = timeline_event(
            sequence,
            "human_approval",
            &command.reviewer_name,
            event_title,
            &command.comment,
            if signed {
                WorkStatus::Complete
            } else {
                WorkStatus::NeedsReview
            },
            3,
        );
        self.record_event(&application.summary.id.0, &event).await?;
        application.timeline.push(event);
        application.refresh_summary_counts();
        self.repository.upsert(application.clone()).await?;
        Ok(application)
    }

    async fn record_event(
        &self,
        application_id: &str,
        event: &TimelineEvent,
    ) -> Result<(), OrchestratorError> {
        self.repository
            .append_audit_event(application_id, event)
            .await?;
        let _ = self.events.send(event.clone());
        Ok(())
    }
}

fn workflow_replay_receipt_request(
    application: &ApplicationDetail,
    run_id: &str,
    occurred_at: chrono::DateTime<Utc>,
) -> Result<ReceiptRequest, TrustError> {
    let evidence_refs = application
        .evidence
        .iter()
        .map(|evidence| {
            let digest = canonical_commitment(evidence)?;
            Ok(EvidenceRef {
                id: evidence.id.clone(),
                sha256: digest
                    .as_str()
                    .strip_prefix("sha256:")
                    .expect("commitment format is controlled")
                    .into(),
                source_kind: "application_evidence".into(),
                version: 1,
            })
        })
        .collect::<Result<Vec<_>, TrustError>>()?;
    let evidence_commitment = canonical_evidence_commitment(&evidence_refs)?;
    let principal = PrincipalRef::new(PrincipalType::Service, "service:apta-api")?;
    let subject = ReceiptSubject {
        action: "mortgage.workflow.replay_requested.v1".into(),
        resource_type: "mortgage_application".into(),
        resource_id: application.summary.id.0.clone(),
    };
    let authority = AuthoritySnapshot {
        authority_snapshot_id: "authority:apta-api:workflow-replay:v1".into(),
        principal: principal.clone(),
        action: subject.action.clone(),
        resource_type: subject.resource_type.clone(),
        resource_id: subject.resource_id.clone(),
        permissions: vec!["workflow.replay.execute".into()],
        delegated_by: None,
        assurance_level: "service_identity".into(),
        authority_version: "local-demo-v1".into(),
        resolved_at: occurred_at,
        expires_at: None,
    };
    let application_commitment = canonical_commitment(application)?;
    let policy_commitment =
        apta_domain::Sha256Commitment::from_bytes(application.versions.policy.as_bytes());
    let run_commitment = canonical_commitment(&serde_json::json!({
        "action": "workflow_replay_accepted",
        "application_id": application.summary.id.0,
        "decision_version": application.decision.decision_version,
        "run_id": run_id,
    }))?;

    Ok(ReceiptRequest {
        request_id: format!("receipt-request:{run_id}"),
        receipt_version: "1".into(),
        idempotency_key: format!("workflow-replay:{run_id}"),
        correlation_id: format!("correlation:{run_id}"),
        subject,
        principal,
        authority,
        data_classification: DataClassification::Restricted,
        evidence_refs,
        evidence_commitment: evidence_commitment.clone(),
        input_commitments: vec![
            CommitmentRef::new("application_snapshot", application_commitment),
            CommitmentRef::new("evidence_set", evidence_commitment),
            CommitmentRef::new("policy_bundle", policy_commitment),
        ],
        output_commitments: vec![CommitmentRef::new("workflow_run", run_commitment)],
        occurred_at,
        previous_receipt: None,
    })
}

fn role_satisfies(actual: &ApprovalRequirement, required: &ApprovalRequirement) -> bool {
    fn rank(role: &ApprovalRequirement) -> u8 {
        match role {
            ApprovalRequirement::None => 0,
            ApprovalRequirement::Processor => 1,
            ApprovalRequirement::Underwriter => 2,
            ApprovalRequirement::SeniorUnderwriter => 3,
            ApprovalRequirement::Compliance => 3,
            ApprovalRequirement::DualControl => 4,
        }
    }
    match required {
        ApprovalRequirement::Compliance => matches!(actual, ApprovalRequirement::Compliance),
        ApprovalRequirement::DualControl => matches!(actual, ApprovalRequirement::DualControl),
        _ => rank(actual) >= rank(required),
    }
}

fn timeline_event(
    sequence: u64,
    kind: &str,
    actor: &str,
    title: &str,
    detail: &str,
    status: WorkStatus,
    evidence_count: u32,
) -> TimelineEvent {
    let receipt_input = format!("{sequence}|{kind}|{actor}|{title}|{detail}|{evidence_count}");
    let receipt = Sha256::digest(receipt_input.as_bytes());
    let receipt_short = receipt[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    TimelineEvent {
        sequence,
        occurred_at: Utc::now().to_rfc3339(),
        kind: kind.into(),
        actor: actor.into(),
        title: title.into(),
        safe_detail: detail.into(),
        status,
        evidence_ids: vec![],
        receipt_sha256_short: format!("{receipt_short}…"),
    }
}

struct ScriptedAgent {
    kind: AgentKind,
    delay_ms: u64,
    summary: &'static str,
    approval: ApprovalRequirement,
}

#[async_trait]
impl Agent for ScriptedAgent {
    fn kind(&self) -> AgentKind {
        self.kind.clone()
    }

    async fn execute(&self, _task: AgentTask) -> Result<AgentOutcome, AgentError> {
        tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
        Ok(AgentOutcome {
            summary: self.summary.into(),
            evidence: vec![EvidenceRef {
                id: format!("ev_replay_{:?}", self.kind),
                sha256: apta_domain::Sha256Commitment::from_bytes(
                    format!("synthetic-replay-evidence:{:?}", self.kind).as_bytes(),
                )
                .as_str()
                .trim_start_matches("sha256:")
                .into(),
                source_kind: "synthetic_demo".into(),
                version: 1,
            }],
            findings: vec![],
            confidence_basis_points: 9_850,
            requested_approval: self.approval.clone(),
        })
    }
}

fn scripted_agents() -> Vec<Arc<dyn Agent>> {
    vec![
        scripted(
            AgentKind::IdentityAndFraud,
            24,
            "Identity, consent, OFAC, and fraud controls passed.",
            ApprovalRequirement::None,
        ),
        scripted(
            AgentKind::DocumentIntelligence,
            46,
            "Eight documents and 37 typed fields were reconciled to evidence locations.",
            ApprovalRequirement::None,
        ),
        scripted(
            AgentKind::IncomeAndEmployment,
            58,
            "Base income is supported; variable-income treatment remains a human-review item.",
            ApprovalRequirement::Underwriter,
        ),
        scripted(
            AgentKind::AssetsAndLiabilities,
            41,
            "Funds to close, reserves, liabilities, and the sourced deposit reconcile.",
            ApprovalRequirement::None,
        ),
        scripted(
            AgentKind::Credit,
            33,
            "Credit response is current and liabilities reconcile to the URLA snapshot.",
            ApprovalRequirement::None,
        ),
        scripted(
            AgentKind::Collateral,
            64,
            "Appraisal, title, flood, and insurance findings are linked; collateral review remains open.",
            ApprovalRequirement::Underwriter,
        ),
        scripted(
            AgentKind::ProductEligibility,
            18,
            "Product and bank-overlay rules pass subject to collateral review and current DU findings.",
            ApprovalRequirement::None,
        ),
        scripted(
            AgentKind::Compliance,
            16,
            "TRID and valuation clocks pass; no prohibited decision features entered the data grant.",
            ApprovalRequirement::None,
        ),
    ]
}

fn scripted(
    kind: AgentKind,
    delay_ms: u64,
    summary: &'static str,
    approval: ApprovalRequirement,
) -> Arc<dyn Agent> {
    Arc::new(ScriptedAgent {
        kind,
        delay_ms,
        summary,
        approval,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use apta_domain::{
        AgentKind, ApplicationId, ApprovalAction, ApprovalCommand, ApprovalRequirement,
        ApprovalStatus, Disposition, ReceiptFailurePolicy, ReceiptStatus, WorkflowStage,
    };
    use apta_storage::{CaseRepository, MemoryCaseRepository};

    use super::{
        ApprovalContext, LoanEngine, MockReceiptProvider, RedactedTraceEvent, TraceActor,
        TraceKind, TraceOutcome, required_approval,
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

    #[tokio::test]
    async fn runs_constellation_and_enforces_human_gate() {
        let repository = Arc::new(MemoryCaseRepository::seeded());
        let engine = LoanEngine::new(repository.clone());
        let result = engine
            .run_workflow("app_demo_001")
            .await
            .expect("run workflow");
        assert!(result.emitted_events >= 9);
        assert!(result.application.approvals.iter().any(|approval| {
            matches!(approval.status, ApprovalStatus::Pending)
                && approval.decision_version == result.application.decision.decision_version
        }));
        assert_eq!(result.receipt.status, ReceiptStatus::Issued);
        assert!(
            result
                .receipt
                .verification
                .as_ref()
                .is_some_and(|verification| verification.verified)
        );
        let persisted = repository
            .receipt_record(&result.receipt.request.request_id)
            .await
            .expect("load receipt")
            .expect("persisted receipt");
        assert_eq!(persisted, result.receipt);
    }

    #[tokio::test]
    async fn replay_continues_with_an_explicit_failed_receipt_for_reconciliation() {
        let repository = Arc::new(MemoryCaseRepository::seeded());
        let engine = LoanEngine::with_receipt_provider(
            repository.clone(),
            Arc::new(MockReceiptProvider::unavailable()),
        );
        let result = engine
            .run_workflow("app_demo_001")
            .await
            .expect("commit-then-reconcile keeps the low-risk replay available");
        assert_eq!(result.receipt.status, ReceiptStatus::IssuanceFailed);
        assert_eq!(
            result.receipt.failure_policy,
            ReceiptFailurePolicy::CommitThenReconcile
        );
        assert_eq!(
            result.receipt.failure_code.as_deref(),
            Some("receipt_provider_unavailable")
        );
        assert_eq!(
            result.application.summary.stage,
            WorkflowStage::DecisionReview
        );
        let persisted = repository
            .receipt_record(&result.receipt.request.request_id)
            .await
            .expect("load receipt")
            .expect("failed receipt remains visible");
        assert_eq!(persisted.status, ReceiptStatus::IssuanceFailed);
    }

    #[tokio::test]
    async fn underwriter_can_authorize_but_not_skip_the_gate() {
        let repository = Arc::new(MemoryCaseRepository::seeded());
        let engine = LoanEngine::new(repository);
        let case = engine.application("app_demo_001").await.expect("load case");
        let approval = case.approvals[0].clone();
        let updated = engine
            .decide_approval(
                "app_demo_001",
                ApprovalCommand {
                    approval_id: approval.id,
                    action: ApprovalAction::Approve,
                    reviewer_id: "uw_442".into(),
                    reviewer_name: "Robert Ellis".into(),
                    reviewer_role: ApprovalRequirement::Underwriter,
                    comment: "Reviewed current DU findings and all referenced evidence.".into(),
                    expected_decision_version: case.decision.decision_version,
                },
            )
            .await
            .expect("authorize");
        assert!(updated.decision.signed);
        assert_eq!(updated.summary.stage, WorkflowStage::ConditionalApproval);
    }
}
