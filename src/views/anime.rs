//! Anime sahifasi (`/anime/{id}`): banner va nom, chapda poster va tugmalar, o'ngda tablar — Asar haqida (tavsif,
//! janrlar, qisqa ma'lumot, teglar), Epizodlar, Treylerlar, Personajlar, Jamoa, Musiqa, Izohlar, Sharhlar. Tab
//! bosilganda kontent shu joyda almashadi. Pastda — bog'liq anime'lar va baholar.
//!
//! Sahifa keshlanadi (`PageCache`, har anime alohida), ma'lumot — `api::Api` keshida. Personajlar va jamoaning
//! keyingi sahifalari HTML bo'lak sifatida (`/anime/{id}/characters?page=2`) JS bilan qo'shiladi.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use axum::extract::{Path, Query};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::gate;
use super::icons::icon;
use super::layout::{self, Meta};
use super::player;
use crate::api::{
    self, Bundle, Card, Character, Episode, Image, Staff, Title,
};
use crate::cache::PageCache;
use crate::social;
use crate::fmt::{date, label, num};
use crate::kinds::Kind;

// ── Marshrutlar ─────────────────────────────────────────────────────────────

/// `4895` yoki `4895-jodugarlar-jangi` → 4895.
pub fn parse_id(key: &str) -> Option<i64> {
    let digits: String = key.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok().filter(|n| *n > 0)
}

/// Har anime uchun alohida sahifa keshi (oldindan siqilgan).
fn page_cache(id: i64) -> Arc<PageCache> {
    static CACHES: OnceLock<Mutex<HashMap<i64, Arc<PageCache>>>> = OnceLock::new();
    let mut m = CACHES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if m.len() > 2000 {
        m.clear();
    }
    m.entry(id)
        .or_insert_with(|| Arc::new(PageCache::new()))
        .clone()
}

pub async fn handler(Path(key): Path<String>, headers: HeaderMap) -> Response {
    let Some(id) = parse_id(&key) else {
        return layout::not_found();
    };
    match api::get().bundle(id).await {
        Ok(b) => {
            // Kattalar uchun anime: ruxsat bo'lmasa sahifa o'rniga ogohlantirish (rasmlar umuman yuborilmaydi)
            let why = gate::reasons(&b.title);
            if !why.is_empty() {
                let acc = gate::access(&headers);
                if acc != gate::Access::Allowed {
                    return gate::page(&b.title, &why, &acc, &href(id));
                }
            }
            let cm = Community::load(id).await;
            if let Some(db) = crate::db::get() {
                // Mashhurlik: sahifa ochilishi (javobni kutmaydi)
                tokio::spawn(crate::social::count_view(db, id));
            }
            page_cache(id).serve(&headers, || render(&b, &cm))
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("anime {id}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

#[derive(Deserialize)]
pub struct PageQuery {
    page: Option<u32>,
}

/// Personajlar / jamoa sahifasi: bir sahifada nechta (kawaii-api sahifasi 24 — ikkitasi birga).
const FULL_PER_PAGE: u32 = 48;

/// `GET /anime/{id}/characters?page=N` — animening hamma personajlari (ovoz aktyorlari bilan).
pub async fn characters_page(Path(key): Path<String>, Query(q): Query<PageQuery>) -> Response {
    people_page(&key, q.page.unwrap_or(1), true).await
}

/// `GET /anime/{id}/staff?page=N` — anime ustida ishlaganlarning hammasi.
pub async fn staff_page(Path(key): Path<String>, Query(q): Query<PageQuery>) -> Response {
    people_page(&key, q.page.unwrap_or(1), false).await
}

async fn people_page(key: &str, page: u32, chars: bool) -> Response {
    let Some(id) = parse_id(key) else { return layout::not_found() };
    let b = match api::get().bundle(id).await {
        Ok(b) => b,
        Err(api::Error::NotFound) => return layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("anime {id}: kawaii-api ishlamayapti: {e}");
            return unavailable();
        }
    };
    if !gate::reasons(&b.title).is_empty() {
        return axum::response::Redirect::to(&href(id)).into_response();
    }
    let a = api::get();
    let per = FULL_PER_PAGE / api::PAGE;
    let total = if chars { b.characters.total() } else { b.staff.total() };
    let pages = (total.div_ceil(u64::from(FULL_PER_PAGE)) as u32).max(1);
    let page = page.clamp(1, pages);
    let first = (page - 1) * per + 1;
    let api_pages: Vec<u32> = (first..first + per).filter(|p| u64::from(*p - 1) * u64::from(api::PAGE) < total).collect();
    let (title, desc, slug) = if chars { ("Personajlar", "Asar qahramonlari", "characters") } else { ("Mualliflar", "Asar ustida ishlaganlar", "staff") };
    let body = if chars {
        let lists = futures::future::join_all(api_pages.iter().map(|p| a.characters(id, *p))).await;
        html! { div.chars.stagger { @for (i, c) in lists.iter().flat_map(|l| l.data.iter()).enumerate() { div.st style={ "--n:" (i.min(11)) } { (character(c)) } } } }
    } else {
        let lists = futures::future::join_all(api_pages.iter().map(|p| a.staff(id, *p))).await;
        html! { div.staff.stagger { @for (i, s) in lists.iter().flat_map(|l| l.data.iter()).enumerate() { div.st style={ "--n:" (i.min(11)) } { (staff(s)) } } } }
    };
    let t = &b.title;
    let base = format!("{}/{slug}", href(id));
    let page_title = format!("{} — {title} — Kawaii", t.title);
    let meta_desc = format!("{} — {}", t.title, title.to_lowercase());
    layout::page(
        Meta {
            title: &page_title,
            description: &meta_desc,
            path: &base,
            crumbs: vec![layout::Crumb::link("Katalog", "/catalog"), layout::Crumb::link(t.title.clone(), href(id)), layout::Crumb::here(title.to_string())],
        },
        html! {
            section.sec {
                div.sec-head {
                    div {
                        h1 { (title) " " span.sec-count { (num(total)) } }
                        p { a href=(href(id)) { (t.title) } " · " (desc) }
                    }
                }
                (body)
                (super::fandub::pager(|p| if p > 1 { format!("{base}?page={p}") } else { base.clone() }, page, pages))
            }
        },
    )
}

fn fragment(body: Markup, next: Option<u32>) -> Response {
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=600"),
    );
    if let Some(n) = next {
        h.insert("x-next-page", HeaderValue::from(n));
    }
    (h, body.into_string()).into_response()
}

pub(super) fn unavailable() -> Response {
    let mut r = layout::page(
        Meta {
            title: "Vaqtincha mavjud emas — Kawaii",
            description: "Maʼlumotlar manbai vaqtincha javob bermayapti.",
            path: "/",
            crumbs: Vec::new(),
        },
        html! {
            section.empty {
                p.empty-code { "503" }
                h1 { "Maʼlumotlar vaqtincha mavjud emas" }
                p { "Bir ozdan keyin sahifani yangilang." }
                a.btn-watch href="/" { (icon("chevron-left", "i-5")) span { "Bosh sahifa" } }
            }
        },
    );
    *r.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
    r
}

// ── Yordamchilar ────────────────────────────────────────────────────────────

pub fn href(id: i64) -> String {
    format!("/manga/{id}")
}

/// Asar havolasi turi bo'yicha: anime — anime.kawaii.uz'da, manga/ranobe — shu saytda.
pub fn kind_href(kind: &str, id: i64) -> String {
    if kind == "anime" { super::layout::anime_href(id) } else { href(id) }
}

pub(super) fn img(i: Option<&api::ImgVariant>, alt: &str, eager: bool) -> Markup {
    match i {
        Some(v) => html! {
            img src=(v.url) alt=(alt) width=(v.width) height=(v.height) decoding="async"
                loading=(if eager { "eager" } else { "lazy" }) fetchpriority=[eager.then_some("high")];
        },
        None => html! {},
    }
}

/// Rasm yo'q bo'lsa — ismning birinchi harfi (rangi ismdan).
pub(super) fn avatar(image: Option<&Image>, name: &str, class: &str) -> Markup {
    let hue = name.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)) % 360;
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    html! {
        span class={ "av " (class) } style={ "--h:" (hue) } {
            @if let Some(v) = image.and_then(|i| i.small()) { (img(Some(v), "", false)) } @else { span aria-hidden="true" { (initial) } }
        }
    }
}

/// Logotiplar balandligi emas, yuzasi bo'yicha tenglashtiriladi: kenglik √(en/bo'y) ga proporsional. Shunda keng
/// (JJK) va kvadratroq (Fire Force) logotiplar ko'zga bir xil kattalikda ko'rinadi. CSS: `width: calc(var(--lw) * k)`.
pub(super) fn logo_style(w: u32, h: u32) -> String {
    let ratio = if h == 0 { 1.0 } else { w as f64 / h as f64 };
    format!("--lw:{:.3}", ratio.sqrt())
}

pub(super) fn score_fmt(s: f32) -> String {
    format!("{s:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

/// Matnni xatboshilarga bo'lish (bo'sh qator — yangi xatboshi, oddiy qator ko'chishi — `<br>`).
fn paragraphs(text: &str) -> Markup {
    super::ui::paragraphs(text)
}

pub(super) fn episode_label(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// Ochish/yopish tugmasi: eng yaqin `[data-clp]` konteynerga `cls` klassini qo'yadi/oladi, yozuvi almashadi.
/// Yashirin elementlar `.x` (yoki spoyler teglar) — ochilganda yumshoq paydo bo'ladi (`app.css` → "Ochish/yopish").
/// Ochish tugmasi; `mobile_only` — kompyuterda hamma narsa allaqachon ko'rinadi (faqat telefon limiti kesgan).
fn toggle_m(mobile_only: bool, cls: &str, off: &str, on: &str) -> Markup {
    html! {
        button.tgl.tgl-m[mobile_only] type="button" data-tgl=(cls) data-off=(off) data-on=(on) aria-expanded="false" {
            span.tgl-t { (off) } (icon("chevron-down", "i-4"))
        }
    }
}

/// Bo'lim sarlavhasi (bosh sahifadagi bilan bir xil ko'rinish).
fn head(id: &str, title: &str, desc: &str, count: Option<u64>) -> Markup {
    html! {
        div.sec-head {
            div {
                h2 #(id) { (title) @if let Some(n) = count { " " span.sec-count { (num(n)) } } }
                p { (desc) }
            }
        }
    }
}

/// Sarlavha va o'ng tomonda "Barchasi" havolasi (to'liq ro'yxat alohida sahifada).
fn head_link(id: &str, title: &str, desc: &str, count: u64, all: Option<String>) -> Markup {
    html! {
        div.sec-head {
            div {
                h2 #(id) { (title) " " span.sec-count { (num(count)) } }
                p { (desc) }
            }
            @if let Some(h) = all { a.sec-all href=(h) { "Barchasi" (icon("chevron-right", "i-5")) } }
        }
    }
}

// ── Sahifa ──────────────────────────────────────────────────────────────────

/// Sahifadagi hamjamiyat ma'lumoti (saytning o'z bazasidan; bazasiz — bo'sh).
#[derive(Default)]
pub struct Community {
    pub comments_total: i64,
    pub reviews_total: i64,
    pub rating: social::Rating,
    /// Forumdagi shu animega biriktirilgan mavzular (so'nggi faollik bo'yicha)
    pub forum: Vec<crate::forum::Topic>,
    /// Tarjima qilingan boblar (raqam bo'yicha)
    pub chapters: Vec<crate::chapters::ChapterLite>,
}

impl Community {
    pub async fn load(id: i64) -> Self {
        let Some(db) = crate::db::get() else { return Self { chapters: crate::chapters::demo_list(id), ..Self::default() } };
        // Izoh va sharhlar ro'yxati sahifa bilan kelmaydi — tab ochilganda yuklanadi (`app.js` `[data-lazy]`)
        let (comments_total, reviews_total, rating, forum, chapters) = tokio::join!(
            social::comments_total(db, id, None),
            social::reviews_total(db, id),
            social::rating(db, id),
            crate::forum::topics_for_title(db, id, 10),
            crate::chapters::list(db, id)
        );
        Self { comments_total, reviews_total, rating, forum, chapters }
    }
}

pub fn render(b: &Bundle, cm: &Community) -> String {
    let t = &b.title;
    let uz = uz_description(t);
    let meta_desc: String = uz
        .map(|d| d.chars().take(180).collect::<String>())
        .unwrap_or_else(|| format!("{} — oʻzbekcha manga, Kawaii", t.title));
    let page_title = format!("{} — Kawaii", t.title);
    let path = href(t.id);
    let has = Has::of(b);
    layout::render(
        Meta {
            title: &page_title,
            description: &meta_desc,
            path: &path,
            crumbs: vec![layout::Crumb::link("Katalog", "/catalog"), layout::Crumb::here(b.title.title.clone())],
        },
        html! {
            (hero(b, cm))
            (tabbar(&has, b, cm))
            div.an-views {
            // Har tab — alohida ko'rinish: bosilganda kontent shu joyda almashadi (sahifa bo'ylab sakramaydi)
            div.an-view.is-on data-view="overview" role="tabpanel" aria-label="Asosiy" {
                div.an-grid {
                    div.an-main {
                        (mobile_facts(b))
                        @if let Some(n) = &t.next_airing { (next_airing(n)) }
                        (about(t, uz))
                        @if has.relations { (relations(b)) }
                        (mobile_rating(b, cm))
                    }
                    aside.an-side { (info(b)) }
                }
            }
            div.an-view data-view="chapters" role="tabpanel" aria-label="Boblar" hidden { (chapters(t, &cm.chapters)) }
            @if has.episodes { div.an-view data-view="episodes" role="tabpanel" aria-label="Epizodlar" hidden { (episodes(b)) } }
            @if has.trailer { div.an-view data-view="trailers" role="tabpanel" aria-label="Treylerlar" hidden { (trailers(b)) } }
            @if has.characters { div.an-view data-view="characters" role="tabpanel" aria-label="Personajlar" hidden { (characters(b)) } }
            @if has.staff { div.an-view data-view="staff" role="tabpanel" aria-label="Jamoa" hidden { (staff_section(b)) } }
            @if has.themes { div.an-view data-view="music" role="tabpanel" aria-label="Musiqa" hidden { (themes(b)) } }
            (community_views(t.id, cm))
            }
            (super::episode::notify_dialog(b))
            // Telefon: pastdan chiqadigan oynalar ostidagi qorong'i fon
            div.ep-scrim data-ep-close {}
        },
    )
}

// ── Telefon uchun qismlar (kompyuterda ko'rinmaydi — u yerda bular yon ustunda va bosh qismda) ─────────────

/// Qisqa ma'lumot — yonga suriladigan qator (turi, holati, epizodlar, efir, studiya, …) va yosh + janrlar.
fn mobile_facts(b: &Bundle) -> Markup {
    let t = &b.title;
    let studios: Vec<&api::Studio> = t.studios.iter().filter(|s| s.role == "publisher").collect();
    let cells: Vec<(&str, Markup)> = [
        ("Turi", Some(html! { (Kind::of(t).name()) })),
        ("Holati", t.status.as_deref().map(|s| html! { span.(if s == "RELEASING" { "t-live" } else { "" }) { (label("status", s)) } })),
        ("Boblar", t.chapters.map(|n| html! { (n) })),
        ("Tomlar", t.volumes.map(|n| html! { (n) })),
        (
            "Fasl",
            match (&t.season, t.year) {
                (Some(s), Some(y)) => Some(html! { (label("season", s)) " " (y) }),
                (None, Some(y)) => Some(html! { (y) }),
                _ => None,
            },
        ),
        ("Chiqqan", t.dates.start.as_deref().map(|a| html! { (date(a)) })),
        (
            "Nashriyot",
            (!studios.is_empty()).then(|| html! { @for (i, s) in studios.iter().enumerate() { @if i > 0 { ", " } a href=(super::studio::href(s.id)) { (s.name) } } }),
        ),
        ("Asl manba", t.source_material.as_deref().map(|s| html! { (label("source", s)) })),
        ("Mamlakat", t.country.as_deref().map(|c| html! { (label("country", c)) })),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    html! {
        div.an-m {
            @if !cells.is_empty() {
                div.an-mfacts { @for (k, v) in &cells { div { span { (k) } b { (v) } } } }
            }
            @if t.age_rating.is_some() || !t.genres.is_empty() {
                div.an-mchips {
                    @if let Some(a) = &t.age_rating { span.an-mage title=(a) { (age_short(a)) } }
                    @for g in &t.genres { a href={ "/catalog?genre=" (g.id) } { (g.name) } }
                }
            }
        }
    }
}

/// Foydalanuvchilar bahosi: Kawaii bahosi va 10 dan 1 gacha taqsimot, boshqa saytlar bahosi.
fn mobile_rating(b: &Bundle, cm: &Community) -> Markup {
    let s = &b.title.scores;
    let kr = &cm.rating;
    let total = kr.dist.iter().sum::<u32>().max(1);
    html! {
        section.an-m.an-mrate aria-labelledby="h-mrate" {
            div.an-mrate-h {
                h2 #h-mrate { "Foydalanuvchilar bahosi" }
                span { (icon("star", "i-4")) b { (format!("{:.1}", kr.score)) } small { (num(u64::from(kr.votes))) } }
            }
            div.an-mdist {
                @for (i, n) in kr.dist.iter().enumerate() {
                    @let pct = *n as f32 / total as f32 * 100.0;
                    div {
                        span.mono { (10 - i) }
                        span.bar { i style={ "width:" (format!("{pct:.1}")) "%" } {} }
                        span.mono { (format!("{pct:.0}")) "%" }
                        span.mono.muted { (n) }
                    }
                }
            }
            @if s.mal.score.is_some() || s.anilist.score.is_some() || s.kitsu.score.is_some() {
                div.an-mother {
                    @for (name, v) in [("MyAnimeList", s.mal.score), ("AniList", s.anilist.score), ("Kitsu", s.kitsu.score)] {
                        @if let Some(v) = v { div { span { (name) } b { (score_fmt(v)) } } }
                    }
                }
            }
            a.an-mrate-go href="#reviews" data-view-go="reviews" { "Baho berish va sharhlar" (icon("chevron-right", "i-4")) }
        }
    }
}

/// Faqat o'zbekcha tavsif (boshqa tillardagisi ko'rsatilmaydi).
fn uz_description(t: &Title) -> Option<&str> {
    t.descriptions.get("uz").map(|d| d.as_str()).filter(|d| !d.trim().is_empty())
}

/// Qaysi bo'limlarda ma'lumot bor (bo'sh bo'lim ko'rsatilmaydi, tablarda ham yo'q).
struct Has {
    trailer: bool,
    episodes: bool,
    characters: bool,
    staff: bool,
    themes: bool,
    relations: bool,
}

impl Has {
    fn of(b: &Bundle) -> Self {
        Self {
            trailer: b.title.trailer_youtube.is_some()
                || !b.trailers.data.is_empty()
                || !b.promos.data.is_empty(),
            episodes: !b.episodes.data.is_empty(),
            characters: !b.characters.data.is_empty(),
            staff: !b.staff.data.is_empty(),
            themes: !b.themes.data.is_empty(),
            relations: !b.relations.data.is_empty(),
        }
    }
}

// ── Bosh qism ───────────────────────────────────────────────────────────────

/// Banner butun eni bo'ylab, ustida poster, nom, qisqa meta qatori (holat, format, fasl, yosh), tugmalar; ikkita
/// baho (Kawaii va MyAnimeList) — kompyuterda o'ng tomonda.
fn hero(b: &Bundle, cm: &Community) -> Markup {
    let t = &b.title;
    let banner = t
        .images
        .banner
        .as_ref()
        .or(t.images.backdrop.as_ref())
        .and_then(|i| i.max());
    let poster = t.images.poster.as_ref();
    let originals: Vec<&String> = ["ja-Latn", "en", "ja"]
        .iter()
        .filter_map(|l| t.titles.get(*l))
        .filter(|v| v.as_str() != t.title)
        .fold(Vec::new(), |mut acc, v| {
            if !acc.iter().any(|x: &&String| x.eq_ignore_ascii_case(v)) {
                acc.push(v);
            }
            acc
        });
    let mal = &t.scores.mal;
    // Anime logotipi (API'da bo'lsa) — nom ustida; balandligi posterdan oshmaydi (CSS: kompyuterda 120px, telefonda 60px).
    // Faqat keng (yozuvli) logotiplar: kvadratroq emblemalar (Demon Slayer kabi) kichik va g'alati chiqadi, posterda ham bor
    let logo = t.images.logo.as_ref().and_then(|l| l.max()).filter(|v| v.height > 0 && v.width as f64 / v.height as f64 >= 2.0);
    html! {
        // Banner nisbati (telefonda banner ekran eni bo'ylab, kesilmasdan)
        section.an-hero style=[banner.map(|v| format!("--bw:{};--bh:{}", v.width.max(1), v.height.max(1)))] {
            div.an-mtop {
                a.an-mbtn href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                // Ro'yxat (holatlar — pastdan chiqadigan oyna)
                div.an-mlists data-ep-acts=(t.id) { (super::episode::lists(t)) }
                button.an-mbtn.an-mntf type="button" data-ntf-open aria-label="Bildirishnomalar" title="Bildirishnomalar" { (icon("bell", "i-4_5")) }
                button.an-mbtn type="button" data-share aria-label="Ulashish" title="Ulashish" { (icon("share", "i-4_5")) }
            }
            // Telefon: bosh qism ortidagi yumshoq rangli nur (bannerning xira nusxasi) — poster va nom shu fonda turadi
            @if let Some(v) = banner.or_else(|| poster.and_then(|p| p.small())) {
                div.an-glow aria-hidden="true" { img src=(v.url) alt="" decoding="async" loading="lazy"; }
            }
            div.an-banner aria-hidden="true" {
                @if let Some(v) = banner { img src=(v.url) alt="" width=(v.width) height=(v.height) decoding="async" fetchpriority="high"; }
                @else if let Some(v) = poster.and_then(|p| p.max()) { img.blur src=(v.url) alt="" decoding="async"; }
            }
            div.an-head {
                div.an-poster {
                    @if let Some(p) = poster {
                        a href=[p.max().or(p.small()).map(|m| m.url.as_str())] data-lb="poster" data-lb-caption=(t.title) aria-label="Posterni kattalashtirish" { (img(p.max(), &t.title, true)) }
                    } @else { (avatar(None, &t.title, "av-poster")) }
                    @if let Some(s) = mal.score {
                        span.an-pscore { (icon("star", "i-3_5")) b { (score_fmt(s)) } @if let Some(n) = mal.scored_by { small { (compact(n)) } } }
                    }
                }
                div.an-intro.has-logo[logo.is_some()] {
                    div.an-id {
                        @if let Some(v) = logo {
                            div.an-logo {
                                img src=(v.url) alt={ (t.title) " logotipi" } width=(v.width) height=(v.height) style=(logo_style(v.width, v.height)) decoding="async" fetchpriority="high";
                            }
                        }
                        h1.an-title { (t.title) }
                        @if !originals.is_empty() {
                            p.an-orig { @for (i, o) in originals.iter().take(2).enumerate() { @if i > 0 { span.sep { " / " } } span lang=(orig_lang(t, o)) { (o) } } }
                        }
                    }
                    // Bitta qator: holat, format, mavsum, yosh
                    div.an-meta {
                        @if let Some(s) = &t.status { span.tag-st.(if s == "RELEASING" { "st-live" } else { "st" }) { (label("status", s)) } }
                        span.an-facts {
                            span { a href={ "/catalog?type=" (Kind::of(t).key()) } { (Kind::of(t).name()) } }
                            @if let Some(y) = t.year { span { (y) } }
                            @if let Some(n) = t.chapters { span { (n) " bob" } }
                            @if let Some(n) = t.volumes { span { (n) " tom" } }
                        }
                        @if let Some(a) = &t.age_rating { span.kv.age title=(a) { (age_short(a)) } }
                    }
                    div.an-scores {
                        @let kr = &cm.rating;
                        a.score-big.score-kawaii href="#reviews" data-view-go="reviews" title="Kawaii foydalanuvchilari bahosi — sharhlar" {
                            span.score-num { (icon("heart", "i-6")) (format!("{:.2}", kr.score)) }
                            span.score-sub { "Kawaii · " (num(kr.votes as u64)) " baho" }
                        }
                        @if let Some(s) = mal.score {
                            div.score-big {
                                span.score-num { (icon("star", "i-6")) (score_fmt(s)) }
                                span.score-sub { "MyAnimeList" @if let Some(n) = mal.scored_by { " · " (num(n)) " ovoz" } }
                            }
                        }
                    }
                    div.an-actions {
                        // O'quvchi hali yo'q: "Boblar" tabi nima bo'lishini aytadi
                        @if let Some(c) = cm.chapters.first() {
                            // Qayerda qolgani brauzerda saqlangan bo'lsa — `app.js` havolani "Davom ettirish"ga almashtiradi
                            a.btn-watch href=(super::reader::href(t.id, c.number)) data-read-start=(t.id) { (icon("book", "i-5")) span { "Oʻqishni boshlash" } }
                        } @else {
                            a.btn-watch href="#chapters" data-view-go="chapters" { (icon("book", "i-5")) span { "Oʻqishni boshlash" } }
                        }
                        @if let Some(an) = b.relations.data.iter().filter(|r| r.title.kind == "anime").min_by_key(|r| (r.title.format.as_deref() != Some("TV"), r.title.year.unwrap_or(9999))) {
                            a.btn-ghost href=(layout::anime_href(an.title.id)) data-no-spa title={ "Anime: " (an.title.title) } { (icon("play-outline", "i-5")) span { "Animesi" } }
                        }
                        @if t.trailer_youtube.is_some() || !b.trailers.data.is_empty() || !b.promos.data.is_empty() {
                            a.btn-ghost href="#trailers" data-view-go="trailers" { (icon("play-outline", "i-5")) span { "Treyler" } }
                        }
                        button.btn-ghost.btn-sq type="button" data-mark={ "fav_title:" (t.id) } aria-pressed="false" aria-label="Sevimlilarga qoʻshish" title="Sevimli" { (icon("heart", "i-5")) }
                        // Ro'yxat: ko'ryapman, rejada, ko'rildi… (`app.js` `[data-list]`, profildagi "Animelar")
                        div.ls-pick data-list=(t.id) {
                            // Faqat ikonka (holat nomi — ekran o'quvchilar uchun); bosilganda — telefondagidek panel
                            button.btn-ghost.btn-sq.ls-btn.ls-ic type="button" aria-haspopup="menu" aria-expanded="false" aria-label="Roʻyxatga qoʻshish" title="Roʻyxatga qoʻshish" {
                                (icon("bookmark", "i-5")) span.ls-t.sr-only { "Roʻyxatga" }
                            }
                            div.ls-menu.ls-panel role="menu" {
                                p.ls-head { "Roʻyxatga qoʻshish" }
                                @for (key, name) in &crate::lists::STATUSES {
                                    button type="button" role="menuitemradio" aria-checked="false" data-st=(key) { i.ls-dot.(format!("st-{key}")) {} (name) }
                                }
                                button.ls-rm type="button" role="menuitem" data-st="" hidden { (icon("x", "i-4")) "Roʻyxatdan olib tashlash" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Boblar: tarjima qilinganlari (yangilari tepada) — o'quvchiga; hali yo'q bo'lsa — nima bo'lishi.
fn chapters(t: &Title, list: &[crate::chapters::ChapterLite]) -> Markup {
    let kind = Kind::of(t);
    html! {
        section.sec #chapters aria-labelledby="h-chap" {
            (head("h-chap", "Boblar", "Oʻzbekcha tarjimalar", Some(list.len() as u64)))
            @if list.is_empty() {
                (super::ui::empty_state("book", "Tarjimalar tez orada", &match (t.chapters, kind.is_text()) {
                    (Some(n), true) => format!("Asl nusxada {n} bob. Ranobe matni qulay oʻquvchida — shrift, fon va qator oraligʻini oʻzingiz tanlaysiz."),
                    (Some(n), false) => format!("Asl nusxada {n} bob. Sahifalar vertikal lenta yoki varaqlab oʻqish rejimida chiqadi."),
                    (None, _) => "Boblar oʻzbek tiliga tarjima qilinib, shu yerda chiqadi.".to_string(),
                }))
            } @else {
                div.chl data-chl=(t.id) {
                    @for c in list.iter().rev() {
                        a.chl-row href=(super::reader::href(t.id, c.number)) data-ch=(crate::chapters::label(c.number)) {
                            span.chl-n.mono { (crate::chapters::label(c.number)) }
                            span.chl-b {
                                b { (c.name.as_deref().filter(|s| !s.is_empty()).map_or_else(|| format!("{}-bob", crate::chapters::label(c.number)), str::to_string)) }
                                small {
                                    @if let Some(v) = c.volume { (v) "-tom · " }
                                    @if let Some(tm) = &c.team { (tm) " · " }
                                    (crate::fmt::ago_dt(c.created_at))
                                }
                            }
                            i.chl-read aria-hidden="true" { (icon("check", "i-4")) }
                            (icon("chevron-right", "i-4 chl-go"))
                        }
                    }
                }
            }
        }
    }
}

/// "R (17+ (violence & profanity))" → "17+"; "PG-13 - Teens 13 or older" → "13+".
pub(super) fn age_short(a: &str) -> String {
    let digits: String = a
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        a.split([' ', '(']).next().unwrap_or(a).to_string()
    } else {
        format!("{digits}+")
    }
}

pub(super) fn compact(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}K", n as f64 / 1e3).replace(".0K", "K"),
        _ => format!("{:.1}M", n as f64 / 1e6).replace(".0M", "M"),
    }
}

fn orig_lang(t: &Title, v: &str) -> &'static str {
    match t
        .titles
        .iter()
        .find(|(_, x)| x.as_str() == v)
        .map(|(k, _)| k.as_str())
    {
        Some("ja") => "ja",
        Some("en") => "en",
        _ => "ja-Latn",
    }
}

/// Tablar (Asosiy / Epizodlar / … / Sharhlar) — yopishqoq; har biri o'z ko'rinishini ochadi, kontent shu joyda
/// almashadi. Manzil `#episodes` — havola bilan ulashsa bo'ladi. Ma'lumoti yo'q bo'lim tablarda ham yo'q.
fn tabbar(h: &Has, b: &Bundle, cm: &Community) -> Markup {
    let tabs: [(bool, &str, &str, Option<u64>); 10] = [
        (true, "overview", "Asosiy", None),
        (true, "chapters", "Boblar", Some(if cm.chapters.is_empty() { b.title.chapters.map(u64::from).unwrap_or(0) } else { cm.chapters.len() as u64 })),
        (h.episodes, "episodes", "Epizodlar", Some(b.episodes.data.len() as u64)),
        (h.trailer, "trailers", "Treylerlar", Some(clips(b).len() as u64)),
        (h.characters, "characters", "Personajlar", Some(b.characters.total())),
        (h.staff, "staff", "Mualliflar", Some(b.staff.total())),
        (h.themes, "music", "Musiqa", Some(b.themes.data.len() as u64)),
        (true, "comments", "Izohlar", Some(cm.comments_total as u64)),
        (true, "reviews", "Sharhlar", Some(cm.reviews_total as u64)),
        (crate::db::get().is_some(), "forum", "Forum", Some(cm.forum.len() as u64)),
    ];
    html! {
        div.an-bar data-tabbar {
            (super::ui::scroller("an-tabs", "Asar sahifasi", Some("tablist"), html! {
                @for (i, (_, key, name, n)) in tabs.iter().filter(|x| x.0).enumerate() {
                    a.an-tab.is-on[i == 0] href={ "#" (key) } role="tab" data-view-go=(key) aria-selected=(i == 0) {
                        (name) @if let Some(n) = n.filter(|n| *n > 0) { span.an-tab-n { (num(n)) } }
                    }
                }
            }))
        }
    }
}

// ── Asosiy ──────────────────────────────────────────────────────────────────

/// Tavsif (faqat o'zbekcha) va teglar.
fn about(t: &Title, uz: Option<&str>) -> Markup {
    html! {
        @if uz.is_some() || !t.tags.is_empty() {
            section.sec.reveal #about aria-labelledby="h-about" {
                div.sec-head { div { h2 #h-about { "Tavsif" } } }
                @if let Some(d) = uz { (super::ui::description(&[("uz", paragraphs(d))])) }
                @if !t.tags.is_empty() { (tags(&t.tags)) }
            }
        }
    }
}

/// Yon ustun: tepadagi qatorda yo'q ma'lumotlar — epizodlar, janrlar, studiya, rejissyor, efir, asl manba, mamlakat.
fn info(b: &Bundle) -> Markup {
    let t = &b.title;
    let studios: Vec<&api::Studio> = t.studios.iter().filter(|s| s.role == "publisher").collect();
    let director = b.staff.data.iter().find(|s| s.roles.iter().any(|r| r.starts_with("Story") || r.starts_with("Original")));
    let aired = match (&t.dates.start, &t.dates.end) {
        (Some(a), Some(e)) if a != e => Some(format!("{} — {}", date(a), date(e))),
        (Some(a), _) => Some(date(a)),
        _ => None,
    };
    let rows: Vec<(&str, Markup)> = [
        (
            "Hajmi",
            (t.chapters.is_some() || t.volumes.is_some()).then(|| html! {
                @if let Some(n) = t.chapters { (n) " bob" }
                @if t.chapters.is_some() && t.volumes.is_some() { " · " }
                @if let Some(n) = t.volumes { (n) " tom" }
            }),
        ),
        (
            "Janrlar",
            (!t.genres.is_empty()).then(|| html! { @for (i, g) in t.genres.iter().enumerate() { @if i > 0 { ", " } a href={ "/catalog?genre=" (g.id) } { (g.name) } } }),
        ),
        (
            "Nashriyot",
            (!studios.is_empty()).then(|| html! { @for (i, s) in studios.iter().take(4).enumerate() { @if i > 0 { ", " } a href=(super::studio::href(s.id)) { (s.name) } } }),
        ),
        ("Muallif", director.map(|d| html! { a href=(super::people::person_href(d.id)) { (d.name) } })),
        ("Nashr", aired.map(|a| html! { (a) })),
        ("Asl manba", t.source_material.as_deref().map(|s| html! { (label("source", s)) })),
        ("Mamlakat", t.country.as_deref().map(|c| html! { (label("country", c)) })),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    html! {
        @if !rows.is_empty() {
            div.side-card.reveal {
                h2.side-h { "Maʼlumot" }
                dl.facts { @for (k, v) in &rows { div { dt { (k) } dd.co-links { (v) } } } }
            }
        }
    }
}

/// Teglar (mosligi bo'yicha tartiblangan): eng mos 14 tasi; qolgani va spoyler teglar tugmalar bilan ochiladi/yopiladi.
fn tags(list: &[api::Tag]) -> Markup {
    let spoilers = list.iter().filter(|t| t.spoiler).count();
    let plain = list.iter().filter(|t| !t.spoiler).count();
    let mut seen = 0;
    html! {
        div.an-tags-box data-clp {
            div.an-tags data-clp-body {
            @for t in list {
                @let (cls, _) = if t.spoiler { ("", None) } else { seen += 1; lim(seen - 1, LIM_TAGS) };
                span.tagx.spoiler[t.spoiler].x[cls == "x"].xm[cls == "xm"] title=[t.rank.map(|r| format!("Mosligi: {r}%"))] {
                    (t.name) @if let Some(r) = t.rank { i.tag-rank style={ "--r:" (r) "%" } {} }
                }
            }
            }
            @if plain > LIM_TAGS.1 || spoilers > 0 {
            div.an-tags-act {
            @if plain > LIM_TAGS.1 { (toggle_m(plain <= LIM_TAGS.0, "open", &format!("Barcha teglar ({plain})"), "Kamroq")) }
            @if spoilers > 0 {
                button.tgl.tgl-sp type="button" data-tgl="spo" data-off={ "Spoyler teglar (" (spoilers) ")" } data-on="Spoylerlarni yashirish" aria-expanded="false" {
                    (icon("warning", "i-4")) span.tgl-t { "Spoyler teglar (" (spoilers) ")" }
                }
            }
            }
            }
        }
    }
}

fn next_airing(n: &api::NextAiring) -> Markup {
    html! {
        div.airing.reveal {
            span.airing-ic { (icon("clock", "i-5")) }
            div {
                b { @if let Some(e) = n.episode { (e) "-epizod" } @else { "Keyingi epizod" } }
                @if let Some(at) = &n.at { " " time datetime=(at) data-countdown { (date(at)) } }
            }
        }
    }
}

/// Treylerlar bo'limidagi bitta video: Kawaii CDN'dagi MP4 yoki (yuklanmagan bo'lsa) vaqtincha YouTube.
enum Clip<'a> {
    Cdn(&'a api::Trailer, Option<&'a str>),
    YouTube {
        id: &'a str,
        name: String,
        original: Option<&'a str>,
        kind: &'a str,
    },
}

/// Ko'rsatiladigan videolar: avval Kawaii CDN'ga yuklanganlar (admin yuklagan, asl sifat), keyin yuklanmagan promo
/// videolar YouTube'dan. Promo ro'yxati umuman bo'lmasa — manbalardagi asosiy YouTube treyler.
fn clips(b: &Bundle) -> Vec<Clip<'_>> {
    let mut out: Vec<Clip> = Vec::new();
    // `playable` — yangi API (havola faqat `/trailers/{id}/playback` da), `video` — eski API
    for t in b.trailers.data.iter().filter(|t| t.playable || t.video.is_some()) {
        // Brauzer AV1'ni o'ynatolmasa — shu promo'ning YouTube nusxasiga o'tiladi
        let yt = t
            .promo_id
            .and_then(|p| b.promos.data.iter().find(|x| x.id == p))
            .and_then(|x| x.youtube.as_deref());
        out.push(Clip::Cdn(t, yt));
    }
    for p in b.promos.data.iter().filter(|p| p.trailer_id.is_none()) {
        if let Some(id) = p.youtube.as_deref() {
            out.push(Clip::YouTube {
                id,
                name: p.name.clone(),
                original: p.name_original.as_deref(),
                kind: &p.kind,
            });
        }
    }
    if out.is_empty()
        && let Some(id) = b.title.trailer_youtube.as_deref()
    {
        out.push(Clip::YouTube {
            id,
            name: "Treyler".into(),
            original: None,
            kind: "trailer",
        });
    }
    out
}


/// Video haqida: nom, asl nom, turi, posteri, davomiyligi (s), sifati (qisqa tomoni, px).
struct ClipInfo<'a> {
    name: String,
    original: Option<&'a str>,
    kind: &'a str,
    poster: Option<String>,
    duration: Option<u32>,
    height: Option<u32>,
}

fn clip_info<'a>(c: &Clip<'a>) -> ClipInfo<'a> {
    match c {
        Clip::Cdn(t, yt) => ClipInfo {
            name: t.name.clone().unwrap_or_else(|| label("trailer", &t.kind)),
            original: t.name_original.as_deref().filter(|o| Some(*o) != t.name.as_deref()),
            kind: t.kind.as_str(),
            poster: t.poster.clone().or_else(|| yt.map(player::yt_thumb)),
            duration: t.duration,
            height: t.width.zip(t.height).map(|(w, h)| w.min(h)),
        },
        Clip::YouTube { id, name, original, kind } => ClipInfo {
            name: name.clone(),
            original: original.filter(|o| *o != name),
            kind,
            poster: Some(player::yt_thumb(id)),
            duration: None,
            height: None,
        },
    }
}

/// Pleyer ro'yxatidagi element (havola yo'q — bosilganda kawaii-api'dan Kawaii ID bilan olinadi).
fn clip_item<'a>(c: &Clip<'a>) -> player::Item<'a> {
    let i = clip_info(c);
    player::Item {
        source: match c {
            Clip::Cdn(t, yt) => player::Source::Trailer(t.id, *yt),
            Clip::YouTube { id, .. } => player::Source::YouTube(id),
        },
        // Turi, asl nomi (bo'lsa), manbasi
        sub: Some(
            [Some(label("trailer", i.kind)), i.original.map(str::to_string), matches!(c, Clip::YouTube { .. }).then(|| "YouTube".to_string())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
        ),
        title: i.name,
        poster: i.poster,
        duration: i.duration,
        href: None,
        qualities: i.height.map(|h| vec![format!("{h}p")]).unwrap_or_default(),
    }
}

/// Galereya kartasi: bosilganda yuqoridagi pleyerda ochiladi (`data-kp-goto`). `hidden` — yashirin bo'lsa, ochilish
/// animatsiyasidagi tartib raqami (`--k`).
fn clip_card(c: &Clip, index: usize, hidden: Option<usize>) -> Markup {
    let i = clip_info(c);
    html! {
        button.clip.clip-card.x[hidden.is_some()] type="button" data-kp-goto=(index)
            style=[hidden.map(|k| format!("--k:{}", k.min(24)))] aria-label={ (i.name) " — pleyerda ochish" }
        {
            span.clip-th {
                @if let Some(p) = &i.poster { img src=(p) alt="" loading="lazy" decoding="async"; }
                span.clip-play { (icon("play", "i-5")) }
                @if let Some(d) = i.duration { em.clip-dur { (player::clock(d)) } }
            }
            span.clip-cap {
                span.clip-name { (i.name) }
                span.clip-meta {
                    span.clip-kind { (label("trailer", i.kind)) }
                    @match c {
                        Clip::Cdn(..) => {
                            @if let Some(h) = i.height { span.clip-src { @if h >= 1080 { b.q-gold { (h) "p" } } @else { (h) "p" } } }
                        }
                        Clip::YouTube { .. } => { span.clip-src { "YouTube" } }
                    }
                }
            }
        }
    }
}

/// Treylerlar: bitta umumiy pleyer va yonida hamma videolar ro'yxati — bosilgani pleyerda ochiladi.
/// Video faqat Kawaii ID bilan (havola sahifada yo'q).
fn trailers(b: &Bundle) -> Markup {
    let list = clips(b);
    html! {
        section.sec #trailers aria-label="Treyler va promo videolar" {
            @if !list.is_empty() {
                // Kompyuterda: chapda o'rtacha pleyer, o'ngda hamma videolar ro'yxati (bosilgani pleyerda ochiladi)
                div.tr-wrap.solo[list.len() == 1] {
                    (player::render(&player::Player {
                        items: list.iter().map(clip_item).collect(),
                        current: 0,
                        list_title: "Treyler va promo",
                        cover: None,
                        frames: vec![],
                        anime: None,
                    }))
                    @if list.len() > 1 {
                        div.tr-list role="list" aria-label="Videolar" {
                            @for (i, c) in list.iter().enumerate() { (clip_card(c, i, None)) }
                        }
                    }
                }
            }
        }
    }
}

/// Epizodlar ixcham kataklar to'rida: dastlab `FIRST_EPS` tasi, keyingilari `EPS_PAGE` tadan "Yana yuklash" bilan
/// (uzun seriallar — Van Pis 1100+ epizod — sahifani megabaytlarga og'irlashtirmasin). Katak epizod sahifasiga olib
/// boradi (tavsif, video, ovozlar — o'sha yerda).
const FIRST_EPS: usize = 48;
const EPS_PAGE: usize = 100;

fn episodes(b: &Bundle) -> Markup {
    let list = &b.episodes.data;
    html! {
        section.sec #episodes aria-labelledby="h-eps" {
            (head("h-eps", "Epizodlar", &episodes_desc(b), Some(list.len() as u64)))
            ol.ept-grid data-more-list {
                @for (i, e) in list.iter().take(FIRST_EPS).enumerate() { (episode(b.title.id, e, i)) }
            }
            @if list.len() > FIRST_EPS {
                div.list-actions {
                    button.more type="button" data-more={ (href(b.title.id)) "/episodes?page=1" } { "Yana yuklash" (icon("chevron-down", "i-4")) }
                }
            }
        }
    }
}

/// `GET /anime/{id}/episodes?page=N` — keyingi epizodlar (keshdagi maʼlumotdan, HTML boʻlak).
pub async fn episodes_more(Path(key): Path<String>, Query(q): Query<PageQuery>) -> Response {
    let Some(id) = parse_id(&key) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(b) = api::get().bundle(id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1) as usize;
    let start = FIRST_EPS + (page - 1) * EPS_PAGE;
    let end = (start + EPS_PAGE).min(b.episodes.data.len());
    let next = (end < b.episodes.data.len()).then_some(page as u32 + 1);
    fragment(
        html! { @for (i, e) in b.episodes.data.iter().enumerate().skip(start).take(end.saturating_sub(start)) { (episode(id, e, i)) } },
        next,
    )
}

fn episodes_desc(b: &Bundle) -> String {
    let with_video = b.episodes.data.iter().filter(|e| e.video.is_some()).count();
    match with_video {
        0 if b.title.external_ids.contains_key("kawaii_bot") => {
            "Saytda video hali yoʻq — botda tomosha qiling".into()
        }
        0 => "Saytda video hali yoʻq".into(),
        n if n == b.episodes.data.len() => "Hammasini saytda tomosha qilish mumkin".into(),
        n => format!("{n} tasini saytda tomosha qilish mumkin"),
    }
}

fn episode(title_id: i64, e: &Episode, i: usize) -> Markup {
    let n = episode_label(e.number);
    let title = e.title.clone().unwrap_or_else(|| format!("{n}-epizod"));
    html! {
        li style={ "--n:" (i.min(11)) } {
            a.ept.is-v[e.video.is_some()] href={ (href(title_id)) "/episode/" (n) } title=[e.synopsis.as_deref().map(|s| s.chars().take(300).collect::<String>())] {
                span.ept-n.mono { (n) }
                span.ept-b {
                    span.ept-t { (title) }
                    span.ept-m {
                        @if let Some(a) = &e.aired { span { (date(a)) } }
                        @if let Some(d) = e.duration { span { (d) " daq" } }
                        @if e.filler { span.ept-tag { "Filler" } }
                        @if e.recap { span.ept-tag { "Takror" } }
                    }
                }
                @if e.video.is_some() { span.ept-play { (icon("play", "i-4")) } }
            }
        }
    }
}

/// Dastlab nechtasi ko'rinadi: (kompyuter, telefon). Qolgani "Barchasini ko'rsatish" bilan.
const LIM_RELATIONS: (usize, usize) = (10, 6);
const LIM_TAGS: (usize, usize) = (14, 8);
const LIM_THEMES: (usize, usize) = (3, 2);

/// `i`-element: kompyuter limitidan keyin — `x` (yashirin), faqat telefon limitidan keyin — `xm` (telefonda yashirin).
/// `--k` — ochilganda paydo bo'lish navbati.
fn lim(i: usize, (desk, mob): (usize, usize)) -> (&'static str, Option<String>) {
    let cls = if i >= desk {
        "x"
    } else if i >= mob {
        "xm"
    } else {
        ""
    };
    (
        cls,
        (i >= mob).then(|| format!("--k:{}", (i - mob).min(24))),
    )
}

/// Personajlar: API'ning birinchi sahifasi, to'liq ro'yxat — alohida sahifada (`/anime/{id}/characters`).
fn characters(b: &Bundle) -> Markup {
    let total = b.characters.total();
    html! {
        section.sec.reveal #characters aria-labelledby="h-ch" {
            (head_link("h-ch", "Personajlar", "Qahramonlar va ularga ovoz berganlar", total, (total as usize > b.characters.data.len()).then(|| format!("{}/characters", href(b.title.id)))))
            div.chars.stagger {
                @for (i, c) in b.characters.data.iter().enumerate() { div.st style={ "--n:" (i.min(11)) } { (character(c)) } }
            }
        }
    }
}

/// Personaj kartasi: tepada ikki portret yonma-yon — personaj va unga yaponcha ovoz bergan aktyor (seyyu), ostida
/// ikki ustun: chapda personaj ismi va roli (bosh qahramon — binafsha), o'ngda aktyor ismi.
fn character(c: &Character) -> Markup {
    let ja = c
        .voice_actors
        .iter()
        .find(|v| v.language.as_deref() == Some("Japanese"));
    let main = c.role.as_deref() == Some("MAIN");
    html! {
        article.ch {
            div.ch-media.solo[ja.is_none()] {
                a.ch-pic href=(super::people::character_href(c.id)) aria-label=(c.name) tabindex="-1" {
                    (avatar(c.image.as_ref(), &c.name, "av-ch"))
                }
                @if let Some(v) = ja {
                    a.ch-pic href=(super::people::person_href(v.id)) aria-label=(v.name) tabindex="-1" { (avatar(v.image.as_ref(), &v.name, "av-va")) }
                }
            }
            div.ch-info {
                div.ch-l {
                    a.ch-name href=(super::people::character_href(c.id)) title=(c.name) { (c.name) }
                    @if let Some(r) = &c.role { span.ch-sub.is-main[main] { (label("role", r)) } }
                }
                @if let Some(v) = ja {
                    a.ch-r href=(super::people::person_href(v.id)) title=(v.name) {
                        span.ch-va-name { (v.name) }
                        span.ch-sub { "Seyyu" }
                    }
                }
            }
        }
    }
}

/// Jamoa: API'ning birinchi sahifasi, to'liq ro'yxat — `/anime/{id}/staff`.
fn staff_section(b: &Bundle) -> Markup {
    let total = b.staff.total();
    html! {
        section.sec.reveal #staff aria-labelledby="h-st" {
            (head_link("h-st", "Mualliflar", "Asar ustida ishlaganlar", total, (total as usize > b.staff.data.len()).then(|| format!("{}/staff", href(b.title.id)))))
            div.staff.stagger {
                @for (i, s) in b.staff.data.iter().enumerate() { div.st style={ "--n:" (i.min(11)) } { (staff(s)) } }
            }
        }
    }
}

fn staff(s: &Staff) -> Markup {
    html! {
        a.sf href=(super::people::person_href(s.id)) {
            (avatar(s.image.as_ref(), &s.name, "av-sf"))
            div.sf-body {
                span.sf-name { (s.name) @if let Some(n) = s.name_native.as_ref().filter(|n| **n != s.name) { " " span.sf-native lang="ja" { (n) } } }
                span.sf-roles title=(s.roles.join(", ")) { (s.roles.join(" · ")) }
            }
        }
    }
}

/// Har ustunda (Opening / Ending) dastlab 3 tadan.
fn themes(b: &Bundle) -> Markup {
    let (op, ed): (Vec<_>, Vec<_>) = b.themes.data.iter().partition(|t| t.kind == "OP");
    let hidden = op.len().saturating_sub(LIM_THEMES.1) + ed.len().saturating_sub(LIM_THEMES.1);
    html! {
        section.sec.reveal #music aria-labelledby="h-mu" data-clp {
            (head("h-mu", "Musiqa", "Opening va ending qoʻshiqlari", Some(b.themes.data.len() as u64)))
            div.themes data-clp-body {
                @for (name, list) in [("Opening", &op), ("Ending", &ed)] {
                    @if !list.is_empty() {
                        div.theme-col {
                            h3.trend-head { i {} (name) }
                            @for (i, t) in list.iter().enumerate() {
                                @let (cls, k) = lim(i, LIM_THEMES);
                                div.theme.x[cls == "x"].xm[cls == "xm"] style=[k] {
                                    span.theme-n.mono { (if t.kind == "OP" { "OP" } else { "ED" }) (t.sequence.unwrap_or(1)) }
                                    span.theme-body {
                                        span.theme-song { (icon("music", "i-4 t-p")) (t.song.as_deref().unwrap_or("Nomaʼlum")) }
                                        span.theme-meta {
                                            @if let Some(a) = &t.artist { (a) }
                                            @if let Some(e) = &t.episodes { span.muted { " · " (e) "-epizodlar" } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            @if hidden > 0 { div.list-actions { (toggle_m(op.len() <= LIM_THEMES.0 && ed.len() <= LIM_THEMES.0, "open", "Barchasini koʻrsatish", "Yopish")) } }
        }
    }
}

/// Dastlab 8 ta, qolgani "Barchasini ko'rsatish" bilan.
fn relations(b: &Bundle) -> Markup {
    let n = b.relations.data.len();
    html! {
        section.sec.reveal #related aria-labelledby="h-rel" data-clp {
            div.sec-head {
                div {
                    h2 #h-rel { "Bogʻliq " span.sec-count { (num(n as u64)) } }
                    p { "Oldingi va keyingi qismlar, asl manba" }
                }
                // Butun franshiza — barcha fasllar ko'rish tartibida
                a.sec-all href=(super::franchise::href(b.title.id)) { (icon("nodes", "i-4_5")) "Franshiza" (icon("chevron-right", "i-5")) }
            }
            // Umumiy anime kartasi (telefonda 3 ustun), bog'liqlik turi poster tepasida
            div.ct-grid.rels.stagger data-clp-body {
                @for (i, r) in b.relations.data.iter().enumerate() { (relation_card(&r.relation, &r.title, i)) }
            }
            @if n > LIM_RELATIONS.1 { div.list-actions { (toggle_m(n <= LIM_RELATIONS.0, "open", &format!("Barchasini koʻrsatish ({n})"), "Yopish")) } }
        }
    }
}

fn relation_card(rel: &str, c: &Card, i: usize) -> Markup {
    let (cls, k) = lim(i, LIM_RELATIONS);
    let badge = label("relation", rel);
    super::ui::anime_card_with(c, i, &super::ui::CardOpts { badge: Some(&badge), class: cls, style: k.as_deref() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_only_when_api_has_one() {
        let mut b = fixture();
        assert!(!render(&b, &Community::default()).contains("an-logo"));
        b.title.images.logo = serde_json::from_str(
            r#"{"small":null,"max":{"url":"https://cdn.kawaii.uz/api/title/4895/logo/x_s_max.avif","width":800,"height":177}}"#,
        )
        .unwrap();
        let html = render(&b, &Community::default());
        assert!(html.contains("an-logo"));
        assert!(html.contains("logo/x_s_max.avif"));
        assert!(html.contains("--lw:2.126"));
        assert_eq!(html.matches("<h1").count(), 1);
    }

    #[test]
    fn square_emblem_logos_are_not_shown() {
        let mut b = fixture();
        b.title.images.logo = serde_json::from_str(
            r#"{"small":null,"max":{"url":"https://cdn.kawaii.uz/api/title/1/logo/emblem_max.avif","width":600,"height":460}}"#,
        )
        .unwrap();
        assert!(!render(&b, &Community::default()).contains("emblem_max.avif"));
    }

    fn fixture() -> Bundle {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/anime-4895");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}.json")).unwrap();
        Bundle {
            title: serde_json::from_str(&read("title")).unwrap(),
            episodes: serde_json::from_str(&read("episodes")).unwrap(),
            characters: serde_json::from_str(&read("characters")).unwrap(),
            staff: serde_json::from_str(&read("staff")).unwrap(),
            relations: serde_json::from_str(&read("relations")).unwrap(),
            images: serde_json::from_str(&read("images")).unwrap(),
            streaming: serde_json::from_str(&read("streaming")).unwrap(),
            themes: serde_json::from_str(&read("themes")).unwrap(),
            trailers: serde_json::from_str(&read("trailers")).unwrap(),
            promos: Default::default(),
            fandubs: serde_json::from_str(&read("fandubs")).unwrap(),
        }
    }

    #[test]
    fn ids() {
        assert_eq!(parse_id("4895"), Some(4895));
        assert_eq!(parse_id("4895-jodugarlar-jangi"), Some(4895));
        assert_eq!(parse_id("jodugarlar"), None);
        assert_eq!(parse_id("0"), None);
        assert_eq!(age_short("R (17+ (violence & profanity))"), "17+");
        assert_eq!(age_short("PG-13 - Teens 13 or older"), "13+");
        assert_eq!(compact(3_133_942), "3.1M");
        assert_eq!(compact(64_680), "64.7K");
    }

    #[test]
    fn renders_every_section_from_real_api_data() {
        let b = fixture();
        let html = render(&b, &Community::default());
        for s in [
            "Jodugarlar jangi",
            "Tavsif",
            "MyAnimeList",
            "Epizodlar",
            "Ryomen Sukuna",
            "Personajlar",
            "Satoru Gojou",
            "Yuuichi Nakamura",
            "Jamoa",
            "Gege Akutami",
            "Musiqa",
            "Kaikai Kitan",
            "Bogʻliq",
            "Davomi",
            "Kuz 2020",
            "3-oktyabr, 2020",
            "MyAnimeList",
            "RIyb52EMx8c",
            "Shounen",
        ] {
            assert!(html.contains(s), "sahifada yo'q: {s}");
        }
        // Keraksiz bo'limlar olib tashlangan: fandublar (pleyer sahifasida bo'ladi), qayerda ko'rish, tashqi havolalar
        // (fandub nomlari faqat "Bildirishnomalar" oynasida — ovoz tanlovi)
        assert!(!html.contains("id=\"fandubs\""));
        for s in ["Amazon Prime Video", "myanimelist.net/anime/40748", "Qayerda koʻrish"] {
            assert!(!html.contains(s), "sahifada bo'lmasligi kerak: {s}");
        }
        assert!(!html.contains("id=\"gallery\""), "rasmlar bo'limi ko'rsatilmaydi");
        assert_eq!(html.matches("<h1").count(), 1);
        assert!(!html.contains("\" class=\""));
        // Tavsif faqat o'zbekcha — til tugmalari yo'q
        assert!(!html.contains("data-desc="));
        // "Ortga" va yo'l qatori yo'q
        assert!(!html.contains("class=\"navrow\""));
    }

    #[test]
    fn trailers_prefer_kawaii_cdn_then_youtube() {
        let mut b = fixture();
        b.title.trailer_youtube = Some("FALLBACK".into());
        // Promo yo'q, CDN yo'q — asosiy YouTube treyler
        assert!(matches!(
            clips(&b).as_slice(),
            [Clip::YouTube { id: "FALLBACK", .. }]
        ));
        b.promos.data = vec![
            api::Promo {
                id: 1,
                kind: "pv".into(),
                name: "1-PV".into(),
                name_original: Some("PV 1".into()),
                youtube: Some("AAA".into()),
                trailer_id: Some(10),
            },
            api::Promo {
                id: 2,
                kind: "teaser".into(),
                name: "Tizer".into(),
                name_original: None,
                youtube: Some("BBB".into()),
                trailer_id: None,
            },
        ];
        b.trailers.data = vec![api::Trailer {
            id: 10,
            kind: "pv".into(),
            name: Some("1-PV".into()),
            name_original: Some("PV 1".into()),
            video: Some("https://cdn.kawaii.uz/trailers/4895/p1-1/video.mp4".into()),
            width: Some(1920),
            height: Some(1080),
            promo_id: Some(1),
            ..Default::default()
        }];
        let c = clips(&b);
        assert_eq!(
            c.len(),
            2,
            "yuklangan promo YouTube'dan takrorlanmaydi, asosiy treyler kerak emas"
        );
        assert!(matches!(c[0], Clip::Cdn(_, Some("AAA"))));
        assert!(matches!(c[1], Clip::YouTube { id: "BBB", .. }));
        let html = render(&b, &Community::default());
        // Havola sahifada yo'q — pleyer uni Kawaii ID bilan oladi
        assert!(!html.contains("video.mp4"));
        assert!(html.contains("data-kind=\"trailer\" data-id=\"10\" data-yt=\"AAA\""));
        assert!(html.contains("data-kind=\"youtube\" data-id=\"\" data-yt=\"BBB\""));
        assert!(html.contains("data-kp-goto=\"1\""));
        for s in [
            "1-PV",
            "PV 1",
            "<span class=\"kp-hd\">1080p</span>",
            "Tizer",
            "i.ytimg.com/vi/BBB",
        ] {
            assert!(html.contains(s), "yo'q: {s}");
        }
        assert!(!html.contains("vi/FALLBACK"));
    }

    #[test]
    fn read_button_and_chapters_tab() {
        let html = render(&fixture(), &Community::default());
        assert!(html.contains("Oʻqishni boshlash"));
        assert!(html.contains("data-view=\"chapters\""));
        assert!(!html.contains("Hozircha mavjud emas"));
    }
}

// ── Hamjamiyat: izohlar, sharhlar (saytning o'z bazasi — `crate::social`) ─────────────────────────────
// Sahifa hamma uchun bir xil (kesh): kim kirgani, nimani yoqtirgani va o'zinikilari `app.js` da `/me/state` bilan
// belgilanadi; yozish/yoqtirish `POST` so'rovlari (`views::me`) — natija HTML bo'lak bo'lib ro'yxatga qo'shiladi.

/// Hamjamiyat ko'rinishlari: har biri alohida tab (asosiy ma'lumot o'rnida ochiladi).
fn community_views(id: i64, cm: &Community) -> Markup {
    html! {
        div.an-view.cm-view data-view="comments" role="tabpanel" aria-label="Izohlar" data-clp data-more-scope hidden {
            (head("h-cm", "Izohlar", "Asar haqidagi fikrlar", Some(cm.comments_total as u64)))
            (comments_panel(id, cm))
        }
        div.an-view.cm-view data-view="reviews" role="tabpanel" aria-label="Sharhlar" data-clp data-more-scope hidden {
            (head("h-rv", "Sharhlar", "Baho va nega aynan shu ball", Some(cm.reviews_total as u64)))
            (reviews_panel(id, cm))
        }
        div.an-view.cm-view data-view="articles" role="tabpanel" aria-label="Taqrizlar" hidden {
            (head("h-ar", "Taqrizlar", "Batafsil maqolalar", None))
            (soon("Taqrizlar tez orada", "Asar haqida batafsil maqola yozish imkoniyati ustida ishlayapmiz."))
        }
        div.an-view.cm-view data-view="forum" role="tabpanel" aria-label="Forum" hidden {
            (head("h-fr", "Forum", "Shu asar boʻyicha muhokamalar", None))
            @if cm.forum.is_empty() {
                (super::ui::empty_state("forum", "Hali mavzu yoʻq", "Shu asar haqida birinchi boʻlib mavzu oching"))
            } @else {
                div.fm-list { @for t in &cm.forum { (super::forum::row(t, false)) } }
            }
            a.btn-ghost.an-fr-new href={ "/forum/new?anime=" (id) } { (icon("plus", "i-4_5")) "Mavzu ochish" }
        }
    }
}

fn soon(title: &str, text: &str) -> Markup {
    super::ui::empty_state("clock", title, text)
}

/// Yozish formasi. Kirmagan bo'lsa yozish maydonida "Yozish uchun Kawaii ID bilan kiring" va "Kirish" (`app.js`).
/// `post` — yuboriladigan manzil; `score` — sharh (1–10 baho tanlash).
pub(crate) fn composer(post: &str, placeholder: &str, score: Option<(i16, i16)>, episode: Option<i64>) -> Markup {
    html! {
        form.composer method="post" action=(post) data-compose {
            @if let Some(e) = episode { input type="hidden" name="episode" value=(e); }
            @if let Some((lo, hi)) = score {
                div.score-pick role="radiogroup" aria-label="Baho" {
                    @for n in (lo..=hi).rev() {
                        label.sp { input type="radio" name="score" value=(n) required; span { (n) } }
                    }
                }
            }
            (super::ui::editor("body", placeholder, if score.is_some() { 8000 } else { 4000 }, html! {
                button.rte-cancel type="button" data-rte-cancel title="Bekor qilish" aria-label="Bekor qilish" { (icon("x", "")) }
                button.rte-send type="submit" title="Yuborish (Ctrl+Enter)" aria-label="Yuborish" { (icon("send", "")) }
                // Kirmagan foydalanuvchiga (yozish maydonida "Yozish uchun Kawaii ID bilan kiring")
                a.rte-login href="/login" data-login data-no-spa { (icon("user", "i-4")) "Kirish" }
            }))
            span.composer-err role="status" {}
        }
    }
}

/// Muhokama bo'limi (yangilik, studiya): sarlavha (soni, "Yangi / Mashhur"), yozish oynasi, ro'yxat — bo'limga
/// yaqinlashganda yoki tab ochilganda yuklanadi (`app.js` `.cm-disc`). `base` — `…/comments`.
pub(crate) fn discussion(base: &str, total: i64, placeholder: &str) -> Markup {
    html! {
        section.ep-cm.cm-disc #comments data-more-scope aria-labelledby="h-disc" {
            div.cm-disc-head {
                h2 #h-disc { "Izohlar" @if total > 0 { " " span.sec-count { (total) } } }
                div.cm-sort role="group" aria-label="Tartib" {
                    button type="button" data-cm-sort="new" aria-pressed="true" { "Yangi" }
                    button type="button" data-cm-sort="top" aria-pressed="false" { "Mashhur" }
                }
            }
            (composer(base, placeholder, None, None))
            div.cm-list data-more-list data-lazy={ (base) "?page=1" } data-lazy-empty="Hali izoh yoʻq — birinchi boʻlib yozing." data-lazy-error="Izohlarni yuklab boʻlmadi — sahifani yangilab koʻring." {}
            @if total > social::PAGE { (more_buttons(&format!("{base}?page=2"), "Koʻproq izohlar")) }
        }
    }
}

/// Izoh/sharh ko'rinishi (umumiy, `ui::cm_*` bilan bir xil): chapda avatar, o'ngda ism, daraja, vaqt, matn, amallar.
fn author_avatar(a: &social::Author) -> Markup {
    html! {
        a.cm-av href={ "/u/" (a.username) } aria-label={ (a.display()) " — profil" } tabindex="-1" {
            (super::ui::id_avatar(a.avatar.as_deref(), a.frame.as_deref(), a.frame_wide, a.display(), "idav-cm"))
        }
    }
}

fn author_line(a: &social::Author, at: chrono::DateTime<chrono::Utc>) -> Markup {
    html! {
        a.cm-name href={ "/u/" (a.username) } { (a.display()) }
        span.cm-lvl title="Kawaii ID darajasi" { small { "LVL" } (a.level) }
        time.cm-time datetime=(at.to_rfc3339()) { (crate::fmt::ago_dt(at)) }
    }
}

/// Izoh (yoki javob). `data-owner` — muallif: o'zinikida "O'chirish" ko'rinadi (`app.js`).
pub(crate) fn comment(anime: i64, c: &social::Comment, reply: bool) -> Markup {
    comment_at(&href(anime), c, reply)
}

/// Izoh — `base` sahifasiga (anime yoki yangilik): javob yozish `{base}/comments?parent=`, javoblar `{base}/replies/`
pub(crate) fn comment_at(base: &str, c: &social::Comment, reply: bool) -> Markup {
    html! {
        article.cm.cm-reply[reply] data-cm=(c.id) data-owner=(c.author.id) {
            (author_avatar(&c.author))
            div.cm-main {
                div.cm-head { (author_line(&c.author, c.created_at)) }
                @if c.deleted {
                    div.cm-body.muted { "Izoh oʻchirilgan" }
                } @else {
                    div.cm-body { (crate::rich::render(&c.body)) }
                }
                div.cm-actions {
                    @if !c.deleted {
                        button.cm-act type="button" data-like={ "comment:" (c.id) } aria-pressed="false" title="Yoqdi" { (icon("like", "i-4")) span { (c.likes) } }
                    }
                    // Javobga ham javob: yangi daraja ochilmaydi — o'sha izoh ostiga, matn boshida @username
                    @if !c.deleted {
                        button.cm-act type="button" data-reply={ (base) "/comments?parent=" (c.parent.unwrap_or(c.id)) } data-reply-to=[reply.then_some(c.author.username.as_str())] { "Javob berish" }
                    }
                    @if !c.deleted {
                        button.cm-act.cm-del type="button" data-del={ "/comments/" (c.id) } hidden { "Oʻchirish" }
                    }
                }
                @if !reply {
                    button.cm-show type="button" data-replies={ (base) "/replies/" (c.id) } data-count=(c.replies) hidden[c.replies == 0] { (icon("chevron-down", "i-4")) span { (c.replies) } " ta javob" }
                }
                @if !reply { div.cm-thread {} }
            }
        }
    }
}

pub(super) fn more_buttons(next: &str, label_text: &str) -> Markup {
    html! {
        div.list-actions {
            button.more type="button" data-more=(next) { (label_text) (icon("chevron-down", "i-4")) }
            button.tgl.only-open type="button" data-tgl="open" data-off="Yopish" data-on="Yopish" aria-expanded="true" { span.tgl-t { "Yopish" } (icon("chevron-down", "i-4")) }
        }
    }
}

fn comments_panel(id: i64, cm: &Community) -> Markup {
    html! {
        (composer(&format!("{}/comments", href(id)), "Fikringizni yozing…", None, None))
        div.cm-list data-more-list data-clp-body data-lazy={ (href(id)) "/comments?page=1" } data-lazy-empty="Hali izoh yoʻq — birinchi boʻlib yozing." {}
        @if cm.comments_total > social::PAGE { (more_buttons(&format!("{}/comments?page=2", href(id)), "Koʻproq izohlar")) }
    }
}

pub(crate) fn review(r: &social::Review) -> Markup {
    let tone = match r.score {
        8..=10 => "s-hi",
        5..=7 => "s-mid",
        _ => "s-lo",
    };
    html! {
        article.cm.rvw data-rv=(r.id) data-owner=(r.author.id) {
            (author_avatar(&r.author))
            div.cm-main {
                div.cm-head {
                    (author_line(&r.author, r.created_at))
                    span.rvw-score.(tone) title="Bergan bahosi" { (icon("star", "i-4")) (r.score) span { "/10" } }
                }
                div.cm-body { (crate::rich::render(&r.body)) }
                div.cm-actions {
                    button.cm-act type="button" data-like={ "review:" (r.id) } aria-pressed="false" title="Foydali" { (icon("like", "i-4")) span { (r.likes) } }
                    button.cm-act.cm-del type="button" data-del={ "/reviews/" (r.id) } hidden { "Oʻchirish" }
                }
            }
        }
    }
}

fn reviews_panel(id: i64, cm: &Community) -> Markup {
    let kr = &cm.rating;
    html! {
        div.rvw-summary {
            span.ks-v { (icon("heart", "i-5")) (format!("{:.2}", kr.score)) }
            span.muted { (num(u64::from(kr.votes))) " foydalanuvchi baholagan · sharh — bahoga qisqa izoh: nega aynan shu ball" }
        }
        (composer(&format!("{}/reviews", href(id)), "Nega aynan shu bahoni berdingiz?", Some((1, 10)), None))
        div.cm-list data-more-list data-clp-body data-lazy={ (href(id)) "/reviews?page=1" } data-lazy-empty="Hali sharh yoʻq — birinchi boʻlib baholang." {}
        @if cm.reviews_total > social::PAGE { (more_buttons(&format!("{}/reviews?page=2", href(id)), "Koʻproq sharhlar")) }
    }
}

/// Hamjamiyat bo'laklari foydalanuvchi bilan o'zgaradi — keshlanmaydi.
pub(super) fn live_fragment(body: Markup, next: Option<i64>) -> Response {
    let mut h = HeaderMap::new();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(n) = next {
        h.insert("x-next-page", HeaderValue::from(n));
    }
    (h, body.into_string()).into_response()
}

#[derive(Deserialize)]
pub struct ListQuery {
    page: Option<i64>,
    /// Epizod sahifasidagi izohlar (`episodes.id`)
    episode: Option<i64>,
}

/// `GET /anime/{id}/comments?page=N[&episode=E]`
pub async fn comments_more(Path(key): Path<String>, Query(q): Query<ListQuery>) -> Response {
    let (Some(id), Some(db)) = (parse_id(&key), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(2).max(1);
    let (total, list) = tokio::join!(social::comments_total(db, id, q.episode), social::comments(db, id, q.episode, page));
    let next = (page * social::PAGE < total).then_some(page + 1);
    // Birinchi sahifa (tab ochilganda) — to'g'ridan-to'g'ri; keyingilari "Ko'proq" bilan ochiladigan qism
    if page == 1 {
        if list.is_empty() {
            let text = if q.episode.is_some() {
                "Shu epizod haqidagi fikringizni birinchi boʻlib yozing — sevimli sahna, taassurot yoki savol."
            } else {
                "Asar haqidagi fikringizni birinchi boʻlib yozing — taassurot, sevimli sahna yoki savol."
            };
            return live_fragment(super::ui::empty_state("comment", "Hali izoh yoʻq", text), None);
        }
        return live_fragment(html! { @for c in &list { (comment(id, c, false)) } }, next);
    }
    live_fragment(html! { @for (i, c) in list.iter().enumerate() { div.x style={ "--k:" (i) } { (comment(id, c, false)) } } }, next)
}

/// `GET /anime/{id}/reviews?page=N`
pub async fn reviews_more(Path(key): Path<String>, Query(q): Query<ListQuery>) -> Response {
    let (Some(id), Some(db)) = (parse_id(&key), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(2).max(1);
    let (total, list) = tokio::join!(social::reviews_total(db, id), social::reviews(db, id, page));
    let next = (page * social::PAGE < total).then_some(page + 1);
    if page == 1 {
        if list.is_empty() {
            return live_fragment(super::ui::empty_state("star", "Hali sharh yoʻq", "Asarga birinchi boʻlib baho bering — 1 dan 10 gacha ball va nega aynan shu baho."), None);
        }
        return live_fragment(html! { @for r in &list { (review(r)) } }, next);
    }
    live_fragment(html! { @for (i, r) in list.iter().enumerate() { div.x style={ "--k:" (i) } { (review(r)) } } }, next)
}

/// `GET /anime/{id}/replies/{izoh}` — izohga javoblar.
/// `GET /anime/{id}/replies/{izoh}?page=N` — izohga javoblar, 20 tadan (`X-Next-Page` — yana bo'lsa).
pub async fn replies(Path((key, parent)): Path<(String, i64)>, Query(q): Query<ListQuery>) -> Response {
    let (Some(id), Some(db)) = (parse_id(&key), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1);
    let (list, more) = social::replies(db, parent, page).await;
    live_fragment(html! { @for c in &list { (comment(id, c, true)) } }, more.then_some(page + 1))
}
