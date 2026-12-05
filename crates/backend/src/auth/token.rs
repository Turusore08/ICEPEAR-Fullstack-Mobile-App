use argon2::password_hash::rand_core::{OsRng, RngCore};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;
use uuid::Uuid;

use super::AuthenticatedUser;

type HmacSha256 = Hmac<Sha256>;

const TOKEN_PREFIX: &str = "icepear";

/// Default Bearer token lifetime (24 hours).
pub const DEFAULT_TOKEN_TTL_SECS: u64 = 86_400;

/// Token signing and verification errors.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TokenError {
    #[error("token format is invalid")]
    Malformed,
    #[error("token signature is invalid")]
    InvalidSignature,
    #[error("token has expired")]
    Expired,
    #[error("token payload encoding failed")]
    Encoding,
}

#[derive(Debug, Serialize, Deserialize)]
struct TokenClaims {
    sub: Uuid,
    email: String,
    exp: i64,
}

/// Stateless HMAC-SHA256 Bearer token issuer and verifier for single-user authentication.
#[derive(Debug, Clone)]
pub struct TokenService {
    secret: Vec<u8>,
    ttl_secs: u64,
}

impl TokenService {
    /// Creates a [`TokenService`] from an explicit secret key and TTL.
    pub fn from_secret(secret: Vec<u8>, ttl_secs: u64) -> Self {
        Self { secret, ttl_secs }
    }

    /// Creates a [`TokenService`] backed by a fresh 32-byte CSPRNG secret.
    pub fn ephemeral(ttl_secs: u64) -> Self {
        let mut bytes = vec![0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        Self {
            secret: bytes,
            ttl_secs,
        }
    }

    /// Loads `AUTH_SECRET` from environment if set (min 16 bytes), otherwise generates an
    /// ephemeral CSPRNG secret for local single-user sessions.
    pub fn from_env_or_ephemeral() -> Self {
        match std::env::var("AUTH_SECRET") {
            Ok(secret) if secret.trim().len() >= 16 => {
                Self::from_secret(secret.into_bytes(), DEFAULT_TOKEN_TTL_SECS)
            }
            _ => Self::ephemeral(DEFAULT_TOKEN_TTL_SECS),
        }
    }

    /// Issues a signed Bearer token and returns `(token, expires_in_secs)`.
    pub fn issue(&self, user_id: Uuid, email: &str) -> Result<(String, u64), TokenError> {
        let now = Utc::now().timestamp();
        let exp = now + self.ttl_secs as i64;
        self.issue_with_exp(user_id, email, exp)
            .map(|token| (token, self.ttl_secs))
    }

    /// Verifies a signed Bearer token's format, constant-time MAC, and expiration.
    pub fn verify(&self, token: &str) -> Result<AuthenticatedUser, TokenError> {
        self.verify_at(token, Utc::now().timestamp())
    }

    fn issue_with_exp(
        &self,
        user_id: Uuid,
        email: &str,
        exp: i64,
    ) -> Result<String, TokenError> {
        let claims = TokenClaims {
            sub: user_id,
            email: email.to_string(),
            exp,
        };
        let payload_json = serde_json::to_vec(&claims).map_err(|_| TokenError::Encoding)?;
        let payload_b64 = URL_SAFE_NO_PAD.encode(payload_json);

        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| TokenError::Encoding)?;
        mac.update(payload_b64.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

        Ok(format!("{TOKEN_PREFIX}.{payload_b64}.{sig_b64}"))
    }

    fn verify_at(&self, token: &str, now_unix: i64) -> Result<AuthenticatedUser, TokenError> {
        let mut parts = token.split('.');
        let prefix = parts.next().ok_or(TokenError::Malformed)?;
        let payload_b64 = parts.next().ok_or(TokenError::Malformed)?;
        let sig_b64 = parts.next().ok_or(TokenError::Malformed)?;
        if prefix != TOKEN_PREFIX || parts.next().is_some() {
            return Err(TokenError::Malformed);
        }

        let sig_bytes = URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| TokenError::Malformed)?;

        let mut mac =
            HmacSha256::new_from_slice(&self.secret).map_err(|_| TokenError::InvalidSignature)?;
        mac.update(payload_b64.as_bytes());
        mac.verify_slice(&sig_bytes)
            .map_err(|_| TokenError::InvalidSignature)?;

        let payload_bytes = URL_SAFE_NO_PAD
            .decode(payload_b64)
            .map_err(|_| TokenError::Malformed)?;
        let claims: TokenClaims =
            serde_json::from_slice(&payload_bytes).map_err(|_| TokenError::Malformed)?;

        if claims.exp <= now_unix {
            return Err(TokenError::Expired);
        }

        Ok(AuthenticatedUser {
            user_id: claims.sub,
            email: claims.email,
        })
    }
}

/// Extracts `<token>` from an HTTP `Authorization: Bearer <token>` header value.
pub fn extract_bearer_token(header_value: &str) -> Option<&str> {
    let mut parts = header_value.splitn(2, char::is_whitespace);
    let scheme = parts.next()?;
    let token = parts.next()?.trim();
    if scheme.eq_ignore_ascii_case("Bearer") && !token.is_empty() {
        Some(token)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_and_verifies_signed_tokens_and_rejects_tampered_or_expired() {
        let service = TokenService::ephemeral(3600);
        let uid = Uuid::new_v4();

        let (token, ttl) = service
            .issue(uid, "owner@icepear.local")
            .expect("issue should succeed");
        assert_eq!(ttl, 3600);

        let claims = service.verify(&token).expect("valid token should verify");
        assert_eq!(claims.user_id, uid);
        assert_eq!(claims.email, "owner@icepear.local");

        // Tampered token fails signature check.
        let tampered = format!("{token}x");
        assert!(matches!(
            service.verify(&tampered),
            Err(TokenError::InvalidSignature | TokenError::Malformed)
        ));

        // Expired token is rejected.
        let expired = service
            .issue_with_exp(uid, "owner@icepear.local", Utc::now().timestamp() - 10)
            .expect("expired token should encode");
        assert_eq!(service.verify(&expired), Err(TokenError::Expired));
    }

    #[test]
    fn extracts_bearer_header_case_insensitively() {
        assert_eq!(extract_bearer_token("Bearer abc.123"), Some("abc.123"));
        assert_eq!(extract_bearer_token("bearer   xyz "), Some("xyz"));
        assert_eq!(extract_bearer_token("Basic abc"), None);
        assert_eq!(extract_bearer_token("Bearer   "), None);
    }
}
