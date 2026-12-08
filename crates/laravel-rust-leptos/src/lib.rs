//! Leptos 0.8 SSR, islands, server functions, and routing for Laravel for Rust.
//!
//! Community package, not affiliated with Laravel.
//!
//! `laravel-rust-leptos` (imported as `laravel_leptos`) lets a Laravel for Rust application keep
//! its routing, middleware, sessions, CSRF protection, database queries, and head metadata while
//! rendering pages with [Leptos](https://leptos.dev) 0.8.
//!
//! # Modes
//!
//! - **View mode**: Laravel owns routing and handlers return
//!   `laravel_leptos::render(&request, || view! { <Page .. /> })` (or `render_async` when the view
//!   uses `<Suspense>`). Interactive widgets opt in with `#[island]`.
//! - **Router mode**: `route.leptos("/prefix", App)` mounts a `leptos_router` application as real
//!   Laravel routes so Laravel middleware, sessions, and `route:list` apply to every page.
//!
//! # Server functions
//!
//! Every `#[server]` function is mounted as a real Laravel `web` route so sessions, CSRF
//! protection, trusted hosts, and per-function middleware (such as rate limiters) apply
//! automatically. Inside a server function, call `laravel_leptos::request()` for the trusted
//! client IP, headers, cookies, and live `Session`.
//!
//! # Feature flags
//!
//! - `ssr` (default): enables the Laravel server integration (`LeptosServiceProvider`, `render`,
//!   `render_async`, `LeptosRouterExt`, `LeptosAssets`, `LaravelRequest`, and `assert_leptos`).
//! - `islands`: enables `leptos/islands`.
//!
//! On `wasm32` targets, depend on `laravel-rust-leptos` with `default-features = false` to get
//! [`ValidationErrors`], [`CsrfInput`], [`csrf_token`], and [`client::CsrfClient`] without pulling
//! any server dependencies into WebAssembly.

pub mod client;
pub mod components;
pub mod error;

#[cfg(feature = "ssr")]
mod asset_path;
#[cfg(feature = "ssr")]
pub mod assets;
#[cfg(feature = "ssr")]
pub mod config;
#[cfg(feature = "ssr")]
mod meta;
#[cfg(feature = "ssr")]
mod meta_title;
#[cfg(feature = "ssr")]
pub mod provider;
#[cfg(feature = "ssr")]
pub mod render;
#[cfg(feature = "ssr")]
pub mod request;
#[cfg(feature = "ssr")]
pub mod router;
#[cfg(feature = "ssr")]
pub mod runtime;
#[cfg(feature = "ssr")]
pub mod server_fns;
#[cfg(feature = "ssr")]
mod server_input;
#[cfg(feature = "ssr")]
pub mod shell;
#[cfg(feature = "ssr")]
pub mod testing;

pub use crate::components::{CsrfInput, CsrfToken, csrf_token, use_validation_errors};
pub use crate::error::{Error, ValidationErrors};

#[cfg(feature = "ssr")]
pub use crate::assets::{AssetSource, LeptosAssets};
#[cfg(feature = "ssr")]
pub use crate::config::LeptosConfig;
#[cfg(feature = "ssr")]
pub use crate::provider::LeptosServiceProvider;
#[cfg(feature = "ssr")]
pub use crate::render::{
    LeptosResponse, RenderedLeptosResponse, render, render_async, render_fragment, render_fragment_async,
};
#[cfg(feature = "ssr")]
pub use crate::request::{LaravelRequest, request, response_options, try_request};
#[cfg(feature = "ssr")]
pub use crate::router::LeptosRouterExt;
#[cfg(feature = "ssr")]
pub use crate::runtime::{LeptosRuntime, ResponseOptions, ResponseParts};
#[cfg(feature = "ssr")]
pub use crate::shell::{CsrfMeta, LaravelHead, LeptosScripts, LeptosStylesheet, ShellContext, default_shell};
#[cfg(feature = "ssr")]
pub use crate::testing::{AssertableLeptos, LeptosTestResponseExt};

/// Convenience re-exports for Laravel applications using `laravel-rust-leptos`.
pub mod prelude {
    pub use crate::client::CsrfClient;
    pub use crate::components::{CsrfInput, csrf_token, use_validation_errors};
    pub use crate::error::{Error, ValidationErrors};

    #[cfg(feature = "ssr")]
    pub use crate::config::LeptosConfig;
    #[cfg(feature = "ssr")]
    pub use crate::provider::LeptosServiceProvider;
    #[cfg(feature = "ssr")]
    pub use crate::render::{
        LeptosResponse, RenderedLeptosResponse, render, render_async, render_fragment, render_fragment_async,
    };
    #[cfg(feature = "ssr")]
    pub use crate::request::{LaravelRequest, request, response_options, try_request};
    #[cfg(feature = "ssr")]
    pub use crate::router::LeptosRouterExt;
    #[cfg(feature = "ssr")]
    pub use crate::shell::{CsrfMeta, LaravelHead, LeptosScripts, LeptosStylesheet, ShellContext};
    #[cfg(feature = "ssr")]
    pub use crate::testing::{AssertableLeptos, LeptosTestResponseExt};
}
