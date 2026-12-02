//! HS256 access tokens issued after successful 2FA.

use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    config::Config,
    error::AppError,
    models::{Role, User},
};

const ISSUER: &str = "taskboard-api";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub email: String,
    pub role: Role,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
}

/// Returns the signed token and its lifetime in seconds.
pub fn issue(config: &Config, user: &User) -> Result<(String, u64), AppError> {
    let now = chrono::Utc::now().timestamp();
    let ttl = config.jwt_ttl.as_secs();
    let claims = Claims {
        sub: user.id,
        email: user.email.clone(),
        role: user.role,
        iss: ISSUER.to_owned(),
        iat: now,
        exp: now + ttl as i64,
    };
    let token = encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(e.into()))?;
    Ok((token, ttl))
}

/// Validates signature, algorithm, issuer and expiry.
pub fn verify(config: &Config, token: &str) -> Result<Claims, AppError> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    validation.leeway = 0;
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|_| AppError::Unauthorized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(role: Role) -> User {
        let now = chrono::Utc::now();
        User {
            id: Uuid::new_v4(),
            full_name: "Test".into(),
            email: "t@example.com".into(),
            hashed_password: String::new(),
            role,
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn issued_token_verifies_with_same_claims() {
        let config = Config::for_tests("postgres://unused");
        let u = user(Role::Staff);
        let (token, ttl) = issue(&config, &u).unwrap();
        assert_eq!(ttl, 3600);
        let claims = verify(&config, &token).unwrap();
        assert_eq!(claims.sub, u.id);
        assert_eq!(claims.role, Role::Staff);
    }

    #[test]
    fn token_signed_with_other_secret_is_rejected() {
        let config = Config::for_tests("postgres://unused");
        let mut other = config.clone();
        other.jwt_secret = "a-completely-different-secret-0123456789".into();
        let (token, _) = issue(&other, &user(Role::Admin)).unwrap();
        assert!(matches!(
            verify(&config, &token),
            Err(AppError::Unauthorized)
        ));
    }

    #[test]
    fn expired_token_is_rejected() {
        let mut config = Config::for_tests("postgres://unused");
        config.jwt_ttl = std::time::Duration::ZERO;
        let (token, _) = issue(&config, &user(Role::Admin)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert!(matches!(
            verify(&config, &token),
            Err(AppError::Unauthorized)
        ));
    }
}
