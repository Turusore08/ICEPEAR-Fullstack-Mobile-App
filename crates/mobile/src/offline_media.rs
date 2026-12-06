use dioxus::mobile::wry::http::{header, Response, StatusCode};
use dioxus::mobile::{use_asset_handler, AssetRequest, RequestAsyncResponder};
use dioxus::prelude::*;

/// URL path prefix handled by the in-app offline media asset protocol.
pub const OFFLINE_MEDIA_ROUTE_PREFIX: &str = "offline-media";

/// Extracts a safe Google Drive ID and media kind (`"audio"` or `"image"`) from `/api/media/<id>?kind=...`.
pub fn parse_dataset_media_ref(path: &str) -> Option<(String, bool)> {
    let trimmed = path.trim();
    let without_prefix = trimmed
        .strip_prefix("/api/media/")
        .or_else(|| trimmed.strip_prefix("api/media/"))?;
    let (raw_id, raw_query) = match without_prefix.split_once('?') {
        Some((id, query)) => (id, query),
        None => (without_prefix, ""),
    };
    let drive_id = raw_id.trim();
    if !is_safe_media_token(drive_id) {
        return None;
    }
    let is_audio = raw_query
        .split('&')
        .any(|pair| pair.eq_ignore_ascii_case("kind=audio"));
    Some((drive_id.to_string(), is_audio))
}

/// Validates that an asset filename/ID token contains only safe ASCII characters (no path traversal).
fn is_safe_media_token(token: &str) -> bool {
    !token.is_empty()
        && !token.contains("..")
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Maps `/offline-media/audio/<id>.ogg` or `/offline-media/image/<id>` to a safe APK asset path
/// (`/assets/offline_media/...`).
pub fn resolve_apk_asset_subpath(uri_path: &str) -> Option<String> {
    let trimmed = uri_path.trim_start_matches('/');
    let rest = trimmed.strip_prefix("offline-media/")?;
    let (folder, file_name) = rest.split_once('/')?;
    if !matches!(folder, "audio" | "image") || !is_safe_media_token(file_name) {
        return None;
    }
    Some(format!("/assets/offline_media/{folder}/{file_name}"))
}

/// Detects exact media MIME type from file magic bytes with extension fallback.
pub fn sniff_media_mime(bytes: &[u8], path: &str) -> &'static str {
    if bytes.starts_with(b"OggS") {
        return "audio/ogg";
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return "image/png";
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "image/jpeg";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp";
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        return "audio/wav";
    }
    if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
    {
        return "audio/mpeg";
    }

    if path.ends_with(".ogg") {
        "audio/ogg"
    } else if path.ends_with(".mp3") {
        "audio/mpeg"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        "image/jpeg"
    } else if path.ends_with(".webp") {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

/// Parses an HTTP `Range: bytes=...` header into an inclusive `(start, end)` byte range.
pub fn parse_byte_range(header_val: &str, total_len: usize) -> Result<(usize, usize), ()> {
    if total_len == 0 {
        return Err(());
    }
    let spec = header_val
        .trim()
        .strip_prefix("bytes=")
        .ok_or(())?
        .split(',')
        .next()
        .ok_or(())?
        .trim();
    let (start_str, end_str) = spec.split_once('-').ok_or(())?;

    if start_str.is_empty() {
        let suffix: usize = end_str.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = total_len.saturating_sub(suffix);
        Ok((start, total_len - 1))
    } else {
        let start: usize = start_str.parse().map_err(|_| ())?;
        if start >= total_len {
            return Err(());
        }
        let end = if end_str.is_empty() {
            total_len - 1
        } else {
            let parsed_end: usize = end_str.parse().map_err(|_| ())?;
            if parsed_end < start {
                return Err(());
            }
            parsed_end.min(total_len - 1)
        };
        Ok((start, end))
    }
}

/// Builds an HTTP `200`, `206`, or `416` media response suitable for Android WebView `<audio>` and `<img>`.
pub fn build_media_http_response(
    bytes: Vec<u8>,
    mime_type: &'static str,
    range_header: Option<&str>,
) -> Response<Vec<u8>> {
    let total = bytes.len();
    if let Some(raw_range) = range_header {
        match parse_byte_range(raw_range, total) {
            Ok((start, end)) => {
                let slice = bytes[start..=end].to_vec();
                return Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_TYPE, mime_type)
                    .header(header::ACCEPT_RANGES, "bytes")
                    .header(
                        header::CONTENT_RANGE,
                        format!("bytes {start}-{end}/{total}"),
                    )
                    .header(header::CONTENT_LENGTH, slice.len().to_string())
                    .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(slice)
                    .unwrap();
            }
            Err(()) => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{total}"))
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(Vec::new())
                    .unwrap();
            }
        }
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime_type)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total.to_string())
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(bytes)
        .unwrap()
}

/// Reads an offline bundled image directly from APK assets (or local `offline-media/` fallback on desktop)
/// so Writing A4 PDF export embeds Task 1 charts with zero internet access.
pub async fn read_offline_image_bytes(drive_id: &str) -> Option<Vec<u8>> {
    if !is_safe_media_token(drive_id) {
        return None;
    }
    let asset_path = format!("/assets/offline_media/image/{drive_id}");
    if let Ok(bytes) = dioxus::asset_resolver::read_asset_bytes(&asset_path).await {
        if !bytes.is_empty() {
            return Some(bytes);
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let dev_path = std::path::PathBuf::from("offline-media/image").join(drive_id);
        if let Ok(bytes) = std::fs::read(dev_path) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

/// Registers the `/offline-media/*` WebView asset handler once in `App` so all bundled audio
/// (`audio/ogg` with HTTP 206 seeking) and images (`image/png|jpeg|webp`) load 100% offline.
pub fn use_offline_media_handler() {
    use_asset_handler(
        OFFLINE_MEDIA_ROUTE_PREFIX,
        move |request: AssetRequest, responder: RequestAsyncResponder| {
            let uri_path = request.uri().path().to_string();
            let range_header = request
                .headers()
                .get(header::RANGE)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);

            let Some(asset_path) = resolve_apk_asset_subpath(&uri_path) else {
                responder.respond(
                    Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .body(b"Offline media not found".to_vec())
                        .unwrap(),
                );
                return;
            };

            spawn(async move {
                let bytes = match dioxus::asset_resolver::read_asset_bytes(&asset_path).await {
                    Ok(b) if !b.is_empty() => Some(b),
                    _ => {
                        #[cfg(not(target_os = "android"))]
                        {
                            let rel = asset_path.trim_start_matches("/assets/offline_media/");
                            std::fs::read(std::path::PathBuf::from("offline-media").join(rel))
                                .ok()
                                .filter(|b| !b.is_empty())
                        }
                        #[cfg(target_os = "android")]
                        {
                            None
                        }
                    }
                };

                match bytes {
                    Some(data) => {
                        let mime = sniff_media_mime(&data, &asset_path);
                        let resp =
                            build_media_http_response(data, mime, range_header.as_deref());
                        responder.respond(resp);
                    }
                    None => {
                        responder.respond(
                            Response::builder()
                                .status(StatusCode::NOT_FOUND)
                                .body(b"Offline media missing from bundle".to_vec())
                                .unwrap(),
                        );
                    }
                }
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_safe_apk_asset_subpaths_and_blocks_traversal() {
        assert_eq!(
            resolve_apk_asset_subpath("/offline-media/audio/1Kmj9yXenFxxBtA8zWc-VWVVEE8mPrHdV.ogg"),
            Some("/assets/offline_media/audio/1Kmj9yXenFxxBtA8zWc-VWVVEE8mPrHdV.ogg".to_string())
        );
        assert_eq!(
            resolve_apk_asset_subpath("/offline-media/image/1WLOd0vA7c3xQxsXtiZBN2gxz4hV84FlG"),
            Some("/assets/offline_media/image/1WLOd0vA7c3xQxsXtiZBN2gxz4hV84FlG".to_string())
        );
        assert_eq!(resolve_apk_asset_subpath("/offline-media/audio/../secret"), None);
        assert_eq!(resolve_apk_asset_subpath("/offline-media/other/file.ogg"), None);
    }

    #[test]
    fn sniffs_ogg_png_jpeg_and_builds_200_206_416_responses() {
        assert_eq!(sniff_media_mime(b"OggS\x00\x02", "track.ogg"), "audio/ogg");
        assert_eq!(
            sniff_media_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], "chart"),
            "image/png"
        );
        assert_eq!(sniff_media_mime(&[0xFF, 0xD8, 0xFF, 0xE0], "photo"), "image/jpeg");

        let payload = b"OggS0123456789".to_vec();
        let full = build_media_http_response(payload.clone(), "audio/ogg", None);
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(full.body().len(), payload.len());
        assert_eq!(full.headers().get(header::ACCEPT_RANGES).unwrap(), "bytes");

        let partial = build_media_http_response(payload.clone(), "audio/ogg", Some("bytes=0-3"));
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(partial.body(), b"OggS");
        assert_eq!(
            partial.headers().get(header::CONTENT_RANGE).unwrap(),
            "bytes 0-3/14"
        );

        let invalid = build_media_http_response(payload, "audio/ogg", Some("bytes=99-120"));
        assert_eq!(invalid.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    }
}
