use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Read model for the operator-facing agent communication ledger. It contains only
/// synthetic or explicitly safe payload projections; source documents and secrets do
/// not belong in this contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentCommunicationLedger {
    pub application_id: String,
    pub loan_number: String,
    pub workflow_id: String,
    pub proof_context: AgentCommunicationProofContext,
    pub execution_mode: String,
    pub generated_at: String,
    pub source: CommunicationSource,
    pub communications: Vec<AgentCommunication>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AgentCommunicationProofContext {
    pub workflow_version: String,
    pub policy_version: String,
    pub evidence_manifest_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommunicationSource {
    pub projection: String,
    pub handoff_relation: String,
    pub protection_relation: String,
    pub evidence_relation: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentCommunication {
    pub handoff_id: String,
    pub sequence_number: u32,
    pub purpose: String,
    pub transport: String,
    pub sent_at: String,
    pub acknowledged_at: Option<String>,
    pub from: CommunicationAgent,
    pub to: CommunicationAgent,
    pub payload: CommunicationPayload,
    pub evidence: CommunicationEvidence,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommunicationAgent {
    pub code: String,
    pub display_name: String,
    pub responsibility: String,
    pub implementation_kind: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommunicationPayload {
    pub mode: String,
    pub safe_view: Value,
    pub payload_commitment_sha256: String,
    pub contains_restricted_fields: bool,
    pub envelope_id: Option<String>,
    pub protection_provider: String,
    #[serde(default)]
    pub protection_method: Option<String>,
    #[serde(default)]
    pub key_reference: Option<String>,
    pub protected_fields: Vec<String>,
    pub protected_payload_commitment_sha256: Option<String>,
    pub recipient_ref: String,
    pub roundtrip_verified: Option<bool>,
    pub platform_contract_id: Option<String>,
    pub protection_evidence: Vec<CommunicationProtectionEvidence>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommunicationProtectionEvidence {
    pub field: String,
    pub reference_commitment: String,
    pub location: u32,
    pub roundtrip_verified: bool,
    pub mask_block_height: i64,
    pub mask_batch_id: String,
    pub mask_result_sha256: String,
    pub unmask_block_height: i64,
    pub unmask_batch_id: String,
    pub unmask_result_sha256: String,
    #[serde(default)]
    pub algorithm: Option<String>,
    #[serde(default)]
    pub key_id: Option<String>,
    #[serde(default)]
    pub nonce_sha256: Option<String>,
    #[serde(default)]
    pub aad_sha256: Option<String>,
    #[serde(default)]
    pub ciphertext_sha256: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommunicationEvidence {
    pub record_id: String,
    pub event_type: String,
    pub actor_ref: String,
    pub record_type: String,
    pub custody_model: String,
    pub created_at: String,
    pub payload_sha256: String,
    pub previous_record_sha256: Option<String>,
    pub external_receipt_id: Option<String>,
    pub receipt_location: Option<i64>,
    pub signature_algorithm: Option<String>,
    pub block_height: Option<i64>,
    pub batch_id: Option<String>,
    pub verification_status: String,
}
