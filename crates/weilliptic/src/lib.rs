use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use apta_domain::{
    ExecutionReceipt, ReceiptProviderProof, ReceiptRequest, ReceiptSignature, Sha256Commitment,
    TimelineEvent, VerificationResult, VerificationStatus, canonical_json_bytes,
};
use apta_orchestrator::{ReceiptProvider, ReceiptProviderError};
use async_trait::async_trait;
use chrono::Utc;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::sync::RwLock;
use weil_wallet::{
    WeilClient, contract::ContractId, flow_registry::FlowRegistryClient,
    transaction::TransactionResult, wallet::Wallet,
};

pub const WADK_SOURCE: &str = "https://github.com/weilliptic-public/wadk";
pub const WADK_PIN: &str = "f919974d94ada6f42c30b14f87fb5c3827741afd";
pub const RECEIPT_METHOD: &str =
    "weil_wallet::WeilClient::execute(auditor.validate_and_persist_receipt)";
pub const TCRYPT_METHOD: &str = "TCrypt::mask / TCrypt::unmask";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMode {
    NotConfigured,
    PartiallyConfigured,
    AllLiveVerified,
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
    pub step_agent_contract_id: Option<String>,
    pub flow_registry_contract_id: Option<String>,
    pub tcrypt_contract_id: Option<String>,
    pub receipts: CapabilityStatus,
    pub cerebrum: CapabilityStatus,
    pub tcrypt: CapabilityStatus,
    pub startup_error: Option<String>,
}

#[derive(Clone, Debug)]
struct LiveConfig {
    wallet_path: PathBuf,
    wallet_format: WalletFormat,
    audit_contract_id: Option<String>,
    step_agent_contract_id: Option<String>,
    flow_registry_contract_id: Option<String>,
    tcrypt_contract_id: Option<String>,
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
            audit_contract_id: non_empty_env("WEILLIPTIC_AUDITOR_CONTRACT_ID"),
            step_agent_contract_id: non_empty_env("WEILLIPTIC_STEP_AGENT_CONTRACT_ID"),
            flow_registry_contract_id: non_empty_env("WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID"),
            tcrypt_contract_id: non_empty_env("WEILLIPTIC_TCRYPT_CONTRACT_ID"),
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
    pub fn unconfigured() -> Self {
        Self {
            live: None,
            startup_error: None,
        }
    }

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
        let tcrypt_configured = self.live.as_ref().is_some_and(|live| live.tcrypt.is_some());
        let tcrypt_verified = self
            .live
            .as_ref()
            .is_some_and(|live| live.tcrypt_verified.load(Ordering::Relaxed));
        let mode = if receipts_verified && cerebrum_verified && tcrypt_verified {
            IntegrationMode::AllLiveVerified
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
            step_agent_contract_id: self
                .live
                .as_ref()
                .and_then(|live| live.step_agent_contract_id.clone()),
            flow_registry_contract_id: self
                .live
                .as_ref()
                .and_then(|live| live.flow_registry_contract_id.clone()),
            tcrypt_contract_id: self
                .live
                .as_ref()
                .and_then(|live| live.tcrypt_contract_id.clone()),
            receipts: CapabilityStatus {
                state: if receipts_configured {
                    CapabilityState::Configured
                } else {
                    CapabilityState::NotConfigured
                },
                live_verified: receipts_verified,
                implementation: RECEIPT_METHOD.into(),
                detail: if receipts_verified {
                    "At least one wallet-authorized receipt was validated and persisted by the WeilChain auditor in this API process."
                        .into()
                } else if receipts_configured {
                    "Wallet loaded; no auditor receipt has yet been persisted in this API process."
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
                detail: if cerebrum_verified {
                    "A live StepAgent pause, FlowRegistry persistence, human attachment, and resume completed through the configured contracts."
                        .into()
                } else if cerebrum_configured {
                    "Typed client is bound to the configured StepAgent and FlowRegistry contracts."
                        .into()
                } else {
                    "Set WEILLIPTIC_STEP_AGENT_CONTRACT_ID and WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID."
                        .into()
                },
            },
            tcrypt: CapabilityStatus {
                state: if tcrypt_configured {
                    CapabilityState::Configured
                } else {
                    CapabilityState::NotConfigured
                },
                live_verified: tcrypt_verified,
                implementation: TCRYPT_METHOD.into(),
                detail: if tcrypt_verified {
                    "A live TCrypt mask/unmask round trip succeeded through the deployed applet."
                        .into()
                } else if tcrypt_configured {
                    "The published TCrypt WIDL is bound; no mask/unmask handoff has completed in this API process."
                        .into()
                } else {
                    "Set WEILLIPTIC_TCRYPT_CONTRACT_ID to the deployed TCrypt applet whose published WIDL exposes mask and unmask."
                        .into()
                },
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
        previous_receipt_sha256: Option<&str>,
        event: &TimelineEvent,
    ) -> Result<AuditSubmission, LiveError> {
        let live = self.live()?;
        let payload = agent_trace_payload(
            application_id,
            workflow_version,
            policy_version,
            evidence_manifest,
            previous_receipt_sha256,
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

    pub async fn protect_handoff(
        &self,
        input: TcryptHandoffInput,
    ) -> Result<TcryptProtectedHandoff, LiveError> {
        self.live()?.protect_handoff(input).await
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
    previous_receipt_sha256: Option<&str>,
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
        previous_receipt_sha256: previous_receipt_sha256.map(str::to_owned),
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
    audit_contract: Option<ContractId>,
    wallet_address: String,
    audit_verified: AtomicBool,
    cerebrum_verified: AtomicBool,
    tcrypt_verified: AtomicBool,
    step_agent_contract_id: Option<String>,
    flow_registry_contract_id: Option<String>,
    tcrypt_contract_id: Option<String>,
    cerebrum: Option<CerebrumClient>,
    tcrypt: Option<TcryptClient>,
}

impl LiveWeilliptic {
    fn new(config: LiveConfig) -> Result<Self, LiveError> {
        let step_agent_contract_id = config.step_agent_contract_id.clone();
        let flow_registry_contract_id = config.flow_registry_contract_id.clone();
        let tcrypt_contract_id = config.tcrypt_contract_id.clone();
        let wallet = load_wallet(&config)?;
        let wallet_address = wallet.get_address().to_string();
        let client = WeilClient::new(wallet.clone(), None)
            .map_err(|error| LiveError::Wallet(error.to_string()))?;
        let audit_contract =
            configured_contract_id(config.audit_contract_id.as_deref(), "auditor")?;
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
        let tcrypt = config
            .tcrypt_contract_id
            .as_deref()
            .map(|address| {
                ContractId::new(address.to_string())
                    .map(|contract_id| TcryptClient {
                        contract: client.to_contract_client(contract_id),
                    })
                    .map_err(|error| {
                        LiveError::Configuration(format!("invalid TCrypt contract id: {error:?}"))
                    })
            })
            .transpose()?;
        Ok(Self {
            client,
            audit_contract,
            wallet_address,
            audit_verified: AtomicBool::new(false),
            cerebrum_verified: AtomicBool::new(false),
            tcrypt_verified: AtomicBool::new(false),
            step_agent_contract_id,
            flow_registry_contract_id,
            tcrypt_contract_id,
            cerebrum,
            tcrypt,
        })
    }

    async fn audit(&self, payload: AgentTracePayload) -> Result<AuditSubmission, LiveError> {
        let serialized = serde_json::to_string(&payload)?;
        let payload_sha256 = sha256_hex(serialized.as_bytes());
        let (result, persisted) = persist_audit_receipt(
            &self.client,
            self.audit_contract.as_ref(),
            payload_sha256.clone(),
            serialized,
        )
        .await?;
        let chain = ChainExecution::from_result(&result);
        self.audit_verified.store(true, Ordering::Relaxed);
        Ok(AuditSubmission {
            event_sequence: payload.event_sequence,
            event_kind: payload.event_kind.clone(),
            actor_ref_sha256: payload.actor_ref_sha256.clone(),
            wallet_address: self.wallet_address.clone(),
            previous_receipt_sha256: payload.previous_receipt_sha256.clone(),
            receipt_sha256: payload_sha256,
            receipt: payload,
            submitted_at: Utc::now().to_rfc3339(),
            sdk_method: RECEIPT_METHOD.into(),
            state: AuditSubmissionState::Recorded,
            chain_receipt_id: persisted.receipt_id,
            receipt_location: persisted.location,
            chain,
            explorer_url: "https://marauder.weilliptic.ai".into(),
            note: "The WeilChain auditor validated the content hash and returned a persisted receipt identifier and storage location."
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

    async fn protect_handoff(
        &self,
        input: TcryptHandoffInput,
    ) -> Result<TcryptProtectedHandoff, LiveError> {
        let client = self.tcrypt.as_ref().ok_or_else(|| {
            LiveError::NotConfigured("WEILLIPTIC_TCRYPT_CONTRACT_ID is required".into())
        })?;
        let protected = client.protect(input).await?;
        self.tcrypt_verified.store(true, Ordering::Relaxed);
        Ok(protected)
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

struct TcryptClient {
    contract: weil_wallet::WeilContractClient,
}

impl TcryptClient {
    async fn protect(
        &self,
        input: TcryptHandoffInput,
    ) -> Result<TcryptProtectedHandoff, LiveError> {
        let plaintext = serde_json::to_string(&input.payload)?;
        let plaintext_sha256 = sha256_hex(plaintext.as_bytes());
        let mut protected_object = input.payload.as_object().cloned().ok_or_else(|| {
            LiveError::ContractResult("TCrypt handoff payload must be a JSON object".into())
        })?;
        let mut field_protections = Vec::with_capacity(input.protected_fields.len());

        for field_name in &input.protected_fields {
            let value = protected_object.get(field_name).ok_or_else(|| {
                LiveError::ContractResult(format!(
                    "TCrypt protected field '{field_name}' is absent from the handoff"
                ))
            })?;
            let field_plaintext = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let mask_result = self
                .contract
                .execute(
                    "mask".into(),
                    json!({ "text": &field_plaintext }).to_string(),
                    Some(true),
                    Some(false),
                )
                .await
                .map_err(|error| LiveError::WeilChain(error.to_string()))?;
            let token: TcryptMaskToken = decode_tcrypt_service_result(&mask_result.txn_result)?;
            let location = token
                .persist_id
                .rsplit_once('_')
                .and_then(|(_, suffix)| suffix.parse::<u32>().ok())
                .ok_or_else(|| {
                    LiveError::ContractResult(
                        "TCrypt mask response did not include a numeric location".into(),
                    )
                })?;
            let unmask_result = self
                .contract
                .execute(
                    "unmask".into(),
                    json!({ "hash": &token.cipher_key, "location": location }).to_string(),
                    Some(true),
                    Some(false),
                )
                .await
                .map_err(|error| LiveError::WeilChain(error.to_string()))?;
            let recovered: String = decode_tcrypt_service_result(&unmask_result.txn_result)?;
            let roundtrip_verified = recovered == field_plaintext;
            if !roundtrip_verified {
                return Err(LiveError::ContractResult(format!(
                    "TCrypt round trip failed for protected field '{field_name}'"
                )));
            }

            protected_object.insert(
                field_name.clone(),
                Value::String(token.tokenized_string.clone()),
            );
            field_protections.push(TcryptFieldProtection {
                field: field_name.clone(),
                tokenized_value: token.tokenized_string,
                reference_commitment: sha256_hex(
                    format!("{}:{}:{}", token.cipher_key, token.persist_id, token.path).as_bytes(),
                ),
                location,
                roundtrip_verified,
                mask_chain: ChainExecution::from_result(&mask_result),
                unmask_chain: ChainExecution::from_result(&unmask_result),
            });
        }

        let protected_json = serde_json::to_string(&Value::Object(protected_object))?;

        Ok(TcryptProtectedHandoff {
            sequence: input.sequence,
            from_agent: input.from_agent,
            to_agent: input.to_agent,
            purpose: input.purpose,
            protected_fields: input.protected_fields,
            plaintext_sha256,
            protected_sha256: sha256_hex(protected_json.as_bytes()),
            protected_json,
            field_protections,
            roundtrip_verified: true,
            method: TCRYPT_METHOD.into(),
        })
    }
}

#[derive(Deserialize)]
struct TcryptMaskToken {
    tokenized_string: String,
    cipher_key: String,
    persist_id: String,
    path: String,
}

fn decode_tcrypt_service_result<T: DeserializeOwned>(raw: &str) -> Result<T, LiveError> {
    let service_json: String = decode_contract_result(raw)?;
    let mut service_value: Value = serde_json::from_str(&service_json)?;
    if let Some(error) = service_value.get_mut("Err").map(Value::take) {
        return Err(LiveError::ContractResult(error.to_string()));
    }
    let value = service_value
        .get_mut("Ok")
        .map(Value::take)
        .ok_or(LiveError::ContractResult(service_json))?;
    serde_json::from_value(value).map_err(Into::into)
}

struct CerebrumClient {
    contract: weil_wallet::WeilContractClient,
    flow_registry: FlowRegistryClient,
    namespace: String,
}

#[derive(Clone, Debug)]
pub struct TcryptHandoffInput {
    pub sequence: u32,
    pub from_agent: String,
    pub to_agent: String,
    pub purpose: String,
    pub protected_fields: Vec<String>,
    pub payload: Value,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TcryptProtectedHandoff {
    pub sequence: u32,
    pub from_agent: String,
    pub to_agent: String,
    pub purpose: String,
    pub protected_fields: Vec<String>,
    pub plaintext_sha256: String,
    pub protected_sha256: String,
    pub protected_json: String,
    pub field_protections: Vec<TcryptFieldProtection>,
    pub roundtrip_verified: bool,
    pub method: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TcryptFieldProtection {
    pub field: String,
    pub tokenized_value: String,
    pub reference_commitment: String,
    pub location: u32,
    pub roundtrip_verified: bool,
    pub mask_chain: ChainExecution,
    pub unmask_chain: ChainExecution,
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
        let flow_registry_chain = self.persist_transition(&flow_id, &status, &context).await?;
        Ok(CerebrumTransition {
            namespace: self.namespace.clone(),
            flow_id,
            method: "run".into(),
            status,
            context,
            context_attachment_chain: None,
            flow_registry_chain,
            chain,
        })
    }

    async fn attach_and_resume(
        &self,
        flow_id: &str,
        decision: &HumanDecisionInput,
    ) -> Result<CerebrumTransition, LiveError> {
        let decision_value = serde_json::to_string(decision)?;
        let serialized_context = self
            .flow_registry
            .get_execution_context(self.namespace.clone(), flow_id.into())
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?
            .ok_or_else(|| LiveError::ContractResult("No execution context found".into()))?;
        let mut context: ExecutionContext = serde_json::from_str(&serialized_context)?;
        context
            .context
            .insert("human_underwriting_decision".into(), decision_value);
        let attachment = self
            .flow_registry
            .persist_execution_context_with_result(
                self.namespace.clone(),
                flow_id.into(),
                serde_json::to_string(&context)?,
            )
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?;
        let context_attachment_chain = ChainExecution::from_result(&attachment);

        let resume_args = json!({
            "namespace": &self.namespace,
            "flow_id": flow_id,
            "execution_context": context,
        });
        let (status, context, chain) = self.execute_transition("run", resume_args).await?;
        let flow_registry_chain = self.persist_transition(flow_id, &status, &context).await?;
        Ok(CerebrumTransition {
            namespace: self.namespace.clone(),
            flow_id: flow_id.into(),
            method: "resume".into(),
            status,
            context,
            context_attachment_chain: Some(context_attachment_chain),
            flow_registry_chain,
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
    ) -> Result<Option<ChainExecution>, LiveError> {
        match status {
            RunStatus::Pending | RunStatus::Continue => {
                let result = self
                    .flow_registry
                    .persist_execution_context_with_result(
                        self.namespace.clone(),
                        flow_id.into(),
                        serde_json::to_string(context)?,
                    )
                    .await
                    .map_err(|error| LiveError::WeilChain(error.to_string()))?;
                Ok(Some(ChainExecution::from_result(&result)))
            }
            RunStatus::Done => {
                let result = self
                    .flow_registry
                    .delete_context_with_result(self.namespace.clone(), flow_id.into())
                    .await
                    .map_err(|error| LiveError::WeilChain(error.to_string()))?;
                Ok(Some(ChainExecution::from_result(&result)))
            }
            RunStatus::Failed => Ok(None),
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
    pub previous_receipt_sha256: Option<String>,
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
    Recorded,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct AuditSubmission {
    pub event_sequence: u64,
    pub event_kind: String,
    pub actor_ref_sha256: String,
    pub wallet_address: String,
    pub previous_receipt_sha256: Option<String>,
    pub receipt_sha256: String,
    pub receipt: AgentTracePayload,
    pub submitted_at: String,
    pub sdk_method: String,
    pub state: AuditSubmissionState,
    pub chain_receipt_id: String,
    pub receipt_location: u32,
    pub chain: ChainExecution,
    pub explorer_url: String,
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
    pub flow_registry_chain: Option<ChainExecution>,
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

fn configured_contract_id(
    address: Option<&str>,
    capability: &str,
) -> Result<Option<ContractId>, LiveError> {
    address
        .map(|address| {
            ContractId::new(address.to_owned()).map_err(|error| {
                LiveError::Configuration(format!("invalid {capability} contract id: {error:?}"))
            })
        })
        .transpose()
}

#[derive(Debug, Deserialize)]
struct AuditorReceiptResponse {
    location: u32,
    receipt_id: String,
}

async fn persist_audit_receipt(
    client: &WeilClient,
    audit_contract: Option<&ContractId>,
    hash: String,
    content: String,
) -> Result<(TransactionResult, AuditorReceiptResponse), LiveError> {
    let result = if let Some(contract_id) = audit_contract {
        let method_args = serde_json::to_string(&json!({
            "org": Value::Null,
            "subgroup": Value::Null,
            "hash": hash,
            "content": content,
        }))?;
        client
            .execute(
                contract_id.clone(),
                "validate_and_persist_receipt".into(),
                method_args,
                Some(false),
                Some(false),
            )
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?
    } else {
        client
            .persist_audit_receipt_with_result(hash, content)
            .await
            .map_err(|error| LiveError::WeilChain(error.to_string()))?
    };
    let receipt = decode_contract_result::<AuditorReceiptResponse>(&result.txn_result)?;
    if receipt.receipt_id.trim().is_empty() {
        return Err(LiveError::ContractResult(
            "auditor returned an empty receipt identifier".into(),
        ));
    }
    Ok((result, receipt))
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

const WEILLIPTIC_RECEIPT_PROVIDER: &str = "weilliptic-weilchain";
const WEILLIPTIC_RECEIPT_ALGORITHM: &str = "weilchain_finalized_receipt_commitment_v1";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReceiptProviderStatus {
    pub configured: bool,
    pub live_verified: bool,
    pub provider: &'static str,
    pub sdk_method: &'static str,
    pub wallet_address: Option<String>,
    pub startup_error: Option<String>,
}

#[derive(Default)]
struct ReceiptProviderState {
    receipts: BTreeMap<String, ExecutionReceipt>,
    idempotency: BTreeMap<String, (Sha256Commitment, String)>,
}

/// Receipt provider used by the Weilliptic branch. It has no local signing or mock fallback:
/// issuance succeeds only after the official wallet client returns finalized WeilChain evidence.
pub struct WeillipticReceiptProvider {
    client: Option<WeilClient>,
    audit_contract: Option<ContractId>,
    wallet_address: Option<String>,
    startup_error: Option<String>,
    live_verified: AtomicBool,
    state: RwLock<ReceiptProviderState>,
}

impl WeillipticReceiptProvider {
    pub fn unconfigured() -> Self {
        Self {
            client: None,
            audit_contract: None,
            wallet_address: None,
            startup_error: None,
            live_verified: AtomicBool::new(false),
            state: RwLock::new(ReceiptProviderState::default()),
        }
    }

    pub fn from_environment() -> Self {
        let Some(config) = LiveConfig::from_environment() else {
            return Self {
                client: None,
                audit_contract: None,
                wallet_address: None,
                startup_error: Some("WEILLIPTIC_ACCOUNT_FILE is not configured".into()),
                live_verified: AtomicBool::new(false),
                state: RwLock::new(ReceiptProviderState::default()),
            };
        };
        let audit_contract =
            match configured_contract_id(config.audit_contract_id.as_deref(), "auditor") {
                Ok(contract) => contract,
                Err(error) => {
                    return Self {
                        client: None,
                        audit_contract: None,
                        wallet_address: None,
                        startup_error: Some(error.to_string()),
                        live_verified: AtomicBool::new(false),
                        state: RwLock::new(ReceiptProviderState::default()),
                    };
                }
            };
        match load_wallet(&config).and_then(|wallet| {
            let wallet_address = wallet.get_address().to_string();
            WeilClient::new(wallet, None)
                .map(|client| (client, wallet_address))
                .map_err(|error| LiveError::Wallet(error.to_string()))
        }) {
            Ok((client, wallet_address)) => Self {
                client: Some(client),
                audit_contract,
                wallet_address: Some(wallet_address),
                startup_error: None,
                live_verified: AtomicBool::new(false),
                state: RwLock::new(ReceiptProviderState::default()),
            },
            Err(error) => Self {
                client: None,
                audit_contract: None,
                wallet_address: None,
                startup_error: Some(error.to_string()),
                live_verified: AtomicBool::new(false),
                state: RwLock::new(ReceiptProviderState::default()),
            },
        }
    }

    pub fn status(&self) -> ReceiptProviderStatus {
        ReceiptProviderStatus {
            configured: self.client.is_some(),
            live_verified: self.live_verified.load(Ordering::Relaxed),
            provider: WEILLIPTIC_RECEIPT_PROVIDER,
            sdk_method: RECEIPT_METHOD,
            wallet_address: self.wallet_address.clone(),
            startup_error: self.startup_error.clone(),
        }
    }
}

#[async_trait]
impl ReceiptProvider for WeillipticReceiptProvider {
    fn provider_code(&self) -> &'static str {
        WEILLIPTIC_RECEIPT_PROVIDER
    }

    async fn issue_receipt(
        &self,
        request: &ReceiptRequest,
    ) -> Result<ExecutionReceipt, ReceiptProviderError> {
        request
            .validate()
            .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?;
        let request_commitment = request
            .canonical_commitment()
            .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?;

        {
            let state = self.state.read().await;
            if let Some((prior_commitment, receipt_id)) =
                state.idempotency.get(&request.idempotency_key)
            {
                if prior_commitment != &request_commitment {
                    return Err(ReceiptProviderError::IdempotencyConflict);
                }
                return state
                    .receipts
                    .get(receipt_id)
                    .cloned()
                    .ok_or(ReceiptProviderError::CorruptProviderState);
            }
        }

        let client = self
            .client
            .as_ref()
            .ok_or(ReceiptProviderError::Unavailable)?;
        let wallet_address = self
            .wallet_address
            .as_ref()
            .ok_or(ReceiptProviderError::Unavailable)?;
        let canonical_request = canonical_json_bytes(request)
            .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?;
        let receipt_content = String::from_utf8(canonical_request)
            .map_err(|error| ReceiptProviderError::InvalidRequest(error.to_string()))?;
        let content_hash = request_commitment
            .as_str()
            .strip_prefix("sha256:")
            .ok_or_else(|| {
                ReceiptProviderError::InvalidRequest(
                    "canonical request commitment is not SHA-256".into(),
                )
            })?
            .to_owned();
        let (result, persisted) = persist_audit_receipt(
            client,
            self.audit_contract.as_ref(),
            content_hash,
            receipt_content,
        )
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "Weilliptic receipt issuance failed");
            ReceiptProviderError::ExternalProvider(error.to_string())
        })?;
        let receipt = platform_execution_receipt(
            request,
            request_commitment.clone(),
            wallet_address,
            result,
            persisted,
        )?;
        receipt
            .validate_safe_shape()
            .map_err(|error| ReceiptProviderError::InvalidReceipt(error.to_string()))?;

        let mut state = self.state.write().await;
        state.idempotency.insert(
            request.idempotency_key.clone(),
            (request_commitment, receipt.receipt_id.clone()),
        );
        state
            .receipts
            .insert(receipt.receipt_id.clone(), receipt.clone());
        self.live_verified.store(true, Ordering::Relaxed);
        Ok(receipt)
    }

    async fn verify_receipt(
        &self,
        receipt: &ExecutionReceipt,
    ) -> Result<VerificationResult, ReceiptProviderError> {
        let mut failures = Vec::new();
        if receipt.provider != WEILLIPTIC_RECEIPT_PROVIDER {
            failures.push("provider_mismatch".into());
        }
        if receipt.signature.algorithm != WEILLIPTIC_RECEIPT_ALGORITHM {
            failures.push("algorithm_mismatch".into());
        }
        if receipt.validate_safe_shape().is_err() {
            failures.push("invalid_receipt_shape".into());
        }
        match &receipt.provider_proof {
            Some(proof)
                if proof.transaction_status.eq_ignore_ascii_case("finalized")
                    && receipt.receipt_id == proof.chain_receipt_id
                    && receipt.signature.value
                        == sha256_hex(
                            format!(
                                "{}:{}:{}:{}:{}:{}",
                                proof.chain_receipt_id,
                                proof.block_height,
                                proof.batch_id,
                                proof.transaction_index,
                                proof.creation_time,
                                proof.transaction_result_sha256
                            )
                            .as_bytes(),
                        ) => {}
            Some(_) => failures.push("chain_proof_mismatch".into()),
            None => failures.push("chain_proof_missing".into()),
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
            provider: WEILLIPTIC_RECEIPT_PROVIDER.into(),
            status: if verified {
                VerificationStatus::Verified
            } else {
                VerificationStatus::Invalid
            },
            verified,
            checked_at: Utc::now(),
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

fn platform_execution_receipt(
    request: &ReceiptRequest,
    request_commitment: Sha256Commitment,
    wallet_address: &str,
    result: TransactionResult,
    persisted: AuditorReceiptResponse,
) -> Result<ExecutionReceipt, ReceiptProviderError> {
    let transaction_result_sha256 = sha256_hex(result.txn_result.as_bytes());
    let chain_material = format!(
        "{}:{}:{}:{}:{}:{}",
        persisted.receipt_id,
        result.block_height,
        result.batch_id,
        result.tx_idx,
        result.creation_time,
        transaction_result_sha256
    );
    let chain_commitment = sha256_hex(chain_material.as_bytes());
    let wallet_commitment = sha256_hex(wallet_address.as_bytes());
    let transaction_status = format!("{:?}", result.status);
    Ok(ExecutionReceipt {
        receipt_id: persisted.receipt_id.clone(),
        receipt_version: request.receipt_version.clone(),
        provider: WEILLIPTIC_RECEIPT_PROVIDER.into(),
        subject: request.subject.clone(),
        request_commitment: request_commitment.clone(),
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
            algorithm: WEILLIPTIC_RECEIPT_ALGORITHM.into(),
            key_id: format!("wallet_commitment:{}", &wallet_commitment[..24]),
            value: chain_commitment,
        },
        provider_proof: Some(ReceiptProviderProof {
            network: "weilliptic-mainnet".into(),
            wallet_address: wallet_address.to_owned(),
            chain_receipt_id: persisted.receipt_id,
            block_height: result.block_height,
            batch_id: result.batch_id,
            transaction_index: result.tx_idx,
            transaction_status,
            creation_time: result.creation_time,
            transaction_result_sha256,
            explorer_url: "https://marauder.weilliptic.ai".into(),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use apta_domain::{
        AuthoritySnapshot, CommitmentRef, DataClassification, EvidenceRef, PrincipalRef,
        PrincipalType, ReceiptSubject, canonical_evidence_commitment,
    };
    use chrono::TimeZone;
    use weil_wallet::transaction::TransactionStatus;

    fn provider_test_request() -> ReceiptRequest {
        let occurred_at = Utc
            .with_ymd_and_hms(2026, 8, 20, 18, 0, 0)
            .single()
            .expect("fixed time");
        let principal =
            PrincipalRef::new(PrincipalType::Service, "service:apta-api").expect("safe principal");
        let subject = ReceiptSubject {
            action: "mortgage.workflow.completed.v1".into(),
            resource_type: "mortgage_application".into(),
            resource_id: "app_demo_001".into(),
        };
        let evidence_refs = vec![EvidenceRef {
            id: "evidence:workflow:001".into(),
            sha256: sha256_hex(b"evidence"),
            source_kind: "workflow_snapshot".into(),
            version: 1,
        }];
        ReceiptRequest {
            request_id: "request:workflow:001".into(),
            receipt_version: "1".into(),
            idempotency_key: "idempotency:workflow:001".into(),
            correlation_id: "correlation:workflow:001".into(),
            subject: subject.clone(),
            principal: principal.clone(),
            authority: AuthoritySnapshot {
                authority_snapshot_id: "authority:workflow:v1".into(),
                principal,
                action: subject.action.clone(),
                resource_type: subject.resource_type.clone(),
                resource_id: subject.resource_id.clone(),
                permissions: vec!["workflow.execute".into()],
                delegated_by: None,
                assurance_level: "service_identity".into(),
                authority_version: "apta-service-v1".into(),
                resolved_at: occurred_at,
                expires_at: None,
            },
            data_classification: DataClassification::Restricted,
            evidence_commitment: canonical_evidence_commitment(&evidence_refs)
                .expect("evidence commitment"),
            evidence_refs,
            input_commitments: vec![CommitmentRef::new(
                "workflow_input",
                Sha256Commitment::from_bytes(b"input"),
            )],
            output_commitments: vec![CommitmentRef::new(
                "workflow_output",
                Sha256Commitment::from_bytes(b"output"),
            )],
            occurred_at,
            previous_receipt: None,
        }
    }

    #[test]
    fn provider_uses_the_auditor_receipt_id_without_local_substitution() {
        let request = provider_test_request();
        let request_commitment = request.canonical_commitment().expect("request commitment");
        let platform_receipt_id = "receipt:auditor:apta-workflow-001";
        let receipt = platform_execution_receipt(
            &request,
            request_commitment,
            &"a".repeat(72),
            TransactionResult {
                status: TransactionStatus::Finalized,
                block_height: 42,
                batch_id: "ab".repeat(32),
                batch_author: "pod".into(),
                tx_idx: 3,
                txn_result: json!({
                    "Ok": serde_json::to_string(&json!({
                        "location": 8,
                        "receipt_id": platform_receipt_id,
                    })).expect("encoded result"),
                })
                .to_string(),
                creation_time: "2026-08-20T18:00:00Z".into(),
            },
            AuditorReceiptResponse {
                location: 8,
                receipt_id: platform_receipt_id.into(),
            },
        )
        .expect("platform receipt");

        assert_eq!(receipt.receipt_id, platform_receipt_id);
        assert_eq!(
            receipt
                .provider_proof
                .as_ref()
                .expect("provider proof")
                .chain_receipt_id,
            platform_receipt_id
        );
        assert_eq!(
            receipt.signature.algorithm,
            "weilchain_finalized_receipt_commitment_v1"
        );
        receipt.validate_safe_shape().expect("safe receipt shape");
    }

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
            status: apta_domain::WorkStatus::Complete,
            evidence_ids: vec!["ev-income".into()],
            receipt_sha256_short: "local".into(),
        };
        let payload = agent_trace_payload(
            "app-1",
            "workflow@1",
            "policy@1",
            "manifest",
            Some("prior-receipt"),
            &event,
        );
        let serialized = serde_json::to_string(&payload).expect("payload");
        assert!(!serialized.contains("Meera"));
        assert!(!serialized.contains("561-24-7788"));
        assert!(!serialized.contains("27083"));
        assert!(serialized.contains("actor_ref_sha256"));
        assert!(serialized.contains("title_sha256"));
        assert!(serialized.contains("prior-receipt"));
    }

    #[tokio::test]
    #[ignore = "persists a real receipt with the WeilChain auditor; opt in with WEILLIPTIC_LIVE_TEST=1"]
    async fn live_audit_smoke() {
        assert_eq!(
            std::env::var("WEILLIPTIC_LIVE_TEST").as_deref(),
            Ok("1"),
            "explicit live-test opt-in is required"
        );
        let runtime = WeillipticRuntime::from_environment();
        let startup_error = runtime.status().startup_error;
        assert!(
            startup_error.is_none(),
            "wallet startup failed: {startup_error:?}"
        );
        let event = TimelineEvent {
            sequence: 1,
            occurred_at: Utc::now().to_rfc3339(),
            kind: "integration_smoke".into(),
            actor: "apta-live-test".into(),
            title: "Apta WADK audit integration verified".into(),
            safe_detail: "No applicant or lending data".into(),
            status: apta_domain::WorkStatus::Complete,
            evidence_ids: Vec::new(),
            receipt_sha256_short: "not-applicable".into(),
        };
        let submission = runtime
            .audit_event(
                "apta-integration-smoke",
                "apta-live-adapter@0.1.0",
                "no-lending-policy",
                "no-evidence-manifest",
                None,
                &event,
            )
            .await
            .expect("official audit SDK acknowledges submission");
        assert_eq!(submission.state, AuditSubmissionState::Recorded);
        assert_eq!(submission.sdk_method, RECEIPT_METHOD);
        assert!(!submission.chain_receipt_id.is_empty());
        assert!(submission.receipt_location > 0);
        println!(
            "{}",
            serde_json::to_string_pretty(&submission).expect("serialize receipt proof")
        );
    }

    #[tokio::test]
    #[ignore = "invokes the deployed TCrypt applet; opt in with WEILLIPTIC_LIVE_TEST=1"]
    async fn live_tcrypt_roundtrip() {
        assert_eq!(
            std::env::var("WEILLIPTIC_LIVE_TEST").as_deref(),
            Ok("1"),
            "explicit live-test opt-in is required"
        );
        let runtime = WeillipticRuntime::from_environment();
        let protected = runtime
            .protect_handoff(TcryptHandoffInput {
                sequence: 1,
                from_agent: "credit-agent".into(),
                to_agent: "underwriting-agent".into(),
                purpose: "eligibility.evaluate".into(),
                protected_fields: vec!["applicant".into(), "ssn".into(), "fico".into()],
                payload: json!({
                    "applicant": "Avery Synthetic",
                    "ssn": "561-24-7788",
                    "fico": 742,
                }),
            })
            .await
            .expect("deployed TCrypt applet round trip succeeds");
        assert!(protected.roundtrip_verified);
        assert!(!protected.protected_json.contains("Avery Synthetic"));
        assert!(!protected.protected_json.contains("561-24-7788"));
        assert!(!protected.protected_json.contains("742"));
        println!(
            "{}",
            serde_json::to_string_pretty(&protected).expect("serialize TCrypt proof")
        );
    }

    #[tokio::test]
    #[ignore = "invokes the deployed FlowRegistry; opt in with WEILLIPTIC_LIVE_TEST=1"]
    async fn live_flow_registry_roundtrip() {
        assert_eq!(
            std::env::var("WEILLIPTIC_LIVE_TEST").as_deref(),
            Ok("1"),
            "explicit live-test opt-in is required"
        );
        let config = LiveConfig::from_environment().expect("wallet configuration");
        let contract_id = ContractId::new(
            config
                .flow_registry_contract_id
                .as_ref()
                .expect("WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID")
                .clone(),
        )
        .expect("valid FlowRegistry contract ID");
        let client = FlowRegistryClient::new(contract_id, load_wallet(&config).expect("wallet"))
            .expect("FlowRegistry client");
        let flow_id = format!("apta-smoke-{}", Utc::now().timestamp_millis());
        let context = r#"{"step":"human_authority","pii":"excluded"}"#.to_string();
        let persisted = client
            .persist_execution_context_with_result(
                "aptamortgage".into(),
                flow_id.clone(),
                context.clone(),
            )
            .await
            .expect("FlowRegistry context persistence succeeds");
        let loaded = client
            .get_execution_context("aptamortgage".into(), flow_id.clone())
            .await
            .expect("FlowRegistry lookup succeeds");
        assert_eq!(loaded.as_deref(), Some(context.as_str()));
        let deleted = client
            .delete_context_with_result("aptamortgage".into(), flow_id)
            .await
            .expect("FlowRegistry context deletion succeeds");
        println!(
            "{}",
            json!({
                "persist": ChainExecution::from_result(&persisted),
                "delete": ChainExecution::from_result(&deleted),
            })
        );
    }
}
