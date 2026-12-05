use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use thiserror::Error;
use uuid::Uuid;

use crate::config::{AppConfig, OwnerSeedConfig};

/// Embedded PostgreSQL schema migrations from `crates/backend/migrations/`.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Database, migration, and password-hashing errors.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("database query or connection error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("database migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("password hashing failed: {0}")]
    PasswordHash(String),
}

/// Summary of the single-user owner record in PostgreSQL `users`.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnerRecord {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub target_band: f32,
}

/// Outcome returned by the idempotent single-user owner seeder.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnerSeedOutcome {
    Created(OwnerRecord),
    AlreadyExists(OwnerRecord),
}

/// Hashes a plaintext password using Argon2id with a cryptographically random salt.
pub fn hash_password(plain: &str) -> Result<String, DbError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| DbError::PasswordHash(err.to_string()))
}

/// Verifies a plaintext password against a stored Argon2 PHC hash string.
pub fn verify_password(plain: &str, phc_hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(phc_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed_hash)
        .is_ok()
}

/// Opens a PostgreSQL connection pool from `database_url`.
pub async fn connect_pool(database_url: &str) -> Result<PgPool, DbError> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
        .map_err(DbError::from)
}

/// Runs all pending SQLx PostgreSQL migrations in `crates/backend/migrations/`.
pub async fn run_migrations(pool: &PgPool) -> Result<(), DbError> {
    MIGRATOR.run(pool).await.map_err(DbError::from)
}

/// Idempotently seeds the single owner account from [`OwnerSeedConfig`].
///
/// If an account with `owner.email` already exists, it is left untouched and returned
/// inside [`OwnerSeedOutcome::AlreadyExists`].
pub async fn seed_owner(
    pool: &PgPool,
    owner: &OwnerSeedConfig,
) -> Result<OwnerSeedOutcome, DbError> {
    if let Some(existing) = find_owner_by_email(pool, &owner.email).await? {
        return Ok(OwnerSeedOutcome::AlreadyExists(existing));
    }

    let password_hash = hash_password(&owner.password)?;
    let owner_id = Uuid::new_v4();

    let inserted = sqlx::query(
        r#"
        INSERT INTO users (id, name, email, password_hash, target_band)
        VALUES ($1, $2, $3, $4, ROUND($5::numeric, 1))
        ON CONFLICT (email) DO NOTHING
        RETURNING id, name, email, target_band::real AS target_band
        "#,
    )
    .bind(owner_id)
    .bind(&owner.name)
    .bind(&owner.email)
    .bind(&password_hash)
    .bind(f64::from(owner.target_band))
    .fetch_optional(pool)
    .await?;

    if let Some(row) = inserted {
        return Ok(OwnerSeedOutcome::Created(OwnerRecord {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            email: row.try_get("email")?,
            target_band: row.try_get("target_band")?,
        }));
    }

    // Handle concurrent startup race cleanly by fetching the existing row.
    let existing = find_owner_by_email(pool, &owner.email)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    Ok(OwnerSeedOutcome::AlreadyExists(existing))
}

/// Looks up the single owner account by normalized email.
pub async fn find_owner_by_email(
    pool: &PgPool,
    email: &str,
) -> Result<Option<OwnerRecord>, DbError> {
    let row = sqlx::query(
        r#"
        SELECT id, name, email, target_band::real AS target_band
        FROM users
        WHERE email = $1
        "#,
    )
    .bind(email)
    .fetch_optional(pool)
    .await?;

    match row {
        Some(r) => Ok(Some(OwnerRecord {
            id: r.try_get("id")?,
            name: r.try_get("name")?,
            email: r.try_get("email")?,
            target_band: r.try_get("target_band")?,
        })),
        None => Ok(None),
    }
}

/// Connects to PostgreSQL, executes all migrations, and seeds the single owner account.
pub async fn bootstrap_database(config: &AppConfig) -> Result<(PgPool, OwnerSeedOutcome), DbError> {
    let pool = connect_pool(&config.database_url).await?;
    run_migrations(&pool).await?;
    let seed_outcome = seed_owner(&pool, &config.owner).await?;
    Ok((pool, seed_outcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_verifies_passwords_with_argon2id() {
        let hash_a = hash_password("icepear-owner-pass").expect("hash should succeed");
        let hash_b = hash_password("icepear-owner-pass").expect("second hash should succeed");

        assert!(hash_a.starts_with("$argon2id$"));
        assert_ne!(hash_a, hash_b, "random salts must produce unique hashes");
        assert!(verify_password("icepear-owner-pass", &hash_a));
        assert!(!verify_password("wrong-password", &hash_a));
        assert!(!verify_password("icepear-owner-pass", "not-a-valid-phc-hash"));
    }

    #[test]
    fn embeds_all_four_required_tables_and_indexes_in_migrations() {
        assert!(!MIGRATOR.migrations.is_empty());
        let combined_sql: String = MIGRATOR
            .migrations
            .iter()
            .map(|m| m.sql.as_ref())
            .collect::<Vec<_>>()
            .join("\n");

        for required_token in [
            "CREATE TABLE IF NOT EXISTS users",
            "CREATE TABLE IF NOT EXISTS attempts",
            "CREATE TABLE IF NOT EXISTS attempt_answers",
            "CREATE TABLE IF NOT EXISTS writing_submissions",
            "idx_attempts_user_test",
            "uq_attempt_question",
            "idx_writing_user_created",
        ] {
            assert!(
                combined_sql.contains(required_token),
                "migration SQL missing required token: {required_token}"
            );
        }
    }
}
