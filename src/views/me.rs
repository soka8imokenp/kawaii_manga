//! Kirgan foydalanuvchi amallari (sahifalar hamma uchun bir xil keshlanadi — shaxsiy holat shu yo'llar orqali):
//!
//! - `GET  /me/state?t=&c=&s=&f=&cm=&rv=` — kim kirgan, o'qilmagan bildirishnomalar va sahifadagi narsalarning holati
//!   (saqlangan, sevimli, obuna, qo'ng'iroqcha, yoqtirilgan izoh/sharh). JSON.
//! - `POST /me/mark` — saqlash / sevimli / qo'ng'iroqcha (`mark`, `id`, `on`).
//! - `POST /fandub/{key}/subscribe` — obuna (kawaii-api'da; bekor qilinsa qo'ng'iroqcha ham o'chadi).
//! - `POST /anime/{id}/comments`, `/anime/{id}/reviews` — yozish (javob: HTML bo'lak).
//! - `POST /comments/{id}/like`, `/reviews/{id}/like`, `DELETE /comments/{id}`, `/reviews/{id}`.
//! - `GET  /notifications` (telefonda sahifa), `GET /notifications/panel` (kompyuterda oyna — HTML bo'lak),
//!   `POST /notifications/read`.
//!
//! Yozish so'rovlari faqat shu saytning sahifasidan (`Sec-Fetch-Site: same-origin` va `X-Kawaii: 1`) — boshqa
//! sayt foydalanuvchi cookie'si bilan yubora olmaydi (CSRF).

use axum::Json;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;
use serde_json::json;

use super::icons::icon;
use super::layout::{self, Meta};
use crate::auth::{self, Auth, Session};
use crate::social::{self, Mark, MarkQuery};
use crate::{api, db};

pub(super) fn err(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": { "message": msg } }))).into_response()
}

/// Yozish so'rovi tekshiruvi: shu saytdan, kirgan foydalanuvchi, baza bor.
pub(super) async fn writer(headers: &HeaderMap) -> Result<(Session, &'static sqlx::PgPool), Response> {
    let site = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()).unwrap_or("same-origin");
    let ours = headers.get("x-kawaii").is_some_and(|v| v == "1");
    if !site.eq_ignore_ascii_case("same-origin") || !ours {
        return Err(err(StatusCode::FORBIDDEN, "Ruxsat yoʻq"));
    }
    let s = match auth::auth(headers) {
        Auth::In(s) => s,
        Auth::Expired => return Err(err(StatusCode::UNAUTHORIZED, "Sessiya eskirgan — sahifani yangilang")),
        Auth::Out => return Err(err(StatusCode::UNAUTHORIZED, "Kawaii ID bilan kiring")),
    };
    let Some(pool) = db::get() else {
        return Err(err(StatusCode::SERVICE_UNAVAILABLE, "Vaqtincha ishlamayapti"));
    };
    if let Err(e) = db::touch_account(pool, &s.claims).await {
        tracing::error!("akkaunt yozilmadi: {e}");
        return Err(err(StatusCode::SERVICE_UNAVAILABLE, "Vaqtincha ishlamayapti"));
    }
    Ok((s, pool))
}

fn ids(s: &Option<String>) -> Vec<i64> {
    s.as_deref()
        .unwrap_or("")
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .take(200)
        .collect()
}

#[derive(Deserialize)]
pub struct StateQuery {
    t: Option<String>,
    c: Option<String>,
    s: Option<String>,
    f: Option<String>,
    cm: Option<String>,
    rv: Option<String>,
}

/// `GET /me/state`
pub async fn state(headers: HeaderMap, Query(q): Query<StateQuery>) -> Response {
    let s = match auth::auth(&headers) {
        Auth::In(s) => s,
        Auth::Expired => return Json(json!({ "user": null, "expired": true })).into_response(),
        Auth::Out => return Json(json!({ "user": null })).into_response(),
    };
    let user = json!({ "id": s.claims.sub, "name": s.claims.name, "username": s.claims.usr, "avatar": s.claims.avatar });
    let fandubs = ids(&q.f);
    // Obunalar — kawaii-api'da (botdagi bilan bir xil ro'yxat)
    let subs = async {
        if fandubs.is_empty() {
            return Vec::new();
        }
        match api::get().user_json("/me/subscriptions", &s.token).await {
            Ok((200, v)) => v
                .get("data")
                .and_then(|d| d.as_array())
                .map(|a| a.iter().filter_map(|x| x.get("id").and_then(|i| i.as_i64())).filter(|i| fandubs.contains(i)).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let Some(pool) = db::get() else {
        return Json(json!({ "user": user, "unread": 0, "subscribed": subs.await })).into_response();
    };
    let (titles, chars, studios, comments, reviews) = (ids(&q.t), ids(&q.c), ids(&q.s), ids(&q.cm), ids(&q.rv));
    let mq = MarkQuery { titles: &titles, characters: &chars, studios: &studios, fandubs: &fandubs, comments: &comments, reviews: &reviews };
    let (marks, unread, subscribed, lists) = tokio::join!(
        social::marks(pool, s.claims.sub, &mq),
        social::unread(pool, s.claims.sub),
        subs,
        crate::lists::statuses(pool, s.claims.sub, &titles)
    );
    let marks = marks.unwrap_or_else(|e| {
        tracing::error!("me/state: {e}");
        Default::default()
    });
    Json(json!({ "user": user, "unread": unread, "marks": marks, "subscribed": subscribed, "lists": lists })).into_response()
}

#[derive(Deserialize)]
pub struct MarkForm {
    mark: String,
    id: i64,
    on: Option<String>,
}

/// `POST /me/mark`
pub async fn mark(headers: HeaderMap, Form(f): Form<MarkForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let Some(m) = Mark::parse(&f.mark) else {
        return err(StatusCode::BAD_REQUEST, "Nomaʼlum belgi");
    };
    let on = f.on.as_deref() == Some("1");
    let saved = matches!(m, Mark::Saved);
    match social::set_mark(pool, s.claims.sub, m, f.id, on).await {
        Ok(()) => {
            // "Saqlash" = "Rejada" ro'yxati
            if saved && let Err(e) = crate::lists::sync_saved(pool, s.claims.sub, f.id, on).await {
                tracing::error!("ro'yxat: {e}");
            }
            Json(json!({ "on": on })).into_response()
        }
        Err(e) => {
            tracing::error!("mark: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

#[derive(Deserialize)]
pub struct ListForm {
    id: i64,
    /// Bo'sh — ro'yxatdan olib tashlash
    status: Option<String>,
}

/// `POST /me/list` — anime holati (ko'ryapman, rejada…) yoki ro'yxatdan olib tashlash → `{ status }`
pub async fn list_status(headers: HeaderMap, Form(f): Form<ListForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let status = f.status.as_deref().filter(|v| !v.is_empty());
    if let Some(st) = status
        && crate::lists::status_name(st).is_empty()
    {
        return err(StatusCode::BAD_REQUEST, "Nomaʼlum holat");
    }
    // Ro'yxatda ko'rsatish uchun nusxa (nom, rasm, tur, janrlar) — anime bor-yo'qligi ham shu bilan tekshiriladi
    let info = match status {
        Some(_) => match crate::api::get().title(f.id).await {
            Ok(t) => Some(crate::lists::snapshot(&t.card())),
            Err(_) => return err(StatusCode::NOT_FOUND, "Asar topilmadi"),
        },
        None => None,
    };
    match crate::lists::set_status(pool, s.claims.sub, f.id, status, info).await {
        Ok(()) => Json(json!({ "status": status })).into_response(),
        Err(e) => {
            tracing::error!("ro'yxat: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

#[derive(Deserialize)]
pub struct OnForm {
    on: Option<String>,
}

/// `POST /fandub/{key}/subscribe` — kawaii-api'ga uzatiladi.
pub async fn subscribe(headers: HeaderMap, Path(key): Path<String>, Form(f): Form<OnForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let on = f.on.as_deref() == Some("1");
    let method = if on { reqwest::Method::POST } else { reqwest::Method::DELETE };
    let key: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    match api::get().user_send(method, &format!("/fandubs/{key}/subscribe"), &s.token).await {
        Ok((200..=299, v)) => {
            if !on {
                if let Some(id) = v.get("fandub_id").and_then(|x| x.as_i64()).or_else(|| key.parse().ok()) {
                    let _ = social::set_mark(pool, s.claims.sub, Mark::Bell, id, false).await;
                }
            }
            Json(json!({ "on": on, "subscribers": v.get("subscribers") })).into_response()
        }
        Ok((401, _)) => err(StatusCode::UNAUTHORIZED, "Kawaii ID bilan kiring"),
        Ok((st, _)) => err(StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_GATEWAY), "Obuna boʻlmadi"),
        Err(e) => {
            tracing::error!("obuna: {e}");
            err(StatusCode::BAD_GATEWAY, "Vaqtincha ishlamayapti")
        }
    }
}

#[derive(Deserialize)]
pub struct PostForm {
    body: String,
    parent: Option<i64>,
    episode: Option<i64>,
    spoiler: Option<String>,
    score: Option<i16>,
}

/// Forum muharriri (maqola, javob): kengaytirilgan ro'yxat bo'yicha (`rich::clean_full`). Faqat rasm yoki video
/// bo'lgan post ham bo'sh hisoblanmaydi.
pub(super) fn clean_full(body: &str, max: usize) -> Result<String, Response> {
    let b = crate::rich::clean_full(body.trim());
    let n = crate::rich::text_len(&b);
    if n == 0 && !crate::rich::has_media(&b) {
        return Err(err(StatusCode::BAD_REQUEST, "Matn boʻsh"));
    }
    if n > max || b.len() > max * 6 {
        return Err(err(StatusCode::BAD_REQUEST, "Matn juda uzun"));
    }
    Ok(b)
}

/// Muharrir HTML'i: ruxsat etilgan uslublargacha tozalanadi (`crate::rich`); bo'sh yoki juda uzun bo'lsa — rad.
pub(super) fn clean(body: &str, max: usize) -> Result<String, Response> {
    let b = crate::rich::clean(body.trim());
    let n = crate::rich::text_len(&b);
    if n == 0 {
        return Err(err(StatusCode::BAD_REQUEST, "Matn boʻsh"));
    }
    if n > max || b.len() > max * 4 {
        return Err(err(StatusCode::BAD_REQUEST, "Matn juda uzun"));
    }
    Ok(b)
}

pub(super) fn html_part(m: Markup) -> Response {
    (
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8"), (axum::http::header::CACHE_CONTROL, "no-store")],
        m.into_string(),
    )
        .into_response()
}

/// `POST /anime/{id}/comments` — yangi izoh yoki javob (`parent`); `episode` — epizod sahifasidagi izoh.
pub async fn post_comment(headers: HeaderMap, Path(key): Path<String>, Form(f): Form<PostForm>) -> Response {
    let Some(title) = super::anime::parse_id(&key) else {
        return err(StatusCode::NOT_FOUND, "Topilmadi");
    };
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let body = match clean(&f.body, 4000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    match social::add_comment(pool, s.claims.sub, title, f.episode, f.parent, &body, f.spoiler.is_some()).await {
        Ok(id) => match social::comment_by_id(pool, id).await {
            Some(c) => html_part(super::anime::comment(title, &c, f.parent.is_some())),
            None => err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi"),
        },
        Err(social::WriteError::BadParent) => err(StatusCode::BAD_REQUEST, "Izoh topilmadi"),
        Err(social::WriteError::Db(e)) => {
            tracing::error!("izoh: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

/// `POST /anime/{id}/reviews` — sharh (bor bo'lsa yangilanadi).
pub async fn post_review(headers: HeaderMap, Path(key): Path<String>, Form(f): Form<PostForm>) -> Response {
    let Some(title) = super::anime::parse_id(&key) else {
        return err(StatusCode::NOT_FOUND, "Topilmadi");
    };
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let Some(score) = f.score.filter(|s| (1..=10).contains(s)) else {
        return err(StatusCode::BAD_REQUEST, "Bahoni tanlang (1–10)");
    };
    let body = match clean(&f.body, 8000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    match social::upsert_review(pool, s.claims.sub, title, score, &body, f.spoiler.is_some()).await {
        Ok(id) => match social::review_by_id(pool, id).await {
            Some(r) => html_part(super::anime::review(&r)),
            None => err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi"),
        },
        Err(e) => {
            tracing::error!("sharh: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

/// `POST /comments/{id}/like`, `/reviews/{id}/like`
pub async fn like(headers: HeaderMap, kind: &str, Path(id): Path<i64>, Form(f): Form<OnForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let on = f.on.as_deref() == Some("1");
    let r = match kind {
        "comments" => social::like_comment(pool, s.claims.sub, id, on).await,
        "reviews" => social::like_review(pool, s.claims.sub, id, on).await,
        _ => return err(StatusCode::NOT_FOUND, "Topilmadi"),
    };
    match r {
        Ok((on, n)) => Json(json!({ "on": on, "count": n })).into_response(),
        Err(e) => {
            tracing::error!("like: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

/// `DELETE /comments/{id}`, `/reviews/{id}` — faqat o'ziniki.
pub async fn delete(headers: HeaderMap, kind: &str, Path(id): Path<i64>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let r = match kind {
        "comments" => social::delete_comment(pool, s.claims.sub, id).await,
        "reviews" => social::delete_review(pool, s.claims.sub, id).await,
        _ => return err(StatusCode::NOT_FOUND, "Topilmadi"),
    };
    match r {
        Ok(true) => Json(json!({ "ok": true })).into_response(),
        Ok(false) => err(StatusCode::NOT_FOUND, "Topilmadi"),
        Err(e) => {
            tracing::error!("o'chirish: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Oʻchmadi")
        }
    }
}

// ── Fandub baholari (kawaii-api'da — fandub kartasida reyting ham shu yerdan) ─────

#[derive(Deserialize)]
pub struct FandubReviewForm {
    score: Option<i16>,
    body: String,
}

fn fandub_key(key: &str) -> String {
    key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

/// `POST /fandub/{key}/review` — baho (0–10) va sharh (majburiy) → kawaii-api `PUT /fandubs/{key}/review`.
pub async fn fandub_review(headers: HeaderMap, Path(key): Path<String>, Form(f): Form<FandubReviewForm>) -> Response {
    let (s, _) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let Some(score) = f.score.filter(|s| (0..=10).contains(s)) else {
        return err(StatusCode::BAD_REQUEST, "Bahoni tanlang (0–10)");
    };
    let body = match clean(&f.body, 4000) {
        Ok(b) => b,
        Err(_) => return err(StatusCode::BAD_REQUEST, "Nega aynan shu bahoni berganingizni yozing"),
    };
    let key = fandub_key(&key);
    match api::get().user_send_json(reqwest::Method::PUT, &format!("/fandubs/{key}/review"), &s.token, &json!({ "score": score, "body": body })).await {
        Ok((200..=299, v)) => match serde_json::from_value::<api::FandubReview>(v["review"].clone()) {
            Ok(r) => html_part(super::fandub::review(key.parse().unwrap_or(0), &r)),
            Err(_) => err(StatusCode::BAD_GATEWAY, "Saqlanmadi"),
        },
        Ok((401, _)) => err(StatusCode::UNAUTHORIZED, "Kawaii ID bilan kiring"),
        Ok((st, v)) => err(
            StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_GATEWAY),
            v["error"]["message"].as_str().unwrap_or("Saqlanmadi"),
        ),
        Err(e) => {
            tracing::error!("fandub bahosi: {e}");
            err(StatusCode::BAD_GATEWAY, "Vaqtincha ishlamayapti")
        }
    }
}

/// `DELETE /fandub/{key}/review` — o'z bahosini o'chirish.
pub async fn fandub_review_delete(headers: HeaderMap, Path(key): Path<String>) -> Response {
    let (s, _) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    match api::get().user_send(reqwest::Method::DELETE, &format!("/fandubs/{}/review", fandub_key(&key)), &s.token).await {
        Ok((200..=299, _)) => Json(json!({ "ok": true })).into_response(),
        Ok((st, _)) => err(StatusCode::from_u16(st).unwrap_or(StatusCode::BAD_GATEWAY), "Oʻchmadi"),
        Err(e) => {
            tracing::error!("fandub bahosi: {e}");
            err(StatusCode::BAD_GATEWAY, "Vaqtincha ishlamayapti")
        }
    }
}

// ── Bildirishnomalar ─────────────────────────────────────────────────────────
// Toifalar (`social::NTF_CATS`) tablari va sonlari, holat (o'qilgan/o'qilmagan), tartib, nom bo'yicha filtr,
// sahifalash; "hammasini o'qildi", "hammasini o'chirish" va toifalarni o'chirish sozlamalari.
// Kompyuterda: yuqori paneldagi oyna (`/notifications/panel`) va to'liq sahifa; telefonda — faqat sahifa.

const NTF_PER: i64 = 20;

fn notification(n: &social::Notification) -> Markup {
    let d = &n.data;
    let s = |k: &str| d.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let i = |k: &str| d.get(k).and_then(|v| v.as_i64());
    // (havola, belgi, kimdan/sarlavha, matn, qaysi tayt/joyda, rasm)
    let (href, ic, title, text, place, img) = match n.kind.as_str() {
        "new_chapter" => (
            format!("{}/read/{}", super::anime::href(i("title_id").unwrap_or(0)), s("chapter")),
            "book",
            s("team"),
            format!("{}-bob chiqdi", s("chapter")),
            s("title"),
            s("poster"),
        ),
        "fandub_voice" => {
            let ep = d.get("episode").and_then(|v| v.as_f64()).map(super::anime::episode_label).unwrap_or_default();
            (
                format!("{}/episode/{ep}", super::anime::href(i("title_id").unwrap_or(0))),
                "volume",
                s("fandub"),
                format!("{ep}-epizodga yangi ovoz qoʻshildi"),
                s("title"),
                s("poster"),
            )
        }
        "comment_reply" => (
            match (d.get("news_id").and_then(|v| v.as_str()), i("studio_id")) {
                (Some(news), _) => format!("/news/{news}#comments"),
                (None, Some(st)) => format!("{}#comments", super::studio::href(st)),
                _ => format!("{}#comments", super::anime::href(i("title_id").unwrap_or(0))),
            },
            "comment",
            "Izohingizga javob".to_string(),
            s("excerpt"),
            s("title"),
            s("poster"),
        ),
        "fandub_post" => (
            format!("{}#post-{}", super::fandub::href(&s("slug"), i("fandub_id").unwrap_or(0)), i("post_id").unwrap_or(0)),
            "t-dubbing",
            s("fandub"),
            s("excerpt"),
            String::from("Yangi post"),
            s("logo"),
        ),
        "forum_reply" => (
            format!("/forum/{}?post={}", i("topic_id").unwrap_or(0), i("post_id").unwrap_or(0)),
            "forum",
            s("author"),
            s("excerpt"),
            s("subject"),
            String::new(),
        ),
        _ => ("/".into(), "bell", s("title"), s("text"), String::new(), String::new()),
    };
    html! {
        a.ntf.is-new[!n.read] href=(href) data-ntf-id=(n.id) {
            span.ntf-ic { @if img.is_empty() { (icon(ic, "i-5")) } @else { img src=(img) alt="" loading="lazy" decoding="async"; } }
            span.ntf-body {
                span.ntf-top { b { (title) } time datetime=(n.created_at.to_rfc3339()) { (crate::fmt::ago_dt(n.created_at)) } }
                @if !text.is_empty() { span.ntf-text { (text) } }
                @if !place.is_empty() { span.ntf-place { (place) } }
            }
        }
    }
}

fn notification_list(list: &[social::Notification], filtered: bool) -> Markup {
    html! {
        @if list.is_empty() {
            @if filtered {
                div.ntf-empty { (icon("search", "i-6")) b { "Hech narsa topilmadi" } span.muted { "Boshqa toifa yoki filtrni tanlab koʻring." } }
            } @else {
                div.ntf-empty { (icon("bell", "i-6")) b { "Hozircha bildirishnoma yoʻq" } span.muted { "Asarni roʻyxatga qoʻshing — yangi bob chiqqanda va izohingizga javob yozilganda shu yerda koʻrasiz." } }
            }
        } @else {
            div.ntf-list { @for n in list { (notification(n)) } }
        }
    }
}

#[derive(Deserialize, Default)]
pub struct NtfQuery {
    #[serde(default)]
    cat: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    sort: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    page: String,
}

impl NtfQuery {
    fn filter(&self) -> social::NtfFilter {
        social::NtfFilter {
            cat: if social::NTF_CATS.iter().any(|c| c.0 == self.cat) { self.cat.clone() } else { String::new() },
            state: if matches!(self.state.as_str(), "unread" | "read") { self.state.clone() } else { "all".into() },
            old_first: self.sort == "old",
            q: self.q.chars().take(80).collect(),
        }
    }
    fn page(&self) -> i64 {
        self.page.parse::<i64>().unwrap_or(1).clamp(1, 10_000)
    }
}

/// Filtrni saqlagan holda manzil (standart qiymatlar yozilmaydi)
fn ntf_url(f: &social::NtfFilter, cat: &str, page: i64) -> String {
    let mut q = form_urlencoded::Serializer::new(String::new());
    if !cat.is_empty() { q.append_pair("cat", cat); }
    if f.state != "all" { q.append_pair("state", &f.state); }
    if f.old_first { q.append_pair("sort", "old"); }
    if !f.q.is_empty() { q.append_pair("q", &f.q); }
    if page > 1 { q.append_pair("page", &page.to_string()); }
    let q = q.finish();
    if q.is_empty() { "/notifications".into() } else { format!("/notifications?{q}") }
}

fn count_label(n: i64) -> String {
    if n > 99 { "99+".into() } else { n.to_string() }
}

/// Toifa tablari: sahifada — havolalar (JS joyida almashtiradi), oynada — tugmalar
fn ntf_tabs(counts: &[(&str, i64)], cur: &str, f: Option<&social::NtfFilter>) -> Markup {
    html! {
        nav.ntf-tabs aria-label="Toifalar" {
            @for (key, n) in counts {
                @let name = if key.is_empty() { "Hammasi" } else { social::NTF_CATS.iter().find(|c| c.0 == *key).map_or("", |c| c.1) };
                @if let Some(f) = f {
                    a.ntf-tab href=(ntf_url(f, key, 1)) data-ntf-cat=(key) aria-current=[(cur == *key).then_some("true")] { (name) small.mono { (count_label(*n)) } }
                } @else {
                    button.ntf-tab type="button" data-ntf-cat=(key) aria-pressed=(if cur == *key { "true" } else { "false" }) { (name) @if *n > 0 { small.mono { (count_label(*n)) } } }
                }
            }
        }
    }
}

/// `GET /notifications/panel?cat=` — kompyuterda yuqori paneldagi oyna (HTML bo'lak); tablarda o'qilmaganlar soni
pub async fn panel(headers: HeaderMap, Query(q): Query<NtfQuery>) -> Response {
    let (Auth::In(s), Some(pool)) = (auth::auth(&headers), db::get()) else {
        return html_part(html! {
            div.ntf-pop-h { b { "Bildirishnomalar" } }
            div.ntf-empty.ntf-out {
                span.ntf-empty-ic { (icon("bell", "i-5")) }
                b { "Kawaii ID bilan kiring" }
                span { "Yangi boblar va javoblar haqida shu yerda xabar beramiz" }
                a.ntf-login href="/login" data-login data-no-spa { (icon("user", "i-4")) "Kirish" }
            }
        });
    };
    panel_for(pool, s.claims.sub, &q).await
}

/// `GET /dev/notifications/panel` — faqat `KAWAII_DEV_LOGIN`: oynani localhost'da ko'rish uchun
pub async fn dev_panel(Query(q): Query<NtfQuery>) -> Response {
    let Some(pool) = db::get().filter(|_| auth::dev_login()) else {
        return layout::not_found();
    };
    let who: Option<uuid::Uuid> = sqlx::query_scalar("SELECT account_id FROM notifications GROUP BY 1 ORDER BY count(*) DESC LIMIT 1")
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
    match who {
        Some(a) => panel_for(pool, a, &q).await,
        None => layout::not_found(),
    }
}

async fn panel_for(pool: &sqlx::PgPool, account: uuid::Uuid, q: &NtfQuery) -> Response {
    let f = social::NtfFilter { state: "all".into(), ..q.filter() };
    let unread = social::NtfFilter { state: "unread".into(), ..Default::default() };
    let ((list, _), counts) = tokio::join!(social::ntf_page(pool, account, &f, 1, NTF_PER), social::ntf_counts(pool, account, &unread));
    html_part(html! {
        div.ntf-pop-h {
            b { "Bildirishnomalar" }
            div.ntf-pop-tools {
                a.ntf-tool href="/notifications#settings" title="Sozlamalar" aria-label="Sozlamalar" { (icon("settings", "i-4_5")) }
                button.ntf-tool type="button" data-ntf-read title="Hammasini oʻqildi deb belgilash" aria-label="Hammasini oʻqildi" { (icon("check", "i-4_5")) }
            }
        }
        (ntf_tabs(&counts, &f.cat, None))
        div.ntf-pop-b { (notification_list(&list, !f.cat.is_empty())) }
        a.ntf-pop-all href=(ntf_url(&social::NtfFilter { state: "all".into(), ..Default::default() }, &f.cat, 1)) { "Barcha bildirishnomalar" }
    })
}

/// Sahifa natijalari: tablar (sonlari bilan), ro'yxat va sahifalash — `X-Fragment: 1` da faqat shu qism qaytadi
fn ntf_results(f: &social::NtfFilter, counts: &[(&str, i64)], list: &[social::Notification], total: i64, page: i64) -> (Markup, Markup) {
    let pages = ((total + NTF_PER - 1) / NTF_PER).max(1);
    let filtered = !f.cat.is_empty() || f.state != "all" || !f.q.is_empty();
    let tabs = html! { div #ntf-tabs { (ntf_tabs(counts, &f.cat, Some(f))) } };
    let res = html! {
        div #ntf-res {
            (notification_list(list, filtered))
            @if pages > 1 {
                nav.ntf-pager aria-label="Sahifalar" {
                    @if page > 1 { a.btn-ghost.btn-sq href=(ntf_url(f, &f.cat, page - 1)) data-ntf-page=(page - 1) aria-label="Oldingi" { (icon("chevron-left", "i-5")) } }
                    @else { span.btn-ghost.btn-sq.is-off aria-hidden="true" { (icon("chevron-left", "i-5")) } }
                    label.ntf-pg {
                        span.sr-only { "Sahifa" }
                        select data-ntf-pages {
                            @for p in 1..=pages.min(500) { option value=(p) selected[p == page] { (p) } }
                        }
                        span.mono { "/ " (pages) }
                    }
                    @if page < pages { a.btn-ghost.btn-sq href=(ntf_url(f, &f.cat, page + 1)) data-ntf-page=(page + 1) aria-label="Keyingi" { (icon("chevron-right", "i-5")) } }
                    @else { span.btn-ghost.btn-sq.is-off aria-hidden="true" { (icon("chevron-right", "i-5")) } }
                }
            }
        }
    };
    (tabs, res)
}

/// `GET /notifications` — to'liq sahifa: chapda filtr va tartib, o'ngda toifalar, qidiruv, ro'yxat; telefonda
/// filtr — sarlavhadagi tanlov, qolgan amallar — "…" menyusida.
pub async fn page(headers: HeaderMap, Query(q): Query<NtfQuery>) -> Response {
    let s = match auth::auth(&headers) {
        Auth::In(s) => s,
        Auth::Expired => return axum::response::Redirect::to(&auth::login_url(&format!("{}/notifications", auth::site_url()))).into_response(),
        Auth::Out => return axum::response::Redirect::to("/login?return=/notifications").into_response(),
    };
    ntf_page_for(s.claims.sub, "/notifications", &headers, &q).await
}

/// `GET /dev/notifications` — faqat `KAWAII_DEV_LOGIN`: sahifa ko'rinishini localhost'da tekshirish uchun (eng ko'p
/// bildirishnomasi bor akkaunt nomidan, faqat o'qish; amallar ishlamaydi)
pub async fn dev_page(headers: HeaderMap, Query(q): Query<NtfQuery>) -> Response {
    let Some(pool) = db::get().filter(|_| auth::dev_login()) else {
        return layout::not_found();
    };
    let who: Option<uuid::Uuid> = sqlx::query_scalar("SELECT account_id FROM notifications GROUP BY 1 ORDER BY count(*) DESC LIMIT 1")
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
    match who {
        Some(a) => ntf_page_for(a, "/dev/notifications", &headers, &q).await,
        None => layout::not_found(),
    }
}

async fn ntf_page_for(account: uuid::Uuid, action: &str, headers: &HeaderMap, q: &NtfQuery) -> Response {
    let f = q.filter();
    let page = q.page();
    let ((list, total), counts, mutes) = match db::get() {
        Some(pool) => tokio::join!(social::ntf_page(pool, account, &f, page, NTF_PER), social::ntf_counts(pool, account, &f), social::ntf_mutes(pool, account)),
        None => ((Vec::new(), 0), Vec::new(), Vec::new()),
    };
    let (tabs, res) = ntf_results(&f, &counts, &list, total, page);
    if headers.contains_key("x-fragment") {
        let mut r = html_part(html! { (tabs) (res) });
        r.headers_mut().insert(axum::http::header::VARY, axum::http::HeaderValue::from_static("X-Fragment"));
        return r;
    }
    let states = [("all", "Hammasi"), ("unread", "Oʻqilmagan"), ("read", "Oʻqilgan")];
    let html = layout::render(
        Meta { title: "Bildirishnomalar — Kawaii", description: "Bildirishnomalar", path: "/notifications", crumbs: vec![layout::Crumb::here(String::from("Bildirishnomalar"))] },
        html! {
            form.ntf-page action=(action) method="get" data-ntf-form {
                input type="hidden" name="cat" value=(f.cat);
                input type="hidden" name="page" value="1";
                // Telefon: mbar o'rnida — ortga, sarlavha, holat tanlovi va "…" menyusi
                div.ntf-mtop {
                    a.btn-ghost.btn-sq.ntf-back href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                    h1 { "Bildirishnomalar" }
                    label.ntf-msel { span.sr-only { "Holat" } select data-ntf-state aria-label="Holat" { @for (k, n) in &states { option value=(k) selected[f.state == *k] { (n) } } } }
                    details.ntf-more {
                        summary.btn-ghost.btn-sq aria-label="Amallar" { (icon("dots", "i-5")) }
                        div.ntf-more-m {
                            button type="button" data-ntf-settings { (icon("settings", "i-4")) "Sozlamalar" }
                            button type="button" data-ntf-sort-toggle { (icon("sort", "i-4")) @if f.old_first { "Avval yangilari" } @else { "Avval eskilari" } }
                            button type="button" data-ntf-read { (icon("check", "i-4")) "Hammasini oʻqildi" }
                            button.is-danger type="button" data-ntf-clear { (icon("trash", "i-4")) "Hammasini oʻchirish" }
                        }
                    }
                }
                aside.ntf-side {
                    div.lst-sec {
                        h3.lst-h { "Filtr" }
                        div.lst-radios { @for (k, n) in &states { label.lst-radio { input type="radio" name="state" value=(k) checked[f.state == *k]; span { (n) } } } }
                    }
                    div.lst-sec {
                        h3.lst-h { "Tartib" }
                        div.lst-radios {
                            label.lst-radio { input type="radio" name="sort" value="new" checked[!f.old_first]; span { "Avval yangilari" } }
                            label.lst-radio { input type="radio" name="sort" value="old" checked[f.old_first]; span { "Avval eskilari" } }
                        }
                    }
                    button.ntf-side-set type="button" data-ntf-settings { (icon("settings", "i-4")) "Bildirishnoma sozlamalari" }
                }
                div.ntf-main {
                    div.ntf-head {
                        (tabs)
                        div.ntf-acts {
                            button.btn-ghost.btn-sq type="button" data-ntf-read title="Hammasini oʻqildi deb belgilash" aria-label="Hammasini oʻqildi" { (icon("check", "i-5")) }
                            button.btn-ghost.btn-sq.ntf-del type="button" data-ntf-clear title="Hammasini oʻchirish" aria-label="Hammasini oʻchirish" { (icon("trash", "i-5")) }
                        }
                    }
                    label.fm-search.ntf-q { (icon("search", "i-4_5")) input type="search" name="q" value=(f.q) placeholder="Nomi boʻyicha filtr" aria-label="Nomi boʻyicha filtr" autocomplete="off"; }
                    (res)
                }
                // Sozlamalar: qaysi toifalar ko'rinadi
                dialog.ntf-set data-ntf-dlg-set {
                    div.ntf-set-h { b { "Bildirishnoma sozlamalari" } button.btn-ghost.btn-sq type="button" data-ntf-set-close aria-label="Yopish" { (icon("x", "i-5")) } }
                    p.muted { "Oʻchirilgan toifa roʻyxatda va hisoblagichda koʻrinmaydi. Qayta yoqsangiz, xabarlar yana chiqadi." }
                    div.ntf-set-list {
                        @for (key, name, _) in social::NTF_CATS {
                            label.ntf-switch { span { (name) } input type="checkbox" value=(key) data-ntf-cat-on checked[!mutes.iter().any(|m| m == key)]; i {} }
                        }
                    }
                    div.ntf-set-f { button.btn-watch type="button" data-ntf-set-save { "Saqlash" } }
                }
            }
        },
    );
    let mut r = axum::response::Html(html).into_response();
    r.headers_mut().insert(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("private, no-store"));
    r
}

#[derive(Deserialize, Default)]
pub struct NtfReadForm {
    /// Vergul bilan ajratilgan id'lar; bo'sh bo'lsa — hammasi
    #[serde(default)]
    ids: String,
}

/// `POST /notifications/read` — hammasini yoki `ids` dagilarini o'qildi deb belgilash
pub async fn read(headers: HeaderMap, Form(f): Form<NtfReadForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let ids: Vec<i64> = f.ids.split(',').filter_map(|x| x.trim().parse().ok()).take(200).collect();
    let r = if ids.is_empty() { social::mark_read(pool, s.claims.sub).await } else { social::mark_read_ids(pool, s.claims.sub, &ids).await };
    match r {
        Ok(()) => Json(json!({ "ok": true, "unread": social::unread(pool, s.claims.sub).await })).into_response(),
        Err(e) => {
            tracing::error!("o'qildi: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

/// `POST /notifications/clear` — hammasini o'chirish
pub async fn clear(headers: HeaderMap) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    match social::clear_notifications(pool, s.claims.sub).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => {
            tracing::error!("bildirishnomalar o'chirilmadi: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Oʻchirilmadi")
        }
    }
}

#[derive(Deserialize, Default)]
pub struct NtfPrefsForm {
    /// O'chirilgan toifalar, vergul bilan
    #[serde(default)]
    muted: String,
}

/// `POST /notifications/prefs` — o'chirilgan toifalarni saqlash
pub async fn prefs(headers: HeaderMap, Form(f): Form<NtfPrefsForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let cats: Vec<String> = f.muted.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    match social::set_ntf_mutes(pool, s.claims.sub, &cats).await {
        Ok(()) => Json(json!({ "ok": true, "unread": social::unread(pool, s.claims.sub).await })).into_response(),
        Err(e) => {
            tracing::error!("bildirishnoma sozlamalari: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

// ── Tomosha tarixi ───────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ProgressForm {
    episode: i64,
    title: i64,
    pos: i32,
    dur: i32,
    anime: Option<String>,
    name: Option<String>,
    img: Option<String>,
    href: Option<String>,
}

/// `POST /me/progress` — pleyer har ~30 s va pauzada yuboradi (kirgan bo'lsa).
pub async fn progress(headers: HeaderMap, Form(f): Form<ProgressForm>) -> Response {
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let cut = |v: Option<String>, n: usize| v.unwrap_or_default().chars().take(n).collect::<String>();
    // Faqat o'z saytimiz va CDN havolalari (boshqa joyga olib boradigan havola saqlanmaydi)
    let href = cut(f.href, 200);
    let img = cut(f.img, 300);
    let p = social::Progress {
        episode_id: f.episode,
        title_id: f.title,
        position: f.pos.max(0),
        duration: f.dur.max(0),
        info: json!({
            "anime": cut(f.anime, 200),
            "title": cut(f.name, 200),
            "img": if img.starts_with("https://") { img } else { String::new() },
            "href": if href.starts_with('/') && !href.starts_with("//") { href } else { String::new() },
        }),
        updated_at: chrono::Utc::now(),
    };
    match social::save_progress(pool, s.claims.sub, &p).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => {
            tracing::error!("tarix: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

/// `GET /me/history` — bosh sahifadagi "O'qish tarixi" (HTML bo'lak; bo'sh bo'lsa — bo'sh javob).
pub async fn history(headers: HeaderMap) -> Response {
    let (Auth::In(s), Some(pool)) = (auth::auth(&headers), db::get()) else {
        return html_part(html! {});
    };
    let list = social::history(pool, s.claims.sub, 16).await;
    if list.is_empty() {
        return html_part(html! {});
    }
    html_part(super::home::history(&list))
}
