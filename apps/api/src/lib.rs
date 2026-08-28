use std::{
    convert::Infallible,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use apta_domain::{
    ApprovalCommand, CommunicationProtectionEvidence, EvidenceChallengeCommand,
    EvidenceChallengeMode, HumanDeterminationCommand, OperationalDeterminationCommand,
    OperationalQueueKind, RunUnderwritingCommand, SelectiveDisclosureCommand, Sha256Commitment,
    SubmitApplicationCommand, TimelineEvent, UnderwritingOutcome, WorkStatus,
};
use apta_orchestrator::{LoanEngine, OrchestratorError};
use apta_storage::{DynMortgageRepository, MemoryCaseRepository, PostgresCaseRepository};
use apta_weilliptic::{
    CapabilityState, HandoffProtectionInput, HumanDecisionInput, IntegrationMode,
    IntegrationStatus, LiveError, MortgageFlowInput, ReceiptProviderStatus,
    WeillipticReceiptProvider, WeillipticRuntime,
};
use async_stream::stream;
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response, sse::Event, sse::KeepAlive, sse::Sse},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
struct AppState {
    engine: Arc<LoanEngine>,
    persistence_mode: &'static str,
    weilliptic: Arc<WeillipticRuntime>,
    weilliptic_receipts: Arc<WeillipticReceiptProvider>,
}

static FLOW_INSTANCE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn new_mortgage_flow_id(application_id: &str) -> String {
    let epoch_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = FLOW_INSTANCE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("apta-{application_id}-run-{epoch_nanos:x}-{sequence:x}")
}

pub async fn engine_from_environment() -> Result<
    (
        Arc<LoanEngine>,
        &'static str,
        Arc<WeillipticRuntime>,
        Arc<WeillipticReceiptProvider>,
    ),
    Box<dyn std::error::Error>,
> {
    let (repository, persistence_mode): (DynMortgageRepository, &'static str) =
        match std::env::var("DATABASE_URL") {
            Ok(database_url) => (
                Arc::new(PostgresCaseRepository::connect(&database_url).await?),
                "postgresql",
            ),
            Err(_) => (Arc::new(MemoryCaseRepository::seeded()), "memory-demo"),
        };
    let receipt_provider = Arc::new(WeillipticReceiptProvider::from_environment());
    let engine = Arc::new(LoanEngine::with_receipt_provider(
        repository,
        receipt_provider.clone(),
    ));
    Ok((
        engine,
        persistence_mode,
        Arc::new(WeillipticRuntime::from_environment()),
        receipt_provider,
    ))
}

pub fn app(engine: Arc<LoanEngine>, persistence_mode: &'static str) -> Router {
    app_with_weilliptic(
        engine,
        persistence_mode,
        Arc::new(WeillipticRuntime::unconfigured()),
        Arc::new(WeillipticReceiptProvider::unconfigured()),
    )
}

pub fn app_with_weilliptic(
    engine: Arc<LoanEngine>,
    persistence_mode: &'static str,
    weilliptic: Arc<WeillipticRuntime>,
    weilliptic_receipts: Arc<WeillipticReceiptProvider>,
) -> Router {
    let state = AppState {
        engine,
        persistence_mode,
        weilliptic,
        weilliptic_receipts,
    };
    let cors = CorsLayer::new()
        .allow_origin(allowed_browser_origins())
        .allow_headers(tower_http::cors::Any)
        .allow_methods([Method::GET, Method::POST]);

    Router::new()
        .route("/api/health", get(health))
        .route("/api/platform", get(platform))
        .route("/api/weilliptic/status", get(weilliptic_status))
        .route(
            "/api/applications/{id}/weilliptic/handoffs",
            post(protect_agent_handoffs),
        )
        .route(
            "/api/applications/{id}/weilliptic/cerebrum/start",
            post(start_cerebrum_flow),
        )
        .route(
            "/api/applications/{id}/weilliptic/cerebrum/resume",
            post(resume_cerebrum_flow),
        )
        .route(
            "/api/applications/{id}/weilliptic/cerebrum/{flow_id}",
            get(cerebrum_context),
        )
        .route("/api/portfolio", get(portfolio))
        .route("/api/operations/queues", get(operational_queue))
        .route(
            "/api/operations/applications/{id}",
            get(operational_case_review),
        )
        .route(
            "/api/operations/applications/{id}/compliance",
            get(compliance_case_review),
        )
        .route(
            "/api/operations/applications/{id}/process",
            post(process_operational_application),
        )
        .route(
            "/api/operations/applications/{id}/determine",
            post(determine_operational_application),
        )
        .route("/api/applications/{id}", get(application))
        .route(
            "/api/applications/{id}/agent-communications",
            get(agent_communications).post(prove_agent_communications),
        )
        .route(
            "/api/applications/{id}/submission",
            get(submission_workspace).post(submit_application),
        )
        .route(
            "/api/applications/{id}/submission/receipt/reconcile",
            post(reconcile_submission_receipt),
        )
        .route(
            "/api/applications/{id}/underwriting",
            get(underwriting_workspace),
        )
        .route(
            "/api/applications/{id}/underwriting/evaluate",
            post(run_underwriting),
        )
        .route(
            "/api/applications/{id}/underwriting/determine",
            post(determine_underwriting),
        )
        .route(
            "/api/applications/{id}/underwriting/receipt/reconcile",
            post(reconcile_underwriting_receipt),
        )
        .route("/api/applications/{id}/evidence-graph", get(evidence_graph))
        .route(
            "/api/applications/{id}/evidence-graph/verify",
            post(verify_evidence_graph),
        )
        .route(
            "/api/applications/{id}/evidence-graph/challenge",
            post(challenge_evidence_graph),
        )
        .route(
            "/api/applications/{id}/evidence-graph/disclosures",
            post(create_selective_disclosure),
        )
        .route("/api/applications/{id}/run", post(run_workflow))
        .route("/api/applications/{id}/approvals", post(decide_approval))
        .route("/api/events", get(events))
        .with_state(state)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
}

fn allowed_browser_origins() -> Vec<HeaderValue> {
    const DEFAULT_ORIGINS: &[&str] = &[
        "http://localhost:3000",
        "http://localhost:3001",
        "http://localhost:4310",
        "http://localhost:4311",
    ];
    let configured = std::env::var("APP_CORS_ORIGINS").ok();
    let parsed = configured
        .as_deref()
        .map(|origins| {
            origins
                .split(',')
                .filter_map(|origin| origin.trim().parse::<HeaderValue>().ok())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    if parsed.is_empty() {
        DEFAULT_ORIGINS
            .iter()
            .map(|origin| origin.parse::<HeaderValue>().expect("valid default origin"))
            .collect()
    } else {
        parsed
    }
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "apta-api",
        "version": env!("CARGO_PKG_VERSION"),
        "persistence": state.persistence_mode,
        "data_classification": "synthetic_only"
    }))
}

async fn platform() -> Json<Value> {
    Json(json!({
        "name": "Apta Mortgage Operations",
        "description": "Explainable mortgage loan-manufacturing control plane",
        "lane": "Retail conventional purchase: conforming, high-balance, condominium, closing, and post-close controls",
        "principle": "Models assist; deterministic controls, approved AUS, and accountable humans decide",
        "pii_mode": "opaque references and purpose-scoped grants",
        "voice_features": false,
        "autonomous_credit_decisions": false
    }))
}

async fn weilliptic_status(State(state): State<AppState>) -> Json<Value> {
    let receipts = state.weilliptic_receipts.status();
    let runtime = synchronized_weilliptic_status(state.weilliptic.status(), &receipts);
    Json(json!({
        "mode": "weilliptic",
        "sandbox_fallback": false,
        "receipts": receipts,
        "runtime": runtime,
    }))
}

fn synchronized_weilliptic_status(
    mut runtime: IntegrationStatus,
    receipts: &ReceiptProviderStatus,
) -> IntegrationStatus {
    let receipt_live_verified = runtime.receipts.live_verified || receipts.live_verified;
    let receipt_configured =
        receipts.configured || matches!(runtime.receipts.state, CapabilityState::Configured);
    runtime.receipts.live_verified = receipt_live_verified;
    runtime.receipts.state = if receipt_configured {
        CapabilityState::Configured
    } else {
        CapabilityState::NotConfigured
    };
    runtime.receipts.detail = if receipt_live_verified {
        "At least one wallet-authorized receipt was validated and persisted by the WeilChain auditor in this API process."
            .into()
    } else if receipt_configured {
        "Wallet loaded; no auditor receipt has yet been persisted in this API process.".into()
    } else {
        "Set WEILLIPTIC_ACCOUNT_FILE to a readable Weilliptic wallet export.".into()
    };
    runtime.mode = if receipt_live_verified
        && runtime.cerebrum.live_verified
        && runtime.handoff_protection.live_verified
    {
        IntegrationMode::AllLiveVerified
    } else if receipt_configured
        || matches!(runtime.cerebrum.state, CapabilityState::Configured)
        || matches!(
            runtime.handoff_protection.state,
            CapabilityState::Configured
        )
    {
        IntegrationMode::PartiallyConfigured
    } else {
        IntegrationMode::NotConfigured
    };
    runtime
}

async fn protect_agent_handoffs(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let ledger = state.engine.agent_communication_ledger(&id).await?;
    let inputs = ledger
        .communications
        .into_iter()
        .map(|communication| HandoffProtectionInput {
            sequence: communication.sequence_number,
            from_agent: communication.from.code,
            to_agent: communication.to.code,
            purpose: communication.purpose,
            protected_fields: communication
                .payload
                .safe_view
                .as_object()
                .map(|object| object.keys().cloned().collect())
                .unwrap_or_default(),
            payload: communication.payload.safe_view,
        })
        .collect::<Vec<_>>();

    let mut protected = Vec::with_capacity(inputs.len());
    for input in inputs {
        protected.push(state.weilliptic.protect_handoff(input).await?);
    }
    Ok(Json(json!({
        "application_id": id,
        "protected_handoffs": protected,
        "status": "live_verified",
    })))
}

async fn start_cerebrum_flow(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let application = state.engine.application(&id).await?;
    let flow_id = new_mortgage_flow_id(&application.summary.id.0);
    let evidence_manifest_sha256 = Sha256Commitment::from_bytes(
        application
            .versions
            .evidence_manifest_sha256_short
            .as_bytes(),
    )
    .to_string();
    let approval_request_ref = application
        .approvals
        .iter()
        .find(|approval| matches!(approval.status, apta_domain::ApprovalStatus::Pending))
        .or_else(|| application.approvals.first())
        .map(|approval| approval.id.clone())
        .unwrap_or_else(|| format!("approval:{}", application.summary.id.0));
    let transition = state
        .weilliptic
        .start_mortgage_flow(MortgageFlowInput {
            flow_id,
            application_ref: application.summary.id.0,
            decision_version: application.decision.decision_version,
            workflow_version: application.versions.workflow,
            policy_version: application.versions.policy,
            evidence_manifest_sha256,
            approval_request_ref,
        })
        .await?;
    Ok(Json(serde_json::to_value(transition)?))
}

#[derive(Deserialize)]
struct ResumeCerebrumBody {
    flow_id: String,
    decision: String,
    reviewer_ref: String,
    reviewer_role: String,
    rationale_sha256: String,
    decided_at: String,
}

async fn resume_cerebrum_flow(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ResumeCerebrumBody>,
) -> Result<Json<Value>, ApiError> {
    if !body.flow_id.contains(&id) {
        return Err(ApiError::bad_request(
            "flow_application_mismatch",
            "flow identifier does not belong to this application",
        ));
    }
    let application = state.engine.application(&id).await?;
    let approval_request_ref = application
        .approvals
        .iter()
        .find(|approval| matches!(approval.status, apta_domain::ApprovalStatus::Pending))
        .or_else(|| application.approvals.first())
        .map(|approval| approval.id.clone())
        .unwrap_or_else(|| format!("approval:{}", application.summary.id.0));
    let transition = state
        .weilliptic
        .attach_human_decision_and_resume(
            &body.flow_id,
            &HumanDecisionInput {
                approval_request_ref,
                decision: body.decision,
                reviewer_ref: body.reviewer_ref,
                reviewer_role: body.reviewer_role,
                rationale_sha256: body.rationale_sha256,
                decided_at: body.decided_at,
            },
        )
        .await?;
    Ok(Json(serde_json::to_value(transition)?))
}

async fn cerebrum_context(
    State(state): State<AppState>,
    Path((id, flow_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    if !flow_id.contains(&id) {
        return Err(ApiError::bad_request(
            "flow_application_mismatch",
            "flow identifier does not belong to this application",
        ));
    }
    Ok(Json(serde_json::to_value(
        state.weilliptic.get_context(&flow_id).await?,
    )?))
}

async fn portfolio(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(state.engine.portfolio().await?)?))
}

#[derive(Deserialize)]
struct OperationalQueueQuery {
    #[serde(default = "default_operational_queue")]
    queue: String,
    #[serde(default = "default_page")]
    page: u32,
    #[serde(default = "default_page_size")]
    page_size: u32,
    search: Option<String>,
}

fn default_operational_queue() -> String {
    "human_review".into()
}

const fn default_page() -> u32 {
    1
}

const fn default_page_size() -> u32 {
    25
}

fn parse_operational_queue(value: &str) -> Result<OperationalQueueKind, ApiError> {
    match value {
        "unprocessed" => Ok(OperationalQueueKind::Unprocessed),
        "processing" => Ok(OperationalQueueKind::Processing),
        "human_review" => Ok(OperationalQueueKind::HumanReview),
        "final_approved" => Ok(OperationalQueueKind::FinalApproved),
        "final_declined" => Ok(OperationalQueueKind::FinalDeclined),
        "compliance_review" => Ok(OperationalQueueKind::ComplianceReview),
        "all" => Ok(OperationalQueueKind::All),
        _ => Err(ApiError::bad_request(
            "invalid_queue",
            "queue must be unprocessed, processing, human_review, final_approved, final_declined, compliance_review, or all",
        )),
    }
}

async fn operational_queue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<OperationalQueueQuery>,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    let queue = parse_operational_queue(&query.queue)?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .operational_queue(
                principal_id,
                queue,
                query.page,
                query.page_size,
                query.search.as_deref(),
            )
            .await?,
    )?))
}

async fn operational_case_review(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .operational_case_review(&id, principal_id)
            .await?,
    )?))
}

async fn compliance_case_review(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .compliance_case_review(&id, principal_id)
            .await?,
    )?))
}

async fn process_operational_application(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .process_operational_application(&id, principal_id)
            .await?,
    )?))
}

#[derive(Deserialize)]
struct OperationalDeterminationBody {
    outcome: String,
    rationale: String,
    #[serde(default)]
    adverse_action_reason_codes: Vec<String>,
}

async fn determine_operational_application(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<OperationalDeterminationBody>,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .determine_operational_application(
                &id,
                principal_id,
                OperationalDeterminationCommand {
                    outcome: body.outcome,
                    rationale: body.rationale,
                    adverse_action_reason_codes: body.adverse_action_reason_codes,
                },
            )
            .await?,
    )?))
}

async fn application(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(
        state.engine.application(&id).await?,
    )?))
}

async fn agent_communications(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(
        state.engine.agent_communication_ledger(&id).await?,
    )?))
}

async fn prove_agent_communications(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut ledger = state.engine.agent_communication_ledger(&id).await?;
    if ledger.execution_mode == "weilliptic"
        && ledger.communications.iter().all(|communication| {
            matches!(
                communication.payload.protection_provider.as_str(),
                "tcrypt" | "apta_secure_envelope"
            ) && communication.payload.roundtrip_verified == Some(true)
                && communication.evidence.external_receipt_id.is_some()
                && communication
                    .evidence
                    .verification_status
                    .contains("finalized")
        })
    {
        return Ok(Json(serde_json::to_value(ledger)?));
    }
    let runtime_status = state.weilliptic.status();
    let contract_id = runtime_status.tcrypt_contract_id.clone();
    let mut previous_receipt_sha256: Option<String> = None;

    for communication in &mut ledger.communications {
        let protected_fields = communication
            .payload
            .safe_view
            .as_object()
            .map(|object| object.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default();
        if protected_fields.is_empty() {
            return Err(ApiError::bad_request(
                "handoff_payload_not_protectable",
                format!(
                    "handoff {} does not expose a structured safe payload",
                    communication.handoff_id
                ),
            ));
        }

        let protected = state
            .weilliptic
            .protect_handoff(HandoffProtectionInput {
                sequence: communication.sequence_number,
                from_agent: communication.from.code.clone(),
                to_agent: communication.to.code.clone(),
                purpose: communication.purpose.clone(),
                protected_fields,
                payload: communication.payload.safe_view.clone(),
            })
            .await?;
        let all_provider_evidence_valid = protected.field_protections.iter().all(|field| {
            let provider_valid = if protected.provider == "tcrypt" {
                field
                    .mask_chain
                    .as_ref()
                    .is_some_and(|chain| chain.status.eq_ignore_ascii_case("finalized"))
                    && field
                        .unmask_chain
                        .as_ref()
                        .is_some_and(|chain| chain.status.eq_ignore_ascii_case("finalized"))
            } else {
                field.key_id.is_some()
                    && field.nonce_sha256.is_some()
                    && field.aad_sha256.is_some()
                    && field.ciphertext_sha256.is_some()
            };
            provider_valid && field.roundtrip_verified
        });
        if !protected.roundtrip_verified || !all_provider_evidence_valid {
            return Err(ApiError {
                status: StatusCode::BAD_GATEWAY,
                code: "handoff_protection_not_verified",
                message: format!(
                    "Handoff protection did not verify for handoff {}",
                    communication.handoff_id
                ),
            });
        }

        let event = TimelineEvent {
            sequence: u64::from(communication.sequence_number),
            occurred_at: communication.sent_at.clone(),
            kind: "agent.handoff.protected".into(),
            actor: communication.from.code.clone(),
            title: communication.purpose.clone(),
            safe_detail: format!(
                "Purpose-scoped handoff {} protected for {}",
                communication.handoff_id, communication.to.code
            ),
            status: WorkStatus::Complete,
            evidence_ids: vec![
                communication.handoff_id.clone(),
                format!("protected-payload-sha256:{}", protected.protected_sha256),
            ],
            receipt_sha256_short: protected.protected_sha256.chars().take(12).collect(),
        };
        let audit = state
            .weilliptic
            .audit_event(
                &id,
                &ledger.proof_context.workflow_version,
                &ledger.proof_context.policy_version,
                &ledger.proof_context.evidence_manifest_sha256,
                previous_receipt_sha256.as_deref(),
                &event,
            )
            .await?;
        if !audit.chain.status.eq_ignore_ascii_case("finalized") {
            return Err(ApiError {
                status: StatusCode::BAD_GATEWAY,
                code: "receipt_not_finalized",
                message: format!(
                    "Weilliptic receipt did not finalize for handoff {}",
                    communication.handoff_id
                ),
            });
        }

        communication.payload.mode = if protected.provider == "tcrypt" {
            "tokenized".into()
        } else {
            "encrypted_envelope".into()
        };
        communication.payload.safe_view = serde_json::from_str(&protected.protected_json)?;
        communication.payload.envelope_id = Some(format!(
            "apta:{}:{}:{}",
            protected.provider,
            communication.handoff_id,
            &protected.protected_sha256[..12]
        ));
        communication.payload.protection_provider = protected.provider.clone();
        communication.payload.protection_method = Some(protected.method.clone());
        communication.payload.key_reference = protected.key_id.clone();
        communication.payload.protected_fields = protected.protected_fields.clone();
        communication.payload.protected_payload_commitment_sha256 =
            Some(protected.protected_sha256.clone());
        communication.payload.roundtrip_verified = Some(protected.roundtrip_verified);
        communication.payload.platform_contract_id = (protected.provider == "tcrypt")
            .then(|| contract_id.clone())
            .flatten();
        communication.payload.protection_evidence = protected
            .field_protections
            .iter()
            .map(|field| CommunicationProtectionEvidence {
                field: field.field.clone(),
                reference_commitment: field.reference_commitment.clone(),
                location: field.location.unwrap_or(0),
                roundtrip_verified: field.roundtrip_verified,
                mask_block_height: field
                    .mask_chain
                    .as_ref()
                    .map(|chain| i64::try_from(chain.block_height).unwrap_or(i64::MAX))
                    .unwrap_or_default(),
                mask_batch_id: field
                    .mask_chain
                    .as_ref()
                    .map(|chain| chain.batch_id.clone())
                    .unwrap_or_default(),
                mask_result_sha256: field
                    .mask_chain
                    .as_ref()
                    .map(|chain| chain.result_sha256.clone())
                    .unwrap_or_default(),
                unmask_block_height: field
                    .unmask_chain
                    .as_ref()
                    .map(|chain| i64::try_from(chain.block_height).unwrap_or(i64::MAX))
                    .unwrap_or_default(),
                unmask_batch_id: field
                    .unmask_chain
                    .as_ref()
                    .map(|chain| chain.batch_id.clone())
                    .unwrap_or_default(),
                unmask_result_sha256: field
                    .unmask_chain
                    .as_ref()
                    .map(|chain| chain.result_sha256.clone())
                    .unwrap_or_default(),
                algorithm: Some(field.algorithm.clone()),
                key_id: field.key_id.clone(),
                nonce_sha256: field.nonce_sha256.clone(),
                aad_sha256: field.aad_sha256.clone(),
                ciphertext_sha256: field.ciphertext_sha256.clone(),
            })
            .collect();

        communication.evidence.record_id = format!("weilliptic:{}", audit.chain_receipt_id);
        communication.evidence.event_type = event.kind;
        communication.evidence.actor_ref = communication.from.code.clone();
        communication.evidence.record_type = "signed_receipt".into();
        communication.evidence.custody_model = "weilliptic_finalized".into();
        communication.evidence.created_at = audit.submitted_at;
        communication.evidence.payload_sha256 = audit.receipt_sha256.clone();
        communication.evidence.previous_record_sha256 = audit.previous_receipt_sha256;
        communication.evidence.external_receipt_id = Some(audit.chain_receipt_id);
        communication.evidence.receipt_location = Some(i64::from(audit.receipt_location));
        communication.evidence.signature_algorithm =
            Some("wallet_signed_weilchain_transaction".into());
        communication.evidence.block_height = (audit.chain.block_height > 0)
            .then(|| i64::try_from(audit.chain.block_height).unwrap_or(i64::MAX));
        communication.evidence.batch_id =
            (!audit.chain.batch_id.is_empty()).then_some(audit.chain.batch_id);
        communication.evidence.verification_status = "live_auditor_receipt_persisted".into();
        previous_receipt_sha256 = Some(audit.receipt_sha256);
    }

    ledger.execution_mode = "weilliptic".into();
    ledger.source.projection = "postgresql_plus_live_weilliptic_projection".into();
    let provider = ledger
        .communications
        .first()
        .map(|communication| communication.payload.protection_provider.as_str())
        .unwrap_or("unknown");
    ledger.source.protection_relation = if provider == "tcrypt" {
        contract_id
            .map(|id| format!("weilliptic_tcrypt_contract:{id}"))
            .unwrap_or_else(|| "weilliptic_tcrypt_contract".into())
    } else {
        "apta_secure_envelope + receipt_bound_ciphertext_commitments".into()
    };
    ledger.source.evidence_relation = "weilliptic_auditor_persisted_receipts".into();
    state
        .engine
        .persist_agent_communication_proof(&ledger)
        .await?;
    let persisted = state.engine.agent_communication_ledger(&id).await?;
    Ok(Json(serde_json::to_value(persisted)?))
}
async fn submission_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state.engine.submission_workspace(&id, principal_id).await?,
    )?))
}

#[derive(Deserialize)]
struct SubmitApplicationBody {
    consent_attestation: bool,
}

async fn submit_application(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<SubmitApplicationBody>,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?.to_string();
    let idempotency_key = required_header(&headers, "idempotency-key")?.to_string();
    let correlation_id = required_header(&headers, "x-correlation-id")?.to_string();
    let expected_version = required_header(&headers, "x-apta-expected-version")?
        .parse::<u64>()
        .map_err(|_| {
            ApiError::bad_request(
                "invalid_expected_version",
                "X-Apta-Expected-Version must be an unsigned integer",
            )
        })?;
    let status = state
        .engine
        .submit_application(SubmitApplicationCommand {
            application_id: id,
            principal_id,
            expected_version,
            idempotency_key,
            correlation_id,
            consent_attestation: body.consent_attestation,
            submitted_at: chrono::Utc::now(),
        })
        .await?;
    Ok(Json(serde_json::to_value(status)?))
}

async fn reconcile_submission_receipt(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    let workspace = state.engine.submission_workspace(&id, principal_id).await?;
    let submission_id = workspace
        .latest_submission
        .as_ref()
        .map(|submission| submission.submission_id.as_str())
        .ok_or_else(|| ApiError {
            status: StatusCode::NOT_FOUND,
            code: "submission_not_found",
            message: "application has no committed submission to reconcile".into(),
        })?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .reconcile_submission_receipt(submission_id, principal_id)
            .await?,
    )?))
}

async fn underwriting_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .underwriting_workspace(&id, principal_id)
            .await?,
    )?))
}

async fn run_underwriting(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?.to_string();
    let idempotency_key = required_header(&headers, "idempotency-key")?.to_string();
    let correlation_id = required_header(&headers, "x-correlation-id")?.to_string();
    let expected_version = expected_version(&headers)?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .run_underwriting(RunUnderwritingCommand {
                application_id: id,
                principal_id,
                expected_version,
                idempotency_key,
                correlation_id,
                evaluated_at: chrono::Utc::now(),
            })
            .await?,
    )?))
}

#[derive(Deserialize)]
struct HumanDeterminationBody {
    outcome: UnderwritingOutcome,
    rationale: String,
    #[serde(default)]
    adverse_action_reason_codes: Vec<String>,
    override_reason_code: Option<String>,
    override_rationale: Option<String>,
}

async fn determine_underwriting(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<HumanDeterminationBody>,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?.to_string();
    let idempotency_key = required_header(&headers, "idempotency-key")?.to_string();
    let correlation_id = required_header(&headers, "x-correlation-id")?.to_string();
    let expected_version = expected_version(&headers)?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .determine_underwriting(HumanDeterminationCommand {
                application_id: id,
                principal_id,
                expected_version,
                idempotency_key,
                correlation_id,
                outcome: body.outcome,
                rationale: body.rationale,
                adverse_action_reason_codes: body.adverse_action_reason_codes,
                override_reason_code: body.override_reason_code,
                override_rationale: body.override_rationale,
                determined_at: chrono::Utc::now(),
            })
            .await?,
    )?))
}

async fn reconcile_underwriting_receipt(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .reconcile_underwriting_receipt(&id, principal_id)
            .await?,
    )?))
}

async fn evidence_graph(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state.engine.evidence_graph(&id, principal_id).await?,
    )?))
}

async fn verify_evidence_graph(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?;
    Ok(Json(serde_json::to_value(
        state
            .engine
            .verify_evidence_graph(&id, principal_id)
            .await?,
    )?))
}

#[derive(Deserialize)]
struct EvidenceChallengeBody {
    mode: EvidenceChallengeMode,
}

async fn challenge_evidence_graph(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<EvidenceChallengeBody>,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?.to_string();
    Ok(Json(serde_json::to_value(
        state
            .engine
            .challenge_evidence_graph(EvidenceChallengeCommand {
                application_id: id,
                principal_id,
                mode: body.mode,
                challenged_at: chrono::Utc::now(),
            })
            .await?,
    )?))
}

#[derive(Deserialize)]
struct SelectiveDisclosureBody {
    purpose: String,
    recipient: String,
    requested_node_ids: Vec<String>,
}

async fn create_selective_disclosure(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<SelectiveDisclosureBody>,
) -> Result<Json<Value>, ApiError> {
    let principal_id = required_header(&headers, "x-apta-principal-id")?.to_string();
    Ok(Json(serde_json::to_value(
        state
            .engine
            .create_selective_disclosure(SelectiveDisclosureCommand {
                application_id: id,
                principal_id,
                purpose: body.purpose,
                recipient: body.recipient,
                requested_node_ids: body.requested_node_ids,
                created_at: chrono::Utc::now(),
            })
            .await?,
    )?))
}

fn expected_version(headers: &HeaderMap) -> Result<u64, ApiError> {
    required_header(headers, "x-apta-expected-version")?
        .parse::<u64>()
        .map_err(|_| {
            ApiError::bad_request(
                "invalid_expected_version",
                "X-Apta-Expected-Version must be an unsigned integer",
            )
        })
}

fn required_header<'a>(headers: &'a HeaderMap, name: &'static str) -> Result<&'a str, ApiError> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| ApiError {
            status: StatusCode::UNAUTHORIZED,
            code: "authentication_required",
            message: format!("required identity/control header {name} is missing or invalid"),
        })
}

async fn run_workflow(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(
        state.engine.run_workflow(&id).await?,
    )?))
}

async fn decide_approval(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(command): Json<ApprovalCommand>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(
        state.engine.decide_approval(&id, command).await?,
    )?))
}

async fn events(
    State(state): State<AppState>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let mut receiver = state.engine.subscribe();
    let stream = stream! {
        loop {
            match receiver.recv().await {
                Ok(event) => {
                    let wire_event = Event::default()
                        .id(event.sequence.to_string())
                        .event(event.kind.clone())
                        .json_data(event)
                        .expect("timeline event serializes");
                    yield Ok(wire_event);
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    };
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("control-plane-heartbeat"),
    )
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl From<OrchestratorError> for ApiError {
    fn from(error: OrchestratorError) -> Self {
        let (status, code) = match &error {
            OrchestratorError::Storage(apta_storage::StorageError::NotFound(_))
            | OrchestratorError::Storage(apta_storage::StorageError::SubmissionNotFound(_))
            | OrchestratorError::Storage(apta_storage::StorageError::UnderwritingNotFound(_))
            | OrchestratorError::ApprovalNotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            OrchestratorError::VersionConflict { .. }
            | OrchestratorError::ApprovalAlreadyDecided(_)
            | OrchestratorError::Storage(
                apta_storage::StorageError::SubmissionVersionConflict { .. }
                | apta_storage::StorageError::SubmissionIdempotencyConflict
                | apta_storage::StorageError::SubmissionStateConflict(_)
                | apta_storage::StorageError::UnderwritingVersionConflict { .. }
                | apta_storage::StorageError::UnderwritingIdempotencyConflict
                | apta_storage::StorageError::UnderwritingStateConflict(_),
            ) => (StatusCode::CONFLICT, "version_conflict"),
            OrchestratorError::UnauthorizedRole
            | OrchestratorError::SeparationOfDuties
            | OrchestratorError::ReceiptReconciliationForbidden
            | OrchestratorError::Storage(apta_storage::StorageError::SubmissionUnauthorized(_))
            | OrchestratorError::Storage(apta_storage::StorageError::UnderwritingUnauthorized(_))
            | OrchestratorError::Storage(apta_storage::StorageError::OperationalUnauthorized(_))
            | OrchestratorError::SubmissionValidation(
                apta_domain::SubmissionValidationError::UnauthorizedPrincipal,
            )
            | OrchestratorError::UnderwritingValidation(
                apta_domain::UnderwritingValidationError::UnauthorizedEvaluation
                | apta_domain::UnderwritingValidationError::UnauthorizedHumanDetermination
                | apta_domain::UnderwritingValidationError::ElevatedAuthorityRequired,
            )
            | OrchestratorError::EvidenceGraph(apta_domain::EvidenceGraphError::Unauthorized) => {
                (StatusCode::FORBIDDEN, "authority_forbidden")
            }
            OrchestratorError::SubmissionValidation(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "submission_invalid")
            }
            OrchestratorError::ReceiptNotReconciliable(_) => {
                (StatusCode::CONFLICT, "receipt_not_reconciliable")
            }
            OrchestratorError::UnderwritingValidation(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "underwriting_invalid")
            }
            OrchestratorError::EvidenceGraph(
                apta_domain::EvidenceGraphError::DecisionIncomplete,
            ) => (StatusCode::CONFLICT, "decision_incomplete"),
            OrchestratorError::EvidenceGraph(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, "evidence_graph_invalid")
            }
            OrchestratorError::Storage(apta_storage::StorageError::OperationalStateConflict(_)) => {
                (StatusCode::CONFLICT, "operational_state_conflict")
            }
            OrchestratorError::Storage(apta_storage::StorageError::OperationalValidation(_)) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "operational_validation_failed",
            ),
            OrchestratorError::ReceiptRequiredUnavailable(_) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "receipt_required_unavailable",
            ),
            OrchestratorError::Storage(_)
            | OrchestratorError::Agent(_)
            | OrchestratorError::Trust(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        };
        Self {
            status,
            code,
            message: error.to_string(),
        }
    }
}

impl From<LiveError> for ApiError {
    fn from(error: LiveError) -> Self {
        let (status, code) = match &error {
            LiveError::NotConfigured(_) | LiveError::Configuration(_) | LiveError::Wallet(_) => {
                (StatusCode::SERVICE_UNAVAILABLE, "weilliptic_not_configured")
            }
            LiveError::WeilChain(_) => (StatusCode::BAD_GATEWAY, "weilliptic_chain_failure"),
            LiveError::ContractResult(_) | LiveError::Serialization(_) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "weilliptic_contract_result",
            ),
        };
        Self {
            status,
            code,
            message: error.to_string(),
        }
    }
}

impl ApiError {
    fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code,
            message: message.into(),
        }
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "serialization_error",
            message: error.to_string(),
        }
    }
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorDetail<'a>,
}

#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: &'a str,
    message: &'a str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Json(ErrorBody {
            error: ErrorDetail {
                code: self.code,
                message: &self.message,
            },
        });
        (self.status, body).into_response()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use apta_orchestrator::LoanEngine;
    use apta_storage::MemoryCaseRepository;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    fn test_app() -> axum::Router {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        super::app(engine, "test-memory")
    }

    fn submission_request(
        idempotency_key: &str,
        expected_version: u64,
        principal_id: &str,
        attestation: bool,
    ) -> Request<Body> {
        Request::post("/api/applications/app_submit_001/submission")
            .header("content-type", "application/json")
            .header("x-apta-principal-id", principal_id)
            .header("idempotency-key", idempotency_key)
            .header("x-correlation-id", format!("correlation:{idempotency_key}"))
            .header("x-apta-expected-version", expected_version.to_string())
            .body(Body::from(format!(
                "{{\"consent_attestation\":{attestation}}}"
            )))
            .expect("submission request")
    }

    fn underwriting_request(principal_id: &str, key: &str, version: u64) -> Request<Body> {
        Request::post("/api/applications/app_submit_001/underwriting/evaluate")
            .header("x-apta-principal-id", principal_id)
            .header("idempotency-key", key)
            .header("x-correlation-id", format!("correlation:{key}"))
            .header("x-apta-expected-version", version.to_string())
            .body(Body::empty())
            .expect("underwriting request")
    }

    fn determination_request(principal_id: &str, key: &str, version: u64) -> Request<Body> {
        Request::post("/api/applications/app_submit_001/underwriting/determine")
            .header("content-type", "application/json")
            .header("x-apta-principal-id", principal_id)
            .header("idempotency-key", key)
            .header("x-correlation-id", format!("correlation:{key}"))
            .header("x-apta-expected-version", version.to_string())
            .body(Body::from(
                r#"{"outcome":"approve_with_conditions","rationale":"Reviewed verified evidence, current policy findings, and the agent recommendation.","adverse_action_reason_codes":[]}"#,
            ))
            .expect("determination request")
    }

    #[tokio::test]
    async fn health_and_portfolio_are_available() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let app = super::app(engine, "test-memory");
        for path in [
            "/api/health",
            "/api/portfolio",
            "/api/applications/app_demo_001",
            "/api/applications/app_demo_001/agent-communications",
        ] {
            let response = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).expect("request"))
                .await
                .expect("response");
            assert_eq!(response.status(), StatusCode::OK);
        }
    }

    #[tokio::test]
    async fn unconfigured_weilliptic_status_never_claims_live_proof_or_fallback() {
        let response = test_app()
            .oneshot(
                Request::get("/api/weilliptic/status")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body");
        let body: serde_json::Value = serde_json::from_slice(&body).expect("JSON response");
        assert_eq!(body["sandbox_fallback"], false);
        assert_eq!(body["receipts"]["configured"], false);
        assert_eq!(body["receipts"]["live_verified"], false);
        assert_eq!(body["runtime"]["cerebrum"]["live_verified"], false);
        assert_eq!(
            body["runtime"]["handoff_protection"]["live_verified"],
            false
        );
        assert_eq!(body["runtime"]["tcrypt"]["live_verified"], false);
    }

    #[test]
    fn status_uses_the_receipt_provider_proof_state_for_the_combined_runtime() {
        let mut runtime = apta_weilliptic::WeillipticRuntime::unconfigured().status();
        runtime.cerebrum.state = apta_weilliptic::CapabilityState::Configured;
        runtime.cerebrum.live_verified = true;
        runtime.handoff_protection.state = apta_weilliptic::CapabilityState::Configured;
        runtime.handoff_protection.live_verified = true;
        let receipts = apta_weilliptic::ReceiptProviderStatus {
            configured: true,
            live_verified: true,
            provider: "test-weilliptic",
            sdk_method: "test-audit",
            wallet_address: Some("test-wallet".into()),
            startup_error: None,
        };

        let synchronized = super::synchronized_weilliptic_status(runtime, &receipts);

        assert!(synchronized.receipts.live_verified);
        assert_eq!(
            synchronized.mode,
            apta_weilliptic::IntegrationMode::AllLiveVerified
        );
    }

    #[test]
    fn status_preserves_live_auditor_receipts_from_the_runtime() {
        let mut runtime = apta_weilliptic::WeillipticRuntime::unconfigured().status();
        runtime.receipts.state = apta_weilliptic::CapabilityState::Configured;
        runtime.receipts.live_verified = true;
        let receipts = apta_weilliptic::ReceiptProviderStatus {
            configured: false,
            live_verified: false,
            provider: "test-weilliptic",
            sdk_method: "test-audit",
            wallet_address: None,
            startup_error: None,
        };

        let synchronized = super::synchronized_weilliptic_status(runtime, &receipts);

        assert!(synchronized.receipts.live_verified);
        assert!(matches!(
            synchronized.receipts.state,
            apta_weilliptic::CapabilityState::Configured
        ));
    }

    #[test]
    fn mortgage_flow_ids_are_unique_and_fit_the_registry_key_limit() {
        let first = super::new_mortgage_flow_id("app_demo_001");
        let second = super::new_mortgage_flow_id("app_demo_001");

        assert_ne!(first, second);
        assert!(first.contains("app_demo_001"));
        assert!(first.len() <= 128);
        assert!(
            first
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        );
    }

    #[tokio::test]
    async fn operational_api_enforces_identity_roles_and_live_persistence_boundary() {
        let app = test_app();
        let missing_identity = app
            .clone()
            .oneshot(
                Request::get("/api/operations/queues?queue=all&page=1&page_size=20")
                    .body(Body::empty())
                    .expect("queue request"),
            )
            .await
            .expect("missing identity response");
        assert_eq!(missing_identity.status(), StatusCode::UNAUTHORIZED);

        let queue = app
            .clone()
            .oneshot(
                Request::get("/api/operations/queues?queue=all&page=1&page_size=20")
                    .header("x-apta-principal-id", "maya_chen")
                    .body(Body::empty())
                    .expect("authorized queue request"),
            )
            .await
            .expect("queue response");
        assert_eq!(queue.status(), StatusCode::OK);
        let queue: serde_json::Value = serde_json::from_slice(
            &to_bytes(queue.into_body(), usize::MAX)
                .await
                .expect("queue body"),
        )
        .expect("queue JSON");
        assert_eq!(queue["actor"]["principal_id"], "maya_chen");
        assert_eq!(queue["actor"]["can_start_workflow"], true);
        assert_eq!(queue["actor"]["can_determine"], false);
        assert_eq!(queue["synthetic_data"], true);

        let forbidden_compliance = app
            .clone()
            .oneshot(
                Request::get("/api/operations/applications/app_demo_001/compliance")
                    .header("x-apta-principal-id", "maya_chen")
                    .body(Body::empty())
                    .expect("forbidden compliance request"),
            )
            .await
            .expect("forbidden compliance response");
        assert_eq!(forbidden_compliance.status(), StatusCode::FORBIDDEN);

        let compliance = app
            .clone()
            .oneshot(
                Request::get("/api/operations/applications/app_demo_001/compliance")
                    .header("x-apta-principal-id", "ada_brooks")
                    .body(Body::empty())
                    .expect("compliance request"),
            )
            .await
            .expect("compliance response");
        assert_eq!(compliance.status(), StatusCode::OK);

        let memory_processing_boundary = app
            .oneshot(
                Request::post("/api/operations/applications/app_demo_001/process")
                    .header("x-apta-principal-id", "maya_chen")
                    .body(Body::empty())
                    .expect("processing request"),
            )
            .await
            .expect("processing response");
        assert_eq!(memory_processing_boundary.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn agent_communication_ledger_is_sourced_from_repository_records() {
        let response = test_app()
            .oneshot(
                Request::get("/api/applications/app_demo_001/agent-communications")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        let ledger: serde_json::Value = serde_json::from_slice(&body).expect("ledger json");
        assert_eq!(ledger["execution_mode"], "conventional");
        assert_eq!(ledger["source"]["projection"], "memory_demo_projection");
        assert_eq!(ledger["communications"].as_array().map(Vec::len), Some(4));
        assert_eq!(
            ledger["communications"][0]["payload"]["protection_provider"],
            "none"
        );
        assert!(ledger["communications"][0]["evidence"]["external_receipt_id"].is_null());
    }

    #[tokio::test]
    async fn communication_proof_fails_closed_when_weilliptic_is_not_configured() {
        let response = test_app()
            .oneshot(
                Request::post("/api/applications/app_demo_001/agent-communications")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        let error: serde_json::Value = serde_json::from_slice(&body).expect("error json");
        assert_eq!(error["error"]["code"], "weilliptic_not_configured");
    }

    #[tokio::test]
    async fn unknown_case_is_not_found() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let response = super::app(engine, "test-memory")
            .oneshot(
                Request::get("/api/applications/missing")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn workflow_run_returns_a_verified_mock_receipt() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let response = super::app(engine, "test-memory")
            .oneshot(
                Request::post("/api/applications/app_demo_001/run")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body");
        let body: serde_json::Value = serde_json::from_slice(&body).expect("JSON response");
        assert_eq!(body["receipt"]["status"], "issued");
        assert_eq!(body["receipt"]["provider"], "mock-local");
        assert_eq!(body["receipt"]["verification"]["verified"], true);
        assert_eq!(
            body["receipt"]["receipt"]["signature"]["algorithm"],
            "mock_sha256_not_a_signature"
        );
    }

    #[tokio::test]
    async fn submission_endpoint_requires_server_resolved_identity() {
        let response = test_app()
            .oneshot(
                Request::get("/api/applications/app_submit_001/submission")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        let response = test_app()
            .oneshot(submission_request("unauthorized-api", 1, "stranger", true))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn submission_endpoint_validates_attestation_and_optimistic_version() {
        let response = test_app()
            .oneshot(submission_request(
                "missing-attestation-api",
                1,
                "borrower_app_submit_001",
                false,
            ))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let response = test_app()
            .oneshot(submission_request(
                "stale-version-api",
                99,
                "borrower_app_submit_001",
                true,
            ))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn submission_endpoint_returns_receipt_and_exact_duplicate() {
        let app = test_app();
        let first = app
            .clone()
            .oneshot(submission_request(
                "successful-api-submit",
                1,
                "borrower_app_submit_001",
                true,
            ))
            .await
            .expect("response");
        assert_eq!(first.status(), StatusCode::OK);
        let first: serde_json::Value = serde_json::from_slice(
            &to_bytes(first.into_body(), usize::MAX)
                .await
                .expect("response body"),
        )
        .expect("JSON response");
        assert_eq!(first["receipt"]["status"], "issued");
        assert_eq!(first["outbox_status"], "pending");
        assert_eq!(first["event_type"], "mortgage.application.submitted.v1");
        assert_eq!(first["idempotent_replay"], false);

        let duplicate = app
            .oneshot(submission_request(
                "successful-api-submit",
                1,
                "borrower_app_submit_001",
                true,
            ))
            .await
            .expect("response");
        assert_eq!(duplicate.status(), StatusCode::OK);
        let duplicate: serde_json::Value = serde_json::from_slice(
            &to_bytes(duplicate.into_body(), usize::MAX)
                .await
                .expect("response body"),
        )
        .expect("JSON response");
        assert_eq!(duplicate["submission_id"], first["submission_id"]);
        assert_eq!(duplicate["idempotent_replay"], true);
    }

    #[tokio::test]
    async fn live_underwriting_api_enforces_agent_and_human_authority_layers() {
        let app = test_app();
        let evaluation = app
            .clone()
            .oneshot(underwriting_request("maya_chen", "api-uw-1", 2))
            .await
            .expect("evaluation response");
        assert_eq!(evaluation.status(), StatusCode::OK);
        let evaluation: serde_json::Value = serde_json::from_slice(
            &to_bytes(evaluation.into_body(), usize::MAX)
                .await
                .expect("evaluation body"),
        )
        .expect("evaluation JSON");
        assert_eq!(
            evaluation["agent_recommendation"]["recommended_outcome"],
            "approve_with_conditions"
        );
        assert_eq!(
            evaluation["agent_recommendation"]["human_review_required"],
            true
        );
        assert_eq!(evaluation["receipt"]["status"], "issued");

        let forbidden = app
            .clone()
            .oneshot(determination_request("decision_agent", "api-det-agent", 3))
            .await
            .expect("forbidden response");
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

        let decision = app
            .clone()
            .oneshot(determination_request("robert_ellis", "api-det-1", 3))
            .await
            .expect("decision response");
        assert_eq!(decision.status(), StatusCode::OK);
        let decision: serde_json::Value = serde_json::from_slice(
            &to_bytes(decision.into_body(), usize::MAX)
                .await
                .expect("decision body"),
        )
        .expect("decision JSON");
        assert_eq!(decision["outcome"], "approve_with_conditions");
        assert_eq!(decision["authority"]["principal"]["id"], "robert_ellis");
        assert_eq!(decision["receipt"]["failure_policy"], "fail_closed");
        assert_eq!(decision["receipt"]["verification"]["verified"], true);

        let workspace = app
            .oneshot(
                Request::get("/api/applications/app_submit_001/underwriting")
                    .header("x-apta-principal-id", "robert_ellis")
                    .body(Body::empty())
                    .expect("workspace request"),
            )
            .await
            .expect("workspace response");
        assert_eq!(workspace.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn evidence_graph_api_verifies_challenges_and_discloses_without_raw_pii() {
        let app = test_app();
        assert_eq!(
            app.clone()
                .oneshot(underwriting_request("maya_chen", "graph-api-uw", 2))
                .await
                .expect("evaluation")
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(determination_request("robert_ellis", "graph-api-det", 3))
                .await
                .expect("determination")
                .status(),
            StatusCode::OK
        );

        let forbidden = app
            .clone()
            .oneshot(
                Request::get("/api/applications/app_submit_001/evidence-graph")
                    .header("x-apta-principal-id", "maya_chen")
                    .body(Body::empty())
                    .expect("forbidden graph"),
            )
            .await
            .expect("forbidden response");
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

        let verified = app
            .clone()
            .oneshot(
                Request::post("/api/applications/app_submit_001/evidence-graph/verify")
                    .header("x-apta-principal-id", "robert_ellis")
                    .body(Body::empty())
                    .expect("verify graph"),
            )
            .await
            .expect("verify response");
        assert_eq!(verified.status(), StatusCode::OK);
        let verified_bytes = to_bytes(verified.into_body(), usize::MAX)
            .await
            .expect("verified graph body");
        let graph: serde_json::Value = serde_json::from_slice(&verified_bytes).expect("graph JSON");
        assert_eq!(graph["status"], "verified");
        let encoded = String::from_utf8(verified_bytes.to_vec()).expect("UTF-8");
        assert!(!encoded.contains("Maya Thompson"));
        assert!(!encoded.contains("4107"));

        let challenged = app
            .clone()
            .oneshot(
                Request::post("/api/applications/app_submit_001/evidence-graph/challenge")
                    .header("content-type", "application/json")
                    .header("x-apta-principal-id", "robert_ellis")
                    .body(Body::from(r#"{"mode":"tampered_copy"}"#))
                    .expect("challenge graph"),
            )
            .await
            .expect("challenge response");
        assert_eq!(challenged.status(), StatusCode::OK);
        let challenged: serde_json::Value = serde_json::from_slice(
            &to_bytes(challenged.into_body(), usize::MAX)
                .await
                .expect("challenge body"),
        )
        .expect("challenge JSON");
        assert_eq!(challenged["status"], "tamper_detected");

        let selected = graph["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .filter(|node| {
                matches!(
                    node["kind"].as_str(),
                    Some("human_determination" | "receipt")
                )
            })
            .filter_map(|node| node["node_id"].as_str())
            .collect::<Vec<_>>();
        let disclosure = app
            .oneshot(
                Request::post("/api/applications/app_submit_001/evidence-graph/disclosures")
                    .header("content-type", "application/json")
                    .header("x-apta-principal-id", "robert_ellis")
                    .body(Body::from(
                        serde_json::json!({
                            "purpose": "Regulator decision review",
                            "recipient": "OCC review team",
                            "requested_node_ids": selected,
                        })
                        .to_string(),
                    ))
                    .expect("disclosure request"),
            )
            .await
            .expect("disclosure response");
        assert_eq!(disclosure.status(), StatusCode::OK);
    }
}
