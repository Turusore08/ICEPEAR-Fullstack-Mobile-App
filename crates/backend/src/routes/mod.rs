pub mod attempts;
pub mod auth;
pub mod media;
pub mod suites;
pub mod writing;

pub use attempts::attempts_router;
pub use auth::auth_router;
pub use media::media_router;
pub use suites::suites_router;
pub use writing::writing_router;
