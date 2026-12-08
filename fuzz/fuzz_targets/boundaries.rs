#![no_main]

#[path = "../../crates/laravel-rust-leptos/src/asset_path.rs"]
mod asset_path;
#[path = "../../crates/laravel-rust-leptos/src/meta_title.rs"]
mod meta_title;
#[path = "../../crates/laravel-rust-leptos/src/server_input.rs"]
mod server_input;

use http::{HeaderMap, HeaderValue, header};
use libfuzzer_sys::fuzz_target;
use std::path::{Component, Path};

fuzz_target!(|input: &str| {
    if asset_path::is_safe_asset_path(input) {
        assert!(
            Path::new(input)
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        );
    }
    let _ = meta_title::encode_metadata_title(input);
    let target = server_input::form_return_target("https://example.test", Some(input));
    if let Ok(target) = target.to_str() {
        assert!(target.starts_with('/') && !target.starts_with("//"));
    }
    if let Ok(value) = HeaderValue::from_str(input) {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONTENT_TYPE, value);
        let _ = server_input::check_media_type(&headers, false);
        let _ = server_input::check_media_type(&headers, true);
    }
});
