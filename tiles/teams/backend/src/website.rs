//! What counts as the same website as the club's. Pure.

use url::Url;

/// Whether the two are on the same website: the same host, where `www.` or
/// not is no difference, over `http` or `https`.
pub fn same(one: &Url, other: &Url) -> bool {
    fn host(url: &Url) -> Option<&str> {
        matches!(url.scheme(), "http" | "https")
            .then(|| url.host_str())
            .flatten()
            .map(|host| host.strip_prefix("www.").unwrap_or(host))
    }
    host(one).is_some() && host(one) == host(other)
}
