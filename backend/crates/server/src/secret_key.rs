//! The deployment's key for what skali stores encrypted (ADR 0033 §2).

use base64::prelude::{Engine, BASE64_STANDARD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::SysRng;
use rand::TryRng;
use sha2::{Digest, Sha256};

const LENGTH: usize = 32;
/// The first byte of what [`SecretKey::seal`] makes: how the rest is laid out.
const VERSION: u8 = 1;
const ID_LENGTH: usize = 8;
const NONCE_LENGTH: usize = 24;

/// The key in `SKALI_SECRET_KEY`.
#[derive(Clone)]
pub(crate) struct SecretKey([u8; LENGTH]);

/// The bytes are left out, so that what holds a key can be printed.
impl std::fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretKey")
    }
}

/// Why what was sealed cannot be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unreadable {
    NoKey,
    OtherKey,
    /// Changed, or bound to something else.
    NotDecrypted,
}

impl SecretKey {
    /// Tells one key from another without giving it away.
    fn id(&self) -> [u8; ID_LENGTH] {
        let mut id = [0u8; ID_LENGTH];
        id.copy_from_slice(&Sha256::digest(self.0)[..ID_LENGTH]);
        id
    }

    /// `text` encrypted, to be opened only with the same `bound`: the
    /// version, the key's id, a random nonce and the ciphertext.
    pub fn seal(&self, text: &str, bound: &[u8]) -> Vec<u8> {
        let nonce = random::<NONCE_LENGTH>();
        let payload = Payload {
            msg: text.as_bytes(),
            aad: bound,
        };
        let encrypted = XChaCha20Poly1305::new(&self.0.into())
            .encrypt(&XNonce::from(nonce), payload)
            .expect("a short text encrypts");
        [&[VERSION][..], &self.id(), &nonce, &encrypted].concat()
    }

    /// The text of what [`SecretKey::seal`] made with this key and `bound`.
    pub fn open(&self, sealed: &[u8], bound: &[u8]) -> Result<String, Unreadable> {
        let (version, rest) = sealed.split_first().ok_or(Unreadable::NotDecrypted)?;
        if *version != VERSION || rest.len() < ID_LENGTH + NONCE_LENGTH {
            return Err(Unreadable::NotDecrypted);
        }
        let (id, rest) = rest.split_at(ID_LENGTH);
        if id != self.id() {
            return Err(Unreadable::OtherKey);
        }
        let (nonce, encrypted) = rest.split_at(NONCE_LENGTH);
        let nonce: [u8; NONCE_LENGTH] = nonce.try_into().map_err(|_| Unreadable::NotDecrypted)?;
        let payload = Payload {
            msg: encrypted,
            aad: bound,
        };
        let text = XChaCha20Poly1305::new(&self.0.into())
            .decrypt(&XNonce::from(nonce), payload)
            .map_err(|_| Unreadable::NotDecrypted)?;
        String::from_utf8(text).map_err(|_| Unreadable::NotDecrypted)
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
