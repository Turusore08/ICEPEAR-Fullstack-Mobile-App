//! Infrastructure layer adapters for `crates/backend` (PostgreSQL, Media Proxy/Cache, Security).
//!
//! Organizes concrete I/O implementations behind domain ports (`AuthStore`, `AttemptStore`,
//! `WritingStore`, `MediaSource`) per `docs/SYSTEM_DESIGN.md`.

pub mod media;

pub use crate::auth::{PgAuthStore, TokenService};
pub use crate::routes::attempts::PgAttemptStore;
pub use crate::routes::writing::PgWritingStore;
pub use media::{DiskCachedMediaSource, GoogleDriveMediaSource};
