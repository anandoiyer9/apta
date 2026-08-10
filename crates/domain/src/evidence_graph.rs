use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Sha256Commitment, canonical_commitment};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceNodeKind {
    SourceArtifact,
    VerifiedFact,
    Calculation,
    PolicyFinding,
    ModelOutput,
    AgentRecommendation,
    HumanDetermination,
    DomainEvent,
    Receipt,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceNodeStatus {
    Verified,
    Committed,
    Pending,
    Stale,
    Conflicting,
    MissingReceipt,
    BrokenLink,
    TamperDetected,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceGraphNode {
    pub node_id: String,
    pub kind: EvidenceNodeKind,
    pub label: String,
    pub safe_summary: String,
    pub version: String,
    pub occurred_at: DateTime<Utc>,
    pub principal_id: String,
    pub authority_version: Option<String>,
    pub derivation_type: String,
    pub status: EvidenceNodeStatus,
    pub commitment: Sha256Commitment,
    pub receipt_id: Option<String>,
    pub signature_verified: Option<bool>,
    pub restricted_value_withheld: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceGraphEdge {
    pub edge_id: String,
    pub from_node_id: String,
    pub to_node_id: String,
    pub relationship: String,
    pub derivation_type: String,
    pub intact: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceGraphStatus {
    Verified,
    Incomplete,
    TamperDetected,
    MissingReceipt,
    BrokenLink,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceGraph {
    pub application_id: String,
    pub loan_number: String,
    pub decision_id: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub generated_for_principal: String,
    pub status: EvidenceGraphStatus,
    pub nodes: Vec<EvidenceGraphNode>,
    pub edges: Vec<EvidenceGraphEdge>,
    pub failures: Vec<String>,
    pub graph_commitment: Sha256Commitment,
    pub simulation: bool,
}

#[derive(Serialize)]
struct EvidenceGraphCommitmentMaterial<'a> {
    application_id: &'a str,
    loan_number: &'a str,
    decision_id: &'a Option<String>,
    nodes: &'a [EvidenceGraphNode],
    edges: &'a [EvidenceGraphEdge],
}

impl EvidenceGraph {
    pub fn calculate_commitment(&self) -> Result<Sha256Commitment, EvidenceGraphError> {
        canonical_commitment(&EvidenceGraphCommitmentMaterial {
            application_id: &self.application_id,
            loan_number: &self.loan_number,
            decision_id: &self.decision_id,
            nodes: &self.nodes,
            edges: &self.edges,
        })
        .map_err(|error| EvidenceGraphError::Integrity(error.to_string()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceChallengeMode {
    TamperedCopy,
    MissingReceiptCopy,
    BrokenLinkCopy,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceChallengeCommand {
    pub application_id: String,
    pub principal_id: String,
    pub mode: EvidenceChallengeMode,
    pub challenged_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EvidenceVerificationRun {
    pub verification_run_id: String,
    pub application_id: String,
    pub principal_id: String,
    pub mode: String,
    pub status: EvidenceGraphStatus,
    pub node_count: u32,
    pub edge_count: u32,
    pub failures: Vec<String>,
    pub graph_commitment: Sha256Commitment,
    pub checked_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SelectiveDisclosureCommand {
    pub application_id: String,
    pub principal_id: String,
    pub purpose: String,
    pub recipient: String,
    pub requested_node_ids: Vec<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct DisclosedEvidenceNode {
    pub node_id: String,
    pub kind: EvidenceNodeKind,
    pub label: String,
    pub safe_summary: String,
    pub version: String,
    pub commitment: Sha256Commitment,
    pub restricted_value_withheld: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SelectiveDisclosurePackage {
    pub disclosure_id: String,
    pub application_id: String,
    pub decision_id: String,
    pub purpose: String,
    pub recipient: String,
    pub created_by_principal: String,
    pub nodes: Vec<DisclosedEvidenceNode>,
    pub omitted_node_count: u32,
    pub package_commitment: Sha256Commitment,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum EvidenceGraphError {
    #[error("principal is not authorized to view decision evidence")]
    Unauthorized,
    #[error("a completed human underwriting determination is required")]
    DecisionIncomplete,
    #[error("selective disclosure purpose must be explicit")]
    PurposeRequired,
    #[error("selective disclosure recipient must be explicit")]
    RecipientRequired,
    #[error("requested disclosure node {0} does not exist")]
    UnknownNode(String),
    #[error("at least one evidence node must be selected")]
    EmptyDisclosure,
    #[error("evidence graph integrity error: {0}")]
    Integrity(String),
}
