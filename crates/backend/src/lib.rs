pub mod config;
pub mod db;

use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

/// Builds the core Laravel-for-Rust Axum router with service health diagnostics.
pub fn build_core_router() -> Router {
    Router::new().route("/health", get(health_handler))
}

async fn health_handler() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "icepear-backend"
    }))
}
