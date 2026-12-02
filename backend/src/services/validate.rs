//! Input normalization shared by services.

use crate::error::{AppError, AppResult};

pub const TITLE_MAX: usize = 200;
pub const DESCRIPTION_MAX: usize = 2000;

/// Trims and lowercases; rejects anything that is clearly not an address.
pub fn email(raw: &str) -> AppResult<String> {
    let email = raw.trim().to_lowercase();
    let valid = email.len() <= 254
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !domain.contains('@')
        })
        && !email.chars().any(char::is_whitespace);
    if valid {
        Ok(email)
    } else {
        Err(AppError::Validation(
            "email must be a valid email address".into(),
        ))
    }
}

pub fn title(raw: &str) -> AppResult<String> {
    let title = raw.trim();
    match title.chars().count() {
        0 => Err(AppError::Validation("title must not be empty".into())),
        n if n > TITLE_MAX => Err(AppError::Validation(format!(
            "title must be at most {TITLE_MAX} characters"
        ))),
        _ => Ok(title.to_owned()),
    }
}

/// Trims; an empty description becomes `None`.
pub fn description(raw: &str) -> AppResult<Option<String>> {
    let description = raw.trim();
    if description.chars().count() > DESCRIPTION_MAX {
        return Err(AppError::Validation(format!(
            "description must be at most {DESCRIPTION_MAX} characters"
        )));
    }
    Ok((!description.is_empty()).then(|| description.to_owned()))
}

/// `jamesbond@example.com` -> `j***@example.com`, for messages that must not echo addresses.
pub fn mask_email(email: &str) -> String {
    match email.split_once('@') {
        Some((local, domain)) => {
            let first = local.chars().next().map(String::from).unwrap_or_default();
            format!("{first}***@{domain}")
        }
        None => "***".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_is_normalized_and_checked() {
        assert_eq!(
            email("  JamesBond@Example.COM ").unwrap(),
            "jamesbond@example.com"
        );
        for bad in [
            "",
            "no-at",
            "@example.com",
            "a@b",
            "a@.com",
            "a@b.",
            "a b@c.com",
            "a@b@c.com",
        ] {
            assert!(email(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn title_bounds() {
        assert_eq!(title("  Plan  ").unwrap(), "Plan");
        assert!(title("   ").is_err());
        assert!(title(&"x".repeat(TITLE_MAX)).is_ok());
        assert!(title(&"x".repeat(TITLE_MAX + 1)).is_err());
    }

    #[test]
    fn description_empty_becomes_none() {
        assert_eq!(description("   ").unwrap(), None);
        assert_eq!(description(" hi ").unwrap().as_deref(), Some("hi"));
        assert!(description(&"x".repeat(DESCRIPTION_MAX + 1)).is_err());
    }

    #[test]
    fn masks_local_part() {
        assert_eq!(mask_email("jamesbond@example.com"), "j***@example.com");
    }
}
