//! Password hashing: argon2id, stored as the self-describing PHC string.

use std::sync::LazyLock;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

pub fn hash(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("a password hashes")
        .to_string()
}

/// What an unknown email is verified against, so that it costs as much
/// time as a wrong password.
static DUMMY: LazyLock<String> = LazyLock::new(|| hash("no such account"));

/// Whether `password` matches `stored`. With `None` (no such account, or
/// no password yet) a verify still runs, against a dummy hash, and fails.
pub fn verify(password: &str, stored: Option<&str>) -> bool {
    let matches = |stored: &str| {
        PasswordHash::new(stored)
            .map(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .is_ok()
            })
            .unwrap_or(false)
    };
    match stored {
        Some(stored) => matches(stored),
        None => {
            matches(&DUMMY);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_an_argon2id_phc_string_that_verifies() {
        let stored = hash("correct horse");
        assert!(stored.starts_with("$argon2id$"), "{stored}");
        assert!(verify("correct horse", Some(&stored)));
        assert!(!verify("wrong", Some(&stored)));
    }

    #[test]
    fn no_stored_hash_never_verifies() {
        assert!(!verify("anything", None));
    }
}
