use std::{convert::Infallible, sync::Arc, time::Duration};

use apta_domain::ApprovalCommand;
use apta_orchestrator::{LoanEngine, OrchestratorError};
use apta_storage::{DynCaseRepository, MemoryCaseRepository, PostgresCaseRepository};
use async_stream::stream;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response, sse::Event, sse::KeepAlive, sse::Sse},
    routing::{get, post},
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
            | OrchestratorError::ApprovalNotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            OrchestratorError::VersionConflict { .. }
            | OrchestratorError::ApprovalAlreadyDecided(_) => {
                (StatusCode::CONFLICT, "version_conflict")
            }
            OrchestratorError::UnauthorizedRole | OrchestratorError::SeparationOfDuties => {
                (StatusCode::FORBIDDEN, "approval_forbidden")
            }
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

    #[tokio::test]
    async fn health_and_portfolio_are_available() {
        let engine = Arc::new(LoanEngine::new(Arc::new(MemoryCaseRepository::seeded())));
        let app = super::app(engine, "test-memory");
        for path in [
            "/api/health",
            "/api/portfolio",
            "/api/applications/app_demo_001",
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
}
