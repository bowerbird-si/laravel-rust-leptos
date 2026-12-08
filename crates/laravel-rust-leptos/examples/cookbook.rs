//! Runnable cookbook recipes for the Leptos adapter.

#[cfg(any(feature = "ssr", feature = "islands"))]
use leptos::prelude::*;

#[cfg(feature = "islands")]
#[island]
fn Counter(initial: u32) -> impl IntoView {
    let count = RwSignal::new(initial);
    view! {
        <button type="button" on:click=move |_| count.update(|n| *n = n.saturating_add(1))>
            "Count: " {count}
        </button>
    }
}

/// Browser entry point for the counter island.
#[cfg(all(feature = "islands", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_islands();
}

#[cfg(feature = "ssr")]
use laravel::http::Request;
#[cfg(feature = "ssr")]
use laravel_leptos::{LeptosResponse, RenderedLeptosResponse};

#[cfg(feature = "ssr")]
async fn catalog(request: Request) -> LeptosResponse {
    laravel::head::merge(laravel::head::Head::new().exact_title("Catalog"));
    laravel_leptos::render(&request, || {
        view! { <h1>"Catalog"</h1> <p>"Two items available."</p> }
    })
}

#[cfg(feature = "ssr")]
async fn stock_fragment(request: Request) -> laravel::Result<RenderedLeptosResponse> {
    Ok(laravel_leptos::render_fragment_async(&request, || {
        view! {
            <Suspense fallback=|| "Checking stock…">
                {Suspend::new(async { view! { <span>"In stock"</span> } })}
            </Suspense>
        }
    })
    .await?)
}

#[cfg(feature = "ssr")]
#[server(prefix = "/_leptos", client = laravel_leptos::client::CsrfClient)]
async fn check_quantity(quantity: u32) -> Result<u32, ServerFnError> {
    if (1..=5).contains(&quantity) {
        Ok(quantity)
    } else {
        Err(laravel_leptos::ValidationErrors::new()
            .with("quantity", "Choose between 1 and 5.")
            .to_server_fn_error())
    }
}

#[cfg(feature = "ssr")]
fn main() {
    use laravel::Application;
    use laravel::testing::MakesHttpRequests;
    use laravel_leptos::{LeptosServiceProvider, LeptosTestResponseExt};
    use leptos::server_fn::ServerFn as _;

    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(
                LeptosServiceProvider::new()
                    .skip_wasm_without_islands(true)
                    .auto_discover_server_fns(false)
                    .server_fn::<CheckQuantity>(),
            );
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/catalog", catalog);
                route.get("/stock", stock_fragment);
                #[cfg(feature = "islands")]
                route.get("/counter", |request: Request| async move {
                    laravel_leptos::render(&request, || view! { <Counter initial=2 /> })
                });
            });
        })
        .create();

    laravel::testing::__run(async move {
        let response = app.get("/catalog").await;
        let page = response.assert_ok().assert_leptos();
        page.title("Catalog")
            .see_text("Two items available.")
            .no_hydration_scripts();
        let token = page.csrf_token();

        app.get("/stock")
            .await
            .assert_ok()
            .assert_leptos()
            .see_text("In stock")
            .dont_see_html("<html");

        #[cfg(feature = "islands")]
        app.get("/counter")
            .await
            .assert_ok()
            .assert_leptos()
            .has_island("Counter")
            .see_text("Count: 2")
            .has_hydration_scripts();

        app.post(CheckQuantity::PATH)
            .header("X-CSRF-TOKEN", token)
            .with_cookies_from(&response)
            .form([("quantity", "2")])
            .await
            .assert_ok()
            .assert_see("2");

        app.post(CheckQuantity::PATH)
            .header("X-CSRF-TOKEN", page.csrf_token())
            .with_cookies_from(&response)
            .form([("quantity", "8")])
            .await
            .assert_status(500)
            .assert_see("Choose between 1 and 5.");
    });
}

#[cfg(not(feature = "ssr"))]
fn main() {}
