# Cookbook

Keep the request and its data in Laravel, then use Leptos for a complete page, an interactive island, an async fragment or a server action.

The examples below are backed by the [runnable cookbook](../crates/laravel-rust-leptos/examples/cookbook.rs)
and [HTTP integration tests](../crates/laravel-rust-leptos/tests/integration.rs). From a checkout run
`cargo run --example cookbook --features islands`. No live server is required.

## Render and test a Laravel-owned page

Use this pattern when Laravel loads the data and Leptos presents it. Register the provider as
shown in [Getting started](getting-started.md), then mount the handler with
`route.get("/catalog", catalog)` inside `routing.web`.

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

Test both the Laravel response and the rendered content:

```rust
use laravel_leptos::LeptosTestResponseExt;

let response = app.get("/catalog").await;
response.assert_ok().assert_leptos()
    .title("Catalog")
    .see_text("Two items available.");
```

Set `skip_wasm_without_islands(true)` on the provider if plain pages should not load the
hydration bundle in islands mode.

## Hydrate one interactive widget

Keep the component in shared code that is built with both the SSR and hydrate feature sets.
Pass only public data as props. Leptos serializes the prop values into the rendered HTML.

```rust
use leptos::prelude::*;

#[island]
fn Counter(initial: u32) -> impl IntoView {
    let count = RwSignal::new(initial);
    view! {
        <button type="button" on:click=move |_| count.update(|n| *n = n.saturating_add(1))>
            "Count: " {count}
        </button>
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_islands();
}
```

In your Laravel route, render `view! { <Counter initial=2 /> }` with `render`.
The server sends the initial count as HTML. With the built bundle in the
[configured package directory](configuration.md#asset-paths), the browser imports the module
and attaches the button handler. The cookbook asserts the SSR markup and the hydration tags.

## Render an async fragment

Return a fragment when the caller already owns the document shell. Mount this handler with
`route.get("/stock", stock_fragment)`.

```rust
use laravel::http::Request;
use laravel_leptos::RenderedLeptosResponse;
use leptos::prelude::*;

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
```

The response contains “In stock” without an HTML document wrapper. `render_async` instead
renders a whole document. Both async functions return a completed response. Override the status
or headers before returning it, or call `into_html()` if you only need the markup.
Use the synchronous response's `without_shell` and `with_laravel_head` only before rendering.

## Register a server function explicitly

Keep the function in shared code and guard mutating work with Laravel middleware and
authorization. The client attaches the Laravel CSRF token for a same-origin call.

```rust
use leptos::prelude::*;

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
```

On the server, configure the provider with
`LeptosServiceProvider::new().auto_discover_server_fns(false).server_fn::<CheckQuantity>()`.
The macro creates `CheckQuantity` with the exact path and method. The tested function accepts
`2` and returns a field error for `8`. A Leptos action can read that field from the result
using `use_validation_errors(action.value())`.

Use `.multipart_server_fn::<T>()` instead for functions explicitly declared with a multipart
codec. It does not change the codec. Keep uploads under the appropriate Laravel limit, send CSRF
in a header or use Laravel's same-origin CSRF path, and avoid middleware that fully consumes the
body before the handler.
