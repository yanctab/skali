//! Where a link leads on the source's site. Pure.

use url::Url;

use crate::source::Source;

/// What a file link ends with: none of these is a page.
const FILES: &[&str] = &[
    // Pictures and what a page is made of
    "avif", "bmp", "css", "gif", "ico", "jpeg", "jpg", "js", "json", "png", "svg", "tif", "tiff",
    "webp", "woff", "woff2", "xml", // Documents, Office files and calendars
    "csv", "doc", "docm", "docx", "dot", "dotx", "ics", "odp", "ods", "odt", "pdf", "pps", "ppt",
    "pptx", "rtf", "txt", "vcf", "xls", "xlsm", "xlsx", // Archives and programs
    "7z", "apk", "dmg", "exe", "gz", "msi", "rar", "tar", "zip", // Sound and film
    "aac", "avi", "flac", "m4a", "m4v", "mkv", "mov", "mp3", "mp4", "mpeg", "mpg", "ogg", "wav",
    "webm", "wmv",
];

/// Whether the address is on the source's site: at the start address or one
/// of the other addresses.
pub fn ours(url: &Url, source: &Source) -> bool {
    std::iter::once(&source.start_url)
        .chain(&source.other_urls)
        .filter_map(|address| Url::parse(address).ok())
        .any(|address| url.origin() == address.origin())
}

/// The path on the source's site that `href`, found on the page at `page`,
/// leads to, if it is a page to crawl: without query and fragment, and
/// without a slash at the end. An address of the same site under another
/// name counts as the start address.
pub fn normalise(href: &str, page: &Url, source: &Source) -> Option<String> {
    let url = page.join(href.trim()).ok()?;
    // A link within the page leads to no other one
    if href.trim().starts_with('#') || !ours(&url, source) || url.query().is_some() {
        return None;
    }
    let path = url.path().trim_end_matches('/');
    let name = path.rsplit('/').next().unwrap_or_default();
    let file = name
        .rsplit_once('.')
        .is_some_and(|(_, ending)| FILES.contains(&ending.to_ascii_lowercase().as_str()));
    let path = if path.is_empty() { "/" } else { path };
    (!file).then(|| path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;
    use skali_module_api::Language;

    #[test]
    fn links_become_paths_of_the_site_and_queries_and_files_are_skipped() {
        let mut source = source::defaults(Language::new("en"));
        source.start_url = "https://club.example".to_string();
        source.other_urls = vec!["http://old.club.example".to_string()];
        let page = Url::parse("https://club.example/lag/start").unwrap();
        let paths: Vec<Option<String>> = [
            "/sida/1",
            "nyheter",
            "../sida/2/#top",
            "https://club.example",
            "http://old.club.example/sida/3",
            "//club.example/sida/4/",
            "https://other.example/sida/5",
            "mailto:office@club.example",
            "/sida/6?print=1",
            "/files/fees.PDF",
            "/img/team.jpeg",
            "/docs/rules.docx",
            "/docs/all.zip",
            "/film/cup.mp4",
            "#top",
        ]
        .iter()
        .map(|href| normalise(href, &page, &source))
        .collect();
        let expected = [
            Some("/sida/1"),
            Some("/lag/nyheter"),
            Some("/sida/2"),
            Some("/"),
            Some("/sida/3"),
            Some("/sida/4"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(paths, expected.map(|path| path.map(str::to_string)));
    }
}
