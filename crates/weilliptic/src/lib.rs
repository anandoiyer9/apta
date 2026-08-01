use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use chrono::Utc;
use rina_domain::TimelineEvent;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;
use weil_wallet::{
    WeilClient, contract::ContractId, flow_registry::FlowRegistryClient,
    transaction::TransactionResult, wallet::Wallet,
};

pub const WADK_SOURCE: &str = "https://github.com/weilliptic-public/wadk";
pub const WADK_PIN: &str = "f919974d94ada6f42c30b14f87fb5c3827741afd";
pub const RECEIPT_METHOD: &str = "weil_wallet::WeilClient::audit";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMode {
    NotConfigured,
    PartiallyConfigured,
    ReceiptAndCerebrumLive,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityState {
    NotConfigured,
    Configured,
    Blocked,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CapabilityStatus {
    pub state: CapabilityState,
    pub live_verified: bool,
    pub implementation: String,
    pub detail: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct IntegrationStatus {
    pub mode: IntegrationMode,
    pub sdk_source: &'static str,
    pub sdk_pin: &'static str,
    pub sandbox_fallback: bool,
    pub wallet_address: Option<String>,
    pub receipts: CapabilityStatus,
    pub cerebrum: CapabilityStatus,
    pub tcrypt: CapabilityStatus,
    pub startup_error: Option<String>,
}

#[derive(Clone, Debug)]
struct LiveConfig {
    wallet_path: PathBuf,
    wallet_format: WalletFormat,
    step_agent_contract_id: Option<String>,
    flow_registry_contract_id: Option<String>,
    namespace: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WalletFormat {
    Auto,
    AccountExport,
    Wallet,
}

impl LiveConfig {
    fn from_environment() -> Option<Self> {
        let wallet_path = std::env::var("WEILLIPTIC_ACCOUNT_FILE").ok()?;
        if wallet_path.trim().is_empty() {
            return None;
        }
        let wallet_format = match std::env::var("WEILLIPTIC_WALLET_FORMAT")
            .unwrap_or_else(|_| "auto".into())
            .to_ascii_lowercase()
            .as_str()
        {
            "account_export" | "account" => WalletFormat::AccountExport,
            "wallet" | "multi_account" => WalletFormat::Wallet,
            _ => WalletFormat::Auto,
        };
        Some(Self {
            wallet_path: wallet_path.into(),
            wallet_format,
            step_agent_contract_id: non_empty_env("WEILLIPTIC_STEP_AGENT_CONTRACT_ID"),
            flow_registry_contract_id: non_empty_env("WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID"),
            namespace: non_empty_env("WEILLIPTIC_CEREBRUM_NAMESPACE")
                .unwrap_or_else(|| "apta-mortgage".into()),
        })
    }

    fn cerebrum_configured(&self) -> bool {
        self.step_agent_contract_id.is_some() && self.flow_registry_contract_id.is_some()
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

pub struct WeillipticRuntime {
    live: Option<Arc<LiveWeilliptic>>,
    startup_error: Option<String>,
}

impl WeillipticRuntime {
    pub fn from_environment() -> Self {
        let Some(config) = LiveConfig::from_environment() else {
            return Self {
                live: None,
                startup_error: None,
            };
        };
        match LiveWeilliptic::new(config) {
            Ok(live) => Self {
                live: Some(Arc::new(live)),
                startup_error: None,
            },
            Err(error) => Self {
                live: None,
                startup_error: Some(error.to_string()),
            },
        }
    }

    pub fn status(&self) -> IntegrationStatus {
        let wallet_address = self.live.as_ref().map(|live| live.wallet_address.clone());
        let receipts_configured = self.live.is_some();
        let receipts_verified = self
            .live
            .as_ref()
            .is_some_and(|live| live.audit_verified.load(Ordering::Relaxed));
        let cerebrum_configured = self
            .live
            .as_ref()
            .is_some_and(|live| live.cerebrum.is_some());
        let cerebrum_verified = self
            .live
            .as_ref()
            .is_some_and(|live| live.cerebrum_verified.load(Ordering::Relaxed));
        let mode = if receipts_verified && cerebrum_verified {
            IntegrationMode::ReceiptAndCerebrumLive
        } else if receipts_configured || cerebrum_configured {
            IntegrationMode::PartiallyConfigured
        } else {
            IntegrationMode::NotConfigured
        };
        IntegrationStatus {
            mode,
            sdk_source: WADK_SOURCE,
            sdk_pin: WADK_PIN,
            sandbox_fallback: false,
            wallet_address,
            receipts: CapabilityStatus {
                state: if receipts_configured {
                    CapabilityState::Configured
                } else {
                    CapabilityState::NotConfigured
                },
                live_verified: receipts_verified,
                implementation: RECEIPT_METHOD.into(),
                detail: if receipts_verified {
                    "At least one audit submission was acknowledged in this API process.".into()
                } else if receipts_configured {
                    "Wallet loaded; no audit submission has yet been acknowledged in this API process."
                        .into()
                } else {
                    "Set WEILLIPTIC_ACCOUNT_FILE to a readable Weilliptic wallet export.".into()
                },
            },
            cerebrum: CapabilityStatus {
                state: if cerebrum_configured {
                    CapabilityState::Configured
                } else {
                    CapabilityState::NotConfigured
                },
                live_verified: cerebrum_verified,
                implementation: "Cerebrum StepAgent run / get_context / attach_context / resume"
                    .into(),
                detail: if cerebrum_configured {
                    "Typed client is bound to the configured StepAgent and FlowRegistry contracts."
                        .into()
                } else {
                    "Set WEILLIPTIC_STEP_AGENT_CONTRACT_ID and WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID."
                        .into()
                },
            },
            tcrypt: CapabilityStatus {
                state: CapabilityState::Blocked,
                live_verified: false,
                implementation: "No substitute implementation".into(),
                detail: "Authoritative TCrypt WIDL or SDK is not present in the public Weilliptic documentation; Apta refuses to relabel local encryption as TCrypt."
                    .into(),
            },
            startup_error: self.startup_error.clone(),
        }
    }

    pub async fn audit_event(
        &self,
        application_id: &str,
        workflow_version: &str,
        policy_version: &str,
        evidence_manifest: &str,
        event: &TimelineEvent,
    ) -> Result<AuditSubmission, LiveError> {
        let live = self.live()?;
        let payload = agent_trace_payload(
            application_id,
            workflow_version,
            policy_version,
            evidence_manifest,
            event,
        );
        live.audit(payload).await
    }

    pub async fn start_mortgage_flow(
        &self,
        input: MortgageFlowInput,
    ) -> Result<CerebrumTransition, LiveError> {
        self.live()?.start_flow(input).await
    }

    pub async fn attach_human_decision_and_resume(
        &self,
        flow_id: &str,
        decision: &HumanDecisionInput,
    ) -> Result<CerebrumTransition, LiveError> {
        self.live()?.attach_and_resume(flow_id, decision).await
    }

    pub async fn get_context(&self, flow_id: &str) -> Result<ExecutionContext, LiveError> {
        self.live()?.get_context(flow_id).await
    }

    fn live(&self) -> Result<&LiveWeilliptic, LiveError> {
        self.live.as_deref().ok_or_else(|| {
            LiveError::NotConfigured(
                self.startup_error
                    .clone()
                    .unwrap_or_else(|| "set WEILLIPTIC_ACCOUNT_FILE".into()),
            )
        })
    }
}

fn agent_trace_payload(
    application_id: &str,
    workflow_version: &str,
    policy_version: &str,
    evidence_manifest: &str,
    event: &TimelineEvent,
) -> AgentTracePayload {
    AgentTracePayload {
        agent_trace_version: "1.0".into(),
        application_ref: application_id.into(),
        event_sequence: event.sequence,
        event_kind: event.kind.clone(),
        actor_ref_sha256: sha256_hex(event.actor.as_bytes()),
        occurred_at: event.occurred_at.clone(),
        workflow_version: workflow_version.into(),
        policy_version: policy_version.into(),
        evidence_manifest_sha256: evidence_manifest.into(),
        safe_effect: SafeEffect {
            title_sha256: sha256_hex(event.title.as_bytes()),
            status: format!("{:?}", event.status).to_ascii_lowercase(),
            evidence_ids: event.evidence_ids.clone(),
        },
        restricted_payload: "excluded_from_audit_payload".into(),
    }
}

struct LiveWeilliptic {
    client: WeilClient,
    wallet_address: String,
    audit_verified: AtomicBool,
    cerebrum_verified: AtomicBool,
    cerebrum: Option<CerebrumClient>,
}

impl LiveWeilliptic {
    fn new(config: LiveConfig) -> Result<Self, LiveError> {
        let wallet = load_wallet(&config)?;
        let wallet_address = wallet.get_address().to_string();
        let client = WeilClient::new(wallet.clone(), None)
            .map_err(|error| LiveError::Wallet(error.to_string()))?;
        let cerebrum = if config.cerebrum_configured() {
            let step_agent = ContractId::new(
                config
                    .step_agent_contract_id
                    .clone()
                    .expect("checked above"),
            )
            .map_err(|error| {
                LiveError::Configuration(format!("invalid StepAgent contract id: {error:?}"))
            })?;
            let flow_registry_id = ContractId::new(
                config
                    .flow_registry_contract_id
                    .clone()
                    .expect("checked above"),
            )
            .map_err(|error| {
                LiveError::Configuration(format!("invalid FlowRegistry contract id: {error:?}"))
            })?;
            let flow_registry = FlowRegistryClient::new(flow_registry_id, wallet)
                .map_err(|error| LiveError::Wallet(error.to_string()))?;
            Some(CerebrumClient {
                contract: client.to_contract_client(step_agent),
                flow_registry,
                namespace: config.namespace.clone(),
            })
        } else {
            None
        };
        Ok(Self {
            client,
            wallet_address,
            audit_verified: AtomicBool::new(false),
            cerebrum_verified: AtomicBool::new(false),
            cerebrum,
        })
    }

    async fn audit(&self, payload: AgentTracePayload) -> Result<AuditSubmission, LiveError> {
        let serialized = serde_json::to_string(&payload)?;
        let payload_sha256 = sha256_hex(serialized.as_bytes());
        self.client
            .audit(serialized)
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?;
        self.audit_verified.store(true, Ordering::Relaxed);
        Ok(AuditSubmission {
            event_sequence: payload.event_sequence,
            event_kind: payload.event_kind,
            actor_ref_sha256: payload.actor_ref_sha256,
            wallet_address: self.wallet_address.clone(),
            payload_sha256,
            submitted_at: Utc::now().to_rfc3339(),
            sdk_method: RECEIPT_METHOD.into(),
            state: AuditSubmissionState::Submitted,
            chain_receipt_id: None,
            note: "The current Rust audit SDK acknowledges submission but does not return a transaction identifier; inspect the auditor history by wallet address."
                .into(),
        })
    }

    async fn start_flow(&self, input: MortgageFlowInput) -> Result<CerebrumTransition, LiveError> {
        let client = self.cerebrum.as_ref().ok_or_else(|| {
            LiveError::NotConfigured(
                "Cerebrum StepAgent and FlowRegistry contract identifiers are required".into(),
            )
        })?;
        let transition = client.start(input).await?;
        self.cerebrum_verified.store(true, Ordering::Relaxed);
        Ok(transition)
    }

    async fn attach_and_resume(
        &self,
        flow_id: &str,
        decision: &HumanDecisionInput,
    ) -> Result<CerebrumTransition, LiveError> {
        let client = self.cerebrum.as_ref().ok_or_else(|| {
            LiveError::NotConfigured("Cerebrum contracts are not configured".into())
        })?;
        let transition = client.attach_and_resume(flow_id, decision).await?;
        self.cerebrum_verified.store(true, Ordering::Relaxed);
        Ok(transition)
    }

    async fn get_context(&self, flow_id: &str) -> Result<ExecutionContext, LiveError> {
        let client = self.cerebrum.as_ref().ok_or_else(|| {
            LiveError::NotConfigured("Cerebrum contracts are not configured".into())
        })?;
        client.get_context(flow_id).await
    }
}

fn load_wallet(config: &LiveConfig) -> Result<Wallet, LiveError> {
    if !config.wallet_path.is_file() {
        return Err(LiveError::Configuration(
            "WEILLIPTIC_ACCOUNT_FILE does not point to a readable file".into(),
        ));
    }
    let result = match config.wallet_format {
        WalletFormat::AccountExport => Wallet::from_account_export_file(&config.wallet_path),
        WalletFormat::Wallet => Wallet::from_wallet_file(&config.wallet_path),
        WalletFormat::Auto => Wallet::from_account_export_file(&config.wallet_path)
            .or_else(|_| Wallet::from_wallet_file(&config.wallet_path)),
    };
    result.map_err(|error| LiveError::Wallet(format!("wallet export could not be loaded: {error}")))
}

struct CerebrumClient {
    contract: weil_wallet::WeilContractClient,
    flow_registry: FlowRegistryClient,
    namespace: String,
}

impl CerebrumClient {
    async fn start(&self, input: MortgageFlowInput) -> Result<CerebrumTransition, LiveError> {
        let flow_id = input.flow_id.clone();
        let context = ExecutionContext::for_mortgage(input);
        let args = json!({
            "namespace": &self.namespace,
            "flow_id": flow_id,
            "execution_context": context,
        });
        let (status, context, chain) = self.execute_transition("run", args).await?;
        self.persist_transition(&flow_id, &status, &context).await?;
        Ok(CerebrumTransition {
            namespace: self.namespace.clone(),
            flow_id,
            method: "run".into(),
            status,
            context,
            context_attachment_chain: None,
            chain,
        })
    }

    async fn attach_and_resume(
        &self,
        flow_id: &str,
        decision: &HumanDecisionInput,
    ) -> Result<CerebrumTransition, LiveError> {
        let decision_value = serde_json::to_string(decision)?;
        let attach_args = json!({
            "namespace": &self.namespace,
            "flow_id": flow_id,
            "key": "human_underwriting_decision",
            "value": decision_value,
        });
        let attach = self
            .contract
            .execute(
                "attach_context".into(),
                attach_args.to_string(),
                Some(true),
                Some(false),
            )
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?;
        decode_unit_result(&attach.txn_result)?;
        let context_attachment_chain = ChainExecution::from_result(&attach);

        let resume_args = json!({
            "namespace": &self.namespace,
            "flow_id": flow_id,
        });
        let (status, context, chain) = self.execute_transition("resume", resume_args).await?;
        self.persist_transition(flow_id, &status, &context).await?;
        Ok(CerebrumTransition {
            namespace: self.namespace.clone(),
            flow_id: flow_id.into(),
            method: "resume".into(),
            status,
            context,
            context_attachment_chain: Some(context_attachment_chain),
            chain,
        })
    }

    async fn get_context(&self, flow_id: &str) -> Result<ExecutionContext, LiveError> {
        let args = json!({
            "namespace": &self.namespace,
            "flow_id": flow_id,
        });
        let result = self
            .contract
            .execute(
                "get_context".into(),
                args.to_string(),
                Some(true),
                Some(false),
            )
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?;
        decode_contract_result(&result.txn_result)
    }

    async fn execute_transition(
        &self,
        method: &str,
        args: Value,
    ) -> Result<(RunStatus, ExecutionContext, ChainExecution), LiveError> {
        let result = self
            .contract
            .execute(method.into(), args.to_string(), Some(true), Some(false))
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?;
        let transition: (RunStatus, ExecutionContext) = decode_contract_result(&result.txn_result)?;
        let chain = ChainExecution::from_result(&result);
        Ok((transition.0, transition.1, chain))
    }

    async fn persist_transition(
        &self,
        flow_id: &str,
        status: &RunStatus,
        context: &ExecutionContext,
    ) -> Result<(), LiveError> {
        match status {
            RunStatus::Pending | RunStatus::Continue => self
                .flow_registry
                .persist_execution_context(
                    self.namespace.clone(),
                    flow_id.into(),
                    serde_json::to_string(context)?,
                )
                .await
                .map_err(|error| LiveError::WeilChain(error.to_string())),
            RunStatus::Done => self
                .flow_registry
                .delete_context(self.namespace.clone(), flow_id.into())
                .await
                .map_err(|error| LiveError::WeilChain(error.to_string())),
            RunStatus::Failed => Ok(()),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AgentTracePayload {
    pub agent_trace_version: String,
    pub application_ref: String,
    pub event_sequence: u64,
    pub event_kind: String,
    pub actor_ref_sha256: String,
    pub occurred_at: String,
    pub workflow_version: String,
    pub policy_version: String,
    pub evidence_manifest_sha256: String,
    pub safe_effect: SafeEffect,
    pub restricted_payload: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SafeEffect {
    pub title_sha256: String,
    pub status: String,
    pub evidence_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSubmissionState {
    Submitted,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AuditSubmission {
    pub event_sequence: u64,
    pub event_kind: String,
    pub actor_ref_sha256: String,
    pub wallet_address: String,
    pub payload_sha256: String,
    pub submitted_at: String,
    pub sdk_method: String,
    pub state: AuditSubmissionState,
    pub chain_receipt_id: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct MortgageFlowInput {
    pub flow_id: String,
    pub application_ref: String,
    pub decision_version: u64,
    pub workflow_version: String,
    pub policy_version: String,
    pub evidence_manifest_sha256: String,
    pub approval_request_ref: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct HumanDecisionInput {
    pub approval_request_ref: String,
    pub decision: String,
    pub reviewer_ref: String,
    pub reviewer_role: String,
    pub rationale_sha256: String,
    pub decided_at: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PromptPlan {
    pub prompts: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Model {
    #[serde(rename = "GPT_5POINT1")]
    Gpt5point1,
    #[serde(rename = "CLAUDE_SONNET")]
    ClaudeSonnet,
    #[serde(rename = "MISTRAL_LARGE")]
    MistralLarge,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum MortgageStep {
    ApplicationSnapshot,
    SpecialistControlExecution,
    HumanUnderwritingAuthority,
    DecisionFinalization,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum RunStatus {
    Continue,
    Failed,
    Pending,
    Done,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ExecutionContext {
    pub step: Option<MortgageStep>,
    pub answers: Vec<String>,
    pub prompt_plan: PromptPlan,
    pub model: Model,
    pub model_key: Option<String>,
    pub context: BTreeMap<String, String>,
}

impl ExecutionContext {
    fn for_mortgage(input: MortgageFlowInput) -> Self {
        let mut context = BTreeMap::new();
        context.insert("application_ref".into(), input.application_ref);
        context.insert(
            "decision_version".into(),
            input.decision_version.to_string(),
        );
        context.insert("workflow_version".into(), input.workflow_version);
        context.insert("policy_version".into(), input.policy_version);
        context.insert(
            "evidence_manifest_sha256".into(),
            input.evidence_manifest_sha256,
        );
        context.insert("approval_request_ref".into(), input.approval_request_ref);
        Self {
            step: Some(MortgageStep::ApplicationSnapshot),
            answers: Vec::new(),
            prompt_plan: PromptPlan {
                prompts: BTreeMap::new(),
            },
            model: Model::Gpt5point1,
            model_key: None,
            context,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ChainExecution {
    pub status: String,
    pub block_height: u64,
    pub batch_id: String,
    pub tx_index: usize,
    pub creation_time: String,
    pub result_sha256: String,
}

impl ChainExecution {
    fn from_result(result: &TransactionResult) -> Self {
        Self {
            status: format!("{:?}", result.status),
            block_height: result.block_height,
            batch_id: result.batch_id.clone(),
            tx_index: result.tx_idx,
            creation_time: result.creation_time.clone(),
            result_sha256: sha256_hex(result.txn_result.as_bytes()),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CerebrumTransition {
    pub namespace: String,
    pub flow_id: String,
    pub method: String,
    pub status: RunStatus,
    pub context: ExecutionContext,
    pub context_attachment_chain: Option<ChainExecution>,
    pub chain: ChainExecution,
}

#[derive(Debug, Error)]
pub enum LiveError {
    #[error("live Weilliptic integration is not configured: {0}")]
    NotConfigured(String),
    #[error("Weilliptic configuration error: {0}")]
    Configuration(String),
    #[error("Weilliptic wallet error: {0}")]
    Wallet(String),
    #[error("WeilChain call failed: {0}")]
    WeilChain(String),
    #[error("contract returned an unexpected result: {0}")]
    ContractResult(String),
    #[error(transparent)]
    Serialization(#[from] serde_json::Error),
}

fn decode_unit_result(raw: &str) -> Result<(), LiveError> {
    let value: Value = serde_json::from_str(raw)?;
    if let Some(error) = value.get("Err") {
        return Err(LiveError::ContractResult(error.to_string()));
    }
    if value.get("Ok").is_some() || value.is_null() {
        return Ok(());
    }
    Err(LiveError::ContractResult(raw.into()))
}

fn decode_contract_result<T: DeserializeOwned>(raw: &str) -> Result<T, LiveError> {
    let value: Value = serde_json::from_str(raw)?;
    let value = match value {
        Value::Object(mut object) if object.contains_key("Err") => {
            return Err(LiveError::ContractResult(
                object.remove("Err").unwrap_or(Value::Null).to_string(),
            ));
        }
        Value::Object(mut object) if object.contains_key("Ok") => {
            object.remove("Ok").unwrap_or(Value::Null)
        }
        other => other,
    };
    match value {
        Value::String(serialized) => serde_json::from_str(&serialized).map_err(Into::into),
        other => serde_json::from_value(other).map_err(Into::into),
    }
}

fn sha256_hex(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_widl_wrapped_transition() {
        let context = ExecutionContext::for_mortgage(MortgageFlowInput {
            flow_id: "flow-1".into(),
            application_ref: "app-1".into(),
            decision_version: 8,
            workflow_version: "workflow@1".into(),
            policy_version: "policy@1".into(),
            evidence_manifest_sha256: "evidence-sha".into(),
            approval_request_ref: "approval-1".into(),
        });
        let encoded = json!({
            "Ok": serde_json::to_string(&(RunStatus::Pending, &context)).unwrap()
        })
        .to_string();
        let decoded: (RunStatus, ExecutionContext) =
            decode_contract_result(&encoded).expect("valid WIDL result");
        assert_eq!(decoded.0, RunStatus::Pending);
        assert_eq!(decoded.1, context);
    }

    #[test]
    fn mortgage_context_contains_only_opaque_control_references() {
        let context = ExecutionContext::for_mortgage(MortgageFlowInput {
            flow_id: "flow-1".into(),
            application_ref: "app-1".into(),
            decision_version: 8,
            workflow_version: "workflow@1".into(),
            policy_version: "policy@1".into(),
            evidence_manifest_sha256: "evidence-sha".into(),
            approval_request_ref: "approval-1".into(),
        });
        let serialized = serde_json::to_string(&context).unwrap();
        assert!(!serialized.contains("ssn"));
        assert!(!serialized.contains("borrower"));
        assert!(!serialized.contains("income"));
        assert!(serialized.contains("evidence-sha"));
    }

    #[test]
    fn audit_payload_commits_actor_and_title_instead_of_copying_pii() {
        let event = TimelineEvent {
            sequence: 44,
            occurred_at: "2026-07-31T00:00:00Z".into(),
            kind: "human_approval".into(),
            actor: "Meera Shah".into(),
            title: "Income for Meera Shah reviewed".into(),
            safe_detail: "SSN 561-24-7788; monthly income 27083".into(),
            status: rina_domain::WorkStatus::Complete,
            evidence_ids: vec!["ev-income".into()],
            receipt_sha256_short: "local".into(),
        };
        let payload = agent_trace_payload("app-1", "workflow@1", "policy@1", "manifest", &event);
        let serialized = serde_json::to_string(&payload).expect("payload");
        assert!(!serialized.contains("Meera"));
        assert!(!serialized.contains("561-24-7788"));
        assert!(!serialized.contains("27083"));
        assert!(serialized.contains("actor_ref_sha256"));
        assert!(serialized.contains("title_sha256"));
    }

    #[tokio::test]
    #[ignore = "submits a real WeilChain audit transaction; opt in with WEILLIPTIC_LIVE_TEST=1"]
    async fn live_audit_smoke() {
        assert_eq!(
            std::env::var("WEILLIPTIC_LIVE_TEST").as_deref(),
            Ok("1"),
            "explicit live-test opt-in is required"
        );
        let runtime = WeillipticRuntime::from_environment();
        assert!(runtime.status().startup_error.is_none());
        let event = TimelineEvent {
            sequence: 1,
            occurred_at: Utc::now().to_rfc3339(),
            kind: "integration_smoke".into(),
            actor: "apta-live-test".into(),
            title: "Apta WADK audit integration verified".into(),
            safe_detail: "No applicant or lending data".into(),
            status: rina_domain::WorkStatus::Complete,
            evidence_ids: Vec::new(),
            receipt_sha256_short: "not-applicable".into(),
        };
        let submission = runtime
            .audit_event(
                "apta-integration-smoke",
                "apta-live-adapter@0.1.0",
                "no-lending-policy",
                "no-evidence-manifest",
                &event,
            )
            .await
            .expect("official audit SDK acknowledges submission");
        assert_eq!(submission.state, AuditSubmissionState::Submitted);
        assert_eq!(submission.sdk_method, RECEIPT_METHOD);
        assert!(submission.chain_receipt_id.is_none());
    }
}
