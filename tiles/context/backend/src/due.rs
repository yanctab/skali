//! Which pages a run fetches. Pure.

use crate::robots::{decoded, matches};
use crate::source::{Section, Source};

/// Whether a whole path is as the pattern says: `*` stands for any text,
/// `/` too.
fn is(path: &str, pattern: &str) -> bool {
    matches(&format!("{}$", decoded(pattern)), &decoded(path))
}

/// The first section with a pattern for the path.
pub fn section_of<'a>(path: &str, source: &'a Source) -> Option<&'a Section> {
    source
        .sections
        .iter()
        .find(|section| section.patterns.iter().any(|pattern| is(path, pattern)))
}

/// Whether an exclude leaves the path out.
pub fn excluded(path: &str, source: &Source) -> bool {
    source.excludes.iter().any(|pattern| is(path, pattern))
}
