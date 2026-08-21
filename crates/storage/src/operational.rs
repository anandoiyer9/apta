use apta_domain::{
    AgentHandoffReviewItem, AgentStepReviewItem, BureauReviewItem, ComplianceCaseReview,
    ComplianceCheckReviewItem, DecisionFactorReviewItem, DocumentReviewItem, OperationalActor,
    OperationalCaseReview, OperationalCaseSummary, OperationalDeterminationCommand,
    OperationalDeterminationResult, OperationalQueueCounts, OperationalQueueKind,
    OperationalQueuePage, PolicyRetrievalReviewItem, PricingReview, WorkflowProcessingResult,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::{CaseRepository, MemoryCaseRepository, PostgresCaseRepository, StorageError};

#[async_trait]
pub trait OperationalRepository: Send + Sync {
    async fn operational_queue(
        &self,
        principal_id: &str,
        queue: OperationalQueueKind,
        page: u32,
        page_size: u32,
        search: Option<&str>,
    ) -> Result<OperationalQueuePage, StorageError>;

    async fn operational_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<OperationalCaseReview, StorageError>;

    async fn compliance_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<ComplianceCaseReview, StorageError>;

    async fn process_operational_application(
        &self,
        application_id: &str,
        principal_id: &str,
        processed_at: DateTime<Utc>,
    ) -> Result<WorkflowProcessingResult, StorageError>;

    async fn determine_operational_application(
        &self,
        application_id: &str,
        principal_id: &str,
        command: OperationalDeterminationCommand,
        determined_at: DateTime<Utc>,
    ) -> Result<OperationalDeterminationResult, StorageError>;
}

fn memory_actor(principal_id: &str) -> OperationalActor {
    let (display_name, role) = match principal_id {
        "ada_brooks" => ("Ada Brooks", "compliance_officer"),
        "maya_chen" => ("Maya Chen", "loan_officer"),
        _ => ("Robert Ellis", "senior_underwriter"),
    };
    actor_from_parts(
        principal_id,
        display_name,
        role,
        "Synthetic memory repository",
    )
}

fn actor_from_parts(
    principal_id: &str,
    display_name: &str,
    role: &str,
    team: &str,
) -> OperationalActor {
    OperationalActor {
        principal_id: principal_id.into(),
        display_name: display_name.into(),
        role: role.into(),
        team: team.into(),
        can_start_workflow: matches!(
            role,
            "loan_officer" | "processor" | "underwriter" | "senior_underwriter" | "system_service"
        ),
        can_review: matches!(
            role,
            "loan_officer"
                | "processor"
                | "underwriter"
                | "senior_underwriter"
                | "compliance_officer"
                | "qc_analyst"
                | "system_service"
        ),
        can_determine: matches!(role, "underwriter" | "senior_underwriter"),
        can_review_compliance: matches!(
            role,
            "senior_underwriter" | "compliance_officer" | "qc_analyst" | "system_service"
        ),
    }
}

#[async_trait]
impl OperationalRepository for MemoryCaseRepository {
    async fn operational_queue(
        &self,
        principal_id: &str,
        queue: OperationalQueueKind,
        page: u32,
        page_size: u32,
        search: Option<&str>,
    ) -> Result<OperationalQueuePage, StorageError> {
        let actor = memory_actor(principal_id);
        if !actor.can_review {
            return Err(StorageError::OperationalUnauthorized("queue_review".into()));
        }
        let needle = search.unwrap_or_default().to_lowercase();
        let all = CaseRepository::list(self).await?;
        let mut items = all
            .into_iter()
            .filter(|case| {
                needle.is_empty()
                    || case.summary.loan_number.to_lowercase().contains(&needle)
                    || case.borrower.display_name.to_lowercase().contains(&needle)
            })
            .map(|case| OperationalCaseSummary {
                application_id: case.summary.id.0,
                loan_number: case.summary.loan_number,
                borrower_name: case.borrower.display_name,
                city: case.property.market.clone(),
                state_code: case
                    .property
                    .market
                    .rsplit_once(',')
                    .map(|(_, state)| state.trim().to_string())
                    .unwrap_or_default(),
                property_address_masked: case.property.address_masked,
                loan_amount_cents: case.loan.amount_cents,
                representative_score: Some(case.borrower.fico as i32),
                dti_bps: None,
                ltv_bps: None,
                note_rate_bps: None,
                queue_category: "human_review".into(),
                workflow_stage: case.summary.stage_label,
                workflow_status: Some("paused".into()),
                proposed_disposition: Some("approve_with_conditions".into()),
                decision_status: Some("pending_review".into()),
                risk_tier: format!("{:?}", case.summary.risk).to_lowercase(),
                assigned_owner: case.summary.owner,
                open_human_tasks: case.summary.open_approvals,
                open_conditions: case.summary.open_conditions,
                compliance_flags: 0,
                stage_age_hours: 24,
                due_at: None,
            })
            .collect::<Vec<_>>();
        if !matches!(
            queue,
            OperationalQueueKind::All | OperationalQueueKind::HumanReview
        ) {
            items.clear();
        }
        let total_items = items.len() as u32;
        let safe_page = page.max(1);
        let safe_size = page_size.clamp(1, 100);
        let start = ((safe_page - 1) * safe_size) as usize;
        let items = items
            .into_iter()
            .skip(start)
            .take(safe_size as usize)
            .collect();
        Ok(OperationalQueuePage {
            generated_at: Utc::now().to_rfc3339(),
            synthetic_data: true,
            actor,
            selected_queue: queue.as_str().into(),
            counts: OperationalQueueCounts {
                all: total_items,
                human_review: total_items,
                ..Default::default()
            },
            page: safe_page,
            page_size: safe_size,
            total_items,
            total_pages: total_items.div_ceil(safe_size),
            items,
        })
    }

    async fn operational_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<OperationalCaseReview, StorageError> {
        let actor = memory_actor(principal_id);
        let case = CaseRepository::get(self, application_id).await?;
        Ok(OperationalCaseReview {
            generated_at: Utc::now().to_rfc3339(),
            synthetic_data: true,
            actor,
            application: serde_json::to_value(&case.summary)?,
            borrower: serde_json::to_value(&case.borrower)?,
            property: serde_json::to_value(&case.property)?,
            loan: serde_json::to_value(&case.loan)?,
            credit_reports: Vec::new(),
            documents: Vec::new(),
            agent_steps: Vec::new(),
            agent_handoffs: Vec::new(),
            decision: serde_json::to_value(&case.decision).ok(),
            decision_factors: Vec::new(),
            pricing: empty_pricing(),
            compliance_checks: Vec::new(),
            policy_retrievals: Vec::new(),
            human_task: None,
            evidence_custody: json!({
                "model": "institution_controlled",
                "independently_verifiable": false,
                "record_count": 0
            }),
        })
    }

    async fn compliance_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<ComplianceCaseReview, StorageError> {
        let case = self
            .operational_case_review(application_id, principal_id)
            .await?;
        if !case.actor.can_review_compliance {
            return Err(StorageError::OperationalUnauthorized(
                "compliance_review".into(),
            ));
        }
        Ok(ComplianceCaseReview {
            case,
            fair_lending_review: None,
            complaint: None,
            adverse_action_notice: None,
            comparators: Vec::new(),
            protected_attribute_control: json!({"decision_access": false, "monitoring_access": true}),
            investigation_findings: Vec::new(),
        })
    }

    async fn process_operational_application(
        &self,
        application_id: &str,
        _principal_id: &str,
        _processed_at: DateTime<Utc>,
    ) -> Result<WorkflowProcessingResult, StorageError> {
        Err(StorageError::OperationalStateConflict(format!(
            "live operational processing for {application_id} requires PostgreSQL"
        )))
    }

    async fn determine_operational_application(
        &self,
        application_id: &str,
        _principal_id: &str,
        _command: OperationalDeterminationCommand,
        _determined_at: DateTime<Utc>,
    ) -> Result<OperationalDeterminationResult, StorageError> {
        Err(StorageError::OperationalStateConflict(format!(
            "live operational determination for {application_id} requires PostgreSQL"
        )))
    }
}

fn empty_pricing() -> PricingReview {
    PricingReview {
        note_rate_bps: None,
        apr_bps: None,
        apor_bps: None,
        apor_spread_bps: None,
        hpml_threshold_bps: None,
        hpml_status: "not_evaluated".into(),
        hoepa_status: "not_evaluated".into(),
        rate_sheet_id: None,
        pricing_engine_version: None,
        base_price_bps: None,
        risk_adjustment_bps: None,
        pricing_adjustments: json!([]),
        comparator_median_rate_bps: None,
        comparator_delta_bps: None,
        state_review_status: "not_evaluated".into(),
    }
}

async fn resolve_actor(
    pool: &PgPool,
    principal_id: &str,
) -> Result<OperationalActor, StorageError> {
    let row = sqlx::query(
        "SELECT display_name, role_code, team_name FROM apta_core.staff_users \
         WHERE user_id = $1 AND active",
    )
    .bind(principal_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StorageError::OperationalUnauthorized("unknown_principal".into()))?;
    Ok(actor_from_parts(
        principal_id,
        row.try_get("display_name")?,
        row.try_get("role_code")?,
        row.try_get("team_name")?,
    ))
}

fn date_time_string(value: Option<DateTime<Utc>>) -> Option<String> {
    value.map(|timestamp| timestamp.to_rfc3339())
}

#[async_trait]
impl OperationalRepository for PostgresCaseRepository {
    async fn operational_queue(
        &self,
        principal_id: &str,
        queue: OperationalQueueKind,
        page: u32,
        page_size: u32,
        search: Option<&str>,
    ) -> Result<OperationalQueuePage, StorageError> {
        let actor = resolve_actor(&self.pool, principal_id).await?;
        if !actor.can_review {
            return Err(StorageError::OperationalUnauthorized("queue_review".into()));
        }
        let safe_page = page.max(1);
        let safe_size = page_size.clamp(1, 100);
        let offset = i64::from((safe_page - 1) * safe_size);
        let queue_name = queue.as_str();
        let needle = search.unwrap_or_default().trim();

        let counts_row = sqlx::query(
            "SELECT count(*)::bigint AS all_count, \
                    count(*) FILTER (WHERE queue_category = 'unprocessed')::bigint AS unprocessed, \
                    count(*) FILTER (WHERE queue_category = 'processing')::bigint AS processing, \
                    count(*) FILTER (WHERE queue_category = 'human_review')::bigint AS human_review, \
                    count(*) FILTER (WHERE queue_category = 'final_approved')::bigint AS final_approved, \
                    count(*) FILTER (WHERE queue_category = 'final_declined')::bigint AS final_declined, \
                    count(*) FILTER (WHERE compliance_review_open)::bigint AS compliance_review \
             FROM apta_demo.operational_queue",
        )
        .fetch_one(&self.pool)
        .await?;
        let counts = OperationalQueueCounts {
            all: counts_row.try_get::<i64, _>("all_count")? as u32,
            unprocessed: counts_row.try_get::<i64, _>("unprocessed")? as u32,
            processing: counts_row.try_get::<i64, _>("processing")? as u32,
            human_review: counts_row.try_get::<i64, _>("human_review")? as u32,
            final_approved: counts_row.try_get::<i64, _>("final_approved")? as u32,
            final_declined: counts_row.try_get::<i64, _>("final_declined")? as u32,
            compliance_review: counts_row.try_get::<i64, _>("compliance_review")? as u32,
        };

        let filter_sql = "FROM apta_demo.operational_queue q \
             WHERE ($1 = 'all' OR ($1 = 'compliance_review' AND q.compliance_review_open) OR q.queue_category = $1) \
               AND ($2 = '' OR q.loan_number ILIKE '%' || $2 || '%' \
                    OR q.borrower_name ILIKE '%' || $2 || '%' \
                    OR q.city ILIKE '%' || $2 || '%')";
        let count_sql = format!("SELECT count(*)::bigint AS total {filter_sql}");
        let total_items = sqlx::query(&count_sql)
            .bind(queue_name)
            .bind(needle)
            .fetch_one(&self.pool)
            .await?
            .try_get::<i64, _>("total")? as u32;
        let list_sql = format!(
            "SELECT q.* {filter_sql} \
             ORDER BY q.compliance_flags DESC, q.open_human_tasks DESC, q.stage_age_hours DESC, q.loan_number \
             LIMIT $3 OFFSET $4"
        );
        let rows = sqlx::query(&list_sql)
            .bind(queue_name)
            .bind(needle)
            .bind(i64::from(safe_size))
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;
        let items = rows
            .into_iter()
            .map(|row| {
                Ok(OperationalCaseSummary {
                    application_id: row.try_get("application_id")?,
                    loan_number: row.try_get("loan_number")?,
                    borrower_name: row.try_get("borrower_name")?,
                    city: row.try_get("city")?,
                    state_code: row.try_get("state_code")?,
                    property_address_masked: row.try_get("property_address_masked")?,
                    loan_amount_cents: row.try_get("loan_amount_cents")?,
                    representative_score: row
                        .try_get::<Option<i16>, _>("representative_score")?
                        .map(i32::from),
                    dti_bps: row.try_get("calculated_dti_bps")?,
                    ltv_bps: row.try_get("calculated_ltv_bps")?,
                    note_rate_bps: row.try_get("note_rate_bps")?,
                    queue_category: row.try_get("queue_category")?,
                    workflow_stage: row.try_get("workflow_stage")?,
                    workflow_status: row.try_get("workflow_status")?,
                    proposed_disposition: row.try_get("proposed_disposition")?,
                    decision_status: row.try_get("decision_status")?,
                    risk_tier: row.try_get("risk_tier")?,
                    assigned_owner: row.try_get("assigned_owner")?,
                    open_human_tasks: row.try_get::<i64, _>("open_human_tasks")? as u32,
                    open_conditions: row.try_get::<i64, _>("open_conditions")? as u32,
                    compliance_flags: row.try_get::<i64, _>("compliance_flags")? as u32,
                    stage_age_hours: row.try_get("stage_age_hours")?,
                    due_at: date_time_string(row.try_get("due_at")?),
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;

        Ok(OperationalQueuePage {
            generated_at: Utc::now().to_rfc3339(),
            synthetic_data: true,
            actor,
            selected_queue: queue_name.into(),
            counts,
            page: safe_page,
            page_size: safe_size,
            total_items,
            total_pages: total_items.div_ceil(safe_size),
            items,
        })
    }

    async fn operational_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<OperationalCaseReview, StorageError> {
        let actor = resolve_actor(&self.pool, principal_id).await?;
        if !actor.can_review {
            return Err(StorageError::OperationalUnauthorized("case_review".into()));
        }
        let base = sqlx::query(
            "SELECT \
                jsonb_build_object( \
                    'application_id', a.application_id, 'loan_number', a.loan_number, \
                    'application_status', a.application_status, 'workflow_stage', a.workflow_stage, \
                    'risk_tier', a.risk_tier, 'application_channel', a.application_channel, \
                    'loan_purpose', a.loan_purpose, 'assigned_team', a.assigned_team, \
                    'assigned_owner', su.display_name, 'received_at', a.received_at, \
                    'submitted_at', a.submitted_at, 'stage_entered_at', a.stage_entered_at \
                ) AS application, \
                jsonb_build_object( \
                    'applicant_id', p.applicant_id, 'display_name', concat(p.first_name, ' ', p.last_name), \
                    'ssn_masked', '•••-••-' || p.ssn_last4, \
                    'email_masked', left(p.email, 1) || '••••@' || split_part(p.email, '@', 2), \
                    'citizenship_status', p.citizenship_status, 'marital_status', p.marital_status, \
                    'dependents_count', p.dependents_count \
                ) AS borrower, \
                jsonb_build_object( \
                    'property_id', pr.property_id, 'address', pr.line1 || ', ' || pr.city || ', ' || pr.state_code || ' ' || pr.postal_code, \
                    'city', pr.city, 'state_code', pr.state_code, 'county', pr.county_name, \
                    'property_type', pr.property_type, 'occupancy_type', pr.occupancy_type, \
                    'contract_price_cents', pr.contract_price_cents, 'appraised_value_cents', ap.appraised_value_cents, \
                    'appraisal_status', ap.review_status, 'appraisal_type', ap.appraisal_type, \
                    'market_trend', ap.market_trend, 'quality_risk_score', ap.quality_risk_score, \
                    'comparables', coalesce((SELECT jsonb_agg(jsonb_build_object( \
                        'address', c.line1 || ', ' || c.city || ', ' || c.state_code, \
                        'sale_date', c.sale_date, 'sale_price_cents', c.sale_price_cents, \
                        'distance_miles', c.distance_miles, 'living_area_sqft', c.living_area_sqft, \
                        'gross_adjustment_bps', c.gross_adjustment_bps, 'adjusted_value_cents', c.adjusted_value_cents, \
                        'source', c.source) ORDER BY c.comparable_id) \
                        FROM apta_collateral.appraisal_comparables c WHERE c.appraisal_id = ap.appraisal_id), '[]'::jsonb) \
                ) AS property, \
                jsonb_build_object( \
                    'loan_id', lr.loan_id, 'product_code', lr.product_code, 'agency', lr.agency, \
                    'loan_amount_cents', lr.loan_amount_cents, 'down_payment_cents', lr.down_payment_cents, \
                    'term_months', lr.term_months, 'amortization_type', lr.amortization_type, \
                    'calculated_ltv_bps', lr.calculated_ltv_bps, 'calculated_dti_bps', lr.calculated_dti_bps, \
                    'verified_reserves_months', lr.verified_reserves_months, 'cash_to_close_cents', lr.cash_to_close_cents, \
                    'qualifying_monthly_income_cents', (SELECT sum(i.qualifying_monthly_cents) FROM apta_core.income_sources i WHERE i.application_id = a.application_id), \
                    'eligible_assets_cents', (SELECT sum(aa.eligible_balance_cents) FROM apta_core.asset_accounts aa WHERE aa.application_id = a.application_id), \
                    'monthly_liabilities_cents', (SELECT sum(l.monthly_payment_cents) FROM apta_core.liabilities l WHERE l.application_id = a.application_id AND NOT l.excluded_from_dti) \
                ) AS loan \
             FROM apta_core.applications a \
             JOIN apta_core.application_parties party ON party.application_id = a.application_id AND party.is_primary \
             JOIN apta_core.applicants p ON p.applicant_id = party.applicant_id \
             JOIN apta_core.staff_users su ON su.user_id = a.assigned_owner_id \
             JOIN apta_core.properties pr ON pr.application_id = a.application_id \
             JOIN apta_core.loan_requests lr ON lr.application_id = a.application_id \
             LEFT JOIN LATERAL (SELECT appraisal.* FROM apta_collateral.appraisals appraisal \
                 WHERE appraisal.application_id = a.application_id ORDER BY appraisal.completed_at DESC NULLS LAST LIMIT 1) ap ON TRUE \
             WHERE a.application_id = $1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(application_id.into()))?;

        let credit_reports = sqlx::query(
            "SELECT bureau, score, score_model, report_reference, pulled_at, monthly_debt_cents, \
                    revolving_utilization_bps, late_payments_24m, bankruptcies, fraud_alert, raw_report_sha256 \
             FROM apta_credit.bureau_reports WHERE application_id = $1 ORDER BY bureau",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(BureauReviewItem {
                bureau: row.try_get("bureau")?,
                score: i32::from(row.try_get::<i16, _>("score")?),
                score_model: row.try_get("score_model")?,
                report_reference: row.try_get("report_reference")?,
                pulled_at: row.try_get::<DateTime<Utc>, _>("pulled_at")?.to_rfc3339(),
                monthly_debt_cents: row.try_get("monthly_debt_cents")?,
                utilization_bps: row.try_get("revolving_utilization_bps")?,
                late_payments_24m: i32::from(row.try_get::<i16, _>("late_payments_24m")?),
                bankruptcies: i32::from(row.try_get::<i16, _>("bankruptcies")?),
                fraud_alert: row.try_get("fraud_alert")?,
                source_commitment: row.try_get("raw_report_sha256")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let documents = sqlx::query(
            "SELECT d.document_id, d.document_type, d.document_status, d.classification, d.received_at, \
                    v.version, v.file_name, v.page_count, v.sha256, \
                    coalesce(dc.synthetic_text, 'Document content is not projected for this legacy case.') AS synthetic_text, \
                    coalesce(dc.structured_fields, '{}'::jsonb) AS structured_fields \
             FROM apta_documents.documents d \
             JOIN LATERAL (SELECT dv.* FROM apta_documents.document_versions dv \
                 WHERE dv.document_id = d.document_id ORDER BY dv.version DESC LIMIT 1) v ON TRUE \
             LEFT JOIN apta_documents.document_contents dc ON dc.document_id = v.document_id AND dc.document_version = v.version \
             WHERE d.application_id = $1 ORDER BY d.document_type",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(DocumentReviewItem {
                document_id: row.try_get("document_id")?,
                document_type: row.try_get("document_type")?,
                status: row.try_get("document_status")?,
                classification: row.try_get("classification")?,
                file_name: row.try_get("file_name")?,
                version: row.try_get("version")?,
                page_count: row.try_get("page_count")?,
                sha256: row.try_get("sha256")?,
                received_at: date_time_string(row.try_get("received_at")?),
                content_preview: row.try_get("synthetic_text")?,
                extracted_fields: row.try_get("structured_fields")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let agent_steps = sqlx::query(
            "SELECT ws.step_sequence, ws.step_code, ws.assigned_agent_code, ws.step_status, \
                    ws.started_at, ws.completed_at, ws.input_commitment_sha256, ws.output_commitment_sha256, \
                    ad.display_name, ad.implementation_kind, ar.duration_ms, ar.safe_summary, \
                    ar.policy_snapshot_id, ar.model_snapshot_id, ar.prompt_snapshot_id \
             FROM apta_agent.workflow_instances wi \
             JOIN apta_agent.workflow_steps ws USING (workflow_id) \
             LEFT JOIN apta_agent.agent_definitions ad ON ad.agent_code = ws.assigned_agent_code \
             LEFT JOIN apta_agent.agent_runs ar ON ar.step_id = ws.step_id \
             WHERE wi.application_id = $1 ORDER BY ws.step_sequence",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(AgentStepReviewItem {
                sequence: i32::from(row.try_get::<i16, _>("step_sequence")?),
                step_code: row.try_get("step_code")?,
                agent_code: row.try_get("assigned_agent_code")?,
                agent_name: row.try_get("display_name")?,
                implementation_kind: row.try_get("implementation_kind")?,
                status: row.try_get("step_status")?,
                started_at: date_time_string(row.try_get("started_at")?),
                completed_at: date_time_string(row.try_get("completed_at")?),
                duration_ms: row.try_get("duration_ms")?,
                safe_summary: row.try_get("safe_summary")?,
                policy_snapshot_id: row.try_get("policy_snapshot_id")?,
                model_snapshot_id: row.try_get("model_snapshot_id")?,
                prompt_snapshot_id: row.try_get("prompt_snapshot_id")?,
                input_commitment: row.try_get("input_commitment_sha256")?,
                output_commitment: row.try_get("output_commitment_sha256")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let agent_handoffs = sqlx::query(
            "SELECT h.sequence_number, h.handoff_id, h.from_agent_code, sender.display_name AS from_name, \
                    h.to_agent_code, recipient.display_name AS to_name, h.purpose, h.payload_mode, \
                    h.payload_safe_view, h.contains_restricted_fields, h.payload_sha256, h.sent_at, h.acknowledged_at, \
                    coalesce(er.custody_model, 'institution_controlled') AS custody_model, \
                    er.execution_record_id, er.previous_record_sha256 \
             FROM apta_agent.workflow_instances wi \
             JOIN apta_agent.agent_handoffs h USING (workflow_id) \
             JOIN apta_agent.agent_definitions sender ON sender.agent_code = h.from_agent_code \
             JOIN apta_agent.agent_definitions recipient ON recipient.agent_code = h.to_agent_code \
             LEFT JOIN apta_evidence.execution_records er ON er.workflow_id = h.workflow_id AND er.sequence_number = h.sequence_number \
             WHERE wi.application_id = $1 ORDER BY h.sequence_number",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(AgentHandoffReviewItem {
                sequence: row.try_get("sequence_number")?,
                handoff_id: row.try_get("handoff_id")?,
                from_agent: row.try_get("from_agent_code")?,
                from_agent_name: row.try_get("from_name")?,
                to_agent: row.try_get("to_agent_code")?,
                to_agent_name: row.try_get("to_name")?,
                purpose: row.try_get("purpose")?,
                payload_mode: row.try_get("payload_mode")?,
                safe_payload: row.try_get("payload_safe_view")?,
                contains_restricted_fields: row.try_get("contains_restricted_fields")?,
                payload_commitment: row.try_get("payload_sha256")?,
                sent_at: row.try_get::<DateTime<Utc>, _>("sent_at")?.to_rfc3339(),
                acknowledged_at: date_time_string(row.try_get("acknowledged_at")?),
                custody_model: row.try_get("custody_model")?,
                record_id: row.try_get("execution_record_id")?,
                previous_record_commitment: row.try_get("previous_record_sha256")?,
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let decision_row = sqlx::query(
            "SELECT jsonb_build_object( \
                    'decision_id', d.decision_id, 'decision_version', d.decision_version, \
                    'disposition', d.disposition, 'authority_type', d.authority_type, \
                    'decision_status', d.decision_status, 'summary', d.decision_summary, \
                    'policy_version', d.policy_version, 'decided_by', su.display_name, \
                    'decided_at', d.decided_at, 'created_at', d.created_at, \
                    'decision_commitment', d.decision_commitment_sha256, \
                    'authority_snapshot', d.authority_snapshot, \
                    'human_authority_required', d.decision_status IN ('pending_review','proposed') \
                ) AS decision, d.decision_id \
             FROM apta_decisioning.underwriting_decisions d \
             LEFT JOIN apta_core.staff_users su ON su.user_id = d.decided_by_user_id \
             WHERE d.application_id = $1 ORDER BY d.decision_version DESC LIMIT 1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?;
        let decision_id = decision_row
            .as_ref()
            .map(|row| row.try_get::<String, _>("decision_id"))
            .transpose()?;
        let decision = decision_row
            .map(|row| row.try_get::<Value, _>("decision"))
            .transpose()?;

        let decision_factors = if let Some(decision_id) = decision_id {
            sqlx::query(
                "SELECT factor_sequence, factor_code, factor_category, factor_description, \
                        policy_rule_id, observed_value, threshold_value, evidence_refs, adverse_action_reason \
                 FROM apta_decisioning.decision_factors WHERE decision_id = $1 ORDER BY factor_sequence",
            )
            .bind(decision_id)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|row| {
                Ok(DecisionFactorReviewItem {
                    sequence: i32::from(row.try_get::<i16, _>("factor_sequence")?),
                    code: row.try_get("factor_code")?,
                    category: row.try_get("factor_category")?,
                    description: row.try_get("factor_description")?,
                    policy_rule_id: row.try_get("policy_rule_id")?,
                    observed_value: row.try_get("observed_value")?,
                    threshold_value: row.try_get("threshold_value")?,
                    adverse_action_reason: row.try_get("adverse_action_reason")?,
                    evidence_refs: row.try_get("evidence_refs")?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?
        } else {
            Vec::new()
        };

        let pricing_row = sqlx::query(
            "SELECT q.note_rate_bps, q.apr_bps, q.rate_sheet_id, q.pricing_engine_version, \
                    q.base_price_bps, q.risk_price_adjustment_bps, q.adjustments, \
                    p.apor_bps, p.apor_spread_bps, p.hpml_threshold_bps, p.hpml_status, p.hoepa_status, \
                    p.comparator_median_rate_bps, p.comparator_delta_bps, p.state_review_status \
             FROM apta_decisioning.pricing_quotes q \
             LEFT JOIN apta_compliance.pricing_compliance_assessments p ON p.quote_id = q.quote_id \
             WHERE q.application_id = $1 ORDER BY q.generated_at DESC LIMIT 1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?;
        let pricing = match pricing_row {
            Some(row) => PricingReview {
                note_rate_bps: row.try_get("note_rate_bps")?,
                apr_bps: row.try_get("apr_bps")?,
                apor_bps: row.try_get("apor_bps")?,
                apor_spread_bps: row.try_get("apor_spread_bps")?,
                hpml_threshold_bps: row.try_get("hpml_threshold_bps")?,
                hpml_status: row
                    .try_get::<Option<String>, _>("hpml_status")?
                    .unwrap_or_else(|| "not_evaluated".into()),
                hoepa_status: row
                    .try_get::<Option<String>, _>("hoepa_status")?
                    .unwrap_or_else(|| "not_evaluated".into()),
                rate_sheet_id: row.try_get("rate_sheet_id")?,
                pricing_engine_version: row.try_get("pricing_engine_version")?,
                base_price_bps: row.try_get("base_price_bps")?,
                risk_adjustment_bps: row.try_get("risk_price_adjustment_bps")?,
                pricing_adjustments: row.try_get("adjustments")?,
                comparator_median_rate_bps: row.try_get("comparator_median_rate_bps")?,
                comparator_delta_bps: row.try_get("comparator_delta_bps")?,
                state_review_status: row
                    .try_get::<Option<String>, _>("state_review_status")?
                    .unwrap_or_else(|| "not_evaluated".into()),
            },
            None => empty_pricing(),
        };

        let compliance_checks = sqlx::query(
            "SELECT check_type, check_status, regulation_reference, policy_rule_id, result_summary, \
                    blocking, performed_by, performed_at \
             FROM apta_compliance.compliance_checks WHERE application_id = $1 ORDER BY check_type",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(ComplianceCheckReviewItem {
                check_type: row.try_get("check_type")?,
                status: row.try_get("check_status")?,
                regulation_reference: row.try_get("regulation_reference")?,
                policy_rule_id: row.try_get("policy_rule_id")?,
                summary: row.try_get("result_summary")?,
                blocking: row.try_get("blocking")?,
                performed_by: row.try_get("performed_by")?,
                performed_at: row.try_get::<DateTime<Utc>, _>("performed_at")?.to_rfc3339(),
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let policy_retrievals = sqlx::query(
            "SELECT r.retrieval_id, r.agent_code, r.query_text, pd.policy_document_id, pd.title, pd.version, \
                    ps.section_reference, ps.section_title, ps.section_text, r.relevance_bps, \
                    r.retrieval_engine_version, r.query_commitment_sha256, r.result_commitment_sha256, r.retrieved_at \
             FROM apta_compliance.policy_retrievals r \
             JOIN apta_compliance.policy_sections ps USING (policy_section_id) \
             JOIN apta_compliance.policy_documents pd USING (policy_document_id) \
             WHERE r.application_id = $1 ORDER BY r.retrieved_at, r.rank",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            Ok(PolicyRetrievalReviewItem {
                retrieval_id: row.try_get("retrieval_id")?,
                agent_code: row.try_get("agent_code")?,
                query_text: row.try_get("query_text")?,
                policy_document_id: row.try_get("policy_document_id")?,
                policy_title: row.try_get("title")?,
                policy_version: row.try_get("version")?,
                section_reference: row.try_get("section_reference")?,
                section_title: row.try_get("section_title")?,
                retrieved_text: row.try_get("section_text")?,
                relevance_bps: row.try_get("relevance_bps")?,
                retrieval_engine_version: row.try_get("retrieval_engine_version")?,
                query_commitment: row.try_get("query_commitment_sha256")?,
                result_commitment: row.try_get("result_commitment_sha256")?,
                retrieved_at: row.try_get::<DateTime<Utc>, _>("retrieved_at")?.to_rfc3339(),
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;

        let human_task = sqlx::query(
            "SELECT jsonb_build_object( \
                    'task_id', ht.task_id, 'task_type', ht.task_type, 'required_role', ht.required_role, \
                    'assigned_user_id', ht.assigned_user_id, 'assigned_user', su.display_name, \
                    'status', ht.task_status, 'reason', ht.reason, 'due_at', ht.due_at, \
                    'claimed_at', ht.claimed_at, 'decided_at', ht.decided_at, \
                    'decision_code', ht.decision_code, 'expected_decision_version', ht.expected_decision_version \
                ) AS task \
             FROM apta_agent.human_tasks ht \
             LEFT JOIN apta_core.staff_users su ON su.user_id = ht.assigned_user_id \
             WHERE ht.application_id = $1 ORDER BY ht.created_at DESC LIMIT 1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?
        .map(|row| row.try_get::<Value, _>("task"))
        .transpose()?;

        let custody = sqlx::query(
            "SELECT jsonb_build_object( \
                'model', 'institution_controlled', 'independently_verifiable', false, \
                'record_count', count(er.execution_record_id), \
                'first_record_commitment', min(er.payload_sha256), \
                'last_record_commitment', max(er.payload_sha256), \
                'warning', 'Conventional application logs are access-controlled but remain under institution custody.' \
             ) AS custody \
             FROM apta_evidence.execution_records er WHERE er.application_id = $1",
        )
        .bind(application_id)
        .fetch_one(&self.pool)
        .await?
        .try_get("custody")?;

        Ok(OperationalCaseReview {
            generated_at: Utc::now().to_rfc3339(),
            synthetic_data: true,
            actor,
            application: base.try_get("application")?,
            borrower: base.try_get("borrower")?,
            property: base.try_get("property")?,
            loan: base.try_get("loan")?,
            credit_reports,
            documents,
            agent_steps,
            agent_handoffs,
            decision,
            decision_factors,
            pricing,
            compliance_checks,
            policy_retrievals,
            human_task,
            evidence_custody: custody,
        })
    }

    async fn compliance_case_review(
        &self,
        application_id: &str,
        principal_id: &str,
    ) -> Result<ComplianceCaseReview, StorageError> {
        let case = self
            .operational_case_review(application_id, principal_id)
            .await?;
        if !case.actor.can_review_compliance {
            return Err(StorageError::OperationalUnauthorized(
                "compliance_review".into(),
            ));
        }
        let fair_lending_review = optional_json(
            &self.pool,
            "SELECT to_jsonb(fl) AS value FROM apta_compliance.fair_lending_reviews fl \
             WHERE fl.application_id = $1 ORDER BY fl.opened_at DESC LIMIT 1",
            application_id,
        )
        .await?;
        let complaint = optional_json(
            &self.pool,
            "SELECT to_jsonb(c) AS value FROM apta_compliance.applicant_complaints c \
             WHERE c.application_id = $1 ORDER BY c.received_at DESC LIMIT 1",
            application_id,
        )
        .await?;
        let adverse_action_notice = optional_json(
            &self.pool,
            "SELECT to_jsonb(n) AS value FROM apta_compliance.adverse_action_notices n \
             WHERE n.application_id = $1 ORDER BY n.generated_at DESC LIMIT 1",
            application_id,
        )
        .await?;
        let comparators = sqlx::query(
            "SELECT jsonb_build_object( \
                    'comparator_id', c.comparator_id, 'application_id', c.comparator_application_id, \
                    'loan_number', q.loan_number, 'borrower_name', q.borrower_name, \
                    'outcome', q.proposed_disposition, 'representative_score', q.representative_score, \
                    'dti_bps', q.calculated_dti_bps, 'ltv_bps', q.calculated_ltv_bps, \
                    'note_rate_bps', q.note_rate_bps, 'match_score_bps', c.match_score_bps, \
                    'legitimate_factor_differences', c.legitimate_factor_differences, \
                    'outcome_difference_explained', c.outcome_difference_explained, \
                    'comparison_summary', c.comparison_summary, 'analysis_version', c.analysis_version \
                ) AS value \
             FROM apta_compliance.fair_lending_comparators c \
             JOIN apta_compliance.fair_lending_reviews fl ON fl.review_id = c.review_id \
             JOIN apta_demo.operational_queue q ON q.application_id = c.comparator_application_id \
             WHERE fl.application_id = $1 ORDER BY c.match_score_bps DESC",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| row.try_get("value"))
        .collect::<Result<Vec<Value>, sqlx::Error>>()?;

        let protected_attribute_control = sqlx::query(
            "SELECT jsonb_build_object( \
                'monitoring_record_present', EXISTS(SELECT 1 FROM apta_compliance.hmda_records h WHERE h.application_id = a.application_id), \
                'decision_agents_have_monitoring_access', false, \
                'pricing_agents_have_monitoring_access', false, \
                'compliance_access_authorized', true, \
                'firewall_policy', 'PRIV-022', \
                'decision_payload_scan', CASE WHEN EXISTS ( \
                    SELECT 1 FROM apta_agent.agent_handoffs ah JOIN apta_agent.workflow_instances wi USING (workflow_id) \
                    WHERE wi.application_id = a.application_id \
                      AND lower(ah.payload_safe_view::text) ~ '(race|ethnicity|sex_reported|familial_status|religion)' \
                ) THEN 'exception' ELSE 'pass' END, \
                'monitoring_attributes', jsonb_build_array('ethnicity', 'race', 'sex', 'age'), \
                'control_explanation', 'Protected HMDA monitoring attributes are available to compliance for comparative review but excluded from underwriting, pricing, RAG, and inter-agent payloads.' \
             ) AS value FROM apta_core.applications a WHERE a.application_id = $1",
        )
        .bind(application_id)
        .fetch_one(&self.pool)
        .await?
        .try_get("value")?;

        let adverse_factor_count = case
            .decision_factors
            .iter()
            .filter(|factor| factor.adverse_action_reason)
            .count();
        let investigation_findings = vec![
            json!({
                "finding": "Decision reproducibility",
                "status": if case.decision.is_some() { "pass" } else { "not_available" },
                "detail": format!("{} decision factors and {} versioned policy retrievals are available for deterministic replay.", case.decision_factors.len(), case.policy_retrievals.len())
            }),
            json!({
                "finding": "Specific adverse-action reasons",
                "status": if adverse_factor_count > 0 { "pass" } else { "not_applicable" },
                "detail": format!("{adverse_factor_count} failed factor(s) are marked as principal adverse-action reasons and linked to source evidence.")
            }),
            json!({
                "finding": "Matched-file comparison",
                "status": if comparators.is_empty() { "not_started" } else { "pass" },
                "detail": format!("{} similarly situated approval files are available for comparison.", comparators.len())
            }),
            json!({
                "finding": "Evidence custody",
                "status": "control_gap",
                "detail": "The conventional execution chain is reproducible, but its logs remain institution-controlled and are not independently non-repudiable."
            }),
        ];

        Ok(ComplianceCaseReview {
            case,
            fair_lending_review,
            complaint,
            adverse_action_notice,
            comparators,
            protected_attribute_control,
            investigation_findings,
        })
    }

    async fn process_operational_application(
        &self,
        application_id: &str,
        principal_id: &str,
        processed_at: DateTime<Utc>,
    ) -> Result<WorkflowProcessingResult, StorageError> {
        let actor = resolve_actor(&self.pool, principal_id).await?;
        if !actor.can_start_workflow {
            return Err(StorageError::OperationalUnauthorized(
                "start_workflow".into(),
            ));
        }
        let mut tx = self.pool.begin().await?;
        let state = sqlx::query(
            "SELECT q.queue_category, q.workflow_status, q.representative_score, q.calculated_dti_bps, \
                    q.calculated_ltv_bps, wi.workflow_id, lr.product_code, lr.loan_amount_cents, \
                    tc.applicant_id, inc.qualifying_monthly_cents, aa.eligible_balance_cents, \
                    ap.appraised_value_cents, pr.contract_price_cents \
             FROM apta_demo.operational_queue q \
             JOIN apta_agent.workflow_instances wi USING (application_id) \
             JOIN apta_core.loan_requests lr USING (application_id) \
             JOIN apta_credit.tri_merge_credit tc USING (application_id) \
             JOIN apta_core.income_sources inc USING (application_id) \
             JOIN apta_core.asset_accounts aa USING (application_id) \
             JOIN apta_collateral.appraisals ap USING (application_id) \
             JOIN apta_core.properties pr USING (application_id) \
             WHERE q.application_id = $1 FOR UPDATE OF wi",
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| StorageError::NotFound(application_id.into()))?;
        let prior_queue: String = state.try_get("queue_category")?;
        if prior_queue == "human_review" {
            let existing =
                existing_processing_result(&mut tx, application_id, &prior_queue, true).await?;
            tx.commit().await?;
            return Ok(existing);
        }
        if prior_queue != "unprocessed" {
            return Err(StorageError::OperationalStateConflict(format!(
                "{application_id} is in {prior_queue}; only unprocessed cases can start"
            )));
        }
        let workflow_id: String = state.try_get("workflow_id")?;
        let score = i32::from(state.try_get::<i16, _>("representative_score")?);
        let dti_bps: i32 = state.try_get("calculated_dti_bps")?;
        let ltv_bps: i32 = state.try_get("calculated_ltv_bps")?;
        let disposition = if score < 660 || dti_bps > 5000 || ltv_bps > 9500 {
            "decline"
        } else {
            "approve_with_conditions"
        };
        let decision_id = format!("decision_{application_id}_v1_live");
        let human_task_id = format!("human_task_{application_id}_live");
        let quote_id = format!("quote_{application_id}_live");

        sqlx::query(
            "UPDATE apta_core.applications SET workflow_stage = 'decision_review', \
                    stage_entered_at = $2, assigned_owner_id = 'robert_ellis', \
                    assigned_team = 'West Retail · Pod 4', underwriting_version = underwriting_version + 1, \
                    aggregate_version = aggregate_version + 1, updated_at = $2 \
             WHERE application_id = $1",
        )
        .bind(application_id)
        .bind(processed_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE apta_agent.workflow_instances SET workflow_status = 'paused', current_step = 'human_authority', \
                    last_heartbeat_at = $2 WHERE application_id = $1",
        )
        .bind(application_id)
        .bind(processed_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE apta_agent.workflow_steps SET \
                    step_status = CASE WHEN step_sequence < 8 THEN 'completed' ELSE 'needs_review' END, \
                    attempt_count = CASE WHEN step_sequence < 8 THEN 1 ELSE 0 END, \
                    started_at = CASE WHEN step_sequence < 8 THEN $2 + step_sequence * interval '4 seconds' ELSE NULL END, \
                    completed_at = CASE WHEN step_sequence < 8 THEN $2 + step_sequence * interval '4 seconds 900 milliseconds' ELSE NULL END, \
                    input_commitment_sha256 = CASE WHEN step_sequence < 8 THEN encode(digest($1 || ':live:step:' || step_sequence || ':input', 'sha256'), 'hex') ELSE NULL END, \
                    output_commitment_sha256 = CASE WHEN step_sequence < 8 THEN encode(digest($1 || ':live:step:' || step_sequence || ':output', 'sha256'), 'hex') ELSE NULL END \
             WHERE workflow_id = $3",
        )
        .bind(application_id)
        .bind(processed_at)
        .bind(&workflow_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO apta_agent.agent_runs \
                (agent_run_id, workflow_id, step_id, agent_code, run_status, started_at, completed_at, \
                 duration_ms, input_evidence_manifest_sha256, output_sha256, policy_snapshot_id, \
                 model_snapshot_id, prompt_snapshot_id, safe_summary) \
             SELECT replace(ws.step_id, 'step_', 'run_live_'), ws.workflow_id, ws.step_id, ws.assigned_agent_code, \
                    'completed', ws.started_at, ws.completed_at, 880 + ws.step_sequence * 173, \
                    encode(digest($1 || ':live:manifest', 'sha256'), 'hex'), ws.output_commitment_sha256, \
                    'policy-bundle-2026.08', \
                    CASE WHEN ws.assigned_agent_code = 'document_agent' THEN 'document-intelligence-2026.08' ELSE 'deterministic-rust-2026.08' END, \
                    CASE WHEN ws.assigned_agent_code = 'document_agent' THEN 'document-grounding-prompt-2026.08' END, \
                    CASE ws.step_code \
                        WHEN 'document_intelligence' THEN 'Classified five documents and preserved source-field provenance.' \
                        WHEN 'three_bureau_credit' THEN 'Read three seeded bureau reports and selected the middle score.' \
                        WHEN 'income_assets' THEN 'Verified income, obligations, funds to close, and reserves.' \
                        WHEN 'collateral_appraisal' THEN 'Evaluated accepted appraisal and three local comparable sales.' \
                        WHEN 'product_pricing' THEN 'Applied effective rate sheet and non-protected pricing adjustments.' \
                        WHEN 'compliance_controls' THEN 'Evaluated ECOA, FCRA, ATR, HPML, privacy, and fair-lending controls.' \
                        ELSE 'Assembled a grounded recommendation and stopped at human authority.' END \
             FROM apta_agent.workflow_steps ws WHERE ws.workflow_id = $2 AND ws.step_sequence < 8",
        )
        .bind(application_id)
        .bind(&workflow_id)
        .execute(&mut *tx)
        .await?;
        insert_live_handoffs(&mut tx, application_id, &workflow_id, processed_at).await?;

        let note_rate =
            610 + ((800 - score).max(0) / 20) * 12 + if ltv_bps > 8000 { 25 } else { 0 };
        let apr = note_rate + 18;
        sqlx::query(
            "INSERT INTO apta_decisioning.pricing_quotes \
                (quote_id, application_id, product_code, quote_status, note_rate_bps, apr_bps, points_bps, \
                 lender_credit_cents, base_price_bps, adjustments, risk_price_adjustment_bps, generated_at, \
                 expires_at, pricing_engine_version, rate_sheet_id) \
             VALUES ($1, $2, $3, 'eligible', $4, $5, 0, 0, 600, \
                 jsonb_build_array( \
                    jsonb_build_object('factor','representative_credit_score','value',$6,'adjustment_bps',greatest(0,$4-610)), \
                    jsonb_build_object('factor','loan_to_value','value_bps',$7,'adjustment_bps',CASE WHEN $7 > 8000 THEN 25 ELSE 0 END)), \
                 greatest(0,$4-610), $8, $8 + interval '30 days', 'apta-pricing-rust-2026.08', 'RATE-2026-08-18-NATL')",
        )
        .bind(&quote_id)
        .bind(application_id)
        .bind(state.try_get::<String, _>("product_code")?)
        .bind(note_rate)
        .bind(apr)
        .bind(score)
        .bind(ltv_bps)
        .bind(processed_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO apta_compliance.pricing_compliance_assessments \
                (assessment_id, application_id, quote_id, apor_bps, apor_as_of, apor_source, \
                 apor_spread_bps, hpml_threshold_bps, hpml_status, hoepa_status, comparator_population_ref, \
                 comparator_median_rate_bps, comparator_delta_bps, state_review_status, calculation_version, \
                 assessment_commitment_sha256, assessed_at) \
             VALUES ($1, $2, $3, 565, DATE '2026-08-18', \
                 'Synthetic APOR fixture modeled on CFPB/FFIEC weekly table format', $4 - 565, 150, \
                 CASE WHEN $4 - 565 >= 150 THEN 'hpml' ELSE 'not_hpml' END, \
                 CASE WHEN $4 - 565 >= 650 THEN 'manual_review' ELSE 'not_high_cost' END, \
                 'cohort-live-conventional-2026q3', 640, $5 - 640, 'pass', \
                 'pricing-compliance-rust-2026.08', encode(digest($2 || ':live:pricing-assessment', 'sha256'), 'hex'), $6)",
        )
        .bind(format!("pricing_assessment_{application_id}_live"))
        .bind(application_id)
        .bind(&quote_id)
        .bind(apr)
        .bind(note_rate)
        .bind(processed_at)
        .execute(&mut *tx)
        .await?;
        insert_live_policy_and_compliance(&mut tx, application_id, processed_at).await?;

        let evidence_hash = sqlx::query(
            "SELECT manifest_sha256 FROM apta_evidence.evidence_manifests \
             WHERE application_id = $1 ORDER BY manifest_version DESC LIMIT 1",
        )
        .bind(application_id)
        .fetch_one(&mut *tx)
        .await?
        .try_get::<String, _>("manifest_sha256")?;
        let decision_commitment = sha256_prefixed(&format!(
            "{application_id}|{disposition}|{score}|{dti_bps}|{ltv_bps}|policy-bundle-2026.08"
        ));
        sqlx::query(
            "INSERT INTO apta_decisioning.underwriting_decisions \
                (decision_id, application_id, decision_version, disposition, authority_type, \
                 recommended_by_agent_run_id, decision_summary, policy_version, evidence_manifest_sha256, \
                 decision_status, created_at, decision_commitment_sha256, authority_snapshot) \
             VALUES ($1, $2, 1, $3, 'agent_recommendation', $4, \
                 CASE WHEN $3 = 'decline' THEN 'Agent recommends decline based on specific failed policy factors; human authority is required.' \
                      ELSE 'Agent recommends approval with conditions; human authority is required.' END, \
                 'policy-bundle-2026.08', $5, 'pending_review', $6, $7, \
                 jsonb_build_object('authority_boundary','human_underwriter_required','agent_final_decision_authority',false))",
        )
        .bind(&decision_id)
        .bind(application_id)
        .bind(disposition)
        .bind(format!("run_live_{application_id}_07"))
        .bind(evidence_hash)
        .bind(processed_at)
        .bind(&decision_commitment)
        .execute(&mut *tx)
        .await?;
        insert_live_decision_factors(&mut tx, &decision_id, disposition, score, dti_bps, ltv_bps)
            .await?;
        sqlx::query(
            "INSERT INTO apta_agent.human_tasks \
                (task_id, workflow_id, application_id, task_type, required_role, assigned_user_id, \
                 task_status, reason, due_at, created_at, expected_decision_version) \
             VALUES ($1, $2, $3, 'underwriting_authority', \
                 CASE WHEN $4 = 'decline' THEN 'senior_underwriter' ELSE 'underwriter' END, \
                 'robert_ellis', 'open', \
                 CASE WHEN $4 = 'decline' THEN 'Review proposed decline, evidence, policy citations, and adverse-action reasons.' \
                      ELSE 'Review recommendation, conditions, evidence, and policy findings.' END, \
                 $5 + interval '2 days', $5, 1)",
        )
        .bind(&human_task_id)
        .bind(&workflow_id)
        .bind(application_id)
        .bind(disposition)
        .bind(processed_at)
        .execute(&mut *tx)
        .await?;
        if disposition == "decline" {
            insert_live_fair_lending_review(&mut tx, application_id, processed_at).await?;
        }
        tx.commit().await?;
        Ok(WorkflowProcessingResult {
            application_id: application_id.into(),
            workflow_id,
            prior_queue,
            new_queue: "human_review".into(),
            completed_agent_steps: 7,
            recorded_handoffs: 6,
            proposed_disposition: disposition.into(),
            decision_id,
            human_task_id,
            evidence_custody: "institution_controlled".into(),
            idempotent_replay: false,
        })
    }

    async fn determine_operational_application(
        &self,
        application_id: &str,
        principal_id: &str,
        command: OperationalDeterminationCommand,
        determined_at: DateTime<Utc>,
    ) -> Result<OperationalDeterminationResult, StorageError> {
        let actor = resolve_actor(&self.pool, principal_id).await?;
        if !actor.can_determine {
            return Err(StorageError::OperationalUnauthorized(
                "human_determination".into(),
            ));
        }
        if !matches!(
            command.outcome.as_str(),
            "approve" | "approve_with_conditions" | "suspend" | "decline"
        ) {
            return Err(StorageError::OperationalValidation(
                "outcome must be approve, approve_with_conditions, suspend, or decline".into(),
            ));
        }
        if command.rationale.trim().len() < 20 {
            return Err(StorageError::OperationalValidation(
                "a substantive reviewer rationale of at least 20 characters is required".into(),
            ));
        }
        if command.outcome == "decline" && command.adverse_action_reason_codes.is_empty() {
            return Err(StorageError::OperationalValidation(
                "a decline requires at least one specific adverse-action reason".into(),
            ));
        }
        let mut tx = self.pool.begin().await?;
        let source = sqlx::query(
            "SELECT d.decision_id, d.decision_version, d.recommendation_id, d.evidence_manifest_sha256, \
                    d.disposition AS recommended_disposition, d.policy_version \
             FROM apta_decisioning.underwriting_decisions d \
             WHERE d.application_id = $1 ORDER BY d.decision_version DESC LIMIT 1 FOR UPDATE",
        )
        .bind(application_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| StorageError::OperationalStateConflict("no agent recommendation exists".into()))?;
        let source_status = sqlx::query(
            "SELECT decision_status FROM apta_decisioning.underwriting_decisions WHERE decision_id = $1",
        )
        .bind(source.try_get::<String, _>("decision_id")?)
        .fetch_one(&mut *tx)
        .await?
        .try_get::<String, _>("decision_status")?;
        if source_status == "final" {
            return Err(StorageError::OperationalStateConflict(
                "the latest determination is already final".into(),
            ));
        }
        let decision_version = source.try_get::<i32, _>("decision_version")? + 1;
        let decision_id = format!("decision_{application_id}_v{decision_version}_live");
        let source_decision_id: String = source.try_get("decision_id")?;
        let commitment = sha256_prefixed(&format!(
            "{application_id}|{decision_version}|{}|{}|{principal_id}",
            command.outcome,
            command.rationale.trim()
        ));
        let authority_snapshot = json!({
            "principal_id": principal_id,
            "display_name": actor.display_name,
            "role": actor.role,
            "team": actor.team,
            "authority_version": "mortgage-authority-2026.08",
            "assurance_level": "AAL2"
        });
        sqlx::query(
            "INSERT INTO apta_decisioning.underwriting_decisions \
                (decision_id, application_id, decision_version, disposition, authority_type, decided_by_user_id, \
                 decision_summary, policy_version, evidence_manifest_sha256, decision_status, decided_at, created_at, \
                 supersedes_decision_id, decision_commitment_sha256, authority_snapshot, override_applied, \
                 override_reason_code, override_rationale) \
             VALUES ($1, $2, $3, $4, 'human_underwriter', $5, $6, $7, $8, 'final', $9, $9, \
                 $10, $11, $12, $13, $14, $15)",
        )
        .bind(&decision_id)
        .bind(application_id)
        .bind(decision_version)
        .bind(&command.outcome)
        .bind(principal_id)
        .bind(command.rationale.trim())
        .bind(source.try_get::<String, _>("policy_version")?)
        .bind(source.try_get::<String, _>("evidence_manifest_sha256")?)
        .bind(determined_at)
        .bind(&source_decision_id)
        .bind(&commitment)
        .bind(&authority_snapshot)
        .bind(command.outcome != source.try_get::<String, _>("recommended_disposition")?)
        .bind(if command.outcome != source.try_get::<String, _>("recommended_disposition")? { Some("HUMAN_POLICY_OVERRIDE") } else { None })
        .bind(if command.outcome != source.try_get::<String, _>("recommended_disposition")? { Some(command.rationale.trim()) } else { None })
        .execute(&mut *tx)
        .await?;

        let reason_json = serde_json::to_value(&command.adverse_action_reason_codes)?;
        sqlx::query(
            "INSERT INTO apta_decisioning.operational_determinations \
                (operational_determination_id, application_id, source_decision_id, final_decision_id, \
                 principal_id, principal_role, outcome, rationale, adverse_action_reason_codes, \
                 authority_snapshot, determination_commitment_sha256, determined_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, replace($11, 'sha256:', ''), $12)",
        )
        .bind(format!("determination_{application_id}_v{decision_version}"))
        .bind(application_id)
        .bind(&source_decision_id)
        .bind(&decision_id)
        .bind(principal_id)
        .bind(&actor.role)
        .bind(&command.outcome)
        .bind(command.rationale.trim())
        .bind(reason_json)
        .bind(&authority_snapshot)
        .bind(&commitment)
        .bind(determined_at)
        .execute(&mut *tx)
        .await?;

        let (application_status, workflow_stage, task_status) = match command.outcome.as_str() {
            "decline" => ("declined", "adverse_action", "approved"),
            "suspend" => ("active", "underwriting", "returned"),
            _ => ("approved", "conditional_approval", "approved"),
        };
        sqlx::query(
            "UPDATE apta_core.applications SET application_status = $2, workflow_stage = $3, \
                    stage_entered_at = $4, aggregate_version = aggregate_version + 1, updated_at = $4 \
             WHERE application_id = $1",
        )
        .bind(application_id)
        .bind(application_status)
        .bind(workflow_stage)
        .bind(determined_at)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE apta_agent.human_tasks SET task_status = $2, decided_at = $3, \
                    decision_code = upper($4), rationale_commitment_sha256 = replace($5, 'sha256:', '') \
             WHERE application_id = $1 AND task_status IN ('open','claimed','escalated')",
        )
        .bind(application_id)
        .bind(task_status)
        .bind(determined_at)
        .bind(&command.outcome)
        .bind(&commitment)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE apta_agent.workflow_instances SET workflow_status = $2, current_step = $3, \
                    completed_at = CASE WHEN $2 = 'completed' THEN $4 ELSE NULL END, last_heartbeat_at = $4 \
             WHERE application_id = $1",
        )
        .bind(application_id)
        .bind(if command.outcome == "suspend" { "paused" } else { "completed" })
        .bind(workflow_stage)
        .bind(determined_at)
        .execute(&mut *tx)
        .await?;

        let notice_id = if command.outcome == "decline" {
            let notice_id = format!("notice_{application_id}_live");
            let reason_rows = sqlx::query(
                "SELECT reason_code, customer_text, factor_category \
                 FROM apta_decisioning.adverse_action_reason_catalog WHERE reason_code = ANY($1)",
            )
            .bind(&command.adverse_action_reason_codes)
            .fetch_all(&mut *tx)
            .await?;
            if reason_rows.len() != command.adverse_action_reason_codes.len() {
                return Err(StorageError::OperationalValidation(
                    "one or more adverse-action reason codes are not in the approved catalog"
                        .into(),
                ));
            }
            let reasons = reason_rows
                .into_iter()
                .map(|row| {
                    Ok(json!({
                        "reason_code": row.try_get::<String, _>("reason_code")?,
                        "customer_text": row.try_get::<String, _>("customer_text")?,
                        "factor_category": row.try_get::<String, _>("factor_category")?
                    }))
                })
                .collect::<Result<Vec<_>, sqlx::Error>>()?;
            sqlx::query(
                "INSERT INTO apta_compliance.adverse_action_notices \
                    (notice_id, application_id, decision_id, notice_status, principal_reasons, \
                     credit_score_disclosure, cra_contact_snapshot, generated_at) \
                 SELECT $1, $2, $3, 'draft', $4, \
                    jsonb_build_object('representative_score', tc.representative_score, 'selection_method', tc.selection_method), \
                    jsonb_agg(jsonb_build_object('bureau', br.bureau, 'report_reference', br.report_reference) ORDER BY br.bureau), $5 \
                 FROM apta_credit.tri_merge_credit tc \
                 JOIN apta_credit.bureau_reports br ON br.application_id = tc.application_id AND br.applicant_id = tc.applicant_id \
                 WHERE tc.application_id = $2 GROUP BY tc.representative_score, tc.selection_method",
            )
            .bind(&notice_id)
            .bind(application_id)
            .bind(&decision_id)
            .bind(serde_json::to_value(reasons)?)
            .bind(determined_at)
            .execute(&mut *tx)
            .await?;
            insert_live_fair_lending_review(&mut tx, application_id, determined_at).await?;
            Some(notice_id)
        } else {
            None
        };

        tx.commit().await?;
        Ok(OperationalDeterminationResult {
            application_id: application_id.into(),
            decision_id,
            decision_version,
            outcome: command.outcome,
            application_status: application_status.into(),
            workflow_stage: workflow_stage.into(),
            decided_by: principal_id.into(),
            decided_at: determined_at.to_rfc3339(),
            adverse_action_notice_id: notice_id,
            decision_commitment: commitment,
            evidence_custody: "institution_controlled".into(),
        })
    }
}

async fn optional_json(
    pool: &PgPool,
    sql: &str,
    application_id: &str,
) -> Result<Option<Value>, StorageError> {
    Ok(sqlx::query(sql)
        .bind(application_id)
        .fetch_optional(pool)
        .await?
        .map(|row| row.try_get::<Value, _>("value"))
        .transpose()?)
}

fn sha256_prefixed(value: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(value.as_bytes()))
}

async fn existing_processing_result(
    tx: &mut Transaction<'_, Postgres>,
    application_id: &str,
    prior_queue: &str,
    idempotent_replay: bool,
) -> Result<WorkflowProcessingResult, StorageError> {
    let row = sqlx::query(
        "SELECT wi.workflow_id, d.decision_id, d.disposition, ht.task_id, \
                (SELECT count(*) FROM apta_agent.workflow_steps ws WHERE ws.workflow_id = wi.workflow_id AND ws.step_status = 'completed')::bigint AS completed_steps, \
                (SELECT count(*) FROM apta_agent.agent_handoffs h WHERE h.workflow_id = wi.workflow_id)::bigint AS handoffs \
         FROM apta_agent.workflow_instances wi \
         JOIN LATERAL (SELECT ud.decision_id, ud.disposition FROM apta_decisioning.underwriting_decisions ud \
             WHERE ud.application_id = wi.application_id ORDER BY ud.decision_version DESC LIMIT 1) d ON TRUE \
         JOIN LATERAL (SELECT task_id FROM apta_agent.human_tasks task WHERE task.application_id = wi.application_id ORDER BY created_at DESC LIMIT 1) ht ON TRUE \
         WHERE wi.application_id = $1",
    )
    .bind(application_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(WorkflowProcessingResult {
        application_id: application_id.into(),
        workflow_id: row.try_get("workflow_id")?,
        prior_queue: prior_queue.into(),
        new_queue: "human_review".into(),
        completed_agent_steps: row.try_get::<i64, _>("completed_steps")? as u32,
        recorded_handoffs: row.try_get::<i64, _>("handoffs")? as u32,
        proposed_disposition: row.try_get("disposition")?,
        decision_id: row.try_get("decision_id")?,
        human_task_id: row.try_get("task_id")?,
        evidence_custody: "institution_controlled".into(),
        idempotent_replay,
    })
}

async fn insert_live_handoffs(
    tx: &mut Transaction<'_, Postgres>,
    application_id: &str,
    workflow_id: &str,
    processed_at: DateTime<Utc>,
) -> Result<(), StorageError> {
    sqlx::query(
        "WITH handoff(sequence, from_agent, to_agent, purpose) AS (VALUES \
            (1, 'document_agent', 'credit_agent', 'Provide identity, permissible-purpose, and consent references.'), \
            (2, 'credit_agent', 'income_agent', 'Provide tri-bureau score and monthly obligations.'), \
            (3, 'income_agent', 'appraisal_agent', 'Provide accepted income, assets, and reserves.'), \
            (4, 'appraisal_agent', 'pricing_agent', 'Provide accepted value, comparable analysis, and LTV.'), \
            (5, 'pricing_agent', 'compliance_agent', 'Provide rate-sheet adjustments, APR, and APOR inputs.'), \
            (6, 'compliance_agent', 'decision_agent', 'Provide policy findings and specific reason candidates.') \
         ) \
         INSERT INTO apta_agent.agent_handoffs \
            (handoff_id, workflow_id, sequence_number, from_agent_code, to_agent_code, purpose, \
             transport, payload_mode, payload_safe_view, payload_sha256, contains_restricted_fields, sent_at, acknowledged_at) \
         SELECT $1 || ':handoff:' || sequence, $2, sequence, from_agent, to_agent, purpose, \
                'institution_event_bus', 'conventional_readable', \
                CASE sequence \
                    WHEN 1 THEN jsonb_build_object('applicant_ref', tc.applicant_id, 'ssn_last4', p.ssn_last4, 'credit_pull_consent', 'granted') \
                    WHEN 2 THEN jsonb_build_object('representative_score', tc.representative_score, 'monthly_debt_cents', tc.combined_monthly_debt_cents, 'bureau_count', 3) \
                    WHEN 3 THEN jsonb_build_object('qualifying_monthly_cents', inc.qualifying_monthly_cents, 'eligible_assets_cents', aa.eligible_balance_cents) \
                    WHEN 4 THEN jsonb_build_object('appraised_value_cents', ap.appraised_value_cents, 'ltv_bps', lr.calculated_ltv_bps, 'comparable_count', 3) \
                    WHEN 5 THEN jsonb_build_object('rate_sheet_id', 'RATE-2026-08-18-NATL', 'score', tc.representative_score, 'ltv_bps', lr.calculated_ltv_bps) \
                    ELSE jsonb_build_object('protected_monitoring_attributes_available', false, 'human_review_required', true) END, \
                encode(digest($1 || ':live:handoff:' || sequence, 'sha256'), 'hex'), TRUE, \
                $3 + sequence * interval '5 seconds', $3 + sequence * interval '5 seconds 240 milliseconds' \
         FROM handoff \
         JOIN apta_credit.tri_merge_credit tc ON tc.application_id = $1 \
         JOIN apta_core.applicants p ON p.applicant_id = tc.applicant_id \
         JOIN apta_core.income_sources inc ON inc.application_id = $1 \
         JOIN apta_core.asset_accounts aa ON aa.application_id = $1 \
         JOIN apta_collateral.appraisals ap ON ap.application_id = $1 \
         JOIN apta_core.loan_requests lr ON lr.application_id = $1",
    )
    .bind(application_id)
    .bind(workflow_id)
    .bind(processed_at)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO apta_evidence.execution_records \
            (execution_record_id, application_id, workflow_id, sequence_number, event_type, actor_ref, \
             safe_payload, payload_sha256, previous_record_sha256, record_type, custody_model, created_at) \
         SELECT $1 || ':log:' || h.sequence_number, $1, $2, h.sequence_number, 'agent.handoff.acknowledged', h.from_agent_code, \
                jsonb_build_object('handoff_id',h.handoff_id,'purpose',h.purpose,'payload_mode',h.payload_mode), \
                h.payload_sha256, CASE WHEN h.sequence_number = 1 THEN NULL ELSE encode(digest($1 || ':live:log:' || (h.sequence_number - 1), 'sha256'), 'hex') END, \
                'application_log', 'institution_controlled', h.acknowledged_at \
         FROM apta_agent.agent_handoffs h WHERE h.workflow_id = $2",
    )
    .bind(application_id)
    .bind(workflow_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO apta_evidence.protected_handoffs \
            (envelope_id, handoff_id, protection_provider, protected_fields, plaintext_commitment_sha256, \
             recipient_ref, roundtrip_verified, created_at) \
         SELECT h.handoff_id || ':no-envelope', h.handoff_id, 'none', '[]'::jsonb, h.payload_sha256, \
                h.to_agent_code, NULL, h.sent_at FROM apta_agent.agent_handoffs h WHERE h.workflow_id = $1",
    )
    .bind(workflow_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_live_policy_and_compliance(
    tx: &mut Transaction<'_, Postgres>,
    application_id: &str,
    processed_at: DateTime<Utc>,
) -> Result<(), StorageError> {
    sqlx::query(
        "WITH retrieval(ordinal, agent_code, query_text, section_id, relevance) AS (VALUES \
            (1, 'credit_agent', 'What representative credit score rule applies?', 'section_credit_score', 9940), \
            (2, 'income_agent', 'What verified ability-to-repay factors apply?', 'section_atr_factors', 9820), \
            (3, 'pricing_agent', 'How must APR be compared with APOR?', 'section_hpml_spread', 9890), \
            (4, 'compliance_agent', 'What specific adverse-action reasons are required?', 'section_ecoa_specific_reasons', 9960), \
            (5, 'compliance_agent', 'How are similarly situated files compared?', 'section_fair_comparator', 9780), \
            (6, 'decision_agent', 'Which protected monitoring attributes are excluded?', 'section_privacy_isolation', 9910)) \
         INSERT INTO apta_compliance.policy_retrievals \
            (retrieval_id, application_id, agent_code, query_text, policy_section_id, rank, relevance_bps, \
             retrieval_engine_version, query_commitment_sha256, result_commitment_sha256, retrieved_at) \
         SELECT $1 || ':retrieval:' || ordinal, $1, agent_code, query_text, section_id, 1, relevance, \
                'apta-policy-retrieval-rust-2026.08', \
                encode(digest($1 || ':live:retrieval:' || ordinal || ':query', 'sha256'), 'hex'), \
                encode(digest($1 || ':live:retrieval:' || ordinal || ':result', 'sha256'), 'hex'), \
                $2 + ordinal * interval '1 second' FROM retrieval",
    )
    .bind(application_id)
    .bind(processed_at)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "WITH checks(ordinal, check_type, regulation_reference, rule_id, summary) AS (VALUES \
            (1, 'ecoa', '12 CFR Part 1002', 'ECOA-DECISION-210', 'Specific reasons trace to factors actually evaluated.'), \
            (2, 'fcra', '15 USC 1681 et seq.', 'FCRA-PURPOSE-115', 'Permissible purpose and score-disclosure inputs are present.'), \
            (3, 'fair_lending', 'ECOA / Fair Housing Act', 'FAIR-LENDING-501', 'Protected monitoring fields were unavailable to decision and pricing agents.'), \
            (4, 'state_high_cost', '12 CFR 1026.32/.35 + state matrix', 'HPML-102', 'APR-to-APOR and high-cost triggers were evaluated.'), \
            (5, 'privacy', 'GLBA / institutional privacy policy', 'PRIV-022', 'No protected monitoring attributes were found in decision payloads.')) \
         INSERT INTO apta_compliance.compliance_checks \
            (compliance_check_id, application_id, check_type, check_status, regulation_reference, \
             policy_rule_id, result_summary, blocking, performed_by, performed_at, evidence_refs) \
         SELECT $1 || ':compliance:' || ordinal, $1, check_type, 'pass', regulation_reference, rule_id, \
                summary, false, 'compliance_agent', $2 + ordinal * interval '1 second', jsonb_build_array($1, rule_id) \
         FROM checks",
    )
    .bind(application_id)
    .bind(processed_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_live_decision_factors(
    tx: &mut Transaction<'_, Postgres>,
    decision_id: &str,
    disposition: &str,
    score: i32,
    dti_bps: i32,
    ltv_bps: i32,
) -> Result<(), StorageError> {
    sqlx::query(
        "WITH factors(sequence, code, category, description, rule_id, observed, threshold, evidence_ref, adverse) AS (VALUES \
            (1, 'CREDIT_SCORE', 'credit', 'Representative middle score evaluated against product minimum.', 'CR-101', $3::text, '660 minimum', 'apta_credit.bureau_reports', $2 = 'decline' AND $3 < 660), \
            (2, 'TOTAL_DTI', 'capacity', 'Verified obligations evaluated against qualifying income.', 'CAP-204', $4::text || ' bps', '4500 bps standard / 5000 bps maximum', 'apta_core.income_sources + liabilities', $2 = 'decline' AND $4 > 5000), \
            (3, 'COLLATERAL_LTV', 'collateral', 'LTV calculated from accepted collateral value.', 'COL-224', $5::text || ' bps', '9500 bps maximum', 'apta_collateral.appraisals', $2 = 'decline' AND $5 > 9500), \
            (4, 'PRICING_APOR', 'pricing', 'APR compared with effective APOR and rate sheet.', 'HPML-102', 'calculated', 'applicable spread threshold', 'pricing_compliance_assessments', false), \
            (5, 'PROTECTED_DATA_FIREWALL', 'compliance', 'Protected monitoring fields excluded from decision payload.', 'PRIV-022', 'false', 'must be absent', 'hmda monitoring firewall', false)) \
         INSERT INTO apta_decisioning.decision_factors \
            (decision_id, factor_sequence, factor_code, factor_category, factor_description, policy_rule_id, \
             observed_value, threshold_value, evidence_refs, adverse_action_reason) \
         SELECT $1, sequence, code, category, description, rule_id, observed, threshold, \
                jsonb_build_array(evidence_ref), adverse FROM factors",
    )
    .bind(decision_id)
    .bind(disposition)
    .bind(score)
    .bind(dti_bps)
    .bind(ltv_bps)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_live_fair_lending_review(
    tx: &mut Transaction<'_, Postgres>,
    application_id: &str,
    opened_at: DateTime<Utc>,
) -> Result<(), StorageError> {
    sqlx::query(
        "INSERT INTO apta_compliance.fair_lending_reviews \
            (review_id, application_id, trigger_type, protected_class_data_used_in_decision, \
             comparator_population_ref, pricing_delta_bps, matched_policy_result, review_status, \
             reviewed_by_user_id, agent_decision_reproducible, evidence_chain_status, conclusion, opened_at) \
         SELECT $1 || ':fair-lending', $1, 'decline_complaint', false, $1 || ':matched-cohort:v1', 0, \
                'Outcome reproduces from non-protected credit, capacity, collateral, product, and rate-sheet facts.', \
                'open', 'ada_brooks', true, 'conventional_logs', \
                'Compliance review is open. Conventional logs support replay but remain institution-custodied evidence.', $2 \
         WHERE NOT EXISTS (SELECT 1 FROM apta_compliance.fair_lending_reviews WHERE application_id = $1)",
    )
    .bind(application_id)
    .bind(opened_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
