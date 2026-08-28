use std::{collections::BTreeSet, fmt};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrincipalType {
    Human,
    Service,
    Agent,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PrincipalRef {
    pub principal_type: PrincipalType,
    pub id: String,
}

impl PrincipalRef {
    pub fn new(principal_type: PrincipalType, id: impl Into<String>) -> Result<Self, TrustError> {
        let principal = Self {
            principal_type,
            id: id.into(),
        };
        validate_safe_reference("principal.id", &principal.id)?;
        Ok(principal)
    }

    pub fn canonical_commitment(&self) -> Result<Sha256Commitment, TrustError> {
        validate_safe_reference("principal.id", &self.id)?;
        canonical_commitment(self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AuthoritySnapshot {
    pub authority_snapshot_id: String,
    pub principal: PrincipalRef,
    pub action: String,
    pub resource_type: String,
    pub resource_id: String,
    pub permissions: Vec<String>,
    pub delegated_by: Option<PrincipalRef>,
    pub assurance_level: String,
    pub authority_version: String,
    pub resolved_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

impl AuthoritySnapshot {
    pub fn validate(&self) -> Result<(), TrustError> {
        validate_safe_reference("authority_snapshot_id", &self.authority_snapshot_id)?;
        validate_safe_reference("principal.id", &self.principal.id)?;
        validate_safe_reference("action", &self.action)?;
        validate_safe_reference("resource_type", &self.resource_type)?;
        validate_safe_reference("resource_id", &self.resource_id)?;
        validate_safe_reference("assurance_level", &self.assurance_level)?;
        validate_safe_reference("authority_version", &self.authority_version)?;
        if self.permissions.is_empty() {
            return Err(TrustError::MissingField("permissions"));
        }
        for permission in &self.permissions {
            validate_safe_reference("permission", permission)?;
        }
        if let Some(delegator) = &self.delegated_by {
            validate_safe_reference("delegated_by.id", &delegator.id)?;
        }
        if self
            .expires_at
            .is_some_and(|expiry| expiry <= self.resolved_at)
        {
            return Err(TrustError::InvalidAuthorityWindow);
        }
        Ok(())
    }

    pub fn canonical_commitment(&self) -> Result<Sha256Commitment, TrustError> {
        self.validate()?;
        canonical_commitment(self)
    }
}

/// A reference to evidence bytes or a canonical evidence object. It contains only an opaque
/// identifier and commitment metadata; the evidence value itself is deliberately absent.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceRef {
    pub id: String,
    pub sha256: String,
    pub source_kind: String,
    #[serde(default = "default_evidence_version")]
    pub version: u32,
}

const fn default_evidence_version() -> u32 {
    1
}

impl EvidenceRef {
    pub fn validate(&self) -> Result<(), TrustError> {
        validate_safe_reference("evidence.id", &self.id)?;
        validate_safe_reference("evidence.source_kind", &self.source_kind)?;
        validate_sha256_hex("evidence.sha256", &self.sha256)?;
        if self.version == 0 {
            return Err(TrustError::InvalidEvidenceVersion);
        }
        Ok(())
    }

    pub fn canonical_commitment(&self) -> Result<Sha256Commitment, TrustError> {
        self.validate()?;
        canonical_commitment(self)
    }
}

pub fn canonical_evidence_commitment(
    evidence: &[EvidenceRef],
) -> Result<Sha256Commitment, TrustError> {
    let mut sorted = evidence.to_vec();
    sorted.sort_by(|left, right| {
        (&left.id, left.version, &left.sha256, &left.source_kind).cmp(&(
            &right.id,
            right.version,
            &right.sha256,
            &right.source_kind,
        ))
    });

    let mut identities = BTreeSet::new();
    for reference in &sorted {
        reference.validate()?;
        if !identities.insert((reference.id.as_str(), reference.version)) {
            return Err(TrustError::DuplicateEvidenceRef {
                id: reference.id.clone(),
                version: reference.version,
            });
        }
    }
    canonical_commitment(&sorted)
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Sha256Commitment(String);

impl Sha256Commitment {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let digest = Sha256::digest(bytes);
        Self(format!("sha256:{}", lower_hex(&digest)))
    }

    pub fn parse(value: impl Into<String>) -> Result<Self, TrustError> {
        let value = value.into();
        let Some(hex) = value.strip_prefix("sha256:") else {
            return Err(TrustError::InvalidCommitment);
        };
        validate_sha256_hex("commitment", hex)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Sha256Commitment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Serialize for Sha256Commitment {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Sha256Commitment {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(de::Error::custom)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReceiptSubject {
    pub action: String,
    pub resource_type: String,
    pub resource_id: String,
}

impl ReceiptSubject {
    pub fn validate(&self) -> Result<(), TrustError> {
        validate_safe_reference("subject.action", &self.action)?;
        validate_safe_reference("subject.resource_type", &self.resource_type)?;
        validate_safe_reference("subject.resource_id", &self.resource_id)?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommitmentRef {
    pub commitment_type: String,
    pub digest: Sha256Commitment,
}

impl CommitmentRef {
    pub fn new(commitment_type: impl Into<String>, digest: Sha256Commitment) -> Self {
        Self {
            commitment_type: commitment_type.into(),
            digest,
        }
    }

    fn validate(&self) -> Result<(), TrustError> {
        validate_safe_reference("commitment_type", &self.commitment_type)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataClassification {
    Internal,
    Confidential,
    Restricted,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReceiptRequest {
    pub request_id: String,
    pub receipt_version: String,
    pub idempotency_key: String,
    pub correlation_id: String,
    pub subject: ReceiptSubject,
    pub principal: PrincipalRef,
    pub authority: AuthoritySnapshot,
    pub data_classification: DataClassification,
    pub evidence_refs: Vec<EvidenceRef>,
    pub evidence_commitment: Sha256Commitment,
    pub input_commitments: Vec<CommitmentRef>,
    pub output_commitments: Vec<CommitmentRef>,
    pub occurred_at: DateTime<Utc>,
    pub previous_receipt: Option<String>,
}

impl ReceiptRequest {
    pub fn validate(&self) -> Result<(), TrustError> {
        validate_safe_reference("request_id", &self.request_id)?;
        validate_safe_reference("receipt_version", &self.receipt_version)?;
        validate_safe_reference("idempotency_key", &self.idempotency_key)?;
        validate_safe_reference("correlation_id", &self.correlation_id)?;
        self.subject.validate()?;
        validate_safe_reference("principal.id", &self.principal.id)?;
        self.authority.validate()?;
        if self.authority.principal != self.principal {
            return Err(TrustError::AuthorityPrincipalMismatch);
        }
        if self.authority.action != self.subject.action
            || self.authority.resource_type != self.subject.resource_type
            || self.authority.resource_id != self.subject.resource_id
        {
            return Err(TrustError::AuthoritySubjectMismatch);
        }
        let expected_evidence = canonical_evidence_commitment(&self.evidence_refs)?;
        if expected_evidence != self.evidence_commitment {
            return Err(TrustError::EvidenceCommitmentMismatch);
        }
        if self.output_commitments.is_empty() {
            return Err(TrustError::MissingField("output_commitments"));
        }
        for commitment in self
            .input_commitments
            .iter()
            .chain(self.output_commitments.iter())
        {
            commitment.validate()?;
        }
        if let Some(previous) = &self.previous_receipt {
            validate_safe_reference("previous_receipt", previous)?;
        }
        Ok(())
    }

    pub fn canonical_commitment(&self) -> Result<Sha256Commitment, TrustError> {
        self.validate()?;
        canonical_commitment(self)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReceiptSignature {
    pub algorithm: String,
    pub key_id: String,
    pub value: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ExecutionReceipt {
    pub receipt_id: String,
    pub receipt_version: String,
    pub provider: String,
    pub subject: ReceiptSubject,
    pub request_commitment: Sha256Commitment,
    pub actor_commitment: Sha256Commitment,
    pub authority_commitment: Sha256Commitment,
    pub evidence_commitment: Sha256Commitment,
    pub input_commitments: Vec<CommitmentRef>,
    pub output_commitments: Vec<CommitmentRef>,
    pub occurred_at: DateTime<Utc>,
    pub previous_receipt: Option<String>,
    pub signature: ReceiptSignature,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_proof: Option<ReceiptProviderProof>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReceiptProviderProof {
    pub network: String,
    pub wallet_address: String,
    pub chain_receipt_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt_location: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_height: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transaction_index: Option<usize>,
    pub transaction_status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creation_time: Option<String>,
    pub transaction_result_sha256: String,
    pub explorer_url: String,
}

impl ExecutionReceipt {
    pub fn validate_safe_shape(&self) -> Result<(), TrustError> {
        validate_safe_reference("receipt_id", &self.receipt_id)?;
        validate_safe_reference("receipt_version", &self.receipt_version)?;
        validate_safe_reference("provider", &self.provider)?;
        self.subject.validate()?;
        validate_safe_reference("signature.algorithm", &self.signature.algorithm)?;
        validate_safe_reference("signature.key_id", &self.signature.key_id)?;
        validate_sha256_hex("signature.value", &self.signature.value)?;
        if let Some(proof) = &self.provider_proof {
            validate_safe_reference("provider_proof.network", &proof.network)?;
            validate_safe_reference("provider_proof.chain_receipt_id", &proof.chain_receipt_id)?;
            validate_safe_reference(
                "provider_proof.transaction_status",
                &proof.transaction_status,
            )?;
            validate_sha256_hex(
                "provider_proof.transaction_result_sha256",
                &proof.transaction_result_sha256,
            )?;
            if proof.wallet_address.is_empty()
                || proof.wallet_address.len() > 200
                || !proof
                    .wallet_address
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric())
            {
                return Err(TrustError::UnsafeReference {
                    field: "provider_proof.wallet_address",
                });
            }
            if proof.receipt_location.is_none() && proof.block_height.is_none() {
                return Err(TrustError::MissingField(
                    "provider_proof.receipt_location_or_block_height",
                ));
            }
            if proof.receipt_location == Some(0) {
                return Err(TrustError::UnsafeReference {
                    field: "provider_proof.receipt_location",
                });
            }
            if let Some(batch_id) = &proof.batch_id {
                if batch_id.is_empty()
                    || batch_id.len() > 200
                    || !batch_id.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    return Err(TrustError::UnsafeReference {
                        field: "provider_proof.batch_id",
                    });
                }
            }
            if !proof.explorer_url.starts_with("https://") || proof.explorer_url.len() > 300 {
                return Err(TrustError::UnsafeReference {
                    field: "provider_proof.explorer_url",
                });
            }
        }
        if let Some(previous) = &self.previous_receipt {
            validate_safe_reference("previous_receipt", previous)?;
        }
        for commitment in self
            .input_commitments
            .iter()
            .chain(self.output_commitments.iter())
        {
            commitment.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    Invalid,
    ProviderUnavailable,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerificationResult {
    pub receipt_id: String,
    pub provider: String,
    pub status: VerificationStatus,
    pub verified: bool,
    pub checked_at: DateTime<Utc>,
    pub failure_codes: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptStatus {
    NotRequired,
    Pending,
    Issued,
    VerificationFailed,
    IssuanceFailed,
    Reconciled,
}

impl ReceiptStatus {
    pub fn can_transition_to(&self, next: &Self) -> bool {
        use ReceiptStatus::{
            IssuanceFailed, Issued, NotRequired, Pending, Reconciled, VerificationFailed,
        };
        matches!(
            (self, next),
            (Pending, Issued | VerificationFailed | IssuanceFailed)
                | (IssuanceFailed | VerificationFailed, Reconciled)
                | (Issued, VerificationFailed)
        ) || self == next
            || matches!(self, NotRequired) && matches!(next, NotRequired)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptHandling {
    Synchronous,
    Asynchronous,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptFailurePolicy {
    FailClosed,
    CommitThenReconcile,
    NotRequired,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReceiptRecord {
    pub application_id: String,
    pub provider: String,
    pub handling: ReceiptHandling,
    pub failure_policy: ReceiptFailurePolicy,
    pub status: ReceiptStatus,
    pub request: ReceiptRequest,
    pub request_commitment: Sha256Commitment,
    pub receipt: Option<ExecutionReceipt>,
    pub verification: Option<VerificationResult>,
    pub failure_code: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ReceiptRecord {
    pub fn pending(
        application_id: impl Into<String>,
        provider: impl Into<String>,
        handling: ReceiptHandling,
        failure_policy: ReceiptFailurePolicy,
        request: ReceiptRequest,
    ) -> Result<Self, TrustError> {
        request.validate()?;
        let request_commitment = request.canonical_commitment()?;
        let created_at = request.occurred_at;
        let record = Self {
            application_id: application_id.into(),
            provider: provider.into(),
            handling,
            failure_policy,
            status: ReceiptStatus::Pending,
            request,
            request_commitment,
            receipt: None,
            verification: None,
            failure_code: None,
            created_at,
            updated_at: created_at,
        };
        validate_safe_reference("application_id", &record.application_id)?;
        validate_safe_reference("provider", &record.provider)?;
        Ok(record)
    }

    pub fn mark_issued(
        &mut self,
        receipt: ExecutionReceipt,
        verification: VerificationResult,
    ) -> Result<(), TrustError> {
        let next = if verification.verified {
            ReceiptStatus::Issued
        } else {
            ReceiptStatus::VerificationFailed
        };
        self.transition_to(next)?;
        self.updated_at = verification.checked_at;
        self.failure_code = verification.failure_codes.first().cloned();
        self.receipt = Some(receipt);
        self.verification = Some(verification);
        Ok(())
    }

    pub fn mark_issuance_failed(
        &mut self,
        code: impl Into<String>,
        occurred_at: DateTime<Utc>,
    ) -> Result<(), TrustError> {
        self.transition_to(ReceiptStatus::IssuanceFailed)?;
        let code = code.into();
        validate_safe_reference("failure_code", &code)?;
        self.failure_code = Some(code);
        self.updated_at = occurred_at;
        Ok(())
    }

    pub fn mark_reconciled(
        &mut self,
        receipt: ExecutionReceipt,
        verification: VerificationResult,
    ) -> Result<(), TrustError> {
        if !verification.verified {
            return Err(TrustError::CannotReconcileInvalidReceipt);
        }
        self.transition_to(ReceiptStatus::Reconciled)?;
        self.updated_at = verification.checked_at;
        self.failure_code = None;
        self.receipt = Some(receipt);
        self.verification = Some(verification);
        Ok(())
    }

    fn transition_to(&mut self, next: ReceiptStatus) -> Result<(), TrustError> {
        if !self.status.can_transition_to(&next) {
            return Err(TrustError::InvalidReceiptStatusTransition {
                from: self.status.clone(),
                to: next,
            });
        }
        self.status = next;
        Ok(())
    }
}

pub fn canonical_json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, TrustError> {
    let value = serde_json::to_value(value)?;
    let mut canonical = String::new();
    write_canonical_json(&value, &mut canonical)?;
    Ok(canonical.into_bytes())
}

pub fn canonical_commitment<T: Serialize>(value: &T) -> Result<Sha256Commitment, TrustError> {
    Ok(Sha256Commitment::from_bytes(&canonical_json_bytes(value)?))
}

fn write_canonical_json(value: &Value, output: &mut String) -> Result<(), TrustError> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(boolean) => output.push_str(if *boolean { "true" } else { "false" }),
        Value::Number(number) => {
            if number.is_f64() {
                return Err(TrustError::FloatingPointNotCanonical);
            }
            output.push_str(&number.to_string());
        }
        Value::String(string) => output.push_str(&serde_json::to_string(string)?),
        Value::Array(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                write_canonical_json(value, output)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            output.push('{');
            let mut keys = values.keys().collect::<Vec<_>>();
            keys.sort_unstable();
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(&serde_json::to_string(key)?);
                output.push(':');
                write_canonical_json(&values[key], output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

fn validate_sha256_hex(field: &'static str, value: &str) -> Result<(), TrustError> {
    if value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        Ok(())
    } else {
        Err(TrustError::InvalidSha256 { field })
    }
}

fn validate_safe_reference(field: &'static str, value: &str) -> Result<(), TrustError> {
    if value.is_empty() || value.len() > 200 {
        return Err(TrustError::UnsafeReference { field });
    }
    if contains_ssn_pattern(value) || contains_long_digit_run(value) || value.contains('@') {
        return Err(TrustError::SensitiveDataInReference { field });
    }
    if !value.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':' | b'/')
    }) {
        return Err(TrustError::UnsafeReference { field });
    }
    Ok(())
}

fn contains_ssn_pattern(value: &str) -> bool {
    value.as_bytes().windows(11).any(|window| {
        window[0..3].iter().all(u8::is_ascii_digit)
            && window[3] == b'-'
            && window[4..6].iter().all(u8::is_ascii_digit)
            && window[6] == b'-'
            && window[7..11].iter().all(u8::is_ascii_digit)
    })
}

fn contains_long_digit_run(value: &str) -> bool {
    value
        .bytes()
        .fold((false, 0_u8), |(found, run), byte| {
            let next = if byte.is_ascii_digit() {
                run.saturating_add(1)
            } else {
                0
            };
            (found || next >= 12, next)
        })
        .0
}

fn lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum TrustError {
    #[error("canonical JSON serialization failed: {0}")]
    Serialization(String),
    #[error("floating-point values are not permitted in canonical receipt inputs")]
    FloatingPointNotCanonical,
    #[error("{field} is not a safe opaque reference")]
    UnsafeReference { field: &'static str },
    #[error("{field} appears to contain sensitive data")]
    SensitiveDataInReference { field: &'static str },
    #[error("{field} is not a lowercase 64-character SHA-256 digest")]
    InvalidSha256 { field: &'static str },
    #[error("commitment must use sha256:<lowercase-hex> format")]
    InvalidCommitment,
    #[error("evidence version must be greater than zero")]
    InvalidEvidenceVersion,
    #[error("evidence reference {id} version {version} appears more than once")]
    DuplicateEvidenceRef { id: String, version: u32 },
    #[error("authority expiry must be later than its resolution time")]
    InvalidAuthorityWindow,
    #[error("receipt authority does not belong to the receipt principal")]
    AuthorityPrincipalMismatch,
    #[error("receipt authority does not cover the receipt subject")]
    AuthoritySubjectMismatch,
    #[error("receipt evidence commitment does not match its evidence references")]
    EvidenceCommitmentMismatch,
    #[error("required receipt field {0} is empty")]
    MissingField(&'static str),
    #[error("invalid receipt status transition from {from:?} to {to:?}")]
    InvalidReceiptStatusTransition {
        from: ReceiptStatus,
        to: ReceiptStatus,
    },
    #[error("an invalid receipt cannot be marked reconciled")]
    CannotReconcileInvalidReceipt,
}

impl From<serde_json::Error> for TrustError {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use chrono::{TimeZone, Utc};
    use serde_json::json;

    use super::{
        AuthoritySnapshot, CommitmentRef, DataClassification, EvidenceRef, PrincipalRef,
        PrincipalType, ReceiptRequest, ReceiptStatus, ReceiptSubject, Sha256Commitment,
        canonical_evidence_commitment, canonical_json_bytes,
    };

    fn evidence(id: &str, contents: &[u8]) -> EvidenceRef {
        EvidenceRef {
            id: id.into(),
            sha256: Sha256Commitment::from_bytes(contents)
                .as_str()
                .trim_start_matches("sha256:")
                .into(),
            source_kind: "synthetic_document".into(),
            version: 1,
        }
    }

    fn request(evidence_refs: Vec<EvidenceRef>) -> ReceiptRequest {
        let occurred_at = Utc
            .with_ymd_and_hms(2026, 8, 4, 12, 0, 0)
            .single()
            .expect("fixed time");
        let principal =
            PrincipalRef::new(PrincipalType::Service, "service:apta-api").expect("safe principal");
        let subject = ReceiptSubject {
            action: "mortgage.workflow.replay_requested.v1".into(),
            resource_type: "mortgage_application".into(),
            resource_id: "app_demo_001".into(),
        };
        let authority = AuthoritySnapshot {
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
        };
        ReceiptRequest {
            request_id: "request:workflow-replay:001".into(),
            receipt_version: "1".into(),
            idempotency_key: "workflow-replay:001".into(),
            correlation_id: "correlation:workflow-replay:001".into(),
            subject,
            principal,
            authority,
            data_classification: DataClassification::Restricted,
            evidence_commitment: canonical_evidence_commitment(&evidence_refs)
                .expect("evidence commitment"),
            evidence_refs,
            input_commitments: vec![CommitmentRef::new(
                "application_snapshot",
                Sha256Commitment::from_bytes(b"snapshot"),
            )],
            output_commitments: vec![CommitmentRef::new(
                "workflow_run",
                Sha256Commitment::from_bytes(b"run"),
            )],
            occurred_at,
            previous_receipt: None,
        }
    }

    #[test]
    fn canonical_json_sorts_object_keys_and_rejects_no_integer_values() {
        let mut first = BTreeMap::new();
        first.insert("z", json!(2));
        first.insert("a", json!({"y": 3, "b": 1}));
        let canonical = canonical_json_bytes(&first).expect("canonical JSON");
        assert_eq!(
            String::from_utf8(canonical).expect("utf8"),
            r#"{"a":{"b":1,"y":3},"z":2}"#
        );
    }

    #[test]
    fn evidence_set_commitment_is_order_independent_and_tamper_evident() {
        let first = evidence("evidence:income:1", b"income-v1");
        let second = evidence("evidence:credit:1", b"credit-v1");
        let forward = canonical_evidence_commitment(&[first.clone(), second.clone()])
            .expect("forward commitment");
        let reverse = canonical_evidence_commitment(&[second.clone(), first.clone()])
            .expect("reverse commitment");
        assert_eq!(forward, reverse);

        let changed = evidence("evidence:credit:1", b"credit-v2");
        let tampered =
            canonical_evidence_commitment(&[first, changed]).expect("tampered commitment");
        assert_ne!(forward, tampered);
    }

    #[test]
    fn receipt_request_rejects_sensitive_identifiers_and_changed_evidence() {
        let evidence_refs = vec![evidence("evidence:income:1", b"income-v1")];
        let mut valid = request(evidence_refs);
        valid.validate().expect("valid request");

        valid.subject.resource_id = "123-45-6789".into();
        assert!(valid.validate().is_err());

        let mut changed = request(vec![evidence("evidence:income:1", b"income-v1")]);
        changed.evidence_refs[0] = evidence("evidence:income:1", b"income-v2");
        assert!(changed.validate().is_err());
    }

    #[test]
    fn receipt_statuses_only_allow_defined_lifecycle_transitions() {
        assert!(ReceiptStatus::Pending.can_transition_to(&ReceiptStatus::Issued));
        assert!(ReceiptStatus::Pending.can_transition_to(&ReceiptStatus::IssuanceFailed));
        assert!(ReceiptStatus::IssuanceFailed.can_transition_to(&ReceiptStatus::Reconciled));
        assert!(!ReceiptStatus::Issued.can_transition_to(&ReceiptStatus::Pending));
        assert!(!ReceiptStatus::NotRequired.can_transition_to(&ReceiptStatus::Issued));
    }

    #[test]
    fn request_serialization_contains_commitments_not_raw_evidence() {
        let receipt_request = request(vec![evidence(
            "evidence:income:1",
            b"CANARY-SSN-123-45-6789 income 27083",
        )]);
        let serialized = serde_json::to_string(&receipt_request).expect("serialize request");
        assert!(!serialized.contains("123-45-6789"));
        assert!(!serialized.contains("27083"));
        assert!(serialized.contains("sha256:"));
    }
}
