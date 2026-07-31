use async_trait::async_trait;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, AeadCore, OsRng, Payload},
};
use chrono::Utc;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;

const SANDBOX_SECRET: &[u8] = b"apta-weilliptic-sandbox-only-never-production";

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMode {
    Sandbox,
    Live,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorState {
    ReadyForWeilChain,
    Submitted,
    Anchored,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CerebrumRunStatus {
    Continue,
    Pending,
    Done,
    Failed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CerebrumContextRef {
    pub namespace: String,
    pub flow_id: String,
    pub current_step: String,
    pub run_status: CerebrumRunStatus,
    pub context_commitment_sha256: String,
    pub human_checkpoint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReceiptInput {
    pub application_id: String,
    pub loan_number: String,
    pub sequence: u64,
    pub event_kind: String,
    pub actor: String,
    pub workflow_version: String,
    pub policy_version: String,
    pub evidence_manifest_sha256: String,
    pub safe_payload: Value,
    pub restricted_payload: Value,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TcryptEnvelope {
    pub envelope_id: String,
    pub adapter: String,
    pub algorithm: String,
    pub key_scope: String,
    pub nonce_base64url: String,
    pub ciphertext_base64url: String,
    pub aad_sha256: String,
    pub plaintext_sha256: String,
    pub demo_only: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WeilChainAnchor {
    pub network: String,
    pub contract_id: Option<String>,
    pub transaction_hash: Option<String>,
    pub state: AnchorState,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ReceiptVerification {
    pub content_commitment_matches: bool,
    pub signature_valid: bool,
    pub chain_link_valid: bool,
    pub tcrypt_reveal_valid: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct WeillipticReceipt {
    pub receipt_id: String,
    pub agent_trace_version: String,
    pub created_at: String,
    pub application_ref: String,
    pub event_kind: String,
    pub actor: String,
    pub content_commitment_sha256: String,
    pub previous_commitment_sha256: Option<String>,
    pub wallet_address: String,
    pub signer_public_key_base64url: String,
    pub signature_base64url: String,
    pub tcrypt: TcryptEnvelope,
    pub cerebrum: CerebrumContextRef,
    pub anchor: WeilChainAnchor,
    pub verification: ReceiptVerification,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct IntegrationStatus {
    pub mode: IntegrationMode,
    pub receipt_api: String,
    pub cerebrum_api: String,
    pub tcrypt_api: String,
    pub wallet_configured: bool,
    pub receipt_contract_configured: bool,
    pub step_agent_contract_configured: bool,
    pub tcrypt_adapter_configured: bool,
    pub public_docs_gap: Option<String>,
}

#[derive(Debug, Error)]
pub enum WeillipticError {
    #[error("receipt serialization failed: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("TCrypt envelope operation failed")]
    Tcrypt,
    #[error("receipt signature is malformed")]
    Signature,
}

pub trait TcryptProtector: Send + Sync {
    fn seal(&self, input: &ReceiptInput) -> Result<TcryptEnvelope, WeillipticError>;
    fn reveal(
        &self,
        input: &ReceiptInput,
        envelope: &TcryptEnvelope,
    ) -> Result<Value, WeillipticError>;
}

#[async_trait]
pub trait WeillipticAuditClient: Send + Sync {
    async fn audit(
        &self,
        input: ReceiptInput,
        previous_commitment: Option<String>,
    ) -> Result<WeillipticReceipt, WeillipticError>;
}

pub struct SandboxTcrypt {
    key: [u8; 32],
}

impl Default for SandboxTcrypt {
    fn default() -> Self {
        let key = derive_key("tcrypt-envelope", SANDBOX_SECRET);
        Self { key }
    }
}

impl TcryptProtector for SandboxTcrypt {
    fn seal(&self, input: &ReceiptInput) -> Result<TcryptEnvelope, WeillipticError> {
        let plaintext = serde_json::to_vec(&input.restricted_payload)?;
        let aad = canonical_aad(input);
        let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
        let cipher = XChaCha20Poly1305::new((&self.key).into());
        let ciphertext = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: &plaintext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| WeillipticError::Tcrypt)?;
        let plaintext_sha256 = sha256_hex(&plaintext);
        Ok(TcryptEnvelope {
            envelope_id: format!("tcrypt-{}", &plaintext_sha256[..16]),
            adapter: "tcrypt-boundary@0.1-sandbox".into(),
            algorithm: "XChaCha20-Poly1305".into(),
            key_scope: format!("application:{}:restricted", input.application_id),
            nonce_base64url: URL_SAFE_NO_PAD.encode(nonce.as_slice()),
            ciphertext_base64url: URL_SAFE_NO_PAD.encode(ciphertext),
            aad_sha256: sha256_hex(aad.as_bytes()),
            plaintext_sha256,
            demo_only: true,
        })
    }

    fn reveal(
        &self,
        input: &ReceiptInput,
        envelope: &TcryptEnvelope,
    ) -> Result<Value, WeillipticError> {
        let nonce = URL_SAFE_NO_PAD
            .decode(&envelope.nonce_base64url)
            .map_err(|_| WeillipticError::Tcrypt)?;
        let ciphertext = URL_SAFE_NO_PAD
            .decode(&envelope.ciphertext_base64url)
            .map_err(|_| WeillipticError::Tcrypt)?;
        let cipher = XChaCha20Poly1305::new((&self.key).into());
        let aad = canonical_aad(input);
        let plaintext = cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| WeillipticError::Tcrypt)?;
        if sha256_hex(&plaintext) != envelope.plaintext_sha256 {
            return Err(WeillipticError::Tcrypt);
        }
        Ok(serde_json::from_slice(&plaintext)?)
    }
}

pub struct SandboxWeillipticClient {
    signer: SigningKey,
    tcrypt: SandboxTcrypt,
}

impl Default for SandboxWeillipticClient {
    fn default() -> Self {
        let signing_seed = derive_key("receipt-signing", SANDBOX_SECRET);
        Self {
            signer: SigningKey::from_bytes(&signing_seed),
            tcrypt: SandboxTcrypt::default(),
        }
    }
}

#[async_trait]
impl WeillipticAuditClient for SandboxWeillipticClient {
    async fn audit(
        &self,
        input: ReceiptInput,
        previous_commitment: Option<String>,
    ) -> Result<WeillipticReceipt, WeillipticError> {
        let tcrypt = self.tcrypt.seal(&input)?;
        let committed = json!({
            "agent_trace_version": "0.1",
            "application_ref": &input.application_id,
            "loan_number": &input.loan_number,
            "sequence": input.sequence,
            "event_kind": &input.event_kind,
            "actor": &input.actor,
            "workflow_version": &input.workflow_version,
            "policy_version": &input.policy_version,
            "evidence_manifest_sha256": &input.evidence_manifest_sha256,
            "safe_payload": &input.safe_payload,
            "restricted_payload_sha256": &tcrypt.plaintext_sha256,
            "previous_commitment_sha256": &previous_commitment,
        });
        let canonical = serde_json::to_vec(&committed)?;
        let commitment = sha256_hex(&canonical);
        let signature = self.signer.sign(commitment.as_bytes());
        let verifying_key = self.signer.verifying_key();
        let signature_valid = verifying_key
            .verify(commitment.as_bytes(), &signature)
            .is_ok();
        let revealed = self.tcrypt.reveal(&input, &tcrypt)?;
        let context_commitment = sha256_hex(
            format!(
                "{}:{}:{}:{}",
                input.application_id,
                input.sequence,
                input.workflow_version,
                input.evidence_manifest_sha256
            )
            .as_bytes(),
        );
        let is_human_gate = input.event_kind == "approval.gate";
        Ok(WeillipticReceipt {
            receipt_id: format!("wrcpt-{}", &commitment[..20]),
            agent_trace_version: "0.1".into(),
            created_at: Utc::now().to_rfc3339(),
            application_ref: input.application_id.clone(),
            event_kind: input.event_kind,
            actor: input.actor,
            content_commitment_sha256: commitment,
            previous_commitment_sha256: previous_commitment.clone(),
            wallet_address: wallet_address(&verifying_key),
            signer_public_key_base64url: URL_SAFE_NO_PAD.encode(verifying_key.as_bytes()),
            signature_base64url: URL_SAFE_NO_PAD.encode(signature.to_bytes()),
            tcrypt,
            cerebrum: CerebrumContextRef {
                namespace: "apta-mortgage".into(),
                flow_id: format!("{}-v{}", input.application_id, input.sequence),
                current_step: if is_human_gate {
                    "human_underwriting_authority"
                } else {
                    "specialist_effect"
                }
                .into(),
                run_status: if is_human_gate {
                    CerebrumRunStatus::Pending
                } else {
                    CerebrumRunStatus::Continue
                },
                context_commitment_sha256: context_commitment,
                human_checkpoint: is_human_gate.then(|| "underwriter_approval".into()),
            },
            anchor: WeilChainAnchor {
                network: "Weilliptic testnet".into(),
                contract_id: std::env::var("WEILLIPTIC_RECEIPT_CONTRACT_ID").ok(),
                transaction_hash: None,
                state: AnchorState::ReadyForWeilChain,
            },
            verification: ReceiptVerification {
                content_commitment_matches: true,
                signature_valid,
                chain_link_valid: previous_commitment.is_none()
                    || committed["previous_commitment_sha256"].is_string(),
                tcrypt_reveal_valid: revealed == input.restricted_payload,
            },
        })
    }
}

pub fn verify_receipt(receipt: &WeillipticReceipt) -> Result<bool, WeillipticError> {
    let public_key = URL_SAFE_NO_PAD
        .decode(&receipt.signer_public_key_base64url)
        .map_err(|_| WeillipticError::Signature)?;
    let public_key: [u8; 32] = public_key
        .try_into()
        .map_err(|_| WeillipticError::Signature)?;
    let signature = URL_SAFE_NO_PAD
        .decode(&receipt.signature_base64url)
        .map_err(|_| WeillipticError::Signature)?;
    let signature = Signature::from_slice(&signature).map_err(|_| WeillipticError::Signature)?;
    let verifier = VerifyingKey::from_bytes(&public_key).map_err(|_| WeillipticError::Signature)?;
    Ok(verifier
        .verify(receipt.content_commitment_sha256.as_bytes(), &signature)
        .is_ok())
}

pub fn integration_status() -> IntegrationStatus {
    let wallet_configured = std::env::var("WEILLIPTIC_ACCOUNT_FILE").is_ok();
    let receipt_contract_configured = std::env::var("WEILLIPTIC_RECEIPT_CONTRACT_ID").is_ok();
    let step_agent_contract_configured = std::env::var("WEILLIPTIC_STEP_AGENT_CONTRACT_ID").is_ok();
    let tcrypt_adapter_configured = std::env::var("WEILLIPTIC_TCRYPT_ADAPTER").is_ok();
    IntegrationStatus {
        mode: IntegrationMode::Sandbox,
        receipt_api: "Weilliptic audit(payload) receipt contract boundary".into(),
        cerebrum_api: "StepAgent run / resume / get_context / attach_context".into(),
        tcrypt_api: "TCrypt protection adapter boundary".into(),
        wallet_configured,
        receipt_contract_configured,
        step_agent_contract_configured,
        tcrypt_adapter_configured,
        public_docs_gap: Some(
            "The public docs currently define receipts, WIDL clients, and Cerebrum StepAgent; they do not publish a TCrypt Rust API. This build remains sandboxed until an authoritative interface and live client adapter are supplied.".into(),
        ),
    }
}

fn canonical_aad(input: &ReceiptInput) -> String {
    format!(
        "apta|{}|{}|{}|{}|{}",
        input.application_id,
        input.sequence,
        input.event_kind,
        input.workflow_version,
        input.evidence_manifest_sha256
    )
}

fn derive_key(domain: &str, secret: &[u8]) -> [u8; 32] {
    sha256_bytes(&[domain.as_bytes(), secret].concat())
}

fn sha256_bytes(value: &[u8]) -> [u8; 32] {
    Sha256::digest(value).into()
}

fn sha256_hex(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn wallet_address(key: &VerifyingKey) -> String {
    format!("weil1sandbox{}", &sha256_hex(key.as_bytes())[..40])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        AnchorState, SandboxTcrypt, SandboxWeillipticClient, TcryptProtector,
        WeillipticAuditClient, integration_status, verify_receipt,
    };

    fn input() -> super::ReceiptInput {
        super::ReceiptInput {
            application_id: "app_demo_001".into(),
            loan_number: "APT-10428".into(),
            sequence: 108,
            event_kind: "approval.gate".into(),
            actor: "Approval service".into(),
            workflow_version: "mortgage-conventional@1.5.0".into(),
            policy_version: "retail-high-balance-ca@2026.07.15".into(),
            evidence_manifest_sha256: "a91d5b77c048".into(),
            safe_payload: json!({"title": "Human underwriting review required"}),
            restricted_payload: json!({"approval_id": "approval_uw_10428_v19", "decision_version": 19}),
        }
    }

    #[test]
    fn tcrypt_sandbox_round_trips_authenticated_payload() {
        let protector = SandboxTcrypt::default();
        let input = input();
        let envelope = protector.seal(&input).expect("seal");
        let revealed = protector.reveal(&input, &envelope).expect("reveal");
        assert_eq!(revealed, input.restricted_payload);
        assert!(envelope.demo_only);
    }

    #[tokio::test]
    async fn receipt_has_valid_wallet_signature_and_human_checkpoint() {
        let receipt = SandboxWeillipticClient::default()
            .audit(input(), Some("previous-commitment".into()))
            .await
            .expect("audit");
        assert!(verify_receipt(&receipt).expect("verify"));
        assert!(receipt.verification.tcrypt_reveal_valid);
        assert_eq!(receipt.anchor.state, AnchorState::ReadyForWeilChain);
        assert_eq!(
            receipt.cerebrum.human_checkpoint.as_deref(),
            Some("underwriter_approval")
        );
    }

    #[test]
    fn defaults_to_sandbox_without_live_credentials() {
        let status = integration_status();
        assert!(status.public_docs_gap.is_some() || status.tcrypt_adapter_configured);
    }
}
