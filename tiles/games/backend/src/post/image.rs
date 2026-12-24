//! What kind of picture a file is.

/// The media type the content is, by its first bytes.
pub fn content_type(bytes: &[u8]) -> Option<&'static str> {
    bytes
        .starts_with(b"\x89PNG\r\n\x1a\n")
        .then_some("image/png")
}
