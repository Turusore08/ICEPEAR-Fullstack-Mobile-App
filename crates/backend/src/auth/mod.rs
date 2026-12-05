pub mod middleware;
pub mod token;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use shared::{UserProfile, UserProgressSummary};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub use middleware::{api_error_response, require_bearer_auth};
pub use token::{TokenError, TokenService, DEFAULT_TOKEN_TTL_SECS};

/// Boxed async future alias used by the object-safe [`AuthStore`] trait.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Authenticated single-user claims inserted into Axum request extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub email: String,
}

/// Stored owner credentials row loaded for Argon2 verification during login.
#[derive(Debug, Clone)]
pub struct AuthUserRow {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub password_hash: String,
    pub target_band: f32,
}

/// Persistence abstraction for single-user authentication and profile progress aggregation.
pub trait AuthStore: Send + Sync {
    fn find_user_by_email<'a>(&'a self, email: &'a str) -> BoxFuture<'a, Result<Option<AuthUserRow>, String>>;
    fn load_user_profile<'a>(&'a self, user_id: Uuid) -> BoxFuture<'a, Result<Option<UserProfile>, String>>;
}

/// Shared Axum state for auth handlers and Bearer middleware.
#[derive(Clone)]
pub struct AuthState {
    pub store: Arc<dyn AuthStore>,
    pub tokens: Arc<TokenService>,
}

impl AuthState {
    pub fn new(store: Arc<dyn AuthStore>, tokens: Arc<TokenService>) -> Self {
        Self { store, tokens }
    }

    pub fn from_pg_pool(pool: PgPool, tokens: TokenService) -> Self {
        Self {
            store: Arc::new(PgAuthStore::new(pool)),
            tokens: Arc::new(tokens),
        }
    }
}

/// PostgreSQL implementation of [`AuthStore`].
#[derive(Clone)]
pub struct PgAuthStore {
    pool: PgPool,
}

impl PgAuthStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl AuthStore for PgAuthStore {
    fn find_user_by_email<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<Option<AuthUserRow>, String>> {
        Box::pin(async move {
            let row = sqlx::query(
                r#"
                SELECT id, name, email, password_hash, target_band::real AS target_band
                FROM users
                WHERE email = $1
                "#,
            )
            .bind(email)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            match row {
                Some(r) => Ok(Some(AuthUserRow {
                    id: r.try_get("id").map_err(|e| e.to_string())?,
                    name: r.try_get("name").map_err(|e| e.to_string())?,
                    email: r.try_get("email").map_err(|e| e.to_string())?,
                    password_hash: r.try_get("password_hash").map_err(|e| e.to_string())?,
                    target_band: r.try_get("target_band").map_err(|e| e.to_string())?,
                })),
                None => Ok(None),
            }
        })
    }

    fn load_user_profile<'a>(
        &'a self,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<UserProfile>, String>> {
        Box::pin(async move {
            let user_row = sqlx::query(
                r#"
                SELECT id, name, email, target_band::real AS target_band
                FROM users
                WHERE id = $1
                "#,
            )
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            let Some(u) = user_row else {
                return Ok(None);
            };

            let attempts_row = sqlx::query(
                r#"
                SELECT
                    COUNT(*)::int AS total_attempts,
                    COUNT(*) FILTER (WHERE status = 'completed')::int AS completed_attempts,
                    AVG(band_score) FILTER (
                        WHERE domain = 'LISTENING' AND status = 'completed'
                    )::real AS avg_listening,
                    AVG(band_score) FILTER (
                        WHERE domain = 'READING' AND status = 'completed'
                    )::real AS avg_reading
                FROM attempts
                WHERE user_id = $1
                "#,
            )
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            let writing_row = sqlx::query(
                r#"
                SELECT
                    COUNT(*)::int AS writing_submissions,
                    AVG(overall_band) FILTER (
                        WHERE status = 'completed'
                    )::real AS avg_writing
                FROM writing_submissions
                WHERE user_id = $1
                "#,
            )
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            let total_attempts: i32 = attempts_row
                .try_get("total_attempts")
                .map_err(|e| e.to_string())?;
            let completed_attempts: i32 = attempts_row
                .try_get("completed_attempts")
                .map_err(|e| e.to_string())?;
            let writing_submissions: i32 = writing_row
                .try_get("writing_submissions")
                .map_err(|e| e.to_string())?;

            Ok(Some(UserProfile {
                id: u.try_get("id").map_err(|e| e.to_string())?,
                name: u.try_get("name").map_err(|e| e.to_string())?,
                email: u.try_get("email").map_err(|e| e.to_string())?,
                target_band: u.try_get("target_band").map_err(|e| e.to_string())?,
                progress: UserProgressSummary {
                    total_attempts: total_attempts.max(0) as u32,
                    completed_attempts: completed_attempts.max(0) as u32,
                    writing_submissions: writing_submissions.max(0) as u32,
                    average_listening_band: attempts_row
                        .try_get("avg_listening")
                        .map_err(|e| e.to_string())?,
                    average_reading_band: attempts_row
                        .try_get("avg_reading")
                        .map_err(|e| e.to_string())?,
                    average_writing_band: writing_row
                        .try_get("avg_writing")
                        .map_err(|e| e.to_string())?,
                },
            }))
        })
    }
}
