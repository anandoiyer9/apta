use std::{collections::HashMap, convert::Infallible, sync::Arc, time::Duration};

use async_stream::stream;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response, sse::Event, sse::KeepAlive, sse::Sse},
    routing::{get, post},
};
use rina_domain::{ApplicationDetail, ApprovalCommand, WorkflowRunResult};
use rina_orchestrator::{LoanEngine, OrchestratorError};
use rina_storage::{DynCaseRepository, MemoryCaseRepository, PostgresCaseRepository};
use rina_weilliptic::{
    AuditSubmission, CerebrumTransition, HumanDecisionInput, IntegrationStatus, LiveError,
    MortgageFlowInput, WeillipticRuntime,
};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
struct AppState {
    engine: Arc<LoanEngine>,
    persistence_mode: &'static str,
    weilliptic: Arc<WeillipticRuntime>,
    proofs: Arc<RwLock<HashMap<String, LiveProofRun>>>,
}

pub async fn engine_from_environment()
-> Result<(Arc<LoanEngine>, &'static str), Box<dyn std::error::Error>> {
    let (repository, persistence_mode): (DynCaseRepository, &'static str) =
        match std::env::var("DATABASE_URL") {
            Ok(database_url) => (
                Arc::new(PostgresCaseRepository::connect(&database_url).await?),
                "postgresql",
            ),
            Err(_) => (Arc::new(MemoryCaseRepository::seeded()), "memory-demo"),
        };
    Ok((Arc::new(LoanEngine::new(repository)), persistence_mode))
}

pub fn app(engine: Arc<LoanEngine>, persistence_mode: &'static str) -> Router {
    let state = AppState {
        engine,
        persistence_mode,
        weilliptic: Arc::new(WeillipticRuntime::from_environment()),
        proofs: Arc::new(RwLock::new(HashMap::new())),
    };
    let cors = CorsLayer::new()
        .allow_origin(allowed_browser_origins())
        .allow_headers(tower_http::cors::Any)
        .allow_methods([Method::GET, Method::POST]);

    Router::new()
        .route("/api/health", get(health))
        .route("/api/platform", get(platform))
        .route("/api/portfolio", get(portfolio))
        .route("/api/applications/{id}", get(application))
        .route("/api/applications/{id}/run", post(run_workflow))
        .route("/api/applications/{id}/approvals", post(decide_approval))
        .route("/api/weilliptic/status", get(weilliptic_status))
        .route(
            "/api/applications/{id}/weilliptic/run",
            post(run_weilliptic_workflow),
        )
        .route(
            "/api/applications/{id}/weilliptic/approvals",
            post(decide_weilliptic_approval),
        )
        .route(
            "/api/applications/{id}/weilliptic/proof",
            get(weilliptic_proof),
        )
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
        "service": "rina-api",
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

async fn portfolio(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(state.engine.portfolio().await?)?))
}

async fn application(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(serde_json::to_value(
        state.engine.application(&id).await?,
    )?))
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

async fn weilliptic_status(State(state): State<AppState>) -> Json<IntegrationStatus> {
    Json(state.weilliptic.status())
}

#[derive(Clone, Debug, Serialize)]
struct LiveProofFailure {
    capability: &'static str,
    operation: String,
    message: String,
}

impl LiveProofFailure {
    fn new(capability: &'static str, operation: impl Into<String>, error: &LiveError) -> Self {
        Self {
            capability,
            operation: operation.into(),
            message: error.to_string(),
        }
    }

    fn not_configured(capability: &'static str, detail: impl Into<String>) -> Self {
        Self {
            capability,
            operation: "configuration".into(),
            message: detail.into(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
struct LiveProofRun {
    run_id: String,
    flow_id: String,
    application_ref: String,
    decision_version: u64,
    evidence_manifest_sha256: String,
    audit_submissions: Vec<AuditSubmission>,
    cerebrum_transitions: Vec<CerebrumTransition>,
    failures: Vec<LiveProofFailure>,
}

#[derive(Serialize)]
struct LiveWorkflowResponse {
    application: ApplicationDetail,
    emitted_events: u32,
    degraded_agents: Vec<rina_domain::AgentKind>,
    run_id: String,
    integration: IntegrationStatus,
    proof: LiveProofRun,
}

#[derive(Serialize)]
struct LiveApprovalResponse {
    application: ApplicationDetail,
    integration: IntegrationStatus,
    proof: LiveProofRun,
}

#[derive(Serialize)]
struct LiveProofResponse {
    integration: IntegrationStatus,
    proof: Option<LiveProofRun>,
}

async fn run_weilliptic_workflow(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<LiveWorkflowResponse>, ApiError> {
    let result = state.engine.run_workflow(&id).await?;
    let proof = collect_live_proof(&state, &result).await;
    state.proofs.write().await.insert(id, proof.clone());
    Ok(Json(LiveWorkflowResponse {
        application: result.application,
        emitted_events: result.emitted_events,
        degraded_agents: result.degraded_agents,
        run_id: result.run_id,
        integration: state.weilliptic.status(),
        proof,
    }))
}

async fn collect_live_proof(state: &AppState, result: &WorkflowRunResult) -> LiveProofRun {
    let application = &result.application;
    let application_ref = application.summary.id.0.clone();
    let decision_version = application.decision.decision_version;
    let evidence_manifest_sha256 = evidence_manifest_sha256(application);
    let flow_id = format!("{}-decision-v{}", result.run_id, decision_version);
    let mut proof = LiveProofRun {
        run_id: result.run_id.clone(),
        flow_id: flow_id.clone(),
        application_ref: application_ref.clone(),
        decision_version,
        evidence_manifest_sha256: evidence_manifest_sha256.clone(),
        audit_submissions: Vec::new(),
        cerebrum_transitions: Vec::new(),
        failures: Vec::new(),
    };
    let integration = state.weilliptic.status();
    let event_start = application
        .timeline
        .len()
        .saturating_sub(result.emitted_events as usize);

    if matches!(
        integration.receipts.state,
        rina_weilliptic::CapabilityState::Configured
    ) {
        for event in &application.timeline[event_start..] {
            match state
                .weilliptic
                .audit_event(
                    &application_ref,
                    &application.versions.workflow,
                    &application.versions.policy,
                    &evidence_manifest_sha256,
                    event,
                )
                .await
            {
                Ok(submission) => proof.audit_submissions.push(submission),
                Err(error) => proof.failures.push(LiveProofFailure::new(
                    "receipts",
                    format!("audit event {}", event.sequence),
                    &error,
                )),
            }
        }
    } else {
        proof.failures.push(LiveProofFailure::not_configured(
            "receipts",
            integration.receipts.detail.clone(),
        ));
    }

    let approval_request_ref = application
        .approvals
        .iter()
        .rev()
        .find(|approval| {
            approval.decision_version == decision_version
                && matches!(approval.status, rina_domain::ApprovalStatus::Pending)
        })
        .map(|approval| approval.id.clone())
        .unwrap_or_else(|| format!("approval-missing-v{decision_version}"));
    if matches!(
        integration.cerebrum.state,
        rina_weilliptic::CapabilityState::Configured
    ) {
        match state
            .weilliptic
            .start_mortgage_flow(MortgageFlowInput {
                flow_id: flow_id.clone(),
                application_ref,
                decision_version,
                workflow_version: application.versions.workflow.clone(),
                policy_version: application.versions.policy.clone(),
                evidence_manifest_sha256: evidence_manifest_sha256.clone(),
                approval_request_ref,
            })
            .await
        {
            Ok(transition) => proof.cerebrum_transitions.push(transition),
            Err(error) => {
                proof
                    .failures
                    .push(LiveProofFailure::new("cerebrum", "StepAgent run", &error))
            }
        }
    } else {
        proof.failures.push(LiveProofFailure::not_configured(
            "cerebrum",
            integration.cerebrum.detail,
        ));
    }
    proof
}

async fn decide_weilliptic_approval(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(command): Json<ApprovalCommand>,
) -> Result<Json<LiveApprovalResponse>, ApiError> {
    let human_decision = HumanDecisionInput {
        approval_request_ref: command.approval_id.clone(),
        decision: serde_json::to_value(&command.action)?
            .as_str()
            .unwrap_or("unknown")
            .into(),
        reviewer_ref: command.reviewer_id.clone(),
        reviewer_role: serde_json::to_value(&command.reviewer_role)?
            .as_str()
            .unwrap_or("unknown")
            .into(),
        rationale_sha256: sha256_hex(command.comment.as_bytes()),
        decided_at: chrono::Utc::now().to_rfc3339(),
    };
    let application = state.engine.decide_approval(&id, command).await?;
    let mut proof = state
        .proofs
        .read()
        .await
        .get(&id)
        .cloned()
        .unwrap_or_else(|| empty_proof_for(&application));
    let integration = state.weilliptic.status();

    if matches!(
        integration.cerebrum.state,
        rina_weilliptic::CapabilityState::Configured
    ) {
        match state
            .weilliptic
            .attach_human_decision_and_resume(&proof.flow_id, &human_decision)
            .await
        {
            Ok(transition) => proof.cerebrum_transitions.push(transition),
            Err(error) => proof.failures.push(LiveProofFailure::new(
                "cerebrum",
                "attach_context + resume",
                &error,
            )),
        }
    }

    if matches!(
        integration.receipts.state,
        rina_weilliptic::CapabilityState::Configured
    ) && let Some(event) = application.timeline.last()
    {
        match state
            .weilliptic
            .audit_event(
                &application.summary.id.0,
                &application.versions.workflow,
                &application.versions.policy,
                &proof.evidence_manifest_sha256,
                event,
            )
            .await
        {
            Ok(submission) => proof.audit_submissions.push(submission),
            Err(error) => proof.failures.push(LiveProofFailure::new(
                "receipts",
                format!("audit event {}", event.sequence),
                &error,
            )),
        }
    }
    state.proofs.write().await.insert(id, proof.clone());
    Ok(Json(LiveApprovalResponse {
        application,
        integration,
        proof,
    }))
}

async fn weilliptic_proof(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<LiveProofResponse> {
    Json(LiveProofResponse {
        integration: state.weilliptic.status(),
        proof: state.proofs.read().await.get(&id).cloned(),
    })
}

fn empty_proof_for(application: &ApplicationDetail) -> LiveProofRun {
    let decision_version = application.decision.decision_version;
    LiveProofRun {
        run_id: "approval-without-live-replay".into(),
        flow_id: format!("approval-without-live-replay-decision-v{decision_version}"),
        application_ref: application.summary.id.0.clone(),
        decision_version,
        evidence_manifest_sha256: evidence_manifest_sha256(application),
        audit_submissions: Vec::new(),
        cerebrum_transitions: Vec::new(),
        failures: vec![LiveProofFailure::not_configured(
            "cerebrum",
            "No live replay proof was found for this application; run the Weilliptic workflow first.",
        )],
    }
}

fn evidence_manifest_sha256(application: &ApplicationDetail) -> String {
    let bytes = serde_json::to_vec(&application.evidence).unwrap_or_default();
    sha256_hex(&bytes)
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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
            OrchestratorError::Storage(rina_storage::StorageError::NotFound(_))
            | OrchestratorError::ApprovalNotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            OrchestratorError::VersionConflict { .. }
            | OrchestratorError::ApprovalAlreadyDecided(_) => {
                (StatusCode::CONFLICT, "version_conflict")
            }
            OrchestratorError::UnauthorizedRole | OrchestratorError::SeparationOfDuties => {
                (StatusCode::FORBIDDEN, "approval_forbidden")
            }
            OrchestratorError::Storage(_) | OrchestratorError::Agent(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        };
        Self {
            status,
            code,
            message: error.to_string(),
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

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use rina_orchestrator::LoanEngine;
    use rina_storage::MemoryCaseRepository;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_and_portfolio_are_available() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let app = super::app(engine, "test-memory");
        for path in [
            "/api/health",
            "/api/portfolio",
            "/api/applications/app_demo_001",
            "/api/weilliptic/status",
            "/api/applications/app_demo_001/weilliptic/proof",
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
    async fn live_status_never_advertises_a_sandbox_fallback() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let app = super::app(engine, "test-memory");
        let response = app
            .oneshot(
                Request::get("/api/weilliptic/status")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body");
        let status: serde_json::Value = serde_json::from_slice(&body).expect("status json");
        assert_eq!(status["sandbox_fallback"], false);
        assert_eq!(status["tcrypt"]["state"], "blocked");
        assert_eq!(
            status["tcrypt"]["implementation"],
            "No substitute implementation"
        );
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
}
