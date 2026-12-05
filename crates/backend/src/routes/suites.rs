use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use shared::{error_codes, BookSortOrder, Domain};

use crate::auth::{api_error_response, require_bearer_auth};
use crate::state::AppState;

/// Query parameters for `GET /api/v1/suites`.
#[derive(Debug, Default, Deserialize)]
pub struct SuiteListQuery {
    pub book: Option<u16>,
    pub domain: Option<String>,
    pub order: Option<String>,
}

/// Mounts the Bearer-protected Question Bank Catalog routes:
/// - `GET /api/v1/suites?book=&domain=&order=`
/// - `GET /api/v1/suites/{testKey}`
pub fn suites_router(state: AppState) -> Router {
    let auth_state = state.auth.clone();
    Router::new()
        .route("/api/v1/suites", get(list_suites_handler))
        .route("/api/v1/suites/{test_key}", get(get_public_suite_handler))
        .route_layer(middleware::from_fn_with_state(
            auth_state,
            require_bearer_auth,
        ))
        .with_state(state)
}

async fn list_suites_handler(
    State(state): State<AppState>,
    Query(query): Query<SuiteListQuery>,
) -> Response {
    let domain = match query.domain.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match parse_domain_param(raw) {
            Some(d) => Some(d),
            None => {
                return api_error_response(
                    StatusCode::BAD_REQUEST,
                    error_codes::VALIDATION_ERROR,
                    format!(
                        "Invalid domain '{raw}'. Expected LISTENING, READING, or WRITING."
                    ),
                );
            }
        },
        None => None,
    };

    let book_order = match query.order.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) if raw.eq_ignore_ascii_case("asc") => BookSortOrder::Ascending,
        Some(raw) if raw.eq_ignore_ascii_case("desc") => BookSortOrder::Descending,
        Some(raw) => {
            return api_error_response(
                StatusCode::BAD_REQUEST,
                error_codes::VALIDATION_ERROR,
                format!("Invalid order '{raw}'. Expected 'asc' or 'desc'."),
            );
        }
        None => BookSortOrder::Descending,
    };

    let summaries = state
        .question_bank
        .list_summaries(query.book, domain, book_order);
    (StatusCode::OK, Json(summaries)).into_response()
}

async fn get_public_suite_handler(
    State(state): State<AppState>,
    Path(test_key): Path<String>,
) -> Response {
    let key = test_key.trim();
    match state.question_bank.find_public_suite(key) {
        Some(public_suite) => (StatusCode::OK, Json(public_suite)).into_response(),
        None => api_error_response(
            StatusCode::NOT_FOUND,
            error_codes::NOT_FOUND,
            format!("Test suite '{key}' was not found"),
        ),
    }
}

fn parse_domain_param(raw: &str) -> Option<Domain> {
    if raw.eq_ignore_ascii_case("LISTENING") {
        Some(Domain::Listening)
    } else if raw.eq_ignore_ascii_case("READING") {
        Some(Domain::Reading)
    } else if raw.eq_ignore_ascii_case("WRITING") {
        Some(Domain::Writing)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use axum::body::{to_bytes, Body};
    use axum::http::{header, Method, Request};
    use shared::{
        ApiErrorEnvelope, PublicSuite, SuiteSummary, UserProfile, DEFAULT_DATASET_RELATIVE_PATH,
    };
    use tower::ServiceExt;
    use uuid::Uuid;

    use super::*;
    use crate::auth::{AuthState, AuthStore, AuthUserRow, BoxFuture, TokenService};
    use crate::state::QuestionBankCache;

    struct DummyAuthStore;
    impl AuthStore for DummyAuthStore {
        fn find_user_by_email<'a>(
            &'a self,
            _email: &'a str,
        ) -> BoxFuture<'a, Result<Option<AuthUserRow>, String>> {
            Box::pin(async { Ok(None) })
        }

        fn load_user_profile<'a>(
            &'a self,
            _user_id: Uuid,
        ) -> BoxFuture<'a, Result<Option<UserProfile>, String>> {
            Box::pin(async { Ok(None) })
        }
    }

    fn real_dataset_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(DEFAULT_DATASET_RELATIVE_PATH)
    }

    fn test_app_with_token() -> (Router, String) {
        let tokens = Arc::new(TokenService::ephemeral(3600));
        let (token, _) = tokens
            .issue(Uuid::new_v4(), "owner@icepear.local")
            .expect("issue token");
        let auth = AuthState::new(Arc::new(DummyAuthStore), tokens);
        let bank = Arc::new(
            QuestionBankCache::load_from_path(real_dataset_path())
                .expect("real question bank should load"),
        );
        let router = suites_router(AppState::new(auth, bank));
        (router, token)
    }

    #[tokio::test]
    async fn lists_all_48_suites_sorted_and_supports_book_domain_filters() {
        let (app, token) = test_app_with_token();

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/suites")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(res.status(), StatusCode::OK);

        let all: Vec<SuiteSummary> = serde_json::from_slice(
            &to_bytes(res.into_body(), 1024 * 256).await.expect("bytes"),
        )
        .expect("summaries json");
        assert_eq!(all.len(), 48);
        assert_eq!(all.first().map(|s| s.test_key.as_str()), Some("C19_T1_L"));
        assert_eq!(all.last().map(|s| s.test_key.as_str()), Some("C16_T4_W"));

        // Verify C18_T1_* strictly precedes C18_T2_* despite raw JSON ordering.
        let pos_c18_t1 = all
            .iter()
            .position(|s| s.test_key == "C18_T1_L")
            .expect("C18_T1_L");
        let pos_c18_t2 = all
            .iter()
            .position(|s| s.test_key == "C18_T2_L")
            .expect("C18_T2_L");
        assert!(pos_c18_t1 < pos_c18_t2);

        // Filter ?book=18&domain=WRITING preserves single-section C18_T1_W.
        let filtered_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/suites?book=18&domain=WRITING")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(filtered_res.status(), StatusCode::OK);
        let filtered: Vec<SuiteSummary> = serde_json::from_slice(
            &to_bytes(filtered_res.into_body(), 1024 * 64)
                .await
                .expect("bytes"),
        )
        .expect("filtered json");
        let keys: Vec<&str> = filtered.iter().map(|s| s.test_key.as_str()).collect();
        assert_eq!(keys, vec!["C18_T1_W", "C18_T2_W", "C18_T3_W", "C18_T4_W"]);
        assert_eq!(filtered[0].section_count, 1);

        // Invalid domain query returns 400 ApiErrorEnvelope.
        let bad_res = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/suites?domain=SPEAKING")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);
        let err_env: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(bad_res.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error json");
        assert_eq!(err_env.error.code, error_codes::VALIDATION_ERROR);
    }

    #[tokio::test]
    async fn returns_redacted_public_suite_without_answer_keys_and_404_for_unknown() {
        let (app, token) = test_app_with_token();

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/suites/C18_T3_R")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(res.status(), StatusCode::OK);

        let body_bytes = to_bytes(res.into_body(), 1024 * 512).await.expect("bytes");
        let raw_text = std::str::from_utf8(&body_bytes).expect("utf8");
        assert!(!raw_text.contains("acceptedAnswers"));
        assert!(!raw_text.contains("rawCorrectAnswer"));

        let public_suite: PublicSuite =
            serde_json::from_slice(&body_bytes).expect("public suite json");
        assert_eq!(public_suite.test_key, "C18_T3_R");
        let p3_g1 = public_suite
            .sections
            .iter()
            .flat_map(|s| s.groups.iter())
            .find(|g| g.group_id == "C18_T3_R_P3_G1")
            .expect("C18_T3_R_P3_G1 must exist");
        assert!(p3_g1.items.iter().all(|i| i.data_incomplete == Some(true)));

        // Unknown testKey returns 404 ApiErrorEnvelope.
        let not_found = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/suites/C99_T9_L")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(not_found.status(), StatusCode::NOT_FOUND);
        let env: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(not_found.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error json");
        assert_eq!(env.error.code, error_codes::NOT_FOUND);

        // Unauthenticated request returns 401 ApiErrorEnvelope.
        let unauth = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/suites")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    }
}
