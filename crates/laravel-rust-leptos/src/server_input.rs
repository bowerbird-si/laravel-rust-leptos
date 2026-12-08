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
    if multipart && value.is_none_or(|value| !has_valid_boundary(value)) {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok(())
}

fn has_valid_boundary(value: &str) -> bool {
    let Ok(media) = value.parse::<mime::Mime>() else {
        return false;
    };
    if media.type_() != mime::MULTIPART || media.subtype() != mime::FORM_DATA {
        return false;
    }
    let mut boundaries = media
        .params()
        .filter_map(|(name, value)| (name == mime::BOUNDARY).then_some(value.as_str()));
    let Some(boundary) = boundaries.next() else {
        return false;
    };
    boundaries.next().is_none() && valid_boundary(boundary)
}

fn valid_boundary(boundary: &str) -> bool {
    // RFC 2046 section 5.1.1 uses 1–70 ASCII bchars, with no trailing space.
    (1..=70).contains(&boundary.len())
        && !boundary.ends_with(' ')
        && boundary
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"'()+_,-./:=? ".contains(&b))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipart_boundary_matches_the_mime_grammar() {
        assert!(has_valid_boundary(
            r#"multipart/form-data; boundary="form part 2""#
        ));
        assert!(has_valid_boundary("multipart/form-data; boundary=form-part"));
        assert!(valid_boundary(&"a".repeat(70)));
        assert!(!valid_boundary(&"a".repeat(71)));
        assert!(!valid_boundary("form part "));
        assert!(!valid_boundary("café"));
    }
}
