use tokio::net::TcpListener;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use backend::auth::{AuthState, TokenService};
use backend::config::AppConfig;
use backend::db::{bootstrap_database, OwnerSeedOutcome};
use backend::build_app_router;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = match AppConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            error!("configuration error: {err}");
            std::process::exit(1);
        }
    };

    let (pool, seed_outcome) = match bootstrap_database(&config).await {
        Ok(res) => res,
        Err(err) => {
            error!("database bootstrap failed: {err}");
            std::process::exit(1);
        }
    };

    match seed_outcome {
        OwnerSeedOutcome::Created(owner) => {
            info!(email = %owner.email, "seeded single-user owner account");
        }
        OwnerSeedOutcome::AlreadyExists(owner) => {
            info!(email = %owner.email, "single-user owner account already seeded");
        }
    }

    let bind_addr = match config.bind_addr() {
        Ok(addr) => addr,
        Err(err) => {
            error!("invalid bind address: {err}");
            std::process::exit(1);
        }
    };

    let listener = match TcpListener::bind(bind_addr).await {
        Ok(l) => l,
        Err(err) => {
            error!(%bind_addr, "failed to bind TCP listener: {err}");
            std::process::exit(1);
        }
    };

    info!(%bind_addr, "ICEPEAR backend listening");
    let auth_state = AuthState::from_pg_pool(pool, TokenService::from_env_or_ephemeral());
    let app = build_app_router(auth_state);
    if let Err(err) = axum::serve(listener, app).await {
        error!("HTTP server exited with error: {err}");
        std::process::exit(1);
    }
}
