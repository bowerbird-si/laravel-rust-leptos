# Configuration

Choose which router owns the page path, where Laravel serves your compiled bundle, and which server functions the provider mounts.

## View mode and Router mode

In **View mode**, Laravel owns the route. Register an ordinary handler and return
`render`, `render_async` or one of the fragment variants. This is the simplest arrangement
when existing Laravel controllers load data and set authorization.

In **Router mode**, use `LeptosRouterExt::leptos("/app", App)` inside your Laravel
route group. The adapter discovers the Leptos routes and registers each path and declared method.
The Laravel group you mount it in determines the middleware. Mount inside `routing.web` for
sessions and CSRF, then add any authentication middleware your pages require. The example
`RouterApp` and its prefixed routes are tested in the [integration tests](../crates/laravel-rust-leptos/tests/integration.rs).

The package does not provide islands-based partial navigation. The islands bootstrap hydrates
components in the document rendered for the current URL.

## Asset paths

| Environment variable | Default | What it controls |
| --- | --- | --- |
| `LEPTOS_SITE_ROOT` | `public` | Filesystem root for built assets |
| `LEPTOS_SITE_PKG_DIR` | `pkg` | Bundle subdirectory and public URL prefix |
| `LEPTOS_OUTPUT_NAME` | `app` | Base filename for the generated JS, WASM and CSS |
| `LEPTOS_ISLANDS` | `true` | Use the islands bootstrap rather than full-document hydration |
| `LEPTOS_SKIP_WASM_WITHOUT_ISLANDS` | `false` | On islands pages, omit the bootstrap when no island tag renders |
| `LEPTOS_SERVER_FN_PREFIX` | `/_leptos` | Prefix returned by `LeptosConfig::leptos_options()`. Does not rewrite compiled server-function paths |

`LeptosServiceProvider::assets_dir` and `output_name` override the corresponding settings.
By default the adapter mounts files under `/pkg`. Use `mount_assets(false)` when another
server already serves them. The adapter computes version query strings from the file bytes it
can read, even when a separate server handles the requests.

### Build into a staging directory

`cargo-leptos` clears the configured site root on a build. If you have checked-in files in
`public/`, don't use it as the build's site root. Keep the two paths separate:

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

Build your application with this metadata, then deploy the contents of `target/site/pkg`
under `public/pkg`, including any split chunks. Or set the provider's asset root to
`target/site` when you want it to serve the build directory directly. Keep the output name and
package directory consistent on both sides. The adapter serves matching versioned URLs with
an immutable cache policy and handles `ETag` revalidation for unversioned assets.

## Server-function registration

Inventory discovery is on by default and mounts linked `#[server]` functions at their compiled
paths. Use `auto_discover_server_fns(false)` and register the functions you want to expose with
`server_fn`, `server_fn_middleware` or `multipart_server_fn`. A provider does not mount a wildcard
or accept other methods just because they share the same URL.
