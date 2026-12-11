# Getting started

Install the adapter, register its Laravel service provider, and render a Leptos page without starting a separate frontend server.

## Install

For a server-only application, start with `cargo add laravel-rust-leptos@0.2` and add Leptos
with its `ssr` feature. The SSR integration requires `laravel-rust` 0.3. For an application
built with both SSR and WASM, use separate features so the browser never pulls in the Laravel
server dependencies:

```toml
[dependencies]
laravel-rust = { version = "0.3", default-features = false, optional = true }
laravel-rust-leptos = { version = "0.2", default-features = false, features = ["islands"] }
leptos = { version = "0.8", default-features = false, features = ["islands"] }
serde = { version = "1", features = ["derive"] }
wasm-bindgen = "0.2"

[features]
ssr = ["dep:laravel-rust", "laravel-rust-leptos/ssr", "leptos/ssr"]
hydrate = ["leptos/hydrate"]
```

The Cargo package name is `laravel-rust-leptos`. Import it as `laravel_leptos`.

## Render a page

This in-process example registers the provider and proves the page renders through the Laravel
router. It needs no database, TCP listener or WASM bundle.

```rust
use laravel::Application;
use laravel::head::{self, Head};
use laravel::http::Request;
use laravel::testing::MakesHttpRequests;
use laravel_leptos::prelude::*;
use leptos::prelude::*;

fn main() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(LeptosServiceProvider::new().skip_wasm_without_islands(true));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", |request: Request| async move {
                    head::merge(Head::new().exact_title("Welcome to Laravel + Leptos"));
                    render(&request, || {
                        view! { <h1>"Hello from Leptos on Laravel for Rust"</h1> }
                    })
                });
            });
        })
        .create();

    laravel::testing::__run(async move {
        app.get("/")
            .await
            .assert_ok()
            .assert_leptos()
            .title("Welcome to Laravel + Leptos")
            .see_text("Hello from Leptos on Laravel for Rust");
    });
}
```

For your real application, register the same provider and route on its application builder.
Do not use the test harness to serve production traffic. The repository's
[quickstart example](../crates/laravel-rust-leptos/examples/quickstart.rs) runs these route and output assertions in CI.

## Next

- [Cookbook](cookbook.md) for a hydrated island, a fragment and a server function.
- [Configuration](configuration.md) for the asset directory and Router mode.
