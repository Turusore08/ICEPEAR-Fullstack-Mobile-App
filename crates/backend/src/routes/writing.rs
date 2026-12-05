use std::collections::HashMap;
use std::sync::Mutex;

use axum::body::Body;
use axum::extract::{Extension, Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use nlp_scorer::{
    count_words, generate_writing_pdf_bytes, recommended_min_words, WritingPdfDocument,
    WritingPdfImage,
};
use serde::{Deserialize, Serialize};
use shared::{error_codes, Domain, WritingSubmissionStatus, WritingSubmitRequest};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::auth::{api_error_response, require_bearer_auth, AuthenticatedUser, BoxFuture};
use crate::routes::media::MediaKind;
use crate::state::AppState;

/// Persisted Writing submission row (`writing_submissions` table).
#[derive(Debug, Clone)]
pub struct WritingSubmissionRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub test_key: String,
    pub section_code: String,
    pub task_number: u8,
    pub essay_text: String,
    pub word_count: usize,
    pub status: WritingSubmissionStatus,
    pub created_at: String,
}

/// JSON response for `POST /api/v1/writing/submit` and `GET /api/v1/writing/submissions/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingExportSummary {
    pub submission_id: Uuid,
    pub test_key: String,
    pub section_code: String,
    pub task_number: u8,
    pub status: WritingSubmissionStatus,
    pub word_count: usize,
    pub min_words: usize,
    pub created_at: String,
    pub pdf_url: String,
}

impl From<&WritingSubmissionRecord> for WritingExportSummary {
    fn from(rec: &WritingSubmissionRecord) -> Self {
        Self {
            submission_id: rec.id,
            test_key: rec.test_key.clone(),
            section_code: rec.section_code.clone(),
            task_number: rec.task_number,
            status: rec.status,
            word_count: rec.word_count,
            min_words: recommended_min_words(rec.task_number),
            created_at: rec.created_at.clone(),
            pdf_url: format!("/api/v1/writing/submissions/{}/pdf", rec.id),
        }
    }
}

/// Persistence abstraction for Writing submissions (`writing_submissions` table).
pub trait WritingStore: Send + Sync {
    fn create_submission<'a>(
        &'a self,
        user_id: Uuid,
        test_key: &'a str,
        section_code: &'a str,
        task_number: u8,
        essay_text: &'a str,
        word_count: usize,
    ) -> BoxFuture<'a, Result<WritingSubmissionRecord, String>>;

    fn find_submission_for_user<'a>(
        &'a self,
        submission_id: Uuid,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<WritingSubmissionRecord>, String>>;
}

/// PostgreSQL implementation of [`WritingStore`].
#[derive(Clone)]
pub struct PgWritingStore {
    pool: PgPool,
}

impl PgWritingStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl WritingStore for PgWritingStore {
    fn create_submission<'a>(
        &'a self,
        user_id: Uuid,
        test_key: &'a str,
        section_code: &'a str,
        task_number: u8,
        essay_text: &'a str,
        word_count: usize,
    ) -> BoxFuture<'a, Result<WritingSubmissionRecord, String>> {
        Box::pin(async move {
            let id = Uuid::new_v4();
            let row = sqlx::query(
                r#"
                INSERT INTO writing_submissions (
                    id, user_id, test_key, section_code, task_number,
                    essay_text, word_count, status, scored_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, 'completed', NOW())
                RETURNING created_at
                "#,
            )
            .bind(id)
            .bind(user_id)
            .bind(test_key)
            .bind(section_code)
            .bind(i16::from(task_number))
            .bind(essay_text)
            .bind(i32::try_from(word_count).unwrap_or(i32::MAX))
            .fetch_one(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            let created_at: DateTime<Utc> =
                row.try_get("created_at").map_err(|e| e.to_string())?;

            Ok(WritingSubmissionRecord {
                id,
                user_id,
                test_key: test_key.to_string(),
                section_code: section_code.to_string(),
                task_number,
                essay_text: essay_text.to_string(),
                word_count,
                status: WritingSubmissionStatus::Completed,
                created_at: created_at.to_rfc3339(),
            })
        })
    }

    fn find_submission_for_user<'a>(
        &'a self,
        submission_id: Uuid,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<WritingSubmissionRecord>, String>> {
        Box::pin(async move {
            let row = sqlx::query(
                r#"
                SELECT
                    id, user_id, test_key, section_code, task_number,
                    essay_text, word_count, status, created_at
                FROM writing_submissions
                WHERE id = $1 AND user_id = $2
                "#,
            )
            .bind(submission_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;

            match row {
                Some(r) => {
                    let task_num: i16 = r.try_get("task_number").map_err(|e| e.to_string())?;
                    let wc: i32 = r.try_get("word_count").map_err(|e| e.to_string())?;
                    let status_raw: String = r.try_get("status").map_err(|e| e.to_string())?;
                    let created_at: DateTime<Utc> =
                        r.try_get("created_at").map_err(|e| e.to_string())?;

                    Ok(Some(WritingSubmissionRecord {
                        id: r.try_get("id").map_err(|e| e.to_string())?,
                        user_id: r.try_get("user_id").map_err(|e| e.to_string())?,
                        test_key: r.try_get("test_key").map_err(|e| e.to_string())?,
                        section_code: r.try_get("section_code").map_err(|e| e.to_string())?,
                        task_number: task_num.clamp(1, 2) as u8,
                        essay_text: r.try_get("essay_text").map_err(|e| e.to_string())?,
                        word_count: wc.max(0) as usize,
                        status: parse_writing_status(&status_raw),
                        created_at: created_at.to_rfc3339(),
                    }))
                }
                None => Ok(None),
            }
        })
    }
}

/// Thread-safe in-memory [`WritingStore`] for tests and local runs.
#[derive(Default)]
pub struct InMemoryWritingStore {
    submissions: Mutex<HashMap<Uuid, WritingSubmissionRecord>>,
}

impl InMemoryWritingStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl WritingStore for InMemoryWritingStore {
    fn create_submission<'a>(
        &'a self,
        user_id: Uuid,
        test_key: &'a str,
        section_code: &'a str,
        task_number: u8,
        essay_text: &'a str,
        word_count: usize,
    ) -> BoxFuture<'a, Result<WritingSubmissionRecord, String>> {
        let record = WritingSubmissionRecord {
            id: Uuid::new_v4(),
            user_id,
            test_key: test_key.to_string(),
            section_code: section_code.to_string(),
            task_number,
            essay_text: essay_text.to_string(),
            word_count,
            status: WritingSubmissionStatus::Completed,
            created_at: Utc::now().to_rfc3339(),
        };
        self.submissions
            .lock()
            .expect("writing store lock")
            .insert(record.id, record.clone());
        Box::pin(async move { Ok(record) })
    }

    fn find_submission_for_user<'a>(
        &'a self,
        submission_id: Uuid,
        user_id: Uuid,
    ) -> BoxFuture<'a, Result<Option<WritingSubmissionRecord>, String>> {
        let found = self
            .submissions
            .lock()
            .expect("writing store lock")
            .get(&submission_id)
            .filter(|rec| rec.user_id == user_id)
            .cloned();
        Box::pin(async move { Ok(found) })
    }
}

/// Extracts the Google Drive ID from a dataset media path (`/api/media/<id>?kind=image`).
pub fn extract_drive_id_from_media_url(url: &str) -> Option<&str> {
    let rest = url.trim().strip_prefix("/api/media/")?;
    let id = rest.split('?').next()?.trim();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

/// Mounts Bearer-protected Writing persistence and A4 PDF export endpoints:
/// - `POST /api/v1/writing/submit`
/// - `GET /api/v1/writing/submissions/{submission_id}`
/// - `GET /api/v1/writing/submissions/{submission_id}/pdf`
pub fn writing_router(state: AppState) -> Router {
    let auth_state = state.auth.clone();
    Router::new()
        .route("/api/v1/writing/submit", post(submit_writing_handler))
        .route(
            "/api/v1/writing/submissions/{submission_id}",
            get(get_writing_submission_handler),
        )
        .route(
            "/api/v1/writing/submissions/{submission_id}/pdf",
            get(export_writing_pdf_handler),
        )
        .route_layer(middleware::from_fn_with_state(
            auth_state,
            require_bearer_auth,
        ))
        .with_state(state)
}

async fn submit_writing_handler(
    State(state): State<AppState>,
    Extension(claims): Extension<AuthenticatedUser>,
    Json(payload): Json<WritingSubmitRequest>,
) -> Response {
    let test_key = payload.test_key.trim();
    let section_code = payload.section_code.trim();

    if test_key.is_empty() || section_code.is_empty() {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Fields testKey and sectionCode are required",
        );
    }

    if payload.task_number != 1 && payload.task_number != 2 {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Field taskNumber must be 1 or 2",
        );
    }

    let word_count = count_words(&payload.essay_text);
    if word_count == 0 {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Field essayText must not be empty",
        );
    }

    let Some(suite) = state.question_bank.find_suite(test_key) else {
        return api_error_response(
            StatusCode::NOT_FOUND,
            error_codes::NOT_FOUND,
            format!("Writing suite '{test_key}' was not found"),
        );
    };

    if suite.domain != Domain::Writing {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            format!("Suite '{test_key}' is not a Writing suite"),
        );
    }

    let has_section = suite
        .sections
        .iter()
        .any(|sec| sec.code == section_code);
    if !has_section {
        return api_error_response(
            StatusCode::NOT_FOUND,
            error_codes::NOT_FOUND,
            format!("Section '{section_code}' does not exist in suite '{test_key}'"),
        );
    }

    match state
        .writing
        .create_submission(
            claims.user_id,
            test_key,
            section_code,
            payload.task_number,
            payload.essay_text.trim(),
            word_count,
        )
        .await
    {
        Ok(record) => (StatusCode::CREATED, Json(WritingExportSummary::from(&record))).into_response(),
        Err(_) => api_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            error_codes::INTERNAL_ERROR,
            "Failed to persist writing submission",
        ),
    }
}

async fn get_writing_submission_handler(
    State(state): State<AppState>,
    Extension(claims): Extension<AuthenticatedUser>,
    Path(submission_id): Path<Uuid>,
) -> Response {
    match state
        .writing
        .find_submission_for_user(submission_id, claims.user_id)
        .await
    {
        Ok(Some(record)) => (StatusCode::OK, Json(WritingExportSummary::from(&record))).into_response(),
        Ok(None) => api_error_response(
            StatusCode::NOT_FOUND,
            error_codes::NOT_FOUND,
            format!("Writing submission '{submission_id}' was not found"),
        ),
        Err(_) => api_error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            error_codes::INTERNAL_ERROR,
            "Failed to load writing submission",
        ),
    }
}

async fn export_writing_pdf_handler(
    State(state): State<AppState>,
    Extension(claims): Extension<AuthenticatedUser>,
    Path(submission_id): Path<Uuid>,
) -> Response {
    let record = match state
        .writing
        .find_submission_for_user(submission_id, claims.user_id)
        .await
    {
        Ok(Some(rec)) => rec,
        Ok(None) => {
            return api_error_response(
                StatusCode::NOT_FOUND,
                error_codes::NOT_FOUND,
                format!("Writing submission '{submission_id}' was not found"),
            );
        }
        Err(_) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                "Failed to load writing submission",
            );
        }
    };

    let target_band = state
        .auth
        .store
        .load_user_profile(claims.user_id)
        .await
        .ok()
        .flatten()
        .map(|profile| profile.target_band);

    let section = state
        .question_bank
        .find_suite(&record.test_key)
        .and_then(|suite| {
            suite
                .sections
                .iter()
                .find(|sec| sec.code == record.section_code)
        });

    let prompt_text = section
        .and_then(|sec| sec.groups.first())
        .and_then(|grp| grp.items.first())
        .map(|it| it.prompt_template.clone())
        .unwrap_or_else(|| format!("IELTS Academic Writing Task {}", record.task_number));

    let passage_text = section
        .map(|sec| sec.passage_text.trim().to_string())
        .filter(|text| !text.is_empty());

    let image_url = section
        .and_then(|sec| sec.groups.first())
        .and_then(|grp| grp.image_url.as_deref());

    let embedded_image = if let Some(drive_id) = image_url.and_then(extract_drive_id_from_media_url)
    {
        match state.media.fetch(drive_id, MediaKind::Image).await {
            Ok(payload) => Some(WritingPdfImage {
                bytes: payload.bytes,
                caption: Some(format!("Task {} Visual Stimulus ({})", record.task_number, record.section_code)),
            }),
            Err(_) => None,
        }
    } else {
        None
    };

    let pdf_doc = WritingPdfDocument {
        test_key: record.test_key.clone(),
        section_code: record.section_code.clone(),
        task_number: record.task_number,
        exported_at: record.created_at.clone(),
        target_band,
        prompt_text,
        passage_text,
        essay_text: record.essay_text.clone(),
        image: embedded_image,
    };

    let pdf_bytes = match generate_writing_pdf_bytes(&pdf_doc) {
        Ok(bytes) => bytes,
        Err(err) => {
            return api_error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                error_codes::INTERNAL_ERROR,
                format!("Failed to generate Writing PDF: {err}"),
            );
        }
    };

    let safe_filename = format!(
        "ICEPEAR_{}.pdf",
        record
            .section_code
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect::<String>()
    );

    let mut res = Response::new(Body::from(pdf_bytes.clone()));
    *res.status_mut() = StatusCode::OK;
    let headers = res.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/pdf"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    if let Ok(cl) = HeaderValue::from_str(&pdf_bytes.len().to_string()) {
        headers.insert(CONTENT_LENGTH, cl);
    }
    if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{safe_filename}\"")) {
        headers.insert(CONTENT_DISPOSITION, cd);
    }
    res
}

fn parse_writing_status(raw: &str) -> WritingSubmissionStatus {
    match raw {
        "pending" => WritingSubmissionStatus::Pending,
        "processing" => WritingSubmissionStatus::Processing,
        "failed" => WritingSubmissionStatus::Failed,
        _ => WritingSubmissionStatus::Completed,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use axum::body::{to_bytes, Body};
    use axum::http::{header, Method, Request};
    use shared::{ApiErrorEnvelope, UserProfile, DEFAULT_DATASET_RELATIVE_PATH};
    use tower::ServiceExt;

    use super::*;
    use crate::auth::{AuthState, AuthStore, AuthUserRow, TokenService};
    use crate::routes::attempts::InMemoryAttemptStore;
    use crate::routes::media::{MediaError, MediaPayload, MediaSource};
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

    struct StubPngMediaSource {
        png_bytes: Vec<u8>,
    }

    impl MediaSource for StubPngMediaSource {
        fn fetch<'a>(
            &'a self,
            _drive_id: &'a str,
            kind: MediaKind,
        ) -> BoxFuture<'a, Result<MediaPayload, MediaError>> {
            let bytes = self.png_bytes.clone();
            Box::pin(async move {
                if kind == MediaKind::Image {
                    Ok(MediaPayload {
                        bytes,
                        content_type: "image/png".to_string(),
                    })
                } else {
                    Err(MediaError::NotFound)
                }
            })
        }
    }

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn test_writing_app() -> (Router, String) {
        let tokens = Arc::new(TokenService::ephemeral(3600));
        let (token, _) = tokens
            .issue(Uuid::new_v4(), "owner@icepear.local")
            .expect("issue token");
        let auth = AuthState::new(Arc::new(DummyAuthStore), tokens);
        let bank = Arc::new(
            QuestionBankCache::load_from_path(repo_root().join(DEFAULT_DATASET_RELATIVE_PATH))
                .expect("question bank should load"),
        );
        let png_bytes = std::fs::read(
            repo_root().join("crates/mobile/assets/mascot/idle_welcome.png"),
        )
        .expect("png asset");

        let state = AppState {
            auth,
            question_bank: bank,
            media: Arc::new(StubPngMediaSource { png_bytes }),
            attempts: Arc::new(InMemoryAttemptStore::new()),
            writing: Arc::new(InMemoryWritingStore::new()),
        };
        (writing_router(state), token)
    }

    #[tokio::test]
    async fn saves_writing_submission_and_exports_a4_pdf_with_prompt_essay_and_image() {
        let (app, token) = test_writing_app();

        let submit_body = serde_json::to_string(&WritingSubmitRequest {
            test_key: "C19_T1_W".to_string(),
            section_code: "C19_T1_W_T1".to_string(),
            task_number: 1,
            essay_text: "The line graph illustrates participation numbers across five social centre activities in Melbourne between 2000 and 2020.\n\nOverall, film club maintained the highest attendance throughout the twenty-year period.".to_string(),
        })
        .expect("serialize");

        let submit_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/writing/submit")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(submit_body))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(submit_res.status(), StatusCode::CREATED);

        let summary: WritingExportSummary = serde_json::from_slice(
            &to_bytes(submit_res.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("summary json");
        assert_eq!(summary.status, WritingSubmissionStatus::Completed);
        assert_eq!(summary.section_code, "C19_T1_W_T1");
        assert_eq!(summary.min_words, 150);
        assert!(summary.word_count > 20);
        assert!(summary.pdf_url.ends_with("/pdf"));

        // Fetch submission metadata.
        let get_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/api/v1/writing/submissions/{}", summary.submission_id))
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(get_res.status(), StatusCode::OK);

        // Download generated A4 PDF containing real Cambridge Task 1 prompt + embedded image + essay.
        let pdf_res = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(&summary.pdf_url)
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(pdf_res.status(), StatusCode::OK);
        assert_eq!(
            pdf_res.headers().get(CONTENT_TYPE).unwrap(),
            "application/pdf"
        );
        let disposition = pdf_res
            .headers()
            .get(CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(disposition.contains("ICEPEAR_C19_T1_W_T1.pdf"));

        let pdf_bytes = to_bytes(pdf_res.into_body(), 1024 * 1024 * 4)
            .await
            .expect("pdf bytes");
        assert!(pdf_bytes.starts_with(b"%PDF-1.7"));
        let pdf_text = String::from_utf8_lossy(&pdf_bytes);
        assert!(pdf_text.contains("Melbourne"));
        assert!(pdf_text.contains("film club maintained the highest attendance"));
        assert!(pdf_text.contains("/Subtype /Image"));
    }

    #[tokio::test]
    async fn enforces_c18_t1_w_single_section_and_validation_rules() {
        let (app, token) = test_writing_app();

        // C18_T1_W does not have Task 2 (`C18_T1_W_T2`) -> 404 NOT_FOUND.
        let missing_t2 = serde_json::to_string(&WritingSubmitRequest {
            test_key: "C18_T1_W".to_string(),
            section_code: "C18_T1_W_T2".to_string(),
            task_number: 2,
            essay_text: "Sample Task 2 essay.".to_string(),
        })
        .expect("serialize");
        let missing_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/writing/submit")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(missing_t2))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(missing_res.status(), StatusCode::NOT_FOUND);
        let env: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(missing_res.into_body(), 1024 * 16)
                .await
                .expect("bytes"),
        )
        .expect("error json");
        assert_eq!(env.error.code, error_codes::NOT_FOUND);

        // Empty essay -> 400 VALIDATION_ERROR.
        let empty_essay = serde_json::to_string(&WritingSubmitRequest {
            test_key: "C18_T1_W".to_string(),
            section_code: "C18_T1_W_T1".to_string(),
            task_number: 1,
            essay_text: "   ".to_string(),
        })
        .expect("serialize");
        let empty_res = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/writing/submit")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(empty_essay))
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(empty_res.status(), StatusCode::BAD_REQUEST);
    }
}
