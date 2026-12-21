//! What a password must satisfy before it is set.

use unicode_normalization::UnicodeNormalization;

pub const MIN_LENGTH: usize = 10;

#[derive(Debug, PartialEq, Eq)]
pub enum Weakness {
    TooShort { min: usize },
    Common,
    ContainsEmail,
}

/// Checks `password` against the rules for the account with `email`.
pub fn check(password: &str, email: &str) -> Result<(), Weakness> {
    let password: String = password.nfc().collect();
    if password.chars().count() < MIN_LENGTH {
        return Err(Weakness::TooShort { min: MIN_LENGTH });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EMAIL: &str = "ann@club.example";

    #[test]
    fn nine_characters_are_too_short_and_ten_pass() {
        assert_eq!(
            check("abcdefghi", EMAIL),
            Err(Weakness::TooShort { min: 10 })
        );
        assert_eq!(check("abcdefghij", EMAIL), Ok(()));
    }

    #[test]
    fn length_counts_unicode_characters_after_nfc() {
        // Nine characters, but 10 code points when decomposed (e + U+0301).
        let nine = "abcdefgh\u{65}\u{301}";
        assert_eq!(check(nine, EMAIL), Err(Weakness::TooShort { min: 10 }));
    }
}
