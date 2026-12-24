//! What kind of picture a file is.

/// The media type the content is, by its first bytes. The name a file came
/// with says nothing, and SVG is none of these: it can carry script. A copy
/// from the server's images.rs, which a tile may not depend on.
pub fn content_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}
