//! Bosh sahifa: maskot bilan kirish qismi (sarlavha, qisqa matn, janrlar, katalog tugmasi va raqamlar; o'ngda —
//! quyonquloq qiz, ortida katta "KAWAII" va 漫画), ostida ikki panel — haftaning trendlari (raqamlangan) va to'rt tur
//! (muqovalar va soni), keyin javonlar: mashhur, eng yuqori baho, davom etayotganlar, ranobe; pastda sharhlar.
//!
//! Manbalar: asarlar — kawaii-api (`GET /titles?kind=manga…`, keshlangan), sharhlar — saytning o'z bazasi.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use axum::response::Response;
use maud::{Markup, html};

use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Card, Genre, List};
use crate::cache::PageCache;
use crate::assets;
use crate::fmt::num;
use crate::kinds::Kind;
use crate::social;

/// Bosh sahifa hamma uchun bir xil — keshdan, oldindan siqilgan holda (`crate::cache`). Ma'lumot 2 daqiqa saqlanadi.
pub async fn handler(headers: HeaderMap) -> Response {
    static CACHE: PageCache = PageCache::new();
    let d = Home::cached().await;
    CACHE.serve(&headers, || render(&d))
}

/// Javonda nechta karta (suriladigan qator).
const SHELF: u32 = 18;

pub struct Home {
    /// Katalogdagi hamma asarlar soni
    pub total: u64,
    /// Eng ko'p asarli janrlar (kirish qismidagi tezkor havolalar)
    pub genres: Vec<Genre>,
    /// Har tur: soni va uchta muqova
    pub kinds: Vec<(Kind, u64, Vec<Card>)>,
    pub popular: Vec<Card>,
    pub best: Vec<Card>,
    pub releasing: Vec<Card>,
    pub ranobe: Vec<Card>,
    pub reviews: Vec<HomeReview>,
}

pub struct HomeReview {
    pub title_id: i64,
    pub title: String,
    pub poster: Option<api::ImgVariant>,
    pub author: String,
    pub score: i16,
    /// Oddiy matn, faqat spoylerlar (xavfsiz HTML)
    pub excerpt: maud::PreEscaped<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

fn cards(r: Result<Arc<List<Card>>, api::Error>) -> (u64, Vec<Card>) {
    r.map(|l| (l.total(), l.data.clone())).unwrap_or_default()
}

impl Home {
    async fn cached() -> Arc<Home> {
        static C: Mutex<Option<(Instant, Arc<Home>)>> = Mutex::new(None);
        if let Some((at, h)) = C.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if at.elapsed() < Duration::from_secs(120) {
                return h.clone();
            }
        }
        let h = Arc::new(Self::load().await);
        *C.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), h.clone()));
        h
    }

    async fn load() -> Self {
        let a = api::get();
        let kind_q = |k: Kind, n: u32| {
            let extra: String = k.api_pairs().iter().map(|(key, v)| format!("&{key}={v}")).collect();
            format!("kind=manga&sort=popularity&limit={n}{extra}")
        };
        let qs = [
            format!("kind=manga&sort=popularity&limit={SHELF}"),
            format!("kind=manga&sort=score&limit={SHELF}"),
            format!("kind=manga&status=RELEASING&sort=popularity&limit={SHELF}"),
            kind_q(Kind::Ranobe, SHELF),
            kind_q(Kind::Manga, 3),
            kind_q(Kind::Manhwa, 3),
            kind_q(Kind::Manhua, 3),
        ];
        let (popular, best, releasing, ranobe, manga, manhwa, manhua, reviews, genres) = tokio::join!(
            a.titles(&qs[0]),
            a.titles(&qs[1]),
            a.titles(&qs[2]),
            a.titles(&qs[3]),
            a.titles(&qs[4]),
            a.titles(&qs[5]),
            a.titles(&qs[6]),
            async { match crate::db::get() { Some(db) => social::recent_reviews(db, 4).await, None => Vec::new() } },
            a.genres(),
        );
        let (total, popular) = cards(popular);
        let mut genres: Vec<Genre> = genres.iter().cloned().collect();
        genres.sort_by(|x, y| y.titles.cmp(&x.titles));
        genres.truncate(4);
        let (n_ranobe, ranobe) = cards(ranobe);
        let mut kinds: Vec<(Kind, u64, Vec<Card>)> = Vec::new();
        for (k, r) in [(Kind::Manga, manga), (Kind::Manhwa, manhwa), (Kind::Manhua, manhua)] {
            let (n, list) = cards(r);
            kinds.push((k, n, list));
        }
        kinds.push((Kind::Ranobe, n_ranobe, ranobe.iter().take(3).cloned().collect()));

        Self {
            total,
            genres,
            kinds,
            popular,
            best: cards(best).1,
            releasing: cards(releasing).1,
            ranobe,
            reviews: home_reviews(reviews).await,
        }
    }
}

async fn home_reviews(list: Vec<(social::Review, i64)>) -> Vec<HomeReview> {
    let titles = futures::future::join_all(list.iter().map(|(_, t)| api::get().title(*t))).await;
    list.into_iter()
        .zip(titles)
        .filter_map(|((r, _), t)| {
            let t = t.ok()?;
            Some(HomeReview {
                title_id: t.id,
                title: t.title.clone(),
                poster: t.images.poster.as_ref().and_then(|p| p.small()).cloned(),
                author: r.author.display().to_string(),
                score: r.score,
                excerpt: crate::rich::excerpt(&r.body, 140),
                created_at: r.created_at,
            })
        })
        .collect()
}

pub fn render(d: &Home) -> String {
    layout::render(
        Meta {
            title: "Kawaii Manga — manga, manhwa va ranobe oʻzbek tilida",
            description: "Manga, manhwa, manhua va ranobe bir joyda: katalog, roʻyxatlar, baholar va sharhlar — Kawaii Manga.",
            path: "/",
            crumbs: Vec::new(),
        },
        html! {
            (hero(d))
            div.mg-duo {
                (trends(&d.popular))
                (kind_list(&d.kinds))
            }
            (shelf("h-pop", "Mashhur", "Hozir eng koʻp oʻqilayotganlar", "/catalog", &d.popular))
            (shelf("h-best", "Eng yuqori baho", "Oʻquvchilar eng yuqori baholagan asarlar", "/catalog?sort=score", &d.best))
            (shelf("h-rel", "Davom etmoqda", "Yangi boblari chiqib turgan asarlar", "/catalog?status=RELEASING", &d.releasing))
            (shelf("h-ln", "Ranobe", "Yengil romanlar — matnli asarlar", "/catalog?type=ranobe", &d.ranobe))
            section.sec.reveal aria-labelledby="h-reviews" {
                (header("h-reviews", "Sharhlar", "Oʻquvchilarning soʻnggi sharhlari", "/catalog"))
                @if d.reviews.is_empty() {
                    (super::ui::empty_state("star", "Hali sharh yoʻq", "Asar sahifasida birinchi boʻlib baholang — 1 dan 10 gacha ball va nega aynan shu baho."))
                } @else {
                    div.mg-rvs.stagger { @for (i, r) in d.reviews.iter().enumerate() { (review(r, i)) } }
                }
            }
        },
    )
}

// ── Kirish qismi ────────────────────────────────────────────────────────────

/// Chapda — sarlavha, qisqa matn, janrlar, katalog tugmasi va raqamlar; o'ngda — maskot, ortida katta "KAWAII"
/// yozuvi va vertikal 漫画, oyog'ida — hozir eng mashhur asar kartasi.
fn hero(d: &Home) -> Markup {
    let ranobe = d.kinds.iter().find(|k| k.0 == Kind::Ranobe).map_or(0, |k| k.1);
    let first = d.popular.first();
    html! {
        section.mg-hero aria-labelledby="h-hero" {
            span.mg-hero-word aria-hidden="true" { "KAWAII" }
            div.mg-hero-text {
                p.mg-hero-cap { span.mono { "VOL. 01 / START" } i {} span.mg-live { "Tizim onlayn" } }
                h1 #h-hero { "Olamingizni" br; em { "kashf" } " eting." }
                p.mg-hero-lead { "Manga, manhwa va ranobelarning oʻzbek tilidagi eng yirik va estetik arxivi. Biz sanʼatni qadrlaymiz." }
                @if !d.genres.is_empty() {
                    div.mg-hero-genres {
                        @for g in &d.genres { a href={ "/catalog?genre=" (g.id) } { "#" (g.name) } }
                    }
                }
                div.mg-hero-cta {
                    a.btn-watch href="/catalog" { (icon("book", "i-5")) span { "Katalogga kirish" } }
                    a.btn-ghost href="/random" data-no-spa { (icon("dice", "i-5")) span { "Tasodifiy" } }
                }
                dl.mg-hero-stats {
                    div { dt { "Asarlar" } dd.mono { (num(d.total)) } }
                    div { dt { "Ranobe" } dd.mono { (num(ranobe)) } }
                    div { dt { "Turlar" } dd.mono { "4" } }
                }
            }
            div.mg-hero-art aria-hidden="true" {
                span.mg-hero-kanji { "漫画" }
                i.mg-hero-ring {}
                img.mg-hero-girl src=(assets::url("img/mascot/bunny.webp")) alt="" width="933" height="1400" decoding="async" fetchpriority="high";
            }
            @if let Some(c) = first {
                a.mg-hero-pick href=(super::title::href(c.id)) {
                    span.mg-hero-pick-p { @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { img src=(v.url) alt="" width="48" height="68" decoding="async"; } }
                    span.mg-hero-pick-b {
                        small { "Hozir №1" }
                        b { (c.title) }
                        span { (Kind::of_card(c).name()) @if let Some(s) = c.score { " · " (icon("star", "i-3_5 t-p")) (format!("{s:.1}")) } }
                    }
                }
            }
        }
    }
}

// ── Trendlar va turlar ──────────────────────────────────────────────────────

/// Haftaning trendlari: katta raqam (01–05), muqova, nom va turi.
fn trends(list: &[Card]) -> Markup {
    html! {
        section.mg-panel.reveal aria-labelledby="h-trend" {
            div.mg-panel-h { h2 #h-trend { "Hafta trendlari" } a.sec-all href="/catalog" { "Barchasi" (icon("chevron-right", "i-5")) } }
            ol.mg-trend {
                @for (i, c) in list.iter().take(5).enumerate() {
                    li {
                        a.mg-trend-i href=(super::title::href(c.id)) {
                            span.mg-trend-n.mono { (format!("{:02}", i + 1)) }
                            span.mg-trend-p { @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { img src=(v.url) alt="" width="44" height="62" loading="lazy" decoding="async"; } }
                            span.mg-trend-b {
                                b { (c.title) }
                                span { (Kind::of_card(c).name()) @if let Some(y) = c.year { " · " (y) } @if let Some(n) = c.chapters { " · " (n) " bob" } }
                            }
                            @if let Some(s) = c.score { span.mg-trend-s { (icon("star", "i-3_5")) (format!("{s:.1}")) } }
                        }
                    }
                }
            }
        }
    }
}

/// To'rt tur: qator — rangli belgi, nomi va izohi, soni, kichik muqovalar yelpig'ichi, strelka.
fn kind_list(list: &[(Kind, u64, Vec<Card>)]) -> Markup {
    let sub = |k: Kind| match k {
        Kind::Manga => "Yaponiya komikslari",
        Kind::Manhwa => "Koreya — rangli, vertikal",
        Kind::Manhua => "Xitoy komikslari",
        Kind::Ranobe => "Yengil romanlar — matn",
    };
    html! {
        section.mg-panel.reveal aria-labelledby="h-kinds" {
            div.mg-panel-h { h2 #h-kinds { "Formatlar" } }
            nav.mg-kl aria-label="Asar turlari" {
                @for (k, n, covers) in list {
                    a.mg-kl-i href={ "/catalog?type=" (k.key()) } data-kind=(k.key()) {
                        span.mg-kl-dot {}
                        span.mg-kl-b { b { (k.name()) } small { (sub(*k)) } }
                        span.mg-fan aria-hidden="true" {
                            @for c in covers.iter().take(3).rev() {
                                @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { img src=(v.url) alt="" width="40" height="56" loading="lazy" decoding="async"; }
                            }
                        }
                        span.mg-kl-n.mono { (num(*n)) }
                        (icon("chevron-right", "i-4 mg-kl-go"))
                    }
                }
            }
        }
    }
}

/// Bo'lim sarlavhasi: nom, izoh va "Barchasi" havolasi.
fn header(id: &str, title: &str, desc: &str, href: &str) -> Markup {
    html! {
        div.sec-head {
            div {
                h2 #(id) { (title) }
                p { (desc) }
            }
            a.sec-all href=(href) { "Barchasi" (icon("chevron-right", "i-5")) }
        }
    }
}

// ── Javonlar ────────────────────────────────────────────────────────────────

fn shelf(id: &str, title: &str, desc: &str, all: &str, list: &[Card]) -> Markup {
    html! {
        @if !list.is_empty() {
            section.sec.reveal aria-labelledby=(id) {
                (header(id, title, desc, all))
                (super::ui::scroller("mg-shelf", title, None, html! {
                    @for (i, c) in list.iter().enumerate() { (super::ui::anime_card(c, i)) }
                }))
            }
        }
    }
}

fn review(r: &HomeReview, n: usize) -> Markup {
    let tone = match r.score {
        8..=10 => "s-hi",
        5..=7 => "s-mid",
        _ => "s-lo",
    };
    html! {
        a.mg-rv href={ (super::title::href(r.title_id)) "#reviews" } style={ "--n:" (n) } {
            span.mg-rv-p { @if let Some(v) = &r.poster { img src=(v.url) alt="" width="56" height="80" loading="lazy" decoding="async"; } }
            span.mg-rv-b {
                span.mg-rv-h { b { (r.title) } span.rvw-score.(tone) { (icon("star", "i-3_5")) (r.score) } }
                span.mg-rv-x { (r.excerpt) }
                span.mg-rv-a { (r.author) " · " (crate::fmt::ago_dt(r.created_at)) }
            }
        }
    }
}
