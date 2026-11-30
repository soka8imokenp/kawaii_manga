//! Nashriyotlar: ro'yxat (`/publishers`) va nashriyot sahifasi (`/publisher/{id}`) — anime saytidagi studiyalar bo'limi
//! asosida (kawaii-api'da nashriyotlar ham `/studios`, rol — `publisher`).
//! - Sahifa: banner o'rniga mashhur posterlar devori, logotip "vizitka"da, katta raqamlar qatori; tablar (fandub
//!   sahifasidagi kabi): Asosiy (haqida, eng mashhurlari, faollik grafigi, janrlar), Animelari (rol va tartib joyida
//!   almashadi — `X-Swap: 1`, cheksiz ro'yxat — `X-Fragment: 1`, "Yuqoriga") va Izohlar (yangiliklardagi kabi muhokama).
//! - Ro'yxat: reyting-ma'lumotnoma — o'rin, monogramma/logotip, nomi, animelar soni va o'zi animatsiya qilganlari ulushi;
//!   tartib va "Nashriyotlar / Hammasi" joyida almashadi, ro'yxat cheksiz.
//! Ma'lumot — kawaii-api `/studios`, `/studios/{id}`, `/studios/{id}/titles` (MAL'dan).

use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::anime::{avatar, comment_at, compact, discussion, img, live_fragment, score_fmt, unavailable};
use super::fandub::pager;
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Card, StudioBundle, StudioCard, StudioInfo};
use crate::fmt::{label, num};
use crate::social::{self, Subject};

const PER_PAGE: u32 = 30;
const LIST_PER_PAGE: u32 = 48;
const MAX_PAGE: u32 = 200;

/// Anime'lar filtri: URL qiymati → API qiymati, nomi
const ROLES: [(&str, &str, &str); 4] = [
    ("publisher", "publisher", "Nashr qilgan"),
    ("serialization", "serialization", "Jurnalda"),
    ("licensor", "licensor", "Litsenziar"),
    ("all", "all", "Hammasi"),
];
const TITLE_SORTS: [(&str, &str, &str); 3] = [
    ("newest", "year", "Yangilari"),
    ("score", "score", "Baho"),
    ("popular", "popular", "Mashhurlik"),
];
const LIST_SORTS: [(&str, &str, &str); 4] = [
    ("titles", "titles", "Koʻp asar"),
    ("favorites", "favorites", "Sevimli"),
    ("name", "name", "Nomi (A–Z)"),
    ("newest", "newest", "Yangi tashkil topgan"),
];

#[derive(Deserialize)]
pub struct StudioQuery {
    page: Option<u32>,
    role: Option<String>,
    sort: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    page: Option<u32>,
    q: Option<String>,
    sort: Option<String>,
    all: Option<String>,
}

pub fn href(id: i64) -> String {
    format!("/publisher/{id}")
}

fn pick<'a>(
    list: &'a [(&'a str, &'a str, &'a str)],
    v: Option<&str>,
) -> &'a (&'a str, &'a str, &'a str) {
    v.and_then(|v| list.iter().find(|x| x.0 == v))
        .unwrap_or(&list[0])
}

/// Logotip "vizitka"si: MAL logotiplari oq fonda — shuning uchun doim oq kartochka ichida (qorong'i mavzuda ham).
pub(super) fn logo(card: Option<&api::Image>, name: &str, class: &str, eager: bool) -> Markup {
    html! {
        span class={ "st-logo " (class) } {
            @if let Some(v) = card.and_then(|i| i.small()) { (img(Some(v), name, eager)) }
            @else { (avatar(None, name, "av-st")) }
        }
    }
}

// ── Studiya sahifasi ────────────────────────────────────────────────────────

pub async fn handler(Path(key): Path<String>, Query(q): Query<StudioQuery>, headers: HeaderMap) -> Response {
    let Some(id) = key.parse::<i64>().ok().filter(|n| *n > 0) else {
        return layout::not_found();
    };
    let page = q.page.unwrap_or(1).clamp(1, MAX_PAGE);
    let role = pick(&ROLES, q.role.as_deref());
    let sort = pick(&TITLE_SORTS, q.sort.as_deref());
    match api::get()
        .studio_bundle(id, role.1, sort.1, page, PER_PAGE)
        .await
    {
        // Cheksiz ro'yxat: keyingi sahifa; rol/tartib almashganda — butun ro'yxat (`app.js`)
        Ok(b) if headers.contains_key("x-fragment") => super::me::html_part(title_items(&b, role.0, sort.0, page)),
        Ok(b) if headers.contains_key("x-swap") => super::me::html_part(titles_box(&b, role.0, sort.0, page)),
        Ok(b) => {
            let comments = match crate::db::get() {
                Some(db) => Some(social::comments_total_of(db, Subject::Studio(id)).await),
                None => None,
            };
            let title = format!("{} — manga nashriyoti — Kawaii", b.info.name);
            let desc = format!(
                "{}: {} ta asar{}. Kawaii'da oʻzbek tilida oʻqing.",
                b.info.name,
                b.info.stats.titles,
                years(&b.info).map(|y| format!(", {y}")).unwrap_or_default()
            );
            layout::page(
                Meta {
                    title: &title,
                    description: &desc,
                    path: &href(id),
                    crumbs: vec![layout::Crumb::link("Nashriyotlar", "/publishers"), layout::Crumb::here(b.info.name.clone())],
                },
                render(&b, role.0, sort.0, page, comments),
            )
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("nashriyot {id}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

fn years(s: &StudioInfo) -> Option<String> {
    match (s.stats.first_year, s.stats.last_year) {
        (Some(a), Some(b)) if a != b => Some(format!("{a}–{b}")),
        (Some(a), _) => Some(a.to_string()),
        _ => None,
    }
}

/// Studiyaning asosiy roli (eng ko'p anime'si qaysi rolda) — sarlavha ustidagi yozuv.
fn kind(s: &StudioInfo) -> &'static str {
    let r = |k: &str| s.stats.roles.get(k).copied().unwrap_or(0);
    let max = [
        "studio",
        "producer",
        "licensor",
        "publisher",
        "serialization",
    ]
    .into_iter()
    .max_by_key(|k| (r(k), *k == "publisher"))
    .unwrap_or("publisher");
    // Manga saytida: kitob chiqargan bo'lsa — avvalo nashriyot
    let max = if r("publisher") > 0 { "publisher" } else { max };
    match max {
        "producer" => "Prodyuserlik kompaniyasi",
        "licensor" => "Litsenziar",
        "studio" => "Animatsiya studiyasi",
        "serialization" => "Jurnal",
        _ => "Nashriyot",
    }
}

fn render(b: &StudioBundle, rol: &str, tartib: &str, page: u32, comments: Option<i64>) -> Markup {
    // "Eng mashhurlari" va posterlar devori — faqat nashr qilgan asarlari (kawaii-api ro'yxatida anime'lar ham bor)
    let mut info = b.info.clone();
    info.popular.retain(|c| c.kind != "anime");
    if info.popular.is_empty() {
        info.popular = b.titles.data.iter().filter(|r| r.title.kind != "anime").map(|r| r.title.clone()).take(10).collect();
    }
    let s = &info;
    html! {
        div.fd-page.st-page {
            (hero(s))
            // Tablar: Asosiy, Animelari, Izohlar — panel joyida almashadi, manzilda #titles / #comments
            div.an-bar.fdp-tabs data-tabbar {
                (super::ui::scroller("an-tabs", "Nashriyot sahifasi", Some("tablist"), html! {
                    a.an-tab.is-on href="#overview" role="tab" data-view-go="overview" aria-selected="true" { "Asosiy" }
                    a.an-tab href="#titles" role="tab" data-view-go="titles" aria-selected="false" { "Asarlari" span.an-tab-n { (num(s.stats.titles)) } }
                    @if let Some(n) = comments {
                        a.an-tab href="#comments" role="tab" data-view-go="comments" aria-selected="false" { "Izohlar" @if n > 0 { span.an-tab-n { (num(n as u64)) } } }
                    }
                }))
            }
            div.an-views {
                div.an-view.is-on data-view="overview" role="tabpanel" aria-label="Asosiy" {
                    div.st-grid {
                        div.st-main {
                            @if let Some(a) = s.about.as_deref().map(str::trim).filter(|a| !a.is_empty()) { (about(s, a)) }
                            @if !s.popular.is_empty() { (popular(&s.popular)) }
                        }
                        aside.st-side {
                            @if !s.years.is_empty() { (activity(s)) }
                            @if !s.genres.is_empty() { (genres(s)) }
                            (facts(s))
                        }
                    }
                }
                div.an-view data-view="titles" role="tabpanel" aria-label="Asarlari" hidden {
                    (all_titles(b, rol, tartib, page))
                }
                @if let Some(n) = comments {
                    div.an-view.cm-view data-view="comments" role="tabpanel" aria-label="Izohlar" hidden {
                        (discussion(&format!("{}/comments", href(s.id)), n, "Nashriyot haqida fikringizni yozing…"))
                    }
                }
            }
        }
    }
}

fn hero(s: &StudioInfo) -> Markup {
    let walls: Vec<&api::ImgVariant> = s
        .popular
        .iter()
        .filter_map(|c| c.poster.as_ref().and_then(|p| p.small()))
        .take(8)
        .collect();
    let nums = numbers(s);
    html! {
        section.st-hero {
            @if !walls.is_empty() {
                div.st-wall aria-hidden="true" {
                    @for (i, v) in walls.iter().enumerate() { img src=(v.url) alt="" loading=(if i < 4 { "eager" } else { "lazy" }) decoding="async" style={ "--i:" (i) }; }
                }
            }
            div.st-card {
                (logo(s.logo.as_ref(), &s.name, "st-logo-lg", true))
                div.st-id {
                    p.st-kicker {
                        span { (kind(s)) }
                        @if let Some(e) = &s.established { span.st-dot { "·" } span { (e.get(..4).unwrap_or(e)) "-yildan" } }
                    }
                    h1.st-name { (s.name) }
                    @if let Some(n) = &s.name_native { p.st-native lang="ja" { (n) } }
                    div.st-actions {
                        a.btn-watch href={ "/catalog?studio=" (s.id) } { (icon("book", "i-5")) span { "Katalogda koʻrish" } }
                        button.btn-ghost.fav-btn type="button" data-mark={ "fav_studio:" (s.id) } aria-pressed="false" { (icon("heart", "i-5")) span { "Sevimli" } }
                    }
                }
            }
            dl.st-nums { @for (k, v) in &nums { div { dt { (k) } dd { (v) } } } }
        }
    }
}

/// Katta raqamlar: doim juft son (telefonda 2 ustun — bo'sh katak qolmasin). Asosiylari yetmasa — qo'shimchalaridan.
fn numbers(s: &StudioInfo) -> Vec<(&'static str, Markup)> {
    let st = &s.stats;
    let role = |r: &str| st.roles.get(r).copied().unwrap_or(0);
    let main: Vec<(&'static str, Option<Markup>)> = vec![
        ("Asarlar", Some(html! { (num(st.titles)) })),
        (
            "Nashr qilgan",
            (role("publisher") > 0).then(|| html! { (num(role("publisher"))) }),
        ),
        (
            "Oʻrtacha baho",
            st.avg_score
                .map(|a| html! { (icon("star", "i-5 t-p")) (score_fmt(a)) }),
        ),
        ("Faol yillar", years(s).map(|y| html! { (y) })),
        (
            "Sevimli (MAL)",
            s.favorites
                .filter(|f| *f > 0)
                .map(|f| html! { (icon("heart", "i-5 t-pink")) (compact(f)) }),
        ),
        (
            "Oʻquvchilar (MAL)",
            (st.members > 0).then(|| html! { (compact(st.members)) }),
        ),
    ];
    let top_format = st
        .formats
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)));
    let extra: Vec<(&'static str, Option<Markup>)> = vec![
        (
            "Tashkil topgan",
            s.established
                .as_deref()
                .and_then(|e| e.get(..4))
                .map(|y| html! { (y) }),
        ),
        (
            "Jurnalda",
            (role("serialization") > 0).then(|| html! { (num(role("serialization"))) }),
        ),
        (
            "Asosiy janri",
            s.genres
                .first()
                .map(|g| html! { span.st-num-t { (g.name) } }),
        ),
        (
            "Koʻp formati",
            top_format
                .map(|(f, n)| html! { span.st-num-t { (label("format", f)) } " " small { (n) } }),
        ),
        (
            "Litsenziyalagan",
            (role("licensor") > 0).then(|| html! { (num(role("licensor"))) }),
        ),
    ];
    let mut out: Vec<(&'static str, Markup)> = main
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect();
    let mut rest = extra.into_iter().filter_map(|(k, v)| v.map(|v| (k, v)));
    // Kamida 4 ta va juft
    while out.len() < 4 || out.len() % 2 == 1 {
        match rest.next() {
            Some(x) => out.push(x),
            None => break,
        }
    }
    out
}

fn about(s: &StudioInfo, text: &str) -> Markup {
    let lang = s.about_lang.as_deref().unwrap_or("en");
    html! {
        section.sec.reveal #about aria-labelledby="h-sa" {
            div.sec-head { div { h2 #h-sa { "Nashriyot haqida" } p { @if lang == "uz" { "Oʻzbekcha" } @else { (label("lang", lang)) " — MyAnimeList" } } } }
            (super::ui::description(&[(lang, html! { @for p in text.split('\n').map(str::trim).filter(|p| !p.is_empty()) { p { (p) } } })]))
        }
    }
}

/// Eng mashhurlari: katta tartib raqamli reyting ro'yxati
fn popular(list: &[Card]) -> Markup {
    html! {
        section.sec.reveal #popular aria-labelledby="h-sp" {
            div.sec-head {
                div { h2 #h-sp { "Eng mashhurlari" } p { "Tomoshabinlar soni boʻyicha" } }
                a.sec-all href="#titles" data-view-go="titles" { "Barchasi" (icon("chevron-right", "i-4")) }
            }
            ol.st-top {
                @for (i, c) in list.iter().enumerate() {
                    li {
                        a.st-row.adult[super::gate::sensitive_card(c)] href=(super::anime::kind_href(&c.kind, c.id)) {
                            span.st-rank.mono { (format!("{:02}", i + 1)) }
                            span.st-thumb {
                                @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", i < 4)) } @else { (avatar(None, &c.title, "av-poster")) }
                            }
                            span.st-row-body {
                                span.st-row-name { (c.title) }
                                span.st-row-meta {
                                    @if let Some(f) = &c.format { span { (label("format", f)) } }
                                    @if let Some(y) = c.year { span { (y) } }
                                    @if let Some(n) = c.episodes.filter(|n| *n > 1) { span { (n) " ep" } }
                                }
                            }
                            @if let Some(sc) = c.score { span.st-row-score { (icon("star", "i-4 t-p")) span.mono { (format!("{sc:.1}")) } } }
                        }
                    }
                }
            }
        }
    }
}

/// Animelari manzili: rol, tartib, sahifa (`#titles` — shu tab ochiladi)
fn titles_url(id: i64, r: &str, t: &str, p: u32) -> String {
    let mut q: Vec<String> = Vec::new();
    if r != ROLES[0].0 {
        q.push(format!("role={r}"));
    }
    if t != TITLE_SORTS[0].0 {
        q.push(format!("sort={t}"));
    }
    if p > 1 {
        q.push(format!("page={p}"));
    }
    if q.is_empty() { format!("{}#titles", href(id)) } else { format!("{}?{}#titles", href(id), q.join("&")) }
}

/// Animelari tabi: rol va tartib (joyida almashadi), ro'yxat (cheksiz) va "Yuqoriga"
fn all_titles(b: &StudioBundle, rol: &str, tartib: &str, page: u32) -> Markup {
    let s = &b.info;
    let count = |api_role: &str| -> Option<u64> {
        if api_role == "all" { Some(s.stats.titles) } else { s.stats.roles.get(api_role).copied() }
    };
    let roles: Vec<_> = ROLES.iter().filter(|r| r.0 == rol || count(r.1).is_some_and(|n| n > 0)).collect();
    html! {
        section.st-titles #titles aria-label="Barcha asarlari" {
            div.st-tools {
                @if roles.len() > 2 {
                    div.fdp-filter role="tablist" aria-label="Rol" {
                        @for r in &roles {
                            a.fdp-tab.is-on[r.0 == rol] href=(titles_url(s.id, r.0, tartib, 1)) role="tab" aria-selected=(if r.0 == rol { "true" } else { "false" })
                                data-swap="#st-list" data-swap-key="role" data-swap-val=(r.0) data-swap-default[r.0 == ROLES[0].0] {
                                (r.2) @if let Some(n) = count(r.1) { span.chip-n { (num(n)) } }
                            }
                        }
                    }
                }
                div.seg role="group" aria-label="Tartib" {
                    @for t in &TITLE_SORTS {
                        a.seg-btn.is-on[t.0 == tartib] href=(titles_url(s.id, rol, t.0, 1)) aria-current=[(t.0 == tartib).then_some("true")]
                            data-swap="#st-list" data-swap-key="sort" data-swap-val=(t.0) data-swap-default[t.0 == TITLE_SORTS[0].0] { (t.2) }
                    }
                }
            }
            div #st-list { (titles_box(b, rol, tartib, page)) }
            button.ct-top type="button" data-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
        }
    }
}

/// Ro'yxat (rol/tartib almashganda shu qism keladi)
fn titles_box(b: &StudioBundle, rol: &str, tartib: &str, page: u32) -> Markup {
    html! {
        @if b.titles.data.is_empty() {
            (super::ui::empty_state("search", "Bu yerda hozircha asar yoʻq", "Boshqa rolni tanlab koʻring"))
        } @else {
            div.fdp-titles data-infinite {
                div.ct-grid data-infinite-list { (title_items(b, rol, tartib, page)) }
            }
        }
    }
}

/// Kartalar va sahifalash (cheksiz ro'yxat keyingi sahifani shundan oladi)
fn title_items(b: &StudioBundle, rol: &str, tartib: &str, page: u32) -> Markup {
    let s = &b.info;
    let pages = (b.titles.total().div_ceil(u64::from(PER_PAGE)) as u32).clamp(1, MAX_PAGE);
    let first = (page.saturating_sub(1) * PER_PAGE) as usize;
    html! {
        @for (i, r) in b.titles.data.iter().enumerate() {
            div.fdp-item {
                (super::catalog::card(&r.title, first + i))
                @if rol == "all" && !r.role.is_empty() { span.st-role.(format!("sr-{}", r.role)) { (label("studio", &r.role)) } }
            }
        }
        div.fdp-pager data-infinite-pager { (pager(|p| titles_url(s.id, rol, tartib, p), page.min(pages), pages)) }
    }
}

/// Faollik: har yili nechta anime (birinchi va oxirgi yil orasidagi bo'sh yillar ham — 0)
fn activity(s: &StudioInfo) -> Markup {
    let (Some(first), Some(last)) = (
        s.years.first().map(|y| y.year),
        s.years.last().map(|y| y.year),
    ) else {
        return html! {};
    };
    // Juda uzun tarix — oxirgi 30 yil
    let from = first.max(last - 29);
    let bars: Vec<(i32, u64)> = (from..=last)
        .map(|y| {
            (
                y,
                s.years.iter().find(|x| x.year == y).map_or(0, |x| x.count),
            )
        })
        .collect();
    let max = bars.iter().map(|b| b.1).max().unwrap_or(1).max(1);
    let (best_y, best_n) = bars
        .iter()
        .copied()
        .max_by_key(|b| (b.1, b.0))
        .unwrap_or((last, 0));
    html! {
        div.side-card.reveal {
            h2.side-h { "Faollik" }
            p.st-sub { "Eng samarali yil: " b { (best_y) } " (" (best_n) " ta)" }
            div.st-bars role="img" aria-label={ "Yillar boʻyicha asarlar: " (from) "–" (last) } {
                @for (y, n) in &bars {
                    span.st-bar title={ (y) ": " (n) " ta" } style={ "--h:" (format!("{:.1}", *n as f32 / max as f32 * 100.0)) "%" } { i {} }
                }
            }
            div.st-bars-x { span { (from) } span { (last) } }
        }
    }
}

fn genres(s: &StudioInfo) -> Markup {
    let total: u64 = s.stats.titles.max(1);
    html! {
        div.side-card.reveal {
            h2.side-h { "Janrlari" }
            div.st-genres {
                @for g in &s.genres {
                    a.st-genre href={ "/catalog?genre=" (g.id) "&studio=" (s.id) } title={ (g.count) " ta asar" } {
                        span.st-genre-top { span { (g.name) } span.mono.muted { (format!("{:.0}%", g.count as f32 / total as f32 * 100.0)) } }
                        span.bar { i style={ "width:" (format!("{:.1}", g.count as f32 / total as f32 * 100.0)) "%" } {} }
                    }
                }
            }
        }
    }
}

/// Ma'lumot: raqamlar qatorida yo'qlari (turi, asl va boshqa nomlari, formatlar)
fn facts(s: &StudioInfo) -> Markup {
    let mut formats: Vec<(&String, &u64)> = s.stats.formats.iter().collect();
    formats.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let rows: Vec<(&str, String)> = [
        ("Turi", Some(kind(s).to_string())),
        ("Asl nomi", s.name_native.clone()),
        ("Boshqa nomlari", (!s.alt_names.is_empty()).then(|| s.alt_names.join(", "))),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    html! {
        div.side-card.reveal {
            h2.side-h { "Maʼlumot" }
            dl.facts { @for (k, v) in &rows { div { dt { (k) } dd { (v) } } } }
            @if !formats.is_empty() {
                div.st-formats { @for (f, n) in &formats { span.kv { (label("format", f)) " " b { (n) } } } }
            }
            @let links: Vec<_> = s.links.iter().filter(|l| l.url.starts_with("https://")).take(4).collect();
            @if !links.is_empty() {
                div.st-links { @for l in &links { a href=(l.url) target="_blank" rel="noopener nofollow" { (l.name) (icon("external", "i-3_5")) } } }
            }
        }
    }
}

// ── Izohlar ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CommentsQuery {
    page: Option<i64>,
    sort: Option<String>,
}

fn studio_id(key: &str) -> Option<i64> {
    key.parse::<i64>().ok().filter(|n| *n > 0)
}

/// `GET /studio/{id}/comments?page=N[&sort=top]`
pub async fn comments(Path(key): Path<String>, Query(q): Query<CommentsQuery>) -> Response {
    let (Some(id), Some(db)) = (studio_id(&key), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1);
    let top = q.sort.as_deref() == Some("top");
    let (total, list) = tokio::join!(social::comments_total_of(db, Subject::Studio(id)), social::comments_of(db, Subject::Studio(id), page, top));
    let next = (page * social::PAGE < total).then_some(page + 1);
    let base = href(id);
    if page == 1 {
        if list.is_empty() {
            return live_fragment(super::ui::empty_state("comment", "Hali izoh yoʻq", "Nashriyot haqidagi fikringizni birinchi boʻlib yozing — sevimli ishi, uslubi yoki savol."), None);
        }
        return live_fragment(html! { @for c in &list { (comment_at(&base, c, false)) } }, next);
    }
    live_fragment(html! { @for (i, c) in list.iter().enumerate() { div.x style={ "--k:" (i) } { (comment_at(&base, c, false)) } } }, next)
}

/// `GET /studio/{id}/replies/{izoh}`
pub async fn replies(Path((key, parent)): Path<(String, i64)>, Query(q): Query<CommentsQuery>) -> Response {
    let (Some(id), Some(db)) = (studio_id(&key), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1);
    let (list, more) = social::replies(db, parent, page).await;
    let base = href(id);
    live_fragment(html! { @for c in &list { (comment_at(&base, c, true)) } }, more.then_some(page + 1))
}

#[derive(Deserialize)]
pub struct CommentForm {
    body: String,
    parent: Option<i64>,
}

/// `POST /studio/{id}/comments` → yangi izoh (HTML). Studiya kawaii-api'da bor-yo'qligi tekshiriladi.
pub async fn add_comment(headers: HeaderMap, Path(key): Path<String>, Form(f): Form<CommentForm>) -> Response {
    let Some(id) = studio_id(&key) else {
        return super::me::err(StatusCode::NOT_FOUND, "Nashriyot topilmadi");
    };
    let (s, pool) = match super::me::writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let body = match super::me::clean(&f.body, 4000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    if f.parent.is_none() && api::get().studio(id).await.is_err() {
        return super::me::err(StatusCode::NOT_FOUND, "Nashriyot topilmadi");
    }
    match social::add_to(pool, s.claims.sub, Subject::Studio(id), f.parent, &body, false).await {
        Ok(cid) => match social::comment_by_id(pool, cid).await {
            Some(c) => super::me::html_part(comment_at(&href(id), &c, f.parent.is_some())),
            None => super::me::err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi"),
        },
        Err(social::WriteError::BadParent) => super::me::err(StatusCode::BAD_REQUEST, "Izoh topilmadi"),
        Err(social::WriteError::Db(e)) => {
            tracing::error!("nashriyot izohi: {e}");
            super::me::err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

// ── Studiyalar ro'yxati ─────────────────────────────────────────────────────

/// Ro'yxat manzili
fn list_url(text: &str, tartib: &str, all: bool, p: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !text.is_empty() {
        parts.push(format!("q={}", form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>()));
    }
    if tartib != LIST_SORTS[0].0 {
        parts.push(format!("sort={tartib}"));
    }
    if all {
        parts.push("all=1".into());
    }
    if p > 1 {
        parts.push(format!("page={p}"));
    }
    if parts.is_empty() { "/publishers".to_string() } else { format!("/publishers?{}", parts.join("&")) }
}

pub async fn list(Query(q): Query<ListQuery>, headers: HeaderMap) -> Response {
    let page = q.page.unwrap_or(1).clamp(1, MAX_PAGE);
    let text: String = q.q.as_deref().unwrap_or("").trim().chars().take(100).collect();
    let sort = pick(&LIST_SORTS, q.sort.as_deref());
    let everyone = q.all.as_deref() == Some("1");
    let role = if everyone { "all" } else { "publisher" };
    // Chiziq o'lchovi — eng ko'p animeli studiya (qidiruvdagi ham): barcha sahifalarda bir xil
    let (list, leader) = tokio::join!(api::get().studios(&text, sort.1, role, page, LIST_PER_PAGE), api::get().studios(&text, "titles", role, 1, 1));
    let max = leader.ok().and_then(|l| l.data.first().map(|s| s.titles)).unwrap_or(1).max(1);
    let list = match list {
        Ok(l) => l,
        Err(e) => {
            if let api::Error::Unavailable(e) = e {
                tracing::error!("nashriyotlar: kawaii-api ishlamayapti: {e}");
            }
            return unavailable();
        }
    };
    let total = list.total();
    let pages = (total.div_ceil(u64::from(LIST_PER_PAGE)) as u32).clamp(1, MAX_PAGE);
    let ranked = sort.0 != "name";
    let rows = |page: u32| {
        let first = (page.saturating_sub(1) * LIST_PER_PAGE) as usize;
        html! {
            @for (i, s) in list.data.iter().enumerate() { (row(s, ranked.then_some(first + i + 1), i, max)) }
            div.fdp-pager data-infinite-pager { (pager(|p| list_url(&text, sort.0, everyone, p), page.min(pages), pages)) }
        }
    };
    let body = || {
        html! {
            @if list.data.is_empty() {
                (super::ui::empty_state("search", "Nashriyot topilmadi", &if text.is_empty() { "Boshqa tartibni tanlab koʻring".to_string() } else { format!("«{text}» boʻyicha hech narsa yoʻq") }))
            } @else {
                div.stl-dir data-infinite-list { (rows(page)) }
            }
        }
    };
    if headers.contains_key("x-fragment") {
        return super::me::html_part(rows(page));
    }
    if headers.contains_key("x-swap") {
        return super::me::html_part(body());
    }
    layout::page(
        Meta {
            title: "Manga nashriyotlari — Kawaii",
            description: "Manga nashriyotlari, prodyuserlar va litsenziarlar: logotipi, tarixi va barcha asarlari.",
            path: "/publishers",
            crumbs: vec![layout::Crumb::here("Nashriyotlar")],
        },
        html! {
            header.fm-top.st-top {
                h1 { "Nashriyotlar" " " span.sec-count { (num(total)) } }
                form.fm-search action="/publishers" method="get" role="search" {
                    (icon("search", "i-4_5"))
                    input type="search" name="q" value=(text) placeholder="Nashriyot nomi (masalan, Shueisha)" maxlength="100" aria-label="Nashriyot qidirish" enterkeyhint="search";
                    @if sort.0 != LIST_SORTS[0].0 { input type="hidden" name="sort" value=(sort.0); }
                    @if everyone { input type="hidden" name="all" value="1"; }
                }
            }
            div.stl-tools {
                nav.tabs.tabs-sm role="tablist" aria-label="Tartib" data-tabs {
                    i.tabs-ind aria-hidden="true" {}
                    @for s in &LIST_SORTS {
                        a.tab role="tab" href=(list_url(&text, s.0, everyone, 1)) aria-selected=(if s.0 == sort.0 { "true" } else { "false" })
                            data-swap="#stl-list" data-swap-key="sort" data-swap-val=(s.0) data-swap-default[s.0 == LIST_SORTS[0].0] { (s.2) }
                    }
                }
                div.seg role="group" aria-label="Qaysilari" {
                    a.seg-btn.is-on[!everyone] href=(list_url(&text, sort.0, false, 1)) aria-current=[(!everyone).then_some("true")] data-swap="#stl-list" data-swap-key="all" data-swap-val="1" data-swap-default { "Nashriyotlar" }
                    a.seg-btn.is-on[everyone] href=(list_url(&text, sort.0, true, 1)) aria-current=[everyone.then_some("true")] data-swap="#stl-list" data-swap-key="all" data-swap-val="1" { "Hammasi" }
                }
            }
            div #stl-list data-infinite { (body()) }
            button.ct-top type="button" data-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
        },
    )
}

/// Ro'yxat qatori: o'rin, logotip/monogramma, nomi (asl nomi, yili — bo'lsa), animelar soni va hajm chizig'i
/// (eng ko'p animeli studiyaga nisbatan)
fn row(s: &StudioCard, rank: Option<usize>, i: usize, max: u64) -> Markup {
    let w = (s.titles.min(max) as f32 / max as f32 * 100.0).max(2.0);
    html! {
        a.stl-row href=(href(s.id)) style={ "--n:" (i.min(15)) ";--w:" (format!("{w:.1}")) "%" } {
            @if let Some(r) = rank { span.stl-rank.mono { (format!("{r:02}")) } }
            (logo(s.logo.as_ref(), &s.name, "st-logo-sm", i < 8))
            span.stl-body {
                span.stl-name { (s.name) }
                @if s.name_native.is_some() || s.established.is_some() || s.favorites.is_some_and(|f| f > 0) {
                    span.stl-sub {
                        @if let Some(n) = &s.name_native { span lang="ja" { (n) } }
                        @if let Some(e) = &s.established { span.mono { (e.get(..4).unwrap_or(e)) } }
                        @if let Some(f) = s.favorites.filter(|f| *f > 0) { span.mono { (icon("heart", "i-3_5")) (compact(f)) } }
                    }
                }
                span.stl-share aria-hidden="true" { i {} }
            }
            span.stl-count { b.mono { (num(s.titles)) } small { "asar" } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> StudioBundle {
        StudioBundle {
            info: serde_json::from_str(
                r#"{"id":1,"name":"MAPPA","name_native":"株式会社MAPPA","alt_names":["Maruyama Animation"],"mal_id":569,
                "about":"Studio from Tokyo.","about_lang":"en","established":"2011-06-14","favorites":7000,
                "links":[{"name":"MyAnimeList","url":"https://myanimelist.net/x"},{"name":"bad","url":"javascript:x"}],
                "stats":{"titles":3,"roles":{"studio":2,"producer":1},"formats":{"TV":2,"MOVIE":1},"first_year":2018,"last_year":2022,"avg_score":7.75,"members":1510},
                "years":[{"year":2018,"count":1},{"year":2022,"count":2}],"genres":[{"id":1,"name":"Jangari","count":2}],
                "popular":[{"id":5,"title":"Jodugarlar jangi","format":"TV","year":2020,"score":8.6}]}"#,
            )
            .unwrap(),
            titles: serde_json::from_str(r#"{"data":[{"title":{"id":5,"title":"Jodugarlar jangi"},"role":"studio"}],"meta":{"total":3}}"#).unwrap(),
        }
    }

    #[test]
    fn renders_everything() {
        let h = render(&bundle(), "all", "newest", 1, Some(0)).into_string();
        for s in [
            "MAPPA",
            "株式会社MAPPA",
            "Maruyama Animation",
            "Animatsiya studiyasi",
            "2011-yildan",
            "Studio from Tokyo.",
            "Inglizcha",
            "Eng mashhurlari",
            "Jodugarlar jangi",
            "7.75",
            "2018–2022",
            "7K",
            "Faollik",
            "Jangari",
            "/catalog?genre=1&amp;studio=1",
            "/catalog?studio=1",
            "MyAnimeList",
            "role=all",
            "sort=score",
            "Nashriyot",
        ] {
            assert!(h.contains(s), "yo'q: {s}");
        }
        assert!(!h.contains("javascript:"));
        // 2018..2022 — 5 ustun (bo'sh yillar 0)
        assert_eq!(h.matches("class=\"st-bar\"").count(), 5);
    }
}
