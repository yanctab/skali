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
