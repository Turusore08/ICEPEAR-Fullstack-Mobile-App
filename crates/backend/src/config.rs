use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use shared::DEFAULT_DATASET_RELATIVE_PATH;
use thiserror::Error;

/// Configuration loading errors for the ICEPEAR backend.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    Missing(&'static str),
    #[error("invalid value for {key}: {reason}")]
    Invalid { key: &'static str, reason: String },
}

/// Single-user owner account seed settings loaded from environment variables.
#[derive(Debug, Clone, PartialEq)]
pub struct OwnerSeedConfig {
    pub name: String,
    pub email: String,
    pub password: String,
    pub target_band: f32,
}

/// Core runtime configuration for the Laravel-for-Rust ICEPEAR backend.
#[derive(Debug, Clone, PartialEq)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub owner: OwnerSeedConfig,
    pub dataset_path: PathBuf,
    pub nlp_model_dir: PathBuf,
}

impl AppConfig {
    /// Loads configuration from process environment variables (after reading optional `.env`).
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        Self::from_lookup(|key| env::var(key).ok())
    }

    /// Loads and validates configuration from an injectable key-value lookup closure.
    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let database_url = required_non_empty(&lookup, "DATABASE_URL")?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err(ConfigError::Invalid {
                key: "DATABASE_URL",
                reason: "must start with postgres:// or postgresql://".to_string(),
            });
        }

        let owner_name = required_non_empty(&lookup, "OWNER_NAME")?;
        let owner_email = required_non_empty(&lookup, "OWNER_EMAIL")?.to_lowercase();
        if !owner_email.contains('@') {
            return Err(ConfigError::Invalid {
                key: "OWNER_EMAIL",
                reason: "must be a valid email address".to_string(),
            });
        }
        let owner_password = required_non_empty(&lookup, "OWNER_PASSWORD")?;

        let target_band = match lookup("OWNER_TARGET_BAND")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
        {
            Some(raw) => {
                let parsed: f32 = raw.parse().map_err(|_| ConfigError::Invalid {
                    key: "OWNER_TARGET_BAND",
                    reason: format!("'{raw}' is not a valid decimal band score"),
                })?;
                if !(0.0..=9.0).contains(&parsed) {
                    return Err(ConfigError::Invalid {
                        key: "OWNER_TARGET_BAND",
                        reason: "must be between 0.0 and 9.0".to_string(),
                    });
                }
                parsed
            }
            None => 7.5,
        };

        let host = lookup("HOST")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "0.0.0.0".to_string());

        let port = match lookup("PORT")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
        {
            Some(raw) => raw.parse::<u16>().map_err(|_| ConfigError::Invalid {
                key: "PORT",
                reason: format!("'{raw}' is not a valid TCP port"),
            })?,
            None => 8080,
        };

        let dataset_path = lookup("DATASET_PATH")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DATASET_RELATIVE_PATH));

        let nlp_model_dir = lookup("NLP_MODEL_DIR")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("./models"));

        Ok(Self {
            host,
            port,
            database_url,
            owner: OwnerSeedConfig {
                name: owner_name,
                email: owner_email,
                password: owner_password,
                target_band,
            },
            dataset_path,
            nlp_model_dir,
        })
    }

    /// Resolves the TCP socket bind address (`HOST:PORT`).
    pub fn bind_addr(&self) -> Result<SocketAddr, ConfigError> {
        format!("{}:{}", self.host, self.port)
            .parse()
            .map_err(|err| ConfigError::Invalid {
                key: "HOST",
                reason: format!("cannot parse bind address: {err}"),
            })
    }
}

fn required_non_empty<F>(lookup: &F, key: &'static str) -> Result<String, ConfigError>
where
    F: Fn(&str) -> Option<String>,
{
    lookup(key)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .ok_or(ConfigError::Missing(key))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn valid_env() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            (
                "DATABASE_URL",
                "postgres://postgres:postgres@localhost:5432/icepear",
            ),
            ("OWNER_NAME", "Arya"),
            ("OWNER_EMAIL", "Owner@Icepear.Local"),
            ("OWNER_PASSWORD", "super-secret-pass"),
        ])
    }

    #[test]
    fn loads_valid_config_with_safe_defaults() {
        let env = valid_env();
        let cfg = AppConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()))
            .expect("valid config should parse");

        assert_eq!(cfg.host, "0.0.0.0");
        assert_eq!(cfg.port, 8080);
        assert_eq!(cfg.owner.name, "Arya");
        assert_eq!(cfg.owner.email, "owner@icepear.local");
        assert_eq!(cfg.owner.target_band, 7.5);
        assert_eq!(
            cfg.dataset_path,
            PathBuf::from(DEFAULT_DATASET_RELATIVE_PATH)
        );
        assert_eq!(cfg.nlp_model_dir, PathBuf::from("./models"));
        assert_eq!(cfg.bind_addr().expect("bind addr").port(), 8080);
    }

    #[test]
    fn rejects_missing_or_invalid_fields() {
        let mut missing_db = valid_env();
        missing_db.remove("DATABASE_URL");
        assert_eq!(
            AppConfig::from_lookup(|k| missing_db.get(k).map(|v| (*v).to_string())),
            Err(ConfigError::Missing("DATABASE_URL"))
        );

        let mut bad_url = valid_env();
        bad_url.insert("DATABASE_URL", "mysql://localhost/icepear");
        assert!(matches!(
            AppConfig::from_lookup(|k| bad_url.get(k).map(|v| (*v).to_string())),
            Err(ConfigError::Invalid {
                key: "DATABASE_URL",
                ..
            })
        ));

        let mut bad_email = valid_env();
        bad_email.insert("OWNER_EMAIL", "not-an-email");
        assert!(matches!(
            AppConfig::from_lookup(|k| bad_email.get(k).map(|v| (*v).to_string())),
            Err(ConfigError::Invalid {
                key: "OWNER_EMAIL",
                ..
            })
        ));

        let mut bad_port = valid_env();
        bad_port.insert("PORT", "abc");
        assert!(matches!(
            AppConfig::from_lookup(|k| bad_port.get(k).map(|v| (*v).to_string())),
            Err(ConfigError::Invalid { key: "PORT", .. })
        ));
    }
}
