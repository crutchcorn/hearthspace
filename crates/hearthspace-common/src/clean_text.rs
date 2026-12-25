//! Strip recognized attribution parameters without reserializing URLs or prose.
use url::Url;

fn tracking(key: &str, host: &str) -> bool {
    let domain = |name: &str| {
        host == name
            || host
                .strip_suffix(name)
                .is_some_and(|prefix| prefix.ends_with('.'))
    };
    key.starts_with("utm_")
        || matches!(
            key,
            "fbclid"
                | "gclid"
                | "dclid"
                | "msclkid"
                | "twclid"
                | "ttclid"
                | "gbraid"
                | "wbraid"
                | "mc_cid"
                | "mc_eid"
                | "_ga"
                | "_gl"
                | "srsltid"
                | "yclid"
                | "igshid"
                | "li_fat_id"
                | "mkt_tok"
                | "vero_id"
                | "oly_anon_id"
                | "oly_enc_id"
                | "__s"
                | "hsctatracking"
                | "_hsenc"
                | "_hsmi"
        )
        || (key == "si" && (domain("youtube.com") || domain("youtu.be") || domain("spotify.com")))
        || (key == "igsh" && domain("instagram.com"))
        || (key == "ref_src" && (domain("twitter.com") || domain("x.com")))
}

fn clean_url(raw: &str) -> Option<String> {
    let (url, fragment) = raw.split_at(raw.find('#').unwrap_or(raw.len()));
    let (base, query) = url.split_once('?')?;
    let parsed = if raw.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("www.")) {
        Url::parse(&format!("https://{url}"))
    } else {
        Url::parse(url)
    }
    .ok()?;
    let host = parsed.host_str()?;
    let mut kept = Vec::new();
    let mut changed = false;
    for part in query.split('&') {
        let key = part.split('=').next()?;
        let key = url::form_urlencoded::parse(key.as_bytes())
            .next()
            .map_or(String::new(), |(name, _)| name.to_ascii_lowercase());
        // A signature can cover the entire original query string.
        if matches!(
            key.as_str(),
            "x-amz-signature" | "x-goog-signature" | "signature" | "oauth_signature" | "sig"
        ) {
            return None;
        }
        if tracking(&key, host) {
            changed = true
        } else {
            kept.push(part)
        }
    }
    if !changed {
        return None;
    }
    let query = kept.join("&");
    let separator = if query.is_empty() { "" } else { "?" };
    Some(format!("{base}{separator}{query}{fragment}"))
}

/// Clean HTTP(S) and www links in copied plain text. Retain whitespace, URL
/// encoding, query order, repeated keys, fragments and surrounding punctuation.
pub fn strip_tracking(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((start, _)) = rest.char_indices().find(|&(i, c)| {
        matches!(c, 'h' | 'H' | 'w' | 'W')
            && ["https://", "http://", "www."].iter().any(|prefix| {
                rest[i..]
                    .get(..prefix.len())
                    .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
            })
            && !rest[..i]
                .ends_with(|ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '@' | '.'))
    }) {
        result.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`' | '“' | '”' | '‘' | '’')
            })
            .unwrap_or(rest.len());
        let token = &rest[..end];
        let raw = token.trim_end_matches([
            '.', ',', ';', ':', '!', '?', ')', ']', '}', '\'', '。', '，',
        ]);
        if let Some(clean) = clean_url(raw) {
            result.push_str(&clean)
        } else {
            result.push_str(raw)
        }
        result.push_str(&token[raw.len()..]);
        rest = &rest[end..];
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_text_query_encoding_and_fragments() {
        assert_eq!(
            strip_tracking(
                "🚀 [docs](HTTPS://EXAMPLE.org/p?UTM_medium=hey&a=one%20two&a=b+c&%66bclid=123#top).\nwww.example.org?gclid=hi!"
            ),
            "🚀 [docs](HTTPS://EXAMPLE.org/p?a=one%20two&a=b+c#top).\nwww.example.org!"
        );
        assert_eq!(
            strip_tracking("https://youtu.be/abc?si=x&t=2 https://www.instagram.com/p/x?igsh=abc"),
            "https://youtu.be/abc?t=2 https://www.instagram.com/p/x"
        );
    }
    #[test]
    fn leaves_ambiguous_keys_signed_links_and_non_urls_intact() {
        for value in [
            "  a=b&utm_source=foo\r\n",
            "https://notyoutube.com/?si=xyz&ref=1&source=x#?utm_source=x",
            "https://x.org/?utm_source=a&X-Amz-Signature=z",
            "https://example.com/?redirect=https%3A%2F%2Fx.com%3Futm_source%3Dx",
            "https://?utm_source=a",
            "https://example.org/path#utm_id=1",
        ] {
            assert_eq!(strip_tracking(value), value)
        }
    }
}
