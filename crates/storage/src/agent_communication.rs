use apta_domain::{
    AgentCommunication, AgentCommunicationLedger, CommunicationAgent, CommunicationEvidence,
    CommunicationPayload, CommunicationSource,
};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::Row;

use crate::{MemoryCaseRepository, PostgresCaseRepository, StorageError};

#[async_trait]
pub trait AgentCommunicationRepository: Send + Sync {
    async fn agent_communication_ledger(
        &self,
        application_id: &str,
    ) -> Result<AgentCommunicationLedger, StorageError>;
}

#[async_trait]
impl AgentCommunicationRepository for MemoryCaseRepository {
    async fn agent_communication_ledger(
        &self,
        application_id: &str,
    ) -> Result<AgentCommunicationLedger, StorageError> {
        let application = crate::CaseRepository::get(self, application_id).await?;
        let workflow_id = format!(
            "workflow_{}",
            application_id.trim_start_matches("app_demo_")
        );
        let timestamp = Utc::now();
        let payloads = [
            json!({
                "applicant_ref": application.borrower.applicant_ref,
                "ssn_last4": application.borrower.ssn_masked.chars().filter(char::is_ascii_digit).collect::<String>().chars().rev().take(4).collect::<String>().chars().rev().collect::<String>(),
                "credit_pull_consent": "granted"
            }),
            json!({
                "representative_score": application.borrower.fico,
                "monthly_debt": metric_value(&application, "debt"),
                "finding_count": application.decision.actual_reasons.len()
            }),
            json!({
                "qualifying_monthly_income": metric_value(&application, "income"),
                "excluded_income_present": false
            }),
            json!({
                "appraised_value_cents": application.property.appraised_value_cents,
                "ltv_bps": if application.property.appraised_value_cents > 0 { application.loan.amount_cents * 10_000 / application.property.appraised_value_cents } else { 0 },
                "review_status": application.property.title_status
            }),
        ];
        let catalog = [
            (
                "document_agent",
                "Document intelligence",
                "Extract and validate application evidence",
                "credit_agent",
                "Credit analysis",
                "Assemble tri-bureau credit facts",
                "Provide verified identity and consent references for the authorized bureau pull.",
            ),
            (
                "credit_agent",
                "Credit analysis",
                "Assemble tri-bureau credit facts",
                "pricing_agent",
                "Risk-based pricing",
                "Price eligible mortgage products",
                "Provide representative score, monthly debt, and credit-policy findings for pricing.",
            ),
            (
                "income_agent",
                "Income verification",
                "Calculate stable qualifying income",
                "decision_agent",
                "Decision synthesis",
                "Assemble the controlled recommendation",
                "Provide accepted qualifying income, excluded income, and supporting evidence references.",
            ),
            (
                "appraisal_agent",
                "Collateral valuation",
                "Evaluate appraisal and local comparables",
                "decision_agent",
                "Decision synthesis",
                "Assemble the controlled recommendation",
                "Provide final appraised value, LTV impact, and collateral exceptions.",
            ),
        ];

        let communications = catalog
            .into_iter()
            .enumerate()
            .map(
                |(
                    index,
                    (
                        from_code,
                        from_name,
                        from_responsibility,
                        to_code,
                        to_name,
                        to_responsibility,
                        purpose,
                    ),
                )| {
                    let sequence = (index + 1) as u32;
                    let payload_sha256 = format!("memory-demo-{}-{sequence:02}", application_id);
                    AgentCommunication {
                        handoff_id: format!("handoff-memory-{application_id}-{sequence:02}"),
                        sequence_number: sequence,
                        purpose: purpose.into(),
                        transport: "in_process_event_bus".into(),
                        sent_at: timestamp.to_rfc3339(),
                        acknowledged_at: Some(timestamp.to_rfc3339()),
                        from: memory_agent(from_code, from_name, from_responsibility),
                        to: memory_agent(to_code, to_name, to_responsibility),
                        payload: CommunicationPayload {
                            mode: "conventional_readable".into(),
                            safe_view: payloads[index].clone(),
                            payload_commitment_sha256: payload_sha256.clone(),
                            contains_restricted_fields: true,
                            envelope_id: None,
                            protection_provider: "none".into(),
                            protected_fields: vec![],
                            protected_payload_commitment_sha256: None,
                            recipient_ref: to_code.into(),
                            roundtrip_verified: None,
                            platform_contract_id: None,
                            protection_evidence: vec![],
                        },
                        evidence: CommunicationEvidence {
                            record_id: format!("memory-log-{application_id}-{sequence:02}"),
                            event_type: "agent.handoff.acknowledged".into(),
                            actor_ref: from_code.into(),
                            record_type: "application_log".into(),
                            custody_model: "institution_controlled".into(),
                            created_at: timestamp.to_rfc3339(),
                            payload_sha256,
                            previous_record_sha256: (sequence > 1).then(|| {
                                format!("memory-demo-{}-{:02}", application_id, sequence - 1)
                            }),
                            external_receipt_id: None,
                            receipt_location: None,
                            signature_algorithm: None,
                            block_height: None,
                            batch_id: None,
                            verification_status: "not_independently_verifiable".into(),
                        },
                    }
                },
            )
            .collect();

        Ok(AgentCommunicationLedger {
            application_id: application_id.into(),
            loan_number: application.summary.loan_number,
            workflow_id,
            execution_mode: "conventional".into(),
            generated_at: timestamp.to_rfc3339(),
            source: CommunicationSource {
                projection: "memory_demo_projection".into(),
                handoff_relation: "memory_case_repository".into(),
                protection_relation: "none".into(),
                evidence_relation: "memory_audit_projection".into(),
            },
            communications,
        })
    }
}

fn memory_agent(code: &str, display_name: &str, responsibility: &str) -> CommunicationAgent {
    CommunicationAgent {
        code: code.into(),
        display_name: display_name.into(),
        responsibility: responsibility.into(),
        implementation_kind: "deterministic_rust".into(),
    }
}

fn metric_value(application: &apta_domain::ApplicationDetail, needle: &str) -> String {
    application
        .calculations
        .iter()
        .find(|metric| metric.label.to_lowercase().contains(needle))
        .map(|metric| metric.value.clone())
        .unwrap_or_else(|| "not projected in memory mode".into())
}

#[async_trait]
impl AgentCommunicationRepository for PostgresCaseRepository {
    async fn agent_communication_ledger(
        &self,
        application_id: &str,
    ) -> Result<AgentCommunicationLedger, StorageError> {
        let workflow = sqlx::query(
            "SELECT wi.workflow_id, wi.execution_mode, a.loan_number \
             FROM apta_agent.workflow_instances wi \
             JOIN apta_core.applications a USING (application_id) \
             WHERE wi.application_id = $1",
        )
        .bind(application_id)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| StorageError::NotFound(application_id.to_string()))?;
        let workflow_id: String = workflow.try_get("workflow_id")?;

        let rows = sqlx::query(
            "SELECT h.handoff_id, h.sequence_number, h.purpose, h.transport, \
                    h.payload_mode, h.payload_safe_view, h.payload_sha256, \
                    h.contains_restricted_fields, h.tcrypt_envelope_id, h.sent_at, \
                    h.acknowledged_at, \
                    sender.agent_code AS from_code, sender.display_name AS from_name, \
                    sender.responsibility AS from_responsibility, \
                    sender.implementation_kind AS from_implementation_kind, \
                    recipient.agent_code AS to_code, recipient.display_name AS to_name, \
                    recipient.responsibility AS to_responsibility, \
                    recipient.implementation_kind AS to_implementation_kind, \
                    ph.envelope_id, ph.protection_provider, ph.protected_fields, \
                    ph.protected_payload_commitment_sha256, ph.recipient_ref, \
                    ph.roundtrip_verified, ph.platform_contract_id, \
                    evidence.execution_record_id, evidence.event_type, evidence.actor_ref, \
                    evidence.record_type, evidence.custody_model, evidence.created_at AS evidence_created_at, \
                    evidence.payload_sha256 AS evidence_payload_sha256, \
                    evidence.previous_record_sha256, evidence.external_receipt_id, \
                    evidence.signature_algorithm, evidence.block_height, evidence.batch_id \
             FROM apta_agent.agent_handoffs h \
             JOIN apta_agent.agent_definitions sender ON sender.agent_code = h.from_agent_code \
             JOIN apta_agent.agent_definitions recipient ON recipient.agent_code = h.to_agent_code \
             LEFT JOIN apta_evidence.protected_handoffs ph ON ph.handoff_id = h.handoff_id \
             LEFT JOIN LATERAL ( \
                SELECT er.* FROM apta_evidence.execution_records er \
                WHERE er.workflow_id = h.workflow_id AND er.actor_ref = h.from_agent_code \
                ORDER BY abs(extract(epoch FROM (er.created_at - h.sent_at))), er.sequence_number \
                LIMIT 1 \
             ) evidence ON TRUE \
             WHERE h.workflow_id = $1 \
             ORDER BY h.sequence_number",
        )
        .bind(&workflow_id)
        .fetch_all(&self.pool)
        .await?;

        let communications = rows
            .into_iter()
            .map(|row| row_to_communication(row))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(AgentCommunicationLedger {
            application_id: application_id.into(),
            loan_number: workflow.try_get("loan_number")?,
            workflow_id,
            execution_mode: workflow.try_get("execution_mode")?,
            generated_at: Utc::now().to_rfc3339(),
            source: CommunicationSource {
                projection: "postgresql_live_projection".into(),
                handoff_relation: "apta_agent.agent_handoffs".into(),
                protection_relation: "apta_evidence.protected_handoffs".into(),
                evidence_relation: "apta_evidence.execution_records".into(),
            },
            communications,
        })
    }
}

fn row_to_communication(row: sqlx::postgres::PgRow) -> Result<AgentCommunication, sqlx::Error> {
    let sequence_number: i32 = row.try_get("sequence_number")?;
    let sent_at: DateTime<Utc> = row.try_get("sent_at")?;
    let evidence_created_at: Option<DateTime<Utc>> = row.try_get("evidence_created_at")?;
    let handoff_id: String = row.try_get("handoff_id")?;
    let payload_sha256: String = row.try_get("payload_sha256")?;
    let from_code: String = row.try_get("from_code")?;
    let recipient_ref = row
        .try_get::<Option<String>, _>("recipient_ref")?
        .unwrap_or_else(|| row.try_get::<String, _>("to_code").unwrap_or_default());
    let external_receipt_id: Option<String> = row.try_get("external_receipt_id")?;
    let record_type = row
        .try_get::<Option<String>, _>("record_type")?
        .unwrap_or_else(|| "application_log".into());
    let custody_model = row
        .try_get::<Option<String>, _>("custody_model")?
        .unwrap_or_else(|| "institution_controlled".into());

    Ok(AgentCommunication {
        handoff_id: handoff_id.clone(),
        sequence_number: sequence_number as u32,
        purpose: row.try_get("purpose")?,
        transport: row.try_get("transport")?,
        sent_at: sent_at.to_rfc3339(),
        acknowledged_at: row
            .try_get::<Option<DateTime<Utc>>, _>("acknowledged_at")?
            .map(|value| value.to_rfc3339()),
        from: CommunicationAgent {
            code: from_code.clone(),
            display_name: row.try_get("from_name")?,
            responsibility: row.try_get("from_responsibility")?,
            implementation_kind: row.try_get("from_implementation_kind")?,
        },
        to: CommunicationAgent {
            code: row.try_get("to_code")?,
            display_name: row.try_get("to_name")?,
            responsibility: row.try_get("to_responsibility")?,
            implementation_kind: row.try_get("to_implementation_kind")?,
        },
        payload: CommunicationPayload {
            mode: row.try_get("payload_mode")?,
            safe_view: row.try_get::<Value, _>("payload_safe_view")?,
            payload_commitment_sha256: payload_sha256.clone(),
            contains_restricted_fields: row.try_get("contains_restricted_fields")?,
            envelope_id: row
                .try_get::<Option<String>, _>("envelope_id")?
                .or(row.try_get::<Option<String>, _>("tcrypt_envelope_id")?),
            protection_provider: row
                .try_get::<Option<String>, _>("protection_provider")?
                .unwrap_or_else(|| "none".into()),
            protected_fields: row
                .try_get::<Option<Value>, _>("protected_fields")?
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default(),
            protected_payload_commitment_sha256: row
                .try_get("protected_payload_commitment_sha256")?,
            recipient_ref,
            roundtrip_verified: row.try_get("roundtrip_verified")?,
            platform_contract_id: row.try_get("platform_contract_id")?,
            protection_evidence: vec![],
        },
        evidence: CommunicationEvidence {
            record_id: row
                .try_get::<Option<String>, _>("execution_record_id")?
                .unwrap_or_else(|| format!("{handoff_id}:operational-log")),
            event_type: row
                .try_get::<Option<String>, _>("event_type")?
                .unwrap_or_else(|| "agent.handoff.acknowledged".into()),
            actor_ref: row
                .try_get::<Option<String>, _>("actor_ref")?
                .unwrap_or(from_code),
            record_type: record_type.clone(),
            custody_model: custody_model.clone(),
            created_at: evidence_created_at.unwrap_or(sent_at).to_rfc3339(),
            payload_sha256: row
                .try_get::<Option<String>, _>("evidence_payload_sha256")?
                .unwrap_or(payload_sha256),
            previous_record_sha256: row.try_get("previous_record_sha256")?,
            external_receipt_id,
            receipt_location: None,
            signature_algorithm: row.try_get("signature_algorithm")?,
            block_height: row.try_get("block_height")?,
            batch_id: row.try_get("batch_id")?,
            verification_status: if record_type == "signed_receipt"
                && custody_model == "weilliptic_finalized"
            {
                "platform_finalized".into()
            } else {
                "not_independently_verifiable".into()
            },
        },
    })
}
