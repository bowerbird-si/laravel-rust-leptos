# 0002. Architecture of `laravel-rust-leptos`

Date: 2026-12-07
Status: Accepted

## Context

Laravel for Rust applications need a Rust-native view and interactivity layer without shipping a
JavaScript framework runtime or running a Node.js SSR sidecar. Leptos 0.8 provides SSR, islands
hydration, isomorphic server functions, and client/server routing.

## Decisions

1. **Single crate (`laravel-rust-leptos`, lib `laravel_leptos`) with target-aware client support.**
   `ssr` is the default feature on native targets. Browser-only server-function client code
   (`CsrfClient`, `<meta name="csrf-token">` reader) is enabled automatically under
   `[target.'cfg(target_arch = "wasm32")'.dependencies]` rather than via a feature that enables
   `server_fn/browser` on native targets. This avoids `server_fn`'s mutual exclusion between
   `browser` and `axum`/`ssr` when workspace checks run with `--all-features`.
2. **Global middleware runtime attachment.** `LeptosServiceProvider` prepends a lightweight
   middleware that clones `LeptosRuntime` onto every incoming request's extensions, allowing view
   handlers, error renderers, and server functions to render without extra handler extractors.
3. **Content-hashed query-string asset URLs.** Instead of relying on upstream Leptos's `hash.txt`
   lookup relative to `std::env::current_exe()` (which breaks in read-only distroless containers
   where the binary lives under `/usr/local/bin` and static files live under `/app/public`),
   `LeptosAssets` hashes the served JS/WASM/CSS bytes directly with SHA-256 and serves immutable
   cache headers whenever `?v=<hash>` matches.
4. **Raw Axum request entry for server functions.** The server-function dispatcher accepts
   `axum::extract::Request`, wraps it via `laravel::http::Request::from_http` to snapshot headers,
   trusted IP, cookies, session, and `.provide(...)` extensions without reading the body, and then
   hands the untouched `http::Request<Body>` to `server_fn::axum`. This preserves compatibility
   with URL-encoded, JSON, CBOR, multipart, and streaming server functions.
5. **View mode and Router mode in one package.** View mode uses synchronous SSR (`render`) with
   optional async (`render_async`) and optional `skip_wasm_without_islands`. Router mode mounts
   every route discovered via `leptos_router::RouteList::generate` onto Laravel's `Router`.
