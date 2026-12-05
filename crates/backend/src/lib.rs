pub mod auth;
pub mod config;
pub mod db;
pub mod routes;

use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::auth::AuthState;
use crate::routes::auth_router;

/// Builds the core health-only Axum router.
pub fn build_core_router() -> Router {
    Router::new().route("/health", get(health_handler))
}

/// Builds the full ICEPEAR Axum application router with health and auth routes.
pub fn build_app_router(auth_state: AuthState) -> Router {
    build_core_router().merge(auth_router(auth_state))
}

async fn health_handler() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "icepear-backend"
    }))
}
