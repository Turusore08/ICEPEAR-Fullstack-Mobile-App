use std::path::PathBuf;
use std::sync::Arc;

use tokio::fs;

use crate::auth::BoxFuture;
use crate::routes::media::{infer_content_type, MediaError, MediaKind, MediaPayload, MediaSource};

/// Production Google Drive media proxy source with optional local disk caching.
///
/// Uses `drive.usercontent.google.com/download` so large IELTS Listening WAVs (>25 MB)
/// stream directly without hitting Google Drive's HTML virus-scan confirmation page.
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

            let url = format!(
                "https://drive.usercontent.google.com/download?id={drive_id}&export=download"
            );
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
