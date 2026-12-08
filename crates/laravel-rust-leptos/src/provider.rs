//! Laravel [`ServiceProvider`] integrating Leptos SSR, assets, context providers, and server
//! functions.

use std::any::TypeId;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use http::Method;
use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::embed::Embedded;
use laravel::foundation::ServiceProvider;
use laravel::http::{IntoMiddleware, Middleware, Next, Request, Response};
use laravel::routing::Route;
use leptos::prelude::{AnyView, IntoAny, IntoView};
use server_fn::{Protocol, ServerFn};

use crate::assets::{AssetSource, LeptosAssets};
use crate::config::LeptosConfig;
use crate::error::Error;
use crate::runtime::{ContextExtractor, LeptosRuntime, ShellFn, make_extractor, make_option_extractor};
use crate::server_fns;
use crate::shell::default_shell;

type RouteCustomizer = Arc<dyn Fn(&mut Route) + Send + Sync>;

struct ServerFnSpec {
    customizers: Vec<RouteCustomizer>,
    multipart: bool,
}

/// Laravel service provider that wires Leptos into an application.
///
/// Register this provider in `Application::configure().with_providers(...)`:
///
/// ```no_run
/// use laravel::Application;
/// use laravel_leptos::LeptosServiceProvider;
///
/// Application::configure().with_providers(|providers| {
///     providers.add(LeptosServiceProvider::new());
/// });
/// ```
pub struct LeptosServiceProvider {
    shell: ShellFn,
    extractors: Vec<ContextExtractor>,
    output_name: Option<String>,
    site_root: Option<String>,
    site_pkg_dir: Option<String>,
    server_fn_prefix: Option<String>,
    islands: Option<bool>,
    skip_wasm_without_islands: Option<bool>,
    embedded_assets: Option<Embedded>,
    mount_assets: bool,
    auto_discover_server_fns: bool,
    server_fns: BTreeMap<(&'static str, Method), ServerFnSpec>,
}

impl fmt::Debug for LeptosServiceProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LeptosServiceProvider")
            .field("output_name", &self.output_name)
            .field("site_root", &self.site_root)
            .field("site_pkg_dir", &self.site_pkg_dir)
            .field("server_fn_prefix", &self.server_fn_prefix)
            .field("islands", &self.islands)
            .field("mount_assets", &self.mount_assets)
            .field("auto_discover_server_fns", &self.auto_discover_server_fns)
            .field("extractors", &self.extractors.len())
            .finish_non_exhaustive()
    }
}

impl Default for LeptosServiceProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl LeptosServiceProvider {
    /// Creates a new [`LeptosServiceProvider`] with islands mode enabled and standard defaults.
    #[must_use]
    pub fn new() -> Self {
        Self {
            shell: Arc::new(|content| default_shell(content).into_any()),
            extractors: Vec::new(),
            output_name: None,
            site_root: None,
            site_pkg_dir: None,
            server_fn_prefix: None,
            islands: None,
            skip_wasm_without_islands: None,
            embedded_assets: None,
            mount_assets: true,
            auto_discover_server_fns: true,
            server_fns: BTreeMap::new(),
        }
    }

    /// Sets the HTML document shell wrapping every view-mode and router-mode render.
    #[must_use]
    pub fn shell<F, V>(mut self, shell: F) -> Self
    where
        F: Fn(AnyView) -> V + Send + Sync + 'static,
        V: IntoView + 'static,
    {
        self.shell = Arc::new(move |content| shell(content).into_any());
        self
    }

    /// Registers a context extractor that extracts `T` from every [`Request`] and provides it to
    /// Leptos components and `#[server]` functions via `use_context::<T>()`.
    #[must_use]
    pub fn provide<T, F>(mut self, extractor: F) -> Self
    where
        T: Send + Sync + 'static,
        F: Fn(&Request) -> T + Send + Sync + 'static,
    {
        self.extractors.push(make_extractor(extractor));
        self
    }

    /// Registers an optional context extractor that provides `T` when `extractor(request)` returns
    /// `Some(value)`.
    #[must_use]
    pub fn provide_some<T, F>(mut self, extractor: F) -> Self
    where
        T: Send + Sync + 'static,
        F: Fn(&Request) -> Option<T> + Send + Sync + 'static,
    {
        self.extractors.push(make_option_extractor(extractor));
        self
    }

    /// Clones a request extension of type `T` into Leptos context whenever it is present on the
    /// incoming Laravel [`Request`].
    #[must_use]
    pub fn provide_extension<T>(self) -> Self
    where
        T: Clone + Send + Sync + 'static,
    {
        self.provide_some(|request| request.extension::<T>().cloned())
    }

    /// Overrides the bundle output name (default from `LEPTOS_OUTPUT_NAME` / `"app"`).
    #[must_use]
    pub fn output_name(mut self, name: impl Into<String>) -> Self {
        self.output_name = Some(name.into());
        self
    }

    /// Overrides the filesystem `site_root` and `site_pkg_dir` (defaults `"public"` and `"pkg"`).
    #[must_use]
    pub fn assets_dir(mut self, site_root: impl Into<String>, site_pkg_dir: impl Into<String>) -> Self {
        self.site_root = Some(site_root.into());
        self.site_pkg_dir = Some(site_pkg_dir.into());
        self
    }

    /// Serves built assets from a `laravel::embed!` archive (with filesystem overrides in debug
    /// mode) so deployed binaries work without external asset directories.
    #[must_use]
    pub fn embedded_assets(mut self, files: Embedded) -> Self {
        self.embedded_assets = Some(files);
        self
    }

    /// Sets whether the provider mounts an asset-serving route at `/{site_pkg_dir}/{*path}`
    /// (default `true`).
    #[must_use]
    pub const fn mount_assets(mut self, mount: bool) -> Self {
        self.mount_assets = mount;
        self
    }

    /// Enables or disables Leptos islands mode (default `true`).
    #[must_use]
    pub const fn islands(mut self, enabled: bool) -> Self {
        self.islands = Some(enabled);
        self
    }

    /// When `true` in islands mode, pages whose rendered HTML contains no `<leptos-island>` tags
    /// omit the JS/WASM hydration scripts entirely.
    #[must_use]
    pub const fn skip_wasm_without_islands(mut self, skip: bool) -> Self {
        self.skip_wasm_without_islands = Some(skip);
        self
    }

    /// Overrides the route prefix used for server functions (default `"/_leptos"`).
    #[must_use]
    pub fn server_fn_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.server_fn_prefix = Some(prefix.into());
        self
    }

    /// Controls whether all `#[server]` functions registered via `inventory` are mounted
    /// automatically under Laravel's `web` middleware group (default `true`).
    #[must_use]
    pub const fn auto_discover_server_fns(mut self, enabled: bool) -> Self {
        self.auto_discover_server_fns = enabled;
        self
    }

    /// Explicitly registers a `#[server]` function so it is mounted as a Laravel `web` route even
    /// when `auto_discover_server_fns` is disabled.
    #[must_use]
    pub fn server_fn<T>(mut self) -> Self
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
        server_fns::register_explicit::<T>();
        self.server_fns
            .entry((T::PATH, T::Protocol::METHOD))
            .or_insert_with(|| ServerFnSpec {
                customizers: Vec::new(),
                multipart: false,
            });
        self
    }

    /// Registers a server function whose protocol decodes multipart form data.
    ///
    /// The route accepts only multipart requests with a valid boundary. Configure
    /// Laravel's upload limit, authentication, and authorization on the route as needed.
    #[must_use]
    pub fn multipart_server_fn<T>(mut self) -> Self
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
        self = self.server_fn::<T>();
        if let Some(spec) = self.server_fns.get_mut(&(T::PATH, T::Protocol::METHOD)) {
            spec.multipart = true;
        }
        self
    }

    /// Attaches a Laravel middleware (such as a throttle or authentication guard) to a specific
    /// `#[server]` function's route.
    #[must_use]
    pub fn server_fn_middleware<T, M>(mut self, middleware: M) -> Self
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
        M: IntoMiddleware + Clone + Send + Sync + 'static,
    {
        server_fns::register_explicit::<T>();
        let spec = self
            .server_fns
            .entry((T::PATH, T::Protocol::METHOD))
            .or_insert_with(|| ServerFnSpec {
                customizers: Vec::new(),
                multipart: false,
            });
        spec.customizers.push(Arc::new(move |route: &mut Route| {
            route.middleware(middleware.clone());
        }));
        self
    }

    /// Removes a Laravel middleware type `M` (such as `PreventRequestForgery`) from a specific
    /// `#[server]` function's route.
    #[must_use]
    pub fn without_server_fn_middleware<T, M>(mut self) -> Self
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
        M: 'static,
    {
        server_fns::register_explicit::<T>();
        let _ = TypeId::of::<M>();
        let spec = self
            .server_fns
            .entry((T::PATH, T::Protocol::METHOD))
            .or_insert_with(|| ServerFnSpec {
                customizers: Vec::new(),
                multipart: false,
            });
        spec.customizers.push(Arc::new(|route: &mut Route| {
            route.without_middleware::<M>();
        }));
        self
    }

    fn build_config(&self, config: &Config) -> LeptosConfig {
        let mut effective = config.section::<LeptosConfig>().clone();
        if let Some(output_name) = &self.output_name {
            effective.output_name.clone_from(output_name);
        }
        if let Some(site_root) = &self.site_root {
            effective.site_root.clone_from(site_root);
        }
        if let Some(site_pkg_dir) = &self.site_pkg_dir {
            effective.site_pkg_dir.clone_from(site_pkg_dir);
        }
        if let Some(prefix) = &self.server_fn_prefix {
            effective.server_fn_prefix.clone_from(prefix);
        }
        if let Some(islands) = self.islands {
            effective.islands = islands;
        }
        if let Some(skip) = self.skip_wasm_without_islands {
            effective.skip_wasm_without_islands = skip;
        }
        effective
    }
}

#[derive(Clone)]
struct AttachLeptosRuntime {
    runtime: LeptosRuntime,
}

impl Middleware for AttachLeptosRuntime {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        request.extensions_mut().insert(self.runtime.clone());
        Ok(next.run(request).await)
    }
}

impl ServiceProvider for LeptosServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let debug = app.config().app.debug;
        let effective = self.build_config(app.config());
        let pkg_dir = PathBuf::from(&effective.site_root).join(effective.site_pkg_dir.trim_matches('/'));
        let source = match self.embedded_assets {
            Some(files) => AssetSource::Embedded {
                files,
                fallback_dir: Some(pkg_dir),
            },
            None => AssetSource::Filesystem(pkg_dir),
        };
        let assets = LeptosAssets::new(
            effective.pkg_url_prefix(),
            effective.output_name.clone(),
            source,
            debug,
        );

        let runtime = LeptosRuntime {
            config: effective.clone(),
            assets: assets.clone(),
            shell: Arc::clone(&self.shell),
            extractors: Arc::new(self.extractors.clone()),
        };

        let runtime_for_singleton = runtime.clone();
        app.singleton(move |_| {
            let runtime = runtime_for_singleton.clone();
            async move { Ok(runtime) }
        });
        let assets_for_singleton = assets.clone();
        app.singleton(move |_| {
            let assets = assets_for_singleton.clone();
            async move { Ok(assets) }
        });

        // Prepend globally so even error responses and non-web routes can render Leptos views.
        app.middleware().prepend(AttachLeptosRuntime {
            runtime: runtime.clone(),
        });

        if self.mount_assets {
            let prefix = format!("{}/", effective.pkg_url_prefix());
            let pattern = format!("{prefix}{{*path}}");
            let assets_for_route = assets;
            app.routing().routes(move |route| {
                route.get(&pattern, move |request: Request| {
                    let assets = assets_for_route.clone();
                    let prefix = prefix.clone();
                    async move {
                        let Some(path) = request.uri().path().strip_prefix(&prefix) else {
                            return Response::new(http::StatusCode::NOT_FOUND);
                        };
                        assets.serve(&request, path)
                    }
                });
            });
        }

        let mut routes_to_mount: BTreeMap<_, _> = self
            .server_fns
            .iter()
            .map(|(key, spec)| (key.clone(), (spec.multipart, spec.customizers.clone())))
            .collect();

        if self.auto_discover_server_fns {
            for (path, method) in server_fns::discovered_paths() {
                routes_to_mount.entry((path, method)).or_default();
            }
        }

        if !routes_to_mount.is_empty() {
            app.routing().web(move |route| {
                for ((path, method), (multipart, customizers)) in routes_to_mount {
                    let expected_method = method.clone();
                    let registered = route.on(&[method], path, move |raw: axum::extract::Request| {
                        server_fns::dispatch(raw, path, expected_method.clone(), multipart)
                    });
                    for customizer in customizers {
                        customizer(registered);
                    }
                }
            });
        }
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let _ = any_spawner::Executor::init_tokio();
        let runtime = app.resolve::<LeptosRuntime>().await?;
        let config = runtime.config();
        if config.output_name.trim().is_empty() {
            return Err(Error::InvalidConfig("output_name must not be empty".to_owned()).into());
        }
        if config.server_fn_prefix.trim().is_empty() {
            return Err(Error::InvalidConfig("server_fn_prefix must not be empty".to_owned()).into());
        }
        Ok(())
    }
}
