use std::collections::BTreeMap;

use apta_domain::{
    CreditSourceSnapshot, HUMAN_DETERMINATION_ACTION, HumanDetermination,
    PreparedHumanDetermination, PreparedUnderwritingAnalysis, PrincipalRef, PrincipalType,
    ProductPolicySnapshot, ReceiptRecord, Sha256Commitment, SubmissionSnapshot,
    UNDERWRITING_EVALUATE_ACTION, UnderwritingActor, UnderwritingAnalysisPackage,
    UnderwritingCommitOutcome, UnderwritingSourceData, UnderwritingWorkspaceView,
    canonical_commitment, canonical_evidence_commitment,
};
use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use sqlx::Row;

use super::{
    CaseRepository, MemoryCaseRepository, PostgresCaseRepository, StorageError,
    receipt_failure_policy_label, receipt_handling_label, receipt_status_label,
};

#[async_trait]
pub trait UnderwritingRepository: Send + Sync {
    async fn underwriting_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<UnderwritingWorkspaceView, StorageError>;

    async fn underwriting_source(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<(UnderwritingActor, UnderwritingSourceData), StorageError>;

    async fn analysis_by_idempotency(
        &self,
        idempotency_key: &str,
        command_commitment: &Sha256Commitment,
    ) -> Result<Option<UnderwritingAnalysisPackage>, StorageError>;

    async fn determination_by_idempotency(
        &self,
        idempotency_key: &str,
        command_commitment: &Sha256Commitment,
    ) -> Result<Option<HumanDetermination>, StorageError>;

    async fn commit_underwriting_analysis(
        &self,
        prepared: &PreparedUnderwritingAnalysis,
    ) -> Result<UnderwritingCommitOutcome, StorageError>;

    async fn commit_human_determination(
        &self,
        prepared: &PreparedHumanDetermination,
    ) -> Result<UnderwritingCommitOutcome, StorageError>;

    async fn underwriting_analysis(
        &self,
        recommendation_id: &str,
    ) -> Result<UnderwritingAnalysisPackage, StorageError>;

    async fn human_determination(
        &self,
        determination_id: &str,
    ) -> Result<HumanDetermination, StorageError>;
}

#[derive(Default)]
pub(crate) struct MemoryUnderwritingState {
    sources: BTreeMap<String, UnderwritingSourceData>,
    analyses: BTreeMap<String, UnderwritingAnalysisPackage>,
    determinations: BTreeMap<String, HumanDetermination>,
    idempotency: BTreeMap<String, (String, Sha256Commitment, String)>,
}

impl MemoryUnderwritingState {
    pub(crate) fn seeded() -> Self {
        let source = synthetic_underwriting_source();
        let mut state = Self::default();
        state.sources.insert(source.application_id.clone(), source);
        state
    }

    pub(crate) fn from_source(source: UnderwritingSourceData) -> Self {
        let mut state = Self::default();
        state.sources.insert(source.application_id.clone(), source);
        state
    }

    pub(crate) fn update_receipt(&mut self, receipt: &ReceiptRecord) {
        for analysis in self.analyses.values_mut() {
            if analysis.receipt.request.request_id == receipt.request.request_id {
                analysis.receipt = receipt.clone();
            }
        }
        for determination in self.determinations.values_mut() {
            if determination.receipt.request.request_id == receipt.request.request_id {
                determination.receipt = receipt.clone();
            }
        }
    }
}

fn memory_actor(principal_id: &str) -> UnderwritingActor {
    let (principal_type, display_name, roles, can_view, can_run, can_determine, can_override) =
        match principal_id {
            "maya_chen" => (
                PrincipalType::Human,
                "Maya Chen",
                vec!["loan_officer".into()],
                true,
                true,
                false,
                false,
            ),
            "robert_ellis" => (
                PrincipalType::Human,
                "Robert Ellis",
                vec!["senior_underwriter".into()],
                true,
                true,
                true,
                true,
            ),
            "underwriter_test" => (
                PrincipalType::Human,
                "Test Underwriter",
                vec!["underwriter".into()],
                true,
                true,
                true,
                false,
            ),
            "decision_agent" => (
                PrincipalType::Agent,
                "Decision Explanation Agent",
                vec!["decision_agent".into()],
                true,
                true,
                false,
                false,
            ),
            "apta_service" => (
                PrincipalType::Service,
                "Apta Service",
                vec!["system_service".into()],
                true,
                true,
                false,
                false,
            ),
            _ => (
                PrincipalType::Human,
                "Unauthorized principal",
                Vec::new(),
                false,
                false,
                false,
                false,
            ),
        };
    UnderwritingActor {
        principal: PrincipalRef::new(principal_type, principal_id)
            .unwrap_or_else(|_| PrincipalRef::new(PrincipalType::Human, "unauthorized").unwrap()),
        display_name: display_name.into(),
        roles,
        assurance_level: if can_view {
            "local_synthetic_workforce_aal2".into()
        } else {
            "unverified".into()
        },
        can_view,
        can_run_evaluation: can_run,
        can_determine,
        can_override,
        can_reconcile_receipt: can_view,
    }
}

#[async_trait]
impl UnderwritingRepository for MemoryCaseRepository {
    async fn underwriting_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<UnderwritingWorkspaceView, StorageError> {
        let actor = memory_actor(principal_id);
        if !actor.can_view {
            return Err(StorageError::UnderwritingUnauthorized(
                application_id.into(),
            ));
        }
        let state = self.underwriting_state.read().await;
        let source = state
            .sources
            .get(application_id)
            .ok_or_else(|| StorageError::UnderwritingNotFound(application_id.into()))?;
        let latest_analysis = state
            .analyses
            .values()
            .filter(|value| value.application_id == application_id)
            .max_by_key(|value| value.decision_version)
            .cloned();
        let latest_determination = state
            .determinations
            .values()
            .filter(|value| {
                value
                    .decision_id
                    .starts_with(&format!("decision:{application_id}:"))
            })
            .max_by_key(|value| value.decision_version)
            .cloned();
        Ok(workspace(
            actor,
            source,
            latest_analysis,
            latest_determination,
        ))
    }

    async fn underwriting_source(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<(UnderwritingActor, UnderwritingSourceData), StorageError> {
        let actor = memory_actor(principal_id);
        let source = self
            .underwriting_state
            .read()
            .await
            .sources
            .get(application_id)
            .cloned()
            .ok_or_else(|| StorageError::UnderwritingNotFound(application_id.into()))?;
        Ok((actor, source))
    }

    async fn analysis_by_idempotency(
        &self,
        idempotency_key: &str,
        command_commitment: &Sha256Commitment,
    ) -> Result<Option<UnderwritingAnalysisPackage>, StorageError> {
        let state = self.underwriting_state.read().await;
        let Some((action, commitment, result_id)) = state.idempotency.get(idempotency_key) else {
            return Ok(None);
        };
        if action != UNDERWRITING_EVALUATE_ACTION || commitment != command_commitment {
            return Err(StorageError::UnderwritingIdempotencyConflict);
        }
        let mut result = state
            .analyses
            .get(result_id)
            .cloned()
            .ok_or_else(|| StorageError::UnderwritingIntegrity(result_id.clone()))?;
        result.idempotent_replay = true;
        Ok(Some(result))
    }

    async fn determination_by_idempotency(
        &self,
        idempotency_key: &str,
        command_commitment: &Sha256Commitment,
    ) -> Result<Option<HumanDetermination>, StorageError> {
        let state = self.underwriting_state.read().await;
        let Some((action, commitment, result_id)) = state.idempotency.get(idempotency_key) else {
            return Ok(None);
        };
        if action != HUMAN_DETERMINATION_ACTION || commitment != command_commitment {
            return Err(StorageError::UnderwritingIdempotencyConflict);
        }
        let mut result = state
            .determinations
            .get(result_id)
            .cloned()
            .ok_or_else(|| StorageError::UnderwritingIntegrity(result_id.clone()))?;
        result.idempotent_replay = true;
        Ok(Some(result))
    }

    async fn commit_underwriting_analysis(
        &self,
        prepared: &PreparedUnderwritingAnalysis,
    ) -> Result<UnderwritingCommitOutcome, StorageError> {
        let mut state = self.underwriting_state.write().await;
        if let Some((action, commitment, result_id)) =
            state.idempotency.get(&prepared.command.idempotency_key)
        {
            if action != UNDERWRITING_EVALUATE_ACTION || commitment != &prepared.command_commitment
            {
                return Err(StorageError::UnderwritingIdempotencyConflict);
            }
            return Ok(UnderwritingCommitOutcome::Duplicate {
                result_id: result_id.clone(),
            });
        }
        let source = state
            .sources
            .get_mut(&prepared.command.application_id)
            .ok_or_else(|| {
                StorageError::UnderwritingNotFound(prepared.command.application_id.clone())
            })?;
        verify_analysis_commit(source, prepared)?;
        source.workflow_stage = "decision_review".into();
        source.aggregate_version = prepared.analysis.aggregate_version;
        let id = prepared
            .analysis
            .agent_recommendation
            .recommendation_id
            .clone();
        state.analyses.insert(id.clone(), prepared.analysis.clone());
        state.idempotency.insert(
            prepared.command.idempotency_key.clone(),
            (
                UNDERWRITING_EVALUATE_ACTION.into(),
                prepared.command_commitment.clone(),
                id.clone(),
            ),
        );
        drop(state);
        self.receipts.write().await.insert(
            prepared.analysis.receipt.request.request_id.clone(),
            prepared.analysis.receipt.clone(),
        );
        Ok(UnderwritingCommitOutcome::Committed { result_id: id })
    }

    async fn commit_human_determination(
        &self,
        prepared: &PreparedHumanDetermination,
    ) -> Result<UnderwritingCommitOutcome, StorageError> {
        let mut state = self.underwriting_state.write().await;
        if let Some((action, commitment, result_id)) =
            state.idempotency.get(&prepared.command.idempotency_key)
        {
            if action != HUMAN_DETERMINATION_ACTION || commitment != &prepared.command_commitment {
                return Err(StorageError::UnderwritingIdempotencyConflict);
            }
            return Ok(UnderwritingCommitOutcome::Duplicate {
                result_id: result_id.clone(),
            });
        }
        let source = state
            .sources
            .get_mut(&prepared.command.application_id)
            .ok_or_else(|| {
                StorageError::UnderwritingNotFound(prepared.command.application_id.clone())
            })?;
        if source.aggregate_version != prepared.command.expected_version {
            return Err(StorageError::UnderwritingVersionConflict {
                expected: prepared.command.expected_version,
                current: source.aggregate_version,
            });
        }
        if source.workflow_stage != "decision_review" {
            return Err(StorageError::UnderwritingStateConflict(
                source.workflow_stage.clone(),
            ));
        }
        source.aggregate_version = prepared.determination.aggregate_version;
        source.workflow_stage = outcome_stage(&prepared.determination.outcome).into();
        let id = prepared.determination.determination_id.clone();
        state
            .determinations
            .insert(id.clone(), prepared.determination.clone());
        state.idempotency.insert(
            prepared.command.idempotency_key.clone(),
            (
                HUMAN_DETERMINATION_ACTION.into(),
                prepared.command_commitment.clone(),
                id.clone(),
            ),
        );
        drop(state);
        self.receipts.write().await.insert(
            prepared.determination.receipt.request.request_id.clone(),
            prepared.determination.receipt.clone(),
        );
        Ok(UnderwritingCommitOutcome::Committed { result_id: id })
    }

    async fn underwriting_analysis(
        &self,
        recommendation_id: &str,
    ) -> Result<UnderwritingAnalysisPackage, StorageError> {
        self.underwriting_state
            .read()
            .await
            .analyses
            .get(recommendation_id)
            .cloned()
            .ok_or_else(|| StorageError::UnderwritingNotFound(recommendation_id.into()))
    }

    async fn human_determination(
        &self,
        determination_id: &str,
    ) -> Result<HumanDetermination, StorageError> {
        self.underwriting_state
            .read()
            .await
            .determinations
            .get(determination_id)
            .cloned()
            .ok_or_else(|| StorageError::UnderwritingNotFound(determination_id.into()))
    }
}

#[async_trait]
impl UnderwritingRepository for PostgresCaseRepository {
    async fn underwriting_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<UnderwritingWorkspaceView, StorageError> {
        let (actor, source) = self
            .underwriting_source(application_id, principal_id)
            .await?;
        if !actor.can_view {
            return Err(StorageError::UnderwritingUnauthorized(
                application_id.into(),
            ));
        }
        let latest_analysis = self.latest_analysis(application_id).await?;
        let latest_determination = self.latest_determination(application_id).await?;
        Ok(workspace(
            actor,
            &source,
            latest_analysis,
            latest_determination,
        ))
    }

    async fn underwriting_source(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<(UnderwritingActor, UnderwritingSourceData), StorageError> {
        let actor = self
            .resolve_underwriting_actor(application_id, principal_id)
            .await?;
        let row = sqlx::query(
            "SELECT a.application_id, a.loan_number, a.workflow_stage, a.aggregate_version, \
                    av.application_version_id, av.snapshot, av.snapshot_sha256, \
                    av.evidence_manifest_id, av.evidence_commitment_sha256, \
                    l.loan_amount_cents, l.cash_to_close_cents, l.product_code, \
                    p.contract_price_cents, p.line1, p.city, p.state_code, p.postal_code, \
                    ap.appraised_value_cents, ap.review_status, \
                    tc.experian_score, tc.equifax_score, tc.transunion_score, \
                    tc.representative_score, tc.combined_monthly_debt_cents, tc.generated_at, \
                    pc.product_name, pc.policy_version, pc.active, pc.min_credit_score, \
                    pc.max_ltv_bps, pc.max_dti_bps, pc.min_loan_cents, pc.max_loan_cents, \
                    COALESCE((SELECT sum(i.qualifying_monthly_cents)::bigint FROM apta_core.income_sources i \
                              WHERE i.application_id = a.application_id), 0::bigint) AS qualifying_income, \
                    COALESCE((SELECT sum(s.eligible_balance_cents)::bigint FROM apta_core.asset_accounts s \
                              WHERE s.application_id = a.application_id), 0::bigint) AS eligible_assets, \
                    COALESCE((SELECT bool_or(br.fraud_alert) FROM apta_credit.bureau_reports br \
                              WHERE br.application_id = a.application_id), FALSE) AS fraud_alert, \
                    COALESCE((SELECT bool_and(br.freeze_status IN ('clear','temporarily_lifted')) \
                              FROM apta_credit.bureau_reports br WHERE br.application_id = a.application_id), FALSE) AS freeze_clear, \
                    COALESCE((SELECT max(CASE WHEN c.check_type = 'insurance' THEN c.status END) \
                              FROM apta_collateral.property_checks c WHERE c.application_id = a.application_id), 'pending') AS insurance_status \
             FROM apta_core.applications a \
             JOIN LATERAL (SELECT * FROM apta_core.application_versions v \
                           WHERE v.application_id = a.application_id ORDER BY v.submission_version DESC LIMIT 1) av ON TRUE \
             JOIN apta_core.loan_requests l ON l.application_id = a.application_id \
             JOIN apta_core.properties p ON p.application_id = a.application_id \
             JOIN apta_collateral.appraisals ap ON ap.application_id = a.application_id \
             JOIN apta_credit.tri_merge_credit tc ON tc.application_id = a.application_id \
             JOIN apta_decisioning.product_catalog pc ON pc.product_code = l.product_code \
             WHERE a.application_id = $1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::UnderwritingNotFound(application_id.into()))?;
        let snapshot: SubmissionSnapshot = serde_json::from_value(row.try_get("snapshot")?)?;
        let source_evidence_refs =
            submission_refs(&snapshot, row.try_get::<String, _>("snapshot_sha256")?)?;
        let policy = ProductPolicySnapshot {
            product_code: row.try_get("product_code")?,
            product_name: row.try_get("product_name")?,
            policy_version: row.try_get("policy_version")?,
            active: row.try_get("active")?,
            min_credit_score: i32::from(row.try_get::<i16, _>("min_credit_score")?),
            max_ltv_bps: i64::from(row.try_get::<i32, _>("max_ltv_bps")?),
            max_dti_bps: i64::from(row.try_get::<i32, _>("max_dti_bps")?),
            min_loan_cents: row.try_get("min_loan_cents")?,
            max_loan_cents: row.try_get("max_loan_cents")?,
        };
        let credit = CreditSourceSnapshot {
            experian_score: i32::from(row.try_get::<i16, _>("experian_score")?),
            equifax_score: i32::from(row.try_get::<i16, _>("equifax_score")?),
            transunion_score: i32::from(row.try_get::<i16, _>("transunion_score")?),
            representative_score: i32::from(row.try_get::<i16, _>("representative_score")?),
            combined_monthly_debt_cents: row.try_get("combined_monthly_debt_cents")?,
            pulled_at: row.try_get("generated_at")?,
            fraud_alert: row.try_get("fraud_alert")?,
            freeze_clear: row.try_get("freeze_clear")?,
        };
        let loan_amount: i64 = row.try_get("loan_amount_cents")?;
        let projected_housing = projected_housing_expense(loan_amount, 650, 360)?;
        Ok((
            actor,
            UnderwritingSourceData {
                application_id: row.try_get("application_id")?,
                loan_number: row.try_get("loan_number")?,
                workflow_stage: row.try_get("workflow_stage")?,
                aggregate_version: row.try_get::<i64, _>("aggregate_version")? as u64,
                application_version_id: row.try_get("application_version_id")?,
                application_snapshot: snapshot,
                application_snapshot_commitment: Sha256Commitment::parse(
                    row.try_get::<String, _>("snapshot_sha256")?,
                )
                .map_err(|error| StorageError::UnderwritingIntegrity(error.to_string()))?,
                submission_evidence_manifest_id: row.try_get("evidence_manifest_id")?,
                submission_evidence_commitment: Sha256Commitment::parse(
                    row.try_get::<String, _>("evidence_commitment_sha256")?,
                )
                .map_err(|error| StorageError::UnderwritingIntegrity(error.to_string()))?,
                loan_amount_cents: loan_amount,
                contract_price_cents: row.try_get("contract_price_cents")?,
                appraised_value_cents: row
                    .try_get::<Option<i64>, _>("appraised_value_cents")?
                    .unwrap_or(0),
                gross_monthly_income_cents: row.try_get("qualifying_income")?,
                monthly_debt_cents: credit.combined_monthly_debt_cents,
                projected_housing_expense_cents: projected_housing,
                eligible_assets_cents: row.try_get("eligible_assets")?,
                cash_to_close_cents: row
                    .try_get::<Option<i64>, _>("cash_to_close_cents")?
                    .unwrap_or(35_000_000),
                appraisal_review_status: row.try_get("review_status")?,
                insurance_status: row.try_get("insurance_status")?,
                credit,
                product_policy: policy,
                source_evidence_refs,
                conflicting_fact_codes: Vec::new(),
            },
        ))
    }

    async fn analysis_by_idempotency(
        &self,
        idempotency_key: &str,
        command_commitment: &Sha256Commitment,
    ) -> Result<Option<UnderwritingAnalysisPackage>, StorageError> {
        let Some(row) = decision_idempotency(&self.pool, idempotency_key).await? else {
            return Ok(None);
        };
        validate_idempotency(
            &row,
            UNDERWRITING_EVALUATE_ACTION,
            command_commitment,
            "recommendation",
        )?;
        let result_id: Option<String> = row.try_get("result_id")?;
        let Some(result_id) = result_id else {
            return Err(StorageError::UnderwritingIntegrity(
                "underwriting command remains incomplete".into(),
            ));
        };
        let mut result = self.underwriting_analysis(&result_id).await?;
        result.idempotent_replay = true;
        Ok(Some(result))
    }

    async fn determination_by_idempotency(
        &self,
        idempotency_key: &str,
        command_commitment: &Sha256Commitment,
    ) -> Result<Option<HumanDetermination>, StorageError> {
        let Some(row) = decision_idempotency(&self.pool, idempotency_key).await? else {
            return Ok(None);
        };
        validate_idempotency(
            &row,
            HUMAN_DETERMINATION_ACTION,
            command_commitment,
            "determination",
        )?;
        let result_id: Option<String> = row.try_get("result_id")?;
        let Some(result_id) = result_id else {
            return Err(StorageError::UnderwritingIntegrity(
                "determination command remains incomplete".into(),
            ));
        };
        let mut result = self.human_determination(&result_id).await?;
        result.idempotent_replay = true;
        Ok(Some(result))
    }

    async fn commit_underwriting_analysis(
        &self,
        prepared: &PreparedUnderwritingAnalysis,
    ) -> Result<UnderwritingCommitOutcome, StorageError> {
        self.persist_analysis(prepared).await
    }

    async fn commit_human_determination(
        &self,
        prepared: &PreparedHumanDetermination,
    ) -> Result<UnderwritingCommitOutcome, StorageError> {
        self.persist_determination(prepared).await
    }

    async fn underwriting_analysis(
        &self,
        recommendation_id: &str,
    ) -> Result<UnderwritingAnalysisPackage, StorageError> {
        let row = sqlx::query(
            "SELECT analysis_snapshot FROM apta_decisioning.agent_recommendations WHERE recommendation_id = $1",
        )
        .bind(recommendation_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::UnderwritingNotFound(recommendation_id.into()))?;
        let mut result: UnderwritingAnalysisPackage =
            serde_json::from_value(row.try_get("analysis_snapshot")?)?;
        if let Some(receipt) = self
            .receipt_record(&result.receipt.request.request_id)
            .await?
        {
            result.receipt = receipt;
        }
        Ok(result)
    }

    async fn human_determination(
        &self,
        determination_id: &str,
    ) -> Result<HumanDetermination, StorageError> {
        let row = sqlx::query(
            "SELECT determination_snapshot FROM apta_decisioning.human_determinations WHERE determination_id = $1",
        )
        .bind(determination_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::UnderwritingNotFound(determination_id.into()))?;
        let mut result: HumanDetermination =
            serde_json::from_value(row.try_get("determination_snapshot")?)?;
        if let Some(receipt) = self
            .receipt_record(&result.receipt.request.request_id)
            .await?
        {
            result.receipt = receipt;
        }
        Ok(result)
    }
}

impl PostgresCaseRepository {
    async fn resolve_underwriting_actor(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<UnderwritingActor, StorageError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM apta_core.applications WHERE application_id = $1)",
        )
        .bind(application_id)
        .fetch_one(&self.pool)
        .await?;
        if !exists {
            return Err(StorageError::UnderwritingNotFound(application_id.into()));
        }
        if principal_id == "decision_agent" {
            return Ok(memory_actor(principal_id));
        }
        let staff = sqlx::query(
            "SELECT display_name, role_code, active FROM apta_core.staff_users WHERE user_id = $1",
        )
        .bind(principal_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(staff) = staff else {
            return Ok(memory_actor(principal_id));
        };
        let role: String = staff.try_get("role_code")?;
        let active: bool = staff.try_get("active")?;
        let assigned: bool = sqlx::query_scalar(
            "SELECT assigned_owner_id = $2 FROM apta_core.applications WHERE application_id = $1",
        )
        .bind(application_id)
        .bind(principal_id)
        .fetch_one(&self.pool)
        .await?;
        let can_view = active
            && (assigned
                || matches!(
                    role.as_str(),
                    "underwriter"
                        | "senior_underwriter"
                        | "compliance_officer"
                        | "qc_analyst"
                        | "system_service"
                ));
        let can_run = can_view
            && matches!(
                role.as_str(),
                "loan_officer" | "underwriter" | "senior_underwriter" | "system_service"
            );
        let can_determine =
            can_view && matches!(role.as_str(), "underwriter" | "senior_underwriter");
        Ok(UnderwritingActor {
            principal: PrincipalRef::new(
                if role == "system_service" {
                    PrincipalType::Service
                } else {
                    PrincipalType::Human
                },
                principal_id,
            )
            .map_err(|error| StorageError::UnderwritingIntegrity(error.to_string()))?,
            display_name: staff.try_get("display_name")?,
            roles: vec![role.clone()],
            assurance_level: "local_synthetic_workforce_aal2".into(),
            can_view,
            can_run_evaluation: can_run,
            can_determine,
            can_override: can_view && role == "senior_underwriter",
            can_reconcile_receipt: can_view,
        })
    }

    async fn latest_analysis(
        &self,
        application_id: &str,
    ) -> Result<Option<UnderwritingAnalysisPackage>, StorageError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT recommendation_id FROM apta_decisioning.agent_recommendations WHERE application_id = $1 ORDER BY created_at DESC LIMIT 1",
        ).bind(application_id).fetch_optional(&self.pool).await?;
        match id {
            Some(id) => self.underwriting_analysis(&id).await.map(Some),
            None => Ok(None),
        }
    }

    async fn latest_determination(
        &self,
        application_id: &str,
    ) -> Result<Option<HumanDetermination>, StorageError> {
        let id: Option<String> = sqlx::query_scalar(
            "SELECT determination_id FROM apta_decisioning.human_determinations WHERE application_id = $1 ORDER BY determined_at DESC LIMIT 1",
        ).bind(application_id).fetch_optional(&self.pool).await?;
        match id {
            Some(id) => self.human_determination(&id).await.map(Some),
            None => Ok(None),
        }
    }

    async fn persist_analysis(
        &self,
        prepared: &PreparedUnderwritingAnalysis,
    ) -> Result<UnderwritingCommitOutcome, StorageError> {
        let mut transaction = self.pool.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO apta_decisioning.decision_command_idempotency \
             (idempotency_key, action, application_id, principal_id, command_commitment_sha256, created_at) \
             VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
        )
        .bind(&prepared.command.idempotency_key)
        .bind(UNDERWRITING_EVALUATE_ACTION)
        .bind(&prepared.command.application_id)
        .bind(&prepared.command.principal_id)
        .bind(prepared.command_commitment.as_str())
        .bind(prepared.command.evaluated_at)
        .execute(&mut *transaction)
        .await?;
        if inserted.rows_affected() == 0 {
            let row = sqlx::query(
                "SELECT action, command_commitment_sha256, result_type, result_id \
                 FROM apta_decisioning.decision_command_idempotency WHERE idempotency_key=$1",
            )
            .bind(&prepared.command.idempotency_key)
            .fetch_one(&mut *transaction)
            .await?;
            validate_idempotency(
                &row,
                UNDERWRITING_EVALUATE_ACTION,
                &prepared.command_commitment,
                "recommendation",
            )?;
            let result_id: Option<String> = row.try_get("result_id")?;
            transaction.rollback().await?;
            return result_id
                .map(|result_id| UnderwritingCommitOutcome::Duplicate { result_id })
                .ok_or_else(|| {
                    StorageError::UnderwritingIntegrity(
                        "underwriting command is still in progress".into(),
                    )
                });
        }

        let app = sqlx::query(
            "SELECT aggregate_version, workflow_stage FROM apta_core.applications \
             WHERE application_id=$1 FOR UPDATE",
        )
        .bind(&prepared.command.application_id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or_else(|| {
            StorageError::UnderwritingNotFound(prepared.command.application_id.clone())
        })?;
        let current_version = app.try_get::<i64, _>("aggregate_version")? as u64;
        let stage: String = app.try_get("workflow_stage")?;
        if current_version != prepared.command.expected_version {
            return Err(StorageError::UnderwritingVersionConflict {
                expected: prepared.command.expected_version,
                current: current_version,
            });
        }
        if !matches!(stage.as_str(), "submitted" | "underwriting") {
            return Err(StorageError::UnderwritingStateConflict(stage));
        }
        prepared
            .analysis
            .validate_integrity()
            .map_err(|error| StorageError::UnderwritingIntegrity(error.to_string()))?;

        sqlx::query(
            "INSERT INTO apta_decisioning.decision_input_snapshots \
             (decision_input_id,application_id,application_version_id,aggregate_version,input_schema, \
              input_commitment_sha256,source_evidence_manifest_id,snapshot,created_at) \
             VALUES ($1,$2,$3,$4,'apta.underwriting-input/v1',$5,$6,$7,$8)",
        )
        .bind(&prepared.analysis.decision_input_id)
        .bind(&prepared.command.application_id)
        .bind(&prepared.source.application_version_id)
        .bind(prepared.command.expected_version as i64)
        .bind(prepared.input_commitment.as_str())
        .bind(&prepared.source.submission_evidence_manifest_id)
        .bind(serde_json::to_value(&prepared.source)?)
        .bind(prepared.command.evaluated_at)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            "INSERT INTO apta_evidence.evidence_manifests \
             (manifest_id,application_id,manifest_version,manifest_sha256,item_count,created_by,created_at,frozen) \
             VALUES ($1,$2,2,$3,$4,$5,$6,FALSE)",
        )
        .bind(&prepared.analysis.evidence_manifest_id)
        .bind(&prepared.command.application_id)
        .bind(strip_sha256(prepared.analysis.evidence_commitment.as_str())?)
        .bind(prepared.analysis.receipt.request.evidence_refs.len() as i32)
        .bind(&prepared.agent_authority.principal.id)
        .bind(prepared.command.evaluated_at)
        .execute(&mut *transaction)
        .await?;
        for (index, evidence) in prepared
            .analysis
            .receipt
            .request
            .evidence_refs
            .iter()
            .enumerate()
        {
            sqlx::query(
                "INSERT INTO apta_evidence.evidence_items \
                 (evidence_id,manifest_id,application_id,evidence_type,source_system,source_reference, \
                  observed_value_masked,normalized_value,confidence_bps,content_sha256,collected_at,status) \
                 VALUES ($1,$2,$3,$4,'apta-underwriting',$5,'[restricted value withheld]',NULL,10000,$6,$7,'accepted')",
            )
            .bind(format!("decision-evidence:{}:{index}", prepared.analysis.decision_input_id))
            .bind(&prepared.analysis.evidence_manifest_id)
            .bind(&prepared.command.application_id)
            .bind(&evidence.source_kind)
            .bind(&evidence.id)
            .bind(&evidence.sha256)
            .bind(prepared.command.evaluated_at)
            .execute(&mut *transaction)
            .await?;
        }
        sqlx::query(
            "UPDATE apta_evidence.evidence_manifests SET frozen=TRUE WHERE manifest_id=$1",
        )
        .bind(&prepared.analysis.evidence_manifest_id)
        .execute(&mut *transaction)
        .await?;

        for fact in &prepared.analysis.facts {
            sqlx::query(
                "INSERT INTO apta_decisioning.verified_facts \
                 (verified_fact_id,decision_input_id,application_id,fact_code,fact_category,fact_status, \
                  observed_value_masked,normalized_value_integer,unit,source_evidence_refs, \
                  fact_commitment_sha256,verified_by,verified_at) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
            )
            .bind(&fact.verified_fact_id)
            .bind(&prepared.analysis.decision_input_id)
            .bind(&prepared.command.application_id)
            .bind(&fact.fact_code)
            .bind(&fact.category)
            .bind(fact_status_label(&fact.status))
            .bind(&fact.observed_value_masked)
            .bind(fact.normalized_value_integer)
            .bind(&fact.unit)
            .bind(serde_json::to_value(&fact.source_evidence_refs)?)
            .bind(fact.commitment.as_str())
            .bind(&fact.verified_by)
            .bind(fact.verified_at)
            .execute(&mut *transaction)
            .await?;
        }
        for calculation in &prepared.analysis.calculations {
            sqlx::query(
                "INSERT INTO apta_decisioning.calculation_results \
                 (calculation_id,decision_input_id,application_id,calculation_code,calculation_version, \
                  result_integer,result_unit,rounding_rule,input_fact_ids,calculation_commitment_sha256,calculated_at) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(&calculation.calculation_id)
            .bind(&prepared.analysis.decision_input_id)
            .bind(&prepared.command.application_id)
            .bind(&calculation.calculation_code)
            .bind(&calculation.calculation_version)
            .bind(calculation.result_integer)
            .bind(&calculation.result_unit)
            .bind(&calculation.rounding_rule)
            .bind(serde_json::to_value(&calculation.input_fact_ids)?)
            .bind(calculation.commitment.as_str())
            .bind(calculation.calculated_at)
            .execute(&mut *transaction)
            .await?;
        }
        for finding in &prepared.analysis.policy_findings {
            sqlx::query(
                "INSERT INTO apta_decisioning.policy_evaluations \
                 (policy_evaluation_id,decision_input_id,application_id,policy_bundle_version,rule_id, \
                  finding_code,finding_result,explanation,observed_value,threshold_value,evidence_refs, \
                  evaluation_commitment_sha256,evaluated_at) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
            )
            .bind(&finding.policy_evaluation_id)
            .bind(&prepared.analysis.decision_input_id)
            .bind(&prepared.command.application_id)
            .bind(&prepared.source.product_policy.policy_version)
            .bind(&finding.rule_id)
            .bind(&finding.finding_code)
            .bind(policy_result_label(&finding.result))
            .bind(&finding.explanation)
            .bind(&finding.observed_value)
            .bind(&finding.threshold_value)
            .bind(serde_json::to_value(&finding.evidence_refs)?)
            .bind(finding.commitment.as_str())
            .bind(finding.evaluated_at)
            .execute(&mut *transaction)
            .await?;
        }
        let model = &prepared.analysis.model_evaluation;
        sqlx::query(
            "INSERT INTO apta_decisioning.model_evaluations \
             (model_evaluation_id,decision_input_id,application_id,model_kind,model_manifest_version, \
              data_snapshot_sha256,recommendation,findings,stale,evaluation_commitment_sha256,evaluated_at) \
             VALUES ($1,$2,$3,'aus_style_simulation',$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(&model.model_evaluation_id)
        .bind(&prepared.analysis.decision_input_id)
        .bind(&prepared.command.application_id)
        .bind(&model.model_manifest_version)
        .bind(model.data_snapshot_commitment.as_str())
        .bind(aus_recommendation_label(&model.recommendation))
        .bind(serde_json::to_value(&model.findings)?)
        .bind(model.stale)
        .bind(model.commitment.as_str())
        .bind(model.evaluated_at)
        .execute(&mut *transaction)
        .await?;

        let workflow_id = &prepared.event.workflow_instance_id;
        let workflow_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM apta_agent.workflow_instances WHERE workflow_id=$1 AND application_id=$2)",
        ).bind(workflow_id).bind(&prepared.command.application_id).fetch_one(&mut *transaction).await?;
        if !workflow_exists {
            return Err(StorageError::UnderwritingIntegrity(
                "submitted application has no workflow instance".into(),
            ));
        }
        let agents = [
            (2_i16, "credit_verification", "credit_agent"),
            (3, "capacity_analysis", "income_agent"),
            (4, "collateral_analysis", "appraisal_agent"),
            (5, "policy_evaluation", "pricing_agent"),
            (6, "aus_simulation", "aus_agent"),
            (7, "decision_recommendation", "decision_agent"),
        ];
        for (sequence, code, agent) in agents {
            let step_id = format!("step:{}:{code}:v1", prepared.command.application_id);
            let run_id = if agent == "decision_agent" {
                prepared.analysis.agent_recommendation.agent_run_id.clone()
            } else {
                format!("run:{}:{agent}:v1", prepared.command.application_id)
            };
            sqlx::query(
                "INSERT INTO apta_agent.workflow_steps \
                 (step_id,workflow_id,step_sequence,step_code,assigned_agent_code,step_status,attempt_count, \
                  started_at,completed_at,input_commitment_sha256,output_commitment_sha256) \
                 VALUES ($1,$2,$3,$4,$5,'completed',1,$6,$6,$7,$8)",
            ).bind(&step_id).bind(workflow_id).bind(sequence).bind(code).bind(agent)
             .bind(prepared.command.evaluated_at).bind(strip_sha256(prepared.input_commitment.as_str())?)
             .bind(strip_sha256(prepared.analysis.agent_recommendation.commitment.as_str())?)
             .execute(&mut *transaction).await?;
            sqlx::query(
                "INSERT INTO apta_agent.agent_runs \
                 (agent_run_id,workflow_id,step_id,agent_code,run_status,started_at,completed_at,duration_ms, \
                  input_evidence_manifest_sha256,output_sha256,policy_snapshot_id,model_snapshot_id,safe_summary) \
                 VALUES ($1,$2,$3,$4,'completed',$5,$5,12,$6,$7,$8,$9,$10)",
            ).bind(run_id).bind(workflow_id).bind(&step_id).bind(agent).bind(prepared.command.evaluated_at)
             .bind(strip_sha256(prepared.source.submission_evidence_commitment.as_str())?)
             .bind(strip_sha256(prepared.analysis.agent_recommendation.commitment.as_str())?)
             .bind(&prepared.source.product_policy.policy_version).bind(&model.model_manifest_version)
             .bind(format!("{agent} completed a typed, purpose-scoped underwriting task; restricted values remain in evidence storage."))
             .execute(&mut *transaction).await?;
        }

        let recommendation = &prepared.analysis.agent_recommendation;
        sqlx::query(
            "INSERT INTO apta_decisioning.agent_recommendations \
             (recommendation_id,decision_input_id,application_id,agent_run_id,agent_code,agent_definition_version, \
              tool_manifest_version,policy_bundle_version,model_manifest_version,recommended_outcome,concise_rationale, \
              proposed_conditions,adverse_action_reason_codes,unsupported_claims,human_review_required, \
              recommendation_commitment_sha256,analysis_snapshot,created_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)",
        ).bind(&recommendation.recommendation_id).bind(&prepared.analysis.decision_input_id)
         .bind(&prepared.command.application_id).bind(&recommendation.agent_run_id).bind(&recommendation.agent_code)
         .bind(&recommendation.agent_definition_version).bind(&recommendation.tool_manifest_version)
         .bind(&recommendation.policy_bundle_version).bind(&recommendation.model_manifest_version)
         .bind(outcome_label(&recommendation.recommended_outcome)).bind(&recommendation.concise_rationale)
         .bind(serde_json::to_value(&recommendation.proposed_conditions)?)
         .bind(serde_json::to_value(&recommendation.adverse_action_reason_codes)?)
         .bind(serde_json::to_value(&recommendation.unsupported_claims)?)
         .bind(recommendation.human_review_required).bind(recommendation.commitment.as_str())
         .bind(serde_json::to_value(&prepared.analysis)?).bind(recommendation.created_at)
         .execute(&mut *transaction).await?;

        sqlx::query(
            "INSERT INTO apta_decisioning.underwriting_decisions \
             (decision_id,application_id,decision_version,disposition,authority_type,recommended_by_agent_run_id, \
              decision_summary,policy_version,evidence_manifest_sha256,decision_status,created_at,decision_input_id, \
              recommendation_id,decision_commitment_sha256,authority_snapshot) \
             VALUES ($1,$2,$3,$4,'agent_recommendation',$5,$6,$7,$8,'pending_review',$9,$10,$11,$12,$13)",
        ).bind(&prepared.analysis.decision_id).bind(&prepared.command.application_id)
         .bind(prepared.analysis.decision_version as i32).bind(outcome_disposition(&recommendation.recommended_outcome))
         .bind(&recommendation.agent_run_id).bind(&recommendation.concise_rationale)
         .bind(&recommendation.policy_bundle_version).bind(strip_sha256(prepared.analysis.evidence_commitment.as_str())?)
         .bind(recommendation.created_at).bind(&prepared.analysis.decision_input_id).bind(&recommendation.recommendation_id)
         .bind(recommendation.commitment.as_str()).bind(serde_json::to_value(&prepared.agent_authority)?)
         .execute(&mut *transaction).await?;

        for (index, finding) in prepared.analysis.policy_findings.iter().enumerate() {
            sqlx::query(
                "INSERT INTO apta_decisioning.decision_factors \
                 (decision_id,factor_sequence,factor_code,factor_category,factor_description,policy_rule_id, \
                  observed_value,threshold_value,evidence_refs,adverse_action_reason) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,FALSE)",
            ).bind(&prepared.analysis.decision_id).bind((index + 1) as i16).bind(&finding.finding_code)
             .bind(finding_category(&finding.finding_code)).bind(&finding.explanation).bind(&finding.rule_id)
             .bind(&finding.observed_value).bind(&finding.threshold_value).bind(serde_json::to_value(&finding.evidence_refs)?)
             .execute(&mut *transaction).await?;
        }

        insert_decision_receipt(
            &mut transaction,
            &prepared.analysis.receipt,
            Some(&prepared.source.application_version_id),
            &prepared.analysis.decision_id,
        )
        .await?;
        insert_domain_event_and_outbox(
            &mut transaction,
            &prepared.event,
            prepared.event_commitment.as_str(),
            &prepared.outbox_id,
            &prepared.analysis.receipt,
        )
        .await?;
        sqlx::query(
            "UPDATE apta_core.applications SET workflow_stage='decision_review',stage_entered_at=$2, \
             aggregate_version=$3,underwriting_version=1,updated_at=$2 WHERE application_id=$1",
        ).bind(&prepared.command.application_id).bind(prepared.command.evaluated_at)
         .bind(prepared.analysis.aggregate_version as i64).execute(&mut *transaction).await?;
        sqlx::query(
            "UPDATE apta_agent.workflow_instances SET workflow_status='paused',current_step='human_authority', \
             last_heartbeat_at=$2 WHERE workflow_id=$1",
        ).bind(workflow_id).bind(prepared.command.evaluated_at).execute(&mut *transaction).await?;
        sqlx::query(
            "INSERT INTO apta_agent.human_tasks \
             (task_id,workflow_id,application_id,task_type,required_role,task_status,reason,due_at,created_at,expected_decision_version) \
             VALUES ($1,$2,$3,'underwriting_authority','underwriter','open',$4,$5,$6,2)",
        ).bind(format!("task:{}:human-authority:v1", prepared.command.application_id)).bind(workflow_id)
         .bind(&prepared.command.application_id).bind("Agent recommendation requires accountable human lending authority.")
         .bind(prepared.command.evaluated_at + chrono::Duration::hours(24)).bind(prepared.command.evaluated_at)
         .execute(&mut *transaction).await?;
        sqlx::query(
            "UPDATE apta_decisioning.decision_command_idempotency SET result_type='recommendation',result_id=$2,completed_at=$3 WHERE idempotency_key=$1",
        ).bind(&prepared.command.idempotency_key).bind(&recommendation.recommendation_id).bind(prepared.command.evaluated_at)
         .execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(UnderwritingCommitOutcome::Committed {
            result_id: recommendation.recommendation_id.clone(),
        })
    }

    async fn persist_determination(
        &self,
        prepared: &PreparedHumanDetermination,
    ) -> Result<UnderwritingCommitOutcome, StorageError> {
        let mut transaction = self.pool.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO apta_decisioning.decision_command_idempotency \
             (idempotency_key,action,application_id,principal_id,command_commitment_sha256,created_at) \
             VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
        ).bind(&prepared.command.idempotency_key).bind(HUMAN_DETERMINATION_ACTION)
         .bind(&prepared.command.application_id).bind(&prepared.command.principal_id)
         .bind(prepared.command_commitment.as_str()).bind(prepared.command.determined_at)
         .execute(&mut *transaction).await?;
        if inserted.rows_affected() == 0 {
            let row = sqlx::query("SELECT action,command_commitment_sha256,result_type,result_id FROM apta_decisioning.decision_command_idempotency WHERE idempotency_key=$1")
                .bind(&prepared.command.idempotency_key).fetch_one(&mut *transaction).await?;
            validate_idempotency(
                &row,
                HUMAN_DETERMINATION_ACTION,
                &prepared.command_commitment,
                "determination",
            )?;
            let result_id: Option<String> = row.try_get("result_id")?;
            transaction.rollback().await?;
            return result_id
                .map(|result_id| UnderwritingCommitOutcome::Duplicate { result_id })
                .ok_or_else(|| {
                    StorageError::UnderwritingIntegrity(
                        "determination command is still in progress".into(),
                    )
                });
        }
        let app = sqlx::query("SELECT aggregate_version,workflow_stage FROM apta_core.applications WHERE application_id=$1 FOR UPDATE")
            .bind(&prepared.command.application_id).fetch_optional(&mut *transaction).await?
            .ok_or_else(|| StorageError::UnderwritingNotFound(prepared.command.application_id.clone()))?;
        let current = app.try_get::<i64, _>("aggregate_version")? as u64;
        let stage: String = app.try_get("workflow_stage")?;
        if current != prepared.command.expected_version {
            return Err(StorageError::UnderwritingVersionConflict {
                expected: prepared.command.expected_version,
                current,
            });
        }
        if stage != "decision_review" {
            return Err(StorageError::UnderwritingStateConflict(stage));
        }
        if !matches!(
            prepared.determination.receipt.status,
            apta_domain::ReceiptStatus::Issued | apta_domain::ReceiptStatus::Reconciled
        ) || !prepared
            .determination
            .receipt
            .verification
            .as_ref()
            .is_some_and(|verification| verification.verified)
        {
            return Err(StorageError::UnderwritingIntegrity(
                "human determination requires a verified fail-closed receipt".into(),
            ));
        }
        let d = &prepared.determination;
        sqlx::query(
            "INSERT INTO apta_decisioning.underwriting_decisions \
             (decision_id,application_id,decision_version,disposition,authority_type,recommended_by_agent_run_id, \
              decided_by_user_id,decision_summary,policy_version,evidence_manifest_sha256,decision_status,decided_at,created_at, \
              decision_input_id,recommendation_id,supersedes_decision_id,decision_commitment_sha256,authority_snapshot, \
              override_applied,override_reason_code,override_rationale) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'final',$11,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
        ).bind(&d.decision_id).bind(&prepared.command.application_id).bind(d.decision_version as i32)
         .bind(outcome_disposition(&d.outcome)).bind(if d.override_applied { "dual_control" } else { "human_underwriter" })
         .bind(&prepared.analysis.agent_recommendation.agent_run_id).bind(&prepared.command.principal_id).bind(&d.rationale)
         .bind(&prepared.analysis.agent_recommendation.policy_bundle_version)
         .bind(strip_sha256(prepared.analysis.evidence_commitment.as_str())?).bind(d.determined_at)
         .bind(&prepared.analysis.decision_input_id).bind(&prepared.analysis.agent_recommendation.recommendation_id)
         .bind(&d.supersedes_decision_id).bind(d.determination_commitment.as_str())
         .bind(serde_json::to_value(&d.authority)?).bind(d.override_applied)
         .bind(&d.override_reason_code).bind(&d.override_rationale).execute(&mut *transaction).await?;
        sqlx::query(
            "INSERT INTO apta_decisioning.human_determinations \
             (determination_id,decision_id,recommendation_id,application_id,outcome,rationale,adverse_action_reason_codes, \
              authority_snapshot,override_applied,determination_commitment_sha256,determination_snapshot,determined_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
        ).bind(&d.determination_id).bind(&d.decision_id).bind(&prepared.analysis.agent_recommendation.recommendation_id)
         .bind(&prepared.command.application_id).bind(outcome_label(&d.outcome)).bind(&d.rationale)
         .bind(serde_json::to_value(&prepared.command.adverse_action_reason_codes)?)
         .bind(serde_json::to_value(&d.authority)?).bind(d.override_applied).bind(d.determination_commitment.as_str())
         .bind(serde_json::to_value(d)?).bind(d.determined_at).execute(&mut *transaction).await?;
        for (index, condition) in d.conditions.iter().enumerate() {
            sqlx::query(
                "INSERT INTO apta_decisioning.conditions \
                 (condition_id,application_id,decision_id,condition_code,title,description,timing,condition_status, \
                  owner_role,waiver_authority,source_rule_id,evidence_refs,resubmission_required) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,'requested',$8,'senior_underwriter',$9,$10,FALSE)",
            ).bind(format!("condition:{}:{}", d.determination_id, index + 1)).bind(&prepared.command.application_id)
             .bind(&d.decision_id).bind(&condition.condition_code).bind(&condition.title).bind(&condition.description)
             .bind(&condition.timing).bind(&condition.owner_role).bind(&condition.source_rule_id)
             .bind(serde_json::to_value(&condition.evidence_refs)?).execute(&mut *transaction).await?;
        }
        insert_decision_receipt(
            &mut transaction,
            &d.receipt,
            Some(&prepared.analysis.application_version_id),
            &d.decision_id,
        )
        .await?;
        insert_domain_event_and_outbox(
            &mut transaction,
            &prepared.event,
            prepared.event_commitment.as_str(),
            &prepared.outbox_id,
            &d.receipt,
        )
        .await?;
        let stage = outcome_stage(&d.outcome);
        let application_status = match d.outcome {
            apta_domain::UnderwritingOutcome::Deny => "declined",
            apta_domain::UnderwritingOutcome::Approve
            | apta_domain::UnderwritingOutcome::ApproveWithConditions => "approved",
            apta_domain::UnderwritingOutcome::Suspend => "active",
        };
        sqlx::query("UPDATE apta_core.applications SET workflow_stage=$2,application_status=$3,stage_entered_at=$4,aggregate_version=$5,underwriting_version=2,updated_at=$4 WHERE application_id=$1")
            .bind(&prepared.command.application_id).bind(stage).bind(application_status).bind(d.determined_at)
            .bind(d.aggregate_version as i64).execute(&mut *transaction).await?;
        let workflow_id = &prepared.event.workflow_instance_id;
        sqlx::query("UPDATE apta_agent.workflow_instances SET workflow_status=$2,current_step='human_authority',completed_at=$3,last_heartbeat_at=$3 WHERE workflow_id=$1")
            .bind(workflow_id).bind(if matches!(d.outcome, apta_domain::UnderwritingOutcome::Suspend) { "paused" } else { "completed" })
            .bind(d.determined_at).execute(&mut *transaction).await?;
        sqlx::query("UPDATE apta_agent.human_tasks SET assigned_user_id=$2,task_status='approved',claimed_at=$3,decided_at=$3,decision_code=$4,rationale_commitment_sha256=$5 WHERE workflow_id=$1 AND task_type='underwriting_authority' AND task_status='open'")
            .bind(workflow_id).bind(&prepared.command.principal_id).bind(d.determined_at).bind(outcome_label(&d.outcome))
            .bind(strip_sha256(d.determination_commitment.as_str())?).execute(&mut *transaction).await?;
        sqlx::query("UPDATE apta_decisioning.decision_command_idempotency SET result_type='determination',result_id=$2,completed_at=$3 WHERE idempotency_key=$1")
            .bind(&prepared.command.idempotency_key).bind(&d.determination_id).bind(d.determined_at)
            .execute(&mut *transaction).await?;
        transaction.commit().await?;
        Ok(UnderwritingCommitOutcome::Committed {
            result_id: d.determination_id.clone(),
        })
    }
}

async fn insert_decision_receipt(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    record: &ReceiptRecord,
    application_version_id: Option<&str>,
    decision_id: &str,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO apta_evidence.receipt_records \
         (receipt_request_id,application_id,action,resource_type,resource_id,provider_code, \
          handling_mode,failure_policy,receipt_status,idempotency_key,request_commitment_sha256, \
          evidence_commitment_sha256,request_envelope,receipt_id,receipt_envelope,verification_result, \
          failure_code,created_at,updated_at,application_version_id,decision_id) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)",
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
    .bind(record.receipt.as_ref().map(|receipt| receipt.receipt_id.as_str()))
    .bind(record.receipt.as_ref().map(serde_json::to_value).transpose()?)
    .bind(record.verification.as_ref().map(serde_json::to_value).transpose()?)
    .bind(&record.failure_code)
    .bind(record.created_at)
    .bind(record.updated_at)
    .bind(application_version_id)
    .bind(decision_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn insert_domain_event_and_outbox<T: serde::Serialize>(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    event: &apta_domain::DomainEventEnvelope<T>,
    event_commitment: &str,
    outbox_id: &str,
    receipt: &ReceiptRecord,
) -> Result<(), StorageError> {
    let envelope = serde_json::to_value(event)?;
    sqlx::query(
        "INSERT INTO apta_core.domain_events \
         (event_id,event_type,aggregate_type,aggregate_id,aggregate_version,correlation_id,causation_id, \
          workflow_instance_id,principal_type,principal_id,authority_snapshot_id,data_classification, \
          event_envelope,event_commitment_sha256,receipt_status_at_commit,occurred_at,recorded_at) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)",
    )
    .bind(&event.event_id)
    .bind(&event.event_type)
    .bind(&event.aggregate_type)
    .bind(&event.aggregate_id)
    .bind(event.aggregate_version as i64)
    .bind(&event.correlation_id)
    .bind(&event.causation_id)
    .bind(&event.workflow_instance_id)
    .bind(principal_type_label(&event.principal.principal_type))
    .bind(&event.principal.id)
    .bind(&event.authority_snapshot_id)
    .bind(&event.data_classification)
    .bind(&envelope)
    .bind(event_commitment)
    .bind(receipt_status_label(&receipt.status))
    .bind(event.occurred_at)
    .bind(event.recorded_at)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "INSERT INTO apta_core.outbox_events \
         (outbox_id,event_id,aggregate_id,event_type,event_envelope,receipt_request_id,outbox_status, \
          attempt_count,available_at,created_at,updated_at) \
         VALUES ($1,$2,$3,$4,$5,$6,'pending',0,$7,$7,$7)",
    )
    .bind(outbox_id)
    .bind(&event.event_id)
    .bind(&event.aggregate_id)
    .bind(&event.event_type)
    .bind(envelope)
    .bind(&receipt.request.request_id)
    .bind(event.recorded_at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

fn fact_status_label(value: &apta_domain::FactStatus) -> &'static str {
    match value {
        apta_domain::FactStatus::Verified => "verified",
        apta_domain::FactStatus::Conflicting => "conflicting",
        apta_domain::FactStatus::Missing => "missing",
        apta_domain::FactStatus::Stale => "stale",
    }
}

fn policy_result_label(value: &apta_domain::PolicyFindingResult) -> &'static str {
    match value {
        apta_domain::PolicyFindingResult::Pass => "pass",
        apta_domain::PolicyFindingResult::Fail => "fail",
        apta_domain::PolicyFindingResult::ManualReview => "manual_review",
    }
}

fn aus_recommendation_label(value: &apta_domain::AusStyleRecommendation) -> &'static str {
    match value {
        apta_domain::AusStyleRecommendation::ApproveEligible => "approve_eligible",
        apta_domain::AusStyleRecommendation::ApproveIneligible => "approve_ineligible",
        apta_domain::AusStyleRecommendation::Refer => "refer",
        apta_domain::AusStyleRecommendation::Suspend => "suspend",
        apta_domain::AusStyleRecommendation::Deny => "deny",
    }
}

fn outcome_label(value: &apta_domain::UnderwritingOutcome) -> &'static str {
    match value {
        apta_domain::UnderwritingOutcome::Approve => "approve",
        apta_domain::UnderwritingOutcome::ApproveWithConditions => "approve_with_conditions",
        apta_domain::UnderwritingOutcome::Suspend => "suspend",
        apta_domain::UnderwritingOutcome::Deny => "deny",
    }
}

fn finding_category(code: &str) -> &'static str {
    if code.contains("CREDIT") {
        "credit"
    } else if code.contains("LTV") || code.contains("APPRAISAL") {
        "collateral"
    } else if code.contains("DTI") || code.contains("INCOME") {
        "capacity"
    } else if code.contains("ASSET") || code.contains("RESERVE") {
        "capital"
    } else {
        "compliance"
    }
}

fn workspace(
    actor: UnderwritingActor,
    source: &UnderwritingSourceData,
    latest_analysis: Option<UnderwritingAnalysisPackage>,
    latest_determination: Option<HumanDetermination>,
) -> UnderwritingWorkspaceView {
    UnderwritingWorkspaceView {
        actor,
        application_id: source.application_id.clone(),
        loan_number: source.loan_number.clone(),
        borrower_display_name: source.application_snapshot.borrower.display_name.clone(),
        property_address: source.application_snapshot.property.address.clone(),
        workflow_stage: source.workflow_stage.clone(),
        aggregate_version: source.aggregate_version,
        latest_analysis,
        latest_determination,
    }
}

fn verify_analysis_commit(
    source: &UnderwritingSourceData,
    prepared: &PreparedUnderwritingAnalysis,
) -> Result<(), StorageError> {
    if source.aggregate_version != prepared.command.expected_version {
        return Err(StorageError::UnderwritingVersionConflict {
            expected: prepared.command.expected_version,
            current: source.aggregate_version,
        });
    }
    if !matches!(source.workflow_stage.as_str(), "submitted" | "underwriting") {
        return Err(StorageError::UnderwritingStateConflict(
            source.workflow_stage.clone(),
        ));
    }
    prepared
        .analysis
        .validate_integrity()
        .map_err(|error| StorageError::UnderwritingIntegrity(error.to_string()))
}

fn submission_refs(
    snapshot: &SubmissionSnapshot,
    snapshot_commitment: String,
) -> Result<Vec<apta_domain::EvidenceRef>, StorageError> {
    let mut refs = snapshot
        .documents
        .iter()
        .map(|doc| doc.evidence_ref())
        .collect::<Vec<_>>();
    refs.push(apta_domain::EvidenceRef {
        id: format!(
            "application:{}:v{}",
            snapshot.application_id, snapshot.submission_version
        ),
        sha256: snapshot_commitment.trim_start_matches("sha256:").into(),
        source_kind: "application_snapshot".into(),
        version: snapshot.submission_version,
    });
    Ok(refs)
}

fn projected_housing_expense(
    principal_cents: i64,
    annual_rate_bps: i64,
    months: i64,
) -> Result<i64, StorageError> {
    let monthly_rate = annual_rate_bps as f64 / 10_000.0 / 12.0;
    let payment = principal_cents as f64 * monthly_rate * (1.0 + monthly_rate).powi(months as i32)
        / ((1.0 + monthly_rate).powi(months as i32) - 1.0);
    let taxes_and_insurance = principal_cents as f64 * 0.0175 / 12.0;
    let result = (payment + taxes_and_insurance).round();
    if !result.is_finite() || result <= 0.0 {
        return Err(StorageError::UnderwritingIntegrity(
            "invalid housing-expense calculation".into(),
        ));
    }
    Ok(result as i64)
}

fn outcome_stage(outcome: &apta_domain::UnderwritingOutcome) -> &'static str {
    match outcome {
        apta_domain::UnderwritingOutcome::Approve => "approved",
        apta_domain::UnderwritingOutcome::ApproveWithConditions => "conditionally_approved",
        apta_domain::UnderwritingOutcome::Suspend => "suspended",
        apta_domain::UnderwritingOutcome::Deny => "denied",
    }
}

fn outcome_disposition(outcome: &apta_domain::UnderwritingOutcome) -> &'static str {
    match outcome {
        apta_domain::UnderwritingOutcome::Approve => "approve",
        apta_domain::UnderwritingOutcome::ApproveWithConditions => "approve_with_conditions",
        apta_domain::UnderwritingOutcome::Suspend => "suspend",
        apta_domain::UnderwritingOutcome::Deny => "decline",
    }
}

fn principal_type_label(value: &PrincipalType) -> &'static str {
    match value {
        PrincipalType::Human => "human",
        PrincipalType::Service => "service",
        PrincipalType::Agent => "agent",
    }
}

fn strip_sha256(value: &str) -> Result<&str, StorageError> {
    value
        .strip_prefix("sha256:")
        .ok_or_else(|| StorageError::UnderwritingIntegrity("invalid sha256 commitment".into()))
}

async fn decision_idempotency(
    pool: &sqlx::PgPool,
    key: &str,
) -> Result<Option<sqlx::postgres::PgRow>, StorageError> {
    Ok(sqlx::query("SELECT action, command_commitment_sha256, result_type, result_id FROM apta_decisioning.decision_command_idempotency WHERE idempotency_key = $1")
        .bind(key).fetch_optional(pool).await?)
}

fn validate_idempotency(
    row: &sqlx::postgres::PgRow,
    action: &str,
    commitment: &Sha256Commitment,
    result_type: &str,
) -> Result<(), StorageError> {
    if row.try_get::<String, _>("action")? != action
        || row.try_get::<String, _>("command_commitment_sha256")? != commitment.as_str()
        || row.try_get::<Option<String>, _>("result_type")?.as_deref() != Some(result_type)
    {
        return Err(StorageError::UnderwritingIdempotencyConflict);
    }
    Ok(())
}

pub fn synthetic_underwriting_source() -> UnderwritingSourceData {
    let submitted_at = Utc.with_ymd_and_hms(2026, 8, 9, 20, 0, 0).single().unwrap();
    let draft = crate::synthetic_submission_draft();
    let snapshot = draft.immutable_snapshot("submission:app_submit_001:v1".into(), submitted_at);
    let snapshot_commitment = canonical_commitment(&snapshot).unwrap();
    let source_evidence_refs =
        submission_refs(&snapshot, snapshot_commitment.as_str().into()).unwrap();
    let evidence_commitment = canonical_evidence_commitment(&source_evidence_refs).unwrap();
    UnderwritingSourceData {
        application_id: "app_submit_001".into(),
        loan_number: "APT-10502".into(),
        workflow_stage: "submitted".into(),
        aggregate_version: 2,
        application_version_id: snapshot.submission_id.clone(),
        application_snapshot: snapshot,
        application_snapshot_commitment: snapshot_commitment,
        submission_evidence_manifest_id: "manifest:app_submit_001:submission:v1".into(),
        submission_evidence_commitment: evidence_commitment,
        loan_amount_cents: 105_000_000,
        contract_price_cents: 140_000_000,
        appraised_value_cents: 142_000_000,
        gross_monthly_income_cents: 2_400_000,
        monthly_debt_cents: 136_000,
        projected_housing_expense_cents: 818_000,
        eligible_assets_cents: 57_740_000,
        cash_to_close_cents: 35_000_000,
        appraisal_review_status: "pass".into(),
        insurance_status: "pending".into(),
        credit: CreditSourceSnapshot {
            experian_score: 742,
            equifax_score: 735,
            transunion_score: 748,
            representative_score: 742,
            combined_monthly_debt_cents: 136_000,
            pulled_at: Utc
                .with_ymd_and_hms(2026, 8, 7, 16, 15, 0)
                .single()
                .unwrap(),
            fraud_alert: false,
            freeze_clear: true,
        },
        product_policy: ProductPolicySnapshot {
            product_code: "CONF-HB-30FX".into(),
            product_name: "Conventional High-Balance 30-Year Fixed".into(),
            policy_version: "credit-policy-2026.3".into(),
            active: true,
            min_credit_score: 680,
            max_ltv_bps: 9_000,
            max_dti_bps: 4_500,
            min_loan_cents: 83_275_001,
            max_loan_cents: 120_975_000,
        },
        source_evidence_refs,
        conflicting_fact_codes: Vec::new(),
    }
}
