//! Authentication primitives: password hashing, one-time codes, JWTs and the
//! [`AuthUser`] extractor that guards protected routes.

pub mod extractor;
pub mod jwt;
pub mod otp;
pub mod password;

pub use extractor::AuthUser;
