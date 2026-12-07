# Getting started

## Installation

Add `laravel-rust-leptos` to `Cargo.toml` alongside `leptos`. Enable the `ssr` feature on your
server target and disable default features on your WebAssembly (`hydrate`) target so server
dependencies never enter WASM:

```toml
[dependencies]
laravel-rust-leptos = { version = "0.1", default-features = false }
leptos = { version = "0.8", features = ["islands"] }

[features]
ssr = [
    "dep:laravel-rust",
    "laravel-rust-leptos/ssr",
    "leptos/ssr",
]
hydrate = [
    "leptos/hydrate",
]
```

## Register the service provider

Register `LeptosServiceProvider` in `src/app.rs` with your HTML document shell and any request
extensions you want available in Leptos context:

```rust,ignore
use laravel::Application;
use laravel_leptos::LeptosServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(
        LeptosServiceProvider::new()
            .shell(crate::ui::shell)
            .output_name("app")
            .provide_extension::<CurrentSite>(),
    );
});
```

## View mode

Keep routing, middleware, and queries in Laravel, and return `laravel_leptos::render(...)` from
your handler:

```rust,ignore
use laravel::head::{self, Head};
use laravel::http::Request;
use laravel_leptos::LeptosResponse;
use leptos::prelude::*;

pub async fn show(request: Request) -> laravel::Result<LeptosResponse> {
    head::merge(Head::new().title("Catalog Item"));
    Ok(laravel_leptos::render(&request, || view! { <h1>"Catalog Item"</h1> }))
}
```

## Server functions

Annotate async functions with `#[server(prefix = "/_leptos")]`. The service provider mounts every
server function as a Laravel `web` route so sessions, CSRF protection, trusted hosts, and custom
per-function middleware apply automatically. Inside a server function, call
`laravel_leptos::request()?` to inspect headers, client IP, or the live Laravel `Session`.

On `wasm32`, specify `client = laravel_leptos::client::CsrfClient` to automatically attach the
`X-CSRF-TOKEN` header from `<meta name="csrf-token">`.

## Router mode

To mount a `leptos_router` application on Laravel's router:

```rust,ignore
use laravel_leptos::LeptosRouterExt;

routing.web(|route| {
    route.leptos("/app", crate::ui::App).expect("valid Leptos routes");
});
```

## `cargo-leptos` layout

`cargo-leptos` clears its configured `site-root` on every build. If your Laravel application stores
tracked static files under `public/` (images, icons, downloads), point `[package.metadata.leptos]`
at `target/site` rather than `public`, and copy only the built bundle files into `public/pkg`:

```toml
[package.metadata.leptos]
output-name = "app"
site-root = "target/site"
site-pkg-dir = "pkg"
bin-features = ["ssr"]
bin-default-features = false
lib-features = ["hydrate"]
lib-default-features = false
hash-files = false
```

`LeptosServiceProvider` computes SHA-256 `?v=<hash>` query strings directly from `public/pkg`
(or from `laravel::embed!` assets), so `hash-files = false` avoids `hash.txt` writes in read-only
production containers.

## Testing

Import `laravel_leptos::LeptosTestResponseExt` and call `.assert_leptos()` on any Laravel
`TestResponse`:

```rust,ignore
app.get("/items/1")
    .await
    .assert_ok()
    .assert_leptos()
    .title("Catalog Item")
    .see_text("Catalog Item")
    .has_island("RatingStars");
```
