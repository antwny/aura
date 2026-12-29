//! HTML text helpers shared by the catalogue scrapers.

/// Decodes character references in one pass, so `&amp;#39;` stays `&#39;`.
/// Unknown references and bare ampersands are kept as they are.
pub(crate) fn decode_entities(value: &str) -> String {
    let mut decoded = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(index) = rest.find('&') {
        decoded.push_str(&rest[..index]);
        rest = &rest[index + 1..];
        let reference = rest
            .split_once(';')
            .and_then(|(name, tail)| Some((character(name)?, tail)));
        if let Some((ch, tail)) = reference {
            decoded.push(ch);
            rest = tail;
        } else {
            decoded.push('&');
        }
    }
    decoded.push_str(rest);
    decoded
}

fn character(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        return code.ok().and_then(char::from_u32);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "hellip" => '…',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::decode_entities;

    #[test]
    fn decodes_the_references_the_catalogues_use() {
        for (html, text) in [
            ("Hell&#8217;s Paradise", "Hell’s Paradise"),
            ("Ada Wong &#8211; Rainfall", "Ada Wong – Rainfall"),
            ("Rock &#038; Roll", "Rock & Roll"),
            ("Don&#039;t &#39;stop&apos;", "Don't 'stop'"),
            ("Star &#x2728;&#X26AB;", "Star \u{2728}\u{26AB}"),
            ("Sea &amp; Sky &hellip;", "Sea & Sky …"),
            ("&lt;b&gt; &quot;x&quot;&nbsp;y", "<b> \"x\" y"),
        ] {
            assert_eq!(decode_entities(html), text);
        }
    }

    #[test]
    fn decodes_only_once() {
        assert_eq!(decode_entities("&amp;#39; &amp;lt;"), "&#39; &lt;");
    }

    #[test]
    fn keeps_bare_ampersands_and_unknown_references() {
        for text in ["Jasmine & Rajah", "a &unknown; b", "&#xZZ; &#; &;", "end &", "é & ü; ñ"] {
            assert_eq!(decode_entities(text), text);
        }
        assert_eq!(decode_entities("Spice & Wolf&#8217;s"), "Spice & Wolf’s");
    }
}
