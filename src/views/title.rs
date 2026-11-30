//! Asar sahifasi (`/manga/{id}` — manga, manhwa, manhua, ranobe): banner va nom, chapda poster va tugmalar, o'ngda
//! tablar — Asosiy (tavsif, teglar, anime moslashuvlari, bog'liq asarlar), Boblar, Personajlar, Mualliflar, Izohlar,
//! Sharhlar. Tab bosilganda kontent shu joyda almashadi.
//!
//! Sahifa keshlanadi (`PageCache`, har asar alohida), ma'lumot — `api::Api` keshida. Personaj va odam sahifalari
//! anime.kawaii.uz'da (ma'lumot bir xil — kawaii-api), anime moslashuvlari ham o'sha yerga olib boradi.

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
use crate::api::{self, Bundle, Card, Character, Image, Staff, Title};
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

/// Har asar uchun alohida sahifa keshi (oldindan siqilgan).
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
            // Kattalar uchun asar: ruxsat bo'lmasa sahifa o'rniga ogohlantirish (rasmlar umuman yuborilmaydi)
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
            tracing::error!("asar {id}: kawaii-api ishlamayapti: {e}");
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

/// `GET /manga/{id}/characters?page=N` — asarning hamma personajlari.
pub async fn characters_page(Path(key): Path<String>, Query(q): Query<PageQuery>) -> Response {
    people_page(&key, q.page.unwrap_or(1), true).await
}

/// `GET /manga/{id}/staff?page=N` — mualliflar, tarjimonlar, nashr jamoasi.
pub async fn staff_page(Path(key): Path<String>, Query(q): Query<PageQuery>) -> Response {
    people_page(&key, q.page.unwrap_or(1), false).await
}

async fn people_page(key: &str, page: u32, chars: bool) -> Response {
    let Some(id) = parse_id(key) else { return layout::not_found() };
    let b = match api::get().bundle(id).await {
        Ok(b) => b,
        Err(api::Error::NotFound) => return layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("asar {id}: kawaii-api ishlamayapti: {e}");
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
                (super::ui::pager(|p| if p > 1 { format!("{base}?page={p}") } else { base.clone() }, page, pages))
            }
        },
    )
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
}

impl Community {
    pub async fn load(id: i64) -> Self {
        let Some(db) = crate::db::get() else { return Self::default() };
        // Izoh va sharhlar ro'yxati sahifa bilan kelmaydi — tab ochilganda yuklanadi (`app.js` `[data-lazy]`)
        let (comments_total, reviews_total, rating) = tokio::join!(
            social::comments_total(db, id, None),
            social::reviews_total(db, id),
            social::rating(db, id),
        );
        Self { comments_total, reviews_total, rating }
    }
}

pub fn render(b: &Bundle, cm: &Community) -> String {
    let t = &b.title;
    let kind = Kind::of(t);
    let uz = uz_description(t);
    let meta_desc: String = uz
        .map(|d| d.chars().take(180).collect::<String>())
        .unwrap_or_else(|| format!("{} — oʻzbekcha {}, Kawaii", t.title, kind.name().to_lowercase()));
    let page_title = format!("{} — {} — Kawaii", t.title, kind.name());
    let path = href(t.id);
    let has = Has::of(b);
    let catalog = format!("/catalog?type={}", kind.key());
    layout::render(
        Meta {
            title: &page_title,
            description: &meta_desc,
            path: &path,
            crumbs: vec![layout::Crumb::link(kind.plural(), catalog), layout::Crumb::here(b.title.title.clone())],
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
                        (about(t, uz))
                        @if has.anime { (adaptations(b)) }
                        @if has.relations { (relations(b)) }
                        (mobile_rating(b, cm))
                    }
                    aside.an-side { (info(b)) (reading(t)) }
                }
            }
            div.an-view data-view="chapters" role="tabpanel" aria-label="Boblar" hidden { (chapters(t)) }
            @if has.characters { div.an-view data-view="characters" role="tabpanel" aria-label="Personajlar" hidden { (characters(b)) } }
            @if has.staff { div.an-view data-view="staff" role="tabpanel" aria-label="Mualliflar" hidden { (staff_section(b)) } }
            (community_views(t.id, cm))
            }
        },
    )
}

// ── Telefon uchun qismlar (kompyuterda ko'rinmaydi — u yerda bular yon ustunda va bosh qismda) ─────────────

/// Qisqa ma'lumot — yonga suriladigan qator (turi, holati, boblar, tomlar, nashr, muallif, …) va yosh + janrlar.
fn mobile_facts(b: &Bundle) -> Markup {
    let t = &b.title;
    let authors = authors(b);
    let cells: Vec<(&str, Markup)> = [
        ("Turi", Some(html! { (Kind::of(t).name()) })),
        ("Holati", t.status.as_deref().map(|s| html! { span.(if s == "RELEASING" { "t-live" } else { "" }) { (label("status", s)) } })),
        ("Boblar", t.chapters.map(|n| html! { (n) })),
        ("Tomlar", t.volumes.map(|n| html! { (n) })),
        ("Nashr", t.year.map(|y| html! { (y) })),
        (
            "Muallif",
            (!authors.is_empty()).then(|| html! { @for (i, s) in authors.iter().take(2).enumerate() { @if i > 0 { ", " } (s.name) } }),
        ),
        ("Asl manba", t.source_material.as_deref().filter(|s| *s != "ORIGINAL").map(|s| html! { (label("source", s)) })),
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

/// Asar mualliflari: hikoya va rasm (tarjimon, muharrir va h.k. — "Mualliflar" tabida).
fn authors(b: &Bundle) -> Vec<&Staff> {
    b.staff
        .data
        .iter()
        .filter(|s| s.roles.iter().any(|r| r.starts_with("Story") || r.starts_with("Art") || r.starts_with("Original")))
        .collect()
}

/// Bog'liq asarlardan anime moslashuvlari (anime.kawaii.uz'da) va qolgan manga/ranobe.
fn split_relations(b: &Bundle) -> (Vec<&api::Relation>, Vec<&api::Relation>) {
    b.relations.data.iter().partition(|r| r.title.kind == "anime")
}

/// Qaysi bo'limlarda ma'lumot bor (bo'sh bo'lim ko'rsatilmaydi, tablarda ham yo'q).
struct Has {
    characters: bool,
    staff: bool,
    relations: bool,
    anime: bool,
}

impl Has {
    fn of(b: &Bundle) -> Self {
        let (anime, rest) = split_relations(b);
        Self {
            characters: !b.characters.data.is_empty(),
            staff: !b.staff.data.is_empty(),
            relations: !rest.is_empty(),
            anime: !anime.is_empty(),
        }
    }
}

// ── Bosh qism ───────────────────────────────────────────────────────────────

/// Banner butun eni bo'ylab, ustida poster, nom, qisqa meta qatori (holat, tur, yil, yosh), tugmalar; ikkita baho
/// (Kawaii va MyAnimeList) — kompyuterda o'ng tomonda.
fn hero(b: &Bundle, cm: &Community) -> Markup {
    let t = &b.title;
    let kind = Kind::of(t);
    let banner = t
        .images
        .banner
        .as_ref()
        .or(t.images.backdrop.as_ref())
        .and_then(|i| i.max());
    let poster = t.images.poster.as_ref();
    let originals: Vec<&String> = ["ja-Latn", "en", "ja", "ko", "zh"]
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
    // Birinchi anime moslashuvi (TV bo'lsa — u) — "Animesi" tugmasi anime.kawaii.uz'ga
    let (anime, _) = split_relations(b);
    let first_anime = anime
        .iter()
        .min_by_key(|r| (r.title.format.as_deref() != Some("TV"), r.title.year.unwrap_or(9999)))
        .map(|r| &r.title);
    html! {
        section.an-hero.mg-hero style=[banner.map(|v| format!("--bw:{};--bh:{}", v.width.max(1), v.height.max(1)))] {
            div.an-mtop {
                a.an-mbtn href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                button.an-mbtn type="button" data-share aria-label="Ulashish" title="Ulashish" { (icon("share", "i-4_5")) }
            }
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
                div.an-intro {
                    div.an-id {
                        h1.an-title { (t.title) }
                        @if !originals.is_empty() {
                            p.an-orig { @for (i, o) in originals.iter().take(2).enumerate() { @if i > 0 { span.sep { " / " } } span lang=(orig_lang(t, o)) { (o) } } }
                        }
                    }
                    // Bitta qator: holat, tur, yil, hajm, yosh
                    div.an-meta {
                        @if let Some(s) = &t.status { span.tag-st.(if s == "RELEASING" { "st-live" } else { "st" }) { (label("status", s)) } }
                        span.an-facts {
                            span { a href={ "/catalog?type=" (kind.key()) } { (kind.name()) } }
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
                        // O'quvchi hali yo'q: boblar bo'limi qachon nima bo'lishini aytadi
                        a.btn-watch href="#chapters" data-view-go="chapters" { (icon("book", "i-5")) span { "Oʻqishni boshlash" } }
                        @if let Some(a) = first_anime {
                            a.btn-ghost href=(layout::anime_href(a.id)) title={ "Anime: " (a.title) } { (icon("play-outline", "i-5")) span { "Animesi" } }
                        }
                        button.btn-ghost.btn-sq type="button" data-mark={ "fav_title:" (t.id) } aria-pressed="false" aria-label="Sevimlilarga qoʻshish" title="Sevimli" { (icon("heart", "i-5")) }
                        // Ro'yxat: o'qiyapman, rejada, o'qildi… (`app.js` `[data-list]`, profildagi ro'yxatlar)
                        div.ls-pick data-list=(t.id) {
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

/// Tablar (Asosiy / Boblar / Personajlar / Mualliflar / Izohlar / Sharhlar) — yopishqoq; har biri o'z ko'rinishini
/// ochadi, kontent shu joyda almashadi. Manzil `#chapters` — havola bilan ulashsa bo'ladi.
fn tabbar(h: &Has, b: &Bundle, cm: &Community) -> Markup {
    let tabs: [(bool, &str, &str, Option<u64>); 6] = [
        (true, "overview", "Asosiy", None),
        (true, "chapters", "Boblar", b.title.chapters.map(u64::from)),
        (h.characters, "characters", "Personajlar", Some(b.characters.total())),
        (h.staff, "staff", "Mualliflar", Some(b.staff.total())),
        (true, "comments", "Izohlar", Some(cm.comments_total as u64)),
        (true, "reviews", "Sharhlar", Some(cm.reviews_total as u64)),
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

/// Yon ustun: tepadagi qatorda yo'q ma'lumotlar — mualliflar, nashriyot, nashr sanalari, janrlar, asl manba.
fn info(b: &Bundle) -> Markup {
    let t = &b.title;
    let publishers: Vec<&api::Studio> = t.studios.iter().filter(|s| s.role == "publisher").collect();
    let authors = authors(b);
    let published = match (&t.dates.start, &t.dates.end) {
        (Some(a), Some(e)) if a != e => Some(format!("{} — {}", date(a), date(e))),
        (Some(a), _) => Some(format!("{} dan", date(a))),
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
            "Mualliflar",
            (!authors.is_empty()).then(|| html! {
                @for (i, s) in authors.iter().enumerate() {
                    @if i > 0 { br; }
                    a href=(layout::person_href(s.id)) { (s.name) } " " span.muted { (author_role(&s.roles)) }
                }
            }),
        ),
        (
            "Janrlar",
            (!t.genres.is_empty()).then(|| html! { @for (i, g) in t.genres.iter().enumerate() { @if i > 0 { ", " } a href={ "/catalog?genre=" (g.id) } { (g.name) } } }),
        ),
        (
            "Nashriyot",
            (!publishers.is_empty()).then(|| html! { @for (i, s) in publishers.iter().take(4).enumerate() { @if i > 0 { ", " } (s.name) } }),
        ),
        ("Nashr", published.map(|a| html! { (a) })),
        ("Asl manba", t.source_material.as_deref().filter(|s| *s != "ORIGINAL").map(|s| html! { (label("source", s)) })),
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

/// "Story & Art" → "hikoya va rasm"; "Art (chs 1-179)" → "rasm".
fn author_role(roles: &[String]) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for r in roles {
        let r = r.split(" (").next().unwrap_or(r);
        // "Original Story" — asl asar muallifi (hikoya alohida yozilmaydi)
        let r = r.replace("Original Story", "Original");
        for (en, uz) in [("Original", "asl asar"), ("Story", "hikoya"), ("Art", "rasm")] {
            if r.contains(en) && !parts.contains(&uz) {
                parts.push(uz);
            }
        }
    }
    parts.join(", ")
}

/// Yon ustundagi o'qish holati: o'quvchi tayyor bo'lguncha — qancha bob borligi va "tez orada".
fn reading(t: &Title) -> Markup {
    let kind = Kind::of(t);
    html! {
        div.side-card.mg-read.reveal {
            h2.side-h { "Oʻqish" }
            p.mg-read-t {
                (icon("book", "i-5"))
                span { @if kind.is_text() { "Ranobe oʻquvchisi" } @else { "Oʻquvchi" } " tayyorlanmoqda" }
            }
            p.muted { "Boblar oʻzbek tiliga tarjima qilinib, shu yerda chiqadi. Roʻyxatga qoʻshib qoʻying — yangi bob chiqqanda xabar beramiz." }
        }
    }
}

/// Boblar: o'quvchi va tarjimalar hali yo'q — hajmi va nima bo'lishi.
fn chapters(t: &Title) -> Markup {
    let kind = Kind::of(t);
    html! {
        section.sec #chapters aria-labelledby="h-chap" {
            (head("h-chap", "Boblar", "Oʻzbekcha tarjimalar", t.chapters.map(u64::from)))
            div.mg-soon {
                div.mg-soon-ic { (icon("book", "i-6")) }
                div {
                    h3 { "Tarjimalar tez orada" }
                    p {
                        @if let Some(n) = t.chapters { "Asl nusxada " b { (n) " bob" } @if let Some(v) = t.volumes { ", " b { (v) " tom" } } ". " }
                        @if kind.is_text() { "Ranobe matni qulay oʻquvchida — shrift, fon va qator oraligʻini oʻzingiz tanlaysiz." }
                        @else { "Sahifalar vertikal lenta yoki varaqlab oʻqish rejimida, telefonda ham qulay." }
                    }
                }
            }
        }
    }
}

/// Anime moslashuvlari — anime.kawaii.uz sahifalariga (o'sha yerda tomosha qilinadi).
fn adaptations(b: &Bundle) -> Markup {
    let (anime, _) = split_relations(b);
    html! {
        section.sec.reveal #anime aria-labelledby="h-anime" {
            div.sec-head {
                div {
                    h2 #h-anime { "Anime " span.sec-count { (num(anime.len() as u64)) } }
                    p { "Kawaii Anime'da tomosha qiling" }
                }
            }
            div.ct-grid.rels.stagger {
                @for (i, r) in anime.iter().enumerate() { (relation_card(&r.relation, &r.title, i)) }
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

/// Dastlab nechtasi ko'rinadi: (kompyuter, telefon). Qolgani "Barchasini ko'rsatish" bilan.
const LIM_RELATIONS: (usize, usize) = (10, 6);
const LIM_TAGS: (usize, usize) = (14, 8);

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

/// Personajlar: API'ning birinchi sahifasi, to'liq ro'yxat — alohida sahifada (`/manga/{id}/characters`).
fn characters(b: &Bundle) -> Markup {
    let total = b.characters.total();
    html! {
        section.sec.reveal #characters aria-labelledby="h-ch" {
            (head_link("h-ch", "Personajlar", "Asar qahramonlari", total, (total as usize > b.characters.data.len()).then(|| format!("{}/characters", href(b.title.id)))))
            div.chars.stagger {
                @for (i, c) in b.characters.data.iter().enumerate() { div.st style={ "--n:" (i.min(11)) } { (character(c)) } }
            }
        }
    }
}

/// Personaj kartasi: portret, ismi va roli (bosh qahramon — binafsha). Personaj sahifasi — anime.kawaii.uz'da.
fn character(c: &Character) -> Markup {
    let main = c.role.as_deref() == Some("MAIN");
    let link = layout::character_href(c.id);
    html! {
        article.ch {
            div.ch-media.solo {
                a.ch-pic href=(link) aria-label=(c.name) tabindex="-1" { (avatar(c.image.as_ref(), &c.name, "av-ch")) }
            }
            div.ch-info {
                div.ch-l {
                    a.ch-name href=(link) title=(c.name) { (c.name) }
                    @if let Some(r) = &c.role { span.ch-sub.is-main[main] { (label("role", r)) } }
                }
            }
        }
    }
}

/// Mualliflar: API'ning birinchi sahifasi, to'liq ro'yxat — `/manga/{id}/staff`.
fn staff_section(b: &Bundle) -> Markup {
    let total = b.staff.total();
    html! {
        section.sec.reveal #staff aria-labelledby="h-st" {
            (head_link("h-st", "Mualliflar", "Hikoya, rasm, tarjima va nashr", total, (total as usize > b.staff.data.len()).then(|| format!("{}/staff", href(b.title.id)))))
            div.staff.stagger {
                @for (i, s) in b.staff.data.iter().enumerate() { div.st style={ "--n:" (i.min(11)) } { (staff(s)) } }
            }
        }
    }
}

fn staff(s: &Staff) -> Markup {
    html! {
        a.sf href=(layout::person_href(s.id)) {
            (avatar(s.image.as_ref(), &s.name, "av-sf"))
            div.sf-body {
                span.sf-name { (s.name) @if let Some(n) = s.name_native.as_ref().filter(|n| **n != s.name) { " " span.sf-native lang="ja" { (n) } } }
                span.sf-roles title=(s.roles.join(", ")) { (s.roles.join(" · ")) }
            }
        }
    }
}

/// Bog'liq manga va ranobe (anime moslashuvlari — alohida bo'limda): dastlab 6–10 ta, qolgani tugma bilan.
fn relations(b: &Bundle) -> Markup {
    let (_, list) = split_relations(b);
    let n = list.len();
    html! {
        section.sec.reveal #related aria-labelledby="h-rel" data-clp {
            div.sec-head {
                div {
                    h2 #h-rel { "Bogʻliq " span.sec-count { (num(n as u64)) } }
                    p { "Davomi, oldingi qismlar, asl manba" }
                }
            }
            div.ct-grid.rels.stagger data-clp-body {
                @for (i, r) in list.iter().enumerate() { (relation_card(&r.relation, &r.title, i)) }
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

    fn fixture() -> Bundle {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/manga-2647");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}.json")).unwrap();
        Bundle {
            title: serde_json::from_str(&read("title")).unwrap(),
            characters: serde_json::from_str(&read("characters")).unwrap(),
            staff: serde_json::from_str(&read("staff")).unwrap(),
            relations: serde_json::from_str(&read("relations")).unwrap(),
        }
    }

    #[test]
    fn ids() {
        assert_eq!(parse_id("2647"), Some(2647));
        assert_eq!(parse_id("2647-solo-leveling"), Some(2647));
        assert_eq!(parse_id("solo"), None);
        assert_eq!(age_short("PG-13 - Teens 13 or older"), "13+");
        assert_eq!(compact(64_680), "64.7K");
    }

    #[test]
    fn renders_manga_page_from_real_api_data() {
        let b = fixture();
        let html = render(&b, &Community::default());
        for s in [
            "Solo Leveling",
            "Manhwa",
            "201 bob",
            "15 tom",
            "Boblar",
            "Personajlar",
            "Jin-U Seong",
            "Mualliflar",
            "Chu-Gong",
            "asl asar",
            "Nashriyot",
            "Kakao",
            "Anime",
            "Animesi",
            "anime.kawaii.uz/anime/",
            "MyAnimeList",
            "Tarjimalar tez orada",
        ] {
            assert!(html.contains(s), "sahifada yo'q: {s}");
        }
        // Anime sahifasidan qolgan narsalar yo'q
        for s in ["Epizodlar", "Treyler", "Musiqa", "Seyyu", "Tomosha qilish"] {
            assert!(!html.contains(s), "sahifada bo'lmasligi kerak: {s}");
        }
        assert_eq!(html.matches("<h1").count(), 1);
        assert!(!html.contains("\" class=\""));
    }

    #[test]
    fn author_roles_in_uzbek() {
        assert_eq!(author_role(&["Story & Art".into()]), "hikoya, rasm");
        assert_eq!(author_role(&["Art (chs 1-179)".into()]), "rasm");
        assert_eq!(author_role(&["Original Story".into()]), "asl asar");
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
    }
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
pub(crate) fn comment(title: i64, c: &social::Comment, reply: bool) -> Markup {
    comment_at(&href(title), c, reply)
}

/// Izoh — `base` sahifasiga (asar): javob yozish `{base}/comments?parent=`, javoblar `{base}/replies/`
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

/// `GET /manga/{id}/comments?page=N[&episode=E]`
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
                "Shu bob haqidagi fikringizni birinchi boʻlib yozing — sevimli sahna, taassurot yoki savol."
            } else {
                "Asar haqidagi fikringizni birinchi boʻlib yozing — taassurot, sevimli sahna yoki savol."
            };
            return live_fragment(super::ui::empty_state("comment", "Hali izoh yoʻq", text), None);
        }
        return live_fragment(html! { @for c in &list { (comment(id, c, false)) } }, next);
    }
    live_fragment(html! { @for (i, c) in list.iter().enumerate() { div.x style={ "--k:" (i) } { (comment(id, c, false)) } } }, next)
}

/// `GET /manga/{id}/reviews?page=N`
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

/// `GET /manga/{id}/replies/{izoh}` — izohga javoblar.
/// `GET /manga/{id}/replies/{izoh}?page=N` — izohga javoblar, 20 tadan (`X-Next-Page` — yana bo'lsa).
pub async fn replies(Path((key, parent)): Path<(String, i64)>, Query(q): Query<ListQuery>) -> Response {
    let (Some(id), Some(db)) = (parse_id(&key), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1);
    let (list, more) = social::replies(db, parent, page).await;
    live_fragment(html! { @for c in &list { (comment(id, c, true)) } }, more.then_some(page + 1))
}
