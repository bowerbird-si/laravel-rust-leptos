//! Dispatches Leptos `#[server]` functions through Laravel's `web` router and middleware stack.

use axum::body::Body;
use http::{Method, StatusCode, header};
use laravel::http::{Request, Response};
use leptos::prelude::{Owner, ScopedFuture, provide_context};
use server_fn::ServerFn;

use crate::request::LaravelRequest;
use crate::runtime::{LeptosRuntime, ResponseOptions};

/// Registers a single server function explicitly in `server_fn::axum`'s global registry.
///
/// Normally `#[server]` registers automatically via `inventory`, so explicit registration is only
/// needed on targets without `inventory` support or when configuring per-function middleware.
pub fn register_explicit<T>()
where
    T: ServerFn<
            Server: server_fn::server::Server<
                T::Error,
                T::InputStreamError,
                T::OutputStreamError,
                Request = http::Request<Body>,
                Response = http::Response<Body>,
            >,
        > + 'static,
{
    server_fn::axum::register_explicit::<T>();
}

/// Returns all server function `(path, method)` pairs discovered via `inventory` or registered
/// explicitly.
#[must_use]
pub fn discovered_paths() -> Vec<(&'static str, http::Method)> {
    server_fn::axum::server_fn_paths().collect()
}

// Keep the handler bound to the exact route that authorized this request.
pub(crate) async fn dispatch(
    raw: axum::extract::Request,
    path: &'static str,
    method: Method,
    multipart: bool,
) -> Response {
    if *raw.method() != method {
        return Response::new(StatusCode::METHOD_NOT_ALLOWED).with_header(header::ALLOW, method.as_str());
    }
    if raw.uri().path() != path {
        return Response::new(StatusCode::NOT_FOUND);
    }
    if let Err(status) = crate::server_input::check_media_type(raw.headers(), multipart) {
        return Response::new(status);
    }
    let Some(mut service) = server_fn::axum::get_server_fn_service(path, method) else {
        return Response::new(StatusCode::NOT_FOUND);
    };

    // Snapshot the request without replacing the body Laravel's route limiter wraps.
    let (mut parts, body) = raw.into_parts();
    let request = Request::from_http(http::Request::from_parts(parts.clone(), Body::empty()));
    let runtime = LeptosRuntime::from_request(&request);
    let contexts = runtime.extract_contexts(&request);
    let snapshot = LaravelRequest::from_request(&request);
    let parts_clone = parts.clone();

    // HTML forms return to a local page on success. Keep error details in
    // the response body and out of the navigation URL.
    let form_redirect = parts
        .headers
        .get(header::ACCEPT)
        .is_some_and(|value| String::from_utf8_lossy(value.as_bytes()).contains("text/html"))
        .then(|| {
            crate::server_input::form_return_target(
                snapshot.origin(),
                parts
                    .headers
                    .get(header::REFERER)
                    .and_then(|value| value.to_str().ok()),
            )
        });
    if form_redirect.is_some() {
        parts.headers.remove(header::ACCEPT);
    }
    let raw = http::Request::from_parts(parts, body);

    let owner = Owner::new();
    let res_options = ResponseOptions::new();

    let mut http_response = owner
        .with(|| {
            let res_options = res_options.clone();
            ScopedFuture::new(async move {
                provide_context(parts_clone);
                provide_context(res_options);
                provide_context(snapshot);
                contexts.provide_all();
                service.run(raw).await
            })
        })
        .await;

    owner.unset_with_forced_cleanup();

    let overrides = res_options.take_parts();
    if let Some(status) = overrides.status {
        *http_response.status_mut() = status;
    }
    for (name, value) in &overrides.headers {
        http_response.headers_mut().append(name, value.clone());
    }
    if let Some(location) = form_redirect
        && http_response.status().is_success()
        && !http_response.headers().contains_key(header::LOCATION)
    {
        *http_response.status_mut() = StatusCode::SEE_OTHER;
        http_response.headers_mut().insert(header::LOCATION, location);
    }

    Response::from_http(http_response)
}
