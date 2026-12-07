//! Internal runtime state shared between [`crate::LeptosServiceProvider`], page rendering,
//! router mode, and server functions.

use std::fmt;
use std::sync::{Arc, RwLock};

use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use laravel::http::Request;
use leptos::prelude::{AnyView, IntoAny, provide_context};

use crate::assets::LeptosAssets;
use crate::config::LeptosConfig;
use crate::shell::default_shell;

/// Boxed shell renderer wrapping page content in an HTML document.
pub(crate) type ShellFn = Arc<dyn Fn(AnyView) -> AnyView + Send + Sync>;

/// Boxed context injector that runs inside a Leptos reactive `Owner`.
pub(crate) type ContextInjector = Box<dyn FnOnce() + Send>;

/// Boxed extractor that reads values from a Laravel [`Request`] and returns a closure that
/// provides them into the Leptos reactive context.
pub(crate) type ContextExtractor = Arc<dyn Fn(&Request) -> Option<ContextInjector> + Send + Sync>;

/// Overrides for the HTTP response emitted by a Leptos view or server function.
#[derive(Debug, Clone, Default)]
pub struct ResponseParts {
    /// Optional status code override.
    pub status: Option<StatusCode>,
    /// Additional headers to merge onto the HTTP response.
    pub headers: HeaderMap,
}

/// Thread-safe handle placed into Leptos context so components and server functions can modify
/// the HTTP response status code and headers.
#[derive(Debug, Clone, Default)]
pub struct ResponseOptions {
    inner: Arc<RwLock<ResponseParts>>,
}

impl ResponseOptions {
    /// Creates an empty [`ResponseOptions`] handle.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Overrides the HTTP status code for the current response.
    pub fn set_status(&self, status: StatusCode) {
        if let Ok(mut parts) = self.inner.write() {
            parts.status = Some(status);
        }
    }

    /// Inserts a header, replacing any existing header with the same name.
    pub fn insert_header(&self, name: HeaderName, value: HeaderValue) {
        if let Ok(mut parts) = self.inner.write() {
            parts.headers.insert(name, value);
        }
    }

    /// Appends a header value while preserving existing headers with the same name.
    pub fn append_header(&self, name: HeaderName, value: HeaderValue) {
        if let Ok(mut parts) = self.inner.write() {
            parts.headers.append(name, value);
        }
    }

    /// Takes the accumulated [`ResponseParts`].
    #[must_use]
    pub(crate) fn take_parts(&self) -> ResponseParts {
        self.inner
            .write()
            .map(|mut guard| std::mem::take(&mut *guard))
            .unwrap_or_default()
    }
}

/// Shared runtime configuration registered by [`crate::LeptosServiceProvider`].
#[derive(Clone)]
pub struct LeptosRuntime {
    pub(crate) config: LeptosConfig,
    pub(crate) assets: LeptosAssets,
    pub(crate) shell: ShellFn,
    pub(crate) extractors: Arc<Vec<ContextExtractor>>,
}

impl fmt::Debug for LeptosRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LeptosRuntime")
            .field("config", &self.config)
            .field("assets", &self.assets)
            .field("extractors", &self.extractors.len())
            .finish_non_exhaustive()
    }
}

impl Default for LeptosRuntime {
    fn default() -> Self {
        let config = LeptosConfig::default();
        let assets = LeptosAssets::from_config(&config, false);
        Self {
            config,
            assets,
            shell: Arc::new(|content| default_shell(content).into_any()),
            extractors: Arc::new(Vec::new()),
        }
    }
}

impl LeptosRuntime {
    /// Returns the effective [`LeptosConfig`].
    #[must_use]
    pub const fn config(&self) -> &LeptosConfig {
        &self.config
    }

    /// Returns the asset manager used for JS, WASM, and CSS bundles.
    #[must_use]
    pub const fn assets(&self) -> &LeptosAssets {
        &self.assets
    }

    /// Extracts all provider-registered context values from `request` into a `'static` bundle
    /// ready to be installed inside a Leptos reactive `Owner`.
    #[must_use]
    pub(crate) fn extract_contexts(&self, request: &Request) -> ContextBundle {
        let injectors = self
            .extractors
            .iter()
            .filter_map(|extractor| extractor(request))
            .collect();
        ContextBundle { injectors }
    }

    /// Wraps `content` in the configured document shell.
    #[must_use]
    pub(crate) fn wrap_shell(&self, content: AnyView) -> AnyView {
        (self.shell)(content)
    }

    /// Looks up the [`LeptosRuntime`] attached to `request`, falling back to the default runtime.
    #[must_use]
    pub(crate) fn from_request(request: &Request) -> Self {
        request.extension::<Self>().cloned().unwrap_or_default()
    }
}

/// Extracted context values captured from a [`Request`] before entering the Leptos owner.
pub(crate) struct ContextBundle {
    injectors: Vec<ContextInjector>,
}

impl ContextBundle {
    /// Installs every extracted context value into the active Leptos reactive owner.
    pub(crate) fn provide_all(self) {
        for injector in self.injectors {
            injector();
        }
    }
}

/// Builds a [`ContextExtractor`] that clones `T` from `request` via `extractor` and installs it.
pub(crate) fn make_extractor<T, F>(extractor: F) -> ContextExtractor
where
    T: Send + Sync + 'static,
    F: Fn(&Request) -> T + Send + Sync + 'static,
{
    Arc::new(move |request| {
        let value = extractor(request);
        Some(Box::new(move || provide_context(value)))
    })
}

/// Builds a [`ContextExtractor`] that installs `T` only when `extractor(request)` returns `Some`.
pub(crate) fn make_option_extractor<T, F>(extractor: F) -> ContextExtractor
where
    T: Send + Sync + 'static,
    F: Fn(&Request) -> Option<T> + Send + Sync + 'static,
{
    Arc::new(move |request| {
        let value = extractor(request)?;
        Some(Box::new(move || provide_context(value)))
    })
}
