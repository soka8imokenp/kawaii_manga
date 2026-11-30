//! Bosh sahifa: tepada — tavsiya etilganlar (anime saytidagi akkordeon: hozir eng mashhur beshta asar), ostida turlar
//! qatori; keyin javonlar (barmoq yoki sichqoncha bilan suriladi): mashhur, eng yuqori baho, davom etayotganlar,
//! ranobe; yangiliklar lentasi, sharhlar va Sumire maskoti bilan promo (anime saytidagidek).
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
    /// Eng mashhur beshtasi to'liq (tavsif va aniq tur — manhwa/manhua ro'yxat kartasida ajralmaydi)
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
        let leads = futures::future::join_all(popular.iter().take(8).map(|c| a.title(c.id))).await.into_iter().filter_map(Result::ok).filter(|t: &Title| super::gate::reasons(t).is_empty()).take(5).collect();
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
            @if !d.leads.is_empty() { (featured(&d.leads)) }
            (kinds_row(&d.kinds))
            (shelf("h-pop", "Mashhur", "Hozir eng koʻp oʻqilayotganlar", "/catalog", &d.popular))
            (shelf("h-best", "Eng yuqori baho", "Oʻquvchilar eng yuqori baholagan asarlar", "/catalog?sort=score", &d.best))
            (shelf("h-rel", "Davom etmoqda", "Yangi boblari chiqib turgan asarlar", "/catalog?status=RELEASING", &d.releasing))
            (shelf("h-ln", "Ranobe", "Yengil romanlar — matnli asarlar", "/catalog?type=ranobe", &d.ranobe))
            section.sec.reveal aria-labelledby="h-news" {
                (header("h-news", "Yangiliklar", "Eng soʻnggi yangiliklar", crate::views::layout::NEWS_URL))
                (news(&crate::news::news()))
            }
            div.split.half {
                section.sec.reveal aria-labelledby="h-reviews" {
                    (header("h-reviews", "Sharhlar", "Oʻquvchilarning soʻnggi sharhlari", "/catalog"))
                    @if d.reviews.is_empty() {
                        (super::ui::empty_state("star", "Hali sharh yoʻq", "Asar sahifasida birinchi boʻlib baholang — 1 dan 10 gacha ball va nega aynan shu baho."))
                    } @else {
                        div.mg-rvs.stagger { @for (i, r) in d.reviews.iter().enumerate() { (review(r, i)) } }
                    }
                }
                (promo())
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

// ── Tavsiya etilganlar ──────────────────────────────────────────────────────

/// Kompyuterda akkordeon (biri ochiq, qolganlari tor ustun; 10 s da keyingisiga o'tadi, sichqoncha yoki fokus bilan
/// tanlanadi), telefonda — suriladigan kartalar. JS bo'lmasa ham uchinchisi ochiq turadi. Anime saytidagi bilan bir xil.
fn featured(list: &[Title]) -> Markup {
    let active = 2.min(list.len().saturating_sub(1));
    html! {
        div.feat-box {
        section.feat aria-label="Tavsiya etilgan asarlar" data-feat {
            @for (i, t) in list.iter().enumerate() {
                @let poster = t.images.poster.as_ref().and_then(|p| p.max());
                @let href = super::title::href(t.id);
                @let score = t.scores.mal.score;
                @let desc = ["uz", "en"].iter().find_map(|l| t.descriptions.get(*l).filter(|d| !d.trim().is_empty())).map(|d| social::excerpt(d, 260)).unwrap_or_default();
                article.feat-item.is-active[i == active].after[i > active] data-i=(i) style={ "--i:" (i) } {
                    a.feat-link href=(href) aria-label={ (t.title) " — batafsil" } {}
                    div.feat-media style=[poster.map(|v| format!("background-image:url('{}')", v.url.replace('\'', "%27")))] {
                        @if let Some(v) = poster {
                            img src=(v.url) alt="" width="736" height="1104" decoding="sync" loading="eager" referrerpolicy="no-referrer" fetchpriority=[(i == active).then_some("high")];
                        }
                    }
                    div.feat-shade {}
                    // Yopiq holat: tartib raqami, baho, janrlar, vertikal nom, yil
                    div.feat-col aria-hidden="true" {
                        div.feat-col-top { span.mono { "0" (i + 1) } i.rule {} }
                        div.feat-col-mid {
                            @if let Some(s) = score { span.feat-score { (icon("star", "i-5 t-p")) span.mono { (format!("{s:.1}")) } } }
                            @for g in t.genres.iter().take(2) { span.feat-genre { (g.name) } }
                        }
                        span.feat-vtitle { (t.title) }
                        div.feat-col-bot { i.rule {} @if let Some(y) = t.year { span.mono { (y) } } }
                    }
                    // Ochiq holat
                    div.feat-body {
                        h3.feat-title.long[t.title.chars().count() > 22] { (t.title) }
                        div.feat-tags {
                            @if let Some(s) = &t.status { span.tag.tag-p { (crate::fmt::label("status", s)) } }
                            @if let Some(n) = t.chapters { span.tag { (n) " bob" } }
                            @if let Some(s) = score { span.tag { (icon("star", "i-4 t-p")) span.mono { (format!("{s:.1}")) } } }
                            span.tag { (Kind::of(t).name()) }
                        }
                        p.feat-desc { (desc) }
                        a.btn-watch href=(href) tabindex="-1" { (icon("book", "i-5")) span { "Oʻqish" } }
                    }
                }
            }
        }
        div.feat-dots data-feat-dots {
            @for (i, t) in list.iter().enumerate() {
                button.feat-dot.is-active[i == active] type="button" data-i=(i) aria-label={ (i + 1) ". " (t.title) } { i {} }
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

// ── Promo ─────────────────────────────────────────────────────────────────

/// (maskot, so'z, izoh, tugma matni, havola)
const PROMO: &[(&str, &str, &str, &str, &str)] = &[
    ("img/promo/promo-1.webp", "Manga", "Oʻzbekcha tarjimalar va qulay oʻquvchi tez orada", "Katalogga oʻtish", "/catalog?type=manga"),
    ("img/promo/promo-2.webp", "Ranobe", "Yengil romanlar — shrift va fonni oʻzingiz tanlaysiz", "Ranobelar", "/catalog?type=ranobe"),
    ("img/promo/promo-3.webp", "Anime", "Sevimli asaringizning anime moslashuvini tomosha qiling", "Kawaii Anime", layout::ANIME_URL),
    ("img/promo/promo-4.webp", "Kawaii", "Bitta akkaunt — anime, manga, radio va reyting", "Kawaii ID", layout::ID_URL),
];

/// Sumire maskoti: 5 s da almashadi, so'z harfma-harf paydo bo'ladi; har birida shu bo'limga olib boradigan tugma.
fn promo() -> Markup {
    html! {
        aside.promo.reveal aria-label="Kawaii boʻlimlari" data-promo {
            div.promo-in {
                img.promo-bg.only-dark src=(assets::url("img/promo/promo-dark-bg.webp")) alt="" width="1000" height="1000" loading="lazy" decoding="async";
                img.promo-bg.only-light src=(assets::url("img/promo/promo-light-bg.webp")) alt="" width="1000" height="1000" loading="lazy" decoding="async";
                @for (i, (src, word, note, cta, href)) in PROMO.iter().enumerate() {
                    div.promo-slide.is-active[i == 0] data-i=(i) {
                        img.promo-mascot src=(assets::url(src)) alt="" width="506" height="900" loading="lazy" decoding="async";
                        div.promo-copy {
                            p.promo-word {
                                @for (j, ch) in word.chars().enumerate() { span style={ "--i:" (j) } { (ch) } }
                            }
                            p.promo-note { (note) }
                            a.promo-cta href=(href) data-no-spa[href.starts_with("http")] tabindex=[(i != 0).then_some("-1")] { (cta) (icon("chevron-right", "i-5")) }
                        }
                    }
                }
                div.promo-dots aria-hidden="true" { @for i in 0..PROMO.len() { i.is-on[i == 0] {} } }
            }
        }
    }
}
