use apta_domain::{
    APPLICATION_SUBMITTED_ACTION, APPLICATION_SUBMITTED_EVENT_TYPE, ApplicationSubmittedV1,
    AuthoritySnapshot, CommitmentRef, DataClassification, DomainEventEnvelope, EvidenceRef,
    PreparedApplicationSubmission, ReceiptFailurePolicy, ReceiptHandling, ReceiptRecord,
    ReceiptRequest, ReceiptStatus, ReceiptSubject, SubmissionCommitOutcome, SubmissionStatusView,
    SubmissionWorkspaceView, SubmitApplicationCommand, VerificationResult, VerificationStatus,
    canonical_commitment, canonical_evidence_commitment,
};
use chrono::{Duration, Utc};

use super::{LoanEngine, OrchestratorError};

impl LoanEngine {
    pub async fn submission_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<SubmissionWorkspaceView, OrchestratorError> {
        Ok(self
            .repository
            .submission_workspace(application_id, principal_id)
            .await?)
    }

    pub async fn submit_application(
        &self,
        command: SubmitApplicationCommand,
    ) -> Result<SubmissionStatusView, OrchestratorError> {
        let command_commitment = canonical_commitment(&command.commitment_material())?;
        let workspace = self
            .repository
            .submission_workspace(&command.application_id, &command.principal_id)
            .await?;

        if let Some(status) = self
            .repository
            .submission_by_idempotency(
                APPLICATION_SUBMITTED_ACTION,
                &command.idempotency_key,
                &command_commitment,
            )
            .await?
        {
            return Ok(status);
        }

        workspace.application.validate_for_submission(
            &workspace.actor,
            command.consent_attestation,
            command.submitted_at,
        )?;
        let prepared = prepare_submission(
            workspace,
            command,
            command_commitment,
            self.receipt_provider.provider_code(),
        )?;
        let outcome = self
            .repository
            .commit_application_submission(&prepared)
            .await?;
        let submission_id = match outcome {
            SubmissionCommitOutcome::Committed { submission_id } => submission_id,
            SubmissionCommitOutcome::Duplicate { submission_id } => {
                let mut status = self.repository.submission_status(&submission_id).await?;
                status.idempotent_replay = true;
                return Ok(status);
            }
        };

        let mut receipt_record = prepared.receipt;
        match self
            .receipt_provider
            .issue_receipt(&receipt_record.request)
            .await
        {
            Ok(receipt) => {
                let verification = self
                    .receipt_provider
                    .verify_receipt(&receipt)
                    .await
                    .unwrap_or_else(|error| VerificationResult {
                        receipt_id: receipt.receipt_id.clone(),
                        provider: self.receipt_provider.provider_code().into(),
                        status: VerificationStatus::ProviderUnavailable,
                        verified: false,
                        checked_at: Utc::now(),
                        failure_codes: vec![error.safe_code().into()],
                    });
                receipt_record.mark_issued(receipt, verification)?;
            }
            Err(error) => {
                receipt_record.mark_issuance_failed(error.safe_code(), Utc::now())?;
            }
        }
        self.repository
            .upsert_receipt_record(receipt_record)
            .await?;
        self.repository
            .submission_status(&submission_id)
            .await
            .map_err(Into::into)
    }

    pub async fn reconcile_submission_receipt(
        &self,
        submission_id: &str,
        principal_id: &str,
    ) -> Result<SubmissionStatusView, OrchestratorError> {
        let status = self.repository.submission_status(submission_id).await?;
        let workspace = self
            .repository
            .submission_workspace(&status.application_id, principal_id)
            .await?;
        if !workspace.actor.can_reconcile_receipt {
            return Err(OrchestratorError::ReceiptReconciliationForbidden);
        }
        if matches!(
            status.receipt.status,
            ReceiptStatus::Issued | ReceiptStatus::Reconciled
        ) {
            return Ok(status);
        }
        if !matches!(
            status.receipt.status,
            ReceiptStatus::Pending
                | ReceiptStatus::IssuanceFailed
                | ReceiptStatus::VerificationFailed
        ) {
            return Err(OrchestratorError::ReceiptNotReconciliable(
                status.receipt.status,
            ));
        }

        let mut receipt_record = status.receipt;
        let receipt = self
            .receipt_provider
            .issue_receipt(&receipt_record.request)
            .await
            .map_err(|error| {
                apta_storage::StorageError::SubmissionIntegrity(format!(
                    "receipt reconciliation failed: {}",
                    error.safe_code()
                ))
            })?;
        let verification = self
            .receipt_provider
            .verify_receipt(&receipt)
            .await
            .map_err(|error| {
                apta_storage::StorageError::SubmissionIntegrity(format!(
                    "receipt verification failed: {}",
                    error.safe_code()
                ))
            })?;
        if receipt_record.status == ReceiptStatus::Pending {
            receipt_record.mark_issued(receipt, verification)?;
        } else {
            receipt_record.mark_reconciled(receipt, verification)?;
        }
        self.repository
            .upsert_receipt_record(receipt_record)
            .await?;
        self.repository
            .submission_status(submission_id)
            .await
            .map_err(Into::into)
    }
}

fn prepare_submission(
    workspace: SubmissionWorkspaceView,
    command: SubmitApplicationCommand,
    command_commitment: apta_domain::Sha256Commitment,
    receipt_provider_code: &str,
) -> Result<PreparedApplicationSubmission, OrchestratorError> {
    let submission_version = workspace.application.latest_submission_version + 1;
    let submission_id = format!(
        "submission:{}:v{submission_version}",
        workspace.application.application_id
    );
    let snapshot = workspace
        .application
        .immutable_snapshot(submission_id.clone(), command.submitted_at);
    let snapshot_commitment = canonical_commitment(&snapshot)?;
    let mut evidence_refs = snapshot
        .documents
        .iter()
        .map(|document| document.evidence_ref())
        .collect::<Vec<_>>();
    evidence_refs.push(EvidenceRef {
        id: format!(
            "application:{}:v{}",
            snapshot.application_id, snapshot.submission_version
        ),
        sha256: snapshot_commitment
            .as_str()
            .trim_start_matches("sha256:")
            .into(),
        source_kind: "application_snapshot".into(),
        version: snapshot.submission_version,
    });
    let evidence_commitment = canonical_evidence_commitment(&evidence_refs)?;
    let evidence_manifest_id = format!(
        "manifest:{}:submission:v{}",
        snapshot.application_id, snapshot.submission_version
    );
    let workflow_id = format!(
        "workflow:{}:submission:v{}",
        snapshot.application_id, snapshot.submission_version
    );
    let workflow_step_id = format!(
        "step:{}:intake-validation:v{}",
        snapshot.application_id, snapshot.submission_version
    );
    let event_id = format!(
        "event:{}:submitted:v{}",
        snapshot.application_id, snapshot.submission_version
    );
    let outbox_id = format!(
        "outbox:{}:submitted:v{}",
        snapshot.application_id, snapshot.submission_version
    );
    let authority = AuthoritySnapshot {
        authority_snapshot_id: format!(
            "authority:{}:submission:v{}",
            snapshot.application_id, snapshot.submission_version
        ),
        principal: workspace.actor.principal.clone(),
        action: APPLICATION_SUBMITTED_ACTION.into(),
        resource_type: "mortgage_application".into(),
        resource_id: snapshot.application_id.clone(),
        permissions: vec!["application.submit".into()],
        delegated_by: None,
        assurance_level: workspace.actor.assurance_level,
        authority_version: "apta-local-authz-2026.1".into(),
        resolved_at: command.submitted_at,
        expires_at: Some(command.submitted_at + Duration::minutes(5)),
    };
    let payload = ApplicationSubmittedV1 {
        application_id: snapshot.application_id.clone(),
        submission_id: submission_id.clone(),
        submission_version: snapshot.submission_version,
        aggregate_version: snapshot.aggregate_version,
        evidence_manifest_id: evidence_manifest_id.clone(),
        evidence_commitment: evidence_commitment.clone(),
        completed_sections: snapshot
            .sections
            .iter()
            .map(|section| section.section.code().into())
            .collect(),
        committed_document_count: snapshot.documents.len() as u32,
    };
    let event = DomainEventEnvelope {
        event_id,
        event_type: APPLICATION_SUBMITTED_EVENT_TYPE.into(),
        occurred_at: command.submitted_at,
        recorded_at: command.submitted_at,
        tenant_id: "apta-local-synthetic".into(),
        product: "mortgage_origination".into(),
        aggregate_type: "mortgage_application".into(),
        aggregate_id: snapshot.application_id.clone(),
        aggregate_version: snapshot.aggregate_version,
        correlation_id: command.correlation_id.clone(),
        causation_id: command.idempotency_key.clone(),
        workflow_instance_id: workflow_id.clone(),
        principal: workspace.actor.principal.clone(),
        authority_snapshot_id: authority.authority_snapshot_id.clone(),
        data_classification: "restricted".into(),
        payload,
        evidence_refs: evidence_refs.clone(),
        policy_refs: vec![
            "apta-submission-policy-2026.1".into(),
            snapshot.permissible_purpose.policy_version.clone(),
        ],
        model_refs: Vec::new(),
        receipt_status: ReceiptStatus::Pending,
    };
    let event_commitment = canonical_commitment(&event)?;
    let receipt_request = ReceiptRequest {
        request_id: format!("receipt-request:{submission_id}"),
        receipt_version: "1".into(),
        idempotency_key: format!("receipt:{submission_id}"),
        correlation_id: command.correlation_id.clone(),
        subject: ReceiptSubject {
            action: APPLICATION_SUBMITTED_ACTION.into(),
            resource_type: "mortgage_application".into(),
            resource_id: snapshot.application_id.clone(),
        },
        principal: workspace.actor.principal,
        authority: authority.clone(),
        data_classification: DataClassification::Restricted,
        evidence_refs: evidence_refs.clone(),
        evidence_commitment: evidence_commitment.clone(),
        input_commitments: vec![
            CommitmentRef::new("submission_command", command_commitment.clone()),
            CommitmentRef::new("application_snapshot", snapshot_commitment.clone()),
            CommitmentRef::new("evidence_set", evidence_commitment.clone()),
        ],
        output_commitments: vec![CommitmentRef::new(
            "application_submitted_event",
            event_commitment.clone(),
        )],
        occurred_at: command.submitted_at,
        previous_receipt: None,
    };
    let receipt = ReceiptRecord::pending(
        snapshot.application_id.clone(),
        receipt_provider_code,
        ReceiptHandling::Asynchronous,
        ReceiptFailurePolicy::CommitThenReconcile,
        receipt_request,
    )?;
    Ok(PreparedApplicationSubmission {
        command,
        command_commitment,
        authority,
        snapshot,
        snapshot_commitment,
        evidence_manifest_id,
        evidence_refs,
        evidence_commitment,
        event,
        event_commitment,
        outbox_id,
        workflow_id,
        workflow_step_id,
        receipt,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use apta_domain::{
        ReceiptStatus, SectionCompletionStatus, SubmissionValidationError, SubmitApplicationCommand,
    };
    use apta_storage::{MemoryCaseRepository, synthetic_submission_draft};
    use chrono::{TimeZone, Utc};

    use super::*;
    use crate::MockReceiptProvider;

    fn command(idempotency_key: &str) -> SubmitApplicationCommand {
        SubmitApplicationCommand {
            application_id: "app_submit_001".into(),
            principal_id: "borrower_app_submit_001".into(),
            expected_version: 1,
            idempotency_key: idempotency_key.into(),
            correlation_id: format!("correlation:{idempotency_key}"),
            consent_attestation: true,
            submitted_at: Utc
                .with_ymd_and_hms(2026, 8, 9, 20, 0, 0)
                .single()
                .expect("fixed time"),
        }
    }

    #[tokio::test]
    async fn successful_submission_issues_receipt_and_duplicate_is_replayed() {
        let repository = Arc::new(MemoryCaseRepository::seeded());
        let engine = LoanEngine::new(repository);
        let first = engine
            .submit_application(command("submit-idempotency-001"))
            .await
            .expect("submit");
        assert_eq!(first.receipt.status, ReceiptStatus::Issued);
        assert!(!first.idempotent_replay);
        let duplicate = engine
            .submit_application(command("submit-idempotency-001"))
            .await
            .expect("duplicate");
        assert_eq!(duplicate.submission_id, first.submission_id);
        assert!(duplicate.idempotent_replay);
        assert_eq!(duplicate.receipt.status, ReceiptStatus::Issued);
    }

    #[tokio::test]
    async fn submission_rejects_missing_consent_unauthorized_actor_and_stale_version() {
        let mut missing = synthetic_submission_draft();
        missing.consents.pop();
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::with_submission_draft(
            missing,
        )));
        assert!(matches!(
            engine.submit_application(command("missing-consent")).await,
            Err(OrchestratorError::SubmissionValidation(
                SubmissionValidationError::MissingConsents(_)
            ))
        ));

        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::seeded()));
        let mut unauthorized = command("unauthorized");
        unauthorized.principal_id = "not_the_borrower".into();
        assert!(matches!(
            engine.submit_application(unauthorized).await,
            Err(OrchestratorError::Storage(
                apta_storage::StorageError::SubmissionUnauthorized(_)
            ))
        ));
        let mut stale = command("stale-version");
        stale.expected_version = 99;
        assert!(matches!(
            engine.submit_application(stale).await,
            Err(OrchestratorError::Storage(
                apta_storage::StorageError::SubmissionVersionConflict { .. }
            ))
        ));
    }

    #[tokio::test]
    async fn receipt_failure_is_visible_and_operator_can_reconcile() {
        let provider = Arc::new(MockReceiptProvider::unavailable());
        let engine = LoanEngine::with_receipt_provider(
            Arc::new(MemoryCaseRepository::seeded()),
            provider.clone(),
        );
        let failed = engine
            .submit_application(command("receipt-failure"))
            .await
            .expect("business commit continues");
        assert_eq!(failed.receipt.status, ReceiptStatus::IssuanceFailed);
        provider.set_issuance_available(true);
        let reconciled = engine
            .reconcile_submission_receipt(&failed.submission_id, "maya_chen")
            .await
            .expect("reconcile");
        assert_eq!(reconciled.receipt.status, ReceiptStatus::Reconciled);
        assert!(
            reconciled
                .receipt
                .verification
                .is_some_and(|verification| verification.verified)
        );
    }

    #[test]
    fn correction_model_is_versioned_not_mutable() {
        let draft = synthetic_submission_draft();
        assert!(
            draft
                .sections
                .iter()
                .all(|section| { matches!(section.status, SectionCompletionStatus::Complete) })
        );
        assert_eq!(draft.latest_submission_version, 0);
    }
}
