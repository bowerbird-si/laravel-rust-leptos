//! Fluent HTTP test assertions for Leptos SSR responses in Laravel integration tests.

use laravel::testing::TestResponse;
use serde::de::DeserializeOwned;

/// Extension trait adding [`assert_leptos`](Self::assert_leptos) to Laravel's [`TestResponse`].
pub trait LeptosTestResponseExt {
    /// Parses the HTML response for fluent Leptos assertions (title, visible text, islands,
    /// props, hydration scripts, CSRF token, and SEO tags).
    #[track_caller]
    fn assert_leptos(&self) -> AssertableLeptos<'_>;
}

impl LeptosTestResponseExt for TestResponse {
    #[track_caller]
    fn assert_leptos(&self) -> AssertableLeptos<'_> {
        let html = self.text();
        let content_type = self.header("content-type").unwrap_or_default();
        assert!(
            content_type.contains("text/html"),
            "expected an HTML Leptos response, got Content-Type `{content_type}`"
        );
        AssertableLeptos { response: self, html }
    }
}

/// Fluent assertions over a server-rendered Leptos HTML response.
#[derive(Debug)]
pub struct AssertableLeptos<'a> {
    response: &'a TestResponse,
    html: String,
}

impl<'a> AssertableLeptos<'a> {
    /// Returns the underlying [`TestResponse`].
    #[must_use]
    pub const fn response(&self) -> &'a TestResponse {
        self.response
    }

    /// Returns the raw HTML body of the response.
    #[must_use]
    pub fn html(&self) -> &str {
        &self.html
    }

    /// Returns the `<head>...</head>` slice if present.
    #[must_use]
    pub fn head(&self) -> Option<&str> {
        extract_tag_inner(&self.html, "head")
    }

    /// Returns the extracted `<title>` text (HTML-unescaped), if present.
    #[must_use]
    pub fn title_text(&self) -> Option<String> {
        let scope = self.head().unwrap_or(&self.html);
        extract_tag_inner(scope, "title").map(unescape_html)
    }

    /// Returns the visible body text with `<script>`, `<style>`, and HTML tags stripped and
    /// whitespace normalized.
    #[must_use]
    pub fn visible_text(&self) -> String {
        let body = extract_tag_inner(&self.html, "body").unwrap_or(&self.html);
        strip_html_to_text(body)
    }

    /// Returns all `<leptos-island>` `data-component` names found in the document, in order.
    #[must_use]
    pub fn islands(&self) -> Vec<String> {
        parse_islands(&self.html)
            .into_iter()
            .map(|island| island.component)
            .collect()
    }

    /// Asserts that `<title>` equals `expected`.
    ///
    /// # Panics
    ///
    /// Panics if the document has no `<title>` or its text differs from `expected`.
    #[track_caller]
    pub fn title(&self, expected: &str) -> &Self {
        let actual = self.title_text();
        assert_eq!(
            actual.as_deref(),
            Some(expected),
            "expected <title> to be `{expected}`, got `{actual:?}`"
        );
        self
    }

    /// Asserts that `<title>` contains `substring`.
    ///
    /// # Panics
    ///
    /// Panics if `<title>` is missing or does not contain `substring`.
    #[track_caller]
    pub fn title_contains(&self, substring: &str) -> &Self {
        let actual = self.title_text().unwrap_or_default();
        assert!(
            actual.contains(substring),
            "expected <title> `{actual}` to contain `{substring}`"
        );
        self
    }

    /// Asserts that the visible body text (with tags/scripts stripped) contains `expected`.
    ///
    /// # Panics
    ///
    /// Panics if `expected` does not appear in the visible body text.
    #[track_caller]
    pub fn see_text(&self, expected: &str) -> &Self {
        let text = self.visible_text();
        assert!(
            text.contains(expected),
            "expected visible text to contain `{expected}`.\nVisible text: {text}"
        );
        self
    }

    /// Asserts that the visible body text does not contain `unexpected`.
    ///
    /// # Panics
    ///
    /// Panics if `unexpected` appears in the visible body text.
    #[track_caller]
    pub fn dont_see_text(&self, unexpected: &str) -> &Self {
        let text = self.visible_text();
        assert!(
            !text.contains(unexpected),
            "expected visible text NOT to contain `{unexpected}`.\nVisible text: {text}"
        );
        self
    }

    /// Asserts that the raw HTML contains `markup`.
    ///
    /// # Panics
    ///
    /// Panics if `markup` is not present in the raw HTML.
    #[track_caller]
    pub fn see_html(&self, markup: &str) -> &Self {
        assert!(self.html.contains(markup), "expected HTML to contain `{markup}`");
        self
    }

    /// Asserts that the raw HTML does not contain `markup`.
    ///
    /// # Panics
    ///
    /// Panics if `markup` appears in the raw HTML.
    #[track_caller]
    pub fn dont_see_html(&self, markup: &str) -> &Self {
        assert!(
            !self.html.contains(markup),
            "expected HTML NOT to contain `{markup}`"
        );
        self
    }

    /// Asserts that the document includes a `<leptos-island>` whose `data-component` matches
    /// `name` (either exact or matching the component suffix after `::` / `_`).
    ///
    /// # Panics
    ///
    /// Panics if no matching `<leptos-island>` is found.
    #[track_caller]
    pub fn has_island(&self, name: &str) -> &Self {
        let islands = self.islands();
        assert!(
            islands.iter().any(|component| island_matches(component, name)),
            "expected a <leptos-island> matching `{name}`, found: {islands:?}"
        );
        self
    }

    /// Asserts that no `<leptos-island>` matches `name`.
    ///
    /// # Panics
    ///
    /// Panics if a matching `<leptos-island>` is found.
    #[track_caller]
    pub fn no_island(&self, name: &str) -> &Self {
        let islands = self.islands();
        assert!(
            !islands.iter().any(|component| island_matches(component, name)),
            "expected no <leptos-island> matching `{name}`, found: {islands:?}"
        );
        self
    }

    /// Asserts the total number of `<leptos-island>` elements in the response.
    ///
    /// # Panics
    ///
    /// Panics if the count differs from `expected`.
    #[track_caller]
    pub fn island_count(&self, expected: usize) -> &Self {
        let islands = self.islands();
        assert_eq!(
            islands.len(),
            expected,
            "expected {expected} islands, found {}: {islands:?}",
            islands.len()
        );
        self
    }

    /// Deserializes the JSON `data-props` payload of the first `<leptos-island>` matching `name`.
    ///
    /// # Panics
    ///
    /// Panics if the island is absent or its `data-props` cannot be parsed into `T`.
    #[track_caller]
    pub fn island_props<T: DeserializeOwned>(&self, name: &str) -> T {
        let islands = parse_islands(&self.html);
        let Some(island) = islands
            .iter()
            .find(|island| island_matches(&island.component, name))
        else {
            let names: Vec<_> = islands.iter().map(|i| i.component.as_str()).collect();
            panic!("expected a <leptos-island> matching `{name}`, found: {names:?}");
        };
        let raw = island.props.as_deref().unwrap_or("{}");
        let decoded = unescape_html(raw);
        match serde_json::from_str(&decoded) {
            Ok(parsed) => parsed,
            Err(error) => {
                panic!("failed to deserialize island `{name}` props `{decoded}`: {error}")
            }
        }
    }

    /// Asserts that the response includes Leptos hydration preload/module script tags.
    ///
    /// # Panics
    ///
    /// Panics if the hydration script tags are missing.
    #[track_caller]
    pub fn has_hydration_scripts(&self) -> &Self {
        assert!(
            self.html.contains(r#"rel="modulepreload""#) && self.html.contains(r#"type="application/wasm""#),
            "expected Leptos hydration scripts in response HTML"
        );
        self
    }

    /// Asserts that the response does not include Leptos WASM/JS hydration scripts.
    ///
    /// # Panics
    ///
    /// Panics if hydration script tags are present.
    #[track_caller]
    pub fn no_hydration_scripts(&self) -> &Self {
        assert!(
            !self.html.contains(r#"type="application/wasm""#),
            "expected no Leptos WASM hydration scripts in response HTML"
        );
        self
    }

    /// Asserts that `<head>` contains a `<meta name="csrf-token" content="...">` tag with a
    /// non-empty token.
    ///
    /// # Panics
    ///
    /// Panics if the CSRF meta tag is missing or empty.
    #[track_caller]
    pub fn has_csrf_meta(&self) -> &Self {
        let token = self.csrf_token();
        assert!(!token.is_empty(), "expected non-empty csrf-token meta tag");
        self
    }

    /// Extracts the CSRF token from `<meta name="csrf-token" content="...">`.
    ///
    /// # Panics
    ///
    /// Panics if the meta tag is missing.
    #[track_caller]
    #[must_use]
    pub fn csrf_token(&self) -> String {
        let Some((_, after)) = self.html.split_once(r#"<meta name="csrf-token" content=""#) else {
            panic!("missing <meta name=\"csrf-token\" content=\"...\"> tag");
        };
        let Some((token, _)) = after.split_once('"') else {
            panic!("malformed csrf-token meta tag");
        };
        unescape_html(token)
    }

    /// Asserts that `<head>` contains `<link rel="canonical" href="{url}">`.
    ///
    /// # Panics
    ///
    /// Panics if the canonical link is missing.
    #[track_caller]
    pub fn has_canonical(&self, url: &str) -> &Self {
        let head = self.head().unwrap_or(&self.html);
        let expected = format!(r#"<link rel="canonical" href="{url}""#);
        assert!(
            head.contains(&expected),
            "expected canonical link `{expected}` in <head>"
        );
        self
    }

    /// Asserts that `<head>` contains an alternate `hreflang` link for `lang` and `url`.
    ///
    /// # Panics
    ///
    /// Panics if the alternate link is missing.
    #[track_caller]
    pub fn has_alternate(&self, lang: &str, url: &str) -> &Self {
        let head = self.head().unwrap_or(&self.html);
        let form_a = format!(r#"rel="alternate" hreflang="{lang}" href="{url}""#);
        let form_b = format!(r#"rel="alternate" href="{url}" hreflang="{lang}""#);
        assert!(
            head.contains(&form_a) || head.contains(&form_b),
            "expected alternate link for `{lang}` -> `{url}` in <head>"
        );
        self
    }

    /// Asserts that `<head>` contains a `<script type="application/ld+json">` block referencing
    /// `"@type":"{schema_type}"`.
    ///
    /// # Panics
    ///
    /// Panics if no matching JSON-LD block is found.
    #[track_caller]
    pub fn has_json_ld(&self, schema_type: &str) -> &Self {
        let head = self.head().unwrap_or(&self.html);
        let compact = format!(r#""@type":"{schema_type}""#);
        let spaced = format!(r#""@type": "{schema_type}""#);
        assert!(
            head.contains(r#"type="application/ld+json""#)
                && (head.contains(&compact) || head.contains(&spaced)),
            "expected JSON-LD schema `@type` `{schema_type}` in <head>"
        );
        self
    }
}

struct IslandTag {
    component: String,
    props: Option<String>,
}

fn parse_islands(html: &str) -> Vec<IslandTag> {
    let mut islands = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("<leptos-island") {
        let after_tag = &rest[pos + "<leptos-island".len()..];
        let Some(end) = after_tag.find('>') else {
            break;
        };
        let attrs = &after_tag[..end];
        if let Some(component) = extract_attr(attrs, "data-component") {
            let props = extract_attr(attrs, "data-props");
            islands.push(IslandTag { component, props });
        }
        rest = &after_tag[end + 1..];
    }
    islands
}

fn island_matches(actual: &str, expected: &str) -> bool {
    if actual == expected {
        return true;
    }
    let without_hash = match actual.rsplit_once('_') {
        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => actual,
    };
    let normalized_actual = without_hash.to_ascii_lowercase().replace('_', "");
    let normalized_expected = expected.to_ascii_lowercase().replace('_', "");
    normalized_actual == normalized_expected
        || without_hash
            .rsplit('_')
            .next()
            .is_some_and(|tail| tail.eq_ignore_ascii_case(expected))
        || without_hash.ends_with(&format!("_{expected}"))
}

fn extract_attr(attrs: &str, name: &str) -> Option<String> {
    let needle_double = format!(r#"{name}=""#);
    if let Some((_, after)) = attrs.split_once(&needle_double) {
        let (value, _) = after.split_once('"')?;
        return Some(value.to_owned());
    }
    let needle_single = format!("{name}='");
    if let Some((_, after)) = attrs.split_once(&needle_single) {
        let (value, _) = after.split_once('\'')?;
        return Some(value.to_owned());
    }
    None
}

fn extract_tag_inner<'a>(html: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = html.find(&open)?;
    let after_open = &html[start + open.len()..];
    let gt = after_open.find('>')?;
    let content = &after_open[gt + 1..];
    let end = content.find(&close)?;
    Some(&content[..end])
}

fn strip_html_to_text(html: &str) -> String {
    let without_scripts = remove_tag_blocks(html, "script");
    let without_styles = remove_tag_blocks(&without_scripts, "style");

    let mut raw = String::with_capacity(without_styles.len());
    let mut in_tag = false;
    for ch in without_styles.chars() {
        match ch {
            '<' => {
                in_tag = true;
                raw.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => raw.push(ch),
            _ => {}
        }
    }

    let decoded = unescape_html(&raw);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn remove_tag_blocks(input: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut output = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(&open) {
        output.push_str(&rest[..start]);
        let after = &rest[start + open.len()..];
        if let Some(end) = after.find(&close) {
            rest = &after[end + close.len()..];
        } else {
            return output;
        }
    }
    output.push_str(rest);
    output
}

fn unescape_html(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_islands_and_matches_names() {
        let html = r#"<leptos-island data-component="rating_stars" data-props="{&quot;id&quot;:42}"><span>5</span></leptos-island>"#;
        let islands = parse_islands(html);
        assert_eq!(islands.len(), 1);
        assert_eq!(islands[0].component, "rating_stars");
        assert!(island_matches(&islands[0].component, "RatingStars"));
        assert!(island_matches(&islands[0].component, "rating_stars"));
        assert!(island_matches("RatingStars_11230072898271751385", "RatingStars"));
        assert!(island_matches("rating_stars_987654321", "RatingStars"));
        assert_eq!(
            unescape_html(islands[0].props.as_deref().unwrap()),
            r#"{"id":42}"#
        );
    }

    #[test]
    fn strips_scripts_styles_and_tags_to_visible_text() {
        let html = r#"<style>.a{color:red}</style><h1>Hello &amp; Welcome</h1><script>alert("x")</script><p>Free   pages</p>"#;
        assert_eq!(strip_html_to_text(html), "Hello & Welcome Free pages");
    }
}
