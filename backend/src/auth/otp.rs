//! Six-digit email verification codes.
//!
//! Codes are stored as `HMAC-SHA256(OTP_SECRET, challenge_id || code)`. A plain hash
//! of a 6-digit code could be brute-forced offline in milliseconds; keying it with a
//! server secret and binding it to the challenge id prevents that.

use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, Rng};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub const CODE_LEN: usize = 6;

/// Uniformly random 6-digit code from the OS CSPRNG (leading zeros kept).
pub fn generate_code() -> String {
    format!("{:06}", OsRng.gen_range(0..1_000_000u32))
}

pub fn hash_code(secret: &str, challenge_id: Uuid, code: &str) -> String {
    hex::encode(mac(secret, challenge_id, code).finalize().into_bytes())
}

/// Constant-time comparison against a stored hex digest.
pub fn verify_code(secret: &str, challenge_id: Uuid, code: &str, expected_hex: &str) -> bool {
    match hex::decode(expected_hex) {
        Ok(expected) => mac(secret, challenge_id, code)
            .verify_slice(&expected)
            .is_ok(),
        Err(_) => false,
    }
}

pub fn is_well_formed(code: &str) -> bool {
    code.len() == CODE_LEN && code.bytes().all(|b| b.is_ascii_digit())
}

/// Pulls the first run of exactly six digits out of an email body (dev tooling only).
pub fn extract_code(body: &str) -> Option<String> {
    body.split(|c: char| !c.is_ascii_digit())
        .find(|run| run.len() == CODE_LEN)
        .map(str::to_owned)
}

fn mac(secret: &str, challenge_id: Uuid, code: &str) -> HmacSha256 {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(challenge_id.as_bytes());
    mac.update(code.as_bytes());
    mac
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "unit-test-secret";

    #[test]
    fn generated_codes_are_six_digits() {
        for _ in 0..200 {
            assert!(is_well_formed(&generate_code()));
        }
    }

    #[test]
    fn hash_verifies_only_matching_code_and_challenge() {
        let id = Uuid::new_v4();
        let hash = hash_code(SECRET, id, "012345");
        assert!(verify_code(SECRET, id, "012345", &hash));
        assert!(!verify_code(SECRET, id, "012346", &hash));
        assert!(!verify_code(SECRET, Uuid::new_v4(), "012345", &hash));
        assert!(!verify_code("other-secret", id, "012345", &hash));
        assert!(!verify_code(SECRET, id, "012345", "not-hex"));
    }

    #[test]
    fn hash_does_not_contain_code() {
        let hash = hash_code(SECRET, Uuid::new_v4(), "482913");
        assert!(!hash.contains("482913"));
    }

    #[test]
    fn well_formed_rejects_bad_input() {
        assert!(!is_well_formed("12345"));
        assert!(!is_well_formed("1234567"));
        assert!(!is_well_formed("12a456"));
        assert!(!is_well_formed(" 12345"));
    }

    #[test]
    fn extract_code_finds_six_digit_run() {
        let body = "Your code is 048213. It expires in 5 minutes (at 2026).";
        assert_eq!(extract_code(body).as_deref(), Some("048213"));
        assert_eq!(extract_code("no code here"), None);
    }
}
