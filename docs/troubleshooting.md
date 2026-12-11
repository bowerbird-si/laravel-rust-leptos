# Troubleshooting

Find the cause of missing hydration assets, a rejected server function, or a head tag that does not appear in the rendered document.

| Symptom | What to check |
| --- | --- |
| The page renders, but a button does nothing | Verify both SSR and WASM builds enable islands, that the WASM bundle exports `hydrate`, and that the browser can load the JS and WASM URLs in the document. |
| JS, WASM or CSS returns 404 | Compare `output-name`, `site-pkg-dir` and the real build output. Copy the full package directory, not just the JS file. See [asset paths](configuration.md#asset-paths). |
| Server-function request returns 404 or 405 | Use the exact path and HTTP method defined by the `#[server]` macro. If discovery is off, check that the provider registers the function. |
| Server-function request returns 403 with `X-CSRF-Error: token-mismatch` | Keep the call same-origin. For a Leptos action use `CsrfClient` and include `CsrfMeta` in your shell. For a plain form include `CsrfInput`. |
| Upload returns 400 or 415 | Register the multipart codec route using `multipart_server_fn`. Use the browser's form encoder so it supplies a valid boundary. |
| You see a placeholder instead of async content | Return `render_async` or `render_fragment_async` and await it. The synchronous renderer does not wait for suspended work. |
| A title or meta tag is missing | Include `LaravelHead` in the document shell. Fragments intentionally omit document metadata. |
| `request()` returns `Error::MissingRequest` | Call it while the adapter renders a view or executes a registered server function. Browser hydration cannot access the Laravel request. |
| Rendering returns `Error::InvalidRequestUrl` | Check the URL and trusted-proxy settings. Router mode and synchronous HTTP rendering return 400 for an invalid request URL. |

If a strict Content Security Policy blocks your hydration module, use a custom shell and
bootstrap that follow your policy. The default `LeptosScripts` includes an inline module.
