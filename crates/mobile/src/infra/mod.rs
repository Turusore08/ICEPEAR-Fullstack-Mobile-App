//! Infrastructure layer adapters for `crates/mobile` (Dioxus Mobile).
//!
//! Organizes concrete platform/network/storage implementations per `docs/SYSTEM_DESIGN.md`:
//! - `api`: HTTP REST client + local session & A4 PDF file storage
//! - `embedded_bank`: Embedded 48-suite Cambridge 16-19 repository
//! - `offline_media`: Android APK `AssetManager` `/offline-media/*` handler (HTTP 206 Range)
//! - `media_resolver`: Dual-mode (`OfflineStandalone` vs `BackendSynced`) media routing

pub mod media_resolver;

#[allow(unused_imports)]
pub use crate::api::{
    clear_session, default_api_base_url, load_session, save_exported_pdf, ApiClient, StoredSession,
};
#[allow(unused_imports)]
pub use crate::embedded_bank::{
    embedded_public_suite, embedded_suite_summaries, grade_embedded_suite,
};
#[allow(unused_imports)]
pub use crate::offline_media::{
    parse_dataset_media_ref, read_offline_image_bytes, use_offline_media_handler,
};
#[allow(unused_imports)]
pub use media_resolver::{effective_media_base_url, MediaMode};
