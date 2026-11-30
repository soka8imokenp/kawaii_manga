//! Statik fayllar: build paytida xeshlangan va siqilgan (`build.rs`). Brauzer brotli yoki gzip qabul qilsa —
//! oldindan siqilgan nusxa beriladi. Nomida xesh bor, shuning uchun 1 yil `immutable` keshlanadi.

use axum::extract::Path;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

pub struct Asset {
    /// Mantiqiy nom: `app.css`, `img/rank/gold.webp`
    pub name: &'static str,
    /// Xeshli URL: `/a/app.3f9c1a2b7e.css`
    pub url: &'static str,
    pub mime: &'static str,
    pub raw: &'static [u8],
    pub br: Option<&'static [u8]>,
    pub gz: Option<&'static [u8]>,
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub async fn serve(Path(path): Path<String>, headers: HeaderMap) -> Response {
    let url = format!("/a/{path}");
    let Some(a) = ASSETS.iter().find(|a| a.url == url) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (body, encoding) = match (crate::cache::negotiate(&headers), a.br, a.gz) {
        (Some("br"), Some(br), _) => (br, Some("br")),
        (Some("br" | "gzip"), _, Some(gz)) => (gz, Some("gzip")),
        _ => (a.raw, None),
    };
    let mut h = HeaderMap::new();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(a.mime));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if a.br.is_some() {
        h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    if let Some(e) = encoding {
        h.insert(header::CONTENT_ENCODING, HeaderValue::from_static(e));
    }
    if a.name.starts_with("fonts/") {
        h.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
    }
    (h, body).into_response()
}
