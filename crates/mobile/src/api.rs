use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use shared::{
    AnswerSubmission, ApiErrorEnvelope, AttemptResult, AuthResponse, CreateAttemptRequest,
    CreateAttemptResponse, Domain, LoginRequest, PublicSuite, SubmitAttemptRequest, SuiteSummary,
    UserProfile, WritingSubmissionStatus, WritingSubmitRequest,
};
use thiserror::Error;
use uuid::Uuid;

use crate::components::widgets::AnswerMap;

/// Default backend origin for Android emulator vs Linux desktop development.
pub const fn default_api_base_url() -> &'static str {
    #[cfg(target_os = "android")]
    {
        "http://10.0.2.2:8080"
    }
    #[cfg(not(target_os = "android"))]
    {
        "http://127.0.0.1:8080"
    }
}

/// Persisted single-user owner session stored locally on device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSession {
    pub base_url: String,
    pub access_token: String,
    pub user: UserProfile,
}

/// Response returned by `POST /api/v1/writing/submit` and `GET /api/v1/writing/submissions/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingExportResponse {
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

/// Network, API contract, and local storage errors surfaced in mobile UI banners.
#[derive(Debug, Error)]
pub enum ApiClientError {
    #[error("network request failed: {0}")]
    Network(String),
    #[error("server error ({status} {code}): {message}")]
    Api {
        status: u16,
        code: String,
        message: String,
    },
    #[error("failed to decode server response: {0}")]
    Decode(String),
    #[error("local storage error: {0}")]
    Storage(String),
}

/// Typed REST HTTP client connecting Dioxus Mobile to `crates/backend`.
#[derive(Clone)]
pub struct ApiClient {
    base_url: String,
    http: reqwest::Client,
}

impl ApiClient {
    /// Creates a client targeting `base_url` (falling back to [`default_api_base_url`]).
    pub fn new(base_url: impl Into<String>) -> Self {
        let raw = base_url.into();
        let normalized = raw.trim().trim_end_matches('/').to_string();
        let base_url = if normalized.is_empty() {
            default_api_base_url().to_string()
        } else {
            normalized
        };
        Self {
            base_url,
            http: reqwest::Client::new(),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn endpoint(&self, path: &str) -> String {
        if path.starts_with("http://") || path.starts_with("https://") {
            return path.to_string();
        }
        let suffix = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        format!("{}{}", self.base_url, suffix)
    }

    /// Authenticates the single owner account via `POST /api/v1/auth/login`.
    pub async fn login(
        &self,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse, ApiClientError> {
        let res = self
            .http
            .post(self.endpoint("/api/v1/auth/login"))
            .json(&LoginRequest {
                email: email.trim().to_string(),
                password: password.to_string(),
            })
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Loads owner profile & progress via `GET /api/v1/auth/me`.
    #[allow(dead_code)]
    pub async fn fetch_profile(&self, token: &str) -> Result<UserProfile, ApiClientError> {
        let res = self
            .http
            .get(self.endpoint("/api/v1/auth/me"))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Fetches the sorted Cambridge 16–19 catalog via `GET /api/v1/suites`.
    pub async fn list_suites(
        &self,
        token: &str,
        book: Option<u16>,
        domain: Option<Domain>,
    ) -> Result<Vec<SuiteSummary>, ApiClientError> {
        let mut req = self
            .http
            .get(self.endpoint("/api/v1/suites"))
            .bearer_auth(token);

        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(b) = book {
            query.push(("book", b.to_string()));
        }
        if let Some(d) = domain {
            let label = match d {
                Domain::Listening => "LISTENING",
                Domain::Reading => "READING",
                Domain::Writing => "WRITING",
            };
            query.push(("domain", label.to_string()));
        }
        if !query.is_empty() {
            req = req.query(&query);
        }

        let res = req
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Fetches a redacted [`PublicSuite`] via `GET /api/v1/suites/{test_key}`.
    pub async fn get_public_suite(
        &self,
        token: &str,
        test_key: &str,
    ) -> Result<PublicSuite, ApiClientError> {
        let res = self
            .http
            .get(self.endpoint(&format!("/api/v1/suites/{test_key}")))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Starts a new objective attempt via `POST /api/v1/attempts`.
    pub async fn create_attempt(
        &self,
        token: &str,
        test_key: &str,
    ) -> Result<CreateAttemptResponse, ApiClientError> {
        let res = self
            .http
            .post(self.endpoint("/api/v1/attempts"))
            .bearer_auth(token)
            .json(&CreateAttemptRequest {
                test_key: test_key.to_string(),
            })
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Submits objective answers via `POST /api/v1/attempts/{attempt_id}/submit`.
    pub async fn submit_attempt(
        &self,
        token: &str,
        attempt_id: Uuid,
        answers: &AnswerMap,
    ) -> Result<AttemptResult, ApiClientError> {
        let payload = SubmitAttemptRequest {
            answers: answers
                .iter()
                .map(|(&question_number, response)| AnswerSubmission {
                    question_number,
                    response: response.clone(),
                })
                .collect(),
        };

        let res = self
            .http
            .post(self.endpoint(&format!("/api/v1/attempts/{attempt_id}/submit")))
            .bearer_auth(token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Persists a Writing essay via `POST /api/v1/writing/submit` and returns its PDF URL.
    pub async fn submit_writing(
        &self,
        token: &str,
        req: &WritingSubmitRequest,
    ) -> Result<WritingExportResponse, ApiClientError> {
        let res = self
            .http
            .post(self.endpoint("/api/v1/writing/submit"))
            .bearer_auth(token)
            .json(req)
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;
        parse_json_response(res).await
    }

    /// Downloads the backend-generated A4 Writing PDF bytes (`application/pdf`).
    pub async fn download_writing_pdf(
        &self,
        token: &str,
        pdf_url: &str,
    ) -> Result<Vec<u8>, ApiClientError> {
        let res = self
            .http
            .get(self.endpoint(pdf_url))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| ApiClientError::Network(e.to_string()))?;

        if !res.status().is_success() {
            return Err(parse_error_response(res).await);
        }

        res.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| ApiClientError::Network(e.to_string()))
    }
}

async fn parse_json_response<T: serde::de::DeserializeOwned>(
    res: reqwest::Response,
) -> Result<T, ApiClientError> {
    if !res.status().is_success() {
        return Err(parse_error_response(res).await);
    }
    res.json::<T>()
        .await
        .map_err(|e| ApiClientError::Decode(e.to_string()))
}

async fn parse_error_response(res: reqwest::Response) -> ApiClientError {
    let status = res.status().as_u16();
    let body = res.text().await.unwrap_or_default();
    if let Ok(envelope) = serde_json::from_str::<ApiErrorEnvelope>(&body) {
        return ApiClientError::Api {
            status,
            code: envelope.error.code,
            message: envelope.error.message,
        };
    }
    ApiClientError::Api {
        status,
        code: "HTTP_ERROR".to_string(),
        message: if body.trim().is_empty() {
            format!("Request failed with status {status}")
        } else {
            body
        },
    }
}

/// Resolves the app's local storage directory for tokens and exported Writing PDFs.
pub fn local_app_data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        for candidate in [
            "/data/user/0/com.icepear.ielts/files",
            "/data/data/com.icepear.ielts/files",
        ] {
            let base = PathBuf::from(candidate);
            if base.exists() || fs::create_dir_all(&base).is_ok() {
                return base.join("icepear");
            }
        }
    }

    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("icepear");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".local/share/icepear");
        }
    }
    std::env::temp_dir().join("icepear")
}

/// Saves the owner's Bearer session to disk for automatic restoration across launches.
pub fn save_session_to_path(
    session: &StoredSession,
    path: impl AsRef<Path>,
) -> Result<(), ApiClientError> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| ApiClientError::Storage(e.to_string()))?;
    }
    let json = serde_json::to_string_pretty(session)
        .map_err(|e| ApiClientError::Storage(e.to_string()))?;
    fs::write(path, json).map_err(|e| ApiClientError::Storage(e.to_string()))
}

/// Loads a previously persisted owner session from disk, if present and valid.
pub fn load_session_from_path(path: impl AsRef<Path>) -> Option<StoredSession> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Default local session file path.
pub fn default_session_path() -> PathBuf {
    local_app_data_dir().join("session.json")
}

/// Saves the active owner session to [`default_session_path`].
pub fn save_session(session: &StoredSession) -> Result<(), ApiClientError> {
    save_session_to_path(session, default_session_path())
}

/// Loads the saved owner session from [`default_session_path`].
pub fn load_session() -> Option<StoredSession> {
    load_session_from_path(default_session_path())
}

/// Clears the persisted owner session on logout.
pub fn clear_session() {
    let _ = fs::remove_file(default_session_path());
}

/// Writes exported PDF bytes into a user-accessible exports folder on Android
/// (`/storage/emulated/0/Android/data/com.icepear.ielts/files/exports`) with fallback
/// to `{local_app_data_dir}/exports/ICEPEAR_{section_code}.pdf`.
pub fn save_exported_pdf(section_code: &str, pdf_bytes: &[u8]) -> Result<PathBuf, ApiClientError> {
    let safe_code: String = section_code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let filename = if safe_code.is_empty() {
        "ICEPEAR_Writing.pdf".to_string()
    } else {
        format!("ICEPEAR_{safe_code}.pdf")
    };

    #[cfg(target_os = "android")]
    {
        let external_exports =
            PathBuf::from("/storage/emulated/0/Android/data/com.icepear.ielts/files/exports");
        if fs::create_dir_all(&external_exports).is_ok() {
            let ext_path = external_exports.join(&filename);
            if fs::write(&ext_path, pdf_bytes).is_ok() {
                return Ok(ext_path);
            }
        }
    }

    let out_dir = local_app_data_dir().join("exports");
    fs::create_dir_all(&out_dir).map_err(|e| ApiClientError::Storage(e.to_string()))?;
    let out_path = out_dir.join(filename);
    fs::write(&out_path, pdf_bytes).map_err(|e| ApiClientError::Storage(e.to_string()))?;
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use shared::UserProgressSummary;

    use super::*;

    #[test]
    fn normalizes_api_endpoints_and_roundtrips_local_session_storage() {
        let client = ApiClient::new("http://127.0.0.1:8080/");
        assert_eq!(client.base_url(), "http://127.0.0.1:8080");
        assert_eq!(
            client.endpoint("/api/v1/suites"),
            "http://127.0.0.1:8080/api/v1/suites"
        );
        assert_eq!(
            client.endpoint("api/v1/auth/login"),
            "http://127.0.0.1:8080/api/v1/auth/login"
        );

        let session = StoredSession {
            base_url: "http://127.0.0.1:8080".to_string(),
            access_token: "icepear.tok.sig".to_string(),
            user: UserProfile {
                id: Uuid::nil(),
                name: "Owner".to_string(),
                email: "owner@icepear.local".to_string(),
                target_band: 8.0,
                progress: UserProgressSummary::default(),
            },
        };
        let path = std::env::temp_dir().join(format!("icepear-sess-{}.json", Uuid::new_v4()));
        save_session_to_path(&session, &path).expect("save session");
        let loaded = load_session_from_path(&path).expect("load session");
        assert_eq!(loaded, session);
        let _ = fs::remove_file(&path);
    }
}
