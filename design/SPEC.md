# Specification: `laravel-rust-leptos`

## Purpose

`laravel-rust-leptos` (library `laravel_leptos`) integrates [Leptos](https://leptos.dev) 0.8 with
Laravel for Rust (`laravel-rust` 0.2) as a first-class view, islands, server-function, and routing
layer while preserving Laravel's HTTP kernel, middleware stack, sessions, CSRF protection, head
metadata, and testing harness.

## Modes

1. **View mode** — Laravel owns routing, middleware, and queries; handlers return
   `laravel_leptos::render(&request, || view! { <Page .. /> })` (synchronous SSR) or
   `laravel_leptos::render_async(&request, || view! { <Page .. /> }).await` (async SSR with
   `<Suspense>`). Pages render inside an application-defined shell with full HTML and hydrate only
   `#[island]` components on the client.
2. **Router mode** — `route.leptos("/prefix", App)` discovers routes from a `leptos_router` app
   via `RouteList::generate` and mounts each route directly on Laravel's `Router` so Laravel
   middleware and `route:list` apply to every Leptos route. Mount inside `routing.web` for
   sessions and CSRF.

## Capabilities

- **Service provider (`LeptosServiceProvider`)**: registers configuration (`LeptosConfig`),
  runtime context propagation (`.provide`, `.provide_some`, `.provide_extension`),
  HTML document shell (`.shell`), static/embedded `cargo-leptos` asset serving with content-hash
  cache busting, and exact server-function routes under Laravel's `web` middleware group.
- **Request access (`laravel_leptos::request()`)**: provides a cloneable `LaravelRequest` snapshot
  (method, URI, host, origin, trusted client IP, headers, cookies, live `Session` handle, and CSRF
  token) inside both SSR views and `#[server]` functions.
- **Head bridge (`<LaravelHead />`)**: combines `laravel::head::render()` (global defaults, route
  head, `head::merge`, error head) with `leptos_meta` (`<Title>`, `<Meta>`, `<Link>`, `<Html>`,
  `<Body>`).
- **CSRF & validation**: `<CsrfMeta />` and `<CsrfInput />` components, `CsrfClient` on `wasm32`
  that automatically sends `X-CSRF-TOKEN`, and serializable `ValidationErrors` converted from
  `laravel::validation::InvalidInput`.
- **Asset serving**: serves `cargo-leptos` output (`{output_name}.js`, `.wasm`, `.css`) from
  filesystem or `laravel::embed!`, computes SHA-256 content hashes for `?v=<hash>` cache busting
  (safe in distroless containers without sidecar `hash.txt` next to the binary), handles `ETag` /
  `304 Not Modified`, and supports skipping hydration scripts on island-free pages.
- **Testing helpers (`assert_leptos()`)**: fluent assertions on `laravel::testing::TestResponse`
  for `<title>`, visible text, `<leptos-island>` presence and deserialized props, hydration
  scripts, stylesheets, CSRF token, canonical/alternate links, meta tags, and JSON-LD scripts.
