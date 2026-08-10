use std::collections::BTreeMap;

use apta_domain::{
    APPLICATION_SUBMITTED_ACTION, OutboxStatus, PermissiblePurposeRecord, PermissiblePurposeStatus,
    PreparedApplicationSubmission, PrincipalRef, PrincipalType, ReceiptRecord,
    SectionCompletionStatus, SubmissionActor, SubmissionBorrower, SubmissionCommitOutcome,
    SubmissionConsent, SubmissionConsentKind, SubmissionConsentStatus, SubmissionDocument,
    SubmissionDraft, SubmissionFinancialSummary, SubmissionLoanTerms, SubmissionProperty,
    SubmissionSectionKind, SubmissionSectionStatus, SubmissionStage, SubmissionStatusView,
    SubmissionWorkspaceView,
};
use async_trait::async_trait;
use chrono::{Duration, TimeZone, Utc};
use serde_json::Value;
use sqlx::Row;

use super::{
    MemoryCaseRepository, PostgresCaseRepository, StorageError, receipt_failure_policy_label,
    receipt_handling_label, receipt_status_label,
};

#[async_trait]
pub trait SubmissionRepository: Send + Sync {
    async fn submission_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<SubmissionWorkspaceView, StorageError>;

    async fn submission_by_idempotency(
        &self,
        action: &str,
        idempotency_key: &str,
        command_commitment: &apta_domain::Sha256Commitment,
    ) -> Result<Option<SubmissionStatusView>, StorageError>;

    async fn commit_application_submission(
        &self,
        prepared: &PreparedApplicationSubmission,
    ) -> Result<SubmissionCommitOutcome, StorageError>;

    async fn submission_status(
        &self,
        submission_id: &str,
    ) -> Result<SubmissionStatusView, StorageError>;
}

#[derive(Default)]
pub(crate) struct MemorySubmissionState {
    drafts: BTreeMap<String, SubmissionDraft>,
    statuses: BTreeMap<String, SubmissionStatusView>,
    idempotency: BTreeMap<String, (String, apta_domain::Sha256Commitment, String)>,
    immutable_snapshots: BTreeMap<String, Value>,
}

impl MemorySubmissionState {
    pub(crate) fn seeded() -> Self {
        Self::from_draft(synthetic_submission_draft())
    }

    pub(crate) fn from_draft(draft: SubmissionDraft) -> Self {
        let mut state = Self::default();
        state.drafts.insert(draft.application_id.clone(), draft);
        state
    }

    pub(crate) fn update_receipt(&mut self, receipt: &ReceiptRecord) {
        if let Some(status) = self
            .statuses
            .values_mut()
            .find(|status| status.receipt.request.request_id == receipt.request.request_id)
        {
            status.receipt = receipt.clone();
        }
    }
}

fn memory_actor(draft: &SubmissionDraft, principal_id: &str) -> SubmissionActor {
    if principal_id == draft.borrower.applicant_id {
        SubmissionActor {
            principal: PrincipalRef::new(PrincipalType::Human, principal_id)
                .expect("synthetic borrower principal is safe"),
            roles: vec!["borrower".into()],
            assurance_level: "local_synthetic_session".into(),
            can_view: true,
            can_submit: true,
            can_reconcile_receipt: false,
        }
    } else if principal_id == "maya_chen" {
        SubmissionActor {
            principal: PrincipalRef::new(PrincipalType::Human, principal_id)
                .expect("synthetic operator principal is safe"),
            roles: vec!["loan_officer".into()],
            assurance_level: "local_synthetic_workforce_session".into(),
            can_view: true,
            can_submit: false,
            can_reconcile_receipt: true,
        }
    } else if principal_id == "apta_service" {
        SubmissionActor {
            principal: PrincipalRef::new(PrincipalType::Service, principal_id)
                .expect("synthetic service principal is safe"),
            roles: vec!["system_service".into()],
            assurance_level: "local_synthetic_service_identity".into(),
            can_view: true,
            can_submit: false,
            can_reconcile_receipt: true,
        }
    } else {
        SubmissionActor {
            principal: PrincipalRef::new(PrincipalType::Human, principal_id).unwrap_or_else(|_| {
                PrincipalRef {
                    principal_type: PrincipalType::Human,
                    id: "unauthorized_principal".into(),
                }
            }),
            roles: Vec::new(),
            assurance_level: "unverified".into(),
            can_view: false,
            can_submit: false,
            can_reconcile_receipt: false,
        }
    }
}

#[async_trait]
impl SubmissionRepository for MemoryCaseRepository {
    async fn submission_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<SubmissionWorkspaceView, StorageError> {
        let state = self.submission_state.read().await;
        let draft = state
            .drafts
            .get(application_id)
            .cloned()
            .ok_or_else(|| StorageError::SubmissionNotFound(application_id.into()))?;
        let actor = memory_actor(&draft, principal_id);
        if !actor.can_view {
            return Err(StorageError::SubmissionUnauthorized(application_id.into()));
        }
        let latest_submission = state
            .statuses
            .values()
            .filter(|status| status.application_id == application_id)
            .max_by_key(|status| status.submission_version)
            .cloned();
        Ok(SubmissionWorkspaceView {
            actor,
            application: draft,
            latest_submission,
        })
    }

    async fn submission_by_idempotency(
        &self,
        action: &str,
        idempotency_key: &str,
        command_commitment: &apta_domain::Sha256Commitment,
    ) -> Result<Option<SubmissionStatusView>, StorageError> {
        let state = self.submission_state.read().await;
        let Some((stored_action, stored_commitment, submission_id)) =
            state.idempotency.get(idempotency_key)
        else {
            return Ok(None);
        };
        if stored_action != action || stored_commitment != command_commitment {
            return Err(StorageError::SubmissionIdempotencyConflict);
        }
        let mut status = state
            .statuses
            .get(submission_id)
            .cloned()
            .ok_or_else(|| StorageError::SubmissionIntegrity(submission_id.clone()))?;
        status.idempotent_replay = true;
        Ok(Some(status))
    }

    async fn commit_application_submission(
        &self,
        prepared: &PreparedApplicationSubmission,
    ) -> Result<SubmissionCommitOutcome, StorageError> {
        let mut state = self.submission_state.write().await;
        if let Some((action, commitment, submission_id)) =
            state.idempotency.get(&prepared.command.idempotency_key)
        {
            if action != APPLICATION_SUBMITTED_ACTION || commitment != &prepared.command_commitment
            {
                return Err(StorageError::SubmissionIdempotencyConflict);
            }
            return Ok(SubmissionCommitOutcome::Duplicate {
                submission_id: submission_id.clone(),
            });
        }

        let draft = state
            .drafts
            .get_mut(&prepared.command.application_id)
            .ok_or_else(|| {
                StorageError::SubmissionNotFound(prepared.command.application_id.clone())
            })?;
        if draft.aggregate_version != prepared.command.expected_version {
            return Err(StorageError::SubmissionVersionConflict {
                expected: prepared.command.expected_version,
                current: draft.aggregate_version,
            });
        }
        if !draft.stage.can_submit() {
            return Err(StorageError::SubmissionStateConflict(format!(
                "{:?}",
                draft.stage
            )));
        }
        if draft.borrower.applicant_id != prepared.command.principal_id {
            return Err(StorageError::SubmissionUnauthorized(
                prepared.command.application_id.clone(),
            ));
        }

        draft.stage = SubmissionStage::Submitted;
        draft.aggregate_version = prepared.snapshot.aggregate_version;
        draft.latest_submission_version = prepared.snapshot.submission_version;
        draft.updated_at = prepared.snapshot.submitted_at;

        let status = status_from_prepared(prepared, false);
        let submission_id = prepared.snapshot.submission_id.clone();
        state.immutable_snapshots.insert(
            submission_id.clone(),
            serde_json::to_value(&prepared.snapshot)?,
        );
        state.statuses.insert(submission_id.clone(), status.clone());
        state.idempotency.insert(
            prepared.command.idempotency_key.clone(),
            (
                APPLICATION_SUBMITTED_ACTION.into(),
                prepared.command_commitment.clone(),
                submission_id.clone(),
            ),
        );
        drop(state);
        self.receipts.write().await.insert(
            prepared.receipt.request.request_id.clone(),
            prepared.receipt.clone(),
        );
        Ok(SubmissionCommitOutcome::Committed { submission_id })
    }

    async fn submission_status(
        &self,
        submission_id: &str,
    ) -> Result<SubmissionStatusView, StorageError> {
        self.submission_state
            .read()
            .await
            .statuses
            .get(submission_id)
            .cloned()
            .ok_or_else(|| StorageError::SubmissionNotFound(submission_id.into()))
    }
}

#[async_trait]
impl SubmissionRepository for PostgresCaseRepository {
    async fn submission_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<SubmissionWorkspaceView, StorageError> {
        let actor = self.resolve_actor(application_id, principal_id).await?;
        if !actor.can_view {
            return Err(StorageError::SubmissionUnauthorized(application_id.into()));
        }
        let application = self.load_submission_draft(application_id).await?;
        let latest_submission = self.latest_submission_status(application_id).await?;
        Ok(SubmissionWorkspaceView {
            actor,
            application,
            latest_submission,
        })
    }

    async fn submission_by_idempotency(
        &self,
        action: &str,
        idempotency_key: &str,
        command_commitment: &apta_domain::Sha256Commitment,
    ) -> Result<Option<SubmissionStatusView>, StorageError> {
        let Some(row) = sqlx::query(
            "SELECT action, command_commitment_sha256, application_version_id \
             FROM apta_core.command_idempotency WHERE idempotency_key = $1",
        )
        .bind(idempotency_key)
        .fetch_optional(&self.pool)
        .await?
        else {
            return Ok(None);
        };
        let stored_action: String = row.try_get("action")?;
        let stored_commitment: String = row.try_get("command_commitment_sha256")?;
        if stored_action != action || stored_commitment != command_commitment.as_str() {
            return Err(StorageError::SubmissionIdempotencyConflict);
        }
        let submission_id: Option<String> = row.try_get("application_version_id")?;
        let Some(submission_id) = submission_id else {
            return Err(StorageError::SubmissionIntegrity(
                "idempotent command is still incomplete".into(),
            ));
        };
        let mut status = self.submission_status(&submission_id).await?;
        status.idempotent_replay = true;
        Ok(Some(status))
    }

    async fn commit_application_submission(
        &self,
        prepared: &PreparedApplicationSubmission,
    ) -> Result<SubmissionCommitOutcome, StorageError> {
        let mut transaction = self.pool.begin().await?;
        let idempotency_insert = sqlx::query(
            "INSERT INTO apta_core.command_idempotency \
             (idempotency_key, action, application_id, principal_id, \
              command_commitment_sha256, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
        )
        .bind(&prepared.command.idempotency_key)
        .bind(APPLICATION_SUBMITTED_ACTION)
        .bind(&prepared.command.application_id)
        .bind(&prepared.command.principal_id)
        .bind(prepared.command_commitment.as_str())
        .bind(prepared.snapshot.submitted_at)
        .execute(&mut *transaction)
        .await?;

        if idempotency_insert.rows_affected() == 0 {
            let row = sqlx::query(
                "SELECT action, command_commitment_sha256, application_version_id \
                 FROM apta_core.command_idempotency WHERE idempotency_key = $1",
            )
            .bind(&prepared.command.idempotency_key)
            .fetch_one(&mut *transaction)
            .await?;
            let action: String = row.try_get("action")?;
            let commitment: String = row.try_get("command_commitment_sha256")?;
            if action != APPLICATION_SUBMITTED_ACTION
                || commitment != prepared.command_commitment.as_str()
            {
                return Err(StorageError::SubmissionIdempotencyConflict);
            }
            let submission_id: Option<String> = row.try_get("application_version_id")?;
            transaction.rollback().await?;
            return submission_id
                .map(|submission_id| SubmissionCommitOutcome::Duplicate { submission_id })
                .ok_or_else(|| {
                    StorageError::SubmissionIntegrity(
                        "idempotent submission is still in progress".into(),
                    )
                });
        }

        let app_row = sqlx::query(
            "SELECT aggregate_version, workflow_stage FROM apta_core.applications \
             WHERE application_id = $1 FOR UPDATE",
        )
        .bind(&prepared.command.application_id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or_else(|| StorageError::SubmissionNotFound(prepared.command.application_id.clone()))?;
        let current_version: i64 = app_row.try_get("aggregate_version")?;
        if current_version as u64 != prepared.command.expected_version {
            return Err(StorageError::SubmissionVersionConflict {
                expected: prepared.command.expected_version,
                current: current_version as u64,
            });
        }
        let stage: String = app_row.try_get("workflow_stage")?;
        if !matches!(stage.as_str(), "draft" | "application_in_progress") {
            return Err(StorageError::SubmissionStateConflict(stage));
        }
        let owns_application: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM apta_core.application_parties \
             WHERE application_id = $1 AND applicant_id = $2 \
             AND party_role = 'primary_borrower')",
        )
        .bind(&prepared.command.application_id)
        .bind(&prepared.command.principal_id)
        .fetch_one(&mut *transaction)
        .await?;
        if !owns_application {
            return Err(StorageError::SubmissionUnauthorized(
                prepared.command.application_id.clone(),
            ));
        }

        let evidence_hex = strip_sha256(prepared.evidence_commitment.as_str())?;
        sqlx::query(
            "INSERT INTO apta_evidence.evidence_manifests \
             (manifest_id, application_id, manifest_version, manifest_sha256, item_count, \
              created_by, created_at, frozen) VALUES ($1, $2, $3, $4, $5, $6, $7, FALSE)",
        )
        .bind(&prepared.evidence_manifest_id)
        .bind(&prepared.command.application_id)
        .bind(prepared.snapshot.submission_version as i32)
        .bind(evidence_hex)
        .bind(prepared.evidence_refs.len() as i32)
        .bind(&prepared.command.principal_id)
        .bind(prepared.snapshot.submitted_at)
        .execute(&mut *transaction)
        .await?;

        for (index, evidence) in prepared.evidence_refs.iter().enumerate() {
            sqlx::query(
                "INSERT INTO apta_evidence.evidence_items \
                 (evidence_id, manifest_id, application_id, evidence_type, source_system, \
                  source_reference, observed_value_masked, normalized_value, confidence_bps, \
                  content_sha256, collected_at, status) \
                 VALUES ($1, $2, $3, $4, 'apta-submission', $5, '[committed; value withheld]', \
                         NULL, 10000, $6, $7, 'accepted')",
            )
            .bind(format!(
                "submission-evidence:{}:{index}",
                prepared.snapshot.submission_id
            ))
            .bind(&prepared.evidence_manifest_id)
            .bind(&prepared.command.application_id)
            .bind(&evidence.source_kind)
            .bind(&evidence.id)
            .bind(&evidence.sha256)
            .bind(prepared.snapshot.submitted_at)
            .execute(&mut *transaction)
            .await?;
        }

        sqlx::query(
            "UPDATE apta_evidence.evidence_manifests SET frozen = TRUE \
             WHERE manifest_id = $1 AND frozen = FALSE",
        )
        .bind(&prepared.evidence_manifest_id)
        .execute(&mut *transaction)
        .await?;

        let snapshot_value = serde_json::to_value(&prepared.snapshot)?;
        sqlx::query(
            "INSERT INTO apta_core.application_versions \
             (application_version_id, application_id, submission_version, aggregate_version, \
              version_kind, supersedes_version_id, snapshot_schema, snapshot_sha256, \
              evidence_manifest_id, evidence_commitment_sha256, snapshot, \
              created_by_principal_type, created_by_principal_id, created_at) \
             VALUES ($1, $2, $3, $4, 'submitted_snapshot', NULL, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(&prepared.snapshot.submission_id)
        .bind(&prepared.command.application_id)
        .bind(prepared.snapshot.submission_version as i32)
        .bind(prepared.snapshot.aggregate_version as i64)
        .bind(&prepared.snapshot.snapshot_schema)
        .bind(prepared.snapshot_commitment.as_str())
        .bind(&prepared.evidence_manifest_id)
        .bind(prepared.evidence_commitment.as_str())
        .bind(snapshot_value)
        .bind(principal_type_label(&prepared.authority.principal.principal_type))
        .bind(&prepared.authority.principal.id)
        .bind(prepared.snapshot.submitted_at)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "UPDATE apta_core.applications SET workflow_stage = 'submitted', \
             stage_entered_at = $2, submitted_at = $2, aggregate_version = $3, \
             latest_submission_version = $4, updated_at = $2 WHERE application_id = $1",
        )
        .bind(&prepared.command.application_id)
        .bind(prepared.snapshot.submitted_at)
        .bind(prepared.snapshot.aggregate_version as i64)
        .bind(prepared.snapshot.submission_version as i32)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "INSERT INTO apta_agent.workflow_instances \
             (workflow_id, application_id, workflow_definition, workflow_version, workflow_status, \
              current_step, correlation_id, started_at, last_heartbeat_at, execution_mode) \
             VALUES ($1, $2, 'retail_mortgage_origination', '2026.1', 'queued', \
                     'intake_validation', $3, $4, $4, 'conventional')",
        )
        .bind(&prepared.workflow_id)
        .bind(&prepared.command.application_id)
        .bind(&prepared.command.correlation_id)
        .bind(prepared.snapshot.submitted_at)
        .execute(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO apta_agent.workflow_steps \
             (step_id, workflow_id, step_sequence, step_code, step_status, attempt_count) \
             VALUES ($1, $2, 1, 'intake_validation', 'queued', 0)",
        )
        .bind(&prepared.workflow_step_id)
        .bind(&prepared.workflow_id)
        .execute(&mut *transaction)
        .await?;

        let event_value = serde_json::to_value(&prepared.event)?;
        sqlx::query(
            "INSERT INTO apta_core.domain_events \
             (event_id, event_type, aggregate_type, aggregate_id, aggregate_version, \
              correlation_id, causation_id, workflow_instance_id, principal_type, principal_id, \
              authority_snapshot_id, data_classification, event_envelope, \
              event_commitment_sha256, receipt_status_at_commit, occurred_at, recorded_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, \
                     'pending', $15, $16)",
        )
        .bind(&prepared.event.event_id)
        .bind(&prepared.event.event_type)
        .bind(&prepared.event.aggregate_type)
        .bind(&prepared.event.aggregate_id)
        .bind(prepared.event.aggregate_version as i64)
        .bind(&prepared.event.correlation_id)
        .bind(&prepared.event.causation_id)
        .bind(&prepared.event.workflow_instance_id)
        .bind(principal_type_label(
            &prepared.event.principal.principal_type,
        ))
        .bind(&prepared.event.principal.id)
        .bind(&prepared.event.authority_snapshot_id)
        .bind(&prepared.event.data_classification)
        .bind(event_value.clone())
        .bind(prepared.event_commitment.as_str())
        .bind(prepared.event.occurred_at)
        .bind(prepared.event.recorded_at)
        .execute(&mut *transaction)
        .await?;

        insert_pending_receipt(&mut transaction, prepared).await?;

        sqlx::query(
            "INSERT INTO apta_core.outbox_events \
             (outbox_id, event_id, aggregate_id, event_type, event_envelope, receipt_request_id, \
              outbox_status, attempt_count, available_at, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, 'pending', 0, $7, $7, $7)",
        )
        .bind(&prepared.outbox_id)
        .bind(&prepared.event.event_id)
        .bind(&prepared.command.application_id)
        .bind(&prepared.event.event_type)
        .bind(event_value)
        .bind(&prepared.receipt.request.request_id)
        .bind(prepared.snapshot.submitted_at)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "UPDATE apta_core.command_idempotency SET application_version_id = $2, \
             completed_at = $3 WHERE idempotency_key = $1",
        )
        .bind(&prepared.command.idempotency_key)
        .bind(&prepared.snapshot.submission_id)
        .bind(prepared.snapshot.submitted_at)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;
        Ok(SubmissionCommitOutcome::Committed {
            submission_id: prepared.snapshot.submission_id.clone(),
        })
    }

    async fn submission_status(
        &self,
        submission_id: &str,
    ) -> Result<SubmissionStatusView, StorageError> {
        let row = sqlx::query(
            "SELECT v.application_version_id, v.application_id, v.submission_version, \
                    v.aggregate_version, v.created_at, v.snapshot_sha256, v.evidence_manifest_id, \
                    v.evidence_commitment_sha256, e.event_id, e.event_type, o.outbox_status, \
                    o.receipt_request_id \
             FROM apta_core.application_versions v \
             JOIN apta_core.domain_events e ON e.aggregate_id = v.application_id \
                  AND e.aggregate_version = v.aggregate_version \
             JOIN apta_core.outbox_events o ON o.event_id = e.event_id \
             WHERE v.application_version_id = $1",
        )
        .bind(submission_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::SubmissionNotFound(submission_id.into()))?;
        let request_id: String = row.try_get("receipt_request_id")?;
        let receipt = super::CaseRepository::receipt_record(self, &request_id)
            .await?
            .ok_or_else(|| StorageError::SubmissionIntegrity(request_id.clone()))?;
        Ok(SubmissionStatusView {
            submission_id: row.try_get("application_version_id")?,
            application_id: row.try_get("application_id")?,
            submission_version: row.try_get::<i32, _>("submission_version")? as u32,
            aggregate_version: row.try_get::<i64, _>("aggregate_version")? as u64,
            submitted_at: row.try_get("created_at")?,
            snapshot_commitment: apta_domain::Sha256Commitment::parse(
                row.try_get::<String, _>("snapshot_sha256")?,
            )
            .map_err(|error| StorageError::SubmissionIntegrity(error.to_string()))?,
            evidence_manifest_id: row.try_get("evidence_manifest_id")?,
            evidence_commitment: apta_domain::Sha256Commitment::parse(
                row.try_get::<String, _>("evidence_commitment_sha256")?,
            )
            .map_err(|error| StorageError::SubmissionIntegrity(error.to_string()))?,
            event_id: row.try_get("event_id")?,
            event_type: row.try_get("event_type")?,
            outbox_status: parse_outbox_status(row.try_get("outbox_status")?)?,
            receipt,
            idempotent_replay: false,
        })
    }
}

impl PostgresCaseRepository {
    async fn resolve_actor(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<SubmissionActor, StorageError> {
        let borrower: Option<String> = sqlx::query_scalar(
            "SELECT applicant_id FROM apta_core.application_parties \
             WHERE application_id = $1 AND party_role = 'primary_borrower'",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(borrower_id) = borrower else {
            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM apta_core.applications WHERE application_id = $1)",
            )
            .bind(application_id)
            .fetch_one(&self.pool)
            .await?;
            return if exists {
                Err(StorageError::SubmissionIntegrity(
                    "application has no primary borrower".into(),
                ))
            } else {
                Err(StorageError::SubmissionNotFound(application_id.into()))
            };
        };
        if principal_id == borrower_id {
            return Ok(memory_actor(
                &SubmissionDraft {
                    borrower: SubmissionBorrower {
                        applicant_id: borrower_id,
                        display_name: String::new(),
                        ssn_masked: String::new(),
                        email_masked: String::new(),
                        current_address: String::new(),
                    },
                    ..synthetic_submission_draft()
                },
                principal_id,
            ));
        }
        let staff =
            sqlx::query("SELECT role_code, active FROM apta_core.staff_users WHERE user_id = $1")
                .bind(principal_id)
                .fetch_optional(&self.pool)
                .await?;
        if let Some(staff) = staff {
            let active: bool = staff.try_get("active")?;
            let role: String = staff.try_get("role_code")?;
            let assigned: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM apta_core.applications \
                 WHERE application_id = $1 AND assigned_owner_id = $2)",
            )
            .bind(application_id)
            .bind(principal_id)
            .fetch_one(&self.pool)
            .await?;
            let can_view = active
                && (assigned
                    || matches!(
                        role.as_str(),
                        "compliance_officer" | "qc_analyst" | "system_service"
                    ));
            return Ok(SubmissionActor {
                principal: PrincipalRef::new(
                    if role == "system_service" {
                        PrincipalType::Service
                    } else {
                        PrincipalType::Human
                    },
                    principal_id,
                )
                .map_err(|error| StorageError::SubmissionIntegrity(error.to_string()))?,
                roles: vec![role],
                assurance_level: "local_synthetic_workforce_session".into(),
                can_view,
                can_submit: false,
                can_reconcile_receipt: can_view,
            });
        }
        Ok(memory_actor(&synthetic_submission_draft(), principal_id))
    }

    async fn latest_submission_status(
        &self,
        application_id: &str,
    ) -> Result<Option<SubmissionStatusView>, StorageError> {
        let submission_id: Option<String> = sqlx::query_scalar(
            "SELECT application_version_id FROM apta_core.application_versions \
             WHERE application_id = $1 ORDER BY submission_version DESC LIMIT 1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?;
        match submission_id {
            Some(id) => self.submission_status(&id).await.map(Some),
            None => Ok(None),
        }
    }

    async fn load_submission_draft(
        &self,
        application_id: &str,
    ) -> Result<SubmissionDraft, StorageError> {
        let row = sqlx::query(
            "SELECT a.application_id, a.loan_number, a.workflow_stage, a.aggregate_version, \
                    a.latest_submission_version, a.updated_at, a.loan_purpose, \
                    p.applicant_id, p.first_name, p.last_name, p.ssn_last4, p.email, \
                    ad.line1 AS borrower_line1, ad.city AS borrower_city, \
                    ad.state_code AS borrower_state, ad.postal_code AS borrower_postal, \
                    pr.property_id, pr.line1 AS property_line1, pr.city AS property_city, \
                    pr.state_code AS property_state, pr.postal_code AS property_postal, \
                    pr.county_name, pr.property_type, pr.occupancy_type, \
                    pr.contract_price_cents, l.loan_id, l.product_code, l.loan_amount_cents, \
                    l.down_payment_cents, l.term_months, l.amortization_type \
             FROM apta_core.applications a \
             JOIN apta_core.application_parties ap ON ap.application_id = a.application_id \
                  AND ap.party_role = 'primary_borrower' \
             JOIN apta_core.applicants p ON p.applicant_id = ap.applicant_id \
             LEFT JOIN apta_core.applicant_addresses ad ON ad.applicant_id = p.applicant_id \
                  AND ad.address_type = 'current' \
             JOIN apta_core.properties pr ON pr.application_id = a.application_id \
             JOIN apta_core.loan_requests l ON l.application_id = a.application_id \
             WHERE a.application_id = $1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::SubmissionNotFound(application_id.into()))?;

        let sections = sqlx::query(
            "SELECT section_code, completion_status, completed_at \
             FROM apta_core.application_section_status WHERE application_id = $1 \
             ORDER BY section_code",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(SubmissionSectionStatus {
                section: parse_section(row.try_get("section_code")?)?,
                status: parse_section_status(row.try_get("completion_status")?)?,
                completed_at: row.try_get("completed_at")?,
            })
        })
        .collect::<Result<Vec<_>, StorageError>>()?;

        let consents = sqlx::query(
            "SELECT consent_id, consent_type, consent_status, disclosure_version, \
                    granted_at, expires_at FROM apta_core.consents \
             WHERE application_id = $1 ORDER BY consent_type",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(SubmissionConsent {
                consent_id: row.try_get("consent_id")?,
                consent_type: parse_consent(row.try_get("consent_type")?)?,
                status: parse_consent_status(row.try_get("consent_status")?)?,
                disclosure_version: row.try_get("disclosure_version")?,
                granted_at: row.try_get("granted_at")?,
                expires_at: row.try_get("expires_at")?,
            })
        })
        .collect::<Result<Vec<_>, StorageError>>()?;

        let permissible_purpose = sqlx::query(
            "SELECT permissible_purpose_id, purpose_code, purpose_status, policy_version, \
                    granted_at, expires_at FROM apta_core.permissible_purpose_records \
             WHERE application_id = $1 ORDER BY granted_at DESC LIMIT 1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?
        .map(|row| {
            Ok::<PermissiblePurposeRecord, StorageError>(PermissiblePurposeRecord {
                permissible_purpose_id: row.try_get("permissible_purpose_id")?,
                purpose_code: row.try_get("purpose_code")?,
                status: parse_purpose_status(row.try_get("purpose_status")?)?,
                policy_version: row.try_get("policy_version")?,
                granted_at: row.try_get("granted_at")?,
                expires_at: row.try_get("expires_at")?,
            })
        })
        .transpose()?;

        let documents = sqlx::query(
            "SELECT d.document_id, d.document_type, d.document_status, d.classification, \
                    v.version, v.file_name, v.sha256 FROM apta_documents.documents d \
             JOIN LATERAL (SELECT version, file_name, sha256 \
                  FROM apta_documents.document_versions dv WHERE dv.document_id = d.document_id \
                  ORDER BY version DESC LIMIT 1) v ON TRUE \
             WHERE d.application_id = $1 ORDER BY d.document_type",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(SubmissionDocument {
                document_id: row.try_get("document_id")?,
                document_type: row.try_get("document_type")?,
                version: row.try_get::<i32, _>("version")? as u32,
                file_name: row.try_get("file_name")?,
                status: row.try_get("document_status")?,
                classification: row.try_get("classification")?,
                sha256: row.try_get::<String, _>("sha256")?.trim().into(),
            })
        })
        .collect::<Result<Vec<_>, StorageError>>()?;

        let counts = sqlx::query(
            "SELECT \
              (SELECT count(*) FROM apta_core.employment_records WHERE application_id = $1) AS employment_count, \
              (SELECT count(*) FROM apta_core.income_sources WHERE application_id = $1) AS income_count, \
              (SELECT count(*) FROM apta_core.asset_accounts WHERE application_id = $1) AS asset_count, \
              (SELECT count(*) FROM apta_core.liabilities WHERE application_id = $1) AS liability_count",
        )
        .bind(application_id)
        .fetch_one(&self.pool)
        .await?;

        let email: String = row.try_get("email")?;
        Ok(SubmissionDraft {
            application_id: row.try_get("application_id")?,
            loan_number: row.try_get("loan_number")?,
            stage: parse_stage(row.try_get("workflow_stage")?)?,
            aggregate_version: row.try_get::<i64, _>("aggregate_version")? as u64,
            latest_submission_version: row.try_get::<i32, _>("latest_submission_version")? as u32,
            borrower: SubmissionBorrower {
                applicant_id: row.try_get("applicant_id")?,
                display_name: format!(
                    "{} {}",
                    row.try_get::<String, _>("first_name")?,
                    row.try_get::<String, _>("last_name")?
                ),
                ssn_masked: format!("•••-••-{}", row.try_get::<String, _>("ssn_last4")?.trim()),
                email_masked: mask_email(&email),
                current_address: format!(
                    "{}, {}, {} {}",
                    row.try_get::<String, _>("borrower_line1")?,
                    row.try_get::<String, _>("borrower_city")?,
                    row.try_get::<String, _>("borrower_state")?.trim(),
                    row.try_get::<String, _>("borrower_postal")?
                ),
            },
            property: SubmissionProperty {
                property_id: row.try_get("property_id")?,
                address: format!(
                    "{}, {}, {} {}",
                    row.try_get::<String, _>("property_line1")?,
                    row.try_get::<String, _>("property_city")?,
                    row.try_get::<String, _>("property_state")?.trim(),
                    row.try_get::<String, _>("property_postal")?
                ),
                county: row.try_get("county_name")?,
                property_type: row.try_get("property_type")?,
                occupancy_type: row.try_get("occupancy_type")?,
                contract_price_cents: row.try_get("contract_price_cents")?,
                currency: "USD".into(),
            },
            loan_terms: SubmissionLoanTerms {
                loan_id: row.try_get("loan_id")?,
                product_code: row.try_get("product_code")?,
                purpose: row.try_get("loan_purpose")?,
                loan_amount_cents: row.try_get("loan_amount_cents")?,
                down_payment_cents: row.try_get("down_payment_cents")?,
                term_months: row.try_get::<i16, _>("term_months")? as u16,
                amortization_type: row.try_get("amortization_type")?,
                occupancy_type: row.try_get("occupancy_type")?,
                currency: "USD".into(),
            },
            financial_summary: SubmissionFinancialSummary {
                employment_records: row_count(&counts, "employment_count")?,
                income_sources: row_count(&counts, "income_count")?,
                asset_accounts: row_count(&counts, "asset_count")?,
                liability_records: row_count(&counts, "liability_count")?,
                declarations_complete: sections.iter().any(|section| {
                    section.section == SubmissionSectionKind::Declarations
                        && section.status == SectionCompletionStatus::Complete
                }),
            },
            sections,
            consents,
            permissible_purpose,
            documents,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

async fn insert_pending_receipt(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    prepared: &PreparedApplicationSubmission,
) -> Result<(), StorageError> {
    let record = &prepared.receipt;
    sqlx::query(
        "INSERT INTO apta_evidence.receipt_records \
         (receipt_request_id, application_id, action, resource_type, resource_id, provider_code, \
          handling_mode, failure_policy, receipt_status, idempotency_key, \
          request_commitment_sha256, evidence_commitment_sha256, request_envelope, \
          receipt_id, receipt_envelope, verification_result, failure_code, created_at, updated_at, \
          application_version_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, \
                 NULL, NULL, NULL, NULL, $14, $15, $16)",
    )
    .bind(&record.request.request_id)
    .bind(&record.application_id)
    .bind(&record.request.subject.action)
    .bind(&record.request.subject.resource_type)
    .bind(&record.request.subject.resource_id)
    .bind(&record.provider)
    .bind(receipt_handling_label(&record.handling))
    .bind(receipt_failure_policy_label(&record.failure_policy))
    .bind(receipt_status_label(&record.status))
    .bind(&record.request.idempotency_key)
    .bind(record.request_commitment.as_str())
    .bind(record.request.evidence_commitment.as_str())
    .bind(serde_json::to_value(&record.request)?)
    .bind(record.created_at)
    .bind(record.updated_at)
    .bind(&prepared.snapshot.submission_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

fn status_from_prepared(
    prepared: &PreparedApplicationSubmission,
    idempotent_replay: bool,
) -> SubmissionStatusView {
    SubmissionStatusView {
        submission_id: prepared.snapshot.submission_id.clone(),
        application_id: prepared.command.application_id.clone(),
        submission_version: prepared.snapshot.submission_version,
        aggregate_version: prepared.snapshot.aggregate_version,
        submitted_at: prepared.snapshot.submitted_at,
        snapshot_commitment: prepared.snapshot_commitment.clone(),
        evidence_manifest_id: prepared.evidence_manifest_id.clone(),
        evidence_commitment: prepared.evidence_commitment.clone(),
        event_id: prepared.event.event_id.clone(),
        event_type: prepared.event.event_type.clone(),
        outbox_status: OutboxStatus::Pending,
        receipt: prepared.receipt.clone(),
        idempotent_replay,
    }
}

fn strip_sha256(value: &str) -> Result<&str, StorageError> {
    value
        .strip_prefix("sha256:")
        .ok_or_else(|| StorageError::SubmissionIntegrity("invalid sha256 commitment".into()))
}

fn principal_type_label(principal_type: &PrincipalType) -> &'static str {
    match principal_type {
        PrincipalType::Human => "human",
        PrincipalType::Service => "service",
        PrincipalType::Agent => "agent",
    }
}

fn parse_stage(value: String) -> Result<SubmissionStage, StorageError> {
    match value.as_str() {
        "draft" => Ok(SubmissionStage::Draft),
        "application_in_progress" => Ok(SubmissionStage::ApplicationInProgress),
        "submitted" => Ok(SubmissionStage::Submitted),
        _ => Err(StorageError::SubmissionStateConflict(value)),
    }
}

fn parse_section(value: String) -> Result<SubmissionSectionKind, StorageError> {
    match value.as_str() {
        "borrower" => Ok(SubmissionSectionKind::Borrower),
        "property" => Ok(SubmissionSectionKind::Property),
        "loan_terms" => Ok(SubmissionSectionKind::LoanTerms),
        "employment_income" => Ok(SubmissionSectionKind::EmploymentIncome),
        "assets" => Ok(SubmissionSectionKind::Assets),
        "liabilities" => Ok(SubmissionSectionKind::Liabilities),
        "declarations" => Ok(SubmissionSectionKind::Declarations),
        "documents" => Ok(SubmissionSectionKind::Documents),
        "consents" => Ok(SubmissionSectionKind::Consents),
        _ => Err(StorageError::SubmissionIntegrity(format!(
            "unknown section {value}"
        ))),
    }
}

fn parse_section_status(value: String) -> Result<SectionCompletionStatus, StorageError> {
    match value.as_str() {
        "complete" => Ok(SectionCompletionStatus::Complete),
        "incomplete" => Ok(SectionCompletionStatus::Incomplete),
        "not_applicable" => Ok(SectionCompletionStatus::NotApplicable),
        _ => Err(StorageError::SubmissionIntegrity(format!(
            "unknown section status {value}"
        ))),
    }
}

fn parse_consent(value: String) -> Result<SubmissionConsentKind, StorageError> {
    match value.as_str() {
        "credit_pull" => Ok(SubmissionConsentKind::CreditPull),
        "electronic_disclosures" => Ok(SubmissionConsentKind::ElectronicDisclosures),
        "income_verification" => Ok(SubmissionConsentKind::IncomeVerification),
        "employment_verification" => Ok(SubmissionConsentKind::EmploymentVerification),
        "asset_verification" => Ok(SubmissionConsentKind::AssetVerification),
        _ => Err(StorageError::SubmissionIntegrity(format!(
            "unknown consent {value}"
        ))),
    }
}

fn parse_consent_status(value: String) -> Result<SubmissionConsentStatus, StorageError> {
    match value.as_str() {
        "granted" => Ok(SubmissionConsentStatus::Granted),
        "declined" => Ok(SubmissionConsentStatus::Declined),
        "withdrawn" => Ok(SubmissionConsentStatus::Withdrawn),
        "expired" => Ok(SubmissionConsentStatus::Expired),
        _ => Err(StorageError::SubmissionIntegrity(format!(
            "unknown consent status {value}"
        ))),
    }
}

fn parse_purpose_status(value: String) -> Result<PermissiblePurposeStatus, StorageError> {
    match value.as_str() {
        "active" => Ok(PermissiblePurposeStatus::Active),
        "revoked" => Ok(PermissiblePurposeStatus::Revoked),
        "expired" => Ok(PermissiblePurposeStatus::Expired),
        _ => Err(StorageError::SubmissionIntegrity(format!(
            "unknown purpose status {value}"
        ))),
    }
}

fn parse_outbox_status(value: String) -> Result<OutboxStatus, StorageError> {
    match value.as_str() {
        "pending" => Ok(OutboxStatus::Pending),
        "published" => Ok(OutboxStatus::Published),
        "failed" => Ok(OutboxStatus::Failed),
        _ => Err(StorageError::SubmissionIntegrity(format!(
            "unknown outbox status {value}"
        ))),
    }
}

fn row_count(row: &sqlx::postgres::PgRow, name: &str) -> Result<u32, StorageError> {
    Ok(row.try_get::<i64, _>(name)? as u32)
}

fn mask_email(email: &str) -> String {
    let Some((local, domain)) = email.split_once('@') else {
        return "masked".into();
    };
    let first = local.chars().next().unwrap_or('•');
    format!("{first}••••@{domain}")
}

pub fn synthetic_submission_draft() -> SubmissionDraft {
    let updated_at = Utc
        .with_ymd_and_hms(2026, 8, 6, 21, 22, 0)
        .single()
        .expect("fixed synthetic time");
    let completed_at = updated_at - Duration::minutes(1);
    let granted_at = updated_at - Duration::minutes(4);
    let expires_at = Utc
        .with_ymd_and_hms(2026, 11, 4, 22, 18, 0)
        .single()
        .expect("fixed synthetic expiry");
    let applicant_id = "borrower_app_submit_001";
    SubmissionDraft {
        application_id: "app_submit_001".into(),
        loan_number: "APT-10502".into(),
        stage: SubmissionStage::ApplicationInProgress,
        aggregate_version: 1,
        latest_submission_version: 0,
        borrower: SubmissionBorrower {
            applicant_id: applicant_id.into(),
            display_name: "Maya Thompson".into(),
            ssn_masked: "•••-••-4107".into(),
            email_masked: "m••••@borrower.example".into(),
            current_address: "1812 Lakeshore Terrace, Oakland, CA 94612".into(),
        },
        property: SubmissionProperty {
            property_id: "property_submit_001".into(),
            address: "4700 Redwood Crest Way, Oakland, CA 94611".into(),
            county: "Alameda County".into(),
            property_type: "single_family".into(),
            occupancy_type: "primary_residence".into(),
            contract_price_cents: 140_000_000,
            currency: "USD".into(),
        },
        loan_terms: SubmissionLoanTerms {
            loan_id: "loan_submit_001".into(),
            product_code: "CONF-HB-30FX".into(),
            purpose: "purchase".into(),
            loan_amount_cents: 105_000_000,
            down_payment_cents: 35_000_000,
            term_months: 360,
            amortization_type: "fixed".into(),
            occupancy_type: "primary_residence".into(),
            currency: "USD".into(),
        },
        financial_summary: SubmissionFinancialSummary {
            employment_records: 1,
            income_sources: 1,
            asset_accounts: 2,
            liability_records: 2,
            declarations_complete: true,
        },
        sections: SubmissionSectionKind::REQUIRED
            .into_iter()
            .map(|section| SubmissionSectionStatus {
                section,
                status: SectionCompletionStatus::Complete,
                completed_at: Some(completed_at),
            })
            .collect(),
        consents: SubmissionConsentKind::REQUIRED
            .into_iter()
            .enumerate()
            .map(|(index, consent_type)| SubmissionConsent {
                consent_id: format!("consent_submit_001_{}", index + 1),
                consent_type,
                status: SubmissionConsentStatus::Granted,
                disclosure_version: "consent-2026.2".into(),
                granted_at: Some(granted_at),
                expires_at: (index == 0).then_some(expires_at),
            })
            .collect(),
        permissible_purpose: Some(PermissiblePurposeRecord {
            permissible_purpose_id: "purpose_submit_001".into(),
            purpose_code: "mortgage_credit_application".into(),
            status: PermissiblePurposeStatus::Active,
            policy_version: "fcra-purpose-2026.1".into(),
            granted_at,
            expires_at: Some(expires_at),
        }),
        documents: ["urla", "purchase_contract", "paystub", "bank_statement"]
            .into_iter()
            .enumerate()
            .map(|(index, document_type)| SubmissionDocument {
                document_id: format!("document_submit_001_{index}"),
                document_type: document_type.into(),
                version: 1,
                file_name: format!("{}-APT-10502.pdf", document_type.replace('_', "-")),
                status: "accepted".into(),
                classification: if document_type == "purchase_contract" {
                    "confidential".into()
                } else {
                    "restricted_pii".into()
                },
                sha256: apta_domain::Sha256Commitment::from_bytes(
                    format!("document_submit_001_{index}:v1:synthetic-document").as_bytes(),
                )
                .as_str()
                .trim_start_matches("sha256:")
                .into(),
            })
            .collect(),
        updated_at,
    }
}

#[cfg(test)]
mod tests {
    use apta_domain::{
        ApplicationSubmittedV1, AuthoritySnapshot, DataClassification, DomainEventEnvelope,
        PreparedApplicationSubmission, PrincipalRef, PrincipalType, ReceiptFailurePolicy,
        ReceiptHandling, ReceiptRecord, ReceiptRequest, ReceiptStatus, ReceiptSubject,
        SubmitApplicationCommand, canonical_commitment, canonical_evidence_commitment,
    };

    use super::*;

    fn prepared() -> PreparedApplicationSubmission {
        let draft = synthetic_submission_draft();
        let now = Utc
            .with_ymd_and_hms(2026, 8, 9, 19, 0, 0)
            .single()
            .expect("fixed time");
        let command = SubmitApplicationCommand {
            application_id: draft.application_id.clone(),
            principal_id: draft.borrower.applicant_id.clone(),
            expected_version: 1,
            idempotency_key: "submit-test-001".into(),
            correlation_id: "correlation-submit-test-001".into(),
            consent_attestation: true,
            submitted_at: now,
        };
        let snapshot = draft.immutable_snapshot("submission:app_submit_001:v1".into(), now);
        let snapshot_commitment = canonical_commitment(&snapshot).expect("snapshot commitment");
        let mut evidence_refs = snapshot
            .documents
            .iter()
            .map(SubmissionDocument::evidence_ref)
            .collect::<Vec<_>>();
        evidence_refs.push(apta_domain::EvidenceRef {
            id: "application:app_submit_001:v1".into(),
            sha256: snapshot_commitment
                .as_str()
                .trim_start_matches("sha256:")
                .into(),
            source_kind: "application_snapshot".into(),
            version: 1,
        });
        let evidence_commitment =
            canonical_evidence_commitment(&evidence_refs).expect("evidence commitment");
        let principal =
            PrincipalRef::new(PrincipalType::Human, &command.principal_id).expect("principal");
        let authority = AuthoritySnapshot {
            authority_snapshot_id: "authority:submit-test-001".into(),
            principal: principal.clone(),
            action: APPLICATION_SUBMITTED_ACTION.into(),
            resource_type: "mortgage_application".into(),
            resource_id: command.application_id.clone(),
            permissions: vec!["application.submit".into()],
            delegated_by: None,
            assurance_level: "local_synthetic_session".into(),
            authority_version: "apta-local-authz-2026.1".into(),
            resolved_at: now,
            expires_at: Some(now + Duration::minutes(5)),
        };
        let event_payload = ApplicationSubmittedV1 {
            application_id: command.application_id.clone(),
            submission_id: snapshot.submission_id.clone(),
            submission_version: 1,
            aggregate_version: 2,
            evidence_manifest_id: "manifest:app_submit_001:v1".into(),
            evidence_commitment: evidence_commitment.clone(),
            completed_sections: snapshot
                .sections
                .iter()
                .map(|section| section.section.code().into())
                .collect(),
            committed_document_count: snapshot.documents.len() as u32,
        };
        let event = DomainEventEnvelope {
            event_id: "event:app_submit_001:submitted:v1".into(),
            event_type: apta_domain::APPLICATION_SUBMITTED_EVENT_TYPE.into(),
            occurred_at: now,
            recorded_at: now,
            tenant_id: "apta-local-synthetic".into(),
            product: "mortgage_origination".into(),
            aggregate_type: "mortgage_application".into(),
            aggregate_id: command.application_id.clone(),
            aggregate_version: 2,
            correlation_id: command.correlation_id.clone(),
            causation_id: command.idempotency_key.clone(),
            workflow_instance_id: "workflow:app_submit_001:v1".into(),
            principal: principal.clone(),
            authority_snapshot_id: authority.authority_snapshot_id.clone(),
            data_classification: "restricted".into(),
            payload: event_payload,
            evidence_refs: evidence_refs.clone(),
            policy_refs: vec!["apta-submission-policy-2026.1".into()],
            model_refs: vec![],
            receipt_status: ReceiptStatus::Pending,
        };
        let event_commitment = canonical_commitment(&event).expect("event commitment");
        let request = ReceiptRequest {
            request_id: "receipt-request:submission:app_submit_001:v1".into(),
            receipt_version: "1".into(),
            idempotency_key: "receipt:submission:app_submit_001:v1".into(),
            correlation_id: command.correlation_id.clone(),
            subject: ReceiptSubject {
                action: APPLICATION_SUBMITTED_ACTION.into(),
                resource_type: "mortgage_application".into(),
                resource_id: command.application_id.clone(),
            },
            principal,
            authority: authority.clone(),
            evidence_refs: evidence_refs.clone(),
            evidence_commitment: evidence_commitment.clone(),
            input_commitments: vec![],
            output_commitments: vec![apta_domain::CommitmentRef::new(
                "application_submitted_event",
                event_commitment.clone(),
            )],
            data_classification: DataClassification::Restricted,
            occurred_at: now,
            previous_receipt: None,
        };
        let receipt = ReceiptRecord::pending(
            command.application_id.clone(),
            "mock-local",
            ReceiptHandling::Asynchronous,
            ReceiptFailurePolicy::CommitThenReconcile,
            request,
        )
        .expect("pending receipt");
        PreparedApplicationSubmission {
            command_commitment: canonical_commitment(&command.commitment_material())
                .expect("command commitment"),
            command,
            authority,
            snapshot,
            snapshot_commitment,
            evidence_manifest_id: "manifest:app_submit_001:v1".into(),
            evidence_refs,
            evidence_commitment,
            event,
            event_commitment,
            outbox_id: "outbox:app_submit_001:submitted:v1".into(),
            workflow_id: "workflow:app_submit_001:v1".into(),
            workflow_step_id: "step:app_submit_001:intake:v1".into(),
            receipt,
        }
    }

    #[tokio::test]
    async fn memory_submission_is_atomic_and_idempotent() {
        let repository = MemoryCaseRepository::seeded();
        let prepared = prepared();
        let first = repository
            .commit_application_submission(&prepared)
            .await
            .expect("commit");
        assert!(matches!(first, SubmissionCommitOutcome::Committed { .. }));
        let second = repository
            .commit_application_submission(&prepared)
            .await
            .expect("duplicate");
        assert!(matches!(second, SubmissionCommitOutcome::Duplicate { .. }));
        let status = repository
            .submission_by_idempotency(
                APPLICATION_SUBMITTED_ACTION,
                &prepared.command.idempotency_key,
                &prepared.command_commitment,
            )
            .await
            .expect("lookup")
            .expect("stored status");
        assert!(status.idempotent_replay);
        assert_eq!(status.receipt.status, ReceiptStatus::Pending);
    }

    #[tokio::test]
    async fn memory_submission_rejects_stale_version_and_key_reuse() {
        let repository = MemoryCaseRepository::seeded();
        let mut stale = prepared();
        stale.command.expected_version = 9;
        assert!(matches!(
            repository.commit_application_submission(&stale).await,
            Err(StorageError::SubmissionVersionConflict { .. })
        ));

        let prepared = prepared();
        repository
            .commit_application_submission(&prepared)
            .await
            .expect("commit");
        let other_commitment = apta_domain::Sha256Commitment::from_bytes(b"other command");
        assert!(matches!(
            repository
                .submission_by_idempotency(
                    APPLICATION_SUBMITTED_ACTION,
                    &prepared.command.idempotency_key,
                    &other_commitment,
                )
                .await,
            Err(StorageError::SubmissionIdempotencyConflict)
        ));
    }
}
