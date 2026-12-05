use std::collections::HashMap;
use std::sync::Mutex;

use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use shared::{
    error_codes, grade_suite, AttemptResult, AttemptStatus, CreateAttemptRequest,
    CreateAttemptResponse, Domain, SubmitAttemptRequest,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::auth::{api_error_response, require_bearer_auth, AuthenticatedUser, BoxFuture};
use crate::state::AppState;

/// Stored objective attempt row (`attempts` table).
#[derive(Debug, Clone)]
pub struct AttemptRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub test_key: String,
    pub domain: Domain,
    pub status: AttemptStatus,
    pub total_questions: u16,
    pub started_at: String,
}

/// Graded answer row persisted into `attempt_answers`.
#[derive(Debug, Clone)]
pub struct AttemptAnswerInsert {
    pub question_number: u16,
    pub user_response: Vec<String>,
    pub is_correct: bool,
}

/// Persistence abstraction for objective test attempts (`attempts` + `attempt_answers`).
pub trait AttemptStore: Send + Sync {
    fn create_attempt<'a>(
        &'a self,
        user_id: Uuid,
        test_key: &'a str,
        domain: Domain,
        total_questions: u16,
    ) -> BoxFuture<'a, Result<AttemptRecord, String>>;

    fn find_attempt_for_user<'a>(
        &'a self,
        attempt_id: Uuid,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<AttemptRecord>, String>>;

    fn complete_attempt<'a>(
        &'a self,
        attempt_id: Uuid,
        correct_count: u16,
        band_score: f32,
        answers: Vec<AttemptAnswerInsert>,
    ) -> BoxFuture<'a, Result<String, String>>;
}

/// PostgreSQL implementation of [`AttemptStore`] using SQLx transactions.
#[derive(Clone)]
pub struct PgAttemptStore {
    pool: PgPool,
}

impl PgAttemptStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl AttemptStore for PgAttemptStore {
    fn create_attempt<'a>(
        &'a self,
        user_id: Uuid,
        test_key: &'a str,
        domain: Domain,
        total_questions: u16,
    ) -> BoxFuture<'a, Result<AttemptRecord, String>> {
        Box::pin(async move {
            let attempt_id = Uuid::new_v4();
            let domain_str = domain_db_str(domain);

            let row = sqlx::query(
                r#"
                INSERT INTO attempts (id, user_id, test_key, domain, status, total_questions)
                VALUES ($1, $2, $3, $4, 'in_progress', $5)
                RETURNING started_at
                "#,
            )
            .bind(attempt_id)
            .bind(user_id)
            .bind(test_key)
            .bind(domain_str)
            .bind(i16::try_from(total_questions).unwrap_or(40))
            .fetch_one(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            let started_at: DateTime<Utc> =
                row.try_get("started_at").map_err(|e| e.to_string())?;

            Ok(AttemptRecord {
                id: attempt_id,
                user_id,
                test_key: test_key.to_string(),
                domain,
                status: AttemptStatus::InProgress,
                total_questions,
                started_at: started_at.to_rfc3339(),
            })
        })
    }

    fn find_attempt_for_user<'a>(
        &'a self,
        attempt_id: Uuid,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<AttemptRecord>, String>> {
        Box::pin(async move {
            let row = sqlx::query(
                r#"
                SELECT id, user_id, test_key, domain, status, total_questions, started_at
                FROM attempts
                WHERE id = $1 AND user_id = $2
                "#,
            )
            .bind(attempt_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            match row {
                Some(r) => {
                    let domain_raw: String = r.try_get("domain").map_err(|e| e.to_string())?;
                    let status_raw: String = r.try_get("status").map_err(|e| e.to_string())?;
                    let total_q: i16 = r.try_get("total_questions").map_err(|e| e.to_string())?;
                    let started_at: DateTime<Utc> =
                        r.try_get("started_at").map_err(|e| e.to_string())?;

                    Ok(Some(AttemptRecord {
                        id: r.try_get("id").map_err(|e| e.to_string())?,
                        user_id: r.try_get("user_id").map_err(|e| e.to_string())?,
                        test_key: r.try_get("test_key").map_err(|e| e.to_string())?,
                        domain: parse_db_domain(&domain_raw)?,
                        status: parse_db_status(&status_raw)?,
                        total_questions: total_q.max(0) as u16,
                        started_at: started_at.to_rfc3339(),
                    }))
                }
                None => Ok(None),
            }
        })
    }

    fn complete_attempt<'a>(
        &'a self,
        attempt_id: Uuid,
        correct_count: u16,
        band_score: f32,
        answers: Vec<AttemptAnswerInsert>,
    ) -> BoxFuture<'a, Result<String, String>> {
        Box::pin(async move {
            let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;

            for answer in answers {
                let response_json =
                    serde_json::to_value(&answer.user_response).map_err(|e| e.to_string())?;
                sqlx::query(
                    r#"
                    INSERT INTO attempt_answers (id, attempt_id, question_number, user_response, is_correct)
                    VALUES ($1, $2, $3, $4, $5)
                    ON CONFLICT (attempt_id, question_number)
                    DO UPDATE SET
                        user_response = EXCLUDED.user_response,
                        is_correct = EXCLUDED.is_correct
                    "#,
                )
                .bind(Uuid::new_v4())
                .bind(attempt_id)
                .bind(i16::try_from(answer.question_number).unwrap_or(0))
                .bind(response_json)
                .bind(answer.is_correct)
                .execute(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
            }

            let updated = sqlx::query(
                r#"
                UPDATE attempts
                SET
                    status = 'completed',
                    correct_count = $2,
                    band_score = ROUND($3::numeric, 1),
                    submitted_at = NOW()
                WHERE id = $1
                RETURNING submitted_at
                "#,
            )
            .bind(attempt_id)
            .bind(i16::try_from(correct_count).unwrap_or(0))
            .bind(f64::from(band_score))
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

            tx.commit().await.map_err(|e| e.to_string())?;

            let submitted_at: DateTime<Utc> = updated
                .try_get("submitted_at")
                .map_err(|e| e.to_string())?;
            Ok(submitted_at.to_rfc3339())
        })
    }
}

/// Thread-safe in-memory [`AttemptStore`] suitable for unit tests and local dry runs.
#[derive(Default)]
pub struct InMemoryAttemptStore {
    attempts: Mutex<HashMap<Uuid, AttemptRecord>>,
    answers: Mutex<HashMap<Uuid, Vec<AttemptAnswerInsert>>>,
}

impl InMemoryAttemptStore {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub fn saved_answers_count(&self, attempt_id: Uuid) -> usize {
        self.answers
            .lock()
            .expect("answers lock")
            .get(&attempt_id)
            .map(Vec::len)
            .unwrap_or(0)
    }
}

impl AttemptStore for InMemoryAttemptStore {
    fn create_attempt<'a>(
        &'a self,
        user_id: Uuid,
        test_key: &'a str,
        domain: Domain,
        total_questions: u16,
    ) -> BoxFuture<'a, Result<AttemptRecord, String>> {
        let record = AttemptRecord {
            id: Uuid::new_v4(),
            user_id,
            test_key: test_key.to_string(),
            domain,
            status: AttemptStatus::InProgress,
            total_questions,
            started_at: Utc::now().to_rfc3339(),
        };
        self.attempts
            .lock()
            .expect("attempts lock")
            .insert(record.id, record.clone());
        Box::pin(async move { Ok(record) })
    }

    fn find_attempt_for_user<'a>(
        &'a self,
        attempt_id: Uuid,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<AttemptRecord>, String>> {
        let found = self
            .attempts
            .lock()
            .expect("attempts lock")
            .get(&attempt_id)
            .filter(|rec| rec.user_id == user_id)
            .cloned();
        Box::pin(async move { Ok(found) })
    }

    fn complete_attempt<'a>(
        &'a self,
        attempt_id: Uuid,
        _correct_count: u16,
        _band_score: f32,
        answers: Vec<AttemptAnswerInsert>,
    ) -> BoxFuture<'a, Result<String, String>> {
        if let Some(rec) = self
            .attempts
            .lock()
            .expect("attempts lock")
            .get_mut(&attempt_id)
        {
            rec.status = AttemptStatus::Completed;
        }
        self.answers
            .lock()
            .expect("answers lock")
            .insert(attempt_id, answers);
        let now = Utc::now().to_rfc3339();
        Box::pin(async move { Ok(now) })
    }
}

/// Mounts Bearer-protected objective test attempt & auto-grading endpoints:
/// - `POST /api/v1/attempts`
/// - `POST /api/v1/attempts/{attempt_id}/submit`
pub fn attempts_router(state: AppState) -> Router {
    let auth_state = state.auth.clone();
    Router::new()
        .route("/api/v1/attempts", post(create_attempt_handler))
        .route(
            "/api/v1/attempts/{attempt_id}/submit",
            post(submit_attempt_handler),
        )
        .route_layer(middleware::from_fn_with_state(
            auth_state,
            require_bearer_auth,
        ))
        .with_state(state)
}

async fn create_attempt_handler(
    State(state): State<AppState>,
    Extension(claims): Extension<AuthenticatedUser>,
    Json(payload): Json<CreateAttemptRequest>,
) -> Response {
    let key = payload.test_key.trim();
    if key.is_empty() {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Field testKey is required",
        );
    }

    let Some(suite) = state.question_bank.find_suite(key) else {
        return api_error_response(
            StatusCode::NOT_FOUND,
            error_codes::NOT_FOUND,
            format!("Test suite '{key}' was not found"),
        );
    };

    if suite.domain == Domain::Writing {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Writing suites must be submitted via POST /api/v1/writing/submit",
        );
    }

    match state
        .attempts
        .create_attempt(
            claims.user_id,
            &suite.test_key,
            suite.domain,
            suite.total_questions,
        )
        .await
    {
        Ok(record) => (
            StatusCode::CREATED,
            Json(CreateAttemptResponse {
                attempt_id: record.id,
                test_key: record.test_key,
                domain: record.domain,
                status: record.status,
                total_questions: record.total_questions,
                started_at: record.started_at,
            }),
        )
            .into_response(),
        Err(_) => api_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            error_codes::INTERNAL_ERROR,
            "Failed to create test attempt",
        ),
    }
}

async fn submit_attempt_handler(
    State(state): State<AppState>,
    Extension(claims): Extension<AuthenticatedUser>,
    Path(attempt_id): Path<Uuid>,
    Json(payload): Json<SubmitAttemptRequest>,
) -> Response {
    let attempt = match state
        .attempts
        .find_attempt_for_user(attempt_id, claims.user_id)
        .await
    {
        Ok(Some(rec)) => rec,
        Ok(None) => {
            return api_error_response(
                StatusCode::NOT_FOUND,
                error_codes::NOT_FOUND,
                format!("Attempt '{attempt_id}' was not found"),
            );
        }
        Err(_) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                "Failed to load attempt",
            );
        }
    };

    if attempt.status == AttemptStatus::Completed {
        return api_error_response(
            StatusCode::CONFLICT,
            error_codes::CONFLICT,
            "Attempt has already been submitted and graded",
        );
    }

    let Some(suite) = state.question_bank.find_suite(&attempt.test_key) else {
        return api_error_response(
            StatusCode::NOT_FOUND,
            error_codes::NOT_FOUND,
            format!("Question bank suite '{}' not found", attempt.test_key),
        );
    };

    let answer_map = payload.to_answer_map();
    let graded = grade_suite(suite, &answer_map);
    let band_score = graded.band_score.unwrap_or(0.0);

    let answer_rows: Vec<AttemptAnswerInsert> = graded
        .question_grades
        .iter()
        .map(|qg| {
            let user_response = answer_map
                .get(&qg.question_number)
                .cloned()
                .unwrap_or_else(|| {
                    if qg.user_answer.is_empty() {
                        Vec::new()
                    } else {
                        vec![qg.user_answer.clone()]
                    }
                });
            AttemptAnswerInsert {
                question_number: qg.question_number,
                user_response,
                is_correct: qg.is_correct,
            }
        })
        .collect();

    let submitted_at = match state
        .attempts
        .complete_attempt(attempt.id, graded.raw_score, band_score, answer_rows)
        .await
    {
        Ok(ts) => ts,
        Err(_) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                "Failed to persist graded attempt answers",
            );
        }
    };

    (
        StatusCode::OK,
        Json(AttemptResult {
            attempt_id: attempt.id,
            test_key: graded.test_key,
            domain: graded.domain,
            status: AttemptStatus::Completed,
            correct_count: graded.raw_score,
            total_questions: graded.total_questions,
            band_score,
            submitted_at,
            review: graded.question_grades,
        }),
    )
        .into_response()
}

fn domain_db_str(domain: Domain) -> &'static str {
    match domain {
        Domain::Listening => "LISTENING",
        Domain::Reading => "READING",
        Domain::Writing => "WRITING",
    }
}

fn parse_db_domain(raw: &str) -> Result<Domain, String> {
    match raw {
        "LISTENING" => Ok(Domain::Listening),
        "READING" => Ok(Domain::Reading),
        "WRITING" => Ok(Domain::Writing),
        other => Err(format!("unknown domain in database: {other}")),
    }
}

fn parse_db_status(raw: &str) -> Result<AttemptStatus, String> {
    match raw {
        "in_progress" => Ok(AttemptStatus::InProgress),
        "completed" => Ok(AttemptStatus::Completed),
        other => Err(format!("unknown attempt status in database: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use axum::body::{to_bytes, Body};
    use axum::http::{header, Method, Request};
    use shared::{
        AnswerSubmission, ApiErrorEnvelope, UserProfile, WidgetType, DEFAULT_DATASET_RELATIVE_PATH,
    };
    use tower::ServiceExt;

    use super::*;
    use crate::auth::{AuthState, AuthStore, AuthUserRow, TokenService};
    use crate::routes::media::GoogleDriveMediaSource;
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

    fn test_attempts_app() -> (Router, String, Arc<QuestionBankCache>, Arc<InMemoryAttemptStore>) {
        let tokens = Arc::new(TokenService::ephemeral(3600));
        let (token, _) = tokens
            .issue(Uuid::new_v4(), "owner@icepear.local")
            .expect("issue token");
        let auth = AuthState::new(Arc::new(DummyAuthStore), tokens);
        let bank = Arc::new(
            QuestionBankCache::load_from_path(real_dataset_path())
                .expect("question bank should load"),
        );
        let attempts_store = Arc::new(InMemoryAttemptStore::new());
        let state = AppState {
            auth,
            question_bank: bank.clone(),
            media: Arc::new(GoogleDriveMediaSource::new(None)),
            attempts: attempts_store.clone(),
            writing: Arc::new(crate::routes::writing::InMemoryWritingStore::new()),
        };
        (attempts_router(state), token, bank, attempts_store)
    }

    #[tokio::test]
    async fn creates_attempt_and_grades_real_c19_t1_l_to_band_9_and_blocks_double_submit() {
        let (app, token, bank, store) = test_attempts_app();

        // 1. Create attempt for C19_T1_L -> 201 Created.
        let create_body = serde_json::to_string(&CreateAttemptRequest {
            test_key: "C19_T1_L".to_string(),
        })
        .expect("serialize");
        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/attempts")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(create_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(create_res.status(), StatusCode::CREATED);
        let created: CreateAttemptResponse = serde_json::from_slice(
            &to_bytes(create_res.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("create response json");
        assert_eq!(created.test_key, "C19_T1_L");
        assert_eq!(created.domain, Domain::Listening);
        assert_eq!(created.status, AttemptStatus::InProgress);
        assert_eq!(created.total_questions, 40);

        // 2. Build a full 40-question perfect submission (with reversed pair checkbox order).
        let suite = bank.find_suite("C19_T1_L").expect("C19_T1_L must exist");
        let mut answers = Vec::new();
        for section in &suite.sections {
            for group in &section.groups {
                for item in &group.items {
                    if group.widget_type == WidgetType::McqPairCheckbox {
                        let reversed: Vec<String> =
                            item.accepted_answers[0].iter().rev().cloned().collect();
                        answers.push(AnswerSubmission {
                            question_number: item.question_numbers[0],
                            response: reversed,
                        });
                    } else {
                        for (idx, &q_num) in item.question_numbers.iter().enumerate() {
                            answers.push(AnswerSubmission {
                                question_number: q_num,
                                response: vec![item.accepted_answers[idx][0].clone()],
                            });
                        }
                    }
                }
            }
        }

        let submit_body =
            serde_json::to_string(&SubmitAttemptRequest { answers }).expect("serialize");
        let submit_uri = format!("/api/v1/attempts/{}/submit", created.attempt_id);
        let submit_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(&submit_uri)
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(submit_body.clone()))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(submit_res.status(), StatusCode::OK);

        let result: AttemptResult = serde_json::from_slice(
            &to_bytes(submit_res.into_body(), 1024 * 128)
                .await
                .expect("bytes"),
        )
        .expect("attempt result json");
        assert_eq!(result.status, AttemptStatus::Completed);
        assert_eq!(result.correct_count, 40);
        assert_eq!(result.total_questions, 40);
        assert_eq!(result.band_score, 9.0);
        assert_eq!(result.review.len(), 40);
        assert!(result.review.iter().all(|q| q.is_correct));
        assert_eq!(store.saved_answers_count(created.attempt_id), 40);

        // 3. Re-submitting same attempt returns 409 CONFLICT.
        let dup_res = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(&submit_uri)
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(submit_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(dup_res.status(), StatusCode::CONFLICT);
        let env: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(dup_res.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error json");
        assert_eq!(env.error.code, error_codes::CONFLICT);
    }

    #[tokio::test]
    async fn rejects_writing_suites_unknown_suites_and_unauthenticated_requests() {
        let (app, token, _, _) = test_attempts_app();

        // Writing suite rejected on objective attempts endpoint -> 400.
        let writing_body = serde_json::to_string(&CreateAttemptRequest {
            test_key: "C19_T1_W".to_string(),
        })
        .expect("serialize");
        let writing_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/attempts")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(writing_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(writing_res.status(), StatusCode::BAD_REQUEST);

        // Unknown suite -> 404.
        let missing_body = serde_json::to_string(&CreateAttemptRequest {
            test_key: "C99_T9_L".to_string(),
        })
        .expect("serialize");
        let missing_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/attempts")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(missing_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(missing_res.status(), StatusCode::NOT_FOUND);

        // Missing Bearer token -> 401.
        let unauth = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/attempts")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"testKey":"C19_T1_L"}"#))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    }
}
