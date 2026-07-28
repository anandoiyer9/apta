use axum::{Json, Router, routing::get};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/platform", get(platform));
    let bind = std::env::var("APP_BIND").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let listener = TcpListener::bind(&bind).await?;
    tracing::info!(%bind, "Rina Nirnaya API listening");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "rina-api",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn platform() -> Json<Value> {
    Json(json!({
        "name": "Rina Nirnaya",
        "principle": "LLMs assist; deterministic controls and accountable humans decide",
        "pii_mode": "reference_only_in_agent_messages"
    }))
}
