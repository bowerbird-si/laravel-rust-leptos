//! Target-agnostic Leptos components and helpers shared between SSR and hydration.

use leptos::prelude::*;

/// Context value carrying the active Laravel session's CSRF token during SSR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsrfToken(pub String);

/// Returns the current CSRF token, if one is available.
///
/// On the server (`ssr`), this reads the [`CsrfToken`] provided into Leptos context during
/// rendering or falls back to `laravel::session::csrf_token()`.
///
/// On `wasm32`, this reads `<meta name="csrf-token" content="...">` from the document `<head>`.
#[must_use]
pub fn csrf_token() -> Option<String> {
    if let Some(token) = use_context::<CsrfToken>()
        && !token.0.is_empty()
    {
        return Some(token.0);
    }

    #[cfg(feature = "ssr")]
    if let Ok(token) = laravel::session::csrf_token()
        && !token.is_empty()
    {
        return Some(token);
    }

    #[cfg(target_arch = "wasm32")]
    if let Some(token) = crate::client::read_csrf_meta()
        && !token.is_empty()
    {
        return Some(token);
    }

    None
}

/// Renders a hidden `_token` input carrying Laravel's CSRF token for HTML forms and
/// `<ActionForm>` submissions.
#[component]
pub fn CsrfInput() -> impl IntoView {
    let token = csrf_token().unwrap_or_default();
    view! {
        <input type="hidden" name="_token" value=token autocomplete="off" />
    }
}

/// Reads field-level [`crate::ValidationErrors`] from a server-action result signal.
///
/// Returns `None` until the action has failed with a Laravel validation error.
#[must_use]
pub fn use_validation_errors<T>(
    value: RwSignal<Option<Result<T, ServerFnError>>>,
) -> Signal<Option<crate::ValidationErrors>>
where
    T: Send + Sync + 'static,
{
    Signal::derive(move || {
        value.with(|result| match result {
            Some(Err(err)) => crate::ValidationErrors::from_server_fn_error(err),
            _ => None,
        })
    })
}
