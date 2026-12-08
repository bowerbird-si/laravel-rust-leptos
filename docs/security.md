# Security

Laravel protects incoming routes. Your app still decides what a function may do, what becomes visible to the browser, and which files it serves.

- Keep authentication, authorization, CSRF and rate limiting on the appropriate Laravel routes.
  Keep GET, HEAD and OPTIONS read-only. Disable automatic discovery when only selected server
  functions should be public.
- Use `CsrfClient` only for same-origin endpoints. Don't share-cache pages containing session
  state or CSRF tokens.
- Treat rendered content, island props and server-function results as visible to the browser.
  Never put secrets into island props or return internal errors as user-facing messages.
- Use ordinary Leptos text interpolation for user input. A custom shell, raw head override and
  script or style components are trusted application code.
- Serve only a deployment-controlled bundle directory without private files or user uploads.
  Use Laravel's body and upload limits on upload routes.

Report vulnerabilities using the [security policy](../SECURITY.md).
