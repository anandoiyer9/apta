use std::{convert::Infallible, sync::Arc, time::Duration};

use async_stream::stream;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response, sse::Event, sse::KeepAlive, sse::Sse},
    routing::{get, post},
};
use rina_domain::ApprovalCommand;
use rina_orchestrator::{LoanEngine, OrchestratorError};
use rina_storage::{DynCaseRepository, MemoryCaseRepository, PostgresCaseRepository};
use rina_weilliptic::{
    ReceiptInput, SandboxWeillipticClient, WeillipticAuditClient, WeillipticError,
    integration_status,
};
use serde::Serialize;
use serde_json::{Value, json};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
struct AppState {
    engine: Arc<LoanEngine>,
    persistence_mode: &'static str,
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
            "/api/applications/{id}/receipt-comparison",
            get(receipt_comparison),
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

async fn weilliptic_status() -> Json<Value> {
    Json(json!(integration_status()))
}

async fn receipt_comparison(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let application = state.engine.application(&id).await?;
    let client = SandboxWeillipticClient::default();
    let mut timeline = application.timeline.clone();
    timeline.sort_by_key(|event| event.sequence);
    let mut previous_commitment = None;
    let mut receipts = Vec::with_capacity(timeline.len());

    for event in &timeline {
        let receipt = client
            .audit(
                ReceiptInput {
                    application_id: application.summary.id.0.clone(),
                    loan_number: application.summary.loan_number.clone(),
                    sequence: event.sequence,
                    event_kind: event.kind.clone(),
                    actor: event.actor.clone(),
                    workflow_version: application.versions.workflow.clone(),
                    policy_version: application.versions.policy.clone(),
                    evidence_manifest_sha256: application
                        .versions
                        .evidence_manifest_sha256_short
                        .clone(),
                    safe_payload: json!({
                        "title": event.title,
                        "safe_detail": event.safe_detail,
                        "evidence_ids": event.evidence_ids,
                        "status": event.status,
                    }),
                    restricted_payload: json!({
                        "decision_version": application.decision.decision_version,
                        "aus_data_snapshot": application.aus.data_snapshot,
                        "approval_ids": application.approvals.iter().map(|approval| &approval.id).collect::<Vec<_>>(),
                        "evidence_manifest": application.versions.evidence_manifest_sha256_short,
                    }),
                },
                previous_commitment.clone(),
            )
            .await?;
        previous_commitment = Some(receipt.content_commitment_sha256.clone());
        receipts.push(receipt);
    }

    Ok(Json(json!({
        "application_id": application.summary.id,
        "loan_number": application.summary.loan_number,
        "generated_from": "synthetic application timeline",
        "integration": integration_status(),
        "baseline": {
            "event_count": timeline.len(),
            "receipt_scheme": "application-local SHA-256 short commitments",
            "identity_proof": "service identity recorded in application audit log",
            "payload_protection": "restricted payload excluded from browser event",
            "durable_human_pause": "application approval record",
            "external_anchor": false,
        },
        "weilliptic": {
            "receipt_count": receipts.len(),
            "receipt_scheme": "Agent Trace content commitments with Ed25519 wallet signatures",
            "payload_protection": "authenticated TCrypt adapter envelope",
            "durable_human_pause": "Cerebrum StepAgent-compatible Pending context",
            "external_anchor": "ready_for_weil_chain",
            "receipts": receipts,
        },
    })))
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

impl From<WeillipticError> for ApiError {
    fn from(error: WeillipticError) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "weilliptic_receipt_error",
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
        body::{Body, to_bytes},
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
            "/api/applications/app_demo_001/receipt-comparison",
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
    async fn receipt_comparison_exposes_verified_chain_without_fake_anchor() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let response = super::app(engine, "test-memory")
            .oneshot(
                Request::get("/api/applications/app_demo_001/receipt-comparison")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 1_000_000)
            .await
            .expect("body");
        let payload: serde_json::Value = serde_json::from_slice(&body).expect("json");
        let receipts = payload["weilliptic"]["receipts"]
            .as_array()
            .expect("receipts");
        assert!(!receipts.is_empty());
        assert!(
            receipts
                .iter()
                .all(|receipt| receipt["verification"]["signature_valid"] == true)
        );
        assert!(
            receipts
                .iter()
                .all(|receipt| receipt["anchor"]["transaction_hash"].is_null())
        );
    }
}
