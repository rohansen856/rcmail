use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::AppConfig;

const ACCESS_TOKEN_TTL_SECS: u64 = 15 * 60;
const REFRESH_TOKEN_TTL_SECS: u64 = 30 * 24 * 60 * 60;

#[derive(Debug)]
pub enum AuthError {
    PasswordHash(String),
    PasswordVerify,
    TokenEncode(String),
    TokenDecode(String),
    InvalidTokenKind,
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PasswordHash(message) => write!(f, "password hash failed: {message}"),
            Self::PasswordVerify => write!(f, "password verification failed"),
            Self::TokenEncode(message) => write!(f, "token encode failed: {message}"),
            Self::TokenDecode(message) => write!(f, "token decode failed: {message}"),
            Self::InvalidTokenKind => write!(f, "invalid token kind"),
        }
    }
}

impl std::error::Error for AuthError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TokenClaims {
    pub sub: String,
    pub email: String,
    pub kind: String,
    pub exp: usize,
    pub iat: usize,
    pub jti: Option<String>,
}

pub fn hash_password(password: &str) -> Result<String, AuthError> {
    let salt = SaltString::generate(&mut OsRng);

    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| AuthError::PasswordHash(error.to_string()))
}

pub fn verify_password(password: &str, password_hash: &str) -> Result<(), AuthError> {
    let parsed = PasswordHash::new(password_hash)
        .map_err(|error| AuthError::PasswordHash(error.to_string()))?;

    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .map_err(|_| AuthError::PasswordVerify)
}

pub fn issue_access_token(
    config: &AppConfig,
    subject: impl Into<String>,
    email: impl Into<String>,
) -> Result<String, AuthError> {
    let claims = TokenClaims {
        sub: subject.into(),
        email: email.into(),
        kind: "access".to_string(),
        iat: now_as_secs() as usize,
        exp: (now_as_secs() + ACCESS_TOKEN_TTL_SECS) as usize,
        jti: None,
    };

    encode_token(&config.jwt_access_secret, &claims)
}

pub fn issue_refresh_token(
    config: &AppConfig,
    subject: impl Into<String>,
    email: impl Into<String>,
    token_id: impl Into<String>,
) -> Result<String, AuthError> {
    let claims = TokenClaims {
        sub: subject.into(),
        email: email.into(),
        kind: "refresh".to_string(),
        iat: now_as_secs() as usize,
        exp: (now_as_secs() + REFRESH_TOKEN_TTL_SECS) as usize,
        jti: Some(token_id.into()),
    };

    encode_token(&config.jwt_refresh_secret, &claims)
}

pub fn decode_access_token(config: &AppConfig, token: &str) -> Result<TokenClaims, AuthError> {
    decode_token(&config.jwt_access_secret, token, "access")
}

pub fn decode_refresh_token(config: &AppConfig, token: &str) -> Result<TokenClaims, AuthError> {
    decode_token(&config.jwt_refresh_secret, token, "refresh")
}

fn encode_token(secret: &str, claims: &TokenClaims) -> Result<String, AuthError> {
    encode(
        &Header::default(),
        claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|error| AuthError::TokenEncode(error.to_string()))
}

fn decode_token(secret: &str, token: &str, expected_kind: &str) -> Result<TokenClaims, AuthError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;

    let token = decode::<TokenClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|error| AuthError::TokenDecode(error.to_string()))?;

    if token.claims.kind != expected_kind {
        return Err(AuthError::InvalidTokenKind);
    }

    Ok(token.claims)
}

fn now_as_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::{
        decode_access_token, decode_refresh_token, hash_password, issue_access_token,
        issue_refresh_token, verify_password, AuthError,
    };
    use crate::AppConfig;

    #[test]
    fn password_hash_roundtrip_works() {
        let hash = hash_password("correct horse battery staple").expect("password should hash");

        verify_password("correct horse battery staple", &hash).expect("password should verify");
        assert!(matches!(
            verify_password("wrong password", &hash),
            Err(AuthError::PasswordVerify)
        ));
    }

    #[test]
    fn access_token_roundtrip_works() {
        let config = AppConfig::from_env();
        let token = issue_access_token(&config, "42", "alice@rcmail.local")
            .expect("access token should be issued");

        let claims =
            decode_access_token(&config, &token).expect("access token should decode correctly");

        assert_eq!(claims.sub, "42");
        assert_eq!(claims.email, "alice@rcmail.local");
        assert_eq!(claims.kind, "access");
        assert!(claims.jti.is_none());
    }

    #[test]
    fn refresh_token_roundtrip_works() {
        let config = AppConfig::from_env();
        let token = issue_refresh_token(&config, "42", "alice@rcmail.local", "session-1")
            .expect("refresh token should be issued");

        let claims =
            decode_refresh_token(&config, &token).expect("refresh token should decode correctly");

        assert_eq!(claims.kind, "refresh");
        assert_eq!(claims.jti.as_deref(), Some("session-1"));
    }
}
