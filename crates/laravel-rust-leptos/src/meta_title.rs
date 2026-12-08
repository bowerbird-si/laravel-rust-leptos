const TITLE_OPEN: &str = "<title>";
const TITLE_CLOSE: &str = "</title>";

/// The upstream SSR bridge emits its registered link/meta/style/script tags,
/// followed by the final formatted title. Walk those generated tags to find
/// the start of the title; its end is the final generated closing tag.
pub(crate) fn encode_metadata_title(metadata: &str) -> Option<String> {
    let mut rest = metadata;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return Some(metadata.to_owned());
        }
        if let Some(title) = rest
            .strip_prefix(TITLE_OPEN)
            .and_then(|s| s.strip_suffix(TITLE_CLOSE))
        {
            let start = metadata.len() - rest.len() + TITLE_OPEN.len();
            let text = title
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            return Some(format!("{}{text}{TITLE_CLOSE}", &metadata[..start]));
        }

        let tag_end = rest
            .strip_prefix('<')?
            .find(|c: char| c.is_ascii_whitespace() || c == '>')?
            + 1;
        let name = &rest[1..tag_end];
        let tail = after_start_tag(&rest[tag_end..])?;
        rest = match name {
            "link" | "meta" => tail,
            "script" => tail.split_once("</script>")?.1,
            "style" => tail.split_once("</style>")?.1,
            _ => return None,
        };
    }
}

fn after_start_tag(rest: &str) -> Option<&str> {
    let mut quote = None;
    for (i, c) in rest.char_indices() {
        match (quote, c) {
            (None, '>') => return Some(&rest[i + 1..]),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_title_after_generated_tags() {
        let metadata = r#"<meta content="1 > 0"><script>const text = "<title>";</script><title>Scores < 5 & notes</title>"#;
        let expected = r#"<meta content="1 > 0"><script>const text = "<title>";</script><title>Scores &lt; 5 &amp; notes</title>"#;
        assert_eq!(encode_metadata_title(metadata).as_deref(), Some(expected));
    }
}
