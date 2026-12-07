//! HTML document shell components bridging Laravel head metadata, CSRF tokens, stylesheets,
//! and Leptos hydration scripts.

use leptos::prelude::*;
use leptos::tachys::hydration::Cursor;
use leptos::tachys::view::add_attr::AddAnyAttr;
use leptos::tachys::view::{Position, PositionState};
use leptos_meta::MetaTags;

use crate::assets::LeptosAssets;

/// Sentinel comment emitted around hydration scripts so [`crate::render::LeptosResponse`] can
/// strip them when `skip_wasm_without_islands` is enabled and no `<leptos-island` appears.
pub(crate) const SCRIPTS_OPEN_MARKER: &str = "<!--laravel-leptos:scripts:start-->";
/// Closing sentinel comment for [`SCRIPTS_OPEN_MARKER`].
pub(crate) const SCRIPTS_CLOSE_MARKER: &str = "<!--laravel-leptos:scripts:end-->";

/// Internal view that writes pre-rendered, trusted HTML directly into the SSR buffer without
/// wrapping it in a container element.
struct RawHtml(String);

impl Render for RawHtml {
    type State = ();

    fn build(self) -> Self::State {}

    fn rebuild(self, _state: &mut Self::State) {}
}

impl AddAnyAttr for RawHtml {
    type Output<SomeNewAttr: leptos::tachys::html::attribute::Attribute> = Self;

    fn add_any_attr<NewAttr: leptos::tachys::html::attribute::Attribute>(
        self,
        _attr: NewAttr,
    ) -> Self::Output<NewAttr>
    where
        Self::Output<NewAttr>: RenderHtml,
    {
        self
    }
}

impl RenderHtml for RawHtml {
    type AsyncOutput = Self;
    type Owned = Self;

    const MIN_LENGTH: usize = 0;

    fn dry_resolve(&mut self) {}

    async fn resolve(self) -> Self::AsyncOutput {
        self
    }

    fn to_html_with_buf(
        self,
        buf: &mut String,
        _position: &mut Position,
        _escape: bool,
        _mark_branches: bool,
        _extra_attrs: Vec<leptos::tachys::html::attribute::any_attribute::AnyAttribute>,
    ) {
        buf.push_str(&self.0);
    }

    fn hydrate<const FROM_SERVER: bool>(self, _cursor: &Cursor, _position: &PositionState) -> Self::State {}

    fn into_owned(self) -> Self::Owned {
        self
    }
}

/// Metadata and asset URLs automatically provided to the application shell during SSR.
#[derive(Debug, Clone)]
pub struct ShellContext {
    /// Asset manager for built JS, WASM, and CSS bundles.
    pub assets: LeptosAssets,
    /// Pre-rendered HTML tags from `laravel::head::render()`.
    pub laravel_head: String,
    /// Active Laravel session CSRF token, if the request has a session.
    pub csrf_token: Option<String>,
    /// Whether islands hydration mode is active.
    pub islands: bool,
    /// Whether the Leptos islands router script should be included.
    pub islands_router: bool,
}

impl ShellContext {
    /// Returns the active [`ShellContext`] from Leptos context, if rendering inside
    /// `laravel_leptos`.
    #[must_use]
    pub fn current() -> Option<Self> {
        use_context::<Self>()
    }
}

/// Renders Laravel's `<head>` tags (`laravel::head::render()`) followed by `leptos_meta`'s
/// `<MetaTags />` anchor so both Laravel head layers and Leptos `<Title>` / `<Meta>` / `<Link>`
/// components work together in one `<head>`.
#[component]
pub fn LaravelHead() -> impl IntoView {
    let head_html = ShellContext::current()
        .map(|ctx| ctx.laravel_head)
        .unwrap_or_default();

    view! {
        <MetaTags />
        {(!head_html.is_empty()).then_some(RawHtml(head_html))}
    }
}

/// Renders `<meta name="csrf-token" content="...">` when the active request has a Laravel session.
#[component]
pub fn CsrfMeta() -> impl IntoView {
    let token = ShellContext::current()
        .and_then(|ctx| ctx.csrf_token)
        .filter(|token| !token.is_empty());

    token.map(|token| view! { <meta name="csrf-token" content=token /> })
}

/// Renders a cache-busted `<link rel="stylesheet">` for the built CSS asset when present.
#[component]
pub fn LeptosStylesheet() -> impl IntoView {
    let href = ShellContext::current().and_then(|ctx| ctx.assets.css_url());
    href.map(|href| view! { <link rel="stylesheet" href=href /> })
}

/// Renders `<link rel="modulepreload">`, `<link rel="preload" as="fetch" type="application/wasm">`,
/// and the content-hashed Leptos hydration bootstrap script.
///
/// Unlike upstream `HydrationScripts`, this component uses `?v=<sha256>` cache busting computed
/// from the built assets directly, so it works in read-only distroless containers without a
/// `hash.txt` file beside the server executable.
#[component]
pub fn LeptosScripts() -> impl IntoView {
    let Some(ctx) = ShellContext::current() else {
        return ().into_any();
    };
    let js_url = ctx.assets.js_url();
    let wasm_url = ctx.assets.wasm_url();

    if ctx.islands
        && let Some(sc) = Owner::current_shared_context()
    {
        sc.set_is_hydrating(false);
    }

    let bootstrap = if ctx.islands {
        islands_bootstrap_script(&js_url, &wasm_url)
    } else {
        full_hydration_bootstrap_script(&js_url, &wasm_url)
    };

    let markup = format!(
        concat!(
            "{open}",
            r#"<link rel="modulepreload" href="{js}" crossorigin>"#,
            r#"<link rel="preload" href="{wasm}" as="fetch" type="application/wasm" crossorigin>"#,
            r#"<script type="module">{bootstrap}</script>"#,
            "{close}"
        ),
        open = SCRIPTS_OPEN_MARKER,
        js = escape_attr(&js_url),
        wasm = escape_attr(&wasm_url),
        bootstrap = bootstrap,
        close = SCRIPTS_CLOSE_MARKER,
    );

    RawHtml(markup).into_any()
}

/// Minimal default HTML5 shell used when an application does not register a custom `.shell(...)`.
pub fn default_shell(content: AnyView) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <CsrfMeta />
                <LaravelHead />
                <LeptosStylesheet />
                <LeptosScripts />
            </head>
            <body>
                {content}
            </body>
        </html>
    }
}

/// Removes the hydration script block emitted by [`LeptosScripts`] when a page has no islands and
/// `skip_wasm_without_islands` is enabled.
pub(crate) fn strip_hydration_scripts(html: String) -> String {
    let mut output = html;
    while let Some(start) = output.find(SCRIPTS_OPEN_MARKER) {
        if let Some(rel_end) = output[start..].find(SCRIPTS_CLOSE_MARKER) {
            let end = start + rel_end + SCRIPTS_CLOSE_MARKER.len();
            output.replace_range(start..end, "");
        } else {
            break;
        }
    }
    output
}

/// Strips only the sentinel comments while keeping the hydration tags intact.
pub(crate) fn clean_script_markers(html: String) -> String {
    html.replace(SCRIPTS_OPEN_MARKER, "")
        .replace(SCRIPTS_CLOSE_MARKER, "")
}

fn escape_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn islands_bootstrap_script(js_url: &str, wasm_url: &str) -> String {
    let js = serde_json::to_string(js_url).unwrap_or_else(|_| "\"/pkg/app.js\"".to_owned());
    let wasm = serde_json::to_string(wasm_url).unwrap_or_else(|_| "\"/pkg/app.wasm\"".to_owned());
    // Matches Leptos 0.8's islands traversal protocol while loading content-hashed URLs.
    format!(
        r#"((j,w)=>{{let m=[];const i=c=>"requestIdleCallback"in window?requestIdleCallback(c):c();async function h(e,d,o){{const f=o[d];if(f){{const b=m[m.length-1];if(b)b();const r=f(e);if(r&&r.then)await r;}}}}async function t(n,o){{if(n.nodeType!==1)return;const g=n.tagName.toLowerCase();if(g==="leptos-island"){{await h(n,n.dataset.component||null,o);for(const c of n.children)await t(c,o);}}else if(g==="leptos-children"){{m.push(n.$$on_hydrate);for(const c of n.children)await t(c,o);m.pop();}}else{{for(const c of n.children)await t(c,o);}}}}i(()=>{{import(j).then(o=>{{o.default({{module_or_path:w}}).then(()=>{{o.hydrate();t(document.body,o);}});window.__hydrateIsland=(e,d)=>h(e,d,o);}});}});}})({js},{wasm});"#
    )
}

fn full_hydration_bootstrap_script(js_url: &str, wasm_url: &str) -> String {
    let js = serde_json::to_string(js_url).unwrap_or_else(|_| "\"/pkg/app.js\"".to_owned());
    let wasm = serde_json::to_string(wasm_url).unwrap_or_else(|_| "\"/pkg/app.wasm\"".to_owned());
    format!(r#"import({js}).then(o=>o.default({{module_or_path:{wasm}}}).then(()=>o.hydrate()));"#)
}
