use apta_domain::{
    AgentCommunication, AgentCommunicationLedger, AgentCommunicationProofContext,
    CommunicationAgent, CommunicationEvidence, CommunicationPayload, CommunicationSource,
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
    async fn persist_agent_communication_proof(
        &self,
        ledger: &AgentCommunicationLedger,
    ) -> Result<(), StorageError>;
}

#[async_trait]
impl AgentCommunicationRepository for MemoryCaseRepository {
    async fn agent_communication_ledger(
        &self,
        application_id: &str,
    ) -> Result<AgentCommunicationLedger, StorageError> {
        if let Some(proof) = self
            .agent_communication_proofs
            .read()
            .await
            .get(application_id)
            .cloned()
        {
            return Ok(proof);
        }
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
                            protection_method: None,
                            key_reference: None,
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
            proof_context: AgentCommunicationProofContext {
                workflow_version: application.versions.workflow,
                policy_version: application.versions.policy,
                evidence_manifest_sha256: application.versions.evidence_manifest_sha256_short,
            },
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

    async fn persist_agent_communication_proof(
        &self,
        ledger: &AgentCommunicationLedger,
    ) -> Result<(), StorageError> {
        validate_proven_ledger(ledger)?;
        self.agent_communication_proofs
            .write()
            .await
            .insert(ledger.application_id.clone(), ledger.clone());
        Ok(())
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
            "SELECT wi.workflow_id, wi.execution_mode, wi.workflow_version, a.loan_number, \
                    coalesce((SELECT d.policy_version FROM apta_decisioning.underwriting_decisions d \
                        WHERE d.application_id = wi.application_id ORDER BY d.decision_version DESC LIMIT 1), \
                        'policy-bundle-2026.08') AS policy_version, \
                    coalesce((SELECT em.manifest_sha256 FROM apta_evidence.evidence_manifests em \
                        WHERE em.application_id = wi.application_id ORDER BY em.manifest_version DESC LIMIT 1), \
                        encode(digest(wi.workflow_id || ':evidence-manifest', 'sha256'), 'hex')) AS evidence_manifest_sha256 \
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
                    CASE WHEN ph.protection_provider = 'tcrypt' THEN 'tokenized' \
                         WHEN ph.protection_provider = 'apta_secure_envelope' THEN 'encrypted_envelope' \
                         ELSE h.payload_mode END AS projected_payload_mode, \
                    coalesce(ph.protected_payload_safe_view, h.payload_safe_view) AS projected_payload_safe_view, h.payload_sha256, \
                    h.contains_restricted_fields, h.tcrypt_envelope_id, h.sent_at, \
                    h.acknowledged_at, \
                    sender.agent_code AS from_code, sender.display_name AS from_name, \
                    sender.responsibility AS from_responsibility, \
                    sender.implementation_kind AS from_implementation_kind, \
                    recipient.agent_code AS to_code, recipient.display_name AS to_name, \
                    recipient.responsibility AS to_responsibility, \
                    recipient.implementation_kind AS to_implementation_kind, \
                    ph.envelope_id, ph.protection_provider, ph.protection_method, ph.key_reference, ph.protected_fields, \
                    ph.protected_payload_commitment_sha256, ph.recipient_ref, \
                    ph.roundtrip_verified, ph.platform_contract_id, \
                    evidence.execution_record_id, evidence.event_type, evidence.actor_ref, \
                    evidence.record_type, evidence.custody_model, evidence.created_at AS evidence_created_at, \
                    evidence.payload_sha256 AS evidence_payload_sha256, \
                    evidence.previous_record_sha256, evidence.external_receipt_id, \
                    evidence.receipt_location, evidence.signature_algorithm, evidence.block_height, evidence.batch_id, \
                    coalesce((SELECT jsonb_agg(jsonb_build_object( \
                        'field', tx.field_name, 'reference_commitment', tx.reference_commitment_sha256, \
                        'location', tx.location, 'roundtrip_verified', tx.roundtrip_verified, \
                        'mask_block_height', tx.mask_block_height, 'mask_batch_id', tx.mask_batch_id, \
                        'mask_result_sha256', tx.mask_result_sha256, \
                        'unmask_block_height', tx.unmask_block_height, 'unmask_batch_id', tx.unmask_batch_id, \
                        'unmask_result_sha256', tx.unmask_result_sha256, \
                        'algorithm', 'TCrypt mask/unmask') ORDER BY tx.field_name) \
                        FROM apta_evidence.tcrypt_field_transactions tx WHERE tx.handoff_id = h.handoff_id), \
                    (SELECT jsonb_agg(jsonb_build_object( \
                        'field', fp.field_name, 'reference_commitment', fp.reference_commitment_sha256, \
                        'location', 0, 'roundtrip_verified', fp.roundtrip_verified, \
                        'mask_block_height', 0, 'mask_batch_id', '', 'mask_result_sha256', '', \
                        'unmask_block_height', 0, 'unmask_batch_id', '', 'unmask_result_sha256', '', \
                        'algorithm', fp.algorithm, 'key_id', fp.key_id, 'nonce_sha256', fp.nonce_sha256, \
                        'aad_sha256', fp.aad_sha256, 'ciphertext_sha256', fp.ciphertext_sha256) ORDER BY fp.field_name) \
                        FROM apta_evidence.handoff_field_protections fp WHERE fp.handoff_id = h.handoff_id), \
                    '[]'::jsonb) AS protection_evidence \
             FROM apta_agent.agent_handoffs h \
             JOIN apta_agent.agent_definitions sender ON sender.agent_code = h.from_agent_code \
             JOIN apta_agent.agent_definitions recipient ON recipient.agent_code = h.to_agent_code \
             LEFT JOIN apta_evidence.protected_handoffs ph ON ph.handoff_id = h.handoff_id \
             LEFT JOIN LATERAL ( \
                SELECT er.* FROM apta_evidence.execution_records er \
                WHERE er.workflow_id = h.workflow_id AND er.actor_ref = h.from_agent_code \
                ORDER BY CASE \
                    WHEN er.external_receipt_id IS NOT NULL AND er.sequence_number = h.sequence_number THEN 0 \
                    WHEN er.external_receipt_id IS NOT NULL THEN 1 \
                    ELSE 2 END, \
                    abs(extract(epoch FROM (er.created_at - h.sent_at))), er.sequence_number \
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
            .map(row_to_communication)
            .collect::<Result<Vec<_>, _>>()?;

        let execution_mode: String = workflow.try_get("execution_mode")?;
        let weilliptic_proven = execution_mode == "weilliptic";
        Ok(AgentCommunicationLedger {
            application_id: application_id.into(),
            loan_number: workflow.try_get("loan_number")?,
            workflow_id,
            proof_context: AgentCommunicationProofContext {
                workflow_version: workflow.try_get("workflow_version")?,
                policy_version: workflow.try_get("policy_version")?,
                evidence_manifest_sha256: workflow.try_get("evidence_manifest_sha256")?,
            },
            execution_mode,
            generated_at: Utc::now().to_rfc3339(),
            source: CommunicationSource {
                projection: if weilliptic_proven {
                    "postgresql_plus_live_weilliptic_projection".into()
                } else {
                    "postgresql_live_projection".into()
                },
                handoff_relation: "apta_agent.agent_handoffs".into(),
                protection_relation: if weilliptic_proven {
                    "apta_evidence.protected_handoffs + apta_evidence.handoff_field_protections"
                        .into()
                } else {
                    "apta_evidence.protected_handoffs".into()
                },
                evidence_relation: if weilliptic_proven {
                    "apta_evidence.execution_records (Weilliptic auditor receipts)".into()
                } else {
                    "apta_evidence.execution_records".into()
                },
            },
            communications,
        })
    }

    async fn persist_agent_communication_proof(
        &self,
        ledger: &AgentCommunicationLedger,
    ) -> Result<(), StorageError> {
        validate_proven_ledger(ledger)?;
        let mut transaction = self.pool.begin().await?;
        let workflow_id: String = sqlx::query_scalar(
            "SELECT workflow_id FROM apta_agent.workflow_instances WHERE workflow_id = $1 AND application_id = $2",
        )
        .bind(&ledger.workflow_id)
        .bind(&ledger.application_id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or_else(|| {
            StorageError::AgentCommunicationIntegrity(format!(
                "workflow {} does not belong to application {}",
                ledger.workflow_id, ledger.application_id
            ))
        })?;

        for communication in &ledger.communications {
            let protected_payload_commitment = communication
                .payload
                .protected_payload_commitment_sha256
                .as_deref()
                .ok_or_else(|| {
                    StorageError::AgentCommunicationIntegrity(format!(
                        "handoff {} is missing its protected payload commitment",
                        communication.handoff_id
                    ))
                })?;
            let envelope_id = communication
                .payload
                .envelope_id
                .as_deref()
                .ok_or_else(|| {
                    StorageError::AgentCommunicationIntegrity(format!(
                        "handoff {} is missing its protected-envelope record identifier",
                        communication.handoff_id
                    ))
                })?;
            let external_receipt_id = communication
                .evidence
                .external_receipt_id
                .as_deref()
                .ok_or_else(|| {
                    StorageError::AgentCommunicationIntegrity(format!(
                        "handoff {} is missing its auditor-issued receipt identifier",
                        communication.handoff_id
                    ))
                })?;
            let created_at = communication
                .evidence
                .created_at
                .parse::<DateTime<Utc>>()
                .map_err(|error| {
                    StorageError::AgentCommunicationIntegrity(format!(
                        "handoff {} has an invalid receipt timestamp: {error}",
                        communication.handoff_id
                    ))
                })?;
            let protected_fields = serde_json::to_value(&communication.payload.protected_fields)?;

            sqlx::query(
                "INSERT INTO apta_evidence.protected_handoffs \
                    (envelope_id, handoff_id, protection_provider, protection_method, key_reference, protected_fields, plaintext_commitment_sha256, \
                     protected_payload_commitment_sha256, recipient_ref, roundtrip_verified, platform_contract_id, \
                     protected_payload_safe_view, created_at) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,TRUE,$10,$11,$12) \
                 ON CONFLICT (handoff_id) DO UPDATE SET \
                    envelope_id = EXCLUDED.envelope_id, protection_provider = EXCLUDED.protection_provider, \
                    protection_method = EXCLUDED.protection_method, key_reference = EXCLUDED.key_reference, \
                    protected_fields = EXCLUDED.protected_fields, plaintext_commitment_sha256 = EXCLUDED.plaintext_commitment_sha256, \
                    protected_payload_commitment_sha256 = EXCLUDED.protected_payload_commitment_sha256, \
                    recipient_ref = EXCLUDED.recipient_ref, roundtrip_verified = EXCLUDED.roundtrip_verified, \
                    platform_contract_id = EXCLUDED.platform_contract_id, \
                    protected_payload_safe_view = EXCLUDED.protected_payload_safe_view, created_at = EXCLUDED.created_at",
            )
            .bind(envelope_id)
            .bind(&communication.handoff_id)
            .bind(&communication.payload.protection_provider)
            .bind(&communication.payload.protection_method)
            .bind(&communication.payload.key_reference)
            .bind(protected_fields)
            .bind(&communication.payload.payload_commitment_sha256)
            .bind(protected_payload_commitment)
            .bind(&communication.payload.recipient_ref)
            .bind(&communication.payload.platform_contract_id)
            .bind(&communication.payload.safe_view)
            .bind(created_at)
            .execute(&mut *transaction)
            .await?;

            sqlx::query(
                "DELETE FROM apta_evidence.handoff_field_protections WHERE handoff_id = $1",
            )
            .bind(&communication.handoff_id)
            .execute(&mut *transaction)
            .await?;

            sqlx::query(
                "DELETE FROM apta_evidence.tcrypt_field_transactions WHERE handoff_id = $1",
            )
            .bind(&communication.handoff_id)
            .execute(&mut *transaction)
            .await?;
            for field in &communication.payload.protection_evidence {
                sqlx::query(
                    "INSERT INTO apta_evidence.handoff_field_protections \
                        (handoff_id, field_name, protection_provider, algorithm, key_id, \
                         reference_commitment_sha256, nonce_sha256, aad_sha256, ciphertext_sha256, \
                         roundtrip_verified, provider_evidence, created_at) \
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
                )
                .bind(&communication.handoff_id)
                .bind(&field.field)
                .bind(&communication.payload.protection_provider)
                .bind(field.algorithm.as_deref().unwrap_or("TCrypt mask/unmask"))
                .bind(&field.key_id)
                .bind(&field.reference_commitment)
                .bind(&field.nonce_sha256)
                .bind(&field.aad_sha256)
                .bind(&field.ciphertext_sha256)
                .bind(field.roundtrip_verified)
                .bind(json!({
                    "location": field.location,
                    "mask_block_height": field.mask_block_height,
                    "mask_batch_id": field.mask_batch_id,
                    "mask_result_sha256": field.mask_result_sha256,
                    "unmask_block_height": field.unmask_block_height,
                    "unmask_batch_id": field.unmask_batch_id,
                    "unmask_result_sha256": field.unmask_result_sha256,
                }))
                .bind(created_at)
                .execute(&mut *transaction)
                .await?;

                if communication.payload.protection_provider != "tcrypt" {
                    continue;
                }
                sqlx::query(
                    "INSERT INTO apta_evidence.tcrypt_field_transactions \
                        (handoff_id, field_name, reference_commitment_sha256, location, roundtrip_verified, \
                         mask_block_height, mask_batch_id, mask_result_sha256, unmask_block_height, \
                         unmask_batch_id, unmask_result_sha256, created_at) \
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
                )
                .bind(&communication.handoff_id)
                .bind(&field.field)
                .bind(&field.reference_commitment)
                .bind(i64::from(field.location))
                .bind(field.roundtrip_verified)
                .bind(field.mask_block_height)
                .bind(&field.mask_batch_id)
                .bind(&field.mask_result_sha256)
                .bind(field.unmask_block_height)
                .bind(&field.unmask_batch_id)
                .bind(&field.unmask_result_sha256)
                .bind(created_at)
                .execute(&mut *transaction)
                .await?;
            }

            let safe_payload = json!({
                "handoff_id": communication.handoff_id,
                "purpose": communication.purpose,
                "payload_mode": communication.payload.mode,
                "protection_provider": communication.payload.protection_provider,
                "protection_method": communication.payload.protection_method,
                "key_reference": communication.payload.key_reference,
                "protected_payload_commitment_sha256": protected_payload_commitment,
            });
            sqlx::query(
                "INSERT INTO apta_evidence.execution_records \
                    (execution_record_id, application_id, workflow_id, sequence_number, event_type, actor_ref, \
                     safe_payload, payload_sha256, previous_record_sha256, record_type, custody_model, \
                     external_receipt_id, receipt_location, signature_algorithm, block_height, batch_id, created_at) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'signed_receipt','weilliptic_finalized',$10,$11,$12,$13,$14,$15) \
                 ON CONFLICT (workflow_id, sequence_number) DO UPDATE SET \
                    execution_record_id = EXCLUDED.execution_record_id, event_type = EXCLUDED.event_type, \
                    actor_ref = EXCLUDED.actor_ref, safe_payload = EXCLUDED.safe_payload, \
                    payload_sha256 = EXCLUDED.payload_sha256, previous_record_sha256 = EXCLUDED.previous_record_sha256, \
                    record_type = EXCLUDED.record_type, custody_model = EXCLUDED.custody_model, \
                    external_receipt_id = EXCLUDED.external_receipt_id, receipt_location = EXCLUDED.receipt_location, \
                    signature_algorithm = EXCLUDED.signature_algorithm, block_height = EXCLUDED.block_height, \
                    batch_id = EXCLUDED.batch_id, created_at = EXCLUDED.created_at",
            )
            .bind(&communication.evidence.record_id)
            .bind(&ledger.application_id)
            .bind(&workflow_id)
            .bind(i64::from(communication.sequence_number))
            .bind(&communication.evidence.event_type)
            .bind(&communication.evidence.actor_ref)
            .bind(safe_payload)
            .bind(&communication.evidence.payload_sha256)
            .bind(&communication.evidence.previous_record_sha256)
            .bind(external_receipt_id)
            .bind(communication.evidence.receipt_location)
            .bind(&communication.evidence.signature_algorithm)
            .bind(communication.evidence.block_height)
            .bind(&communication.evidence.batch_id)
            .bind(created_at)
            .execute(&mut *transaction)
            .await?;
        }

        sqlx::query("UPDATE apta_agent.workflow_instances SET execution_mode = 'weilliptic', last_heartbeat_at = now() WHERE workflow_id = $1")
            .bind(&workflow_id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }
}

fn validate_proven_ledger(ledger: &AgentCommunicationLedger) -> Result<(), StorageError> {
    if ledger.execution_mode != "weilliptic"
        || ledger.communications.is_empty()
        || ledger.proof_context.workflow_version.is_empty()
        || ledger.proof_context.policy_version.is_empty()
        || ledger.proof_context.evidence_manifest_sha256.is_empty()
    {
        return Err(StorageError::AgentCommunicationIntegrity(
            "only a non-empty, fully proven Weilliptic ledger can be persisted".into(),
        ));
    }
    for communication in &ledger.communications {
        if !matches!(
            communication.payload.protection_provider.as_str(),
            "tcrypt" | "apta_secure_envelope"
        ) || communication.payload.roundtrip_verified != Some(true)
            || communication.payload.protection_evidence.is_empty()
            || communication
                .payload
                .protection_evidence
                .iter()
                .any(|field| !field.roundtrip_verified)
            || communication.evidence.external_receipt_id.is_none()
            || !communication
                .evidence
                .verification_status
                .contains("persisted")
        {
            return Err(StorageError::AgentCommunicationIntegrity(format!(
                "handoff {} does not contain finalized handoff-protection and Weilliptic auditor evidence",
                communication.handoff_id
            )));
        }
    }
    Ok(())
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
            mode: row.try_get("projected_payload_mode")?,
            safe_view: row.try_get::<Value, _>("projected_payload_safe_view")?,
            payload_commitment_sha256: payload_sha256.clone(),
            contains_restricted_fields: row.try_get("contains_restricted_fields")?,
            envelope_id: row
                .try_get::<Option<String>, _>("envelope_id")?
                .or(row.try_get::<Option<String>, _>("tcrypt_envelope_id")?),
            protection_provider: row
                .try_get::<Option<String>, _>("protection_provider")?
                .unwrap_or_else(|| "none".into()),
            protection_method: row.try_get("protection_method")?,
            key_reference: row.try_get("key_reference")?,
            protected_fields: row
                .try_get::<Option<Value>, _>("protected_fields")?
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default(),
            protected_payload_commitment_sha256: row
                .try_get("protected_payload_commitment_sha256")?,
            recipient_ref,
            roundtrip_verified: row.try_get("roundtrip_verified")?,
            platform_contract_id: row.try_get("platform_contract_id")?,
            protection_evidence: serde_json::from_value(
                row.try_get::<Value, _>("protection_evidence")?,
            )
            .unwrap_or_default(),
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
            receipt_location: row.try_get("receipt_location")?,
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

#[cfg(test)]
mod tests {
    use apta_domain::CommunicationProtectionEvidence;

    use super::*;

    #[tokio::test]
    async fn conventional_ledger_cannot_be_persisted_as_external_proof() {
        let repository = MemoryCaseRepository::seeded();
        let ledger = repository
            .agent_communication_ledger("app_demo_001")
            .await
            .expect("conventional ledger");

        let error = repository
            .persist_agent_communication_proof(&ledger)
            .await
            .expect_err("conventional records must not be promoted to proof");

        assert!(matches!(
            error,
            StorageError::AgentCommunicationIntegrity(_)
        ));
    }

    #[tokio::test]
    async fn fully_proven_ledger_survives_a_repository_read() {
        let repository = MemoryCaseRepository::seeded();
        let mut ledger = repository
            .agent_communication_ledger("app_demo_001")
            .await
            .expect("conventional ledger");
        ledger.execution_mode = "weilliptic".into();
        for communication in &mut ledger.communications {
            communication.payload.mode = "tokenized".into();
            communication.payload.envelope_id = Some(format!(
                "apta:test-envelope:{}",
                communication.sequence_number
            ));
            communication.payload.protection_provider = "tcrypt".into();
            communication.payload.protected_fields = vec!["applicant_ref".into()];
            communication.payload.protected_payload_commitment_sha256 = Some("1".repeat(64));
            communication.payload.roundtrip_verified = Some(true);
            communication.payload.protection_evidence = vec![CommunicationProtectionEvidence {
                field: "applicant_ref".into(),
                reference_commitment: "2".repeat(64),
                location: communication.sequence_number,
                roundtrip_verified: true,
                mask_block_height: 101,
                mask_batch_id: "batch-mask".into(),
                mask_result_sha256: "3".repeat(64),
                unmask_block_height: 102,
                unmask_batch_id: "batch-unmask".into(),
                unmask_result_sha256: "4".repeat(64),
                algorithm: Some("TCrypt mask/unmask".into()),
                key_id: None,
                nonce_sha256: None,
                aad_sha256: None,
                ciphertext_sha256: None,
            }];
            communication.evidence.external_receipt_id = Some(format!(
                "auditor-test-receipt-{}",
                communication.sequence_number
            ));
            communication.evidence.verification_status = "live_auditor_receipt_persisted".into();
        }

        repository
            .persist_agent_communication_proof(&ledger)
            .await
            .expect("persist proven ledger");
        let reloaded = repository
            .agent_communication_ledger("app_demo_001")
            .await
            .expect("reload proven ledger");

        assert_eq!(reloaded, ledger);
        assert!(reloaded.communications.iter().all(|communication| {
            communication.payload.protection_provider == "tcrypt"
                && communication.evidence.external_receipt_id.is_some()
        }));
    }

    #[tokio::test]
    #[ignore = "requires a disposable PostgreSQL database in DATABASE_URL"]
    async fn postgres_roundtrip_preserves_receipt_and_tcrypt_transaction_evidence() {
        let database_url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL must point to a disposable PostgreSQL database");
        let repository = PostgresCaseRepository::connect(&database_url)
            .await
            .expect("connect and migrate disposable database");
        let mut ledger = repository
            .agent_communication_ledger("app_demo_001")
            .await
            .expect("seeded communication ledger");
        ledger.execution_mode = "weilliptic".into();
        for communication in &mut ledger.communications {
            let sequence = communication.sequence_number;
            communication.payload.mode = "tokenized".into();
            communication.payload.safe_view = json!({
                "tcrypt_token": format!("test-token-{sequence}"),
            });
            communication.payload.envelope_id = Some(format!("apta:test-envelope:{sequence}"));
            communication.payload.protection_provider = "tcrypt".into();
            communication.payload.protected_fields = vec!["synthetic_test_field".into()];
            communication.payload.protected_payload_commitment_sha256 =
                Some(format!("{sequence:064x}"));
            communication.payload.roundtrip_verified = Some(true);
            communication.payload.platform_contract_id = Some("test-tcrypt-contract".into());
            communication.payload.protection_evidence = vec![CommunicationProtectionEvidence {
                field: "synthetic_test_field".into(),
                reference_commitment: format!("{:064x}", sequence + 100),
                location: sequence,
                roundtrip_verified: true,
                mask_block_height: i64::from(1_000 + sequence),
                mask_batch_id: format!("mask-batch-{sequence}"),
                mask_result_sha256: format!("{:064x}", sequence + 200),
                unmask_block_height: i64::from(2_000 + sequence),
                unmask_batch_id: format!("unmask-batch-{sequence}"),
                unmask_result_sha256: format!("{:064x}", sequence + 300),
                algorithm: Some("TCrypt mask/unmask".into()),
                key_id: None,
                nonce_sha256: None,
                aad_sha256: None,
                ciphertext_sha256: None,
            }];
            communication.evidence.record_id = format!("test-weilliptic-record-{sequence}");
            communication.evidence.event_type = "agent.handoff.protected".into();
            communication.evidence.record_type = "signed_receipt".into();
            communication.evidence.custody_model = "weilliptic_finalized".into();
            communication.evidence.created_at = Utc::now().to_rfc3339();
            communication.evidence.payload_sha256 = format!("{:064x}", sequence + 400);
            communication.evidence.external_receipt_id =
                Some(format!("test-auditor-receipt-{sequence}"));
            communication.evidence.receipt_location = Some(i64::from(sequence));
            communication.evidence.signature_algorithm =
                Some("wallet_signed_weilchain_transaction".into());
            communication.evidence.block_height = Some(i64::from(3_000 + sequence));
            communication.evidence.batch_id = Some(format!("receipt-batch-{sequence}"));
            communication.evidence.verification_status = "live_auditor_receipt_persisted".into();
        }

        repository
            .persist_agent_communication_proof(&ledger)
            .await
            .expect("persist complete proof projection");
        let reloaded = repository
            .agent_communication_ledger("app_demo_001")
            .await
            .expect("reload proof projection");

        assert_eq!(reloaded.execution_mode, "weilliptic");
        assert!(reloaded.communications.iter().all(|communication| {
            let expected = format!("test-auditor-receipt-{}", communication.sequence_number);
            communication.evidence.external_receipt_id.as_deref() == Some(expected.as_str())
        }));
        assert_eq!(
            reloaded.communications[0].payload.safe_view["tcrypt_token"],
            "test-token-1"
        );
        assert_eq!(
            reloaded.communications[0].payload.protection_evidence[0].mask_block_height,
            1_001
        );
        assert_eq!(
            reloaded.communications[0].evidence.verification_status,
            "platform_finalized"
        );
    }
}
