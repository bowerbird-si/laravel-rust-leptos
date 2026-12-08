use http::{HeaderMap, HeaderValue, StatusCode, header};
use url::Url;

pub(crate) fn check_media_type(headers: &HeaderMap, multipart: bool) -> Result<(), StatusCode> {
    let mut values = headers.get_all(header::CONTENT_TYPE).iter();
    let value = values
        .next()
        .map(HeaderValue::to_str)
        .transpose()
        .map_err(|_| StatusCode::UNSUPPORTED_MEDIA_TYPE)?;
    if values.next().is_some() {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let is_multipart = value
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("multipart/form-data"));
    if is_multipart != multipart {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    if multipart
        && value
            .and_then(|value| multer::parse_boundary(value).ok())
            .is_none_or(|b| b.is_empty())
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}

pub(crate) fn form_return_target(origin: &str, referer: Option<&str>) -> HeaderValue {
    let target = || {
        let base = Url::parse(origin).ok()?;
        let url = base.join(referer?).ok()?;
        if url.origin() != base.origin() {
            return None;
        }
        let path = url.path();
        if !path.starts_with('/') || path.starts_with("//") {
            return None;
        }
        let target = url
            .query()
            .map_or_else(|| path.to_owned(), |query| format!("{path}?{query}"));
        HeaderValue::from_str(&target).ok()
    };
    target().unwrap_or_else(|| HeaderValue::from_static("/"))
}
