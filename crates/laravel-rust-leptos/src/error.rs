//! Typed errors and serializable validation error bags for `laravel-rust-leptos`.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Prefix embedded in [`leptos::prelude::ServerFnError`] messages when encoding
/// [`ValidationErrors`].
const VALIDATION_ERROR_PREFIX: &str = "laravel_validation:";

/// Errors returned by `laravel-rust-leptos`.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// Attempted to access the active Laravel request outside a render or server function.
    #[error("no Laravel request is available in the current Leptos context")]
    MissingRequest,
    /// Attempted to render or configure Leptos with invalid package configuration.
    #[error("invalid Leptos configuration: {0}")]
    InvalidConfig(String),
    /// A URL could not be parsed for server-side routing.
    #[error("invalid request URL")]
    InvalidRequestUrl,
    /// Rendering Laravel's `<head>` metadata failed.
    #[error("failed to render Laravel head metadata: {0}")]
    HeadRender(String),
    /// A requested built asset path could not be resolved or was unsafe.
    #[error("asset not found: {0}")]
    AssetNotFound(String),
    /// A server function path could not be resolved.
    #[error("server function not found at `{0}`")]
    ServerFnNotFound(String),
    /// A route pattern from `leptos_router` could not be translated for Laravel's router.
    #[error("invalid Leptos route pattern `{0}`")]
    InvalidRoute(String),
    /// An I/O operation failed while reading built assets.
    #[error("I/O error: {0}")]
    Io(String),
}

/// Serializable field-level validation errors that cross the server/client boundary.
///
/// Use [`ValidationErrors::from_invalid_input`] inside a `#[server]` function to turn Laravel's
/// `InvalidInput` into a typed bag, [`ValidationErrors::to_server_fn_error`] to return it from a
/// server function, and [`ValidationErrors::from_server_fn_error`] in an island or `<ActionForm>`
/// to display per-field messages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationErrors {
    message: String,
    errors: BTreeMap<String, Vec<String>>,
}

impl ValidationErrors {
    /// Creates an empty validation error bag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the summary message for this error bag.
    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = message.into();
        self
    }

    /// Adds a message for `field` and returns `self` for chaining.
    #[must_use]
    pub fn with(mut self, field: impl Into<String>, message: impl Into<String>) -> Self {
        self.add(field, message);
        self
    }

    /// Appends a message for `field`.
    pub fn add(&mut self, field: impl Into<String>, message: impl Into<String>) -> &mut Self {
        let message = message.into();
        if self.message.is_empty() {
            self.message.clone_from(&message);
        }
        self.errors.entry(field.into()).or_default().push(message);
        self
    }

    /// Returns the summary message, falling back to the first field message.
    #[must_use]
    pub fn message(&self) -> &str {
        if !self.message.is_empty() {
            return &self.message;
        }
        self.errors
            .values()
            .flatten()
            .next()
            .map_or("The given data was invalid.", String::as_str)
    }

    /// Returns all error messages grouped by field name.
    #[must_use]
    pub const fn fields(&self) -> &BTreeMap<String, Vec<String>> {
        &self.errors
    }

    /// Returns the first error message for `field`, if any.
    #[must_use]
    pub fn first(&self, field: &str) -> Option<&str> {
        self.errors
            .get(field)
            .and_then(|messages| messages.first())
            .map(String::as_str)
    }

    /// Returns every error message for `field`.
    #[must_use]
    pub fn get(&self, field: &str) -> &[String] {
        self.errors.get(field).map_or(&[], Vec::as_slice)
    }

    /// Returns whether `field` has at least one error message.
    #[must_use]
    pub fn has(&self, field: &str) -> bool {
        self.errors
            .get(field)
            .is_some_and(|messages| !messages.is_empty())
    }

    /// Returns whether there are no field errors.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    /// Builds a [`ValidationErrors`] bag from Laravel's [`laravel::validation::InvalidInput`].
    #[cfg(feature = "ssr")]
    #[must_use]
    pub fn from_invalid_input(invalid: &laravel::validation::InvalidInput) -> Self {
        let mut errors = BTreeMap::new();
        for (field, messages) in invalid.errors() {
            errors.insert(field.clone(), messages.clone());
        }
        Self {
            message: invalid.to_string(),
            errors,
        }
    }

    /// Encodes this bag into a [`leptos::prelude::ServerFnError`] so it survives serialization
    /// across server function responses.
    #[must_use]
    pub fn to_server_fn_error(&self) -> leptos::prelude::ServerFnError {
        let payload = serde_json::to_string(self)
            .unwrap_or_else(|_| format!(r#"{{"message":{:?},"errors":{{}}}}"#, self.message()));
        leptos::prelude::ServerFnError::ServerError(format!("{VALIDATION_ERROR_PREFIX}{payload}"))
    }

    /// Decodes a [`ValidationErrors`] bag from a [`leptos::prelude::ServerFnError`], returning
    /// `None` if the error was not a Laravel validation failure.
    #[must_use]
    pub fn from_server_fn_error(error: &leptos::prelude::ServerFnError) -> Option<Self> {
        let leptos::prelude::ServerFnError::ServerError(body) = error else {
            return None;
        };
        let payload = body.strip_prefix(VALIDATION_ERROR_PREFIX)?;
        serde_json::from_str(payload).ok()
    }
}

impl fmt::Display for ValidationErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ValidationErrors {}

#[cfg(feature = "ssr")]
impl From<&laravel::validation::InvalidInput> for ValidationErrors {
    fn from(invalid: &laravel::validation::InvalidInput) -> Self {
        Self::from_invalid_input(invalid)
    }
}

#[cfg(feature = "ssr")]
impl From<laravel::validation::InvalidInput> for ValidationErrors {
    fn from(invalid: laravel::validation::InvalidInput) -> Self {
        Self::from_invalid_input(&invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_errors_round_trip_through_server_fn_error() {
        let mut bag = ValidationErrors::new();
        bag.add("email", "The email field is required.")
            .add("rating", "The rating field must be between 1 and 5.");

        assert!(bag.has("email"));
        assert_eq!(bag.first("email"), Some("The email field is required."));
        assert!(!bag.has("missing"));

        let err = bag.to_server_fn_error();
        let decoded = ValidationErrors::from_server_fn_error(&err).expect("decoded bag");
        assert_eq!(decoded, bag);
    }

    #[test]
    fn non_validation_server_fn_error_returns_none() {
        let err = leptos::prelude::ServerFnError::ServerError("plain error".to_owned());
        assert_eq!(ValidationErrors::from_server_fn_error(&err), None);
    }
}
