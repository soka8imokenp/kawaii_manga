//! Bosh sahifa: tepada — manga sahifasi kabi kadrlar (chapda maskot va uning gapi, o'ngda hozir eng mashhur uchta
//! asar, har birida izoh qutisi), ostida turlar qatori; keyin javonlar (barmoq yoki sichqoncha bilan suriladi):
//! mashhur, eng yuqori baho, davom etayotganlar, ranobe; yangiliklar lentasi va sharhlar.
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
    /// Eng mashhur uchtasi to'liq (banner va aniq tur — manhwa/manhua ro'yxat kartasida ajralmaydi)
    pub leads: Vec<Title>,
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
        let leads = futures::future::join_all(popular.iter().take(3).map(|c| a.title(c.id))).await.into_iter().filter_map(Result::ok).collect();
        let (n_ranobe, ranobe) = cards(ranobe);
        let mut kinds: Vec<(Kind, u64, Vec<Card>)> = Vec::new();
        for (k, r) in [(Kind::Manga, manga), (Kind::Manhwa, manhwa), (Kind::Manhua, manhua)] {
            let (n, list) = cards(r);
            kinds.push((k, n, list));
        }
        kinds.push((Kind::Ranobe, n_ranobe, ranobe.iter().take(3).cloned().collect()));

        Self {
            leads,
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
            h1.sr-only { "Kawaii Manga — manga, manhwa, manhua va ranobe oʻzbek tilida" }
            (page(d))
            (kinds_row(&d.kinds))
            (shelf("h-pop", "Mashhur", "Hozir eng koʻp oʻqilayotganlar", "/catalog", &d.popular))
            (shelf("h-best", "Eng yuqori baho", "Oʻquvchilar eng yuqori baholagan asarlar", "/catalog?sort=score", &d.best))
            (shelf("h-rel", "Davom etmoqda", "Yangi boblari chiqib turgan asarlar", "/catalog?status=RELEASING", &d.releasing))
            (shelf("h-ln", "Ranobe", "Yengil romanlar — matnli asarlar", "/catalog?type=ranobe", &d.ranobe))
            section.sec.reveal aria-labelledby="h-news" {
                (header("h-news", "Yangiliklar", "Eng soʻnggi yangiliklar", crate::views::layout::NEWS_URL))
                (news(&crate::news::news()))
            }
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

// ── Manga sahifasi ──────────────────────────────────────────────────────────

/// Kadrlar: chapda baland kadr — maskot skrintonda va gap pufagi; o'ngda tepada keng kadr — eng mashhur asar
/// banneri, pastda ikki kadr — 2- va 3-o'rindagilar. Har kadrda manga uslubidagi izoh qutisi.
fn page(d: &Home) -> Markup {
    html! {
        section.mg-page aria-label="Hozir eng koʻp oʻqilayotganlar" {
            div.mg-k.mg-k-girl {
                img src=(assets::url("img/mascot/bunny.webp")) alt="" width="933" height="1400" decoding="async" fetchpriority="high";
                p.mg-bubble { "Bugun nima" br; "oʻqiymiz?" }
                a.mg-box.mg-box-go href="/catalog" { "Katalog" (icon("chevron-right", "i-4")) }
            }
            @for (i, t) in d.leads.iter().enumerate() {
                @let banner = (i == 0).then(|| t.images.banner.as_ref().and_then(|b| b.max())).flatten();
                a.mg-k.(format!("mg-k-{}", i + 1)) href=(super::title::href(t.id)) {
                    @if let Some(b) = banner {
                        img src=(b.url) alt="" width=(b.width) height=(b.height) decoding="async";
                    } @else if let Some(v) = t.images.poster.as_ref().and_then(|p| p.max().or(p.small())) {
                        img src=(v.url) alt="" width=(v.width) height=(v.height) decoding="async";
                    }
                    span.mg-box {
                        small { (i + 1) "-oʻrin · " (Kind::of(t).name()) }
                        b { (t.title) }
                        @if i == 0 { span { @if let Some(n) = t.chapters { (n) " bob" } @if let Some(s) = t.scores.mal.score { " · " (format!("{s:.1}")) " baho" } } }
                    }
                }
            }
        }
    }
}

/// Turlar: rangli nuqta, nomi va soni — katalogning shu turiga.
fn kinds_row(list: &[(Kind, u64, Vec<Card>)]) -> Markup {
    html! {
        nav.mg-kr aria-label="Asar turlari" {
            @for (k, n, _) in list {
                a href={ "/catalog?type=" (k.key()) } data-kind=(k.key()) { i {} (k.name()) span.mono { (num(*n)) } }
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
                // Tugmasiz lenta: barmoq bilan yoki sichqoncha bilan tortib suriladi (`app.js` `[data-drag]`)
                div.hscroll data-scroller {
                    div.hs-track.mg-shelf tabindex="0" data-drag aria-label=(title) {
                        @for (i, c) in list.iter().enumerate() { (super::ui::anime_card(c, i)) }
                    }
                }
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

/// Yangiliklar lentasi — anime saytidagi bilan bir xil (o'qish — anime.kawaii.uz'da).
fn news(list: &[crate::news::News]) -> Markup {
    html! {
        div.hscroll.nwr data-scroller {
            div.hs-track tabindex="0" data-drag {
                @for (i, n) in list.iter().enumerate() {
                    a.nwr-card href={ (crate::views::layout::ANIME_URL) "/news/" (n.id) } draggable="false" data-no-spa {
                        span.nwr-img {
                            img src=(n.image) alt="" width="576" height="324" decoding="async" referrerpolicy="no-referrer" loading="lazy";
                            span.nwr-no.mono { (format!("{:02}", i + 1)) }
                            @if i == 0 { span.nwr-new { "Yangi" } }
                        }
                        span.nwr-body {
                            span.nwr-meta { span.nwr-cat { (crate::news::category_name(n.category)) } time datetime=(n.created_at) { (crate::fmt::ago(n.created_at)) } }
                            span.nwr-title { (n.title) }
                        }
                        i.px style="top:14%;left:30%;animation-delay:.1s" {}
                        i.px style="bottom:18%;left:62%;animation-delay:.4s" {}
                        i.px style="top:52%;left:12%;animation-delay:.7s" {}
                        i.nwr-line {}
                    }
                }
            }
        }
    }
}
