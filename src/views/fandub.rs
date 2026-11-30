//! Fandublar: ro'yxat (`/fandubs`) va fandub sahifasi (`/fandub/{slug}`). Sahifada kawaii-api bergan hamma narsa:
//! banner, logotip, nomi va muqobil nomlari, turi, holati, tili, tashkil topgan sanasi, tasdiqlangani, tavsifi,
//! havolalari, rahbarlari, statistikasi, ovozlashtirgan animelari (ish turi, holati, tayyor epizodlar, sanalar, izoh —
//! holat bo'yicha filtr va sahifalash), a'zolari (rollari, qo'shilgan/ketgan sanasi, ovoz bergan personajlari soni)
//! va ovoz bergan personajlari. Ma'lumot — `/fandubs`, `/fandubs/{slug}`, `…/titles`, `…/members`, `…/cast`.

use axum::extract::{Path, Query};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::anime::{avatar, img, unavailable};
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Account, FandubBundle, FandubCard, FandubInfo, FandubMember};
use crate::fmt::{ago, date, label, num};

const PER_PAGE: u32 = 30;
const LIST_PER_PAGE: u32 = 36;
const MAX_PAGE: u32 = 200;

/// Holat filtri: URL qiymati → API qiymati
const STATUSES: [(&str, &str); 4] = [
    ("ongoing", "ongoing"),
    ("completed", "completed"),
    ("planned", "planned"),
    ("dropped", "dropped"),
];

/// Ro'yxat tartibi: URL qiymati → API qiymati, nomi
const SORTS: [(&str, &str, &str); 4] = [
    ("titles", "titles", "Koʻp anime"),
    ("subscribers", "subscribers", "Obunachilar"),
    ("newest", "newest", "Yangi qoʻshilgan"),
    ("name", "name", "Nomi (A–Z)"),
];

#[derive(Deserialize)]
pub struct FandubQuery {
    page: Option<u32>,
    status: Option<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    page: Option<u32>,
    q: Option<String>,
    sort: Option<String>,
}

// ── Yordamchilar ────────────────────────────────────────────────────────────

fn clean_slug(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect()
}

pub fn href(slug: &str, id: i64) -> String {
    if slug.is_empty() {
        format!("/fandub/{id}")
    } else {
        format!("/fandub/{slug}")
    }
}

/// Havola manzili: faqat `https://`. Telegram uchun `@kanal` / `kanal` ham qabul qilinadi.
fn link_url(kind: &str, v: &str) -> Option<String> {
    let v = v.trim();
    if v.starts_with("https://") {
        return Some(v.to_string());
    }
    if v.starts_with("http://") {
        return Some(v.replacen("http://", "https://", 1));
    }
    if kind == "telegram" {
        let name = v.trim_start_matches('@');
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Some(format!("https://t.me/{name}"));
        }
    }
    None
}

/// Havolalar: Telegram birinchi, qolgani nomi bo'yicha.
fn links(f: &FandubInfo) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = f
        .links
        .iter()
        .filter_map(|(k, val)| Some((k.clone(), link_url(k, val.as_str()?)?)))
        .collect();
    v.sort_by(|a, b| (a.0 != "telegram", &a.0).cmp(&(b.0 != "telegram", &b.0)));
    v
}

fn site_icon(kind: &str) -> &'static str {
    match kind {
        "telegram" => "telegram",
        "instagram" => "instagram",
        "youtube" => "youtube",
        "tiktok" => "tiktok",
        "discord" => "discord",
        "facebook" => "facebook",
        "twitter" | "x" => "twitter",
        "twitch" => "twitch",
        "patreon" => "patreon",
        "threads" => "threads",
        "website" => "globe",
        _ => "external",
    }
}

/// Kawaii ID profilidagi ism, bo'lmasa fandubdagi taxallus.
fn person_name(acc: Option<&Account>, nickname: Option<&str>) -> String {
    acc.and_then(|a| a.display_name.as_deref().or(a.username.as_deref()))
        .or(nickname)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Kawaii foydalanuvchisi")
        .to_string()
}

/// Profil rasmi (Kawaii ID) yoki ismning birinchi harfi.
fn person_avatar(acc: Option<&Account>, name: &str, class: &str) -> Markup {
    match acc
        .and_then(|a| a.avatar.as_deref())
        .filter(|u| u.starts_with("https://"))
    {
        Some(u) => {
            let hue = name.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)) % 360;
            html! { span class={ "av " (class) } style={ "--h:" (hue) } { img src=(u) alt="" loading="lazy" decoding="async"; } }
        }
        None => avatar(None, name, class),
    }
}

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

/// Oddiy sahifalash: ← 1 … N →
pub(super) fn pager(url: impl Fn(u32) -> String, cur: u32, pages: u32) -> Markup {
    if pages <= 1 {
        return html! {};
    }
    let mut nums: Vec<u32> = vec![1, pages];
    nums.extend((cur.saturating_sub(2)..=cur + 2).filter(|p| (1..=pages).contains(p)));
    nums.sort_unstable();
    nums.dedup();
    html! {
        nav.pager aria-label="Sahifalar" {
            @if cur > 1 { a.pg.pg-nav href=(url(cur - 1)) rel="prev" aria-label="Oldingi sahifa" { (icon("chevron-left", "i-4")) } }
            @else { span.pg.pg-nav.off aria-hidden="true" { (icon("chevron-left", "i-4")) } }
            @for (i, p) in nums.iter().enumerate() {
                @if i > 0 && *p > nums[i - 1] + 1 { span.pg-gap { "…" } }
                @if *p == cur { span.pg.is-on aria-current="page" { (p) } } @else { a.pg href=(url(*p)) { (p) } }
            }
            @if cur < pages { a.pg.pg-nav href=(url(cur + 1)) data-page=(cur + 1) rel="next" aria-label="Keyingi sahifa" { (icon("chevron-right", "i-4")) } }
            @else { span.pg.pg-nav.off aria-hidden="true" { (icon("chevron-right", "i-4")) } }
        }
    }
}

// ── Fandub sahifasi ─────────────────────────────────────────────────────────

pub async fn handler(Path(slug): Path<String>, Query(q): Query<FandubQuery>, headers: axum::http::HeaderMap) -> Response {
    let slug = clean_slug(&slug);
    if slug.is_empty() {
        return layout::not_found();
    }
    let page = q.page.unwrap_or(1).clamp(1, MAX_PAGE);
    let status = q
        .status
        .as_deref()
        .and_then(|h| STATUSES.iter().find(|(k, _)| *k == h));
    match api::get()
        .fandub_bundle(&slug, status.map(|s| s.1), page, PER_PAGE)
        .await
    {
        // Cheksiz ro'yxat: keyingi sahifadagi animelar va sahifalash (`app.js` `[data-infinite]`)
        Ok(b) if headers.contains_key("x-fragment") => super::me::html_part(title_items(&b, status.map(|s| s.0), page)),
        Ok(b) => {
            let ((list, total), recent) = tokio::join!(
                async {
                    match crate::db::get() {
                        Some(db) => tokio::join!(crate::posts::for_fandub(db, b.info.id, None), crate::posts::count(db, b.info.id)),
                        None => (Vec::new(), 0),
                    }
                },
                api::get().recent_voices(None, Some(&b.info.slug), 30)
            );
            // Bir animedan bittadan (eng so'nggisi), 6 tagacha
            let mut recent: Vec<api::Voice> = recent.map(|l| l.data).unwrap_or_default();
            let mut seen = std::collections::HashSet::new();
            recent.retain(|v| seen.insert(v.title.id));
            recent.truncate(6);
            layout::page(
                Meta {
                    title: &format!("{} — oʻzbekcha fandub — Kawaii", b.info.name),
                    description: &meta_desc(&b.info),
                    path: &href(&b.info.slug, b.info.id),
                    crumbs: vec![layout::Crumb::link("Fandublar", "/fandubs"), layout::Crumb::here(b.info.name.clone())],
                },
                render(&b, status.map(|s| s.0), page, &list, total, &recent),
            )
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("fandub {slug}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

fn meta_desc(f: &FandubInfo) -> String {
    match f
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        Some(d) => d.chars().take(180).collect(),
        None => format!(
            "{} ovozlashtirgan animelar: {} ta. Kawaii'da oʻzbekcha tomosha qiling.",
            f.name, f.stats.titles
        ),
    }
}

fn render(b: &FandubBundle, holat: Option<&str>, page: u32, posts: &[crate::posts::Post], posts_total: i64, recent: &[api::Voice]) -> Markup {
    let f = &b.info;
    let desc = f
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty());
    html! {
        div.fd-page {
            (hero(f))
            // Tablar: Asosiy (ma'lumot, animelari, a'zolari), Postlar (fandub yangiliklari) va Baholar
            div.an-bar.fdp-tabs data-tabbar {
                (super::ui::scroller("an-tabs", "Fandub sahifasi", Some("tablist"), html! {
                    a.an-tab.is-on href="#overview" role="tab" data-view-go="overview" aria-selected="true" { "Asosiy" }
                    @if crate::db::get().is_some() {
                        a.an-tab href="#posts" role="tab" data-view-go="posts" aria-selected="false" { "Postlar" @if posts_total > 0 { span.an-tab-n { (num(posts_total as u64)) } } }
                    }
                    a.an-tab href="#ratings" role="tab" data-view-go="ratings" aria-selected="false" { "Baholar" span.an-tab-n { (num(f.rating.votes)) } }
                }))
            }
            div.an-views {
                div.an-view.is-on data-view="overview" role="tabpanel" aria-label="Asosiy" {
                    div.fd-overview {
                        (info(f, b, desc))
                        (progress(f))
                        @if !b.members.data.is_empty() || !b.cast.data.is_empty() {
                            nav.fd-jump aria-label="Boʻlimlar" {
                                a href="#titles" { "Animelari" span.chip-n { (num(b.titles.total())) } }
                                @if !b.members.data.is_empty() { a href="#members" { "Aʼzolar" span.chip-n { (num(b.members.data.iter().filter(|m| m.active).count() as u64)) } } }
                                @if !b.cast.data.is_empty() { a href="#cast" { "Ovozlar" span.chip-n { (num(b.cast.data.len() as u64)) } } }
                            }
                        }
                        (titles(b, holat, page))
                        @if !b.members.data.is_empty() { (members(&b.members.data)) }
                        @if !b.cast.data.is_empty() { (cast(b)) }
                    }
                }
                @if crate::db::get().is_some() {
                    div.an-view.ps-view data-view="posts" role="tabpanel" aria-label="Postlar" hidden {
                        (super::posts::tab(f, posts, posts_total, recent))
                    }
                }
                div.an-view.cm-view data-view="ratings" role="tabpanel" aria-label="Baholar" hidden {
                    (ratings(f))
                }
            }
        }
    }
}

/// Ixcham reyting: "★ 8.5 · 12 baho" (baho bo'lmasa — "★ —", xira). Fandub sahifasi va ro'yxat kartasida.
fn rating_chip(r: &api::FandubRating) -> Markup {
    match r.score.filter(|_| r.votes > 0) {
        Some(s) => html! {
            span.rate-chip.(tone(s)) title={ (r.votes) " ta baho, 0–10" } { (icon("star", "i-3_5")) b { (format!("{s:.1}")) } span { "· " (num(r.votes)) } }
        },
        None => html! { span.rate-chip.is-none title="Hali baholanmagan" { (icon("star", "i-3_5")) b { "—" } } },
    }
}

/// Baho rangi (0–10): yuqori — yashil, o'rta — sariq, past — qizil.
fn tone(score: f32) -> &'static str {
    if score >= 7.5 {
        "s-hi"
    } else if score >= 5.0 {
        "s-mid"
    } else {
        "s-lo"
    }
}

/// Bitta baho va sharh (o'zinikida "O'chirish" — `app.js`, `data-owner`).
pub(crate) fn review(fandub: i64, r: &api::FandubReview) -> Markup {
    let who = if r.account.name.trim().is_empty() { &r.account.username } else { &r.account.name };
    let at = if r.updated_at.is_empty() { &r.created_at } else { &r.updated_at };
    html! {
        article.cm.rvw data-rv=(r.account.kawaii_id) data-owner=(r.account.kawaii_id) {
            a.cm-av href={ "/u/" (r.account.username) } aria-label={ (who) " — profil" } tabindex="-1" { (super::ui::id_avatar(r.account.avatar.as_deref(), None, false, who, "idav-cm")) }
            div.cm-main {
                div.cm-head {
                    a.cm-name href={ "/u/" (r.account.username) } { (who) }
                    @if !r.account.username.is_empty() { span.cm-handle { "@" (r.account.username) } }
                    time.cm-time datetime=(at) { (ago(at)) }
                    span.rvw-score.(tone(f32::from(r.score))) title="Bergan bahosi" { (icon("star", "i-4")) (r.score) span { "/10" } }
                }
                div.cm-body { (crate::rich::render(&r.body)) }
                div.cm-actions {
                    button.cm-act.cm-del type="button" data-del={ "/fandub/" (fandub) "/review" } hidden { "Oʻchirish" }
                }
            }
        }
    }
}

/// Baholar tabi: baho berish (sharh majburiy — nega shu baho) va umumiy reyting bilan baholar ro'yxati — tab
/// ochilganda yuklanadi (`/fandub/{id}/reviews`).
fn ratings(f: &FandubInfo) -> Markup {
    html! {
        section.sec #ratings aria-labelledby="h-rt" {
            div.sec-head { div { h2 #h-rt { "Baholar" " " span.sec-count { (num(f.rating.votes)) } } p { "Fandub ishiga baho (0–10) va nega aynan shu ball" } } }
            (super::anime::composer(&format!("/fandub/{}/review", f.id), "Nega aynan shu bahoni berdingiz? (majburiy)", Some((0, 10)), None))
            div.fdr-lazy data-lazy={ "/fandub/" (f.id) "/reviews" } data-lazy-empty="" {}
        }
    }
}

/// Umumiy reyting va taqsimot, keyin baholar (HTML bo'lak).
fn ratings_list(fandub: i64, r: &api::FandubReviews) -> Markup {
    let rt = &r.rating;
    let max = rt.dist.iter().copied().max().unwrap_or(0).max(1);
    html! {
        @if rt.votes == 0 {
            (super::ui::empty_state("star", "Hali baho yoʻq", "Bu fandubning ovozlashtirishini birinchi boʻlib baholang — 0 dan 10 gacha ball va nega aynan shu baho."))
        } @else {
            div.fdr-summary {
                div.fdr-big {
                    @if let Some(s) = rt.score { b.(tone(s)) { (format!("{s:.1}")) } span { "/10" } } @else { b { "—" } }
                    small { (num(rt.votes)) " ta baho" }
                }
                @if rt.dist.len() == 11 {
                    div.fdr-dist {
                        @for n in (0..=10).rev() {
                            @let c = rt.dist[n];
                            div.fdr-row { span.mono { (n) } i { b style={ "width:" (c * 100 / max) "%" } {} } span.mono.muted { (c) } }
                        }
                    }
                }
            }
            div.cm-list { @for rv in &r.data { (review(fandub, rv)) } }
        }
    }
}

/// `GET /fandub/{id}/reviews` — baholar tabi uchun bo'lak (kawaii-api'dan).
pub async fn reviews_part(Path(key): Path<String>) -> Response {
    let key = clean_slug(&key);
    let r = api::get().fandub_reviews(&key, 1).await.unwrap_or_default();
    let html = ratings_list(key.parse().unwrap_or(0), &r).into_string();
    (
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8"), (axum::http::header::CACHE_CONTROL, "no-store")],
        html,
    )
        .into_response()
}

fn hero(f: &FandubInfo) -> Markup {
    let banner = f.banner.as_ref().and_then(|i| i.max());
    let logo = f.logo.as_ref();
    let s = &f.stats;
    let hue = f.name.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)) % 360;
    let active = f.status == "active";
    html! {
        section.fd-hero {
            div.fd-cover style={ "--h:" (hue) } {
                @if let Some(v) = banner { img src=(v.url) alt="" width=(v.width) height=(v.height) decoding="async" fetchpriority="high"; }
                @else if let Some(v) = logo.and_then(|p| p.max()) { img.blur src=(v.url) alt="" decoding="async"; }
            }
            div.fd-profile {
                div.fd-avatar {
                    @if let Some(p) = logo {
                        a href=[p.max().map(|m| m.url.as_str())] data-lb="poster" data-lb-caption=(f.name) aria-label="Logotipni kattalashtirish" { (img(p.max(), &f.name, true)) }
                    } @else { (avatar(None, &f.name, "av-poster")) }
                }
                div.fd-who {
                    h1.fd-name { (f.name) @if f.verified { span.fdp-ok title="Tasdiqlangan fandub" { (icon("verified", "i-6")) } } }
                    p.fd-handle {
                        span.mono { "@" (f.slug) }
                        @if !f.kind.is_empty() { span { (label("fdkind", &f.kind)) } }
                        @if let Some(l) = &f.language { span { (label("lang", l)) } }
                        @if let Some(d) = &f.founded_on { span { (d.get(..4).unwrap_or(d)) "-yildan" } }
                        @if !active && !f.status.is_empty() { span.fd-off-t { (label("fdstatus", &f.status)) } }
                    }
                }
                div.fdp-follow {
                    button.btn-watch type="button" data-sub=(f.id) data-sub-id=(f.id) aria-pressed="false" { (icon("plus", "i-5")) span.sub-t { "Obuna boʻlish" } }
                    button.btn-ghost.btn-sq type="button" data-mark={ "bell:" (f.id) } aria-pressed="false" hidden aria-label="Yangi ovozlar haqida bildirishnoma" title="Yangi ovoz qoʻshilganda xabar berish" { (icon("bell", "i-5")) }
                }
            }
            ul.fd-line {
                li { b { (num(s.titles)) } " anime" }
                @if s.episodes_with_audio > 0 { li { b { (num(s.episodes_with_audio)) } " epizod saytda" } }
                @if s.members > 0 { li { b { (num(s.members)) } " aʼzo" } }
                li { b data-subs-count { (num(s.subscribers)) } " obunachi" }
                li.fd-rate { (rating_chip(&f.rating)) }
            }
        }
    }
}

/// Ish holati: jarayonda / tugatilgan / boshqa (rejada, to'xtatilgan) ulushi — bitta tasma
fn progress(f: &FandubInfo) -> Markup {
    let s = &f.stats;
    if s.titles == 0 {
        return html! {};
    }
    let rest = s.titles.saturating_sub(s.ongoing + s.completed);
    let pct = |n: u64| n as f32 / s.titles as f32 * 100.0;
    let parts = [
        ("ongoing", "Jarayonda", s.ongoing),
        ("completed", "Tugatilgan", s.completed),
        ("other", "Rejada yoki toʻxtatilgan", rest),
    ];
    html! {
        section.fd-progress.reveal aria-label="Ish holati" {
            div.fd-bar role="img" aria-label={ "Jarayonda " (s.ongoing) ", tugatilgan " (s.completed) ", boshqa " (rest) } {
                @for (k, _, n) in &parts { @if *n > 0 { i.(format!("fb-{k}")) style={ "width:" (format!("{:.2}", pct(*n))) "%" } {} } }
            }
            div.fd-legend {
                @for (k, name, n) in &parts { @if *n > 0 { span { i.(format!("fb-{k}")) {} (name) " " b { (num(*n)) } span.muted { " · " (format!("{:.0}", pct(*n))) "%" } } } }
            }
        }
    }
}

fn titles(b: &FandubBundle, holat: Option<&str>, page: u32) -> Markup {
    let f = &b.info;
    let base = href(&f.slug, f.id);
    let total = b.titles.total();
    let url = |h: Option<&str>, p: u32| {
        let mut q: Vec<String> = Vec::new();
        if let Some(h) = h {
            q.push(format!("status={h}"));
        }
        if p > 1 {
            q.push(format!("page={p}"));
        }
        if q.is_empty() {
            format!("{base}#titles")
        } else {
            format!("{base}?{}#titles", q.join("&"))
        }
    };
    // Rejada / to'xtatilgan soni API'da alohida yo'q — qolganlari bo'lsa ko'rsatiladi
    let rest = f
        .stats
        .titles
        .saturating_sub(f.stats.ongoing + f.stats.completed);
    let chips: [(Option<&str>, &str, Option<u64>, bool); 5] = [
        (None, "Hammasi", Some(f.stats.titles), true),
        (
            Some("ongoing"),
            "Jarayonda",
            Some(f.stats.ongoing),
            f.stats.ongoing > 0,
        ),
        (
            Some("completed"),
            "Tugatilgan",
            Some(f.stats.completed),
            f.stats.completed > 0,
        ),
        (Some("planned"), "Rejada", None, rest > 0),
        (Some("dropped"), "Toʻxtatilgan", None, rest > 0),
    ];
    let shown: Vec<_> = chips.iter().filter(|c| c.3 || c.0 == holat).collect();
    html! {
        section.sec.reveal #titles aria-labelledby="h-ti" {
            (head("h-ti", "Ovozlashtirgan animelari", "Dublyaj, ovozli tarjima va subtitrlar", Some(total)))
            @if shown.len() > 2 {
                div.fdp-filter role="tablist" aria-label="Ish holati" {
                    @for (h, name, n, _) in shown.iter().copied().copied() {
                        a.fdp-tab.is-on[h == holat] href=(url(h, 1)) role="tab" aria-selected=(if h == holat { "true" } else { "false" }) {
                            (name) @if let Some(n) = n { span.chip-n { (num(n)) } }
                        }
                    }
                }
            }
            @if b.titles.data.is_empty() {
                div.ct-empty { (icon("t-dubbing", "i-6")) h2 { "Bu yerda hozircha anime yoʻq" } }
            } @else {
                div.fdp-titles data-infinite {
                    div.ct-grid data-infinite-list { (title_items(b, holat, page)) }
                }
                // Uzun ro'yxatda "Yuqoriga" (katalogdagi kabi; `app.js` `[data-top]`)
                button.ct-top type="button" data-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
            }
        }
    }
}

/// Animelar kartalari va sahifalash (sahifa va cheksiz ro'yxat bo'lagi uchun bir xil). Sahifalash ro'yxat oxirida —
/// `app.js` u ko'ringanda keyingi sahifani qo'shadi; JS'siz — oddiy sahifalash.
fn title_items(b: &FandubBundle, holat: Option<&str>, page: u32) -> Markup {
    let f = &b.info;
    let base = href(&f.slug, f.id);
    let pages = (b.titles.total().div_ceil(u64::from(PER_PAGE)) as u32).clamp(1, MAX_PAGE);
    let url = |p: u32| {
        let mut q: Vec<String> = Vec::new();
        if let Some(h) = holat {
            q.push(format!("status={h}"));
        }
        if p > 1 {
            q.push(format!("page={p}"));
        }
        if q.is_empty() { format!("{base}#titles") } else { format!("{base}?{}#titles", q.join("&")) }
    };
    let first = (page.saturating_sub(1) * PER_PAGE) as usize;
    html! {
        @for (i, r) in b.titles.data.iter().enumerate() {
            div.fdp-item {
                (super::catalog::card(&r.title, first + i))
                (work(&r.work))
            }
        }
        div.fdp-pager data-infinite-pager { (pager(url, page.min(pages), pages)) }
    }
}

/// Anime ustidagi ish: holati, turi, tayyor epizodlar, sanalar va izoh.
fn work(w: &api::Work) -> Markup {
    let dates = match (&w.started_on, &w.finished_on) {
        (Some(a), Some(e)) => Some(format!("{} — {}", date(a), date(e))),
        (Some(a), None) => Some(format!("{} dan", date(a))),
        (None, Some(e)) => Some(format!("{} gacha", date(e))),
        _ => None,
    };
    html! {
        div.fdp-work {
            div.fdp-work-top {
                @if !w.status.is_empty() { span.fd-st.(format!("ws-{}", w.status)) { (label("workstatus", &w.status)) } }
                @if !w.kind.is_empty() { span.fdp-kind { (label("work", &w.kind)) } }
            }
            @if let Some(n) = w.episodes_done { span.fdp-sub { (n) " epizod tayyor" } }
            @if let Some(d) = dates { span.fdp-sub { (d) } }
            @if let Some(n) = w.note.as_deref().filter(|n| !n.trim().is_empty()) { span.fdp-note title=(n) { (n) } }
        }
    }
}

fn members(list: &[FandubMember]) -> Markup {
    let active = list.iter().filter(|m| m.active).count() as u64;
    html! {
        section.sec.reveal #members aria-labelledby="h-mb" {
            (head("h-mb", "Aʼzolar", "Jamoa va ularning vazifalari", Some(active)))
            div.fd-members.sb {
                @for m in list { (member(m)) }
            }
        }
    }
}

fn member(m: &FandubMember) -> Markup {
    let acc = m.account.as_ref();
    let name = person_name(acc, m.nickname.as_deref());
    let username = acc.and_then(|a| a.username.as_deref());
    let nick = m.nickname.as_deref().filter(|n| *n != name);
    html! {
        article.fdp-mb.is-left[!m.active] {
            (person_avatar(acc, &name, "av-mb"))
            div.fdp-mb-body {
                span.fdp-mb-name {
                    (name)
                    @if let Some(l) = acc.and_then(|a| a.level) { span.lvl title="Kawaii ID darajasi" { (l) } }
                }
                @if username.is_some() || nick.is_some() {
                    span.fdp-mb-sub {
                        @if let Some(u) = username { "@" (u) }
                        @if username.is_some() && nick.is_some() { " · " }
                        @if let Some(n) = nick { "fandubda: " (n) }
                    }
                }
                @if !m.roles.is_empty() {
                    span.fdp-roles { @for r in &m.roles { span.fdp-role.is-lead[r == "leader"] { (label("member", r)) } } }
                }
                span.fdp-mb-sub {
                    @if !m.active { b { "Sobiq aʼzo" } " · " }
                    @match (&m.joined_on, &m.left_on) {
                        (Some(j), Some(l)) => { (date(j)) " — " (date(l)) }
                        (Some(j), None) => { (date(j)) " dan" }
                        (None, Some(l)) => { (date(l)) " gacha" }
                        _ => {}
                    }
                    @if m.voiced_count > 0 { @if m.joined_on.is_some() || m.left_on.is_some() { " · " } (num(m.voiced_count)) " personajga ovoz bergan" }
                }
            }
        }
    }
}

fn cast(b: &FandubBundle) -> Markup {
    html! {
        section.sec.reveal #cast aria-labelledby="h-cs" {
            (head("h-cs", "Ovoz bergan personajlari", "Qaysi personajga kim ovoz bergan", Some(b.cast.data.len() as u64)))
            div.fdp-cast {
                @for c in &b.cast.data {
                    @let who = c.account.as_ref().map(|a| person_name(Some(a), None));
                    article.fdp-cs {
                        (avatar(c.character.image.as_ref(), &c.character.name, "av-ch"))
                        div.fdp-cs-body {
                            span.fdp-cs-name { (c.character.name) }
                            a.fdp-cs-title href=(super::layout::anime_href(c.title.id)) { (c.title.title) }
                            @if let Some(w) = &who {
                                span.fdp-cs-va { (person_avatar(c.account.as_ref(), w, "av-va")) span { span.muted { "Ovoz: " } (w) } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Ma'lumot: tavsif, faktlar (gorizontal panjara), nomlar va havolalar — profil ostida, yon panelsiz.
fn info(f: &FandubInfo, b: &FandubBundle, desc: Option<&str>) -> Markup {
    let leaders: Vec<String> = f
        .leaders
        .iter()
        .map(|l| person_name(l.account.as_ref(), l.nickname.as_deref()))
        .collect();
    let former = b.members.data.iter().filter(|m| !m.active).count() as u64;
    let rows: Vec<(&str, String)> = [
        (
            "Turi",
            (!f.kind.is_empty()).then(|| label("fdkind", &f.kind)),
        ),
        (
            "Holati",
            (!f.status.is_empty()).then(|| label("fdstatus", &f.status)),
        ),
        ("Tili", f.language.as_deref().map(|l| label("lang", l))),
        ("Tashkil topgan", f.founded_on.as_deref().map(date)),
        ("Rahbar", (!leaders.is_empty()).then(|| leaders.join(", "))),
        ("Aʼzolar", Some(num(f.stats.members))),
        ("Sobiq aʼzolar", (former > 0).then(|| num(former))),
        (
            "Tasdiqlangan",
            Some(if f.verified { "Ha" } else { "Yoʻq" }.into()),
        ),
        (
            "Ovoz bergan personajlar",
            (!b.cast.data.is_empty()).then(|| num(b.cast.data.len() as u64)),
        ),
        ("Kawaii'ga qoʻshilgan", f.created_at.as_deref().map(date)),
        ("Yangilangan", f.updated_at.as_deref().map(ago)),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    let ls = links(f);
    html! {
        section.sec.reveal #about aria-labelledby="h-ab" {
            (head("h-ab", "Fandub haqida", "Maʼlumot va havolalar", None))
            div.fd-info {
                @if let Some(d) = desc {
                    div.fd-desc { (super::ui::description(&[("uz", super::ui::paragraphs(d))])) }
                }
                // Havolalar — ko'zga tashlanadigan joyda: platforma belgisi va rangi bilan
                @if !ls.is_empty() {
                    div.fd-socials {
                        @for (k, u) in &ls {
                            a.soc.(format!("soc-{k}")) href=(u) target="_blank" rel="noopener nofollow" { (icon(site_icon(k), "i-5")) span { (label("site", k)) } }
                        }
                    }
                }
                dl.fd-facts { @for (k, v) in &rows { div { dt { (k) } dd { (v) } } } }
                @if !f.alt_names.is_empty() {
                    div.fd-names { span.muted { "Nomlari:" } span.chip { (f.name) } @for n in &f.alt_names { span.chip { (n) } } }
                }
                @if !ls.is_empty() {

                }
            }
        }
    }
}

// ── Fandublar ro'yxati ──────────────────────────────────────────────────────

/// `/fandubs` — katalog bilan bir xil "pult": sarlavha va tartib, qidiruv (yozilgan zahoti), cheksiz ro'yxat,
/// "Yuqoriga". Filtrlar ustuni yo'q. `X-Fragment: 1` — faqat natijalar (JS: qidiruv, tartib, keyingi sahifa).
pub async fn list(Query(q): Query<ListQuery>, headers: axum::http::HeaderMap) -> Response {
    use axum::http::{HeaderValue, header};
    let page = q.page.unwrap_or(1).clamp(1, MAX_PAGE);
    let text: String =
        q.q.as_deref()
            .unwrap_or("")
            .trim()
            .chars()
            .take(100)
            .collect();
    let sort = q
        .sort
        .as_deref()
        .and_then(|t| SORTS.iter().find(|s| s.0 == t))
        .unwrap_or(&SORTS[0]);
    let list = match api::get().fandubs(&text, sort.1, page, LIST_PER_PAGE).await {
        Ok(l) => l,
        Err(e) => {
            if let api::Error::Unavailable(e) = e {
                tracing::error!("fandublar: kawaii-api ishlamayapti: {e}");
            }
            return unavailable();
        }
    };
    let total = list.total();
    let pages = (total.div_ceil(u64::from(LIST_PER_PAGE)) as u32).clamp(1, MAX_PAGE);
    let url = |p: u32| {
        let mut parts: Vec<String> = Vec::new();
        if !text.is_empty() {
            parts.push(format!(
                "q={}",
                form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>()
            ));
        }
        if sort.0 != SORTS[0].0 {
            parts.push(format!("sort={}", sort.0));
        }
        if p > 1 {
            parts.push(format!("page={p}"));
        }
        if parts.is_empty() {
            "/fandubs".to_string()
        } else {
            format!("/fandubs?{}", parts.join("&"))
        }
    };
    let results = html! {
        @if list.data.is_empty() {
            div.ct-empty { (icon("search", "i-6")) h2 { "Fandub topilmadi" } @if !text.is_empty() { p { "«" (text) "» boʻyicha hech narsa yoʻq" } } }
        } @else {
            div.ct-grid.fdl-grid {
                @for (i, f) in list.data.iter().enumerate() { (list_card(f, i)) }
            }
            (pager(url, page.min(pages), pages))
        }
    };
    if headers.contains_key("x-fragment") {
        let mut h = axum::http::HeaderMap::new();
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        h.insert(header::VARY, HeaderValue::from_static("X-Fragment"));
        return (h, results.into_string()).into_response();
    }
    let mut r = layout::page(
        Meta {
            title: "Fandublar — oʻzbekcha anime ovozlashtiruvchilar — Kawaii",
            description: "Oʻzbekcha anime ovozlashtiruvchi jamoalar va ovozchilar: ovozlashtirgan animelari, aʼzolari va havolalari.",
            path: "/fandubs",
            crumbs: vec![layout::Crumb::here("Fandublar")],
        },
        html! {
            form.ct.ct-fd action="/fandubs" method="get" role="search" aria-label="Fandublar" data-catalog {
                div.ctx {
                    div.ctx-top {
                        div.ctx-h {
                            a.ctx-back href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                            h1 { "Fandublar" }
                        }
                        div.ctx-tools {
                            label.ct-sort {
                                span.sr-only { "Tartib" }
                                select name="sort" {
                                    @for s in &SORTS { option value=(s.0) selected[s.0 == sort.0] { (s.2) } }
                                }
                                (icon("chevron-down", "i-4"))
                            }
                        }
                    }
                    label.ct-search {
                        (icon("search", "i-5"))
                        span.sr-only { "Qidiruv" }
                        input type="search" name="q" value=(text) placeholder="Fandub yoki ovozchi nomi…" autocomplete="off" enterkeyhint="search" maxlength="100";
                    }
                    div.ct-layout {
                        div.ct-main #ct-results data-ct-results aria-live="polite" { (results) }
                        button.ct-top type="button" data-ct-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
                    }
                }
            }
        },
    );
    r.headers_mut().insert(header::VARY, HeaderValue::from_static("Accept-Encoding, X-Fragment"));
    r
}

/// `GET /teams` — tarjimon jamoalari (fandublar ro'yxati ko'rinishida). kawaii-api'da manga tarjimonlari hali yo'q:
/// jamoalar boblar bilan birga paydo bo'ladi (jamoa bob yuklaydi) — hozircha nima bo'lishini aytadigan bo'sh holat.
pub async fn teams() -> Response {
    layout::page(
        Meta {
            title: "Jamoalar — manga tarjimonlari — Kawaii",
            description: "Manga, manhwa va ranobeni oʻzbek tiliga tarjima qiladigan jamoalar: tarjimalari, aʼzolari va havolalari.",
            path: "/teams",
            crumbs: vec![layout::Crumb::here("Jamoalar")],
        },
        html! {
            form.ct.ct-fd action="/teams" method="get" role="search" aria-label="Jamoalar" {
                div.ctx {
                    div.ctx-top {
                        div.ctx-h {
                            a.ctx-back href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                            h1 { "Jamoalar" }
                        }
                    }
                    label.ct-search {
                        (icon("search", "i-5"))
                        span.sr-only { "Qidiruv" }
                        input type="search" name="q" placeholder="Jamoa yoki tarjimon nomi…" autocomplete="off" enterkeyhint="search" maxlength="100" disabled;
                    }
                    div.ct-layout {
                        div.ct-main {
                            div.ct-empty {
                                (icon("users", "i-6"))
                                h2 { "Tarjimon jamoalari tez orada" }
                                p { "Jamoalar boblarni shu yerga yuklaydi: har jamoaning sahifasi, tarjimalari, aʼzolari va obunasi boʻladi. Jamoangiz bilan qoʻshilmoqchi boʻlsangiz — Telegram kanalimizga yozing." }
                                a.btn-ghost href="https://t.me/kawaii_uz_official" { (icon("telegram", "i-5")) span { "Kawaii kanali" } }
                            }
                        }
                    }
                }
            }
        },
    )
}

/// Ro'yxat kartasi: ixcham, gorizontal — logotip, nom, bitta qator ma'lumot, baho. Banner bo'lsa — kartaning xira
/// foni (banner joyi emas, shuning uchun 4:1 talab qilinmaydi); bo'lmasa — oddiy karta, bo'sh rangli tasmasiz.
fn list_card(f: &FandubCard, i: usize) -> Markup {
    let banner = f.banner.as_ref().and_then(|b| b.small());
    html! {
        a.fdl-card.has-bn[banner.is_some()] href=(href(&f.slug, f.id)) style={ "--n:" (i.min(11)) } {
            @if let Some(v) = banner { span.fdl-bn aria-hidden="true" { (img(Some(v), "", i < 6)) } }
            (avatar(f.logo.as_ref(), &f.name, "av-fdl"))
            span.fdl-body {
                span.fdl-name { span { (f.name) } @if f.verified { (icon("verified", "i-4 t-p")) } }
                span.fdl-meta {
                    @if !f.kind.is_empty() { span { (label("fdkind", &f.kind)) } }
                    @if !f.status.is_empty() && f.status != "active" { span.fd-off-t { (label("fdstatus", &f.status)) } }
                    span { b { (num(f.titles)) } " anime" }
                    span { b { (num(f.subscribers)) } " obunachi" }
                }
            }
            (rating_chip(&f.rating))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_https_only_and_telegram_first() {
        let f = FandubInfo {
            links: serde_json::from_str(
                r#"{"youtube":"https://youtube.com/@x","telegram":"@anibla_uz","bad":"javascript:alert(1)","web":"http://a.uz","n":5}"#,
            )
            .unwrap(),
            ..Default::default()
        };
        let l = links(&f);
        assert_eq!(l[0], ("telegram".into(), "https://t.me/anibla_uz".into()));
        assert!(l.iter().all(|(_, u)| u.starts_with("https://")));
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn renders_everything() {
        let b: FandubBundle = FandubBundle {
            info: serde_json::from_str(
                r#"{"id":2,"slug":"anibla","name":"Anibla","kind":"team","status":"active","language":"uz","verified":true,
                "founded_on":"2019-03-01","alt_names":["A studio"],"description":"Birinchi qator\n\nIkkinchi",
                "links":{"telegram":"https://t.me/anibla"},"leaders":[{"kawaii_id":"x","nickname":"Boss"}],
                "stats":{"titles":120,"members":3,"subscribers":7,"completed":20,"ongoing":90,"episodes_with_audio":44},
                "created_at":"2026-10-28T07:43:31Z","updated_at":"2026-11-07T11:29:35Z"}"#,
            )
            .unwrap(),
            titles: serde_json::from_str(
                r#"{"data":[{"title":{"id":973,"title":"Parazit"},"work":{"kind":"dub","status":"ongoing","episodes_done":12,"started_on":"2026-01-02","note":"Har shanba"}}],"meta":{"total":120}}"#,
            )
            .unwrap(),
            members: serde_json::from_str(
                r#"{"data":[{"roles":["leader","voice_actor"],"nickname":"Boss","joined_on":"2020-01-01","active":true,"voiced_count":4,
                "account":{"username":"boss","display_name":"Boss Aka","level":12}},{"roles":["editor"],"nickname":"Eski","active":false,"left_on":"2024-05-01"}]}"#,
            )
            .unwrap(),
            cast: serde_json::from_str(
                r#"{"data":[{"title":{"id":973,"title":"Parazit"},"character":{"id":1,"name":"Shinichi"},"account":{"display_name":"Boss Aka"}}]}"#,
            )
            .unwrap(),
        };
        let h = render(&b, Some("ongoing"), 1, &[], 0, &[]).into_string();
        assert!(h.contains("id=\"ratings\"") && h.contains("data-lazy=\"/fandub/2/reviews\""));
        for s in [
            "Anibla",
            "A studio",
            "Faol",
            "Jamoa",
            "Oʻzbekcha",
            "2019-yildan",
            "soc-telegram",
            "Ikkinchi",
            "Rahbar",
            "Ovoz aktyori",
            "@boss",
            "Sobiq aʼzo",
            "12 epizod tayyor",
            "Har shanba",
            "Shinichi",
            "Ovoz: ",
            "Boss Aka",
            "1-mart, 2019",
            "epizod saytda",
            "fb-ongoing",
            "@anibla",
            "status=ongoing",
            "Tasdiqlangan",
        ] {
            assert!(h.contains(s), "yo'q: {s}");
        }
        assert!(h.contains(r#"aria-selected="true""#));
    }
}
