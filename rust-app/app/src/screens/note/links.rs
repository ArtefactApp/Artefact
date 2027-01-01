//! The web addresses in a note's body: bare `http(s)://` addresses and the
//! labels of `[label](address)` (the Kotlin app's `noteWebLinks`).

/// A link: the bytes of the body that show it, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub at: (usize, usize),
    pub url: String,
}

/// The host of a web address, `None` when it is not one to open.
pub fn host(url: &str) -> Option<&str> {
    let rest = strip_scheme(url)?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = match host.rsplit_once(':') {
        Some((h, port)) if port.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => host,
    };
    (!host.is_empty() && !url.contains(char::is_whitespace)).then_some(host)
}

fn strip_scheme(url: &str) -> Option<&str> {
    ["http://", "https://"].iter().find_map(|s| {
        url.get(..s.len()).filter(|h| h.eq_ignore_ascii_case(s)).map(|_| &url[s.len()..])
    })
}

/// Every link of `text`, in order.
pub fn web_links(text: &str) -> Vec<Link> {
    let mut out: Vec<Link> = Vec::new();
    // Markdown links first: (the bytes of the whole construct).
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find('[').map(|p| at + p) {
        at = open + 1;
        let Some(close) = text[open + 1..].find(['[', ']', '\n']).map(|p| open + 1 + p) else { break };
        if text.as_bytes()[close] != b']' || close == open + 1 || !text[close + 1..].starts_with('(') {
            continue;
        }
        let from = close + 2;
        let mut depth = 0;
        let end = text[from..].char_indices().find(|&(_, c)| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' if depth > 0 => {
                depth -= 1;
                false
            }
            ')' | '[' | '\n' | '\r' | '<' | '>' | ' ' | '\t' => true,
            _ => false,
        });
        let Some((k, ')')) = end else { continue };
        let url = &text[from..from + k];
        if host(url).is_none() {
            continue;
        }
        spans.push((open, from + k + 1));
        // A picture (`![alt](address)`) is not a link.
        if open == 0 || text.as_bytes()[open - 1] != b'!' {
            out.push(Link { at: (open + 1, close), url: url.to_string() });
        }
        at = from + k + 1;
    }
    // Bare addresses outside them.
    let lower = text.to_ascii_lowercase();
    let mut at = 0;
    while let Some(start) = lower[at..].find("http").map(|p| at + p) {
        at = start + 4;
        if strip_scheme(&text[start..]).is_none() || spans.iter().any(|&(a, b)| start >= a && start < b) {
            continue;
        }
        let end = text[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '[' | ']'))
            .map_or(text.len(), |p| start + p);
        let mut url = text[start..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '\u{2019}']);
        while url.ends_with(')') && url.matches(')').count() > url.matches('(').count() {
            url = &url[..url.len() - 1];
        }
        if host(url).is_some() {
            out.push(Link { at: (start, start + url.len()), url: url.to_string() });
            at = start + url.len();
        }
    }
    out.sort_by_key(|l| l.at.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_and_labelled_addresses_are_found() {
        let text = "See https://a.example/x_(y), then [docs](http://b.example/p) and (https://c.example).";
        let found: Vec<_> = web_links(text).iter().map(|l| (&text[l.at.0..l.at.1], l.url.clone())).collect();
        assert_eq!(
            found,
            [
                ("https://a.example/x_(y)", "https://a.example/x_(y)".to_string()),
                ("docs", "http://b.example/p".to_string()),
                ("https://c.example", "https://c.example".to_string()),
            ]
        );
    }

    #[test]
    fn pictures_and_other_schemes_are_left_alone() {
        assert!(web_links("![a](https://x.example/p.png) ftp://y http:// [z](javascript:1)").is_empty());
        assert_eq!(host("https://u@h.example:8080/a"), Some("h.example"));
    }
}
