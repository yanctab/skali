//! Password hashing: argon2id, stored as the self-describing PHC string.

use std::sync::LazyLock;

use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;

pub fn hash(password: &str) -> String {
    Argon2::default()
        .hash_password(password.as_bytes())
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
        Argon2::default()
            .verify_password(password.as_bytes(), stored)
            .is_ok()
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
    fn a_new_hash_has_the_parameters_that_argon2_0_5_gave_it() {
        let stored = hash("correct horse");
        let fields: Vec<&str> = stored.split('$').collect();
        assert_eq!(fields[1..4], ["argon2id", "v=19", "m=19456,t=2,p=1"]);
        // A salt of 16 bytes and an output of 32, both base64.
        assert_eq!((fields[4].len(), fields[5].len()), (22, 43), "{stored}");
    }

    #[test]
    fn no_stored_hash_never_verifies() {
        assert!(!verify("anything", None));
    }

    /// Hashes made by argon2 0.5.3, as skali stored them, for made-up
    /// passwords. A stored password must still verify after an update.
    #[test]
    fn a_hash_stored_by_argon2_0_5_still_verifies() {
        let stored = [
            (
                "correct horse battery staple",
                "$argon2id$v=19$m=19456,t=2,p=1$biPDzd7O7t9DtrhIhtYyng$AaMD7oc8PDhcHwDmBKA5sLdQAtax/l7KzCr4xkAE/2Q",
            ),
            (
                "blåbärssoppa på fjället 42",
                "$argon2id$v=19$m=19456,t=2,p=1$hsfqBWjB09LGi9cj3I+bOw$u/5Kqr2/FsThh/zzz5wY59Hk6OEnqUextstKUNEbt78",
            ),
        ];
        for (password, hash) in stored {
            assert!(verify(password, Some(hash)), "{password}");
            assert!(!verify("a wrong password", Some(hash)), "{password}");
        }
    }
}
