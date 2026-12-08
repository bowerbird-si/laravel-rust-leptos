//! Access to the active Laravel HTTP request from Leptos views and server functions.

use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;

use http::{HeaderMap, Method, Uri, header};
use laravel::http::Request;
use laravel::session::Session;
use leptos::prelude::use_context;

use crate::error::Error;
use crate::runtime::ResponseOptions;

/// Snapshot of the active Laravel [`Request`] exposed inside Leptos views and `#[server]`
/// functions via [`request()`] and [`try_request()`].
///
/// The snapshot preserves trusted-proxy client IP, host, origin, headers, decrypted cookies, and
/// a live clone of Laravel's [`Session`] handle so session writes inside a server function are
/// persisted by `StartSession` when the response completes.
#[derive(Clone)]
pub struct LaravelRequest {
    method: Method,
    uri: Uri,
    host: String,
    origin: String,
    url: String,
    full_url: String,
    is_secure: bool,
    ip: IpAddr,
    headers: HeaderMap,
    cookies: BTreeMap<String, String>,
    session: Option<Session>,
    csrf_token: Option<String>,
}

impl fmt::Debug for LaravelRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaravelRequest")
            .field("method", &self.method)
            .field("is_secure", &self.is_secure)
            .finish_non_exhaustive()
    }
}

impl LaravelRequest {
    /// Captures a cloneable snapshot from a Laravel [`Request`].
    #[must_use]
    pub fn from_request(request: &Request) -> Self {
        let session = request.extension::<Session>().cloned();
        let csrf_token = session
            .as_ref()
            .map(Session::token)
            .filter(|token| !token.is_empty())
            .or_else(|| laravel::session::csrf_token().ok())
            .filter(|token| !token.is_empty());

        let mut cookies = BTreeMap::new();
        for header_value in request.headers().get_all(header::COOKIE) {
            if let Ok(raw) = header_value.to_str() {
                for pair in raw.split(';') {
                    if let Some((name, _)) = pair.trim().split_once('=') {
                        let name = name.trim();
                        if !name.is_empty()
                            && !cookies.contains_key(name)
                            && let Some(val) = request.cookie(name)
                        {
                            cookies.insert(name.to_owned(), val);
                        }
                    }
                }
            }
        }

        Self {
            method: request.method().clone(),
            uri: request.uri().clone(),
            host: request.host(),
            origin: request.origin(),
            url: request.url(),
            full_url: request.full_url(),
            is_secure: request.is_secure(),
            ip: request.ip(),
            headers: request.headers().clone(),
            cookies,
            session,
            csrf_token,
        }
    }

    /// Returns the HTTP request method.
    #[must_use]
    pub const fn method(&self) -> &Method {
        &self.method
    }

    /// Returns the request URI as received by Laravel.
    #[must_use]
    pub const fn uri(&self) -> &Uri {
        &self.uri
    }

    /// Returns the request path, such as `"/p/123/unicorn"`.
    #[must_use]
    pub fn path(&self) -> &str {
        self.uri.path()
    }

    /// Returns the raw query string, without the leading `?`, if present.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        self.uri.query()
    }

    /// Returns the request host without port, respecting trusted proxies.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Returns the scheme and host (with port if non-default), respecting trusted proxies.
    #[must_use]
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Returns the request URL without query string.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the full request URL including query string.
    #[must_use]
    pub fn full_url(&self) -> &str {
        &self.full_url
    }

    /// Returns whether the request arrived over HTTPS (directly or via a trusted proxy).
    #[must_use]
    pub const fn is_secure(&self) -> bool {
        self.is_secure
    }

    /// Returns the client IP address, respecting Laravel's `trust_proxies` configuration.
    #[must_use]
    pub const fn ip(&self) -> IpAddr {
        self.ip
    }

    /// Returns all request headers.
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// Returns the first value of header `name` as UTF-8 text, if present.
    #[must_use]
    pub fn header(&self, name: impl header::AsHeaderName) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// Returns the decrypted value of cookie `name`, if present.
    #[must_use]
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies.get(name).map(String::as_str)
    }

    /// Returns the live Laravel [`Session`] handle, if this request ran through `StartSession`.
    #[must_use]
    pub const fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// Returns the session's CSRF token, if available.
    #[must_use]
    pub fn csrf_token(&self) -> Option<&str> {
        self.csrf_token.as_deref()
    }
}

/// Returns the active [`LaravelRequest`] from Leptos context, or `None` if called outside a
/// rendered view or server function.
#[must_use]
pub fn try_request() -> Option<LaravelRequest> {
    use_context::<LaravelRequest>()
}

/// Returns the active [`LaravelRequest`] from Leptos context.
///
/// # Errors
///
/// Returns [`Error::MissingRequest`] when called outside a Laravel request render or server
/// function.
pub fn request() -> Result<LaravelRequest, Error> {
    try_request().ok_or(Error::MissingRequest)
}

/// Returns the active [`ResponseOptions`] handle so components or server functions can override
/// the HTTP status code or append response headers.
#[must_use]
pub fn response_options() -> Option<ResponseOptions> {
    use_context::<ResponseOptions>()
}
