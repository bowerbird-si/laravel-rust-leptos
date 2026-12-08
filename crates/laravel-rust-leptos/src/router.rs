//! Router mode: mount a `leptos_router` application as real Laravel routes.

use std::collections::BTreeSet;
use std::sync::Arc;

use hydration_context::SsrSharedContext;
use laravel::http::{Request, Response};
use laravel::routing::Router;
use leptos::prelude::*;
use leptos_meta::ServerMetaContext;
use leptos_router::location::RequestUrl;
use leptos_router::{ExpandOptionals, PathSegment, RouteList};

use crate::error::Error;
use crate::render::render_async_with_url;

/// Extension methods on Laravel's [`Router`] for mounting a `leptos_router` application (Router
/// mode).
///
/// Every route declared inside `app`'s `<Routes>` tree is discovered via
/// [`leptos_router::RouteList::generate`] and registered as an individual route on Laravel's
/// router under `prefix`. Each mounted route inherits Laravel's middleware group (`web`,
/// session, CSRF, auth) and appears in `route:list`.
pub trait LeptosRouterExt {
    /// Discovers every route in `app` and registers it on this [`Router`] under `prefix`.
    ///
    /// Pass `""` or `"/"` as `prefix` to mount at the root.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidRoute`] if a Leptos route segment cannot be converted to a Laravel
    /// route pattern.
    fn leptos<App, IV>(&mut self, prefix: &str, app: App) -> Result<&mut Self, Error>
    where
        App: Fn() -> IV + Clone + Send + Sync + 'static,
        IV: IntoView + 'static;
}

impl LeptosRouterExt for Router {
    fn leptos<App, IV>(&mut self, prefix: &str, app: App) -> Result<&mut Self, Error>
    where
        App: Fn() -> IV + Clone + Send + Sync + 'static,
        IV: IntoView + 'static,
    {
        let app_arc: Arc<App> = Arc::new(app);
        let generated = {
            let _ = any_spawner::Executor::init_tokio();
            let owner = Owner::new_root(Some(Arc::new(SsrSharedContext::new())));
            let probe = Arc::clone(&app_arc);
            let routes = owner.with(|| {
                provide_context(RequestUrl::new(""));
                let (meta_tx, _) = ServerMetaContext::new();
                provide_context(meta_tx);
                RouteList::generate(move || probe())
            });
            owner.unset_with_forced_cleanup();
            routes
        };

        let normalized_prefix = normalize_prefix(prefix);
        let mut registered = BTreeSet::new();
        if let Some(list) = generated {
            for listing in list.into_inner() {
                let methods: Vec<_> = listing
                    .methods()
                    .map(|method| match method {
                        leptos_router::Method::Get => http::Method::GET,
                        leptos_router::Method::Post => http::Method::POST,
                        leptos_router::Method::Put => http::Method::PUT,
                        leptos_router::Method::Delete => http::Method::DELETE,
                        leptos_router::Method::Patch => http::Method::PATCH,
                    })
                    .collect();
                for expanded in listing.path().to_vec().expand_optionals() {
                    let laravel_path = join_prefix(prefix, &segments_to_laravel_path(&expanded)?);
                    let methods: Vec<_> = methods
                        .iter()
                        .filter(|method| registered.insert((laravel_path.clone(), (*method).clone())))
                        .cloned()
                        .collect();
                    if !methods.is_empty() {
                        let app_clone = Arc::clone(&app_arc);
                        let mount_prefix = normalized_prefix.clone();
                        self.on(&methods, &laravel_path, move |request: Request| {
                            let app_clone = Arc::clone(&app_clone);
                            let mount_prefix = mount_prefix.clone();
                            async move {
                                let url_override = strip_mount_prefix(
                                    request.uri().path_and_query().map_or("/", |pq| pq.as_str()),
                                    &mount_prefix,
                                );
                                match render_async_with_url(&request, url_override, true, move || app_clone())
                                    .await
                                {
                                    Ok(rendered) => laravel::http::IntoResponse::into_response(rendered),
                                    Err(Error::InvalidRequestUrl) => {
                                        Response::new(http::StatusCode::BAD_REQUEST)
                                    }
                                    Err(error) => {
                                        tracing::error!(%error, "Leptos router render failed");
                                        Response::new(http::StatusCode::INTERNAL_SERVER_ERROR)
                                    }
                                }
                            }
                        });
                    }
                }
            }
        }

        Ok(self)
    }
}

/// Converts a slice of [`PathSegment`]s from `leptos_router` into a Laravel route URI pattern.
pub(crate) fn segments_to_laravel_path(segments: &[PathSegment]) -> Result<String, Error> {
    let mut parts = Vec::new();
    for segment in segments {
        match segment {
            PathSegment::Unit => {}
            PathSegment::Static(text) => {
                let trimmed = text.trim_matches('/');
                if !trimmed.is_empty() {
                    parts.push(trimmed.to_owned());
                }
            }
            PathSegment::Param(name) => {
                if name.is_empty() {
                    return Err(Error::InvalidRoute(":".to_owned()));
                }
                parts.push(format!("{{{name}}}"));
            }
            PathSegment::OptionalParam(name) => {
                if name.is_empty() {
                    return Err(Error::InvalidRoute(":?".to_owned()));
                }
                parts.push(format!("{{{name}?}}"));
            }
            PathSegment::Splat(name) => {
                let name: &str = if name.is_empty() { "rest" } else { name.as_ref() };
                parts.push(format!("{{*{name}}}"));
            }
        }
    }

    if parts.is_empty() {
        Ok("/".to_owned())
    } else {
        Ok(format!("/{}", parts.join("/")))
    }
}

fn normalize_prefix(prefix: &str) -> String {
    let trimmed = prefix.trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("/{trimmed}")
    }
}

fn strip_mount_prefix(path_and_query: &str, normalized_prefix: &str) -> Option<String> {
    if normalized_prefix.is_empty() {
        return None;
    }
    let (path, query) = match path_and_query.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (path_and_query, None),
    };
    let rest = path.strip_prefix(normalized_prefix)?;
    let relative = if rest.is_empty() {
        "/"
    } else if rest.starts_with('/') {
        rest
    } else {
        return None;
    };
    Some(match query {
        Some(q) => format!("{relative}?{q}"),
        None => relative.to_owned(),
    })
}

fn join_prefix(prefix: &str, path: &str) -> String {
    let prefix = prefix.trim_matches('/');
    let path = path.trim_matches('/');
    match (prefix.is_empty(), path.is_empty()) {
        (true, true) => "/".to_owned(),
        (true, false) => format!("/{path}"),
        (false, true) => format!("/{prefix}"),
        (false, false) => format!("/{prefix}/{path}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_leptos_segments_to_laravel_patterns() {
        let path = segments_to_laravel_path(&[
            PathSegment::Static("users".into()),
            PathSegment::Param("id".into()),
            PathSegment::Static("posts".into()),
            PathSegment::OptionalParam("page".into()),
        ])
        .unwrap();
        assert_eq!(path, "/users/{id}/posts/{page?}");

        let splat = segments_to_laravel_path(&[
            PathSegment::Static("docs".into()),
            PathSegment::Splat("slug".into()),
        ])
        .unwrap();
        assert_eq!(splat, "/docs/{*slug}");

        assert_eq!(join_prefix("/app", "/"), "/app");
        assert_eq!(join_prefix("/app/", "/users/{id}"), "/app/users/{id}");
        assert_eq!(join_prefix("", "/"), "/");
    }
}
