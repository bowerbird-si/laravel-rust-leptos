//! View-mode SSR rendering for Laravel handlers.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use axum::body::Body;
use futures::StreamExt;
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use hydration_context::{SharedContext, SsrSharedContext};
use laravel::http::{IntoResponse, Request, Response};
use leptos::prelude::*;
use leptos_meta::{ServerMetaContext, ServerMetaContextOutput};
use leptos_router::location::RequestUrl;

use crate::components::CsrfToken;
use crate::error::Error;
use crate::meta::inject_safe_metadata;
use crate::request::LaravelRequest;
use crate::runtime::{ContextBundle, LeptosRuntime, ResponseOptions};
use crate::shell::{ShellContext, clean_script_markers, strip_hydration_scripts};

type ViewFactory = Box<dyn FnOnce() -> AnyView + Send>;

/// An HTTP response produced by [`render`] or [`render_fragment`].
///
/// Implements [`laravel::http::IntoResponse`] so Laravel handlers can return it directly, and
/// supports chaining status codes and custom headers before returning.
#[must_use = "a LeptosResponse does nothing unless returned from a handler"]
pub struct LeptosResponse {
    runtime: LeptosRuntime,
    request: LaravelRequest,
    contexts: Option<ContextBundle>,
    view_fn: ViewFactory,
    use_shell: bool,
    status: Option<StatusCode>,
    headers: HeaderMap,
    laravel_head: Option<Result<String, Error>>,
}

impl fmt::Debug for LeptosResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LeptosResponse")
            .field("use_shell", &self.use_shell)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl LeptosResponse {
    /// Overrides the HTTP status code on the rendered response.
    pub fn with_status(mut self, status: StatusCode) -> Self {
        self.status = Some(status);
        self
    }

    /// Adds or replaces an HTTP header on the rendered response.
    pub fn with_header(mut self, name: impl TryInto<HeaderName>, value: impl TryInto<HeaderValue>) -> Self {
        if let (Ok(name), Ok(value)) = (name.try_into(), value.try_into()) {
            self.headers.insert(name, value);
        }
        self
    }

    /// Renders only the view component without wrapping it in the configured HTML document shell.
    pub const fn without_shell(mut self) -> Self {
        self.use_shell = false;
        self
    }

    /// Replaces the HTML fragment rendered by [`crate::LaravelHead`] with explicit HTML instead
    /// of calling `laravel::head::render()`.
    pub fn with_laravel_head(mut self, head_html: impl Into<String>) -> Self {
        self.laravel_head = Some(Ok(head_html.into()));
        self
    }

    /// Renders this response to an HTML string without constructing an HTTP [`Response`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidRequestUrl`] for an invalid URL or [`Error::HeadRender`]
    /// if `laravel::head::render()` fails.
    pub async fn render_html(self) -> Result<String, Error> {
        let Self {
            runtime,
            request,
            contexts,
            view_fn,
            use_shell,
            laravel_head,
            ..
        } = self;

        let head_html = if use_shell {
            resolve_laravel_head(laravel_head)?
        } else {
            String::new()
        };
        let url = checked_url(&request, None)?;
        let (raw_html, meta_rx, _, owner) =
            render_sync_inner(&runtime, &request, url, contexts, view_fn, use_shell, head_html);
        Ok(finalize_rendered_html_async(raw_html, meta_rx, use_shell, &runtime, owner).await)
    }
}

impl IntoResponse for LeptosResponse {
    fn into_response(self) -> Response {
        let Self {
            runtime,
            request,
            contexts,
            view_fn,
            use_shell,
            status,
            headers,
            laravel_head,
        } = self;

        let Ok(url) = checked_url(&request, None) else {
            return Response::new(StatusCode::BAD_REQUEST);
        };
        let head = if use_shell {
            resolve_laravel_head(laravel_head)
        } else {
            Ok(String::new())
        };
        match head {
            Ok(head_html) => {
                let (raw_html, meta_rx, options, owner) =
                    render_sync_inner(&runtime, &request, url, contexts, view_fn, use_shell, head_html);
                let stream = futures::stream::once(async move {
                    let html =
                        finalize_rendered_html_async(raw_html, meta_rx, use_shell, &runtime, owner).await;
                    Ok::<_, Infallible>(html)
                });
                build_http_response(Body::from_stream(stream), options, status, headers)
            }
            Err(error) => {
                tracing::error!(%error, "failed to render Leptos response");
                Response::new(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}

/// A completed asynchronous Leptos page or fragment.
#[must_use]
pub struct RenderedLeptosResponse {
    html: String,
    options: ResponseOptions,
    status: Option<StatusCode>,
    headers: HeaderMap,
}

impl fmt::Debug for RenderedLeptosResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RenderedLeptosResponse")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl RenderedLeptosResponse {
    /// Overrides the status before returning this response from a Laravel handler.
    pub fn with_status(mut self, status: StatusCode) -> Self {
        self.status = Some(status);
        self
    }

    /// Adds or replaces a header. Invalid names or values are ignored.
    pub fn with_header(mut self, name: impl TryInto<HeaderName>, value: impl TryInto<HeaderValue>) -> Self {
        if let (Ok(name), Ok(value)) = (name.try_into(), value.try_into()) {
            self.headers.insert(name, value);
        }
        self
    }

    /// Returns the completed HTML without building an HTTP response.
    #[must_use]
    pub fn into_html(self) -> String {
        self.html
    }
}

impl IntoResponse for RenderedLeptosResponse {
    fn into_response(self) -> Response {
        build_http_response(Body::from(self.html), self.options, self.status, self.headers)
    }
}

/// Renders a Leptos view synchronously inside the application's configured shell for a Laravel
/// handler (View mode).
///
/// Any context hooks registered via `LeptosServiceProvider::provide*` are extracted from
/// `request` immediately, so `request` does not need to outlive the returned [`LeptosResponse`].
pub fn render<F, IV>(request: &Request, view_fn: F) -> LeptosResponse
where
    F: FnOnce() -> IV + Send + 'static,
    IV: IntoView + 'static,
{
    let runtime = LeptosRuntime::from_request(request);
    let contexts = runtime.extract_contexts(request);
    let snapshot = LaravelRequest::from_request(request);
    let captured_head = Some(resolve_laravel_head(None));

    LeptosResponse {
        runtime,
        request: snapshot,
        contexts: Some(contexts),
        view_fn: Box::new(move || view_fn().into_any()),
        use_shell: true,
        status: None,
        headers: HeaderMap::new(),
        laravel_head: captured_head,
    }
}

/// Renders a Leptos view without the HTML document shell (useful for partials or custom layouts).
pub fn render_fragment<F, IV>(request: &Request, view_fn: F) -> LeptosResponse
where
    F: FnOnce() -> IV + Send + 'static,
    IV: IntoView + 'static,
{
    render(request, view_fn).without_shell()
}

/// Renders a Leptos view asynchronously, awaiting any `<Suspense>` / `Resource` nodes before
/// returning the completed HTML [`RenderedLeptosResponse`].
///
/// # Errors
///
/// Returns [`Error::InvalidRequestUrl`] for an invalid URL or [`Error::HeadRender`]
/// if `laravel::head::render()` fails.
pub async fn render_async<F, IV>(request: &Request, view_fn: F) -> Result<RenderedLeptosResponse, Error>
where
    F: FnOnce() -> IV + Send + 'static,
    IV: IntoView + 'static,
{
    render_async_with_url(request, None, true, view_fn).await
}

/// Renders an asynchronous view without a document shell or page metadata.
pub async fn render_fragment_async<F, IV>(
    request: &Request,
    view_fn: F,
) -> Result<RenderedLeptosResponse, Error>
where
    F: FnOnce() -> IV + Send + 'static,
    IV: IntoView + 'static,
{
    render_async_with_url(request, None, false, view_fn).await
}

pub(crate) async fn render_async_with_url<F, IV>(
    request: &Request,
    request_url_override: Option<String>,
    use_shell: bool,
    view_fn: F,
) -> Result<RenderedLeptosResponse, Error>
where
    F: FnOnce() -> IV + Send + 'static,
    IV: IntoView + 'static,
{
    let runtime = LeptosRuntime::from_request(request);
    let contexts = runtime.extract_contexts(request);
    let snapshot = LaravelRequest::from_request(request);
    let url = checked_url(&snapshot, request_url_override.as_deref())?;
    let head_html = if use_shell {
        resolve_laravel_head(None)?
    } else {
        String::new()
    };

    let (html, options) = render_async_inner(
        &runtime,
        &snapshot,
        url,
        Some(contexts),
        Box::new(move || view_fn().into_any()),
        use_shell,
        head_html,
    )
    .await;

    Ok(RenderedLeptosResponse {
        html,
        options,
        status: None,
        headers: HeaderMap::new(),
    })
}

fn checked_url(request: &LaravelRequest, override_url: Option<&str>) -> Result<RequestUrl, Error> {
    let url = RequestUrl::new(override_url.unwrap_or_else(|| request.full_url()));
    url.parse().map_err(|_| Error::InvalidRequestUrl)?;
    Ok(url)
}

fn resolve_laravel_head(explicit: Option<Result<String, Error>>) -> Result<String, Error> {
    if let Some(head) = explicit {
        return head;
    }
    if laravel::context::Context::current().is_none() {
        return Ok(String::new());
    }
    laravel::head::render()
        .map(String::from)
        .map_err(|err| Error::HeadRender(err.to_string()))
}

fn render_sync_inner(
    runtime: &LeptosRuntime,
    request: &LaravelRequest,
    url: RequestUrl,
    contexts: Option<ContextBundle>,
    view_fn: ViewFactory,
    use_shell: bool,
    head_html: String,
) -> (String, ServerMetaContextOutput, ResponseOptions, Owner) {
    let shared_context = Arc::new(SsrSharedContext::new()) as Arc<dyn SharedContext + Send + Sync>;
    let owner = Owner::new_root(Some(Arc::clone(&shared_context)));
    let res_options = ResponseOptions::new();
    let (meta_tx, meta_rx) = ServerMetaContext::new();

    let raw_html = owner.with(|| {
        provide_render_contexts(runtime, request, url, contexts, &res_options, &meta_tx, head_html);

        let content = view_fn();
        let tree = if use_shell {
            runtime.wrap_shell(content)
        } else {
            content
        };
        tree.to_html()
    });

    (raw_html, meta_rx, res_options, owner)
}

async fn render_async_inner(
    runtime: &LeptosRuntime,
    request: &LaravelRequest,
    url: RequestUrl,
    contexts: Option<ContextBundle>,
    view_fn: ViewFactory,
    use_shell: bool,
    head_html: String,
) -> (String, ResponseOptions) {
    let _ = any_spawner::Executor::init_tokio();
    let shared_context = Arc::new(SsrSharedContext::new()) as Arc<dyn SharedContext + Send + Sync>;
    let owner = Owner::new_root(Some(Arc::clone(&shared_context)));
    let res_options = ResponseOptions::new();
    let (meta_tx, meta_rx) = ServerMetaContext::new();

    let stream = owner.with(|| {
        provide_render_contexts(runtime, request, url, contexts, &res_options, &meta_tx, head_html);

        let content = view_fn();
        let tree = if use_shell {
            runtime.wrap_shell(content)
        } else {
            content
        };
        tree.to_html_stream_in_order()
    });

    let injected = owner
        .with(|| {
            ScopedFuture::new(async move {
                let collected: String = stream.collect().await;
                while let Some(pending) = shared_context.await_deferred() {
                    pending.await;
                }
                if use_shell {
                    inject_safe_metadata(collected, meta_rx).await
                } else {
                    collected
                }
            })
        })
        .await;
    owner.unset_with_forced_cleanup();

    let html = post_process_html(injected, runtime);
    (html, res_options)
}

fn provide_render_contexts(
    runtime: &LeptosRuntime,
    request: &LaravelRequest,
    url: RequestUrl,
    contexts: Option<ContextBundle>,
    res_options: &ResponseOptions,
    meta_tx: &ServerMetaContext,
    laravel_head: String,
) {
    if runtime.config().islands
        && let Some(sc) = Owner::current_shared_context()
    {
        sc.set_is_hydrating(false);
    }
    provide_context(url);
    provide_context(meta_tx.clone());
    leptos_meta::provide_meta_context();
    provide_context(res_options.clone());
    provide_context(request.clone());
    provide_context(runtime.assets().clone());
    if let Some(token) = request.csrf_token() {
        provide_context(CsrfToken(token.to_owned()));
    }
    provide_context(ShellContext {
        assets: runtime.assets().clone(),
        laravel_head,
        csrf_token: request.csrf_token().map(str::to_owned),
        islands: runtime.config().islands,
    });
    if let Some(bundle) = contexts {
        bundle.provide_all();
    }
}

async fn finalize_rendered_html_async(
    raw_html: String,
    meta_rx: ServerMetaContextOutput,
    use_shell: bool,
    runtime: &LeptosRuntime,
    owner: Owner,
) -> String {
    let html = if use_shell {
        let _ = any_spawner::Executor::init_tokio();
        owner
            .with(|| ScopedFuture::new(inject_safe_metadata(raw_html, meta_rx)))
            .await
    } else {
        raw_html
    };
    owner.unset_with_forced_cleanup();
    post_process_html(html, runtime)
}

fn post_process_html(html: String, runtime: &LeptosRuntime) -> String {
    let html = deduplicate_title(html);
    if runtime.config().islands
        && runtime.config().skip_wasm_without_islands
        && !html.contains("<leptos-island")
    {
        strip_hydration_scripts(html)
    } else {
        clean_script_markers(html)
    }
}

/// If both `leptos_meta::Title` and `laravel::head` rendered a `<title>` inside `<head>`, keeps
/// the `leptos_meta` title (rendered first at `<!--HEAD-->`) and drops the fallback `<title>`.
fn deduplicate_title(html: String) -> String {
    let Some(head_end) = html.find("</head>") else {
        return html;
    };
    let head = &html[..head_end];
    let Some(first_open) = head.find("<title") else {
        return html;
    };
    let Some(first_close_rel) = head[first_open..].find("</title>") else {
        return html;
    };
    let after_first = first_open + first_close_rel + "</title>".len();
    let Some(second_open_rel) = head[after_first..].find("<title") else {
        return html;
    };
    let second_open = after_first + second_open_rel;
    let Some(second_close_rel) = head[second_open..].find("</title>") else {
        return html;
    };
    let second_end = second_open + second_close_rel + "</title>".len();

    let mut out = String::with_capacity(html.len() - (second_end - second_open));
    out.push_str(&html[..second_open]);
    out.push_str(&html[second_end..]);
    out
}

fn build_http_response(
    body: Body,
    res_options: ResponseOptions,
    explicit_status: Option<StatusCode>,
    explicit_headers: HeaderMap,
) -> Response {
    let parts = res_options.take_parts();
    let status = explicit_status.or(parts.status).unwrap_or(StatusCode::OK);

    let mut response = match http::Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(body)
    {
        Ok(res) => Response::from_http(res),
        Err(_) => return Response::new(StatusCode::INTERNAL_SERVER_ERROR),
    };

    for (name, value) in &parts.headers {
        response.headers_mut().append(name, value.clone());
    }
    for (name, value) in explicit_headers {
        if let Some(name) = name {
            response.headers_mut().insert(name, value);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_response_debug_omits_contents() {
        let options = ResponseOptions::new();
        options.append_header(header::SET_COOKIE, HeaderValue::from_static("example-cookie"));
        let response = RenderedLeptosResponse {
            html: "<p>Example account markup</p>".to_owned(),
            options,
            status: Some(StatusCode::CREATED),
            headers: HeaderMap::new(),
        }
        .with_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
        let debug = format!("{response:?}");
        assert!(debug.contains("201"));
        assert!(!debug.contains("Example account markup"));
        assert!(!debug.contains("example-cookie"));
        assert!(!debug.contains("nosniff"));
    }

    #[test]
    fn deduplicate_title_keeps_first_title_only() {
        let html = "<!DOCTYPE html><html><head><title>Leptos</title><title>Laravel</title></head><body></body></html>".to_owned();
        assert_eq!(
            deduplicate_title(html),
            "<!DOCTYPE html><html><head><title>Leptos</title></head><body></body></html>"
        );
    }

    #[test]
    fn deduplicate_title_leaves_single_title_untouched() {
        let html = "<!DOCTYPE html><html><head><title>Only One</title></head><body></body></html>".to_owned();
        assert_eq!(deduplicate_title(html.clone()), html);
    }
}
