//! PWA (`/manifest.webmanifest`): telefonda sayt "ilova" sifatida o'rnatiladi — alohida oynada (brauzer qatorlarisiz),
//! qora fon, Kawaii quyoni belgisi. Ikonkalar — `assets/img/pwa` (Kawaii TV bilan bir xil).

use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::assets;

/// `GET /manifest.webmanifest`
pub async fn manifest() -> Response {
    let icon = |path: &str, size: &str, purpose: &str| json!({ "src": assets::url(path), "sizes": size, "type": "image/png", "purpose": purpose });
    let body = json!({
        "id": "/",
        "name": "Kawaii Manga",
        "short_name": "Kawaii",
        "description": "Oʻzbekcha anime: tomosha qiling, izoh va sharh yozing.",
        "lang": "uz",
        "dir": "ltr",
        "start_url": "/",
        "scope": "/",
        "display": "standalone",
        // Ishga tushish ekrani va tizim panellari — sahifa foniga teng (qora)
        "background_color": "#000000",
        "theme_color": "#000000",
        "categories": ["entertainment"],
        "icons": [
            icon("img/pwa/icon-192.png", "192x192", "any"),
            icon("img/pwa/icon-512.png", "512x512", "any"),
            icon("img/pwa/maskable-512.png", "512x512", "maskable"),
        ],
        // Belgini bosib turganda — tezkor bo'limlar
        "shortcuts": [
            { "name": "Katalog", "url": "/catalog" },
            { "name": "Fandublar", "url": "/fandubs" },
            { "name": "Saqlanganlar", "url": "/saved" },
        ],
    });
    (
        [(header::CONTENT_TYPE, "application/manifest+json"), (header::CACHE_CONTROL, "public, max-age=3600")],
        body.to_string(),
    )
        .into_response()
}
