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
