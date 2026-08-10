use apta_domain::{
    AgentRecommendation, AusStyleEvaluation, AusStyleRecommendation, AuthoritySnapshot,
    CommitmentRef, DataClassification, DeterministicCalculation, DomainEventEnvelope, EvidenceRef,
    FactStatus, HUMAN_DETERMINATION_ACTION, HUMAN_DETERMINATION_EVENT, HumanDetermination,
    HumanDeterminationCommand, HumanUnderwritingDeterminedV1, OutboxStatus, PolicyFinding,
    PolicyFindingResult, PreparedHumanDetermination, PreparedUnderwritingAnalysis, PrincipalRef,
    PrincipalType, ProposedCondition, ReceiptFailurePolicy, ReceiptHandling, ReceiptRecord,
    ReceiptRequest, ReceiptStatus, ReceiptSubject, RunUnderwritingCommand,
    UNDERWRITING_EVALUATE_ACTION, UNDERWRITING_RECOMMENDATION_EVENT, UnderwritingAnalysisPackage,
    UnderwritingCommitOutcome, UnderwritingOutcome, UnderwritingRecommendationCreatedV1,
    UnderwritingSourceData, UnderwritingValidationError, UnderwritingWorkspaceView,
    VerificationResult, VerificationStatus, VerifiedFact, adverse_action_reason,
    canonical_commitment, canonical_evidence_commitment, rounded_ratio_bps,
};
use chrono::{Duration, Utc};
use serde_json::json;

use super::{LoanEngine, OrchestratorError};

impl LoanEngine {
    pub async fn underwriting_workspace(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<UnderwritingWorkspaceView, OrchestratorError> {
        Ok(self
            .repository
            .underwriting_workspace(application_id, principal_id)
            .await?)
    }

    pub async fn run_underwriting(
        &self,
        command: RunUnderwritingCommand,
    ) -> Result<UnderwritingAnalysisPackage, OrchestratorError> {
        let command_commitment = canonical_commitment(&command.commitment_material())?;
        if let Some(result) = self
            .repository
            .analysis_by_idempotency(&command.idempotency_key, &command_commitment)
            .await?
        {
            return Ok(result);
        }
        let (actor, source) = self
            .repository
            .underwriting_source(&command.application_id, &command.principal_id)
            .await?;
        if !actor.can_run_evaluation {
            return Err(UnderwritingValidationError::UnauthorizedEvaluation.into());
        }
        source.validate(command.expected_version, command.evaluated_at)?;

        let prepared = prepare_analysis(
            source,
            actor,
            command,
            command_commitment,
            self.receipt_provider.provider_code(),
        )?;
        let outcome = self
            .repository
            .commit_underwriting_analysis(&prepared)
            .await?;
        let recommendation_id = match outcome {
            UnderwritingCommitOutcome::Committed { result_id } => result_id,
            UnderwritingCommitOutcome::Duplicate { result_id } => {
                let mut result = self.repository.underwriting_analysis(&result_id).await?;
                result.idempotent_replay = true;
                return Ok(result);
            }
        };

        let mut receipt = prepared.analysis.receipt;
        match self.receipt_provider.issue_receipt(&receipt.request).await {
            Ok(issued) => {
                let verification = self
                    .receipt_provider
                    .verify_receipt(&issued)
                    .await
                    .unwrap_or_else(|error| VerificationResult {
                        receipt_id: issued.receipt_id.clone(),
                        provider: self.receipt_provider.provider_code().into(),
                        status: VerificationStatus::ProviderUnavailable,
                        verified: false,
                        checked_at: Utc::now(),
                        failure_codes: vec![error.safe_code().into()],
                    });
                receipt.mark_issued(issued, verification)?;
            }
            Err(error) => receipt.mark_issuance_failed(error.safe_code(), Utc::now())?,
        }
        self.repository.upsert_receipt_record(receipt).await?;
        self.repository
            .underwriting_analysis(&recommendation_id)
            .await
            .map_err(Into::into)
    }

    pub async fn determine_underwriting(
        &self,
        command: HumanDeterminationCommand,
    ) -> Result<HumanDetermination, OrchestratorError> {
        let command_commitment = canonical_commitment(&command.commitment_material())?;
        if let Some(result) = self
            .repository
            .determination_by_idempotency(&command.idempotency_key, &command_commitment)
            .await?
        {
            return Ok(result);
        }
        let workspace = self
            .repository
            .underwriting_workspace(&command.application_id, &command.principal_id)
            .await?;
        let analysis = workspace.latest_analysis.ok_or_else(|| {
            apta_storage::StorageError::UnderwritingStateConflict(
                "underwriting recommendation has not been created".into(),
            )
        })?;
        analysis.validate_integrity()?;
        command.validate(&workspace.actor, &analysis.agent_recommendation)?;

        let mut prepared = prepare_determination(
            analysis,
            workspace.actor,
            command,
            command_commitment,
            self.receipt_provider.provider_code(),
        )?;
        let issued = self
            .receipt_provider
            .issue_receipt(&prepared.determination.receipt.request)
            .await
            .map_err(|error| {
                OrchestratorError::ReceiptRequiredUnavailable(error.safe_code().into())
            })?;
        let verification = self
            .receipt_provider
            .verify_receipt(&issued)
            .await
            .map_err(|error| {
                OrchestratorError::ReceiptRequiredUnavailable(error.safe_code().into())
            })?;
        if !verification.verified {
            return Err(OrchestratorError::ReceiptRequiredUnavailable(
                verification.failure_codes.join(","),
            ));
        }
        prepared
            .determination
            .receipt
            .mark_issued(issued, verification)?;

        let outcome = self
            .repository
            .commit_human_determination(&prepared)
            .await?;
        match outcome {
            UnderwritingCommitOutcome::Committed { result_id } => self
                .repository
                .human_determination(&result_id)
                .await
                .map_err(Into::into),
            UnderwritingCommitOutcome::Duplicate { result_id } => {
                let mut result = self.repository.human_determination(&result_id).await?;
                result.idempotent_replay = true;
                Ok(result)
            }
        }
    }

    pub async fn reconcile_underwriting_receipt(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<UnderwritingAnalysisPackage, OrchestratorError> {
        let workspace = self
            .repository
            .underwriting_workspace(application_id, principal_id)
            .await?;
        if !workspace.actor.can_reconcile_receipt {
            return Err(OrchestratorError::ReceiptReconciliationForbidden);
        }
        let mut analysis = workspace.latest_analysis.ok_or_else(|| {
            apta_storage::StorageError::UnderwritingNotFound(application_id.into())
        })?;
        if matches!(
            analysis.receipt.status,
            ReceiptStatus::Issued | ReceiptStatus::Reconciled
        ) {
            return Ok(analysis);
        }
        if !matches!(
            analysis.receipt.status,
            ReceiptStatus::Pending
                | ReceiptStatus::IssuanceFailed
                | ReceiptStatus::VerificationFailed
        ) {
            return Err(OrchestratorError::ReceiptNotReconciliable(
                analysis.receipt.status,
            ));
        }
        let issued = self
            .receipt_provider
            .issue_receipt(&analysis.receipt.request)
            .await
            .map_err(|error| {
                OrchestratorError::ReceiptRequiredUnavailable(error.safe_code().into())
            })?;
        let verification = self
            .receipt_provider
            .verify_receipt(&issued)
            .await
            .map_err(|error| {
                OrchestratorError::ReceiptRequiredUnavailable(error.safe_code().into())
            })?;
        if analysis.receipt.status == ReceiptStatus::Pending {
            analysis.receipt.mark_issued(issued, verification)?;
        } else {
            analysis.receipt.mark_reconciled(issued, verification)?;
        }
        self.repository
            .upsert_receipt_record(analysis.receipt.clone())
            .await?;
        self.repository
            .underwriting_analysis(&analysis.agent_recommendation.recommendation_id)
            .await
            .map_err(Into::into)
    }
}

fn prepare_analysis(
    source: UnderwritingSourceData,
    requester: apta_domain::UnderwritingActor,
    command: RunUnderwritingCommand,
    command_commitment: apta_domain::Sha256Commitment,
    receipt_provider: &str,
) -> Result<PreparedUnderwritingAnalysis, OrchestratorError> {
    let input_commitment = canonical_commitment(&source)?;
    let decision_input_id = format!("decision-input:{}:v1", source.application_id);
    let facts = verified_facts(&source, &decision_input_id, command.evaluated_at)?;
    let calculations =
        deterministic_calculations(&source, &facts, &decision_input_id, command.evaluated_at)?;
    let policy_findings = policy_findings(
        &source,
        &calculations,
        &decision_input_id,
        command.evaluated_at,
    )?;
    let model = aus_evaluation(
        &policy_findings,
        &decision_input_id,
        &input_commitment,
        command.evaluated_at,
    )?;
    let recommendation = recommendation(&source, &policy_findings, &model, command.evaluated_at)?;

    let mut evidence_refs = source.source_evidence_refs.clone();
    evidence_refs.extend(facts.iter().map(|fact| {
        evidence_from_commitment(&fact.verified_fact_id, "verified_fact", 1, &fact.commitment)
    }));
    evidence_refs.extend(calculations.iter().map(|calc| {
        evidence_from_commitment(
            &calc.calculation_id,
            "deterministic_calculation",
            1,
            &calc.commitment,
        )
    }));
    evidence_refs.extend(policy_findings.iter().map(|finding| {
        evidence_from_commitment(
            &finding.policy_evaluation_id,
            "policy_finding",
            1,
            &finding.commitment,
        )
    }));
    evidence_refs.push(evidence_from_commitment(
        &model.model_evaluation_id,
        "aus_style_output",
        1,
        &model.commitment,
    ));
    let evidence_commitment = canonical_evidence_commitment(&evidence_refs)?;
    let evidence_manifest_id = format!("manifest:{}:underwriting:v1", source.application_id);
    let aggregate_version = source.aggregate_version + 1;
    let decision_id = format!("decision:{}:recommendation:v1", source.application_id);
    let recommendation_id = recommendation.recommendation_id.clone();
    let workflow_id = format!(
        "workflow:{}:submission:v{}",
        source.application_id, source.application_snapshot.submission_version
    );
    let agent_authority = AuthoritySnapshot {
        authority_snapshot_id: format!("authority:{}:decision-agent:v1", source.application_id),
        principal: PrincipalRef::new(PrincipalType::Agent, "decision_agent")?,
        action: UNDERWRITING_EVALUATE_ACTION.into(),
        resource_type: "mortgage_application".into(),
        resource_id: source.application_id.clone(),
        permissions: vec![
            "recommendation.create".into(),
            "evidence.read_committed".into(),
        ],
        delegated_by: Some(requester.principal.clone()),
        assurance_level: "apta-agent-workload-identity".into(),
        authority_version: "apta-underwriting-authz-2026.3".into(),
        resolved_at: command.evaluated_at,
        expires_at: Some(command.evaluated_at + Duration::minutes(10)),
    };
    let requester_authority = AuthoritySnapshot {
        authority_snapshot_id: format!("authority:{}:evaluation-request:v1", source.application_id),
        principal: requester.principal,
        action: UNDERWRITING_EVALUATE_ACTION.into(),
        resource_type: "mortgage_application".into(),
        resource_id: source.application_id.clone(),
        permissions: vec!["underwriting.evaluate".into()],
        delegated_by: None,
        assurance_level: requester.assurance_level,
        authority_version: "apta-underwriting-authz-2026.3".into(),
        resolved_at: command.evaluated_at,
        expires_at: Some(command.evaluated_at + Duration::minutes(10)),
    };
    let payload = UnderwritingRecommendationCreatedV1 {
        decision_input_id: decision_input_id.clone(),
        recommendation_id: recommendation_id.clone(),
        recommendation_commitment: recommendation.commitment.clone(),
        recommended_outcome: recommendation.recommended_outcome.clone(),
        policy_bundle_version: recommendation.policy_bundle_version.clone(),
        model_manifest_version: recommendation.model_manifest_version.clone(),
        evidence_manifest_id: evidence_manifest_id.clone(),
        evidence_commitment: evidence_commitment.clone(),
        human_review_required: true,
    };
    let event = DomainEventEnvelope {
        event_id: format!("event:{}:recommendation:v1", source.application_id),
        event_type: UNDERWRITING_RECOMMENDATION_EVENT.into(),
        occurred_at: command.evaluated_at,
        recorded_at: command.evaluated_at,
        tenant_id: "apta-local-synthetic".into(),
        product: "mortgage_origination".into(),
        aggregate_type: "mortgage_application".into(),
        aggregate_id: source.application_id.clone(),
        aggregate_version,
        correlation_id: command.correlation_id.clone(),
        causation_id: command.idempotency_key.clone(),
        workflow_instance_id: workflow_id,
        principal: agent_authority.principal.clone(),
        authority_snapshot_id: agent_authority.authority_snapshot_id.clone(),
        data_classification: "restricted".into(),
        payload,
        evidence_refs: evidence_refs.clone(),
        policy_refs: vec![source.product_policy.policy_version.clone()],
        model_refs: vec![model.model_manifest_version.clone()],
        receipt_status: ReceiptStatus::Pending,
    };
    let event_commitment = canonical_commitment(&event)?;
    let receipt_request = ReceiptRequest {
        request_id: format!("receipt-request:{recommendation_id}"),
        receipt_version: "1".into(),
        idempotency_key: format!("receipt:{recommendation_id}"),
        correlation_id: command.correlation_id.clone(),
        subject: ReceiptSubject {
            action: UNDERWRITING_EVALUATE_ACTION.into(),
            resource_type: "mortgage_application".into(),
            resource_id: source.application_id.clone(),
        },
        principal: agent_authority.principal.clone(),
        authority: agent_authority.clone(),
        data_classification: DataClassification::Restricted,
        evidence_refs,
        evidence_commitment: evidence_commitment.clone(),
        input_commitments: vec![
            CommitmentRef::new("underwriting_command", command_commitment.clone()),
            CommitmentRef::new("decision_input", input_commitment.clone()),
            CommitmentRef::new(
                "submission_snapshot",
                source.application_snapshot_commitment.clone(),
            ),
        ],
        output_commitments: vec![
            CommitmentRef::new("agent_recommendation", recommendation.commitment.clone()),
            CommitmentRef::new("recommendation_event", event_commitment.clone()),
        ],
        occurred_at: command.evaluated_at,
        previous_receipt: None,
    };
    let receipt = ReceiptRecord::pending(
        source.application_id.clone(),
        receipt_provider,
        ReceiptHandling::Asynchronous,
        ReceiptFailurePolicy::CommitThenReconcile,
        receipt_request,
    )?;
    let analysis = UnderwritingAnalysisPackage {
        application_id: source.application_id.clone(),
        loan_number: source.loan_number.clone(),
        decision_input_id,
        application_version_id: source.application_version_id.clone(),
        aggregate_version,
        decision_id,
        decision_version: 1,
        input_commitment,
        evidence_manifest_id,
        evidence_commitment,
        facts,
        calculations,
        policy_findings,
        model_evaluation: model,
        agent_recommendation: recommendation,
        event_id: event.event_id.clone(),
        outbox_status: OutboxStatus::Pending,
        receipt,
        idempotent_replay: false,
    };
    Ok(PreparedUnderwritingAnalysis {
        command,
        command_commitment,
        requester_authority,
        agent_authority,
        source,
        input_commitment: analysis.input_commitment.clone(),
        analysis,
        event,
        event_commitment,
        outbox_id: format!("outbox:{recommendation_id}"),
    })
}

fn prepare_determination(
    analysis: UnderwritingAnalysisPackage,
    actor: apta_domain::UnderwritingActor,
    command: HumanDeterminationCommand,
    command_commitment: apta_domain::Sha256Commitment,
    receipt_provider: &str,
) -> Result<PreparedHumanDetermination, OrchestratorError> {
    let version = analysis.decision_version + 1;
    let determination_id = format!("determination:{}:v{version}", analysis.application_id);
    let decision_id = format!("decision:{}:human:v{version}", analysis.application_id);
    let override_applied = command.outcome != analysis.agent_recommendation.recommended_outcome;
    let authority = AuthoritySnapshot {
        authority_snapshot_id: format!(
            "authority:{}:human-decision:v{version}",
            analysis.application_id
        ),
        principal: actor.principal.clone(),
        action: HUMAN_DETERMINATION_ACTION.into(),
        resource_type: "mortgage_application".into(),
        resource_id: analysis.application_id.clone(),
        permissions: if override_applied {
            vec![
                "underwriting.determine".into(),
                "underwriting.override".into(),
            ]
        } else {
            vec!["underwriting.determine".into()]
        },
        delegated_by: None,
        assurance_level: actor.assurance_level,
        authority_version: "apta-underwriting-authz-2026.3".into(),
        resolved_at: command.determined_at,
        expires_at: Some(command.determined_at + Duration::minutes(5)),
    };
    let reasons = command
        .adverse_action_reason_codes
        .iter()
        .filter_map(|code| adverse_action_reason(code))
        .collect::<Vec<_>>();
    let conditions = if command.outcome == UnderwritingOutcome::ApproveWithConditions {
        analysis.agent_recommendation.proposed_conditions.clone()
    } else {
        Vec::new()
    };
    let commitment = canonical_commitment(&json!({
        "application_id": analysis.application_id,
        "recommendation_commitment": analysis.agent_recommendation.commitment,
        "outcome": command.outcome,
        "rationale": command.rationale,
        "adverse_action_reason_codes": command.adverse_action_reason_codes,
        "condition_codes": conditions.iter().map(|c| c.condition_code.as_str()).collect::<Vec<_>>(),
        "authority_snapshot": authority,
        "override_applied": override_applied,
        "override_reason_code": command.override_reason_code,
        "override_rationale": command.override_rationale,
        "determined_at": command.determined_at,
    }))?;
    let payload = HumanUnderwritingDeterminedV1 {
        determination_id: determination_id.clone(),
        decision_id: decision_id.clone(),
        supersedes_decision_id: analysis.decision_id.clone(),
        determination_commitment: commitment.clone(),
        outcome: command.outcome.clone(),
        adverse_action_reason_codes: command.adverse_action_reason_codes.clone(),
        condition_codes: conditions
            .iter()
            .map(|c| c.condition_code.clone())
            .collect(),
        override_applied,
    };
    let event = DomainEventEnvelope {
        event_id: format!(
            "event:{}:human-determination:v{version}",
            analysis.application_id
        ),
        event_type: HUMAN_DETERMINATION_EVENT.into(),
        occurred_at: command.determined_at,
        recorded_at: command.determined_at,
        tenant_id: "apta-local-synthetic".into(),
        product: "mortgage_origination".into(),
        aggregate_type: "mortgage_application".into(),
        aggregate_id: analysis.application_id.clone(),
        aggregate_version: command.expected_version + 1,
        correlation_id: command.correlation_id.clone(),
        causation_id: command.idempotency_key.clone(),
        workflow_instance_id: format!("workflow:{}:submission:v1", analysis.application_id),
        principal: actor.principal.clone(),
        authority_snapshot_id: authority.authority_snapshot_id.clone(),
        data_classification: "restricted".into(),
        payload,
        evidence_refs: analysis.receipt.request.evidence_refs.clone(),
        policy_refs: vec![analysis.agent_recommendation.policy_bundle_version.clone()],
        model_refs: vec![analysis.agent_recommendation.model_manifest_version.clone()],
        receipt_status: ReceiptStatus::Issued,
    };
    let event_commitment = canonical_commitment(&event)?;
    let receipt_request = ReceiptRequest {
        request_id: format!("receipt-request:{determination_id}"),
        receipt_version: "1".into(),
        idempotency_key: format!("receipt:{determination_id}"),
        correlation_id: command.correlation_id.clone(),
        subject: ReceiptSubject {
            action: HUMAN_DETERMINATION_ACTION.into(),
            resource_type: "mortgage_application".into(),
            resource_id: analysis.application_id.clone(),
        },
        principal: actor.principal,
        authority: authority.clone(),
        data_classification: DataClassification::Restricted,
        evidence_refs: analysis.receipt.request.evidence_refs.clone(),
        evidence_commitment: analysis.evidence_commitment.clone(),
        input_commitments: vec![
            CommitmentRef::new("human_determination_command", command_commitment.clone()),
            CommitmentRef::new(
                "agent_recommendation",
                analysis.agent_recommendation.commitment.clone(),
            ),
        ],
        output_commitments: vec![
            CommitmentRef::new("human_determination", commitment.clone()),
            CommitmentRef::new("determination_event", event_commitment.clone()),
        ],
        occurred_at: command.determined_at,
        previous_receipt: analysis
            .receipt
            .receipt
            .as_ref()
            .map(|receipt| receipt.receipt_id.clone()),
    };
    let receipt = ReceiptRecord::pending(
        analysis.application_id.clone(),
        receipt_provider,
        ReceiptHandling::Synchronous,
        ReceiptFailurePolicy::FailClosed,
        receipt_request,
    )?;
    let determination = HumanDetermination {
        determination_id: determination_id.clone(),
        decision_id,
        supersedes_decision_id: analysis.decision_id.clone(),
        decision_version: version,
        aggregate_version: command.expected_version + 1,
        outcome: command.outcome.clone(),
        rationale: command.rationale.clone(),
        adverse_action_reasons: reasons,
        conditions,
        authority,
        override_applied,
        override_reason_code: command.override_reason_code.clone(),
        override_rationale: command.override_rationale.clone(),
        determination_commitment: commitment,
        event_id: event.event_id.clone(),
        outbox_status: OutboxStatus::Pending,
        receipt,
        determined_at: command.determined_at,
        idempotent_replay: false,
    };
    Ok(PreparedHumanDetermination {
        command,
        command_commitment,
        analysis,
        determination,
        event,
        event_commitment,
        outbox_id: format!("outbox:{determination_id}"),
    })
}

fn verified_facts(
    source: &UnderwritingSourceData,
    prefix: &str,
    at: chrono::DateTime<Utc>,
) -> Result<Vec<VerifiedFact>, OrchestratorError> {
    let credit_ref =
        derived_source_ref("tri-merge-credit", &source.application_id, &source.credit)?;
    let appraisal_ref = derived_source_ref(
        "appraisal",
        &source.application_id,
        &json!({"value":source.appraised_value_cents,"review":source.appraisal_review_status}),
    )?;
    let source_ref = source.source_evidence_refs.last().cloned().ok_or_else(|| {
        UnderwritingValidationError::MissingEvidence(vec!["submission_snapshot".into()])
    })?;
    let specifications = vec![
        (
            "representative_credit_score",
            "credit",
            format!(
                "{} / {} / {}; representative {}",
                source.credit.experian_score,
                source.credit.equifax_score,
                source.credit.transunion_score,
                source.credit.representative_score
            ),
            Some(source.credit.representative_score as i64),
            "fico_score",
            vec![credit_ref],
        ),
        (
            "qualifying_monthly_income",
            "capacity",
            "Verified qualifying income · value withheld".into(),
            Some(source.gross_monthly_income_cents),
            "cents",
            vec![source_ref.clone()],
        ),
        (
            "monthly_obligations",
            "capacity",
            "Verified bureau obligations · value withheld".into(),
            Some(source.monthly_debt_cents),
            "cents",
            vec![source_ref.clone()],
        ),
        (
            "projected_housing_expense",
            "capacity",
            "Calculated housing expense · value withheld".into(),
            Some(source.projected_housing_expense_cents),
            "cents",
            vec![source_ref.clone()],
        ),
        (
            "loan_amount",
            "collateral",
            "Requested principal · value withheld".into(),
            Some(source.loan_amount_cents),
            "cents",
            vec![source_ref.clone()],
        ),
        (
            "appraised_value",
            "collateral",
            "Independent appraisal · value withheld".into(),
            Some(source.appraised_value_cents),
            "cents",
            vec![appraisal_ref],
        ),
        (
            "eligible_assets",
            "capital",
            "Verified eligible assets · value withheld".into(),
            Some(source.eligible_assets_cents),
            "cents",
            vec![source_ref.clone()],
        ),
        (
            "insurance_binder",
            "documentation",
            format!("Hazard insurance status: {}", source.insurance_status),
            None,
            "status",
            vec![source_ref],
        ),
    ];
    specifications
        .into_iter()
        .enumerate()
        .map(|(index, (code, category, masked, value, unit, refs))| {
            let mut fact = VerifiedFact {
                verified_fact_id: format!("fact:{prefix}:{}", index + 1),
                fact_code: code.into(),
                category: category.into(),
                status: FactStatus::Verified,
                observed_value_masked: masked,
                normalized_value_integer: value,
                unit: unit.into(),
                source_evidence_refs: refs,
                verified_by: match category {
                    "credit" => "credit_agent",
                    "collateral" => "appraisal_agent",
                    "capital" => "asset_agent",
                    "documentation" => "compliance_agent",
                    _ => "income_agent",
                }
                .into(),
                verified_at: at,
                commitment: apta_domain::Sha256Commitment::from_bytes(b"pending"),
            };
            fact.commitment = fact.calculate_commitment()?;
            Ok(fact)
        })
        .collect::<Result<Vec<_>, UnderwritingValidationError>>()
        .map_err(Into::into)
}

fn deterministic_calculations(
    source: &UnderwritingSourceData,
    facts: &[VerifiedFact],
    prefix: &str,
    at: chrono::DateTime<Utc>,
) -> Result<Vec<DeterministicCalculation>, OrchestratorError> {
    let collateral = source
        .contract_price_cents
        .min(source.appraised_value_cents);
    let values = vec![
        (
            "ltv",
            rounded_ratio_bps(source.loan_amount_cents, collateral)?,
            "basis_points",
            vec!["loan_amount", "appraised_value"],
        ),
        (
            "dti",
            rounded_ratio_bps(
                source.monthly_debt_cents + source.projected_housing_expense_cents,
                source.gross_monthly_income_cents,
            )?,
            "basis_points",
            vec![
                "monthly_obligations",
                "projected_housing_expense",
                "qualifying_monthly_income",
            ],
        ),
        (
            "housing_ratio",
            rounded_ratio_bps(
                source.projected_housing_expense_cents,
                source.gross_monthly_income_cents,
            )?,
            "basis_points",
            vec!["projected_housing_expense", "qualifying_monthly_income"],
        ),
        (
            "reserves",
            (source.eligible_assets_cents - source.cash_to_close_cents).max(0)
                / source.projected_housing_expense_cents,
            "months",
            vec!["eligible_assets", "projected_housing_expense"],
        ),
    ];
    values
        .into_iter()
        .enumerate()
        .map(|(index, (code, result, unit, fact_codes))| {
            let ids = fact_codes
                .iter()
                .filter_map(|code| {
                    facts
                        .iter()
                        .find(|fact| fact.fact_code == *code)
                        .map(|fact| fact.verified_fact_id.clone())
                })
                .collect();
            let mut calc = DeterministicCalculation {
                calculation_id: format!("calculation:{prefix}:{}", index + 1),
                calculation_code: code.into(),
                calculation_version: "apta-ratios-2026.3".into(),
                result_integer: result,
                result_unit: unit.into(),
                rounding_rule: "integer_half_up".into(),
                input_fact_ids: ids,
                calculated_at: at,
                commitment: apta_domain::Sha256Commitment::from_bytes(b"pending"),
            };
            calc.commitment = calc.calculate_commitment()?;
            Ok(calc)
        })
        .collect::<Result<Vec<_>, UnderwritingValidationError>>()
        .map_err(Into::into)
}

fn policy_findings(
    source: &UnderwritingSourceData,
    calculations: &[DeterministicCalculation],
    prefix: &str,
    at: chrono::DateTime<Utc>,
) -> Result<Vec<PolicyFinding>, OrchestratorError> {
    let ltv = calculation(calculations, "ltv")?;
    let dti = calculation(calculations, "dti")?;
    let specs = vec![
        (
            "UW-CREDIT-001",
            "CREDIT_SCORE_ELIGIBLE",
            if source.credit.representative_score >= source.product_policy.min_credit_score {
                PolicyFindingResult::Pass
            } else {
                PolicyFindingResult::Fail
            },
            format!(
                "Representative score {}",
                source.credit.representative_score
            ),
            format!(">= {}", source.product_policy.min_credit_score),
            "Representative score satisfies the selected product floor.",
        ),
        (
            "UW-COLLATERAL-001",
            "LTV_ELIGIBLE",
            if ltv <= source.product_policy.max_ltv_bps {
                PolicyFindingResult::Pass
            } else {
                PolicyFindingResult::Fail
            },
            format!("{} bps", ltv),
            format!("<= {} bps", source.product_policy.max_ltv_bps),
            "Loan-to-value satisfies the selected product limit.",
        ),
        (
            "UW-CAPACITY-001",
            "DTI_ELIGIBLE",
            if dti <= source.product_policy.max_dti_bps {
                PolicyFindingResult::Pass
            } else {
                PolicyFindingResult::Fail
            },
            format!("{} bps", dti),
            format!("<= {} bps", source.product_policy.max_dti_bps),
            "Total debt-to-income satisfies the selected product limit.",
        ),
        (
            "UW-LOAN-001",
            "LOAN_AMOUNT_ELIGIBLE",
            if source.loan_amount_cents >= source.product_policy.min_loan_cents
                && source.loan_amount_cents <= source.product_policy.max_loan_cents
            {
                PolicyFindingResult::Pass
            } else {
                PolicyFindingResult::Fail
            },
            "Requested amount committed".into(),
            "Product amount range".into(),
            "Requested principal is within the high-balance product range.",
        ),
        (
            "UW-INSURANCE-001",
            "INSURANCE_BINDER_REQUIRED",
            if source.insurance_status == "clear" {
                PolicyFindingResult::Pass
            } else {
                PolicyFindingResult::ManualReview
            },
            source.insurance_status.clone(),
            "clear before funding".into(),
            "Hazard insurance must be verified before funding.",
        ),
    ];
    specs.into_iter().enumerate().map(|(index, (rule, code, result, observed, threshold, explanation))| {
        let material = json!({"rule_id":rule,"finding_code":code,"result":result,"observed":observed,"threshold":threshold,"policy_version":source.product_policy.policy_version,"evaluated_at":at});
        Ok(PolicyFinding { policy_evaluation_id: format!("policy:{prefix}:{}", index + 1), rule_id: rule.into(), finding_code: code.into(), result,
            explanation: explanation.into(), observed_value: observed, threshold_value: threshold, evidence_refs: source.source_evidence_refs.clone(),
            evaluated_at: at, commitment: canonical_commitment(&material)? })
    }).collect()
}

fn aus_evaluation(
    findings: &[PolicyFinding],
    prefix: &str,
    input: &apta_domain::Sha256Commitment,
    at: chrono::DateTime<Utc>,
) -> Result<AusStyleEvaluation, OrchestratorError> {
    let failed = findings
        .iter()
        .any(|finding| finding.result == PolicyFindingResult::Fail);
    let recommendation = if failed {
        AusStyleRecommendation::Refer
    } else {
        AusStyleRecommendation::ApproveEligible
    };
    let messages = findings
        .iter()
        .filter(|finding| finding.result != PolicyFindingResult::Pass)
        .map(|finding| finding.finding_code.clone())
        .collect::<Vec<_>>();
    let material = json!({"model":"aus-sim-2026.3","input":input,"recommendation":recommendation,"findings":messages,"at":at});
    Ok(AusStyleEvaluation {
        model_evaluation_id: format!("model:{prefix}:aus"),
        model_manifest_version: "aus-sim-2026.3".into(),
        data_snapshot_commitment: input.clone(),
        recommendation,
        findings: if messages.is_empty() {
            vec!["AUS simulation returned Approve/Eligible; final authority remains human.".into()]
        } else {
            messages
        },
        stale: false,
        evaluated_at: at,
        commitment: canonical_commitment(&material)?,
    })
}

fn recommendation(
    source: &UnderwritingSourceData,
    findings: &[PolicyFinding],
    model: &AusStyleEvaluation,
    at: chrono::DateTime<Utc>,
) -> Result<AgentRecommendation, OrchestratorError> {
    let has_fail = findings
        .iter()
        .any(|finding| finding.result == PolicyFindingResult::Fail);
    let needs_insurance = findings.iter().any(|finding| {
        finding.finding_code == "INSURANCE_BINDER_REQUIRED"
            && finding.result == PolicyFindingResult::ManualReview
    });
    let outcome = if has_fail {
        UnderwritingOutcome::Suspend
    } else if needs_insurance {
        UnderwritingOutcome::ApproveWithConditions
    } else {
        UnderwritingOutcome::Approve
    };
    let conditions = if needs_insurance {
        vec![ProposedCondition {
            condition_code: "HAZARD_INSURANCE_BINDER".into(),
            title: "Verify hazard insurance binder".into(),
            description:
                "Obtain and validate evidence of adequate hazard insurance coverage before funding."
                    .into(),
            timing: "prior_to_funding".into(),
            owner_role: "processor".into(),
            source_rule_id: "UW-INSURANCE-001".into(),
            evidence_refs: source.source_evidence_refs.clone(),
        }]
    } else {
        Vec::new()
    };
    let material = json!({"agent":"decision_agent","agent_version":"decision-agent@2026.3","policy":source.product_policy.policy_version,"model":model.commitment,
        "outcome":outcome,"condition_codes":conditions.iter().map(|c| c.condition_code.as_str()).collect::<Vec<_>>(),"at":at});
    Ok(AgentRecommendation { recommendation_id: format!("recommendation:{}:v1", source.application_id), agent_run_id: format!("run:{}:decision-agent:v1", source.application_id),
        agent_code: "decision_agent".into(), agent_definition_version: "decision-agent@2026.3".into(), tool_manifest_version: "tools-2026.3".into(),
        policy_bundle_version: source.product_policy.policy_version.clone(), model_manifest_version: model.model_manifest_version.clone(), recommended_outcome: outcome,
        concise_rationale: "Verified credit, capacity, capital, and collateral satisfy current product policy. Final lending authority remains with an underwriter; hazard insurance is required before funding.".into(),
        proposed_conditions: conditions, adverse_action_reason_codes: Vec::new(), unsupported_claims: Vec::new(), human_review_required: true, created_at: at,
        commitment: canonical_commitment(&material)? })
}

fn calculation(
    values: &[DeterministicCalculation],
    code: &str,
) -> Result<i64, UnderwritingValidationError> {
    values
        .iter()
        .find(|value| value.calculation_code == code)
        .map(|value| value.result_integer)
        .ok_or_else(|| {
            UnderwritingValidationError::Integrity(format!("missing calculation {code}"))
        })
}

fn derived_source_ref<T: serde::Serialize>(
    kind: &str,
    application_id: &str,
    value: &T,
) -> Result<EvidenceRef, OrchestratorError> {
    let commitment = canonical_commitment(value)?;
    Ok(evidence_from_commitment(
        &format!("{kind}:{application_id}:v1"),
        kind,
        1,
        &commitment,
    ))
}

fn evidence_from_commitment(
    id: &str,
    kind: &str,
    version: u32,
    commitment: &apta_domain::Sha256Commitment,
) -> EvidenceRef {
    EvidenceRef {
        id: id.into(),
        sha256: commitment.as_str().trim_start_matches("sha256:").into(),
        source_kind: kind.into(),
        version,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use apta_domain::{
        HumanDeterminationCommand, ReceiptStatus, RunUnderwritingCommand, UnderwritingOutcome,
        UnderwritingValidationError,
    };
    use apta_storage::{MemoryCaseRepository, synthetic_underwriting_source};
    use chrono::{TimeZone, Utc};

    use super::*;
    use crate::MockReceiptProvider;

    fn at(hour: u32) -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 8, 10, hour, 0, 0)
            .single()
            .unwrap()
    }

    fn evaluation(principal: &str, key: &str) -> RunUnderwritingCommand {
        RunUnderwritingCommand {
            application_id: "app_submit_001".into(),
            principal_id: principal.into(),
            expected_version: 2,
            idempotency_key: key.into(),
            correlation_id: format!("correlation:{key}"),
            evaluated_at: at(10),
        }
    }

    fn determination(
        principal: &str,
        key: &str,
        outcome: UnderwritingOutcome,
    ) -> HumanDeterminationCommand {
        HumanDeterminationCommand {
            application_id: "app_submit_001".into(),
            principal_id: principal.into(),
            expected_version: 3,
            idempotency_key: key.into(),
            correlation_id: format!("correlation:{key}"),
            outcome,
            rationale:
                "Reviewed verified evidence, current policy findings, and the agent recommendation."
                    .into(),
            adverse_action_reason_codes: Vec::new(),
            override_reason_code: None,
            override_rationale: None,
            determined_at: at(11),
        }
    }

    #[tokio::test]
    async fn recommendation_is_agent_authored_but_final_decision_requires_human() {
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::seeded()));
        let analysis = engine
            .run_underwriting(evaluation("maya_chen", "uw-success"))
            .await
            .unwrap();
        assert_eq!(
            analysis.agent_recommendation.recommended_outcome,
            UnderwritingOutcome::ApproveWithConditions
        );
        assert_eq!(analysis.receipt.status, ReceiptStatus::Issued);
        assert!(analysis.agent_recommendation.human_review_required);

        let decision = engine
            .determine_underwriting(determination(
                "robert_ellis",
                "det-success",
                UnderwritingOutcome::ApproveWithConditions,
            ))
            .await
            .unwrap();
        assert_eq!(decision.outcome, UnderwritingOutcome::ApproveWithConditions);
        assert!(!decision.override_applied);
        assert_eq!(decision.receipt.status, ReceiptStatus::Issued);
        assert_eq!(decision.conditions.len(), 1);
    }

    #[tokio::test]
    async fn missing_conflicting_and_stale_inputs_fail_before_agent_execution() {
        let mut missing = synthetic_underwriting_source();
        missing.gross_monthly_income_cents = 0;
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::with_underwriting_source(
            missing,
        )));
        assert!(matches!(
            engine
                .run_underwriting(evaluation("maya_chen", "uw-missing"))
                .await,
            Err(OrchestratorError::UnderwritingValidation(
                UnderwritingValidationError::MissingEvidence(_)
            ))
        ));

        let mut conflicting = synthetic_underwriting_source();
        conflicting.conflicting_fact_codes = vec!["INCOME_PAYSTUB_VOE".into()];
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::with_underwriting_source(
            conflicting,
        )));
        assert!(matches!(
            engine
                .run_underwriting(evaluation("maya_chen", "uw-conflict"))
                .await,
            Err(OrchestratorError::UnderwritingValidation(
                UnderwritingValidationError::ConflictingFacts(_)
            ))
        ));

        let mut stale = synthetic_underwriting_source();
        stale.product_policy.policy_version = "credit-policy-2025.4".into();
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::with_underwriting_source(
            stale,
        )));
        assert!(matches!(
            engine
                .run_underwriting(evaluation("maya_chen", "uw-stale"))
                .await,
            Err(OrchestratorError::UnderwritingValidation(
                UnderwritingValidationError::StalePolicy(_)
            ))
        ));
    }

    #[tokio::test]
    async fn tampered_snapshot_and_unauthorized_agent_determination_are_rejected() {
        let mut tampered = synthetic_underwriting_source();
        tampered.application_snapshot.borrower.display_name = "Changed after commitment".into();
        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::with_underwriting_source(
            tampered,
        )));
        assert!(matches!(
            engine
                .run_underwriting(evaluation("maya_chen", "uw-tamper"))
                .await,
            Err(OrchestratorError::UnderwritingValidation(
                UnderwritingValidationError::TamperedDecisionInput(_)
            ))
        ));

        let engine = LoanEngine::new(Arc::new(MemoryCaseRepository::seeded()));
        engine
            .run_underwriting(evaluation("decision_agent", "uw-agent"))
            .await
            .unwrap();
        assert!(matches!(
            engine
                .determine_underwriting(determination(
                    "decision_agent",
                    "det-agent",
                    UnderwritingOutcome::ApproveWithConditions,
                ))
                .await,
            Err(OrchestratorError::UnderwritingValidation(
                UnderwritingValidationError::UnauthorizedHumanDetermination
            ))
        ));
    }

    #[tokio::test]
    async fn override_requires_senior_authority_and_verified_receipt() {
        let repository = Arc::new(MemoryCaseRepository::seeded());
        let engine = LoanEngine::new(repository.clone());
        engine
            .run_underwriting(evaluation("maya_chen", "uw-override"))
            .await
            .unwrap();
        let mut command = determination(
            "underwriter_test",
            "det-no-authority",
            UnderwritingOutcome::Suspend,
        );
        command.override_reason_code = Some("EVIDENCE_EXCEPTION".into());
        command.override_rationale =
            Some("Insurance evidence requires a controlled suspension before decision.".into());
        assert!(matches!(
            engine.determine_underwriting(command).await,
            Err(OrchestratorError::UnderwritingValidation(
                UnderwritingValidationError::ElevatedAuthorityRequired
            ))
        ));

        let mut command =
            determination("robert_ellis", "det-override", UnderwritingOutcome::Suspend);
        command.override_reason_code = Some("EVIDENCE_EXCEPTION".into());
        command.override_rationale =
            Some("Insurance evidence requires a controlled suspension before decision.".into());
        let decision = engine.determine_underwriting(command).await.unwrap();
        assert!(decision.override_applied);

        let repository = Arc::new(MemoryCaseRepository::seeded());
        let provider = Arc::new(MockReceiptProvider::unavailable());
        let engine = LoanEngine::with_receipt_provider(repository, provider.clone());
        provider.set_issuance_available(true);
        engine
            .run_underwriting(evaluation("maya_chen", "uw-failclosed"))
            .await
            .unwrap();
        provider.set_issuance_available(false);
        assert!(matches!(
            engine
                .determine_underwriting(determination(
                    "robert_ellis",
                    "det-failclosed",
                    UnderwritingOutcome::ApproveWithConditions,
                ))
                .await,
            Err(OrchestratorError::ReceiptRequiredUnavailable(_))
        ));
        let workspace = engine
            .underwriting_workspace("app_submit_001", "robert_ellis")
            .await
            .unwrap();
        assert!(workspace.latest_determination.is_none());
    }
}
