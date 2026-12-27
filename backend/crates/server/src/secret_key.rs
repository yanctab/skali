//! The deployment's key for what skali stores encrypted (ADR 0033 §2).

use base64::prelude::{Engine, BASE64_STANDARD};
use rand::rngs::SysRng;
use rand::TryRng;

const LENGTH: usize = 32;

/// The key in `SKALI_SECRET_KEY`.
#[derive(Clone)]
pub(crate) struct SecretKey([u8; LENGTH]);

/// The bytes are left out, so that what holds a key can be printed.
impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretKey")
    }
}

/// Bytes nobody can guess.
fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    SysRng
        .try_fill_bytes(&mut bytes)
        .expect("the operating system gives random bytes");
    bytes
}

/// A new key, as `SKALI_SECRET_KEY` takes it.
pub(crate) fn new_base64() -> String {
    BASE64_STANDARD.encode(random::<LENGTH>())
}

/// The key in `SKALI_SECRET_KEY`, as `variable` reads it; `None` when it is
/// empty or unset. Why it is refused never repeats it.
pub(crate) fn read(
    variable: impl Fn(&str) -> Option<String>,
) -> Result<Option<SecretKey>, String> {
    let Some(value) = variable("SKALI_SECRET_KEY").filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    BASE64_STANDARD
        .decode(value.trim())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .map(|bytes| Some(SecretKey(bytes)))
        .ok_or_else(|| {
            "SKALI_SECRET_KEY is not 32 bytes in base64; make one with `skali secret-key new`"
                .to_string()
        })
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[test]
    fn a_new_key_is_32_fresh_bytes_in_base64() {
        let keys = [new_base64(), new_base64()];
        let lengths = keys
            .each_ref()
            .map(|key| BASE64_STANDARD.decode(key).unwrap().len());
        assert_eq!((lengths, keys[0] == keys[1]), ([32, 32], false));
    }

    #[test]
    fn secret_key_new_is_a_command_that_needs_no_admin_and_no_database() {
        assert!(crate::Cli::try_parse_from(["skali", "secret-key", "new"]).is_ok());
    }

    /// What [`read`] makes of this `SKALI_SECRET_KEY`.
    fn read_key(value: &str) -> Result<Option<SecretKey>, String> {
        read(|variable| (variable == "SKALI_SECRET_KEY").then(|| value.to_string()))
    }

    #[test]
    fn a_key_that_is_not_32_bytes_in_base64_is_refused_without_being_repeated() {
        let why = "SKALI_SECRET_KEY is not 32 bytes in base64; make one with \
                   `skali secret-key new`";
        let sixteen = BASE64_STANDARD.encode([7; 16]);
        let refused = ["not-a-key", sixteen.as_str()].map(|value| read_key(value).err());
        assert_eq!(refused, [Some(why.to_string()), Some(why.to_string())]);
    }

    #[test]
    fn a_new_key_is_read_also_with_the_newline_of_a_file() {
        assert!(matches!(
            read_key(&format!("{}\n", new_base64())),
            Ok(Some(_))
        ));
    }
}
