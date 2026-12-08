//! Serving and cache-busting `cargo-leptos` JS, WASM, and CSS assets.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use axum::body::Body;
use bytes::Bytes;
use cap_std::{ambient_authority, fs::Dir};
use http::{HeaderValue, Method, StatusCode, header};
use laravel::embed::Embedded;
use laravel::http::{Request, Response};
use percent_encoding::percent_decode_str;
use sha2::{Digest, Sha256};

use crate::asset_path::is_safe_asset_path;
use crate::config::LeptosConfig;

/// Source of built `cargo-leptos` assets (`{output_name}.js`, `.wasm`, `.css`).
#[derive(Debug, Clone)]
pub enum AssetSource {
    /// Serve files from a directory on disk (such as `public/pkg`).
    Filesystem(PathBuf),
    /// Serve files embedded into the binary via `laravel::embed!`.
    ///
    /// When `fallback_dir` is set and `debug` is true, files on disk take precedence so edits
    /// show up without rebuilding the server binary.
    Embedded {
        /// Embedded asset archive.
        files: Embedded,
        /// Optional filesystem override directory checked when debug mode is enabled.
        fallback_dir: Option<PathBuf>,
    },
}

#[derive(Debug, Clone)]
struct AssetRecord {
    hash: String,
    contents: Bytes,
}

/// Manages content-hashed URLs and HTTP serving for `cargo-leptos` output.
#[derive(Debug, Clone)]
pub struct LeptosAssets {
    inner: Arc<AssetsInner>,
}

#[derive(Debug)]
struct AssetsInner {
    url_prefix: String,
    output_name: String,
    source: AssetSource,
    debug: bool,
    cache: RwLock<HashMap<String, AssetRecord>>,
}

impl LeptosAssets {
    /// Creates an asset manager backed by the directory configured in [`LeptosConfig`].
    #[must_use]
    pub fn from_config(config: &LeptosConfig, debug: bool) -> Self {
        let dir = PathBuf::from(&config.site_root).join(config.site_pkg_dir.trim_matches('/'));
        Self::new(
            config.pkg_url_prefix(),
            config.output_name.clone(),
            AssetSource::Filesystem(dir),
            debug,
        )
    }

    /// Creates an asset manager with an explicit URL prefix, output name, and [`AssetSource`].
    #[must_use]
    pub fn new(
        url_prefix: impl Into<String>,
        output_name: impl Into<String>,
        source: AssetSource,
        debug: bool,
    ) -> Self {
        let prefix = url_prefix.into();
        let trimmed = prefix.trim_matches('/');
        let normalized_prefix = if trimmed.is_empty() {
            "/pkg".to_owned()
        } else {
            format!("/{trimmed}")
        };
        Self {
            inner: Arc::new(AssetsInner {
                url_prefix: normalized_prefix,
                output_name: output_name.into(),
                source,
                debug,
                cache: RwLock::new(HashMap::new()),
            }),
        }
    }

    /// Returns the mounted URL prefix, such as `"/pkg"`.
    #[must_use]
    pub fn url_prefix(&self) -> &str {
        &self.inner.url_prefix
    }

    /// Returns the configured bundle output name, such as `"app"`.
    #[must_use]
    pub fn output_name(&self) -> &str {
        &self.inner.output_name
    }

    /// Returns the cache-busted URL for an asset file inside the package directory, such as
    /// `"/pkg/app.js?v=0123456789abcdef"`.
    ///
    /// When the file is not present on disk or in the embedded bundle (for example during
    /// server-only tests), this returns the unversioned path `"/pkg/{file}"`.
    #[must_use]
    pub fn url_for(&self, file: &str) -> String {
        let clean = file.trim_start_matches('/');
        let base = format!("{}/{clean}", self.inner.url_prefix);
        match self.load(clean) {
            Some(record) => format!("{base}?v={}", record.hash),
            None => base,
        }
    }

    /// Returns the cache-busted URL for the hydration JavaScript module (`{output_name}.js`).
    #[must_use]
    pub fn js_url(&self) -> String {
        self.url_for(&format!("{}.js", self.inner.output_name))
    }

    /// Returns the cache-busted URL for the WebAssembly binary, checking `{output_name}.wasm`
    /// first and falling back to `{output_name}_bg.wasm`.
    #[must_use]
    pub fn wasm_url(&self) -> String {
        let primary = format!("{}.wasm", self.inner.output_name);
        if self.load(&primary).is_some() {
            return self.url_for(&primary);
        }
        let bg = format!("{}_bg.wasm", self.inner.output_name);
        if self.load(&bg).is_some() {
            return self.url_for(&bg);
        }
        self.url_for(&primary)
    }

    /// Returns the cache-busted URL for the stylesheet (`{output_name}.css`), or `None` if no
    /// stylesheet asset exists.
    #[must_use]
    pub fn css_url(&self) -> Option<String> {
        let css = format!("{}.css", self.inner.output_name);
        self.load(&css)
            .map(|record| format!("{}/{css}?v={}", self.inner.url_prefix, record.hash))
    }

    /// Returns whether the compiled JS and WASM hydration artifacts are present.
    #[must_use]
    pub fn has_wasm_bundle(&self) -> bool {
        let js = format!("{}.js", self.inner.output_name);
        let wasm = format!("{}.wasm", self.inner.output_name);
        let bg = format!("{}_bg.wasm", self.inner.output_name);
        self.load(&js).is_some() && (self.load(&wasm).is_some() || self.load(&bg).is_some())
    }

    /// Serves a single asset path relative to the package directory, setting `ETag`,
    /// `Cache-Control`, and `Content-Type`, and returning `304 Not Modified` when `If-None-Match`
    /// matches.
    pub fn serve(&self, request: &Request, relative_path: &str) -> Response {
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return Response::new(StatusCode::METHOD_NOT_ALLOWED).with_header(header::ALLOW, "GET, HEAD");
        }

        let Ok(decoded) = percent_decode_str(relative_path).decode_utf8() else {
            return Response::new(StatusCode::NOT_FOUND);
        };
        let clean = decoded.trim_start_matches('/');
        if !is_safe_asset_path(clean) {
            return Response::new(StatusCode::NOT_FOUND);
        }

        let Some(asset) = self.load(clean) else {
            return Response::new(StatusCode::NOT_FOUND);
        };

        let etag_text = format!("\"{}\"", asset.hash);
        let version_param = format!("v={}", asset.hash);
        let versioned = request
            .uri()
            .query()
            .is_some_and(|query| query.split('&').any(|pair| pair == version_param));
        let cache_control = if versioned {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };

        let is_fresh = request
            .headers()
            .get_all(header::IF_NONE_MATCH)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .any(|tag| {
                let tag = tag.trim();
                tag == "*" || tag.trim_start_matches("W/") == etag_text
            });

        if is_fresh {
            return Response::new(StatusCode::NOT_MODIFIED)
                .with_header(header::ETAG, etag_text)
                .with_header(header::CACHE_CONTROL, cache_control);
        }

        let content_type = content_type_for(clean);
        let len = asset.contents.len();
        let body = if *request.method() == Method::HEAD {
            Body::empty()
        } else {
            Body::from(asset.contents)
        };

        let mut builder = http::Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::CONTENT_LENGTH, len)
            .header(header::CACHE_CONTROL, cache_control);
        if let Ok(etag_value) = HeaderValue::from_str(&etag_text) {
            builder = builder.header(header::ETAG, etag_value);
        }
        match builder.body(body) {
            Ok(response) => Response::from_http(response),
            Err(_) => Response::new(StatusCode::INTERNAL_SERVER_ERROR),
        }
    }

    fn load(&self, path: &str) -> Option<AssetRecord> {
        if !is_safe_asset_path(path) {
            return None;
        }

        if !self.inner.debug
            && let Ok(cache) = self.inner.cache.read()
            && let Some(record) = cache.get(path)
        {
            return Some(record.clone());
        }

        let contents = self.read_source(path)?;
        let hash = short_sha256(&contents);
        let record = AssetRecord { hash, contents };

        if !self.inner.debug
            && let Ok(mut cache) = self.inner.cache.write()
        {
            cache.insert(path.to_owned(), record.clone());
        }

        Some(record)
    }

    fn read_source(&self, path: &str) -> Option<Bytes> {
        match &self.inner.source {
            AssetSource::Filesystem(dir) => read_public_file(dir, path),
            AssetSource::Embedded { files, fallback_dir } => {
                if self.inner.debug
                    && let Some(dir) = fallback_dir
                    && let Some(bytes) = read_public_file(dir, path)
                {
                    return Some(bytes);
                }
                files.get(path).map(Bytes::from_static)
            }
        }
    }
}

fn read_public_file(root: &Path, path: &str) -> Option<Bytes> {
    let dir = Dir::open_ambient_dir(root, ambient_authority()).ok()?;
    // The deployment owns the asset directory. Use a capability-relative open so
    // even a link inside that directory cannot redirect reads outside it.
    if !dir.metadata(path).ok()?.is_file() {
        return None;
    }
    let mut file = dir.open(path).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(Bytes::from(bytes))
}

fn content_type_for(path: &str) -> &'static str {
    if path.ends_with(".wasm") {
        "application/wasm"
    } else if path.ends_with(".js") || path.ends_with(".mjs") {
        "text/javascript; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".map") {
        "application/json; charset=utf-8"
    } else {
        mime_guess::from_path(path)
            .first_raw()
            .unwrap_or("application/octet-stream")
    }
}

fn short_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(16);
    for byte in &digest[..8] {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_asset_paths() {
        for bad in [
            "",
            "../secret.txt",
            "pkg/../secret.txt",
            ".env",
            "sub/.hidden",
            "a\\b.js",
            "C:foo.js",
            "a//b.js",
            "bad\0name.js",
        ] {
            assert!(!is_safe_asset_path(bad), "expected `{bad}` to be rejected");
        }
        for good in ["app.js", "app.wasm", "chunks/split.wasm", "app.css"] {
            assert!(is_safe_asset_path(good), "expected `{good}` to be accepted");
        }
    }

    #[test]
    fn hashes_and_serves_filesystem_assets() {
        let dir = std::env::temp_dir().join(format!("laravel-leptos-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("app.js"), b"export function hydrate() {}").unwrap();
        std::fs::write(dir.join("app.wasm"), b"\0asm\x01\0\0\0").unwrap();
        std::fs::write(dir.join("app.css"), b"body{margin:0}").unwrap();

        let assets = LeptosAssets::new("/pkg", "app", AssetSource::Filesystem(dir.clone()), false);
        assert!(assets.has_wasm_bundle());
        assert!(assets.js_url().starts_with("/pkg/app.js?v="));
        assert!(assets.wasm_url().starts_with("/pkg/app.wasm?v="));
        assert!(assets.css_url().unwrap().starts_with("/pkg/app.css?v="));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
