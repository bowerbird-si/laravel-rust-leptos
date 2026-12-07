//! Dispatches Leptos `#[server]` functions through Laravel's `web` router and middleware stack.

use axum::body::Body;
use http::StatusCode;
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

/// Laravel route handler that executes a matching Leptos `#[server]` function while providing
/// [`LaravelRequest`], [`http::request::Parts`], [`ResponseOptions`], and every context registered
/// via `LeptosServiceProvider::provide*`.
///
/// Takes the raw [`axum::extract::Request`] so Laravel's handler extractor does not eagerly read
/// multipart or streaming bodies before `server_fn` decodes them.
pub async fn dispatch(raw: axum::extract::Request) -> Response {
    let request = Request::from_http(raw);
    let runtime = LeptosRuntime::from_request(&request);
    let contexts = runtime.extract_contexts(&request);
    let snapshot = LaravelRequest::from_request(&request);

    let raw = request.into_http();
    let method = raw.method().clone();
    let path = raw.uri().path().to_owned();

    let Some(mut service) = server_fn::axum::get_server_fn_service(&path, method) else {
        return Response::new((
            StatusCode::NOT_FOUND,
            format!("No Leptos server function registered at `{path}`."),
        ));
    };

    let (parts, body) = raw.into_parts();
    let parts_clone = parts.clone();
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
    for (name, value) in overrides.headers {
        if let Some(name) = name {
            http_response.headers_mut().append(name, value);
        }
    }

    Response::from_http(http_response)
}
