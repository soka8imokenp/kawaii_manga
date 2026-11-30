//! Katalog (`/catalog`): tur (manga, manhwa, manhua, ranobe — tepadagi tablar), janr va teglar (bor bo'lsin /
//! bo'lmasin), holat, yil oralig'i, eng kam baho, asl manba, nashriyot; qidiruv va tartib.
//!
//! Filtrlar oddiy GET forma: JS bo'lmasa ham ishlaydi, manzil ulashiladi. JS bo'lsa — o'zgarish darhol qo'llanadi,
//! natijalar bo'lak (`X-Fragment: 1`) sifatida almashtiriladi, sahifa qayta yuklanmaydi. Ma'lumot — kawaii-api
//! (`GET /titles`, `/genres`, `/tags`), keshlangan (`crate::api`).

use axum::extract::{Query, RawQuery};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::title::score_fmt;
use crate::kinds::{self, Kind};
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Card, Genre, List, TagInfo};
use crate::fmt::{label, num};

/// 30 — 2, 3 va 5 ga bo'linadi: har ekran kengligidagi ustunlar soni bilan qatorlar to'liq bo'ladi (`.ct-grid`)
pub const PER_PAGE: u32 = 30;
const MAX_PAGE: u32 = 400;

const STATUSES: &[&str] = &[
    "RELEASING",
    "FINISHED",
    "NOT_YET_RELEASED",
    "HIATUS",
    "CANCELLED",
];
const SOURCES: &[&str] = &["ORIGINAL", "WEB_NOVEL", "LIGHT_NOVEL", "NOVEL", "VIDEO_GAME", "VISUAL_NOVEL", "OTHER"];
/// (manzildagi kalit, API qiymati, yozuv)
pub(super) const SORTS: &[(&str, &str, &str)] = &[
    ("popular", "popularity", "Mashhurligi"),
    ("score", "score", "Bahosi"),
    ("newest", "newest", "Eng yangilari"),
    ("oldest", "oldest", "Eng eskilari"),
    ("title", "title", "Nomi (A–Z)"),
    ("updated", "updated", "Yangilangan"),
];

/// Tanlangan filtrlar (manzildan o'qiladi, noma'lum/yaroqsiz qiymatlar tashlab yuboriladi).
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Filters {
    pub q: String,
    pub sort: usize,
    pub genres: Vec<i64>,
    pub genres_not: Vec<i64>,
    pub tags: Vec<i64>,
    pub tags_not: Vec<i64>,
    /// Asar turi (tepadagi tablar); yo'q — hammasi
    pub kind: Option<Kind>,
    pub statuses: Vec<&'static str>,
    pub sources: Vec<&'static str>,
    pub year_from: Option<i32>,
    pub year_to: Option<i32>,
    pub score: Option<f32>,
    pub studio: Option<i64>,
    pub page: u32,
}

fn push_unique<T: PartialEq>(v: &mut Vec<T>, x: T) {
    if !v.contains(&x) && v.len() < 20 {
        v.push(x);
    }
}

fn pick(list: &[&'static str], v: &str) -> Option<&'static str> {
    list.iter().copied().find(|x| x.eq_ignore_ascii_case(v))
}

impl Filters {
    pub fn parse(raw: &str) -> Self {
        let mut f = Filters {
            page: 1,
            ..Default::default()
        };
        for (k, v) in form_urlencoded::parse(raw.as_bytes()) {
            let v = v.trim();
            if v.is_empty() {
                continue;
            }
            // Ro'yxatlar ham takrorlangan kalit (`genre=1&genre=2`), ham vergul (`genre=1,2`) bilan keladi
            let items = || v.split(',').map(str::trim).filter(|x| !x.is_empty());
            let ids = |dst: &mut Vec<i64>| {
                for x in items() {
                    if let Ok(n) = x.parse::<i64>()
                        && n > 0
                    {
                        push_unique(dst, n);
                    }
                }
            };
            let enums = |dst: &mut Vec<&'static str>, list: &[&'static str]| {
                for x in items() {
                    if let Some(e) = pick(list, x) {
                        push_unique(dst, e);
                    }
                }
            };
            match k.as_ref() {
                "q" => f.q = v.chars().take(100).collect(),
                "sort" => f.sort = SORTS.iter().position(|s| s.0 == v).unwrap_or(0),
                "genre" => ids(&mut f.genres),
                "genre_not" => ids(&mut f.genres_not),
                "tag" => ids(&mut f.tags),
                "tag_not" => ids(&mut f.tags_not),
                "type" => f.kind = Kind::parse(v),
                "status" => enums(&mut f.statuses, STATUSES),
                "source" => enums(&mut f.sources, SOURCES),
                "year_from" => f.year_from = v.parse().ok().filter(|y| (1900..=2100).contains(y)),
                "year_to" => f.year_to = v.parse().ok().filter(|y| (1900..=2100).contains(y)),
                "score" => f.score = v.parse().ok().filter(|s: &f32| *s > 0.0 && *s <= 10.0),
                "studio" => f.studio = v.parse().ok().filter(|n| *n > 0),
                "page" => f.page = v.parse().unwrap_or(1).clamp(1, MAX_PAGE),
                _ => {}
            }
        }
        // Bir janr/teg ham "bor", ham "yo'q" bo'lsa — "yo'q" ustun
        let (gn, tn) = (f.genres_not.clone(), f.tags_not.clone());
        f.genres.retain(|g| !gn.contains(g));
        f.tags.retain(|t| !tn.contains(t));
        if let (Some(a), Some(b)) = (f.year_from, f.year_to)
            && a > b
        {
            (f.year_from, f.year_to) = (Some(b), Some(a));
        }
        f
    }

    /// Sahifa manzilidagi juftliklar (tartib va sahifadan tashqari): faol filtr "chip"lari ham shulardan.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        let mut p: Vec<(&'static str, String)> = Vec::new();
        if !self.q.is_empty() {
            p.push(("q", self.q.clone()));
        }
        if let Some(k) = self.kind {
            p.push(("type", k.key().to_string()));
        }
        let mut each = |k: &'static str, v: Vec<String>| p.extend(v.into_iter().map(|x| (k, x)));
        each("genre", self.genres.iter().map(i64::to_string).collect());
        each(
            "genre_not",
            self.genres_not.iter().map(i64::to_string).collect(),
        );
        each("tag", self.tags.iter().map(i64::to_string).collect());
        each(
            "tag_not",
            self.tags_not.iter().map(i64::to_string).collect(),
        );
        each(
            "status",
            self.statuses.iter().map(|s| s.to_string()).collect(),
        );
        each(
            "source",
            self.sources.iter().map(|s| s.to_string()).collect(),
        );
        each(
            "year_from",
            self.year_from.map(|x| x.to_string()).into_iter().collect(),
        );
        each(
            "year_to",
            self.year_to.map(|x| x.to_string()).into_iter().collect(),
        );
        each("score", self.score.map(score_fmt).into_iter().collect());
        each(
            "studio",
            self.studio.map(|x| x.to_string()).into_iter().collect(),
        );
        p
    }

    /// Nechta filtr tanlangan (qidiruv va tursiz — tur tablarda ko'rinadi) — telefondagi "Filtrlar" tugmasi nishoni.
    pub fn active(&self) -> usize {
        self.pairs().iter().filter(|(k, _)| *k != "q" && *k != "type").count()
    }

    /// Shu filtrlar, boshqa tur bilan (tablar havolasi).
    fn url_kind(&self, kind: Option<Kind>) -> String {
        let f = Filters { kind, page: 1, ..self.clone() };
        f.url(1)
    }

    fn url_with(pairs: &[(&'static str, String)], sort: usize, page: u32) -> String {
        let mut s = form_urlencoded::Serializer::new(String::new());
        for (k, v) in pairs {
            s.append_pair(k, v);
        }
        if sort > 0 {
            s.append_pair("sort", SORTS[sort].0);
        }
        if page > 1 {
            s.append_pair("page", &page.to_string());
        }
        let q = s.finish();
        if q.is_empty() {
            "/catalog".into()
        } else {
            format!("/catalog?{q}")
        }
    }

    pub fn url(&self, page: u32) -> String {
        Self::url_with(&self.pairs(), self.sort, page)
    }

    /// Shu bitta qiymatsiz manzil (faol filtrni olib tashlash havolasi).
    fn url_without(&self, key: &str, value: &str) -> String {
        let p: Vec<_> = self
            .pairs()
            .into_iter()
            .filter(|(k, v)| !(*k == key && v == value))
            .collect();
        Self::url_with(&p, self.sort, 1)
    }

    /// kawaii-api so'rovi (`GET /titles?…`).
    pub fn api_query(&self) -> String {
        let mut s = form_urlencoded::Serializer::new(String::new());
        s.append_pair("kind", "manga");
        if let Some(k) = self.kind {
            for (key, v) in k.api_pairs() {
                s.append_pair(key, v);
            }
        }
        s.append_pair("limit", &PER_PAGE.to_string());
        s.append_pair("page", &self.page.to_string());
        s.append_pair("sort", SORTS[self.sort].1);
        let csv = |v: Vec<String>| v.join(",");
        let mut opt = |k: &str, v: String| {
            if !v.is_empty() {
                s.append_pair(k, &v);
            }
        };
        opt("q", self.q.clone());
        opt(
            "genre",
            csv(self.genres.iter().map(i64::to_string).collect()),
        );
        opt(
            "genre_not",
            csv(self.genres_not.iter().map(i64::to_string).collect()),
        );
        opt("tag", csv(self.tags.iter().map(i64::to_string).collect()));
        opt(
            "tag_not",
            csv(self.tags_not.iter().map(i64::to_string).collect()),
        );
        opt("status", self.statuses.join(","));
        opt("source", self.sources.join(","));
        opt(
            "year_from",
            self.year_from.map(|x| x.to_string()).unwrap_or_default(),
        );
        opt(
            "year_to",
            self.year_to.map(|x| x.to_string()).unwrap_or_default(),
        );
        opt(
            "score_min",
            self.score.map(|x| x.to_string()).unwrap_or_default(),
        );
        opt(
            "studio",
            self.studio.map(|x| x.to_string()).unwrap_or_default(),
        );
        s.finish()
    }
}

// ── Marshrutlar ─────────────────────────────────────────────────────────────

/// `GET /catalog` — to'liq sahifa; `X-Fragment: 1` bo'lsa faqat natijalar qismi (JS almashtiradi).
pub async fn handler(RawQuery(raw): RawQuery, headers: HeaderMap) -> Response {
    let f = Filters::parse(raw.as_deref().unwrap_or(""));
    let api = api::get();
    let query = f.api_query();
    let (list, genres, tags) = futures::join!(api.titles(&query), api.genres(), api.tags());
    let list = list.ok();
    let total = list.as_ref().map(|l| l.total());
    let body = results(&f, list.as_deref(), &genres, &tags);
    if headers.contains_key("x-fragment") {
        let mut h = HeaderMap::new();
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        h.insert(header::VARY, HeaderValue::from_static("X-Fragment"));
        if let Some(t) = total {
            h.insert("x-total", HeaderValue::from(t));
        }
        h.insert("x-active", HeaderValue::from(f.active()));
        return (h, body.into_string()).into_response();
    }
    let what = f.kind.map_or("Manga, manhwa va ranobe", Kind::plural);
    let title = if f.q.is_empty() {
        format!("{what} katalogi — Kawaii")
    } else {
        format!("«{}» — {what} — Kawaii", f.q)
    };
    let mut r = layout::page(
        Meta {
            title: &title,
            description: "Manga, manhwa, manhua va ranobe katalogi: tur, janr, teg, yil, holat, baho va boshqa filtrlar bilan qidiring — Kawaii.",
            path: "/catalog",
            crumbs: vec![layout::Crumb::here("Katalog")],
        },
        page(&f, total, body, &genres, &tags),
    );
    r.headers_mut().insert(
        header::VARY,
        HeaderValue::from_static("Accept-Encoding, X-Fragment"),
    );
    r
}

/// `GET /manga`, `/manhwa`, `/manhua`, `/ranobe` — katalogning shu turi. Boshqa bir bo'lakli manzil — 404.
pub async fn kind_redirect(axum::extract::Path(kind): axum::extract::Path<String>) -> Response {
    match Kind::parse(&kind) {
        Some(k) => axum::response::Redirect::permanent(&format!("/catalog?type={}", k.key())).into_response(),
        None => layout::not_found(),
    }
}

#[derive(Deserialize)]
pub struct TagQuery {
    q: Option<String>,
}

/// `GET /random` — tasodifiy asar: eng mashhur ~600 tadan (sahifa va o'rin tasodifiy) birining sahifasiga
/// yo'naltiradi. Ro'yxat keshdan (2 daqiqa), API ishlamasa — katalog.
pub async fn random() -> Response {
    const PAGES: u64 = 20;
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    // Oddiy aralashtirish (splitmix64) — kriptografik emas, faqat tanlov uchun
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let page = x % PAGES + 1;
    let query = format!("kind=manga&limit={PER_PAGE}&page={page}&sort=popularity");
    let to = match api::get().titles(&query).await {
        Ok(l) if !l.data.is_empty() => {
            super::title::href(l.data[(x >> 32) as usize % l.data.len()].id)
        }
        _ => "/catalog".to_string(),
    };
    let mut h = HeaderMap::new();
    h.insert(header::LOCATION, HeaderValue::from_str(&to).expect("manzil"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    (axum::http::StatusCode::SEE_OTHER, h).into_response()
}

/// `GET /catalog/peek/{id}` — kartaga sichqoncha ~1 s tursa chiqadigan oyna (HTML bo'lak): nom, asl nomi, holati,
/// chiqqan sanasi, boblar, qisqa tavsif, yosh chegarasi, janr va teglar. Bo'lak 10 daqiqa xotirada saqlanadi.
pub async fn peek(axum::extract::Path(id): axum::extract::Path<i64>) -> Response {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static MEMO: OnceLock<Mutex<HashMap<i64, (Instant, String)>>> = OnceLock::new();
    const TTL: Duration = Duration::from_secs(600);
    let memo = MEMO.get_or_init(|| Mutex::new(HashMap::new()));
    let hit = memo
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&id)
        .filter(|(at, _)| at.elapsed() < TTL)
        .map(|(_, s)| s.clone());
    let body = match hit {
        Some(s) => s,
        None => match api::get().title(id).await {
            Ok(t) => {
                let s = peek_html(&t).into_string();
                let mut m = memo.lock().unwrap_or_else(|e| e.into_inner());
                if m.len() > 600 {
                    m.retain(|_, (at, _)| at.elapsed() < TTL);
                }
                m.insert(id, (Instant::now(), s.clone()));
                s
            }
            Err(_) => return axum::http::StatusCode::NOT_FOUND.into_response(),
        },
    };
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=600"),
    );
    (h, body).into_response()
}

fn peek_html(t: &api::Title) -> Markup {
    let original = ["ja-Latn", "en", "ja"]
        .iter()
        .filter_map(|l| t.titles.get(*l))
        .find(|v| !v.eq_ignore_ascii_case(&t.title));
    let adult = super::gate::sensitive_card(&t.card());
    let desc = (!adult)
        .then(|| {
            ["uz", "en", "ru"]
                .iter()
                .filter_map(|l| t.descriptions.get(*l))
                .find(|d| !d.trim().is_empty())
                .map(|d| crate::social::excerpt(d, 300))
        })
        .flatten();
    let released = t.dates.start.as_deref().map(crate::fmt::date).or_else(|| t.year.map(|y| y.to_string()));
    let tags: Vec<_> = t.tags.iter().filter(|x| !x.spoiler).collect();
    html! {
        div.pk-in {
            div.pk-head {
                b.pk-t { (t.title) }
                @if let Some(o) = original { span.pk-o { (o) } }
            }
            div.pk-facts {
                div { span { "Holati" } b { (t.status.as_deref().map_or_else(|| "—".to_string(), |s| label("status", s))) } }
                div { span { "Chiqqan" } b { (released.unwrap_or_else(|| "—".into())) } }
                div {
                    span { "Boblar" }
                    b {
                        @if let Some(n) = t.chapters { (n) } @else { "?" }
                        @if let Some(v) = t.volumes { small { " · " (v) " tom" } }
                    }
                }
            }
            @if let Some(d) = desc { p.pk-desc { (d) } }
            div.pk-tags {
                @if let Some(a) = &t.age_rating { span.pk-chip.pk-age title=(a) { (super::title::age_short(a)) } }
                @for g in t.genres.iter().take(5) { span.pk-chip { (g.name) } }
            }
            @if !tags.is_empty() {
                div.pk-tags {
                    @for x in tags.iter().take(3) { span.pk-chip.pk-hash { "#" (x.name) } }
                    @if tags.len() > 3 { span.pk-chip.pk-more { "+" (tags.len() - 3) } }
                }
            }
        }
    }
}

/// `GET /catalog/tags?q=` — teg qidiruvi (o'zbekcha va inglizcha nom bo'yicha), filtrdagi taklif ro'yxati uchun.
pub async fn tag_search(Query(q): Query<TagQuery>) -> Response {
    let needle = q.q.unwrap_or_default().trim().to_lowercase();
    let tags = api::get().tags().await;
    let hits: Vec<&TagInfo> = if needle.is_empty() {
        Vec::new()
    } else {
        let mut v: Vec<(u8, &TagInfo)> = tags
            .iter()
            .filter_map(|t| {
                let (n, o) = (t.name.to_lowercase(), t.original.to_lowercase());
                let rank = if n.starts_with(&needle) || o.starts_with(&needle) {
                    0
                } else if n.contains(&needle) || o.contains(&needle) {
                    1
                } else {
                    return None;
                };
                Some((rank, t))
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        v.into_iter().take(12).map(|(_, t)| t).collect()
    };
    let html = html! {
        @if hits.is_empty() {
            p.ct-sug-empty { @if needle.is_empty() { "Teg nomini yozing" } @else { "Bunday teg topilmadi" } }
        }
        @for t in hits {
            button.ct-sug-item type="button" data-tag-id=(t.id) data-tag-name=(t.name) {
                span { (t.name) }
                @if !t.original.is_empty() && t.original != t.name { span.muted { (t.original) } }
            }
        }
    };
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=3600"),
    );
    (h, html.into_string()).into_response()
}

// ── Sahifa ──────────────────────────────────────────────────────────────────

/// Katalog — bitta "pult" konteyner: tepada sarlavha, tartib va "Tasodifiy", qidiruv, tezkor format tugmalari;
/// ostida chapda natijalar, o'ngda filtrlar ustuni. Janr / teg / mamlakat / manba — ustun ichida ochiladigan
/// ro'yxatlar (pastki panel: orqaga, qidirish, tanlash). Telefonda filtrlar pastdan chiqadigan oynada.
fn page(
    f: &Filters,
    total: Option<u64>,
    results: Markup,
    genres: &[Genre],
    tags: &[TagInfo],
) -> Markup {
    let active = f.active();
    html! {
        form.ct action="/catalog" method="get" role="search" aria-label="Katalog" data-catalog {
            div.ctx {
                div.ctx-top {
                    div.ctx-h {
                        a.ctx-back href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                        h1 { "Katalog" }
                    }
                    div.ctx-tools {
                        label.ct-sort {
                            span.sr-only { "Tartib" }
                            select name="sort" {
                                @for (i, (key, _, text)) in SORTS.iter().enumerate() {
                                    option value=(key) selected[i == f.sort] { (text) }
                                }
                            }
                            (icon("chevron-down", "i-4"))
                        }
                        a.ctx-rand href="/random" data-no-spa title="Tasodifiy asar" { (icon("dice", "i-5")) span { "Tasodifiy" } }
                        button.ct-open type="button" data-ct-open aria-controls="ct-side" aria-expanded="false" {
                            (icon("filter", "i-5")) span { "Filtrlar" }
                            span.ct-badge data-ct-badge hidden[active == 0] { (active) }
                        }
                    }
                }
                // Tur — tablar (oddiy havolalar: JS'siz ham ishlaydi; JS bo'lsa natijalar shu joyda almashadi)
                nav.mg-kinds aria-label="Asar turi" {
                    a.mg-kind.is-on[f.kind.is_none()] href=(f.url_kind(None)) data-kind="" { "Hammasi" }
                    @for k in kinds::ALL {
                        a.mg-kind.is-on[f.kind == Some(k)] href=(f.url_kind(Some(k))) data-kind=(k.key()) { (k.name()) }
                    }
                    @if let Some(k) = f.kind { input type="hidden" name="type" value=(k.key()) data-kind-input; }
                    @else { input type="hidden" name="type" value="" disabled data-kind-input; }
                }
                label.ct-search {
                    (icon("search", "i-5"))
                    span.sr-only { "Qidiruv" }
                    input type="search" name="q" value=(f.q) placeholder="Asar nomi — oʻzbekcha, inglizcha yoki asl tilida" autocomplete="off" enterkeyhint="search" maxlength="100";
                }
                div.ct-layout {
                    div.ct-main #ct-results data-ct-results aria-live="polite" { (results) }
                    // Uzoq pastga tushganda — yuqoriga qaytish tugmasi (app.js ko'rsatadi)
                    button.ct-top type="button" data-ct-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
                    div.ct-scrim data-ct-close {}
                    aside.ct-side #ct-side aria-label="Filtrlar" {
                        div.ct-side-head {
                            h2 { "Filtrlar" }
                            button.icon-btn type="button" data-ct-close aria-label="Yopish" { (icon("x", "i-5")) }
                        }
                        div.ct-side-body { (filters(f, genres, tags)) }
                        div.ct-side-foot {
                            a.btn-ghost href="/catalog" data-ct-reset { "Tozalash" }
                            button.btn-p type="submit" data-ct-apply {
                                span.ct-apply-t { "Koʻrsatish" }
                                span.ct-apply-n { @if let Some(t) = total { " (" (num(t)) ")" } }
                            }
                            a.ctx-rand.ctx-rand-sq href="/random" data-no-spa aria-label="Tasodifiy asar" title="Tasodifiy asar" { (icon("dice", "i-5")) }
                        }
                    }
                }
            }
        }
    }
}

/// Filtrlar ustunidagi bo'lim: sarlavha va ichi.
pub(super) fn group(title: &str, body: Markup) -> Markup {
    html! {
        fieldset.ct-group {
            legend { (title) }
            (body)
        }
    }
}

/// Ochiladigan ro'yxat qatori: nom, tanlanganlar soni ("Har qanday" / "3 ta"), strelka.
fn drill(key: &str, title: &str, n: usize) -> Markup {
    html! {
        button.ct-drill type="button" data-ct-sub-open=(key) {
            span { (title) }
            span.ct-drill-v data-ct-sum=(key) { @if n == 0 { "Har qanday" } @else { (n) " ta" } }
            (icon("chevron-right", "i-4"))
        }
    }
}

/// Ochiladigan ro'yxat oynasi (filtrlar ustuni ichida o'ngdan suriladi): orqaga, nom, tozalash, ixtiyoriy qidiruv.
fn sub(key: &str, title: &str, search: Option<&str>, body: Markup) -> Markup {
    html! {
        section.ct-sub data-ct-sub=(key) aria-label=(title) {
            div.ct-sub-head {
                button.ct-back type="button" data-ct-back aria-label="Orqaga" { (icon("chevron-left", "i-4")) span { (title) } }
                button.ct-sub-clear type="button" data-ct-sub-clear=(key) { "Tozalash" }
            }
            @if let Some(p) = search {
                label.ct-sub-q {
                    (icon("search", "i-4"))
                    input type="search" placeholder=(p) autocomplete="off" aria-label=(p) data-ct-filter;
                }
            }
            div.ct-sub-body { (body) }
        }
    }
}

/// Belgilash qatori (forma checkbox'i): ko'rinishi `:has(input:checked)` bilan — JS'siz ham ishlaydi.
fn check_chip(name: &str, value: &str, text: &str, on: bool) -> Markup {
    html! {
        label.chip-f {
            input.sr-only type="checkbox" name=(name) value=(value) checked[on];
            span { (text) }
        }
    }
}

/// Uch holatli belgi (janr, teg): bo'sh → bor bo'lsin (`name`) → bo'lmasin (`name_not`) → bo'sh. JS bosishda
/// checkbox nomini almashtiradi; JS'siz — oddiy "bor bo'lsin" belgisi.
fn tri_chip(
    name: &str,
    id: i64,
    text: &str,
    count: Option<u64>,
    inc: bool,
    exc: bool,
    removable: bool,
) -> Markup {
    let field = if exc {
        format!("{name}_not")
    } else {
        name.to_string()
    };
    html! {
        label.chip-f.tri data-tri=(name) title="Bir marta — bor boʻlsin, ikki marta — boʻlmasin" {
            input.sr-only type="checkbox" name=(field) value=(id) checked[inc || exc];
            span.tri-mark aria-hidden="true" { (icon("plus", "i-3 tri-plus")) (icon("minus", "i-3 tri-minus")) }
            span.tri-t { (text) }
            @if let Some(n) = count { span.chip-n { (super::title::compact(n)) } }
            @if removable { button.chip-x type="button" data-tag-rm aria-label="Olib tashlash" { (icon("x", "i-3_5")) } }
        }
    }
}

fn filters(f: &Filters, genres: &[Genre], tags: &[TagInfo]) -> Markup {
    filters_with(f, genres, tags, html! {})
}

/// Filtrlar ustuni; `extra` — boshqa sahifaning qo'shimcha bo'limlari (masalan, personajlarda "Faqat bosh qahramonlar"),
/// ro'yxat boshida
pub(super) fn filters_with(f: &Filters, genres: &[Genre], tags: &[TagInfo], extra: Markup) -> Markup {
    let tag_name = |id: i64| {
        tags.iter()
            .find(|t| t.id == id)
            .map_or_else(|| format!("#{id}"), |t| t.name.clone())
    };
    html! {
        div.ct-root {
            (extra)
            div.ct-drills {
                (drill("genre", "Janrlar", f.genres.len() + f.genres_not.len()))
                (drill("tag", "Teglar", f.tags.len() + f.tags_not.len()))
                (drill("source", "Asl manba", f.sources.len()))
            }
            (group("Chiqqan yili", html! {
                div.ct-range {
                    input type="number" name="year_from" value=[f.year_from] placeholder="Dan" min="1900" max="2100" inputmode="numeric" aria-label="Yildan";
                    span { "—" }
                    input type="number" name="year_to" value=[f.year_to] placeholder="Gacha" min="1900" max="2100" inputmode="numeric" aria-label="Yilgacha";
                }
            }))
            (group("Eng kam baho", html! {
                div.ct-score {
                    input type="range" name="score" min="0" max="10" step="0.5" value=(f.score.unwrap_or(0.0)) aria-label="Eng kam baho" data-ct-score;
                    output.ct-score-v data-ct-score-v { @if let Some(s) = f.score { (icon("star", "i-4")) (score_fmt(s)) "+" } @else { "Farqi yoʻq" } }
                }
            }))
            (group("Holati", html! {
                div.ct-checks.one { @for x in STATUSES { (check_chip("status", x, &label("status", x), f.statuses.contains(x))) } }
            }))
        }
        (sub("genre", "Janrlar", Some("Janrlarni filtrlash"), html! {
            p.ct-hint { "Bir marta bosing — boʻlsin, yana bosing — boʻlmasin" }
            div.ct-list {
                @for g in genres {
                    (tri_chip("genre", g.id, &g.name, Some(g.titles), f.genres.contains(&g.id), f.genres_not.contains(&g.id), false))
                }
                @if genres.is_empty() { p.ct-hint { "Janrlar hozir yuklanmadi" } }
            }
        }))
        (sub("tag", "Teglar", None, html! {
            div.ct-tag-search {
                (icon("search", "i-4"))
                input #ct-tag-q type="search" placeholder="Teg qidirish: samuray, maktab, vaqt sayohati…" autocomplete="off" aria-label="Teg qidirish" aria-controls="ct-sug" data-ct-tag-q;
            }
            div.ct-sug #ct-sug data-ct-sug hidden {}
            p.ct-hint { "Tanlangan teglar — bir marta bosing: boʻlsin / boʻlmasin" }
            div.ct-list data-ct-tags {
                @for id in &f.tags { (tri_chip("tag", *id, &tag_name(*id), None, true, false, true)) }
                @for id in &f.tags_not { (tri_chip("tag", *id, &tag_name(*id), None, false, true, true)) }
            }
        }))
        (sub("source", "Asl manba", None, html! {
            div.ct-list { @for x in SOURCES { (check_chip("source", x, &label("source", x), f.sources.contains(x))) } }
        }))
        @if let Some(s) = f.studio { input type="hidden" name="studio" value=(s); }
    }
}

// ── Natijalar ───────────────────────────────────────────────────────────────

pub(super) fn chip_text(k: &str, v: &str, genres: &[Genre], tags: &[TagInfo]) -> String {
    let genre = |v: &str| {
        genres
            .iter()
            .find(|g| g.id.to_string() == v)
            .map_or_else(|| format!("Janr #{v}"), |g| g.name.clone())
    };
    let tag = |v: &str| {
        tags.iter()
            .find(|t| t.id.to_string() == v)
            .map_or_else(|| format!("Teg #{v}"), |t| t.name.clone())
    };
    match k {
        "q" => format!("«{v}»"),
        "genre" => genre(v),
        "genre_not" => format!("{} emas", genre(v)),
        "tag" => format!("#{}", tag(v)),
        "tag_not" => format!("#{} emas", tag(v)),
        "type" => Kind::parse(v).map_or_else(|| v.to_string(), |k| k.name().to_string()),
        "status" => label("status", v),
        "source" => format!("Manba: {}", label("source", v)),
        "year_from" => format!("{v} yildan"),
        "year_to" => format!("{v} yilgacha"),
        "score" => format!("Baho {v}+"),
        "studio" => "Nashriyot".into(),
        _ => v.into(),
    }
}

fn results(f: &Filters, list: Option<&List<Card>>, genres: &[Genre], tags: &[TagInfo]) -> Markup {
    let pairs = f.pairs();
    html! {
        @if pairs.iter().any(|(k, _)| *k != "type") {
            div.ct-active {
                @for (k, v) in pairs.iter().filter(|(k, _)| *k != "type") {
                    a.ct-act.ex[k.ends_with("_not")] href=(f.url_without(k, v)) data-ct-rm={ (k) ":" (v) } title="Olib tashlash" {
                        span { (chip_text(k, v, genres, tags)) } (icon("x", "i-3_5"))
                    }
                }
                a.ct-act-clear href="/catalog" data-ct-reset { "Hammasini tozalash" }
            }
        }
        @match list {
            None => {
                div.ct-empty {
                    (icon("warning", "i-6"))
                    h2 { "Katalog vaqtincha ishlamayapti" }
                    p { "Maʼlumot manbai javob bermadi. Birozdan keyin qayta urinib koʻring." }
                    a.btn-ghost href=(f.url(f.page)) { "Qayta urinish" }
                }
            }
            Some(l) if l.data.is_empty() => {
                div.ct-empty {
                    (icon("search", "i-6"))
                    h2 { "Hech narsa topilmadi" }
                    p { "Filtrlarni kamaytirib yoki boshqa soʻz bilan qidirib koʻring." }
                    @if !pairs.is_empty() { a.btn-ghost href="/catalog" data-ct-reset { "Filtrlarni tozalash" } }
                }
            }
            Some(l) => {
                div.ct-grid {
                    @for (i, c) in l.data.iter().enumerate() { (card(c, i)) }
                }
                (pager(f, l.total()))
            }
        }
    }
}

/// Asar kartasi — umumiy (`ui::anime_card`).
pub(super) fn card(c: &Card, i: usize) -> Markup {
    super::ui::anime_card(c, i)
}

fn pager(f: &Filters, total: u64) -> Markup {
    let pages = (total.div_ceil(u64::from(PER_PAGE)) as u32).clamp(1, MAX_PAGE);
    if pages <= 1 {
        return html! {};
    }
    let cur = f.page.min(pages);
    // 1 … cur-1 cur cur+1 … N
    let mut nums: Vec<u32> = vec![1, pages];
    for p in cur.saturating_sub(2)..=(cur + 2) {
        if p >= 1 && p <= pages {
            nums.push(p);
        }
    }
    nums.sort_unstable();
    nums.dedup();
    html! {
        nav.pager aria-label="Sahifalar" {
            @if cur > 1 {
                a.pg.pg-nav href=(f.url(cur - 1)) data-page=(cur - 1) rel="prev" aria-label="Oldingi sahifa" { (icon("chevron-left", "i-4")) }
            } @else {
                span.pg.pg-nav.off aria-hidden="true" { (icon("chevron-left", "i-4")) }
            }
            @for (i, p) in nums.iter().enumerate() {
                @if i > 0 && *p > nums[i - 1] + 1 { span.pg-gap { "…" } }
                @if *p == cur {
                    span.pg.is-on aria-current="page" { (p) }
                } @else {
                    a.pg href=(f.url(*p)) data-page=(p) { (p) }
                }
            }
            @if cur < pages {
                a.pg.pg-nav href=(f.url(cur + 1)) data-page=(cur + 1) rel="next" aria-label="Keyingi sahifa" { (icon("chevron-right", "i-4")) }
            } @else {
                span.pg.pg-nav.off aria-hidden="true" { (icon("chevron-right", "i-4")) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_round_trips() {
        let f = Filters::parse(
            "q=+berserk+&type=manhwa&genre=3&genre=17,4&genre_not=4&status=finished&status=xxx&year_from=2020&year_to=2010&score=7.5&sort=score&page=3",
        );
        assert_eq!(f.q, "berserk");
        assert_eq!(f.kind, Some(Kind::Manhwa));
        assert_eq!(f.genres, vec![3, 17]);
        assert_eq!(f.genres_not, vec![4]);
        assert_eq!(f.statuses, vec!["FINISHED"]);
        assert_eq!((f.year_from, f.year_to), (Some(2010), Some(2020)));
        assert_eq!(f.score, Some(7.5));
        assert_eq!(f.page, 3);
        assert_eq!(SORTS[f.sort].0, "score");
        // Manzil → qayta o'qish — o'sha filtrlar
        let again = Filters::parse(f.url(3).trim_start_matches("/catalog?"));
        assert_eq!(again, f);
        let q = f.api_query();
        for part in ["kind=manga", "country=KR", "sort=score", "page=3", "genre=3%2C17", "genre_not=4", "status=FINISHED", "year_from=2010", "score_min=7.5"] {
            assert!(q.contains(part), "{part} yo'q: {q}");
        }
        // Tur tablarda — filtrlar soniga kirmaydi
        assert_eq!(f.active(), 7);
    }

    #[test]
    fn kinds_map_to_api_filters() {
        assert!(Filters::parse("type=ranobe").api_query().contains("format=NOVEL"));
        let manga = Filters::parse("type=manga").api_query();
        assert!(manga.contains("format=MANGA%2CONE_SHOT") && manga.contains("country=JP"));
        assert!(Filters::parse("type=manhua").api_query().contains("country=CN"));
        assert_eq!(Filters::parse("type=anime").kind, None);
    }

    #[test]
    fn empty_query_is_plain_catalog() {
        let f = Filters::parse("q=&type=&year_from=abc");
        assert_eq!(f.url(1), "/catalog");
        assert_eq!(f.active(), 0);
    }

    #[test]
    fn renders_results_and_filters() {
        let list = List {
            data: vec![Card {
                id: 998,
                kind: "manga".into(),
                title: "Chainsaw Man".into(),
                format: Some("MANGA".into()),
                year: Some(2018),
                chapters: Some(232),
                score: Some(8.62),
                ..Default::default()
            }],
            meta: Some(api::Meta { page: Some(1), limit: Some(24), total: Some(100) }),
        };
        let genres = vec![Genre { id: 3, name: "Jangari".into(), titles: 1349 }];
        let f = Filters::parse("genre=3&page=2&type=manga");
        let html = page(&f, Some(100), results(&f, Some(&list), &genres, &[]), &genres, &[]).into_string();
        for s in [
            "Chainsaw Man",
            "/manga/998",
            "232 bob",
            "8.6",
            "Jangari",
            "page=3",
            "data-ct-rm=\"genre:3\"",
            "name=\"genre\" value=\"3\" checked",
            "Manhwa",
        ] {
            assert!(html.contains(s), "yo'q: {s}");
        }
        assert!(!html.contains("\" class=\""));
    }
}
