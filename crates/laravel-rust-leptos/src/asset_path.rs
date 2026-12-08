/// Validates a relative asset path, rejecting empty paths, hidden files, path traversal, and
/// Windows separators or drive letters.
#[must_use]
pub(crate) fn is_safe_asset_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\0')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && !segment.starts_with('.') && !segment.contains(['\\', ':']))
}
