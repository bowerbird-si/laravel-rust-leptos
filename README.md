# laravel-rust-leptos

<!-- kit:badges -->
[![CI](https://img.shields.io/github/actions/workflow/status/bowerbird-si/laravel-rust-leptos/ci.yml?branch=main&style=flat&logo=githubactions&logoColor=white&label=CI)](https://github.com/bowerbird-si/laravel-rust-leptos/actions/workflows/ci.yml) [![status: pre-release](https://img.shields.io/badge/status-pre--release-orange?style=flat)](#status-and-licence) [![docs](https://img.shields.io/badge/docs-guide-blue?style=flat&logo=readthedocs)](https://github.com/bowerbird-si/laravel-rust-leptos/blob/main/docs/index.md) [![MSRV 1.99](https://img.shields.io/badge/MSRV-1.99-blue?style=flat&logo=rust)](#compatibility) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue?style=flat)](LICENSE) [![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-brightgreen?style=flat&logo=rust)](https://github.com/bowerbird-si/laravel-rust-leptos/blob/main/Cargo.toml)
<!-- /kit:badges -->

Leptos 0.8 SSR, islands, server functions, and routing for Laravel for Rust. Community package, not affiliated with Laravel.

**Status:** in development, not released yet.

## What it provides

- **View mode**: Laravel owns routing, middleware, and queries; handlers return `laravel_leptos::render(&request, || view! { .. })` (or `render_async` with `<Suspense>`).
- **Islands mode by default**: ship static HTML for non-interactive markup, hydrate only `#[island]` widgets, and optionally omit JS/WASM completely on island-free pages.
- **Router mode**: `route.leptos("/prefix", App)` discovers routes from a `leptos_router` tree and mounts each as a real Laravel route.
- **Server functions on Laravel's `web` stack**: `#[server]` routes run through Laravel sessions, CSRF (`PreventRequestForgery`), trusted proxies, and per-function middleware. Use `client = laravel_leptos::client::CsrfClient` on `wasm32` for automatic `X-CSRF-TOKEN` headers.
- **Head & asset bridge**: `<LaravelHead />` bridges `laravel::head` alongside `leptos_meta`, `<CsrfMeta />` and `<CsrfInput />` wire CSRF tokens, and `<LeptosScripts />` / `<LeptosStylesheet />` serve content-hashed assets from disk or `laravel::embed!` without requiring a writable `hash.txt`.
- **Testing helpers**: `response.assert_leptos()` verifies titles, visible text, HTML, islands, serialized island props, canonical/hreflang links, and CSRF tokens.

## Quick start

```toml
[dependencies]
laravel-rust-leptos = { git = "https://github.com/bowerbird-si/laravel-rust-leptos", default-features = false }
leptos = { version = "0.8", features = ["islands"] }

[features]
ssr = ["laravel-rust-leptos/ssr", "leptos/ssr"]
hydrate = ["leptos/hydrate"]
```

```rust
//! Quickstart example for `laravel-rust-leptos`.
//!
//! Boots an in-process Laravel application with [`laravel_leptos::LeptosServiceProvider`],
//! renders a view-mode Leptos page with Laravel head metadata, and prints the rendered title.

#[cfg(feature = "ssr")]
fn main() {
    use laravel::Application;
    use laravel::head::{self, Head};
    use laravel::http::Request;
    use laravel::testing::MakesHttpRequests;
    use laravel_leptos::prelude::*;
    use leptos::prelude::*;

    fn shell(content: AnyView) -> impl IntoView {
        view! {
            <!DOCTYPE html>
            <html lang="en">
                <head>
                    <meta charset="utf-8" />
                    <CsrfMeta />
                    <LaravelHead />
                    <LeptosStylesheet />
                    <LeptosScripts />
                </head>
                <body>{content}</body>
            </html>
        }
    }

    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LeptosServiceProvider::new().shell(shell));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", |request: Request| async move {
                    head::merge(Head::new().exact_title("Welcome to Laravel + Leptos"));
                    laravel_leptos::render(&request, || {
                        view! { <h1>"Hello from Leptos on Laravel for Rust"</h1> }
                    })
                });
            });
        })
        .create();

    laravel::testing::__run(async move {
        let response = app.get("/").await;
        response
            .assert_ok()
            .assert_leptos()
            .title("Welcome to Laravel + Leptos")
            .see_text("Hello from Leptos on Laravel for Rust");
    });
}

#[cfg(not(feature = "ssr"))]
fn main() {}
```

The same program is [`crates/laravel-rust-leptos/examples/quickstart.rs`](https://github.com/bowerbird-si/laravel-rust-leptos/blob/main/crates/laravel-rust-leptos/examples/quickstart.rs);
CI builds and runs it.

## Installation and configuration

See the [guide](https://github.com/bowerbird-si/laravel-rust-leptos/blob/main/docs/index.md).

## Compatibility

<!-- kit:compatibility -->
| Crate | Framework | Lowest supported | Latest tested | MSRV |
| --- | --- | --- | --- | --- |
| `laravel-rust-leptos` | `laravel-rust` 0.2 | 0.2.0 | 0.2.0 | 1.99 |
<!-- /kit:compatibility -->

<!-- kit:counts -->
16 tests (counted by `kit readme`)
<!-- /kit:counts -->

<!-- kit:related -->
<!-- /kit:related -->

## Contributing

Issues and pull requests are welcome, of any size: bug reports, failing test cases, docs fixes, new
features. Contributions written with AI coding agents are welcome too; please say what you checked. Run
`scripts/kit ci` before opening a pull request, and see [CONTRIBUTING.md](CONTRIBUTING.md). If you aren't
sure, open an issue first.

## Credits

Built for Laravel for Rust.

## Status and licence

Maintenance status: active. MIT licensed, see [LICENSE](LICENSE).

Community package, not affiliated with Laravel.
