use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use shared::{error_codes, AuthResponse, LoginRequest};

use crate::auth::{api_error_response, require_bearer_auth, AuthState, AuthenticatedUser};
use crate::db::verify_password;

/// Mounts the single-user authentication endpoints (`POST /api/v1/auth/login` and
/// Bearer-protected `GET /api/v1/auth/me`).
pub fn auth_router(auth_state: AuthState) -> Router {
    let protected = Router::new()
        .route("/api/v1/auth/me", get(me_handler))
        .route_layer(middleware::from_fn_with_state(
            auth_state.clone(),
            require_bearer_auth,
        ))
        .with_state(auth_state.clone());

    Router::new()
        .route("/api/v1/auth/login", post(login_handler))
        .with_state(auth_state)
        .merge(protected)
}

async fn login_handler(
    State(auth): State<AuthState>,
    Json(payload): Json<LoginRequest>,
) -> Response {
    let normalized_email = payload.email.trim().to_lowercase();
    if normalized_email.is_empty() || payload.password.is_empty() {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Email and password are required",
        );
    }

    let user = match auth.store.find_user_by_email(&normalized_email).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            return api_error_response(
                StatusCode::UNAUTHORIZED,
                error_codes::UNAUTHORIZED,
                "Invalid email or password",
            );
        }
        Err(_) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                "Failed to query owner credentials",
            );
        }
    };

    if !verify_password(&payload.password, &user.password_hash) {
        return api_error_response(
            StatusCode::UNAUTHORIZED,
            error_codes::UNAUTHORIZED,
            "Invalid email or password",
        );
    }

    let profile = match auth.store.load_user_profile(user.id).await {
        Ok(Some(profile)) => profile,
        Ok(None) => {
            return api_error_response(
                StatusCode::UNAUTHORIZED,
                error_codes::UNAUTHORIZED,
                "Owner account not found",
            );
        }
        Err(_) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                "Failed to load owner profile",
            );
        }
    };

    let (access_token, expires_in) = match auth.tokens.issue(user.id, &user.email) {
        Ok(issued) => issued,
        Err(_) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                "Failed to issue access token",
            );
        }
    };

    (
        StatusCode::OK,
        Json(AuthResponse {
            access_token,
            token_type: "Bearer".to_string(),
            expires_in,
            user: profile,
        }),
    )
        .into_response()
}

async fn me_handler(
    State(auth): State<AuthState>,
    Extension(claims): Extension<AuthenticatedUser>,
) -> Response {
    match auth.store.load_user_profile(claims.user_id).await {
        Ok(Some(profile)) => (StatusCode::OK, Json(profile)).into_response(),
        Ok(None) => api_error_response(
            StatusCode::UNAUTHORIZED,
            error_codes::UNAUTHORIZED,
            "Authenticated owner profile no longer exists",
        ),
        Err(_) => api_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            error_codes::INTERNAL_ERROR,
            "Failed to load owner profile",
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::{to_bytes, Body};
    use axum::http::{header, Method, Request};
    use shared::{ApiErrorEnvelope, UserProfile, UserProgressSummary};
    use tower::ServiceExt;
    use uuid::Uuid;

    use super::*;
    use crate::auth::{AuthStore, AuthUserRow, BoxFuture, TokenService};
    use crate::db::hash_password;

    struct InMemoryAuthStore {
        user: AuthUserRow,
        progress: UserProgressSummary,
    }

    impl AuthStore for InMemoryAuthStore {
        fn find_user_by_email<'a>(
            &'a self,
            email: &'a str,
        ) -> BoxFuture<'a, Result<Option<AuthUserRow>, String>> {
            let found = if self.user.email == email {
                Some(self.user.clone())
            } else {
                None
            };
            Box::pin(async move { Ok(found) })
        }

        fn load_user_profile<'a>(
            &'a self,
            user_id: Uuid,
        ) -> BoxFuture<'a, Result<Option<UserProfile>, String>> {
            let found = if self.user.id == user_id {
                Some(UserProfile {
                    id: self.user.id,
                    name: self.user.name.clone(),
                    email: self.user.email.clone(),
                    target_band: self.user.target_band,
                    progress: self.progress.clone(),
                })
            } else {
                None
            };
            Box::pin(async move { Ok(found) })
        }
    }

    fn test_router() -> Router {
        let user_id = Uuid::new_v4();
        let store = InMemoryAuthStore {
            user: AuthUserRow {
                id: user_id,
                name: "Owner".to_string(),
                email: "owner@icepear.local".to_string(),
                password_hash: hash_password("icepear-secret").expect("hash should work"),
                target_band: 8.0,
            },
            progress: UserProgressSummary {
                total_attempts: 6,
                completed_attempts: 5,
                writing_submissions: 3,
                average_listening_band: Some(8.0),
                average_reading_band: Some(7.5),
                average_writing_band: Some(7.0),
            },
        };
        let state = AuthState::new(Arc::new(store), Arc::new(TokenService::ephemeral(3600)));
        auth_router(state)
    }

    #[tokio::test]
    async fn login_succeeds_and_issued_bearer_token_unlocks_me_endpoint() {
        let app = test_router();

        let login_body = serde_json::to_string(&LoginRequest {
            email: "Owner@Icepear.Local".to_string(),
            password: "icepear-secret".to_string(),
        })
        .expect("serialize login");

        let login_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(login_body))
                    .expect("login request"),
            )
            .await
            .expect("login response");
        assert_eq!(login_res.status(), StatusCode::OK);

        let bytes = to_bytes(login_res.into_body(), 1024 * 64)
            .await
            .expect("body bytes");
        let auth: AuthResponse = serde_json::from_slice(&bytes).expect("auth json");
        assert_eq!(auth.token_type, "Bearer");
        assert_eq!(auth.user.email, "owner@icepear.local");
        assert_eq!(auth.user.target_band, 8.0);
        assert_eq!(auth.user.progress.completed_attempts, 5);

        let me_res = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/auth/me")
                    .header(header::AUTHORIZATION, format!("Bearer {}", auth.access_token))
                    .body(Body::empty())
                    .expect("me request"),
            )
            .await
            .expect("me response");
        assert_eq!(me_res.status(), StatusCode::OK);

        let me_bytes = to_bytes(me_res.into_body(), 1024 * 64)
            .await
            .expect("me bytes");
        let profile: UserProfile = serde_json::from_slice(&me_bytes).expect("profile json");
        assert_eq!(profile, auth.user);
    }

    #[tokio::test]
    async fn rejects_bad_credentials_and_missing_or_invalid_bearer_tokens_with_envelope() {
        let app = test_router();

        // 1. Wrong password -> 401 ApiErrorEnvelope.
        let wrong_pass_body = serde_json::to_string(&LoginRequest {
            email: "owner@icepear.local".to_string(),
            password: "wrong-password".to_string(),
        })
        .expect("serialize");
        let bad_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(wrong_pass_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);
        let env_bad_login: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(bad_login.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error envelope");
        assert_eq!(env_bad_login.error.code, error_codes::UNAUTHORIZED);

        // 2. Empty fields -> 400 ApiErrorEnvelope.
        let empty_body = serde_json::to_string(&LoginRequest {
            email: "   ".to_string(),
            password: "".to_string(),
        })
        .expect("serialize");
        let validation_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(empty_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(validation_res.status(), StatusCode::BAD_REQUEST);
        let env_validation: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(validation_res.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error envelope");
        assert_eq!(env_validation.error.code, error_codes::VALIDATION_ERROR);

        // 3. Missing Authorization header on /api/v1/auth/me -> 401 ApiErrorEnvelope.
        let missing_auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/auth/me")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(missing_auth.status(), StatusCode::UNAUTHORIZED);
        let env_missing: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(missing_auth.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error envelope");
        assert_eq!(env_missing.error.code, error_codes::UNAUTHORIZED);

        // 4. Invalid Bearer token on /api/v1/auth/me -> 401 ApiErrorEnvelope.
        let invalid_token = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/auth/me")
                    .header(header::AUTHORIZATION, "Bearer icepear.fake.sig")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(invalid_token.status(), StatusCode::UNAUTHORIZED);
        let env_invalid: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(invalid_token.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error envelope");
        assert_eq!(env_invalid.error.code, error_codes::UNAUTHORIZED);
    }
}
