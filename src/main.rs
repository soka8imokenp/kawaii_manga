//! Kawaii Manga — manga.kawaii.uz: manga, manhwa, manhua va ranobe bir joyda.
//!
//! Sahifalar serverda (maud) chiziladi, brauzerga tayyor HTML boradi. JS faqat kichik bezaklar uchun (mavzu,
//! karusel, aylantirish tugmalari), u o'chiq bo'lsa ham sahifa to'liq o'qiladi. Statik fayllar build paytida
//! xeshlanib, siqilib binarga joylangan (`build.rs`, `assets.rs`).
//!
//! Sozlama: `KAWAII_MANGA_ENV_FILE` ko'rsatgan fayl (serverda `/etc/kawaii-manga/env`), standart — `.env`.

mod api;
mod assets;
mod auth;
mod cache;
mod config;
mod db;
mod fmt;
mod guard;
mod kinds;
mod lists;
mod news;
mod rich;
mod social;
mod views;

use std::time::Duration;

use anyhow::{Context, Result};
use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use tower_http::compression::CompressionLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use config::Config;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .compact()
        .init();
    let cfg = Config::load()?;
    api::init(&cfg.api_url);
    auth::init(&cfg);
    db::init(cfg.database_url.as_deref()).await;
    if cfg.dev_login {
        tracing::warn!("KAWAII_DEV_LOGIN=1 — /dev/login yoqilgan (faqat kompyuterda sinash uchun!)");
    }
    let listener = tokio::net::TcpListener::bind(&cfg.bind)
        .await
        .with_context(|| format!("{} band yoki noto'g'ri", cfg.bind))?;
    tracing::info!(
        "kawaii-manga {} — http://{}",
        env!("CARGO_PKG_VERSION"),
        cfg.bind
    );
    let guard = guard::Guard::default();
    guard.spawn_janitor();
    axum::serve(
        listener,
        app_with(guard).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    tracing::info!("to'xtatildi");
    Ok(())
}

/// Marshrutlar. Statik fayllar va keshlangan sahifalar oldindan siqilgan — `CompressionLayer` faqat qolganlariga.
pub fn app() -> Router {
    app_with(guard::Guard::default())
}

fn app_with(guard: guard::Guard) -> Router {
    // Oldindan siqilmagan javoblar (404 va keyingi dinamik sahifalar) — so'rov paytida siqiladi
    let dynamic = Router::new()
        .fallback(not_found)
        .layer(CompressionLayer::new().br(true).gzip(true));
    Router::new()
        .route("/health", get(health))
        .route("/robots.txt", get(guard::robots))
        .route("/manifest.webmanifest", get(views::pwa::manifest))
        .route("/a/{*path}", get(assets::serve))
        // Hamma uchun bir xil sahifalar — keshdan, oldindan siqilgan (crate::cache)
        .route("/", get(views::home::handler))
        .route("/manga/{key}", get(views::title::handler))
        .route("/manga/{key}/characters", get(views::title::characters_page))
        .route("/manga/{key}/staff", get(views::title::staff_page))
        .route("/manga/{key}/comments", get(views::title::comments_more).post(views::me::post_comment))
        .route("/manga/{key}/reviews", get(views::title::reviews_more).post(views::me::post_review))
        .route("/manga/{key}/replies/{parent}", get(views::title::replies))
        .route("/catalog", get(views::catalog::handler))
        .route("/catalog/tags", get(views::catalog::tag_search))
        .route("/catalog/peek/{id}", get(views::catalog::peek))
        .route("/random", get(views::catalog::random))
        // Qisqa manzillar: /manhwa → katalogning shu turi
        .route("/{kind}", get(views::catalog::kind_redirect))
        // Foydalanuvchiga xos (keshlanmaydi): kim kirgan, Kawaii ID statistikasi, avatar
        .route("/play/me", get(views::account::me))
        .route("/play/stats", get(views::account::stats))
        .route("/play/img", get(views::account::image))
        .route("/profil", get(views::profile::handler))
        .route("/u/{username}", get(views::profile::public))
        .route("/login", get(views::account::login))
        .route("/logout", get(views::account::logout))
        .route("/auth/callback", get(views::account::callback))
        .route("/dev/login", get(views::account::dev_login_page).post(views::account::dev_login))
        .route("/dev/logout", get(views::account::dev_logout))
        .route("/dev/profil-demo", get(views::profile::demo))
        .route("/dev/notifications", get(views::me::dev_page))
        .route("/dev/notifications/panel", get(views::me::dev_panel))
        .route("/rules", get(views::rules::page))
        .route("/age", post(views::gate::submit))
        .route("/search/quick", get(views::search::quick))
        .route("/me/state", get(views::me::state))
        .route("/me/mark", post(views::me::mark))
        .route("/me/list", post(views::me::list_status))
        .route("/comments/{id}/like", post(|h, p, f| views::me::like(h, "comments", p, f)))
        .route("/reviews/{id}/like", post(|h, p, f| views::me::like(h, "reviews", p, f)))
        .route("/comments/{id}", axum::routing::delete(|h, p| views::me::delete(h, "comments", p)))
        .route("/reviews/{id}", axum::routing::delete(|h, p| views::me::delete(h, "reviews", p)))
        .route("/notifications", get(views::me::page))
        .route("/notifications/panel", get(views::me::panel))
        .route("/notifications/read", post(views::me::read))
        .route("/notifications/clear", post(views::me::clear))
        .route("/notifications/prefs", post(views::me::prefs))
        .merge(dynamic)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(15),
        ))
        // Scraping himoyasi (vositalar, AI crawlerlar, tezlik cheklovi, tuzoq) — har `app()` uchun alohida holat
        .layer(axum::middleware::from_fn_with_state(guard, guard::check))
        .layer(TraceLayer::new_for_http())
}

/// KAWAII_STANDARD §3: har bir servis `GET /health` → 200.
async fn health() -> Response {
    (
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        concat!("ok ", env!("CARGO_PKG_VERSION")),
    )
        .into_response()
}

async fn not_found() -> Response {
    (StatusCode::NOT_FOUND, views::layout::not_found()).into_response()
}

/// `SIGTERM` (systemd) yoki Ctrl+C — ochiq so'rovlar tugagach to'xtaydi.
async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    // SIGTERM faqat unix'da (serverda); Windows'da (lokal ishga tushirish) faqat Ctrl+C
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn get(path: &str, accept: Option<&str>) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut req = Request::builder().uri(path).header(header::USER_AGENT, "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36");
        if let Some(a) = accept {
            req = req.header(header::ACCEPT_ENCODING, a);
        }
        let res = app()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let (parts, body) = res.into_parts();
        (
            parts.status,
            parts.headers,
            body.collect().await.unwrap().to_bytes().to_vec(),
        )
    }

    #[tokio::test]
    async fn health_ok() {
        let (s, _, b) = get("/health", None).await;
        assert_eq!(s, StatusCode::OK);
        assert!(String::from_utf8(b).unwrap().starts_with("ok "));
    }

    #[tokio::test]
    async fn home_renders_all_sections() {
        let (s, h, b) = get("/", None).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h[header::CACHE_CONTROL], "no-cache");
        assert!(
            h[header::CONTENT_SECURITY_POLICY]
                .to_str()
                .unwrap()
                .contains(assets::THEME_SCRIPT_SHA256)
        );
        let html = String::from_utf8(b).unwrap();
        for s in [
            "Mashhur",
            "Eng yuqori baho",
            "Davom etmoqda",
            "Ranobe",
            "Manhwa",
            "Yangiliklar",
            "Sharhlar",
        ] {
            assert!(html.contains(s), "{s} bo'limi yo'q");
        }
        assert!(html.starts_with("<!DOCTYPE html><html lang=\"uz\""));
        assert_eq!(
            html.matches("<h1").count(),
            1,
            "sahifada bitta h1 bo'lishi kerak"
        );
        assert!(
            !html.contains("\" class=\""),
            "bitta elementda ikkita class atributi (maud: .klass va class= birga)"
        );
    }

    #[tokio::test]
    async fn assets_are_immutable_and_precompressed() {
        let css = assets::url("app.css");
        let (s, h, b) = get(css, Some("gzip, br")).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h[header::CONTENT_ENCODING], "br");
        assert!(
            h[header::CACHE_CONTROL]
                .to_str()
                .unwrap()
                .contains("immutable")
        );
        assert!(!b.is_empty());
        let (_, h, _) = get(css, None).await;
        assert!(
            h.get(header::CONTENT_ENCODING).is_none(),
            "siqishni bilmaydigan mijozga xom fayl"
        );
        let (s, _, _) = get("/a/app.0000000000.css", None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn home_is_precompressed() {
        let (s, h, b) = get("/", Some("gzip, br")).await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(h[header::CONTENT_ENCODING], "br");
        assert_eq!(h[header::VARY], "Accept-Encoding");
        // Ikonkalar to'plami (Griddy) va haqiqiy ma'lumot bilan — 28 KB gacha
        assert!(b.len() < 28_000, "siqilgan bosh sahifa {} bayt", b.len());
    }

    #[tokio::test]
    async fn unknown_page_is_404() {
        let (s, _, b) = get("/missing-page", None).await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert!(String::from_utf8(b).unwrap().contains("topilmadi"));
    }
}
