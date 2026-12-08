use futures::StreamExt as _;
use leptos_meta::ServerMetaContextOutput;

const MARKER: &str = "<!--HEAD-->";
use crate::meta_title::encode_metadata_title;

/// Isolate the exact markup emitted by leptos_meta, so a title is encoded before
/// the metadata is inserted into the real document. Put synthetic html/body
/// openings before the marker to keep their attribute injections out of the
/// metadata payload.
pub(crate) async fn inject_safe_metadata(mut html: String, meta: ServerMetaContextOutput) -> String {
    const PREFIX: &str = "<html><body><!--HEAD-->";
    const SUFFIX: &str = "</head>";
    if !html.contains(SUFFIX) {
        return html;
    }
    let template = format!("{PREFIX}{SUFFIX}");
    let rendered = meta
        .inject_meta_context(futures::stream::iter([template]))
        .await
        .collect::<String>()
        .await;
    let Some((attrs, metadata)) = rendered.strip_suffix(SUFFIX).and_then(|s| s.split_once(MARKER)) else {
        return html;
    };
    let Some(metadata) = encode_metadata_title(metadata) else {
        // An unknown upstream output shape is safer to omit than to insert raw.
        return html;
    };
    if let Some(position) = html
        .find(MARKER)
        .map(|pos| pos + MARKER.len())
        .or_else(|| html.find(SUFFIX))
    {
        html.insert_str(position, &metadata);
    }
    if let Some((html_attrs, body_attrs)) = attrs
        .strip_prefix("<html")
        .and_then(|s| s.strip_suffix('>'))
        .and_then(|s| s.split_once("><body"))
    {
        insert_attrs(&mut html, "<html", html_attrs);
        insert_attrs(&mut html, "<body", body_attrs);
    }
    html
}

fn insert_attrs(html: &mut String, tag: &str, attrs: &str) {
    if !attrs.is_empty()
        && let Some(start) = html.find(tag)
    {
        html.insert_str(start + tag.len(), attrs);
    }
}
