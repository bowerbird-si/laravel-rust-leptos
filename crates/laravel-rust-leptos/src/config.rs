//! Configuration section for `laravel-rust-leptos`.

use laravel::config::Section;
use leptos_config::LeptosOptions;

/// Configuration for the Leptos integration, loaded from environment variables or overridden in
/// `Application::configure().with_config(...)`.
///
/// Every field has a sensible default matching standard Laravel and `cargo-leptos` layouts.
#[derive(Debug, Clone, PartialEq, Eq, Section)]
pub struct LeptosConfig {
    /// Directory holding the application's public files (default `"public"`).
    #[env("LEPTOS_SITE_ROOT", default = "public")]
    pub site_root: String,
    /// Subdirectory under [`site_root`](Self::site_root) holding built JS, WASM, and CSS assets
    /// (default `"pkg"`).
    #[env("LEPTOS_SITE_PKG_DIR", default = "pkg")]
    pub site_pkg_dir: String,
    /// Base filename emitted by `cargo-leptos` for the JS, WASM, and CSS bundles (default `"app"`).
    #[env("LEPTOS_OUTPUT_NAME", default = "app")]
    pub output_name: String,
    /// Route prefix for Leptos server functions (default `"/_leptos"`).
    #[env("LEPTOS_SERVER_FN_PREFIX", default = "/_leptos")]
    pub server_fn_prefix: String,
    /// Hydrate using Leptos islands mode (`true` by default).
    #[env("LEPTOS_ISLANDS", default = true)]
    pub islands: bool,
    /// Enable the Leptos islands router for partial navigation (`false` by default).
    #[env("LEPTOS_ISLANDS_ROUTER", default = false)]
    pub islands_router: bool,
    /// Skip emitting hydration script tags on pages whose rendered HTML contains no
    /// `<leptos-island>` elements (`false` by default).
    #[env("LEPTOS_SKIP_WASM_WITHOUT_ISLANDS", default = false)]
    pub skip_wasm_without_islands: bool,
}

impl LeptosConfig {
    /// Builds a [`LeptosOptions`] value matching this configuration.
    #[must_use]
    pub fn leptos_options(&self) -> LeptosOptions {
        LeptosOptions::builder()
            .output_name(self.output_name.clone())
            .site_root(self.site_root.clone())
            .site_pkg_dir(self.site_pkg_dir.clone())
            .server_fn_prefix(self.server_fn_prefix.clone())
            .build()
    }

    /// Returns the normalized pkg URL prefix with a leading slash and no trailing slash, such as
    /// `"/pkg"`.
    #[must_use]
    pub fn pkg_url_prefix(&self) -> String {
        let trimmed = self.site_pkg_dir.trim_matches('/');
        if trimmed.is_empty() {
            "/pkg".to_owned()
        } else {
            format!("/{trimmed}")
        }
    }
}
