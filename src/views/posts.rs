//! Fandub postlari (YouTube kanalidagi "Hamjamiyat" kabi): fandub sahifasidagi "Postlar" tabi va bosh sahifadagi
//! "Fandublardan" qatori. Post: matn (sayt muharriri), biriktirilganlar (anime, personaj… — forum qidiruvi),
//! so'rovnoma, layk, izohlar, qadash. Yozadi — fandub rahbari yoki moderatori (kawaii-api a'zolari, Kawaii ID
//! taxallusi bo'yicha) yoki sayt ma'muriyati. Ma'lumot — `crate::posts`.
//!
//! Yo'llar: `GET /fandub/{key}/posts?before=` (keyingi postlar, HTML bo'lak), `GET /fandub/{key}/posts/state?ids=`,
//! `POST /fandub/{key}/posts`, `POST /posts/{id}/like|vote|pin|edit`, `DELETE /posts/{id}`,
//! `GET|POST /posts/{id}/comments`, `DELETE /posts/comments/{id}`, `GET /me/feed` (obunalar, HTML bo'lak).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::icons::icon;
use super::me::{clean, err, html_part};
use super::ui::id_avatar;
use crate::api;
use crate::auth::{self, Auth, Claims};
use crate::fmt::{ago_dt, num};
use crate::forum::Ref;
use crate::posts::{self, Fandub, Post};

// ── Huquq: fandub rahbari/moderatori (kawaii-api), 5 daqiqa kesh ───────────

/// Shu foydalanuvchi shu fandubda post yoza oladimi (rahbar, moderator yoki sayt ma'muriyati).
pub async fn can_manage(fandub: i64, c: &Claims) -> bool {
    static CACHE: Mutex<Option<HashMap<(i64, Uuid), (Instant, bool)>>> = Mutex::new(None);
    if c.adm {
        return true;
    }
    if c.usr.is_empty() {
        return false;
    }
    if let Some((at, v)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&(fandub, c.sub)).copied())
        && at.elapsed() < Duration::from_secs(300)
    {
        return v;
    }
    let key = fandub.to_string();
    let a = api::get();
    let (info, members) = tokio::join!(a.fandub_info(&key), a.fandub_members(&key));
    let mine = |acc: Option<&api::Account>| acc.and_then(|a| a.username.as_deref()).is_some_and(|u| u.eq_ignore_ascii_case(&c.usr));
    let ok = info.is_ok_and(|f| f.leaders.iter().any(|l| mine(l.account.as_ref())))
        || members.data.iter().any(|m| m.active && m.roles.iter().any(|r| r == "leader" || r == "moderator") && mine(m.account.as_ref()));
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert((fandub, c.sub), (Instant::now(), ok));
    ok
}

fn fandub_of(f: &api::FandubInfo) -> Fandub {
    let small = |i: &Option<api::Image>| i.as_ref().and_then(|l| l.small()).map(|v| v.url.clone());
    Fandub { id: f.id, slug: f.slug.clone(), name: f.name.clone(), logo: small(&f.logo), banner: small(&f.banner) }
}

fn fandub_href(f: &Fandub) -> String {
    super::fandub::href(&f.slug, f.id)
}

fn post_href(p: &Post) -> String {
    format!("{}#post-{}", fandub_href(&p.fandub), p.id)
}

fn logo(f: &Fandub, class: &str) -> Markup {
    html! {
        span class={ "ps-logo " (class) } aria-hidden="true" {
            @if let Some(u) = &f.logo { img src=(u) alt="" loading="lazy" decoding="async"; }
            @else { span { (f.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()) } }
        }
    }
}

// ── Ko'rinish ───────────────────────────────────────────────────────────────

/// Biriktirilganlar: bitta anime/manga — keng karta (xira poster foni, poster, nom, "Tomosha qilish"), aks holda —
/// kichik kartalar
fn refs(list: &[Ref]) -> Markup {
    html! {
        @if let [r] = list {
            @if r.kind == "anime" || r.kind == "manga" {
                a.ps-hero href=(r.href) {
                    @if let Some(u) = &r.image { span.ps-hero-bg aria-hidden="true" { img src=(u) alt="" loading="lazy" decoding="async"; } }
                    span.ps-hero-img { @if let Some(u) = &r.image { img src=(u) alt="" loading="lazy" decoding="async"; } }
                    span.ps-hero-t {
                        small { (super::forum::ref_kind(&r.kind).0) }
                        b { (r.name) }
                        @if !r.sub.is_empty() { span { (r.sub) } }
                        span.ps-hero-go { (icon("play", "i-4")) span { @if r.kind == "manga" { "Oʻqish" } @else { "Tomosha qilish" } } }
                    }
                }
            } @else { (ref_grid(list)) }
        } @else if !list.is_empty() { (ref_grid(list)) }
    }
}

fn ref_grid(list: &[Ref]) -> Markup {
    html! {
        div.fm-refs {
            @for r in list {
                @let (label, ic) = super::forum::ref_kind(&r.kind);
                a.fm-ref.(format!("is-{}", r.kind)) href=(r.href) {
                    span.fm-ref-img { @if let Some(u) = &r.image { img src=(u) alt="" loading="lazy" decoding="async"; } @else { (icon(ic, "i-5")) } }
                    span.fm-ref-t { small { (label) } b { (r.name) } @if !r.sub.is_empty() { span { (r.sub) } } }
                }
            }
        }
    }
}

fn poll(p: &Post) -> Markup {
    let total: i32 = p.poll.iter().map(|o| o.votes).sum();
    let top = p.poll.iter().map(|o| o.votes).max().unwrap_or(0);
    html! {
        div.ps-poll data-ppoll=(p.id) {
            ul.fm-opts {
                @for o in &p.poll {
                    @let pc = o.votes as f32 / total.max(1) as f32 * 100.0;
                    li.is-lead[o.votes == top && top > 0] style={ "--w:" (format!("{pc:.1}")) "%" } {
                        button type="button" data-pvote=(o.id) aria-pressed="false" { span { (o.label) } span.mono { (format!("{pc:.0}%")) } }
                    }
                }
            }
            p.ps-note.mono { span data-poll-total { (num(total.max(0) as u64)) } " ovoz" }
        }
    }
}

/// To'liq post (fandub sahifasida): sarlavha, matn, biriktirilganlar, so'rovnoma, amallar, izohlar o'rni
pub fn card(p: &Post) -> Markup {
    let who = p.author.display();
    html! {
        article.ps #{ "post-" (p.id) } data-post=(p.id) data-fandub=(p.fandub.id) data-owner=(p.author.id) {
            header.ps-h {
                (logo(&p.fandub, "is-md"))
                span.ps-h-t {
                    b { (p.fandub.name) }
                    span {
                        @if p.pinned { span.ps-pin { (icon("pin", "i-3_5")) "Qadalgan" } " · " }
                        time datetime=(p.created_at.to_rfc3339()) { (ago_dt(p.created_at)) }
                        @if p.edited { " · tahrirlangan" }
                    }
                }
                div.ps-menu data-pmenu hidden {
                    button.ps-ic type="button" data-ppin title=(if p.pinned { "Qadashni olish" } else { "Qadash" }) aria-label=(if p.pinned { "Qadashni olish" } else { "Qadash" }) aria-pressed=(if p.pinned { "true" } else { "false" }) { (icon("pin", "i-4_5")) }
                    button.ps-ic type="button" data-pedit title="Tahrirlash" aria-label="Tahrirlash" hidden { (icon("note", "i-4_5")) }
                    button.ps-ic.is-danger type="button" data-pdel title="Oʻchirish" aria-label="Oʻchirish" { (icon("x", "i-4_5")) }
                }
            }
            div.ps-body data-pbody { (crate::rich::render(&p.body)) }
            (refs(&p.refs))
            @if !p.poll.is_empty() { (poll(p)) }
            footer.ps-f {
                button.ps-act type="button" data-plike aria-pressed="false" aria-label="Yoqdi" { (icon("heart", "i-4_5")) span.mono { (p.likes) } }
                button.ps-act type="button" data-pcomments aria-expanded="false" { (icon("comment", "i-4_5")) span.mono { (p.comments) } }
                button.ps-act type="button" data-share data-share-url=(post_href(p)) aria-label="Ulashish" { (icon("share", "i-4_5")) }
                span.ps-by { (id_avatar(p.author.avatar.as_deref(), p.author.frame.as_deref(), p.author.frame_wide, who, "idav-xs")) (who) }
            }
            div.ps-cm data-pcm hidden {}
        }
    }
}

/// Ixcham karta (bosh sahifa qatori). Tepada — rasmli joy: biriktirilgan anime bo'lsa uning posteri (xira fon +
/// aniq poster va nomi), so'rovnomada — variantlar chiziqlari, aks holda — fandub banneri (yoki xira logosi).
/// Ostida — logo, fandub, vaqt, matn qisqasi, layk/izoh.
pub fn mini(p: &Post) -> Markup {
    let anime = p.refs.iter().find(|r| (r.kind == "anime" || r.kind == "manga") && r.image.is_some());
    let kind = if anime.is_some() {
        super::forum::ref_kind(&anime.map_or(String::new(), |r| r.kind.clone())).0
    } else if !p.poll.is_empty() {
        "Soʻrovnoma"
    } else if p.pinned {
        "Eʼlon"
    } else {
        "Post"
    };
    let total: i32 = p.poll.iter().map(|o| o.votes).sum();
    html! {
        a.ps-mini href=(post_href(p)) {
            span.ps-mini-art {
                @if let Some(r) = anime {
                    @let u = r.image.as_deref().unwrap_or_default();
                    span.ps-mini-bg aria-hidden="true" { img src=(u) alt="" loading="lazy" decoding="async"; }
                    span.ps-mini-anime { b { (r.name) } @if !r.sub.is_empty() { small { (r.sub) } } }
                    span.ps-mini-poster { img src=(u) alt="" loading="lazy" decoding="async"; }
                } @else if !p.poll.is_empty() {
                    span.ps-mini-poll {
                        @for o in p.poll.iter().take(3) {
                            @let pc = o.votes as f32 / total.max(1) as f32 * 100.0;
                            span style={ "--w:" (format!("{pc:.1}")) "%" } { span { (o.label) } b.mono { (format!("{pc:.0}%")) } }
                        }
                    }
                } @else if let Some(u) = p.fandub.banner.as_ref() {
                    span.ps-mini-bg.is-banner aria-hidden="true" { img src=(u) alt="" loading="lazy" decoding="async"; }
                } @else if let Some(u) = p.fandub.logo.as_ref() {
                    span.ps-mini-bg aria-hidden="true" { img src=(u) alt="" loading="lazy" decoding="async"; }
                }
                span.ps-mini-kind { (kind) }
            }
            span.ps-mini-h {
                (logo(&p.fandub, "is-md"))
                span { b { (p.fandub.name) } time datetime=(p.created_at.to_rfc3339()) { (ago_dt(p.created_at)) } }
            }
            span.ps-mini-t { (crate::rich::excerpt(&p.body, 200)) }
            span.ps-mini-f {
                span.mono { (icon("heart", "i-3_5")) (p.likes) }
                span.mono { (icon("comment", "i-3_5")) (p.comments) }
                span.ps-mini-go { "Ochish" (icon("chevron-right", "i-4")) }
            }
        }
    }
}

/// Bosh sahifadagi qator (ichi — `mini` kartalar)
pub fn shelf(list: &[Post]) -> Markup {
    html! { @for p in list { (mini(p)) } }
}

/// Keyingi postlar uchun belgi (ko'ringanda `app.js` olib keladi)
fn more(f: &Fandub, list: &[Post]) -> Markup {
    html! {
        @if list.len() as i64 >= posts::PAGE {
            @if let Some(last) = list.iter().filter(|p| !p.pinned).map(|p| p.id).min() {
                div.ps-more data-pmore={ "/fandub/" (f.id) "/posts?before=" (last) } { span.pg-spin aria-hidden="true" {} "Yuklanmoqda" }
            }
        }
    }
}

/// Fandub sahifasidagi "Postlar" tabi: yozish formasi (faqat boshqaruvchiga, `app.js` ochadi), postlar, keyingilari
pub fn tab(f: &api::FandubInfo, list: &[Post], total: i64, recent: &[api::Voice]) -> Markup {
    let fd = fandub_of(f);
    html! {
        div.ps-layout {
        div.ps-wrap data-posts=(f.id) {
            form.ps-new data-pcompose action={ "/fandub/" (f.id) "/posts" } hidden {
                div.ps-new-h { (logo(&fd, "is-md")) span { b { (fd.name) } span { "nomidan post" } } }
                (super::ui::editor("body", "Muxlislaringizga nima demoqchisiz? Yangi epizod, reja, savol…", 5000, html! {}))
                details.ps-new-x data-picker {
                    summary { (icon("plus", "i-4")) "Anime, personaj yoki fandub biriktirish" }
                    (super::forum::picker(&[]))
                }
                details.ps-new-x {
                    summary { (icon("hash", "i-4")) "Soʻrovnoma" }
                    div.fm-opts-in {
                        @for i in 1..=4 { input.fm-input type="text" name={ "option" (i) } maxlength="80" placeholder={ (i) "-variant" } aria-label={ (i) "-variant" }; }
                    }
                    p.fm-hint { "Kamida 2 ta variant — boʻsh qolsa soʻrovnoma qoʻshilmaydi." }
                }
                div.ps-new-f {
                    span.ps-note { "Qoʻngʻiroqchani yoqqan muxlislarga bildirishnoma boradi" }
                    button.btn-watch type="submit" { (icon("send", "i-4_5")) span { "Eʼlon qilish" } }
                }
            }
            @if list.is_empty() {
                (super::ui::empty_state("t-dubbing", "Hali post yoʻq", "Fandub yangiliklari, epizod eʼlonlari va soʻrovnomalar shu yerda chiqadi"))
            }
            div.ps-list data-plist { @for p in list { (card(p)) } (more(&fd, list)) }
            @if total > 0 { span.sr-only { (total) " ta post" } }
        }
        // Yonida — fandubning so'nggi ovozlashtirgan epizodlari (postlar bilan birga "nima yangi")
        @if !recent.is_empty() {
            aside.ps-side {
                div.side-card {
                    h2.side-h { "Soʻnggi epizodlar" }
                    div.ps-eps {
                        @for v in recent {
                            a.ps-ep href={ (super::layout::anime_href(v.title.id)) "/episode/" (super::anime::episode_label(v.episode.number)) } {
                                span.ps-ep-img { @if let Some(i) = v.title.poster.as_ref().and_then(|p| p.small()).filter(|_| !super::gate::sensitive_card(&v.title)) { img src=(i.url) alt="" loading="lazy" decoding="async"; } }
                                span.ps-ep-t { b { (v.title.title) } span.mono { (super::anime::episode_label(v.episode.number)) "-epizod · " (crate::fmt::ago(&v.created_at)) } }
                            }
                        }
                    }
                }
            }
        }
        }
    }
}

// ── Yo'llar ─────────────────────────────────────────────────────────────────

macro_rules! writer {
    ($h:expr) => {
        match super::me::writer(&$h).await {
            Ok(x) => x,
            Err(r) => return r,
        }
    };
}

async fn fandub_by_key(key: &str) -> Option<api::FandubInfo> {
    let key: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    tokio::time::timeout(Duration::from_secs(4), api::get().fandub_info(&key)).await.ok()?.ok()
}

#[derive(Deserialize)]
pub struct MoreQuery {
    before: Option<i64>,
}

/// `GET /fandub/{key}/posts?before=` — keyingi postlar (HTML bo'lak)
pub async fn more_posts(Path(key): Path<String>, Query(q): Query<MoreQuery>) -> Response {
    let (Some(db), Ok(id)) = (crate::db::get(), key.parse::<i64>()) else {
        return html_part(html! {});
    };
    let list = posts::for_fandub(db, id, q.before).await;
    let f = list.first().map(|p| p.fandub.clone()).unwrap_or(Fandub { id, slug: String::new(), name: String::new(), logo: None, banner: None });
    html_part(html! { @for p in &list { (card(p)) } (more(&f, &list)) })
}

#[derive(Deserialize)]
pub struct StateQuery {
    ids: Option<String>,
}

/// `GET /fandub/{key}/posts/state?ids=` — yozish huquqi, yoqtirilganlar, ovozlar
pub async fn state(headers: HeaderMap, Path(key): Path<String>, Query(q): Query<StateQuery>) -> Response {
    let (Auth::In(s), Some(db), Ok(fid)) = (auth::auth(&headers), crate::db::get(), key.parse::<i64>()) else {
        return Json(json!({ "me": null })).into_response();
    };
    let ids: Vec<i64> = q.ids.as_deref().unwrap_or("").split(',').filter_map(|x| x.parse().ok()).take(100).collect();
    let (manage, (liked, votes)) = tokio::join!(can_manage(fid, &s.claims), posts::state(db, s.claims.sub, &ids));
    Json(json!({ "me": { "id": s.claims.sub }, "manage": manage, "liked": liked, "votes": votes })).into_response()
}

#[derive(Deserialize)]
pub struct NewForm {
    body: String,
    refs: Option<String>,
    option1: Option<String>,
    option2: Option<String>,
    option3: Option<String>,
    option4: Option<String>,
}

/// `POST /fandub/{key}/posts` → yangi post (HTML)
pub async fn create(headers: HeaderMap, Path(key): Path<String>, Form(f): Form<NewForm>) -> Response {
    let (s, pool) = writer!(headers);
    let Some(info) = fandub_by_key(&key).await else {
        return err(StatusCode::NOT_FOUND, "Fandub topilmadi");
    };
    if !can_manage(info.id, &s.claims).await {
        return err(StatusCode::FORBIDDEN, "Post faqat fandub rahbari yoki moderatori yozadi");
    }
    let body = match clean(&f.body, 5000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let options: Vec<String> = [f.option1, f.option2, f.option3, f.option4].into_iter().flatten().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
    if options.iter().any(|o| o.chars().count() > 80) {
        return err(StatusCode::BAD_REQUEST, "Variant 80 belgidan oshmasin");
    }
    let options = if options.len() >= 2 { options } else { Vec::new() };
    let mut wanted: Vec<(&str, i64)> = Vec::new();
    for part in f.refs.as_deref().unwrap_or("").split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let Some(x) = part.split_once(':').and_then(|(k, id)| Some((*crate::forum::REF_KINDS.iter().find(|x| **x == k)?, id.parse::<i64>().ok()?))) else {
            return err(StatusCode::BAD_REQUEST, "Biriktirilgan narsa notoʻgʻri");
        };
        if !wanted.contains(&x) {
            wanted.push(x);
        }
    }
    if wanted.len() > crate::forum::MAX_REFS {
        return err(StatusCode::BAD_REQUEST, "Koʻpi bilan 5 ta biriktiring");
    }
    let refs: Vec<Option<Ref>> = futures::future::join_all(wanted.iter().map(|(k, id)| super::forum::lookup(k, *id))).await;
    if refs.iter().any(Option::is_none) {
        return err(StatusCode::BAD_REQUEST, "Biriktirilgan narsa topilmadi — qayta tanlang");
    }
    let refs: Vec<Ref> = refs.into_iter().flatten().collect();
    if posts::too_fast(pool, s.claims.sub, true).await {
        return err(StatusCode::TOO_MANY_REQUESTS, "Juda tez — biroz kuting");
    }
    match posts::create(pool, s.claims.sub, &fandub_of(&info), &body, &refs, &options).await {
        Ok(id) => match posts::by_id(pool, id).await {
            Some(p) => html_part(card(&p)),
            None => err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi"),
        },
        Err(e) => {
            tracing::error!("post: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

/// Post egasi fandubni boshqara oladimi (qadash, o'chirish) — `(fandub, muallif)`
async fn manager(pool: &sqlx::PgPool, id: i64, c: &Claims) -> Result<(Fandub, Uuid), Response> {
    let Some((f, owner)) = posts::owner(pool, id).await else {
        return Err(err(StatusCode::NOT_FOUND, "Topilmadi"));
    };
    if !can_manage(f.id, c).await {
        return Err(err(StatusCode::FORBIDDEN, "Ruxsat yoʻq"));
    }
    Ok((f, owner))
}

fn db_err(e: sqlx::Error) -> Response {
    tracing::error!("post: {e}");
    err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
}

#[derive(Deserialize)]
pub struct OnForm {
    on: Option<String>,
}

/// `POST /posts/{id}/like`
pub async fn like(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<OnForm>) -> Response {
    let (s, pool) = writer!(headers);
    match posts::like(pool, s.claims.sub, id, f.on.as_deref() == Some("1")).await {
        Ok((on, n)) => Json(json!({ "on": on, "count": n })).into_response(),
        Err(e) => db_err(e),
    }
}

#[derive(Deserialize)]
pub struct VoteForm {
    option: i64,
}

/// `POST /posts/{id}/vote`
pub async fn vote(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<VoteForm>) -> Response {
    let (s, pool) = writer!(headers);
    match posts::vote(pool, s.claims.sub, id, f.option).await {
        Ok(Some(c)) => Json(json!({ "counts": c, "mine": f.option })).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "Topilmadi"),
        Err(e) => db_err(e),
    }
}

/// `POST /posts/{id}/pin`
pub async fn pin(headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let (s, pool) = writer!(headers);
    let (f, _) = match manager(pool, id, &s.claims).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    match posts::pin(pool, id, f.id).await {
        Ok(on) => Json(json!({ "pinned": on })).into_response(),
        Err(e) => db_err(e),
    }
}

#[derive(Deserialize)]
pub struct BodyForm {
    body: String,
}

/// `POST /posts/{id}/edit` — faqat muallif (va hali boshqaruvchi bo'lsa) → yangi matn (HTML)
pub async fn edit(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<BodyForm>) -> Response {
    let (s, pool) = writer!(headers);
    let (_, owner) = match manager(pool, id, &s.claims).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if owner != s.claims.sub {
        return err(StatusCode::FORBIDDEN, "Faqat muallif tahrirlaydi");
    }
    let body = match clean(&f.body, 5000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    match posts::edit(pool, id, &body).await {
        Ok(()) => html_part(crate::rich::render(&body)),
        Err(e) => db_err(e),
    }
}

/// `DELETE /posts/{id}`
pub async fn delete(headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let (s, pool) = writer!(headers);
    if let Err(r) = manager(pool, id, &s.claims).await {
        return r;
    }
    match posts::delete(pool, id).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => db_err(e),
    }
}

fn comment(c: &posts::Comment) -> Markup {
    let who = c.author.display();
    html! {
        div.ps-c data-pc=(c.id) data-owner=(c.author.id) {
            (id_avatar(c.author.avatar.as_deref(), c.author.frame.as_deref(), c.author.frame_wide, who, "idav-sm"))
            div.ps-c-m {
                div.ps-c-h { b { (who) } time datetime=(c.created_at.to_rfc3339()) { (ago_dt(c.created_at)) } button.ps-c-del type="button" data-pcdel=(c.id) hidden aria-label="Oʻchirish" { (icon("x", "i-3_5")) } }
                div.ps-c-b { (crate::rich::render(&c.body)) }
            }
        }
    }
}

/// `GET /posts/{id}/comments` — izohlar va yozish formasi (HTML bo'lak)
pub async fn comments(Path(id): Path<i64>) -> Response {
    let Some(db) = crate::db::get() else {
        return html_part(html! {});
    };
    let list = posts::comments(db, id).await;
    html_part(html! {
        div.ps-cl data-pclist { @for c in &list { (comment(c)) } }
        @if list.is_empty() { p.ps-note.ps-c-none data-pcnone { "Hali izoh yoʻq — birinchi boʻling" } }
        form.ps-cf data-pcform action={ "/posts/" (id) "/comments" } {
            (super::ui::editor("body", "Izoh yozing", 2000, html! { button.btn-watch type="submit" { (icon("send", "i-4")) span { "Yuborish" } } }))
        }
    })
}

/// `POST /posts/{id}/comments` → yangi izoh (HTML)
pub async fn add_comment(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<BodyForm>) -> Response {
    let (s, pool) = writer!(headers);
    let body = match clean(&f.body, 2000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    if posts::too_fast(pool, s.claims.sub, false).await {
        return err(StatusCode::TOO_MANY_REQUESTS, "Juda tez — biroz kuting");
    }
    match posts::add_comment(pool, s.claims.sub, id, &body).await {
        Ok(Some(cid)) => match posts::comment_by_id(pool, cid).await {
            Some(c) => html_part(comment(&c)),
            None => err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi"),
        },
        Ok(None) => err(StatusCode::NOT_FOUND, "Post topilmadi"),
        Err(e) => db_err(e),
    }
}

/// `DELETE /posts/comments/{id}` — muallif yoki fandub boshqaruvchisi
pub async fn delete_comment(headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let (s, pool) = writer!(headers);
    // Boshqaruvchilik — fandub bo'yicha (bitta izoh uchun bitta tekshiruv)
    let fandub: Option<i64> = sqlx::query_scalar("SELECT p.fandub_id FROM fandub_post_comments c JOIN fandub_posts p ON p.id = c.post_id WHERE c.id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
    let manage = match fandub {
        Some(f) => can_manage(f, &s.claims).await,
        None => false,
    };
    match posts::delete_comment(pool, s.claims.sub, id, |_| manage).await {
        Ok(Some(_)) => Json(json!({ "ok": true })).into_response(),
        Ok(None) => err(StatusCode::NOT_FOUND, "Topilmadi"),
        Err(e) => db_err(e),
    }
}

/// `GET /me/feed` — bosh sahifa: obuna bo'lingan fandublarning so'nggi postlari (HTML bo'lak; obuna yoki post
/// bo'lmasa — bo'sh, sahifadagi umumiy qator qoladi)
pub async fn feed(headers: HeaderMap) -> Response {
    let (Auth::In(s), Some(db)) = (auth::auth(&headers), crate::db::get()) else {
        return html_part(html! {});
    };
    let subs: Vec<i64> = match api::get().user_json("/me/subscriptions", &s.token).await {
        Ok((200, v)) => v.get("data").and_then(|d| d.as_array()).map(|a| a.iter().filter_map(|x| x.get("id").and_then(|i| i.as_i64())).collect()).unwrap_or_default(),
        _ => Vec::new(),
    };
    if subs.is_empty() {
        return html_part(html! {});
    }
    let list = posts::recent(db, Some(&subs), 12).await;
    html_part(shelf(&list))
}
