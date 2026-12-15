//! Shared by chat hit testing and the conversation's Links view.
use url::Url;

pub fn web_url(text: &str) -> Option<Url> {
    let (scheme, rest) = text.split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        || rest.starts_with('/')
        || text.chars().any(|c| c.is_control() || c.is_whitespace()
            || matches!(c, '\\' | '<' | '>' | '"' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
    {
        return None;
    }
    let url = Url::parse(text).ok()?;
    (url.has_host() && url.username().is_empty() && url.password().is_none()).then_some(url)
}

pub fn shared_links(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '“' | '”' | '„'))
        .filter_map(|word| {
            let mut s = word.trim_start_matches(['(', '[', '{', '\'']);
            if !s.contains("://") {
                return None;
            }
            s = s.trim_end_matches(['.', ',', '!', '?', ';', ':', '…', '\'']);
            for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
                let extra = s
                    .matches(close)
                    .count()
                    .saturating_sub(s.matches(open).count());
                for _ in 0..extra {
                    if let Some(shorter) = s.strip_suffix(close) {
                        s = shorter;
                    } else {
                        break;
                    }
                }
            }
            web_url(s).map(|_| s)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_visible_addresses_and_balanced_delimiters() {
        let text = "Łącza 😊 (https://example.org/a_(b)).\n<HTTP://example.com:81/?x=1&y=2#ok>!";
        assert_eq!(
            shared_links(text).collect::<Vec<_>>(),
            [
                "https://example.org/a_(b)",
                "HTTP://example.com:81/?x=1&y=2#ok"
            ]
        );
    }

    #[test]
    fn ignores_local_schemes_credentials_and_deceptive_text() {
        for value in [
            "file:///C:/test",
            "javascript:alert(1)",
            "flint://friend/me",
            "https://host@elsewhere.org",
            "https:///extra",
            "https://x\\evil",
            "https://x/\u{202e}abc",
            "https://x/\0",
            "https://",
            "https://x/\narg",
        ] {
            assert!(web_url(value).is_none());
        }
    }
}
