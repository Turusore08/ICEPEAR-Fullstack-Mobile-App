use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use shared::{error_codes, ApiErrorEnvelope};

use super::token::extract_bearer_token;
use super::AuthState;

/// Builds a standardized JSON error response wrapped in [`ApiErrorEnvelope`].
pub fn api_error_response(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
) -> Response {
    (status, Json(ApiErrorEnvelope::new(code, message))).into_response()
}

/// Axum middleware that requires a valid `Authorization: Bearer <token>` header.
///
/// Rejects missing, malformed, tampered, or expired tokens with HTTP `401 Unauthorized`
/// formatted as [`ApiErrorEnvelope`].
pub async fn require_bearer_auth(
    State(auth): State<AuthState>,
    mut req: Request,
    next: Next,
) -> Response {
    let Some(raw_header) = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|val| val.to_str().ok())
    else {
        return api_error_response(
            StatusCode::UNAUTHORIZED,
            error_codes::UNAUTHORIZED,
            "Missing Authorization Bearer token",
        );
    };

    let Some(token) = extract_bearer_token(raw_header) else {
        return api_error_response(
            StatusCode::UNAUTHORIZED,
            error_codes::UNAUTHORIZED,
            "Authorization header must use Bearer <token> format",
        );
    };

    match auth.tokens.verify(token) {
        Ok(claims) => {
            req.extensions_mut().insert(claims);
            next.run(req).await
        }
        Err(err) => api_error_response(
            StatusCode::UNAUTHORIZED,
            error_codes::UNAUTHORIZED,
            format!("Invalid or expired authentication token: {err}"),
        ),
    }
}
