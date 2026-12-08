pub mod auth;
pub mod config;
pub mod db;
pub mod infra;
pub mod routes;
pub mod state;

use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::routes::{
    attempts_router, auth_router, media_router, suites_router, writing_router,
};
use crate::state::AppState;

/// Builds the core health-only Axum router.
pub fn build_core_router() -> Router {
    Router::new().route("/health", get(health_handler))
}

/// Builds the full ICEPEAR Axum application router from [`AppState`].
pub fn build_app_router(state: AppState) -> Router {
    build_core_router()
        .merge(auth_router(state.auth.clone()))
        .merge(suites_router(state.clone()))
        .merge(media_router(state.clone()))
        .merge(attempts_router(state.clone()))
        .merge(writing_router(state))
}

async fn health_handler() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "icepear-backend"
    }))
}
