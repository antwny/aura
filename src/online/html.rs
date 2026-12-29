//! HTML text helpers shared by the catalogue scrapers.

/// Decodes named and numeric character references in one pass, so `&amp;#39;`
/// stays `&#39;`. Unknown references and bare ampersands are kept as they are.
/// Non-breaking spaces become plain ones, because titles are also search text.
pub(crate) fn decode_entities(value: &str) -> String {
    html_escape::decode_html_entities(value).replace('\u{a0}', " ")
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
            ("Pok&eacute;mon &mdash; Fa&ccedil;ade", "Pokémon — Façade"),
            ("Hero&rsquo;s &ldquo;Day&rdquo; &hearts;", "Hero’s “Day” ♥"),
            ("Non&#160;breaking&#xA0;space", "Non breaking space"),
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
