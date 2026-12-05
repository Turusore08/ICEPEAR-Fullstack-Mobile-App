use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header::{ACCEPT_RANGES, CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde::Deserialize;
use shared::error_codes;
use thiserror::Error;
use tokio::fs;

use crate::auth::{api_error_response, BoxFuture};
use crate::state::AppState;

const CACHE_CONTROL_VALUE: &str = "public, max-age=86400, immutable";

/// Media asset kind served by `/api/media/{drive_id}?kind=audio|image`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Audio,
    Image,
}

impl MediaKind {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.eq_ignore_ascii_case("audio") {
            Some(Self::Audio)
        } else if raw.eq_ignore_ascii_case("image") {
            Some(Self::Image)
        } else {
            None
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Image => "image",
        }
    }

    pub const fn default_content_type(self) -> &'static str {
        match self {
            Self::Audio => "audio/mpeg",
            Self::Image => "image/png",
        }
    }
}

/// Inclusive byte range `[start, end]` resolved against a payload length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    pub start: usize,
    pub end: usize,
}

impl ByteRange {
    pub const fn len(self) -> usize {
        self.end - self.start + 1
    }

    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// Errors produced when parsing HTTP `Range` headers.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RangeError {
    #[error("range header syntax is invalid")]
    InvalidSyntax,
    #[error("requested range is not satisfiable")]
    NotSatisfiable,
}

/// Media retrieval errors.
#[derive(Debug, Error)]
pub enum MediaError {
    #[error("media asset not found")]
    NotFound,
    #[error("upstream media fetch failed: {0}")]
    Upstream(String),
}

/// Fetched binary media payload and resolved MIME content type.
#[derive(Debug, Clone)]
pub struct MediaPayload {
    pub bytes: Vec<u8>,
    pub content_type: String,
}

/// Abstraction for fetching media bytes by Google Drive ID (supports upstream proxy & mocks).
pub trait MediaSource: Send + Sync {
    fn fetch<'a>(
        &'a self,
        drive_id: &'a str,
        kind: MediaKind,
    ) -> BoxFuture<'a, Result<MediaPayload, MediaError>>;
}

/// Production Google Drive media proxy source with optional local disk caching.
#[derive(Clone)]
pub struct GoogleDriveMediaSource {
    client: reqwest::Client,
    cache_dir: Option<PathBuf>,
}

impl GoogleDriveMediaSource {
    pub fn new(cache_dir: Option<PathBuf>) -> Self {
        Self {
            client: reqwest::Client::new(),
            cache_dir,
        }
    }

    /// Reads optional `MEDIA_CACHE_DIR` from environment; returns `None` if unset/empty.
    pub fn from_env() -> Self {
        let cache_dir = std::env::var("MEDIA_CACHE_DIR")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        Self::new(cache_dir)
    }

    fn cache_path(&self, drive_id: &str, kind: MediaKind) -> Option<PathBuf> {
        self.cache_dir
            .as_ref()
            .map(|dir| dir.join(format!("{}_{}.bin", kind.as_str(), drive_id)))
    }
}

impl MediaSource for GoogleDriveMediaSource {
    fn fetch<'a>(
        &'a self,
        drive_id: &'a str,
        kind: MediaKind,
    ) -> BoxFuture<'a, Result<MediaPayload, MediaError>> {
        Box::pin(async move {
            if let Some(path) = self.cache_path(drive_id, kind) {
                if let Ok(bytes) = fs::read(&path).await {
                    let content_type = infer_content_type(&bytes, kind, None);
                    return Ok(MediaPayload {
                        bytes,
                        content_type,
                    });
                }
            }

            let url = format!("https://drive.google.com/uc?export=download&id={drive_id}");
            let response = self
                .client
                .get(&url)
                .send()
                .await
                .map_err(|err| MediaError::Upstream(err.to_string()))?;

            if response.status() == reqwest::StatusCode::NOT_FOUND {
                return Err(MediaError::NotFound);
            }
            if !response.status().is_success() {
                return Err(MediaError::Upstream(format!(
                    "upstream returned HTTP {}",
                    response.status()
                )));
            }

            let upstream_ct = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(ToString::to_string);

            let bytes = response
                .bytes()
                .await
                .map_err(|err| MediaError::Upstream(err.to_string()))?
                .to_vec();

            if let Some(path) = self.cache_path(drive_id, kind) {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent).await;
                }
                let _ = fs::write(&path, &bytes).await;
            }

            let content_type = infer_content_type(&bytes, kind, upstream_ct.as_deref());
            Ok(MediaPayload {
                bytes,
                content_type,
            })
        })
    }
}

/// Optional disk-caching decorator wrapping any [`MediaSource`] (useful for testing & proxies).
#[derive(Clone)]
pub struct DiskCachedMediaSource {
    inner: Arc<dyn MediaSource>,
    cache_dir: PathBuf,
}

impl DiskCachedMediaSource {
    pub fn new(inner: Arc<dyn MediaSource>, cache_dir: PathBuf) -> Self {
        Self { inner, cache_dir }
    }

    fn cache_path(&self, drive_id: &str, kind: MediaKind) -> PathBuf {
        self.cache_dir
            .join(format!("{}_{}.bin", kind.as_str(), drive_id))
    }
}

impl MediaSource for DiskCachedMediaSource {
    fn fetch<'a>(
        &'a self,
        drive_id: &'a str,
        kind: MediaKind,
    ) -> BoxFuture<'a, Result<MediaPayload, MediaError>> {
        Box::pin(async move {
            let path = self.cache_path(drive_id, kind);
            if let Ok(bytes) = fs::read(&path).await {
                let content_type = infer_content_type(&bytes, kind, None);
                return Ok(MediaPayload {
                    bytes,
                    content_type,
                });
            }

            let payload = self.inner.fetch(drive_id, kind).await?;
            let _ = fs::create_dir_all(&self.cache_dir).await;
            let _ = fs::write(&path, &payload.bytes).await;
            Ok(payload)
        })
    }
}

/// Validates a Google Drive file ID strictly (`[A-Za-z0-9_-]{8,128}`) to prevent SSRF/path traversal.
pub fn is_valid_drive_id(drive_id: &str) -> bool {
    let len = drive_id.len();
    (8..=128).contains(&len)
        && drive_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Infers MIME type from binary magic headers, upstream content-type, or [`MediaKind`] default.
pub fn infer_content_type(
    bytes: &[u8],
    kind: MediaKind,
    upstream_ct: Option<&str>,
) -> String {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return "image/png".to_string();
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "image/jpeg".to_string();
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp".to_string();
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return "audio/wav".to_string();
    }
    if bytes.starts_with(b"OggS") {
        return "audio/ogg".to_string();
    }
    if bytes.starts_with(b"ID3") || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0) {
        return "audio/mpeg".to_string();
    }

    if let Some(ct) = upstream_ct {
        let base = ct.split(';').next().unwrap_or("").trim();
        if (kind == MediaKind::Audio && base.starts_with("audio/"))
            || (kind == MediaKind::Image && base.starts_with("image/"))
        {
            return base.to_string();
        }
    }

    kind.default_content_type().to_string()
}

/// Parses a single RFC 9110 HTTP `Range: bytes=...` header against `total_len`.
pub fn parse_byte_range(header: &str, total_len: usize) -> Result<ByteRange, RangeError> {
    if total_len == 0 {
        return Err(RangeError::NotSatisfiable);
    }

    let spec = header
        .trim()
        .strip_prefix("bytes=")
        .ok_or(RangeError::InvalidSyntax)?
        .trim();

    // Multi-range requests are rejected cleanly with InvalidSyntax so clients fall back cleanly.
    if spec.contains(',') {
        return Err(RangeError::InvalidSyntax);
    }

    let (start_str, end_str) = spec.split_once('-').ok_or(RangeError::InvalidSyntax)?;

    if start_str.is_empty() {
        // Suffix byte range: `bytes=-N`
        let suffix_len: usize = end_str.parse().map_err(|_| RangeError::InvalidSyntax)?;
        if suffix_len == 0 {
            return Err(RangeError::NotSatisfiable);
        }
        let start = total_len.saturating_sub(suffix_len);
        return Ok(ByteRange {
            start,
            end: total_len - 1,
        });
    }

    let start: usize = start_str.parse().map_err(|_| RangeError::InvalidSyntax)?;
    if start >= total_len {
        return Err(RangeError::NotSatisfiable);
    }

    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        let parsed_end: usize = end_str.parse().map_err(|_| RangeError::InvalidSyntax)?;
        if parsed_end < start {
            return Err(RangeError::NotSatisfiable);
        }
        parsed_end.min(total_len - 1)
    };

    Ok(ByteRange { start, end })
}

#[derive(Debug, Default, Deserialize)]
pub struct MediaQuery {
    pub kind: Option<String>,
}

/// Mounts `GET /api/media/{drive_id}?kind=audio|image` with HTTP 206 Range streaming.
pub fn media_router(state: AppState) -> Router {
    Router::new()
        .route("/api/media/{drive_id}", get(media_proxy_handler))
        .with_state(state)
}

async fn media_proxy_handler(
    State(state): State<AppState>,
    Path(drive_id): Path<String>,
    Query(query): Query<MediaQuery>,
    headers: HeaderMap,
) -> Response {
    if !is_valid_drive_id(&drive_id) {
        return api_error_response(
            StatusCode::BAD_REQUEST,
            error_codes::VALIDATION_ERROR,
            "Invalid Google Drive media identifier",
        );
    }

    let kind = match query.kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match MediaKind::parse(raw) {
            Some(k) => k,
            None => {
                return api_error_response(
                    StatusCode::BAD_REQUEST,
                    error_codes::VALIDATION_ERROR,
                    format!("Invalid media kind '{raw}'. Expected 'audio' or 'image'."),
                );
            }
        },
        None => MediaKind::Image,
    };

    let payload = match state.media.fetch(&drive_id, kind).await {
        Ok(p) => p,
        Err(MediaError::NotFound) => {
            return api_error_response(
                StatusCode::NOT_FOUND,
                error_codes::MEDIA_UNAVAILABLE,
                format!("Media asset '{drive_id}' was not found"),
            );
        }
        Err(MediaError::Upstream(msg)) => {
            return api_error_response(
                StatusCode::BAD_GATEWAY,
                error_codes::MEDIA_UNAVAILABLE,
                format!("Upstream media proxy error: {msg}"),
            );
        }
    };

    let total_len = payload.bytes.len();

    if let Some(range_raw) = headers.get(RANGE).and_then(|v| v.to_str().ok()) {
        match parse_byte_range(range_raw, total_len) {
            Ok(range) => {
                let slice = payload.bytes[range.start..=range.end].to_vec();
                let mut res = Response::new(Body::from(slice));
                *res.status_mut() = StatusCode::PARTIAL_CONTENT;
                let res_headers = res.headers_mut();
                set_common_media_headers(res_headers, &payload.content_type, range.len());
                if let Ok(cr) = HeaderValue::from_str(&format!(
                    "bytes {}-{}/{}",
                    range.start, range.end, total_len
                )) {
                    res_headers.insert(CONTENT_RANGE, cr);
                }
                return res;
            }
            Err(_) => {
                let mut res = Response::new(Body::empty());
                *res.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
                if let Ok(cr) = HeaderValue::from_str(&format!("bytes */{total_len}")) {
                    res.headers_mut().insert(CONTENT_RANGE, cr);
                }
                res.headers_mut()
                    .insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                return res;
            }
        }
    }

    let mut res = Response::new(Body::from(payload.bytes));
    *res.status_mut() = StatusCode::OK;
    set_common_media_headers(res.headers_mut(), &payload.content_type, total_len);
    res
}

fn set_common_media_headers(headers: &mut HeaderMap, content_type: &str, content_length: usize) {
    if let Ok(ct) = HeaderValue::from_str(content_type) {
        headers.insert(CONTENT_TYPE, ct);
    }
    headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(CACHE_CONTROL_VALUE));
    if let Ok(cl) = HeaderValue::from_str(&content_length.to_string()) {
        headers.insert(CONTENT_LENGTH, cl);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::body::to_bytes;
    use axum::http::{Method, Request};
    use shared::{ApiErrorEnvelope, NormalizedDataset, UserProfile};
    use tower::ServiceExt;
    use uuid::Uuid;

    use super::*;
    use crate::auth::{AuthState, AuthStore, AuthUserRow, TokenService};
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

    struct MockMediaSource {
        calls: AtomicUsize,
    }

    impl MediaSource for MockMediaSource {
        fn fetch<'a>(
            &'a self,
            drive_id: &'a str,
            kind: MediaKind,
        ) -> BoxFuture<'a, Result<MediaPayload, MediaError>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let id = drive_id.to_string();
            Box::pin(async move {
                match (id.as_str(), kind) {
                    ("1AudioSampleDriveId99", MediaKind::Audio) => Ok(MediaPayload {
                        bytes: b"ID3_0123456789ABCDEF".to_vec(),
                        content_type: "audio/mpeg".to_string(),
                    }),
                    ("1ImageSampleDriveId99", MediaKind::Image) => Ok(MediaPayload {
                        bytes: vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
                        content_type: "image/png".to_string(),
                    }),
                    _ => Err(MediaError::NotFound),
                }
            })
        }
    }

    fn test_media_app(source: Arc<dyn MediaSource>) -> Router {
        let auth = AuthState::new(
            Arc::new(DummyAuthStore),
            Arc::new(TokenService::ephemeral(3600)),
        );
        let bank = Arc::new(QuestionBankCache::from_dataset(NormalizedDataset {
            generated_at: "2026-01-01T00:00:00Z".to_string(),
            total_rows_processed: 0,
            suites: Vec::new(),
        }));
        media_router(AppState::with_media(auth, bank, source))
    }

    #[test]
    fn parses_valid_and_invalid_byte_ranges() {
        assert_eq!(
            parse_byte_range("bytes=0-9", 20),
            Ok(ByteRange { start: 0, end: 9 })
        );
        assert_eq!(
            parse_byte_range("bytes=10-", 20),
            Ok(ByteRange { start: 10, end: 19 })
        );
        assert_eq!(
            parse_byte_range("bytes=-5", 20),
            Ok(ByteRange { start: 15, end: 19 })
        );
        assert_eq!(
            parse_byte_range("bytes=15-999", 20),
            Ok(ByteRange { start: 15, end: 19 })
        );
        assert_eq!(
            parse_byte_range("bytes=25-30", 20),
            Err(RangeError::NotSatisfiable)
        );
        assert_eq!(
            parse_byte_range("bytes=10-5", 20),
            Err(RangeError::NotSatisfiable)
        );
        assert_eq!(
            parse_byte_range("items=0-5", 20),
            Err(RangeError::InvalidSyntax)
        );
    }

    #[test]
    fn validates_drive_ids_against_path_traversal_and_injection() {
        assert!(is_valid_drive_id("1b2rxhI7Oe41HFPa5Gm6z2m7_jnFULzYi"));
        assert!(!is_valid_drive_id("../etc/passwd"));
        assert!(!is_valid_drive_id("short"));
        assert!(!is_valid_drive_id("bad?query=1"));
    }

    #[tokio::test]
    async fn streams_audio_with_200_206_416_and_serves_images_with_cache_headers() {
        let source = Arc::new(MockMediaSource {
            calls: AtomicUsize::new(0),
        });
        let app = test_media_app(source);

        // Full 200 OK audio response.
        let full_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/media/1AudioSampleDriveId99?kind=audio")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(full_res.status(), StatusCode::OK);
        assert_eq!(full_res.headers().get(CONTENT_TYPE).unwrap(), "audio/mpeg");
        assert_eq!(full_res.headers().get(ACCEPT_RANGES).unwrap(), "bytes");
        assert!(full_res.headers().get(CACHE_CONTROL).is_some());
        let full_body = to_bytes(full_res.into_body(), 1024).await.expect("bytes");
        assert_eq!(&full_body[..], b"ID3_0123456789ABCDEF");

        // Partial 206 Range seek response.
        let range_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/media/1AudioSampleDriveId99?kind=audio")
                    .header(RANGE, "bytes=4-9")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(range_res.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            range_res.headers().get(CONTENT_RANGE).unwrap(),
            "bytes 4-9/20"
        );
        assert_eq!(range_res.headers().get(CONTENT_LENGTH).unwrap(), "6");
        let partial_body = to_bytes(range_res.into_body(), 1024).await.expect("bytes");
        assert_eq!(&partial_body[..], b"012345");

        // Out-of-bounds Range -> 416 Range Not Satisfiable.
        let oob_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/media/1AudioSampleDriveId99?kind=audio")
                    .header(RANGE, "bytes=500-600")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(oob_res.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(oob_res.headers().get(CONTENT_RANGE).unwrap(), "bytes */20");

        // Image fetch with PNG header.
        let img_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/media/1ImageSampleDriveId99?kind=image")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(img_res.status(), StatusCode::OK);
        assert_eq!(img_res.headers().get(CONTENT_TYPE).unwrap(), "image/png");

        // Unknown asset -> 404 ApiErrorEnvelope.
        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/media/MissingDriveId9999?kind=audio")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        let env: ApiErrorEnvelope = serde_json::from_slice(
            &to_bytes(missing.into_body(), 1024).await.expect("bytes"),
        )
        .expect("error json");
        assert_eq!(env.error.code, error_codes::MEDIA_UNAVAILABLE);

        // Invalid kind -> 400 ApiErrorEnvelope.
        let bad_kind = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/media/1AudioSampleDriveId99?kind=video")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("res");
        assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn local_disk_cache_avoids_duplicate_upstream_fetches() {
        let upstream = Arc::new(MockMediaSource {
            calls: AtomicUsize::new(0),
        });
        let temp_dir =
            std::env::temp_dir().join(format!("icepear-media-cache-{}", Uuid::new_v4()));
        let cached = Arc::new(DiskCachedMediaSource::new(upstream.clone(), temp_dir.clone()));

        let first = cached
            .fetch("1AudioSampleDriveId99", MediaKind::Audio)
            .await
            .expect("first fetch");
        let second = cached
            .fetch("1AudioSampleDriveId99", MediaKind::Audio)
            .await
            .expect("second fetch from disk cache");

        assert_eq!(first.bytes, second.bytes);
        assert_eq!(second.content_type, "audio/mpeg");
        assert_eq!(upstream.calls.load(Ordering::SeqCst), 1);

        let _ = fs::remove_dir_all(&temp_dir).await;
    }
}
