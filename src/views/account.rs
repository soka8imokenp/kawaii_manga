//! Foydalanuvchiga xos yo'llar (keshlanmaydi): pleyer uchun `/play/*` (kawaii-api'ga Kawaii ID JWT bilan, sayt orqali —
//! brauzer uchun bir xil origin, CORS kerak emas), `/profil` sahifasi va faqat kompyuterda sinash uchun `/dev/login`.

use axum::Form;
use axum::extract::{Path, Query};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use maud::html;
use serde::Deserialize;
use serde_json::{Value, json};

use super::layout::{self, Crumb, Meta};
use crate::api;
use crate::auth::{self, Auth};

/// JSON javob (axum'da `json` feature yoqilmagan — sayt boshqa joyda JSON qaytarmaydi).
fn json(code: StatusCode, v: &Value) -> Response {
    let mut r = (code, serde_json::to_vec(v).unwrap_or_default()).into_response();
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    r
}

fn private(mut r: Response) -> Response {
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    r
}

/// Kirish kerak: pleyer "Kawaii ID bilan kirish" ko'rsatadi (havolani o'zi joriy sahifa bilan quradi).
fn need_login(expired: bool) -> Response {
    private(json(StatusCode::UNAUTHORIZED, &json!({ "error": if expired { "expired" } else { "login" } })))
}

/// `GET /play/me` — kim kirgan (avatar, Kawaii Pass). `401` — kirilmagan.
pub async fn me(headers: HeaderMap) -> Response {
    match auth::auth(&headers) {
        Auth::In(s) => {
            let c = &s.claims;
            private(json(
                StatusCode::OK,
                &json!({
                    "name": c.name, "usr": c.usr, "avatar": c.avatar, "lvl": c.lvl, "rank": c.rank,
                    "pass": c.has_pass(), "pass_until": c.kp.filter(|_| c.has_pass()),
                    "frame": (!c.frm.is_empty()).then_some(&c.frm), "frame_wide": c.fw,
                }),
            ))
        }
        Auth::Expired => need_login(true),
        Auth::Out => need_login(false),
    }
}

/// `GET /play/stats` — menyudagi hisob: KC, KS, LEVEL va XP, mavsum rangi va reytingdagi o'rni (Kawaii ID
/// `GET /api/v1/me`, foydalanuvchining o'z cookie'si bilan). `401` — kirilmagan, `502` — Kawaii ID javob bermadi.
pub async fn stats(headers: HeaderMap) -> Response {
    let s = match auth::auth(&headers) {
        Auth::In(s) => s,
        Auth::Expired => return need_login(true),
        Auth::Out => return need_login(false),
    };
    let Some(me) = auth::id_me(&s.token).await else {
        return private(json(StatusCode::BAD_GATEWAY, &json!({ "error": "id" })));
    };
    let p = &me["profile"];
    let r = &p["rank"];
    // Rang — foydalanuvchi id.kawaii.uz'da ko'rsatishga tanlagani (`display_rank`, masalan PATROL), belgisi — shu
    // rangniki (Kawaii ID'dagi kabi `img/rank/<rang>.webp`; `image_url` — mavsum rangining ramkasi, u emas)
    let text = |k: &str| r[k].as_str().filter(|v| !v.is_empty());
    let label = text("display_label").or(text("label")).unwrap_or(&s.claims.rank);
    let key = text("display_rank").or(text("rank")).unwrap_or(&s.claims.rank).to_ascii_lowercase();
    let local = format!("img/rank/{key}.webp");
    let img = crate::assets::ASSETS
        .iter()
        .find(|a| a.name == local)
        .map(|a| a.url.to_string())
        .or_else(|| (!key.is_empty()).then(|| format!("{}/static/img/ranks/{key}.webp", auth::id_url())));
    private(json(
        StatusCode::OK,
        &json!({
            "kc": p["kc"].as_i64().unwrap_or(0),
            "ks": p["ks"].as_i64().unwrap_or(0),
            "level": p["level"].as_i64().unwrap_or(i64::from(s.claims.lvl)),
            "xp": p["xp_into_level"].as_i64().unwrap_or(0),
            "xp_need": p["xp_needed"].as_i64().unwrap_or(0),
            "xp_total": p["xp_total"].as_i64().unwrap_or(0),
            "rank": label,
            "season_rank": text("label"),
            "rank_img": img,
            "pos": me["season"]["pos"].as_i64(),
            "season_xp": r["season_xp"].as_i64().unwrap_or(0),
            "next_rank": r["next_label"].as_str(),
            "next_xp": r["next_xp"].as_i64(),
        }),
    ))
}

/// API qaytargan imzolangan havolalarni (`…/v1/stream/<token>/…`) sayt orqali o'tadiganiga almashtiradi.
fn via_site(v: &mut Value) {
    let prefix = format!("{}/stream/", api::get().base());
    for k in ["manifest", "thumbnails"] {
        if let Some(Value::String(u)) = v.get_mut(k)
            && let Some(rest) = u.strip_prefix(&prefix)
        {
            *u = format!("/play/stream/{rest}");
        }
    }
}

/// `GET /play/{episode|trailer}/{id}` — video havolasi (kawaii-api `…/playback`, foydalanuvchi JWT bilan).
#[derive(Deserialize)]
pub struct PlaybackQuery {
    native: Option<u8>,
}

pub async fn playback(headers: HeaderMap, Path((kind, id)): Path<(String, i64)>, Query(pq): Query<PlaybackQuery>) -> Response {
    let path = match kind.as_str() {
        // `native=1` — brauzerning o'z HLS'i (MSE'siz Safari): AES kaliti niqobsiz (pleyer ochib bera olmaydi)
        "episode" if pq.native == Some(1) => format!("/episodes/{id}/playback?native=1"),
        "episode" => format!("/episodes/{id}/playback"),
        "trailer" => format!("/trailers/{id}/playback"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let s = match auth::auth(&headers) {
        Auth::In(s) => s,
        Auth::Expired => return need_login(true),
        Auth::Out => return need_login(false),
    };
    match api::get().user_json(&path, &s.token).await {
        Ok((200, mut v)) => {
            via_site(&mut v);
            // Eski API `pass`/`max_height` bermaydi — sayt JWT'dan biladi (pleyer: Pass bo'lsa 1080p, aks holda qulf)
            if let Some(o) = v.as_object_mut()
                && !o.contains_key("pass")
            {
                let pass = s.claims.has_pass();
                o.insert("pass".into(), json!(pass));
                o.insert("max_height".into(), json!((!pass).then_some(360)));
            }
            private(json(StatusCode::OK, &v))
        }
        Ok((401, _)) => need_login(true),
        Ok((code, v)) => private(json(StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY), &v)),
        Err(e) => {
            tracing::warn!("playback {kind}/{id}: kawaii-api: {}", match e {
                api::Error::Unavailable(m) => m,
                api::Error::NotFound => "404".into(),
            });
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

#[derive(Deserialize)]
pub struct ImgQuery {
    u: String,
}

/// `GET /play/img?u=<havola>` — profil urg'u rangini hisoblash uchun rasm (CDN CORS bermaydi, canvas o'qiy olmaydi).
/// Faqat Kawaii CDN va Kawaii ID rasmlari, ≤ 8 MB — boshqa manzilga so'rov yasab bo'lmaydi.
pub async fn image(Query(q): Query<ImgQuery>) -> Response {
    let allowed = ["https://cdn.kawaii.uz/".to_string(), format!("{}/", auth::id_url())];
    if !allowed.iter().any(|p| q.u.starts_with(p.as_str())) || q.u.contains("..") || q.u.len() > 1024 {
        return StatusCode::NOT_FOUND.into_response();
    }
    static HTTP: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let http = HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .expect("reqwest")
    });
    let Ok(res) = http.get(&q.u).send().await else { return StatusCode::BAD_GATEWAY.into_response() };
    let ctype = res.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if !res.status().is_success() || !ctype.starts_with("image/") || res.content_length().is_some_and(|n| n > 8 << 20) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(body) = res.bytes().await else { return StatusCode::BAD_GATEWAY.into_response() };
    if body.len() > 8 << 20 {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mut r = body.to_vec().into_response();
    let h = r.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&ctype) {
        h.insert(header::CONTENT_TYPE, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=86400"));
    r
}

fn safe(s: &str, extra: &str) -> bool {
    !s.is_empty() && s.len() < 2048 && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

/// `GET /play/stream/{token}/{*path}` — HLS playlist va lavhalar VTT'si (segmentlar to'g'ridan-to'g'ri R2'dan).
pub async fn stream(headers: HeaderMap, Path((token, path)): Path<(String, String)>) -> Response {
    // Faqat token (base64url + '.') va xavfsiz nisbiy yo'l — boshqa manzilga so'rov yasab bo'lmaydi
    if !safe(&token, "-_.") || !safe(&path, "-_./") || path.contains("..") || path.starts_with('/') {
        return StatusCode::NOT_FOUND.into_response();
    }
    // Playlist va kalit faqat shu saytning sahifasidan (pleyer). Video yuklovchi kengaytma o'z fonidan so'rasa
    // brauzer `Sec-Fetch-Site: none`/`cross-site` yuboradi — rad etiladi. Sarlavha yo'q (juda eski brauzer) — ruxsat.
    if !same_origin(&headers) {
        return private((StatusCode::FORBIDDEN, "Video faqat Kawaii pleyerida").into_response());
    }
    match api::get().stream(&token, &path).await {
        Ok((code, ctype, body)) => {
            let mut r = (StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY), body).into_response();
            let h = r.headers_mut();
            if let Ok(v) = HeaderValue::from_str(&ctype) {
                h.insert(header::CONTENT_TYPE, v);
            }
            // AES-128 kaliti brauzer keshida qolmasin (API ham `no-store` beradi); playlist'lar — 60 s
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static(if path == "enc.key" { "private, no-store" } else { "private, max-age=60" }));
            r
        }
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}

/// So'rov shu saytning sahifasidanmi (`Sec-Fetch-Site: same-origin`); sarlavha bo'lmasa — ha (eski brauzerlar).
fn same_origin(headers: &HeaderMap) -> bool {
    match headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) {
        Some(v) => v.eq_ignore_ascii_case("same-origin"),
        None => true,
    }
}

fn site() -> &'static str {
    auth::site_url()
}

#[derive(Deserialize)]
pub struct LoginQuery {
    #[serde(rename = "return")]
    ret: Option<String>,
}

/// `GET /login?return=/anime/1` — Kawaii ID'da kirish yoki ro'yxatdan o'tish (Telegram orqali, parolsiz) va shu
/// sahifaga qaytish. `return` bo'lmasa — `Referer` (sahifalar umumiy keshlanadi, havola hamma uchun bir xil `/login`).
/// Faqat shu saytning yo'li qabul qilinadi (boshqa saytga yo'naltirib bo'lmaydi). Kirgan bo'lsa — darhol qaytadi.
pub async fn login(headers: HeaderMap, Query(q): Query<LoginQuery>) -> Response {
    let referer = headers.get(header::REFERER).and_then(|v| v.to_str().ok());
    // `return` — yo'l yoki shu saytning to'liq manzili (pleyer `location.href` beradi)
    let path = q
        .ret
        .as_deref()
        .and_then(|r| local_only(r).or_else(|| referer_path(r)))
        .or_else(|| referer.and_then(referer_path))
        .unwrap_or_else(|| "/".into());
    let to = match auth::auth(&headers) {
        Auth::In(_) => path,
        _ => login_href(&path),
    };
    private(Redirect::to(&to).into_response())
}

/// Saytning o'z yo'li (`/…`, `//` yoki `\` siz) — boshqa domenga yo'naltirish imkoni yo'q.
fn local_only(p: &str) -> Option<String> {
    (p.starts_with('/') && !p.starts_with("//") && !p.contains('\\') &&!p.starts_with("/login") && p.len() < 1024).then(|| p.to_string())
}

/// `Referer` dan yo'l: faqat shu saytdan (manga.kawaii.uz yoki kompyuterda localhost:8510) kelgan bo'lsa.
fn referer_path(r: &str) -> Option<String> {
    let rest = [auth::site_url(), "https://manga.kawaii.uz", "http://localhost:8510", "http://127.0.0.1:8510"]
        .iter()
        .find_map(|o| r.strip_prefix(o).filter(|rest| rest.is_empty() || rest.starts_with(['/', '?'])))?;
    local_only(if rest.is_empty() { "/" } else { rest })
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    kawaii_code: Option<String>,
    #[serde(rename = "return")]
    ret: Option<String>,
}

/// `GET /auth/callback?kawaii_code=…&return=/…` — Kawaii ID'dan kod bilan qaytish (kod almashish rejimi): kod
/// servis kaliti bilan JWT'ga almashtiriladi va shu saytda `kawaii_id` cookie'si qilib saqlanadi.
pub async fn callback(Query(q): Query<CallbackQuery>) -> Response {
    let path = q.ret.as_deref().and_then(local_only).unwrap_or_else(|| "/".into());
    let Some(code) = q.kawaii_code.filter(|c| !c.is_empty() && c.len() < 200) else {
        return private(Redirect::to(&path).into_response());
    };
    match auth::exchange(&code).await {
        Ok((token, ttl)) if matches!(auth::verify(&token), Auth::In(_)) => {
            let secure = if site().starts_with("https://") { "; Secure" } else { "" };
            let mut r = Redirect::to(&path).into_response();
            if let Ok(v) = HeaderValue::from_str(&format!("{}={token}; Path=/; Max-Age={ttl}; HttpOnly; SameSite=Lax{secure}", auth::COOKIE)) {
                r.headers_mut().insert(header::SET_COOKIE, v);
            }
            private(r)
        }
        Ok(_) => login_failed("Kawaii ID bergan token tekshiruvdan o'tmadi (kalit hali yuklanmagan bo'lishi mumkin)", &path),
        Err(e) => login_failed(&e, &path),
    }
}

fn login_failed(why: &str, path: &str) -> Response {
    let retry = format!("/login?return={}", form_urlencoded::byte_serialize(path.as_bytes()).collect::<String>());
    private(
        (
            StatusCode::BAD_GATEWAY,
            layout::page(
                Meta { title: "Kirish — Kawaii", description: "", path: "/auth/callback", crumbs: vec![Crumb::here("Kirish")] },
                html! {
                    section.pf { div.pf-dev {
                        h1 { "Kirib bo'lmadi" }
                        p { (why) }
                        a.btn-watch href=(retry) data-no-spa { "Qayta urinish" }
                    } }
                },
            ),
        )
            .into_response(),
    )
}

/// `GET /logout` — chiqish: kod almashish / sinov rejimida — shu saytdagi cookie o'chiriladi; serverda — Kawaii ID
/// orqali barcha Kawaii servislaridan.
pub async fn logout() -> Response {
    // Kod almashish rejimi: shu saytdagi cookie va Kawaii ID sessiyasi ham (aks holda keyingi "Kirish" so'ramasdan
    // qayta kiritib yuboradi) — Kawaii ID chiqargach shu saytga qaytaradi
    if let Some(url) = auth::handoff_logout_url(&format!("{}/", site())) {
        let mut r = Redirect::to(&url).into_response();
        r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&format!("{}=; Path=/; Max-Age=0", auth::COOKIE)).expect("cookie"));
        return private(r);
    }
    if auth::dev_login() {
        let mut r = Redirect::to("/").into_response();
        r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&format!("{}=; Path=/; Max-Age=0", auth::COOKIE)).expect("cookie"));
        return private(r);
    }
    private(Redirect::to(&auth::logout_url(&format!("{}/", site()))).into_response())
}

/// Kirish havolasi (sahifadan): serverda — Kawaii ID, kompyuterda — kod almashish (servis kaliti bo'lsa), aks holda
/// `/dev/login` (token qo'lda).
pub fn login_href(path: &str) -> String {
    if let Some(u) = auth::handoff_url(path) {
        u
    } else if auth::dev_login() {
        format!("/dev/login?return={}", form_urlencoded::byte_serialize(path.as_bytes()).collect::<String>())
    } else {
        auth::login_url(&format!("{}{path}", site()))
    }
}

// ── Faqat kompyuterda sinash (`KAWAII_DEV_LOGIN=1`) ────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct DevQuery {
    #[serde(rename = "return")]
    ret: Option<String>,
}

#[derive(Deserialize)]
pub struct DevForm {
    token: String,
    #[serde(rename = "return")]
    ret: Option<String>,
}

/// Faqat shu saytdagi nisbiy yo'l (`/anime/1`) — tashqi manzilga yo'naltirib bo'lmaydi.
fn local_path(r: Option<&str>) -> String {
    let r = r.unwrap_or("/");
    let path = r.strip_prefix("http://localhost:8510").or_else(|| r.strip_prefix("http://127.0.0.1:8510")).unwrap_or(r);
    if path.starts_with('/') && !path.starts_with("//") { path.to_string() } else { "/".into() }
}

pub async fn dev_login_page(Query(q): Query<DevQuery>) -> Response {
    if !auth::dev_login() {
        return layout::not_found();
    }
    let ret = local_path(q.ret.as_deref());
    private(layout::page(
        Meta { title: "Sinov uchun kirish — Kawaii", description: "", path: "/dev/login", crumbs: vec![Crumb::here("Sinov uchun kirish")] },
        html! {
            section.pf {
                div.pf-dev {
                    h1 { "Sinov uchun kirish (localhost)" }
                    p { "Kawaii ID cookie'si faqat " b { ".kawaii.uz" } " domenida ishlaydi, shuning uchun bu yerda token qoʻlda kiritiladi:" }
                    ol {
                        li { a href={ (auth::id_url()) "/login" } target="_blank" rel="noopener" { "id.kawaii.uz" } " da kiring" }
                        li { "Brauzer DevTools → Application → Cookies → " code { "id.kawaii.uz" } " → " code { "kawaii_id" } " qiymatini nusxalang" }
                        li { "Shu yerga qoʻying (token 30 daqiqa amal qiladi)" }
                    }
                    form method="post" action="/dev/login" data-no-spa {
                        input type="hidden" name="return" value=(ret);
                        textarea name="token" rows="4" required placeholder="eyJ…" spellcheck="false" {}
                        button.btn-watch type="submit" { "Kirish" }
                    }
                }
            }
        },
    ))
}

pub async fn dev_login(Form(f): Form<DevForm>) -> Response {
    if !auth::dev_login() {
        return layout::not_found();
    }
    let t = f.token.trim();
    match auth::verify(t) {
        Auth::In(_) => {
            let mut r = Redirect::to(&local_path(f.ret.as_deref())).into_response();
            if let Ok(v) = HeaderValue::from_str(&format!("{}={t}; Path=/; Max-Age=1800; HttpOnly; SameSite=Lax", auth::COOKIE)) {
                r.headers_mut().insert(header::SET_COOKIE, v);
            }
            private(r)
        }
        Auth::Expired => (StatusCode::BAD_REQUEST, "Token muddati o'tgan — yangisini oling").into_response(),
        Auth::Out => (StatusCode::BAD_REQUEST, "Token yaroqsiz (yoki Kawaii ID kaliti hali yuklanmagan)").into_response(),
    }
}

pub async fn dev_logout() -> Response {
    if !auth::dev_login() {
        return layout::not_found();
    }
    let mut r = Redirect::to("/").into_response();
    r.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&format!("{}=; Path=/; Max-Age=0", auth::COOKIE)).expect("cookie"),
    );
    private(r)
}

#[cfg(test)]
mod tests {
    #[test]
    fn stream_only_from_our_pages() {
        use axum::http::{HeaderMap, HeaderValue};
        let h = |v: Option<&str>| {
            let mut m = HeaderMap::new();
            if let Some(v) = v {
                m.insert("sec-fetch-site", HeaderValue::from_str(v).unwrap());
            }
            m
        };
        assert!(super::same_origin(&h(Some("same-origin"))));
        assert!(!super::same_origin(&h(Some("none"))), "kengaytma foni");
        assert!(!super::same_origin(&h(Some("cross-site"))));
        assert!(super::same_origin(&h(None)), "eski brauzer");
    }

    #[test]
    fn login_return_is_local_only() {
        use super::{local_only, referer_path};
        assert_eq!(local_only("/anime/1").as_deref(), Some("/anime/1"));
        assert_eq!(local_only("//evil.com"), None);
        assert_eq!(local_only("https://evil.com"), None);
        assert_eq!(local_only("/\\evil.com"), None);
        assert_eq!(local_only("/login?return=/x"), None);
        assert_eq!(referer_path("https://manga.kawaii.uz/forum/3?x=1").as_deref(), Some("/forum/3?x=1"));
        assert_eq!(referer_path("http://localhost:8510").as_deref(), Some("/"));
        assert_eq!(referer_path("https://manga.kawaii.uz.evil.com/x"), None);
        assert_eq!(referer_path("https://evil.com/anime/1"), None);
    }

    use super::*;

    #[test]
    fn rewrites_stream_links_to_site() {
        api::init("https://api.kawaii.uz/v1");
        let mut v = json!({ "manifest": "https://api.kawaii.uz/v1/stream/abc.def/master.m3u8", "thumbnails": null, "pass": false });
        via_site(&mut v);
        assert_eq!(v["manifest"], "/play/stream/abc.def/master.m3u8");
        assert!(v["thumbnails"].is_null());
    }

    #[test]
    fn stream_path_is_validated() {
        assert!(safe("eyJ2Ijo.abc-_", "-_."));
        assert!(!safe("a b", "-_."));
        assert!(safe("video/1080p/index.m3u8", "-_./"));
        assert!(!safe("x?y", "-_./"));
    }

    #[test]
    fn dev_return_stays_on_site() {
        assert_eq!(local_path(Some("/anime/1")), "/anime/1");
        assert_eq!(local_path(Some("http://localhost:8510/anime/1")), "/anime/1");
        assert_eq!(local_path(Some("https://evil.com")), "/");
        assert_eq!(local_path(Some("//evil.com")), "/");
        assert_eq!(local_path(None), "/");
    }
}
