//! Browser server-function client with automatic Laravel CSRF header injection.
//!
//! Available on every target so `#[server(client = laravel_leptos::client::CsrfClient)]` compiles
//! cleanly on both SSR and WebAssembly builds without `#[cfg]` boilerplate.

use std::future::Future;

use bytes::Bytes;
use futures::{Sink, Stream};
use leptos::server_fn::client::Client;
use leptos::server_fn::client::browser::BrowserClient;
use leptos::server_fn::error::FromServerFnError;
use leptos::server_fn::request::browser::BrowserRequest;
use leptos::server_fn::response::browser::BrowserResponse;

/// Reads the CSRF token from `<meta name="csrf-token" content="...">` in the document `<head>`.
///
/// Returns `None` outside WebAssembly browser environments.
#[must_use]
pub fn read_csrf_meta() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let document = web_sys::window()?.document()?;
        let meta = document.query_selector(r#"meta[name="csrf-token"]"#).ok()??;
        let content = meta.get_attribute("content")?;
        (!content.is_empty()).then_some(content)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// Reads the `XSRF-TOKEN` cookie set by Laravel's `PreventRequestForgery` middleware.
///
/// Returns `None` outside WebAssembly browser environments.
#[must_use]
pub fn read_xsrf_cookie() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;

        let document = web_sys::window()?.document()?;
        let html_doc = document.dyn_into::<web_sys::HtmlDocument>().ok()?;
        let cookies = html_doc.cookie().ok()?;
        for pair in cookies.split(';') {
            let trimmed = pair.trim();
            if let Some(value) = trimmed.strip_prefix("XSRF-TOKEN=")
                && !value.is_empty()
            {
                return Some(value.to_owned());
            }
        }
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// A `server_fn` browser [`Client`] that attaches Laravel's CSRF header before sending requests.
///
/// Use this on `#[server(client = laravel_leptos::client::CsrfClient)]` so server functions pass
/// Laravel's `PreventRequestForgery` middleware over both HTTPS and plain HTTP (such as local
/// development without `Sec-Fetch-Site`).
pub struct CsrfClient;

impl<Error, InputStreamError, OutputStreamError> Client<Error, InputStreamError, OutputStreamError>
    for CsrfClient
where
    Error: FromServerFnError,
    InputStreamError: FromServerFnError,
    OutputStreamError: FromServerFnError,
{
    type Request = BrowserRequest;
    type Response = BrowserResponse;

    fn send(req: Self::Request) -> impl Future<Output = Result<Self::Response, Error>> + Send {
        if let Some(token) = read_csrf_meta() {
            req.headers().set("X-CSRF-TOKEN", &token);
        } else if let Some(token) = read_xsrf_cookie() {
            req.headers().set("X-XSRF-TOKEN", &token);
        }
        <BrowserClient as Client<Error, InputStreamError, OutputStreamError>>::send(req)
    }

    fn open_websocket(
        path: &str,
    ) -> impl Future<
        Output = Result<
            (
                impl Stream<Item = Result<Bytes, Bytes>> + Send + 'static,
                impl Sink<Bytes> + Send + 'static,
            ),
            Error,
        >,
    > + Send {
        <BrowserClient as Client<Error, InputStreamError, OutputStreamError>>::open_websocket(path)
    }

    fn spawn(future: impl Future<Output = ()> + Send + 'static) {
        <BrowserClient as Client<Error, InputStreamError, OutputStreamError>>::spawn(future);
    }
}
