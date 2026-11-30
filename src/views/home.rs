//! Bosh sahifa: kun tanlovi (katta banner, yonida haftaning topi), to'rt tur — manga, manhwa, manhua, ranobe
//! (har birida yelpig'ich bo'lib turgan uchta muqova va soni), keyin javonlar: mashhur, eng yuqori baho, davom
//! etayotganlar, ranobe; pastda so'nggi sharhlar.
//!
//! Manbalar: asarlar — kawaii-api (`GET /titles?kind=manga…`, keshlangan), sharhlar — saytning o'z bazasi.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use axum::response::Response;
use maud::{Markup, html};

use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Card, List, Title};
use crate::cache::PageCache;
use crate::fmt::{label, num};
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
    /// Kun tanlovi: mashhurlardan banneri bor birinchisi
    pub spot: Option<Title>,
    /// Haftaning topi (kun tanlovidan tashqari, 5 ta)
    pub top: Vec<Card>,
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
        let (popular, best, releasing, ranobe, manga, manhwa, manhua, reviews) = tokio::join!(
            a.titles(&qs[0]),
            a.titles(&qs[1]),
            a.titles(&qs[2]),
            a.titles(&qs[3]),
            a.titles(&qs[4]),
            a.titles(&qs[5]),
            a.titles(&qs[6]),
            async { match crate::db::get() { Some(db) => social::recent_reviews(db, 4).await, None => Vec::new() } },
        );
        let (_, popular) = cards(popular);
        let (n_ranobe, ranobe) = cards(ranobe);
        let mut kinds: Vec<(Kind, u64, Vec<Card>)> = Vec::new();
        for (k, r) in [(Kind::Manga, manga), (Kind::Manhwa, manhwa), (Kind::Manhua, manhua)] {
            let (n, list) = cards(r);
            kinds.push((k, n, list));
        }
        kinds.push((Kind::Ranobe, n_ranobe, ranobe.iter().take(3).cloned().collect()));

        // Kun tanlovi: mashhurlarning birinchi beshtasidan banneri bor va kattalar uchun emasi
        let full = futures::future::join_all(popular.iter().take(5).map(|c| a.title(c.id))).await;
        let spot = full
            .into_iter()
            .filter_map(Result::ok)
            .find(|t| t.images.banner.is_some() && super::gate::reasons(t).is_empty());
        let top = popular.iter().filter(|c| spot.as_ref().is_none_or(|s| s.id != c.id)).take(5).cloned().collect();
        Self {
            spot,
            top,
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
            h1.sr-only { "Kawaii Manga — manga, manhwa, manhua va ranobe" }
            @if let Some(t) = &d.spot { (spotlight(t, &d.top)) }
            (kind_tiles(&d.kinds))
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

// ── Kun tanlovi ─────────────────────────────────────────────────────────────

/// Chapda — katta banner ustida nom, janrlar, qisqa tavsif va tugmalar; o'ngda — haftaning topi (raqamlar bilan).
fn spotlight(t: &Title, top: &[Card]) -> Markup {
    let kind = Kind::of(t);
    let banner = t.images.banner.as_ref().and_then(|b| b.max());
    let poster = t.images.poster.as_ref().and_then(|p| p.max().or(p.small()));
    let desc = ["uz", "en"]
        .iter()
        .find_map(|l| t.descriptions.get(*l).filter(|d| !d.trim().is_empty()))
        .map(|d| social::excerpt(d, 240));
    let href = super::title::href(t.id);
    html! {
        section.mg-spot aria-label="Kun tanlovi" {
            article.mg-spot-main {
                @if let Some(b) = banner {
                    img.mg-spot-bg src=(b.url) alt="" width=(b.width) height=(b.height) decoding="async" fetchpriority="high";
                }
                div.mg-spot-shade aria-hidden="true" {}
                div.mg-spot-body {
                    @if let Some(p) = poster {
                        a.mg-spot-poster href=(href) tabindex="-1" aria-hidden="true" {
                            img src=(p.url) alt="" width=(p.width) height=(p.height) decoding="async";
                        }
                    }
                    div.mg-spot-text {
                        span.mg-spot-cap { "Kun tanlovi" i {} (kind.name()) }
                        h2.mg-spot-t { a href=(href) { (t.title) } }
                        div.mg-spot-tags {
                            @if let Some(s) = t.scores.mal.score { span.tag { (icon("star", "i-4 t-p")) span.mono { (format!("{s:.1}")) } } }
                            @if let Some(s) = &t.status { span.tag { (label("status", s)) } }
                            @if let Some(n) = t.chapters { span.tag { (n) " bob" } }
                            @for g in t.genres.iter().take(3) { span.tag { (g.name) } }
                        }
                        @if let Some(d) = desc { p.mg-spot-desc { (d) } }
                        div.mg-spot-acts {
                            a.btn-watch href=(href) { (icon("book", "i-5")) span { "Batafsil" } }
                            a.btn-ghost href="/random" data-no-spa { (icon("dice", "i-5")) span { "Tasodifiy" } }
                        }
                    }
                }
            }
            @if !top.is_empty() {
                aside.mg-top aria-labelledby="h-week" {
                    h2 #h-week { "Haftaning topi" }
                    ol {
                        @for (i, c) in top.iter().enumerate() {
                            li {
                                a.mg-top-i href=(super::title::href(c.id)) {
                                    span.mg-top-n.mono { (i + 2) }
                                    span.mg-top-p {
                                        @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { img src=(v.url) alt="" width="48" height="68" loading="lazy" decoding="async"; }
                                    }
                                    span.mg-top-b {
                                        span.mg-top-t { (c.title) }
                                        span.mg-top-m {
                                            (Kind::of_card(c).name())
                                            @if let Some(y) = c.year { " · " (y) }
                                            @if let Some(s) = c.score { " · " (icon("star", "i-3_5 t-p")) (format!("{s:.1}")) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ── Turlar ──────────────────────────────────────────────────────────────────

/// To'rt tur: har birida yelpig'ich bo'lib turgan uchta muqova, nomi va soni — katalogning shu turiga.
fn kind_tiles(list: &[(Kind, u64, Vec<Card>)]) -> Markup {
    let sub = |k: Kind| match k {
        Kind::Manga => "Yaponiya komikslari",
        Kind::Manhwa => "Koreya — rangli, vertikal",
        Kind::Manhua => "Xitoy komikslari",
        Kind::Ranobe => "Yengil romanlar",
    };
    html! {
        nav.mg-tiles.stagger aria-label="Asar turlari" {
            @for (i, (k, n, covers)) in list.iter().enumerate() {
                a.mg-tile href={ "/catalog?type=" (k.key()) } style={ "--n:" (i) } data-kind=(k.key()) {
                    span.mg-fan aria-hidden="true" {
                        @for c in covers.iter().take(3).rev() {
                            @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { img src=(v.url) alt="" width="96" height="136" loading="lazy" decoding="async"; }
                        }
                    }
                    span.mg-tile-b {
                        b { (k.name()) }
                        small { (sub(*k)) }
                    }
                    span.mg-tile-n.mono { (num(*n)) }
                }
            }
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
