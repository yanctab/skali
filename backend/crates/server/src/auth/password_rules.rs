//! What a password must satisfy before it is set.

use unicode_normalization::UnicodeNormalization;

/// The most common passwords of 10 or more characters, lowercase.
const COMMON: &str = include_str!("../../data/common-passwords.txt");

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
    let lowered = password.to_lowercase();
    if COMMON.lines().any(|common| common == lowered) {
        return Err(Weakness::Common);
    }
    let email = email.trim().to_lowercase();
    if lowered.contains(&email) {
        return Err(Weakness::ContainsEmail);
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

    #[test]
    fn a_common_password_in_other_case_is_refused() {
        let common = include_str!("../../data/common-passwords.txt")
            .lines()
            .next()
            .unwrap()
            .to_uppercase();
        assert_eq!(check(&common, EMAIL), Err(Weakness::Common));
    }

    #[test]
    fn the_email_or_a_password_containing_it_is_refused() {
        assert_eq!(
            check("ANN@club.example", EMAIL),
            Err(Weakness::ContainsEmail)
        );
        assert_eq!(
            check("xx-Ann@Club.example-xx", EMAIL),
            Err(Weakness::ContainsEmail)
        );
    }

    #[test]
    fn a_long_passphrase_of_plain_lowercase_words_passes() {
        assert_eq!(
            check("purple tractor quietly eats seven pears", EMAIL),
            Ok(())
        );
    }

    #[test]
    fn the_bundled_list_has_its_mit_notice_in_notice() {
        let notice = include_str!("../../../../../NOTICE");
        assert!(notice.contains("SecLists") && notice.contains("MIT License"));
        assert!(COMMON.lines().count() > 0);
    }
}
