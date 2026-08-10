use std::collections::BTreeMap;

use apta_domain::{EvidenceVerificationRun, SelectiveDisclosurePackage};
use async_trait::async_trait;

use super::{MemoryCaseRepository, PostgresCaseRepository, StorageError};

#[async_trait]
pub trait EvidenceGraphRepository: Send + Sync {
    async fn record_graph_verification(
        &self,
        decision_id: &str,
        run: &EvidenceVerificationRun,
    ) -> Result<(), StorageError>;

    async fn record_selective_disclosure(
        &self,
        package: &SelectiveDisclosurePackage,
    ) -> Result<(), StorageError>;
}

#[derive(Default)]
pub(crate) struct MemoryEvidenceGraphState {
    verification_runs: BTreeMap<String, EvidenceVerificationRun>,
    disclosures: BTreeMap<String, SelectiveDisclosurePackage>,
}

#[async_trait]
impl EvidenceGraphRepository for MemoryCaseRepository {
    async fn record_graph_verification(
        &self,
        _decision_id: &str,
        run: &EvidenceVerificationRun,
    ) -> Result<(), StorageError> {
        self.evidence_graph_state
            .write()
            .await
            .verification_runs
            .insert(run.verification_run_id.clone(), run.clone());
        Ok(())
    }

    async fn record_selective_disclosure(
        &self,
        package: &SelectiveDisclosurePackage,
    ) -> Result<(), StorageError> {
        self.evidence_graph_state
            .write()
            .await
            .disclosures
            .insert(package.disclosure_id.clone(), package.clone());
        Ok(())
    }
}

#[async_trait]
impl EvidenceGraphRepository for PostgresCaseRepository {
    async fn record_graph_verification(
        &self,
        decision_id: &str,
        run: &EvidenceVerificationRun,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO apta_evidence.graph_verification_runs \
             (verification_run_id,application_id,decision_id,principal_id,challenge_mode, \
              verification_status,node_count,edge_count,failures,graph_commitment_sha256,checked_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(&run.verification_run_id)
        .bind(&run.application_id)
        .bind(decision_id)
        .bind(&run.principal_id)
        .bind(&run.mode)
        .bind(graph_status_label(&run.status))
        .bind(run.node_count as i32)
        .bind(run.edge_count as i32)
        .bind(serde_json::to_value(&run.failures)?)
        .bind(run.graph_commitment.as_str())
        .bind(run.checked_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn record_selective_disclosure(
        &self,
        package: &SelectiveDisclosurePackage,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO apta_evidence.selective_disclosure_packages \
             (disclosure_id,application_id,decision_id,purpose,recipient,created_by_principal, \
              disclosed_node_ids,disclosed_snapshot,omitted_node_count,package_commitment_sha256,created_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(&package.disclosure_id)
        .bind(&package.application_id)
        .bind(&package.decision_id)
        .bind(&package.purpose)
        .bind(&package.recipient)
        .bind(&package.created_by_principal)
        .bind(serde_json::to_value(
            package
                .nodes
                .iter()
                .map(|node| node.node_id.as_str())
                .collect::<Vec<_>>(),
        )?)
        .bind(serde_json::to_value(package)?)
        .bind(package.omitted_node_count as i32)
        .bind(package.package_commitment.as_str())
        .bind(package.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

fn graph_status_label(status: &apta_domain::EvidenceGraphStatus) -> &'static str {
    match status {
        apta_domain::EvidenceGraphStatus::Verified => "verified",
        apta_domain::EvidenceGraphStatus::Incomplete => "incomplete",
        apta_domain::EvidenceGraphStatus::TamperDetected => "tamper_detected",
        apta_domain::EvidenceGraphStatus::MissingReceipt => "missing_receipt",
        apta_domain::EvidenceGraphStatus::BrokenLink => "broken_link",
    }
}
