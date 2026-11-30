//! Bosh sahifa: tavsiya etilganlar (akkordeon), o'qish tarixi, top asarlar, yangilanishlar, faol foydalanuvchilar,
//! sharhlar, forum, promo va yangiliklar.
//!
//! Manbalar: anime — kawaii-api (tavsiya va top: saytdagi mashhurlik, bo'lmasa kawaii-api mashhurligi; yangilanishlar —
//! `GET /voices/recent`), faol foydalanuvchilar — Kawaii ID mavsum reytingi, sharhlar — saytning o'z bazasi, tomosha
//! tarixi — kirgan foydalanuvchiniki (`/me/history`, JS bilan — sahifa hamma uchun bir xil keshlanadi). Forum va
//! yangiliklar hozircha namuna (`crate::data`): forum dizayni yangilanadi, yangiliklar manbai hali yo'q.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use axum::response::Response;
use maud::{Markup, html};

use super::icons::icon;
use super::layout::{self, Meta};
use crate::assets;
use crate::cache::PageCache;
use crate::data::{self, News, TopicKind};
use crate::forum::Topic;
use crate::fmt::{ago, label, num};
use crate::{api, social};

/// Bosh sahifa hamma uchun bir xil — keshdan, oldindan siqilgan holda (`crate::cache`). Ma'lumot 2 daqiqa saqlanadi.
pub async fn handler(headers: HeaderMap) -> Response {
    static CACHE: PageCache = PageCache::new();
    let d = Home::cached().await;
    CACHE.serve(&headers, || render(&d))
}

pub struct Home {
    pub featured: Vec<Feat>,
    pub trending: [Vec<TCard>; 3],
    pub recent: Vec<Recent>,
    pub leaders: Vec<Leader>,
    pub reviews: Vec<HomeReview>,
    pub topics: Vec<Topic>,
    /// Fandub postlari (hammaniki; kirgan va obunasi bor bo'lsa `app.js` `/me/feed` bilan almashtiradi)
    pub posts: Vec<crate::posts::Post>,
    pub news: Vec<News>,
}

pub struct Feat {
    pub id: i64,
    pub title: String,
    pub kind: String,
    pub genres: Vec<String>,
    pub description: String,
    pub status: String,
    pub episodes: Option<u32>,
    pub score: Option<f32>,
    pub year: Option<u16>,
    pub poster: Option<api::ImgVariant>,
}

/// Top ro'yxatdagi karta.
pub struct TCard {
    pub id: i64,
    pub title: String,
    pub kind: String,
    pub poster: Option<api::ImgVariant>,
    pub score: Option<f32>,
}

impl TCard {
    fn of(c: &api::Card) -> Self {
        Self {
            id: c.id,
            title: c.title.clone(),
            kind: c.format.as_deref().map(|f| label("format", f)).unwrap_or_default(),
            poster: c.poster.as_ref().and_then(|p| p.small()).cloned(),
            score: c.score,
        }
    }
}

/// Yangilanish: bir animega bir fandub ketma-ket qo'shgan epizodlar bitta yozuvda (`1100–1101-epizod`).
pub struct Recent {
    pub card: TCard,
    pub episodes: (f64, f64),
    pub fandub: String,
}

pub struct Leader {
    pub username: String,
    pub name: String,
    pub avatar: Option<String>,
    pub level: u32,
    pub xp: u64,
    pub rank: String,
    pub frame: Option<String>,
    pub frame_wide: bool,
}

pub struct HomeReview {
    pub title_id: i64,
    pub anime: String,
    pub poster: Option<api::ImgVariant>,
    pub author: String,
    pub score: i16,
    /// Oddiy matn, faqat spoylerlar (xavfsiz HTML)
    pub excerpt: maud::PreEscaped<String>,
    pub likes: i32,
    pub created_at: chrono::DateTime<chrono::Utc>,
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
        // Top: yakunlangan va davom etayotgan manga/manhwa, ranobe
        let q = |extra: &str| format!("kind=manga&sort=popularity&limit=5{extra}");
        let (qf, qo, qm) = (q("&status=FINISHED&format=MANGA,ONE_SHOT"), q("&status=RELEASING&format=MANGA,ONE_SHOT"), q("&format=NOVEL"));
        let (popular, finished, ongoing, movies, voices, leaders, reviews) = tokio::join!(
            async { match crate::db::get() { Some(db) => social::popular(db, 12).await, None => Vec::new() } },
            a.titles(&qf),
            a.titles(&qo),
            a.titles(&qm),
            a.titles("kind=manga&sort=updated&limit=7"),
            crate::auth::season_leaders(5),
            async { match crate::db::get() { Some(db) => social::recent_reviews(db, 4).await, None => Vec::new() } },
        );
        let cards = |r: Result<Arc<api::List<api::Card>>, api::Error>| r.map(|l| l.data.iter().map(TCard::of).collect()).unwrap_or_default();
        let trending: [Vec<TCard>; 3] = [cards(finished), cards(ongoing), cards(movies)];

        // Tavsiya: saytda eng ko'p ko'rilganlar, yetmasa — top ro'yxatlardan
        let mut feat_ids: Vec<i64> = popular;
        for c in trending.iter().flatten() {
            if !feat_ids.contains(&c.id) {
                feat_ids.push(c.id);
            }
        }
        let titles = futures::future::join_all(feat_ids.iter().take(8).map(|id| a.title(*id))).await;
        let featured: Vec<Feat> = titles
            .into_iter()
            .filter_map(Result::ok)
            .filter(|t| super::gate::reasons(t).is_empty())
            .take(5)
            .map(|t| Feat {
                id: t.id,
                description: ["uz", "en"].iter().find_map(|l| t.descriptions.get(*l).filter(|d| !d.trim().is_empty())).map(|d| social::excerpt(d, 260)).unwrap_or_default(),
                kind: crate::kinds::Kind::of(&t).name().to_string(),
                genres: t.genres.iter().map(|g| g.name.clone()).collect(),
                status: t.status.clone().unwrap_or_default(),
                episodes: t.chapters,
                score: t.scores.mal.score,
                year: t.year,
                poster: t.images.poster.as_ref().and_then(|p| p.max()).cloned(),
                title: t.title,
            })
            .collect();

        Self {
            featured,
            trending,
            recent: voices.map(|l| l.data.iter().map(|c| Recent { card: TCard::of(c), episodes: (f64::from(c.chapters.unwrap_or(0)), f64::from(c.chapters.unwrap_or(0))), fandub: crate::kinds::Kind::of_card(c).name().to_string() }).collect()).unwrap_or_default(),
            leaders: leaders
                .iter()
                .map(|r| {
                    let s = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let avatar = s("avatar_url");
                    Leader {
                        username: s("username"),
                        name: s("display_name"),
                        avatar: (!avatar.is_empty() && avatar.starts_with("http")).then_some(avatar),
                        level: r.get("level").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                        xp: r.get("season_xp").and_then(|v| v.as_u64()).unwrap_or(0),
                        rank: s("rank").to_lowercase(),
                        frame: Some(s("frame_url")).filter(|f| f.starts_with("http")),
                        frame_wide: r.get("frame_wide").and_then(|v| v.as_bool()).unwrap_or(false),
                    }
                })
                .collect(),
            reviews: home_reviews(reviews).await,
            topics: crate::forum::list(12).await,
            posts: match crate::db::get() {
                Some(db) => crate::posts::recent(db, None, 12).await,
                None => Vec::new(),
            },
            news: data::news().into_iter().take(10).collect(),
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
                anime: t.title.clone(),
                poster: t.images.poster.as_ref().and_then(|p| p.small()).cloned(),
                author: r.author.display().to_string(),
                score: r.score,
                excerpt: crate::rich::excerpt(&r.body, 110),
                likes: r.likes,
                created_at: r.created_at,
            })
        })
        .collect()
}

pub fn render(d: &Home) -> String {
    layout::render(
        Meta {
            title: "Kawaii Manga — manga, manhwa va ranobe oʻzbek tilida",
            description: "Manga, manhwa, manhua va ranobe oʻzbek tilida: top asarlar, yangilanishlar, taqrizlar, forum va yangiliklar — Kawaii Manga.",
            path: "/",
            crumbs: Vec::new(),
        },
        html! {
            h1.sr-only { "Kawaii Manga — manga, manhwa va ranobe" }
            @if !d.featured.is_empty() { (featured(&d.featured)) }
            // Tomosha tarixi — faqat kirgan va nimadir ko'rgan foydalanuvchiga (`app.js` `/me/history` bilan to'ldiradi);
            // mehmonga bu bo'lim umuman ko'rinmaydi
            section.sec.reveal #home-history aria-labelledby="h-playback" data-home-history hidden {
                (header("h-playback", "Oʻqish tarixi", "Oxirgi oʻqigan asarlaringiz — qolgan joyidan davom eting", "/profil"))
                div.hist-slot {}
            }
            section.sec.reveal aria-labelledby="h-top" {
                (header("h-top", "Top asarlar", "Hozir oʻqilyapti", "/catalog"))
                // Telefonda ustunlar yonma-yon suriladi (barmoq bilan), tablar — tepada; tanlov belgisi surish bilan
                // birga harakatlanadi (`--tp`, app.js)
                div.trend-tabs role="tablist" aria-label="Top asarlar turi" {
                    i.trend-ink aria-hidden="true" {}
                    @for (i, t) in ["Yakunlangan", "Davom etmoqda", "Ranobe"].iter().enumerate() {
                        button.trend-tab.is-on[i == 0] type="button" role="tab" data-tab=(i) aria-selected=(i == 0) { (t) }
                    }
                }
                div.trend.stagger data-trend {
                    (trend_col(0, "Yakunlangan", &d.trending[0]))
                    (trend_col(1, "Davom etmoqda", &d.trending[1]))
                    (trend_col(2, "Ranobe", &d.trending[2]))
                }
            }
            div.split {
                section.sec.reveal aria-labelledby="h-recent" {
                    (header("h-recent", "Yangilanishlar", "Yaqinda yangilangan asarlar", "/catalog?sort=updated"))
                    div.stack.stagger { @for (i, r) in d.recent.iter().enumerate() { (recent(r, i)) } }
                }
                div.side {
                    @if !d.leaders.is_empty() {
                        section.sec.reveal aria-labelledby="h-leaders" {
                            (header("h-leaders", "Foydalanuvchilar", "Mavsumning faol foydalanuvchilari", &format!("{}/season", crate::auth::id_url())))
                            @let top = d.leaders.first().map_or(1, |l| l.xp.max(1));
                            ol.stack.leaders.stagger { @for (i, l) in d.leaders.iter().enumerate() { (leader(i + 1, l, top, i)) } }
                        }
                    }
                    section.sec.reveal aria-labelledby="h-reviews" {
                        (header("h-reviews", "Sharhlar", "Soʻnggi sharhlar", "/catalog"))
                        @if d.reviews.is_empty() {
                            (super::ui::empty_state("star", "Hali sharh yoʻq", "Asar sahifasida birinchi boʻlib baholang."))
                        } @else {
                            div.stack.rv-list.stagger { @for (i, r) in d.reviews.iter().enumerate() { (review(r, i)) } }
                        }
                    }
                }
            }
            div.split.half {
                section.sec.reveal aria-labelledby="h-forum" {
                    (header("h-forum", "Forumlar", "Soʻnggi forum mavzulari", "/forum"))
                    (forum(&d.topics))
                }
                (promo())
            }
            @if !d.posts.is_empty() {
                section.sec.reveal #home-posts aria-labelledby="h-posts" data-home-posts {
                    div.sec-head {
                        div { h2 #h-posts { "Fandublardan" } p data-home-posts-sub { "Oʻzbekcha dublyaj jamoalarining soʻnggi postlari" } }
                        a.sec-all href="/fandubs" { "Fandublar" (icon("chevron-right", "i-5")) }
                    }
                    (super::ui::scroller("ps-shelf", "Fandub postlari", None, super::posts::shelf(&d.posts)))
                }
            }
            section.sec.reveal aria-labelledby="h-news" {
                (header("h-news", "Yangiliklar", "Eng soʻnggi yangiliklar", "/news"))
                (news(&d.news))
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

fn img(src: &str, alt: &str, w: u32, h: u32, eager: bool) -> Markup {
    html! {
        img src=(src) alt=(alt) width=(w) height=(h) decoding="async" referrerpolicy="no-referrer"
            loading=(if eager { "eager" } else { "lazy" }) fetchpriority=[eager.then_some("high")];
    }
}

fn pic(v: Option<&api::ImgVariant>, w: u32, h: u32, eager: bool) -> Markup {
    match v {
        Some(v) => img(&v.url, "", w, h, eager),
        None => html! {},
    }
}

fn anime_href(id: i64) -> String {
    super::anime::href(id)
}

// ── Tavsiya etilganlar ────────────────────────────────────────────────────

/// Kompyuterda akkordeon (biri ochiq, qolganlari tor ustun; 10 s da keyingisiga o'tadi, sichqoncha yoki fokus bilan
/// tanlanadi), telefonda — suriladigan kartalar. JS bo'lmasa ham uchinchisi ochiq turadi.
fn featured(list: &[Feat]) -> Markup {
    let active = 2.min(list.len().saturating_sub(1));
    html! {
        div.feat-box {
        section.feat aria-label="Tavsiya etilgan asarlar" data-feat {
            @for (i, a) in list.iter().take(5).enumerate() {
                article.feat-item.is-active[i == active].after[i > active] data-i=(i) style={ "--i:" (i) } {
                    a.feat-link href=(anime_href(a.id)) aria-label={ (a.title) " — oʻqish" } {}
                    // Hammasi darhol va sinxron ochiladi: karta kengayganda (ayniqsa boshqa oynadan qaytgach) rasm hali
                    // qayta chizilmagan bo'lib, orqa fon bir lahza qora/oq bo'lib ko'rinmasin
                    div.feat-media style=[a.poster.as_ref().map(|v| format!("background-image:url('{}')", v.url.replace('\'', "%27")))] {
                        @if let Some(v) = &a.poster {
                            img src=(v.url) alt="" width="736" height="1104" decoding="sync" loading="eager" referrerpolicy="no-referrer" fetchpriority=[(i == active).then_some("high")];
                        }
                    }
                    div.feat-shade {}
                    // Yopiq holat: tartib raqami, baho, janrlar, vertikal nom, yil
                    div.feat-col aria-hidden="true" {
                        div.feat-col-top { span.mono { "0" (i + 1) } i.rule {} }
                        div.feat-col-mid {
                            @if let Some(s) = a.score { span.feat-score { (icon("star", "i-5 t-p")) span.mono { (format!("{s:.1}")) } } }
                            @for g in a.genres.iter().take(2) { span.feat-genre { (g) } }
                        }
                        span.feat-vtitle { (a.title) }
                        div.feat-col-bot { i.rule {} @if let Some(y) = a.year { span.mono { (y) } } }
                    }
                    // Ochiq holat
                    div.feat-body {
                        h3.feat-title.long[a.title.chars().count() > 22] { (a.title) }
                        div.feat-tags {
                            @if !a.status.is_empty() { span.tag.tag-p { (label("status", &a.status)) } }
                            @if let Some(e) = a.episodes { span.tag { (e) " bob" } }
                            @if let Some(s) = a.score { span.tag { (icon("star", "i-4 t-p")) span.mono { (format!("{s:.1}")) } } }
                            @if !a.kind.is_empty() { span.tag { (a.kind) } }
                        }
                        p.feat-desc { (a.description) }
                        a.btn-watch href=(anime_href(a.id)) tabindex="-1" { (icon("book", "i-5")) span { "Oʻqish" } }
                    }
                }
            }
        }
        // Indikatorlar: qaysi biri ochiq va keyingisiga qancha qoldi; bosilsa — o'sha anime
        div.feat-dots data-feat-dots {
            @for (i, a) in list.iter().take(5).enumerate() {
                button.feat-dot.is-active[i == active] type="button" data-i=(i) aria-label={ (i + 1) ". " (a.title) } { i {} }
            }
        }
        }
    }
}

// ── Tomosha tarixi (kirgan foydalanuvchi; `GET /me/history` — HTML bo'lak) ───

pub fn history(list: &[social::Progress]) -> Markup {
    html! {
        div.hscroll data-scroller {
            button.hs-btn type="button" data-dir="-1" aria-label="Orqaga" { (icon("chevron-left", "i-6")) }
            div.hs-track tabindex="0" {
                @for p in list {
                    @let s = |k: &str| p.info.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                    @let pct = if p.duration > 0 { (p.position as f32 / p.duration as f32 * 100.0).min(100.0) } else { 0.0 };
                    @let href = { let h = s("href"); if h.starts_with('/') { h } else { anime_href(p.title_id) } };
                    a.pb href=(href) {
                        span.pb-row {
                            span.pb-thumb { @let im = s("img"); @if !im.is_empty() { (img(&im, "", 160, 112, false)) } (icon("play", "i-5 pb-play")) }
                            span.pb-text {
                                span.pb-title { (s("anime")) }
                                span.pb-ep { span.t-p { (s("title")) } }
                            }
                        }
                        span.bar role="progressbar" aria-label="Koʻrilgan qismi" aria-valuenow=(pct.round() as u32) aria-valuemin="0" aria-valuemax="100" {
                            i style={ "width:" (format!("{pct:.1}")) "%" } {}
                        }
                    }
                }
            }
            button.hs-btn type="button" data-dir="1" aria-label="Oldinga" { (icon("chevron-right", "i-6")) }
        }
    }
}

// ── Top animelar ──────────────────────────────────────────────────────────

fn trend_col(tab: usize, title: &str, list: &[TCard]) -> Markup {
    html! {
        div.trend-col.is-on[tab == 0] data-tab=(tab) role="tabpanel" style={ "--n:" (tab) } {
            h3.trend-head { i {} (title) }
            @for (i, c) in list.iter().enumerate() {
                a.trend-item href=(anime_href(c.id)) {
                    span.trend-fx aria-hidden="true" { i.noise {} }
                    span.trend-rank.mono aria-label={ (i + 1) "-oʻrin" } { (i + 1) }
                    span.trend-poster { (pic(c.poster.as_ref(), 96, 120, false)) }
                    span.trend-text {
                        span.trend-title { (c.title) }
                        span.trend-sub {
                            span.t-p.up { (c.kind) }
                            @if let Some(sc) = c.score { span.trend-score { (icon("star", "i-3_5 t-p")) span.mono { (format!("{sc:.1}")) } } }
                        }
                    }
                }
            }
        }
    }
}

// ── Yangilanishlar ────────────────────────────────────────────────────────

/// `12–13-epizod` yoki `24-epizod`.
fn episodes_label((_, b): (f64, f64)) -> String {
    if b > 0.0 { format!("{b} bob") } else { "Davom etmoqda".into() }
}

fn episode_href(r: &Recent) -> String {
    anime_href(r.card.id)
}

fn recent(r: &Recent, n: usize) -> Markup {
    let href = episode_href(r);
    html! {
        article.rc style={ "--n:" (n) } data-title-id=(r.card.id) {
            span.rc-fx aria-hidden="true" {
                i.rc-glow {} i.rc-slash {} i.rc-noise.noise {}
                i.px style="top:8px;left:25%;animation-delay:.1s" {}
                i.px style="bottom:16px;left:33%;animation-delay:.4s" {}
                i.px style="top:50%;left:40px;animation-delay:.7s" {}
                i.rc-line {}
            }
            a.rc-main href=(href) {
                span.rc-poster { i.rc-shine {} (pic(r.card.poster.as_ref(), 120, 160, false)) }
                span.rc-text {
                    h3.rc-title { (r.card.title) }
                    span.rc-meta {
                        span.chip-p { (episodes_label(r.episodes)) }
                        span.up.muted { (r.card.kind) }
                    }
                    span.rc-foot {
                        span.rc-dub title="Turi" { (icon("book", "i-3_5")) (r.fandub) }
                    }
                }
            }
            div.rc-actions {
                a.act href=(href) aria-label="Oʻqish" title="Oʻqish" { (icon("book", "")) }
                button.act type="button" data-mark={ "saved:" (r.card.id) } aria-pressed="false" aria-label="Saqlash" title="Saqlash" { (icon("bookmark", "")) }
                button.act type="button" data-mark={ "fav_title:" (r.card.id) } aria-pressed="false" aria-label="Sevimlilarga qoʻshish" title="Sevimli" { (icon("heart", "")) }
            }
        }
    }
}

// ── Faol foydalanuvchilar (Kawaii ID mavsum reytingi) ─────────────────────

fn leader(place: usize, l: &Leader, top: u64, n: usize) -> Markup {
    let pct = (l.xp as f64 / top as f64 * 100.0).min(100.0);
    let rank = match l.rank.as_str() {
        r @ ("patrol" | "amethyst" | "ruby" | "emerald" | "gold" | "iron" | "wood") => r,
        _ => "wood",
    };
    let shown = if l.name.trim().is_empty() { &l.username } else { &l.name };
    html! {
        li.ld data-rank=(rank) style={ "--n:" (n) } {
            a.ld-in href={ (crate::auth::id_url()) "/u/" (l.username) } {
                img.ld-rank src=(assets::url(&rank_img(rank))) alt=(rank) width="44" height="44" loading="lazy" decoding="async";
                (super::ui::id_avatar(l.avatar.as_deref(), l.frame.as_deref(), l.frame_wide, shown, "idav-ld"))
                span.ld-body {
                    span.ld-top {
                        span.ld-who {
                            span.ld-name { (shown) }
                            span.ld-lvl { span.mono.ld-c { "LVL " (l.level) } span.ld-sep { " • " } span.mono.muted { (num(l.xp)) " XP" } }
                        }
                        span.ld-place { span.ld-hash { "#" } (place) }
                    }
                    span.bar.ld-bar { i style={ "width:" (format!("{pct:.1}")) "%" } {} }
                }
            }
        }
    }
}

/// `assets::url` `const fn` — nomlar ro'yxati build paytida tekshiriladi.
fn rank_img(key: &str) -> String {
    format!("img/rank/{key}.webp")
}

// ── Sharhlar ──────────────────────────────────────────────────────────────

fn review(r: &HomeReview, n: usize) -> Markup {
    let (cls, sign, lbl) = match r.score {
        8..=10 => ("s-pos", "+", "Ijobiy"),
        5..=7 => ("s-neu", "=", "Betaraf"),
        _ => ("s-neg", "−", "Salbiy"),
    };
    html! {
        a.rv href={ (anime_href(r.title_id)) "#reviews" } style={ "--n:" (n) } {
            span.rv-poster { (pic(r.poster.as_ref(), 88, 112, false)) }
            span.rv-body {
                span.rv-tags { span.tag-sm { (icon("star", "i-3_5")) (r.score) "/10" } span.sent.(cls) title=(lbl) aria-label=(lbl) { (sign) } }
                span.rv-title { (r.excerpt.clone()) }
                span.rv-anime { (r.anime) " · " (r.author) }
                span.rv-meta {
                    span.rv-stats { span { (icon("like", "i-3_5")) (r.likes) } }
                    time datetime=(r.created_at.to_rfc3339()) { (crate::fmt::ago_dt(r.created_at)) }
                }
            }
        }
    }
}

// ── Forum ─────────────────────────────────────────────────────────────────

pub(super) fn topic_style(k: TopicKind) -> (&'static str, &'static str, &'static str) {
    match k {
        TopicKind::Discussion => ("Muhokama", "c-blue", "t-discussion"),
        TopicKind::Spoiler => ("Spoyler", "c-pink", "t-spoiler"),
        TopicKind::Event => ("Tadbir", "c-primary", "calendar"),
        TopicKind::Manga => ("Manga", "c-green", "book"),
        TopicKind::Recommendation => ("Tavsiya", "c-yellow", "t-recommendation"),
        TopicKind::Dubbing => ("Dublyaj", "c-orange", "t-dubbing"),
        TopicKind::Versus => ("Versus", "c-red", "t-versus"),
        TopicKind::Creative => ("Ijod", "c-amethyst", "image"),
        TopicKind::Offtop => ("Erkin suhbat", "c-iron", "dice"),
        TopicKind::News => ("Eʼlon", "c-gold", "bell"),
        TopicKind::Feedback => ("Taklif", "c-emerald", "note"),
    }
}

fn forum(list: &[Topic]) -> Markup {
    html! {
        div.vscroll data-scroller data-axis="y" {
            button.hs-btn type="button" data-dir="-1" aria-label="Yuqoriga" { (icon("chevron-up", "i-6")) }
            div.hs-track tabindex="0" {
                @for t in list {
                    @let (label, color, ic) = topic_style(super::forum::kind_of(&t.board));
                    a.tp.(color) href={ "/forum/" (t.id) } {
                        span.tp-icon { (icon(ic, "")) }
                        span.tp-body {
                            span.tp-top {
                                span.tp-kind { (label) }
                                span.tp-author.mono { (icon("user", "i-3_5")) (t.author.display()) }
                            }
                            span.tp-title { (t.subject) }
                            span.tp-meta.mono {
                                span.tp-stats {
                                    span { (icon("comment", "i-3_5")) (num(t.replies.max(0) as u64)) }
                                    span { (icon("eye", "i-4")) (num(t.views.max(0) as u64)) }
                                }
                                time datetime=(t.created_at.to_rfc3339()) { (crate::fmt::ago_dt(t.created_at)) }
                            }
                        }
                    }
                }
            }
            button.hs-btn type="button" data-dir="1" aria-label="Pastga" { (icon("chevron-down", "i-6")) }
        }
    }
}

// ── Promo ─────────────────────────────────────────────────────────────────

/// (maskot, so'z, izoh, tugma matni, havola)
const PROMO: &[(&str, &str, &str, &str, &str)] = &[
    (
        "img/promo/promo-1.webp",
        "Manga",
        "Manga, manhwa va manhua — oʻzbek tilida, bir joyda",
        "Katalogga oʻtish",
        "/catalog",
    ),
    (
        "img/promo/promo-2.webp",
        "Ranobe",
        "Yengil romanlar — qulay oʻquvchi tez orada",
        "Ranobelar",
        "/catalog?type=ranobe",
    ),
    (
        "img/promo/promo-3.webp",
        "Forum",
        "Asarlarni muhokama qiling, spoylersiz",
        "Forumga oʻtish",
        "/forum",
    ),
    (
        "img/promo/promo-4.webp",
        "Kawaii",
        "Bitta akkaunt — anime, manga, radio va reyting",
        "Kawaii ID",
        layout::ID_URL,
    ),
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
                            a.promo-cta href=(href) tabindex=[(i != 0).then_some("-1")] { (cta) (icon("chevron-right", "i-5")) }
                        }
                    }
                }
                div.promo-dots aria-hidden="true" { @for i in 0..PROMO.len() { i.is-on[i == 0] {} } }
            }
        }
    }
}

// ── Yangiliklar ───────────────────────────────────────────────────────────

/// Lenta: ixcham kartalar bitta qatorda — sichqoncha bilan tortib (yoki tugmalar, g'ildirak, barmoq bilan)
/// suriladi. Har kartada raqam, toifa, sarlavha va vaqt; birinchisi "Yangi".
fn news(list: &[News]) -> Markup {
    if list.is_empty() {
        return html! {};
    }
    html! {
        div.hscroll.nwr data-scroller {
            div.hs-track tabindex="0" data-drag {
                @for (i, n) in list.iter().enumerate() {
                    a.nwr-card href={ "/news/" (n.id) } draggable="false" {
                        span.nwr-img {
                            (img(n.image, "", 576, 324, false))
                            span.nwr-no.mono { (format!("{:02}", i + 1)) }
                            @if i == 0 { span.nwr-new { "Yangi" } }
                        }
                        span.nwr-body {
                            span.nwr-meta { span.nwr-cat { (super::news::category_name(n.category)) } time datetime=(n.created_at) { (ago(n.created_at)) } }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Home {
        let card = |id| TCard { id, title: format!("Anime {id}"), kind: "TV".into(), poster: None, score: Some(8.1) };
        Home {
            featured: (1..=5)
                .map(|id| Feat { id, title: format!("F{id}"), kind: "TV".into(), genres: vec!["Jangari".into()], description: "d".into(),
                    status: "FINISHED".into(), episodes: Some(12), score: Some(8.0), year: Some(2020), poster: None })
                .collect(),
            trending: [vec![card(1)], vec![card(2)], vec![card(3)]],
            recent: vec![Recent { card: card(9), episodes: (1100.0, 1101.0), fandub: "Anibla".into() }],
            leaders: Vec::new(),
            reviews: Vec::new(),
            topics: crate::forum::sample_topics(),
            posts: Vec::new(),
            news: data::news().into_iter().take(4).collect(),
        }
    }

    #[test]
    fn updates_and_sections() {
        assert_eq!(episodes_label((24.0, 24.0)), "24 bob");
        assert_eq!(episodes_label((0.0, 0.0)), "Davom etmoqda");
        let html = render(&sample());
        assert!(html.contains("1101 bob"));
        assert!(html.contains("trend-rank"));
        assert!(!html.contains("Tarixingizni saqlang"));
        assert!(html.contains("data-home-history"));
        assert_eq!(html.matches("<button class=\"feat-dot").count(), 5);
    }
}
