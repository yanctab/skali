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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_host_with_or_without_www_over_http_or_https_is_the_same_website() {
        let url = |written: &str| Url::parse(written).expect("a URL");
        let ours = url("http://club.example/our-teams");
        let others = [
            "https://club.example/",
            "https://www.club.example/teams",
            "http://www.club.example",
            "https://other.example/our-teams",
            "https://shop.club.example/",
            "https://club.example.other.example/",
            "ftp://club.example/",
        ];
        let found: Vec<&str> = others
            .into_iter()
            .filter(|other| same(&ours, &url(other)))
            .collect();
        assert_eq!(found, others[..3]);
    }
}
