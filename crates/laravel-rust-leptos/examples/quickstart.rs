//! Quickstart example for the Leptos adapter.

#[cfg(feature = "ssr")]
fn main() {
    use laravel::Application;
    use laravel::head::{self, Head};
    use laravel::http::Request;
    use laravel::testing::MakesHttpRequests;
    use laravel_leptos::prelude::*;
    use leptos::prelude::*;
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

#[cfg(not(feature = "ssr"))]
fn main() {}
