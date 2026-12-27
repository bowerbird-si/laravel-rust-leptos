# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.5.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.4
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-leptos = "0.4"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-leptos = "0.5"
```

## [0.4.0] - 2026-12-23

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands and requirement lines in the README and the guides name the current versions.

### Migration from 0.3

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-leptos = "0.3"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-leptos = "0.4"
```

## [0.3.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.2

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-leptos = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-leptos = "0.3"
```


## [0.2.0] - 2026-12-11

Requires `laravel-rust` 0.3 (was 0.2).

### Changed

- **Breaking:** requires `laravel-rust` 0.3 (was 0.2).
- **Breaking:** Laravel rejects missing or mismatched CSRF tokens with `403 Forbidden` and
  `X-CSRF-Error: token-mismatch`, replacing `419 Page Expired`.

### Migration from 0.1

Update both dependencies in `Cargo.toml`, keeping any existing feature flags.

Before:

```toml
[dependencies]
laravel-rust = "0.2"
laravel-rust-leptos = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-leptos = "0.2"
```

If a client treated `419` as a CSRF failure, have it check for
`X-CSRF-Error: token-mismatch` instead. A `403` without that header can be an
authorization denial. On the server, match Laravel's `TokenMismatch` error
rather than the status code.

## [0.1.0] - 2026-12-08

### Added

- Server-rendered Leptos views and fragments on Laravel routes, including async rendering.
- Leptos islands, browser hydration and content-versioned JS, WASM and CSS from disk or an embedded bundle.
- Exact server-function routes with Laravel web middleware, an opt-in multipart path, CSRF helpers and validation errors.
- Leptos Router mode, Laravel and Leptos head metadata, and the `assert_leptos` HTTP test helper.
