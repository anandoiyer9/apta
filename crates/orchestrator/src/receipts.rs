use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use apta_domain::{
    ExecutionReceipt, ReceiptRequest, ReceiptSignature, Sha256Commitment, VerificationResult,
    VerificationStatus, canonical_json_bytes,
};
use async_trait::async_trait;
use serde::Serialize;
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::sync::RwLock;

const MOCK_PROVIDER: &str = "mock-local";
const MOCK_ALGORITHM: &str = "mock_sha256_not_a_signature";
const MOCK_KEY_ID: &str = "mock-key:apta-local-v1";
const MOCK_SIGNING_DOMAIN: &[u8] = b"APTA MOCK RECEIPT PROVIDER V1 - NOT A CRYPTOGRAPHIC SIGNATURE";

#[async_trait]
pub trait ReceiptProvider: Send + Sync {
    fn provider_code(&self) -> &'static str;

    async fn issue_receipt(
        &self,
        request: &ReceiptRequest,
    ) -> Result<ExecutionReceipt, ReceiptProviderError>;

    async fn verify_receipt(
        &self,
        receipt: &ExecutionReceipt,
    ) -> Result<VerificationResult, ReceiptProviderError>;

    async fn get_receipt(
        &self,
        receipt_id: &str,
    ) -> Result<Option<ExecutionReceipt>, ReceiptProviderError>;
}

pub type DynReceiptProvider = Arc<dyn ReceiptProvider>;

#[derive(Default)]
struct MockState {
    receipts: BTreeMap<String, ExecutionReceipt>,
    idempotency: BTreeMap<String, (Sha256Commitment, String)>,
}

pub struct MockReceiptProvider {
    state: RwLock<MockState>,
    issuance_available: AtomicBool,
}

impl MockReceiptProvider {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(MockState::default()),
            issuance_available: AtomicBool::new(true),
        }
    }

    pub fn unavailable() -> Self {
        Self {
            state: RwLock::new(MockState::default()),
            issuance_available: AtomicBool::new(false),
        }
    }

    pub fn set_issuance_available(&self, available: bool) {
        self.issuance_available.store(available, Ordering::SeqCst);
    }
}

impl Default for MockReceiptProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Serialize)]
struct UnsignedReceipt<'a> {
    receipt_id: &'a str,
    receipt_version: &'a str,
    provider: &'a str,
    subject: &'a apta_domain::ReceiptSubject,
    request_commitment: &'a Sha256Commitment,
    actor_commitment: &'a Sha256Commitment,
    authority_commitment: &'a Sha256Commitment,
    evidence_commitment: &'a Sha256Commitment,
    input_commitments: &'a [apta_domain::CommitmentRef],
    output_commitments: &'a [apta_domain::CommitmentRef],
    occurred_at: chrono::DateTime<chrono::Utc>,
    previous_receipt: &'a Option<String>,
}

impl<'a> From<&'a ExecutionReceipt> for UnsignedReceipt<'a> {
    fn from(receipt: &'a ExecutionReceipt) -> Self {
        Self {
            receipt_id: &receipt.receipt_id,
            receipt_version: &receipt.receipt_version,
            provider: &receipt.provider,
            subject: &receipt.subject,
            request_commitment: &receipt.request_commitment,
            actor_commitment: &receipt.actor_commitment,
            authority_commitment: &receipt.authority_commitment,
            evidence_commitment: &receipt.evidence_commitment,
            input_commitments: &receipt.input_commitments,
            output_commitments: &receipt.output_commitments,
            occurred_at: receipt.occurred_at,
            previous_receipt: &receipt.previous_receipt,
        }
    }
}

#[async_trait]
impl ReceiptProvider for MockReceiptProvider {
    fn provider_code(&self) -> &'static str {
        MOCK_PROVIDER
    }

    async fn issue_receipt(
        &self,
        request: &ReceiptRequest,
    ) -> Result<ExecutionReceipt, ReceiptProviderError> {
        if !self.issuance_available.load(Ordering::SeqCst) {
            return Err(ReceiptProviderError::Unavailable);
        }
        request
            .validate()
            .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?;
        let request_commitment = request
            .canonical_commitment()
            .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?;

        {
            let state = self.state.read().await;
            if let Some((previous_commitment, receipt_id)) =
                state.idempotency.get(&request.idempotency_key)
            {
                if previous_commitment != &request_commitment {
                    return Err(ReceiptProviderError::IdempotencyConflict);
                }
                return state
                    .receipts
                    .get(receipt_id)
                    .cloned()
                    .ok_or(ReceiptProviderError::CorruptProviderState);
            }
        }

        let receipt_suffix = request_commitment
            .as_str()
            .strip_prefix("sha256:")
            .expect("validated commitment")
            .chars()
            .take(24)
            .collect::<String>();
        let mut receipt = ExecutionReceipt {
            receipt_id: format!("mock-receipt:{receipt_suffix}"),
            receipt_version: request.receipt_version.clone(),
            provider: MOCK_PROVIDER.into(),
            subject: request.subject.clone(),
            request_commitment,
            actor_commitment: request
                .principal
                .canonical_commitment()
                .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?,
            authority_commitment: request
                .authority
                .canonical_commitment()
                .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?,
            evidence_commitment: request.evidence_commitment.clone(),
            input_commitments: request.input_commitments.clone(),
            output_commitments: request.output_commitments.clone(),
            occurred_at: request.occurred_at,
            previous_receipt: request.previous_receipt.clone(),
            signature: ReceiptSignature {
                algorithm: MOCK_ALGORITHM.into(),
                key_id: MOCK_KEY_ID.into(),
                value: String::new(),
            },
            provider_proof: None,
        };
        receipt.signature.value = mock_signature(&receipt)?;
        receipt
            .validate_safe_shape()
            .map_err(|error| ReceiptProviderError::InvalidReceipt(error.to_string()))?;

        let mut state = self.state.write().await;
        state.idempotency.insert(
            request.idempotency_key.clone(),
            (
                receipt.request_commitment.clone(),
                receipt.receipt_id.clone(),
            ),
        );
        state
            .receipts
            .insert(receipt.receipt_id.clone(), receipt.clone());
        Ok(receipt)
    }

    async fn verify_receipt(
        &self,
        receipt: &ExecutionReceipt,
    ) -> Result<VerificationResult, ReceiptProviderError> {
        let mut failures = Vec::new();
        if receipt.provider != MOCK_PROVIDER {
            failures.push("provider_mismatch".into());
        }
        if receipt.signature.algorithm != MOCK_ALGORITHM {
            failures.push("algorithm_mismatch".into());
        }
        if receipt.signature.key_id != MOCK_KEY_ID {
            failures.push("signer_mismatch".into());
        }
        if receipt.validate_safe_shape().is_err() {
            failures.push("invalid_receipt_shape".into());
        }
        let expected = mock_signature(receipt)?;
        if receipt.signature.value != expected {
            failures.push("signature_mismatch".into());
        }
        let state = self.state.read().await;
        match state.receipts.get(&receipt.receipt_id) {
            Some(stored) if stored == receipt => {}
            Some(_) => failures.push("stored_receipt_mismatch".into()),
            None => failures.push("receipt_not_found".into()),
        }
        if let Some(previous) = &receipt.previous_receipt
            && !state.receipts.contains_key(previous)
        {
            failures.push("previous_receipt_not_found".into());
        }
        let verified = failures.is_empty();
        Ok(VerificationResult {
            receipt_id: receipt.receipt_id.clone(),
            provider: MOCK_PROVIDER.into(),
            status: if verified {
                VerificationStatus::Verified
            } else {
                VerificationStatus::Invalid
            },
            verified,
            checked_at: receipt.occurred_at,
            failure_codes: failures,
        })
    }

    async fn get_receipt(
        &self,
        receipt_id: &str,
    ) -> Result<Option<ExecutionReceipt>, ReceiptProviderError> {
        Ok(self.state.read().await.receipts.get(receipt_id).cloned())
    }
}

fn mock_signature(receipt: &ExecutionReceipt) -> Result<String, ReceiptProviderError> {
    let unsigned = canonical_json_bytes(&UnsignedReceipt::from(receipt))
        .map_err(|error| ReceiptProviderError::InvalidReceipt(error.to_string()))?;
    let mut hasher = Sha256::new();
    hasher.update(MOCK_SIGNING_DOMAIN);
    hasher.update([0]);
    hasher.update(MOCK_KEY_ID.as_bytes());
    hasher.update([0]);
    hasher.update(unsigned);
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum ReceiptProviderError {
    #[error("receipt provider is unavailable")]
    Unavailable,
    #[error("receipt request is invalid: {0}")]
    InvalidRequest(String),
    #[error("receipt is invalid: {0}")]
    InvalidReceipt(String),
    #[error("idempotency key was reused with a different request")]
    IdempotencyConflict,
    #[error("mock provider state is inconsistent")]
    CorruptProviderState,
    #[error("external receipt provider failed: {0}")]
    ExternalProvider(String),
}

impl ReceiptProviderError {
    pub fn safe_code(&self) -> &'static str {
        match self {
            Self::Unavailable => "receipt_provider_unavailable",
            Self::InvalidRequest(_) => "invalid_receipt_request",
            Self::InvalidReceipt(_) => "invalid_receipt",
            Self::IdempotencyConflict => "receipt_idempotency_conflict",
            Self::CorruptProviderState => "receipt_provider_state_error",
            Self::ExternalProvider(_) => "receipt_provider_failure",
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use apta_domain::{
        AuthoritySnapshot, CommitmentRef, DataClassification, EvidenceRef, PrincipalRef,
        PrincipalType, ReceiptRequest, ReceiptSubject, Sha256Commitment,
        canonical_evidence_commitment,
    };

    use super::{MockReceiptProvider, ReceiptProvider, ReceiptProviderError};

    fn request() -> ReceiptRequest {
        let occurred_at = Utc
            .with_ymd_and_hms(2026, 8, 4, 12, 0, 0)
            .single()
            .expect("fixed time");
        let evidence_refs = vec![EvidenceRef {
            id: "evidence:application:1".into(),
            sha256: Sha256Commitment::from_bytes(b"synthetic application")
                .as_str()
                .trim_start_matches("sha256:")
                .into(),
            source_kind: "application_snapshot".into(),
            version: 1,
        }];
        let principal =
            PrincipalRef::new(PrincipalType::Service, "service:apta-api").expect("safe principal");
        let subject = ReceiptSubject {
            action: "mortgage.workflow.replay_requested.v1".into(),
            resource_type: "mortgage_application".into(),
            resource_id: "app_demo_001".into(),
        };
        ReceiptRequest {
            request_id: "request:workflow-replay:001".into(),
            receipt_version: "1".into(),
            idempotency_key: "workflow-replay:001".into(),
            correlation_id: "correlation:workflow-replay:001".into(),
            authority: AuthoritySnapshot {
                authority_snapshot_id: "authority:workflow-replay:v1".into(),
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
            },
            subject,
            principal,
            data_classification: DataClassification::Restricted,
            evidence_commitment: canonical_evidence_commitment(&evidence_refs).expect("commitment"),
            evidence_refs,
            input_commitments: vec![
                CommitmentRef::new(
                    "application_snapshot",
                    Sha256Commitment::from_bytes(b"application"),
                ),
                CommitmentRef::new("policy_bundle", Sha256Commitment::from_bytes(b"policy-v1")),
            ],
            output_commitments: vec![CommitmentRef::new(
                "workflow_run",
                Sha256Commitment::from_bytes(b"workflow"),
            )],
            occurred_at,
            previous_receipt: None,
        }
    }

    #[tokio::test]
    async fn mock_receipt_is_deterministic_and_idempotent() {
        let provider = MockReceiptProvider::new();
        let request = request();
        let first = provider.issue_receipt(&request).await.expect("issue");
        let second = provider.issue_receipt(&request).await.expect("reissue");
        assert_eq!(first, second);
        assert!(
            provider
                .verify_receipt(&first)
                .await
                .expect("verify")
                .verified
        );
        assert_eq!(
            provider.get_receipt(&first.receipt_id).await.expect("get"),
            Some(first)
        );
    }

    #[tokio::test]
    async fn tampered_receipt_and_wrong_signer_fail_verification() {
        let provider = MockReceiptProvider::new();
        let receipt = provider.issue_receipt(&request()).await.expect("issue");

        let mut tampered = receipt.clone();
        tampered.output_commitments[0].digest = Sha256Commitment::from_bytes(b"tampered");
        let result = provider.verify_receipt(&tampered).await.expect("verify");
        assert!(!result.verified);
        assert!(result.failure_codes.contains(&"signature_mismatch".into()));

        let mut wrong_signer = receipt;
        wrong_signer.signature.key_id = "mock-key:attacker-v1".into();
        let result = provider
            .verify_receipt(&wrong_signer)
            .await
            .expect("verify");
        assert!(!result.verified);
        assert!(result.failure_codes.contains(&"signer_mismatch".into()));

        let mut broken_chain = provider.issue_receipt(&request()).await.expect("receipt");
        broken_chain.previous_receipt = Some("mock-receipt:missing-predecessor".into());
        let result = provider
            .verify_receipt(&broken_chain)
            .await
            .expect("verify");
        assert!(!result.verified);
        assert!(
            result
                .failure_codes
                .contains(&"previous_receipt_not_found".into())
        );
    }

    #[tokio::test]
    async fn idempotency_key_cannot_be_reused_for_changed_evidence() {
        let provider = MockReceiptProvider::new();
        let original = request();
        provider.issue_receipt(&original).await.expect("issue");
        let mut changed = request();
        changed.evidence_refs[0].sha256 = Sha256Commitment::from_bytes(b"changed")
            .as_str()
            .trim_start_matches("sha256:")
            .into();
        changed.evidence_commitment = canonical_evidence_commitment(&changed.evidence_refs)
            .expect("changed evidence commitment");
        assert_eq!(
            provider.issue_receipt(&changed).await,
            Err(ReceiptProviderError::IdempotencyConflict)
        );

        let provider = MockReceiptProvider::new();
        let original = request();
        provider.issue_receipt(&original).await.expect("issue");
        let mut changed_policy = request();
        changed_policy.input_commitments[1].digest = Sha256Commitment::from_bytes(b"policy-v2");
        assert_eq!(
            provider.issue_receipt(&changed_policy).await,
            Err(ReceiptProviderError::IdempotencyConflict)
        );
    }
}
