# Threat model

The HTTP client controls request paths, query strings, headers and bodies. An application controls
its Laravel middleware, Leptos views, registered functions, public asset tree and deployment
configuration. A browser can read every value the application renders or serializes for hydration.

| Boundary | Package behavior | Application responsibility |
| --- | --- | --- |
| Server-function routes | Mount exact path and method pairs on Laravel's `web` routes. Match that pair again before dispatch. Ordinary routes do not accept multipart, which is opt-in. Preserve Laravel's route-limited body when calling the server-function decoder. | Keep GET, HEAD and OPTIONS free of writes. Authorize each function and use appropriate body, upload and rate limits. Enable discovery only when you intend to expose all linked functions. Do not remove CSRF protection from session-backed writes. For streaming uploads use Laravel's same-origin CSRF path or a token header. This check runs after Laravel middleware. |
| HTML form navigation | Return only to an origin-relative URL after success. Keep error details out of redirect URLs. | Treat function errors as browser-visible. Use generic messages for internal failures. |
| SSR and hydration | Encode Leptos title text before it enters the document. Escape embedded bootstrap URL strings and delegate island prop attribute encoding to Leptos. Keep Laravel request and provider contexts on the server. | Do not render user text as raw HTML. Only pass public values as island props or return values from server functions. Treat shell markup, script/style components and asset URLs as trusted application code. |
| Static assets | Decode the path once, reject unsafe segments, and open files relative to the configured public directory. | Use a dedicated deploy-controlled asset directory with no private files or user uploads. Do not point the root at a directory writable by users. |
| CSRF token | Emit the current session token in the configured shell and attach it in the browser client. Laravel rejects missing or mismatched tokens with `403 Forbidden` and `X-CSRF-Error: token-mismatch`. | Use `CsrfClient` only with same-origin server functions. Do not use shared caches for session-specific responses or send the token to another origin. |

The fuzz target drives the package's path validator, HTML metadata framing, form media checks and
return-target selection in isolation. Laravel and Leptos own the HTTP body and hydration codecs.
