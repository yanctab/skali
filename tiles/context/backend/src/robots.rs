//! A site's `robots.txt`: the rules for `User-agent: *`. Pure.

use percent_encoding::percent_decode_str;

pub struct Robots {
    rules: Vec<Rule>,
}

struct Rule {
    allow: bool,
    pattern: String,
}

/// How a path is written is no difference: `%C3%A5` is `å`.
pub fn decoded(path: &str) -> String {
    percent_decode_str(path).decode_utf8_lossy().into_owned()
}

pub fn parse(text: &str) -> Robots {
    let mut rules = Vec::new();
    // Whether the group that is being read is for `*`: a group starts with
    // one or more `User-agent` lines
    let mut ours = false;
    let mut ruled = true;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "user-agent" => {
                if std::mem::take(&mut ruled) {
                    ours = false;
                }
                ours |= value == "*";
            }
            key @ ("allow" | "disallow") => {
                ruled = true;
                if ours && !value.is_empty() {
                    rules.push(Rule {
                        allow: key == "allow",
                        pattern: decoded(value),
                    });
                }
            }
            _ => {}
        }
    }
    Robots { rules }
}

impl Robots {
    /// Whether `path`, with its query, may be fetched: the longest rule that
    /// matches decides, and of two as long the one that allows.
    pub fn allows(&self, path: &str) -> bool {
        let path = decoded(path);
        self.rules
            .iter()
            .filter(|rule| matches(&rule.pattern, &path))
            .max_by_key(|rule| (rule.pattern.len(), rule.allow))
            .is_none_or(|rule| rule.allow)
    }
}

/// Whether the path starts as the pattern says. `*` stands for any text, and
/// a `$` at the end for the end of the path.
pub fn matches(pattern: &str, path: &str) -> bool {
    let (pattern, to_the_end) = match pattern.strip_suffix('$') {
        Some(pattern) => (pattern, true),
        None => (pattern, false),
    };
    let mut parts = pattern.split('*');
    let Some(mut rest) = path.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let mut parts = parts.peekable();
    if parts.peek().is_none() {
        return !to_the_end || rest.is_empty();
    }
    while let Some(part) = parts.next() {
        if to_the_end && parts.peek().is_none() {
            return rest.ends_with(part);
        }
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_for_everyone_hold_with_wildcards_and_the_longest_match_wins() {
        let robots = parse(
            "User-agent: somebot\n\
             Disallow: /\n\
             \n\
             User-agent: *\n\
             User-agent: otherbot\n\
             Disallow: /admin   # staff\n\
             Allow: /admin/help\n\
             Disallow: /*/print\n\
             Disallow: /*.pdf$\n\
             Disallow: /lag/å\n\
             Allow: /tie\n\
             Disallow: /tie\n\
             Disallow:\n",
        );
        let allowed: Vec<&str> = [
            "/",
            "/admin/users",
            "/admin/help/start",
            "/news/print",
            "/print",
            "/files/a.pdf",
            "/files/a.pdf.html",
            "/lag/%C3%A5",
            "/tie",
        ]
        .into_iter()
        .filter(|path| robots.allows(path))
        .collect();
        assert_eq!(
            allowed,
            [
                "/",
                "/admin/help/start",
                "/print",
                "/files/a.pdf.html",
                "/tie"
            ]
        );
    }
}
