use crate::api::StoredSession;

/// Active media resolution mode for the current practice session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaMode {
    /// Serve all 63 audio tracks and 20 images directly from the APK (`/offline-media/*`).
    OfflineStandalone,
    /// Stream media through the authenticated backend proxy (`/api/media/*`).
    BackendSynced,
}

/// Resolves the effective `media_base_url` for a suite.
///
/// Even when a saved [`StoredSession`] exists, if the suite was loaded from the
/// embedded fallback (`using_embedded_fallback == true`, e.g., backend unreachable),
/// this returns `None` so audio and images resolve to `/offline-media/*` instead of
/// hitting a dead backend server.
pub fn effective_media_base_url(
    session: Option<&StoredSession>,
    using_embedded_fallback: bool,
) -> Option<String> {
    if using_embedded_fallback {
        return None;
    }
    session.map(|s| s.base_url.clone())
}

/// Returns the active [`MediaMode`] corresponding to [`effective_media_base_url`].
#[allow(dead_code)]
pub fn resolve_media_mode(
    session: Option<&StoredSession>,
    using_embedded_fallback: bool,
) -> MediaMode {
    if effective_media_base_url(session, using_embedded_fallback).is_some() {
        MediaMode::BackendSynced
    } else {
        MediaMode::OfflineStandalone
    }
}

#[cfg(test)]
mod tests {
    use shared::{UserProfile, UserProgressSummary};
    use uuid::Uuid;

    use super::*;

    fn sample_session() -> StoredSession {
        StoredSession {
            base_url: "http://192.168.1.10:8080".to_string(),
            access_token: "icepear.tok.sig".to_string(),
            user: UserProfile {
                id: Uuid::nil(),
                name: "Owner".to_string(),
                email: "owner@icepear.local".to_string(),
                target_band: 8.0,
                progress: UserProgressSummary::default(),
            },
        }
    }

    #[test]
    fn switches_to_offline_media_when_embedded_fallback_is_active() {
        let sess = sample_session();
        assert_eq!(
            effective_media_base_url(Some(&sess), false).as_deref(),
            Some("http://192.168.1.10:8080")
        );
        assert_eq!(resolve_media_mode(Some(&sess), false), MediaMode::BackendSynced);

        // Backend unreachable -> fallback active -> must use offline APK assets.
        assert_eq!(effective_media_base_url(Some(&sess), true), None);
        assert_eq!(
            resolve_media_mode(Some(&sess), true),
            MediaMode::OfflineStandalone
        );
        assert_eq!(effective_media_base_url(None, false), None);
    }
}
