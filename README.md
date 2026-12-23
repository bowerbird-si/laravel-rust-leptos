# laravel-rust-leptos

<!-- kit:badges -->
[![CI](https://img.shields.io/github/actions/workflow/status/bowerbird-si/laravel-rust-leptos/ci.yml?branch=main&style=flat&logo=githubactions&logoColor=white&label=CI)](https://github.com/bowerbird-si/laravel-rust-leptos/actions/workflows/ci.yml) [![status: alpha](https://img.shields.io/badge/status-alpha-orange?style=flat)](#status-and-licence) [![crates.io](https://img.shields.io/crates/v/laravel-rust-leptos?style=flat&logo=rust&label=crates.io)](https://crates.io/crates/laravel-rust-leptos) [![docs.rs](https://img.shields.io/docsrs/laravel-rust-leptos?style=flat&logo=docsdotrs&label=docs.rs)](https://docs.rs/laravel-rust-leptos) [![MSRV 1.99](https://img.shields.io/badge/MSRV-1.99-blue?style=flat&logo=rust)](#compatibility) [![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue?style=flat)](LICENSE) [![Discord](https://img.shields.io/badge/community-Discord-5865F2?style=flat&logo=discord)](https://bowerbird.si/community)
<!-- /kit:badges -->

Leptos 0.8 SSR, islands, server functions, and routing for Laravel for Rust. Community package, not affiliated with Laravel.

**Status:** alpha. The first release is for trying the adapter and giving feedback.

## What it provides

- **View mode**: Laravel owns routing, middleware, and queries; handlers return `laravel_leptos::render(&request, || view! { .. })` (or `render_async` with `<Suspense>`).
- **Islands mode by default**: ship static HTML for non-interactive markup, hydrate only `#[island]` widgets, and optionally omit JS/WASM completely on island-free pages.
- **Router mode**: `route.leptos("/prefix", App)` discovers routes from a `leptos_router` tree and mounts each as a real Laravel route.
- **Server functions on Laravel's `web` stack**: `#[server]` routes run through Laravel sessions, CSRF (`PreventRequestForgery`), trusted proxies, and per-function middleware. Use `client = laravel_leptos::client::CsrfClient` on `wasm32` for automatic `X-CSRF-TOKEN` headers.
- **Head & asset bridge**: `<LaravelHead />` bridges `laravel::head` alongside `leptos_meta`, `<CsrfMeta />` and `<CsrfInput />` wire CSRF tokens, and `<LeptosScripts />` / `<LeptosStylesheet />` serve content-hashed assets from disk or `laravel::embed!` without requiring a writable `hash.txt`.
- **Testing helpers**: `response.assert_leptos()` verifies titles, visible text, HTML, islands, serialized island props, canonical/hreflang links, and CSRF tokens.

## Quick start

```shellscript
cargo add laravel-rust-leptos@0.4
cargo add leptos@0.8 --features ssr
```

Register `LeptosServiceProvider::new()` on your Laravel application. On a server-only page,
set `skip_wasm_without_islands(true)` to omit the hydration scripts.

```rust
use laravel::http::Request;
use laravel_leptos::LeptosResponse;
use leptos::prelude::*;

async fn catalog(request: Request) -> LeptosResponse {
    laravel::head::merge(laravel::head::Head::new().exact_title("Catalog"));
    laravel_leptos::render(&request, || {
        view! { <h1>"Catalog"</h1> <p>"Two items available."</p> }
    })
}
```

Mount this handler with `route.get("/catalog", catalog)` inside your Laravel `web` routes.
The [cookbook example](crates/laravel-rust-leptos/examples/cookbook.rs) runs the route and verifies
the title and rendered text in CI.

## Installation and configuration

See [Getting started](docs/getting-started.md) for the application setup and separate server and WASM features.

## Compatibility

<!-- kit:compatibility -->
| Crate | Framework | Lowest supported | Latest tested | MSRV |
| --- | --- | --- | --- | --- |
| `laravel-rust-leptos` | `laravel-rust` 0.5 | 0.5.0 | 0.5.0 | 1.99 |
<!-- /kit:compatibility -->

<!-- kit:counts -->
21 tests · 1 fuzz target (counted by `kit readme`)
<!-- /kit:counts -->

<!-- kit:related -->
<!-- /kit:related -->

## Contributing

Issues and pull requests are welcome, of any size: bug reports, failing test cases, docs fixes, new
features. Contributions written with AI coding agents are welcome too; please say what you checked. Run
`scripts/kit ci` before opening a pull request, and see [CONTRIBUTING.md](CONTRIBUTING.md). If you aren't
sure, open an issue first.

## Credits

Built on [Leptos](https://leptos.dev) for [Laravel for Rust](https://github.com/laravel/rust-framework).

## Status and licence

Maintenance status: active. MIT licensed, see [LICENSE](LICENSE).

Community package, not affiliated with Laravel.
