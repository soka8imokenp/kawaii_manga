//! Forum — bitta sahifada uchta panel (`app.js` joyida almashtiradi, manzil yangilanadi; JS'siz — havolalar):
//! - "Mavzular" (`/forum`, `?board=…`, `?q=`): chapda bo'limlar (guruhlarda), o'ngda mavzular ro'yxati — bo'lim va
//!   tartib (faol / yangi / javobsiz) sahifa qayta yuklanmasdan almashadi;
//! - "Arena" (`/forum/arena`, `/forum/arena/{slug}`): mavsum yakunlari va personajlar turniri — `views::arena`;
//! - "Tadbirlar" (`?tab=events`): arena bosqichlari va forum tadbirlari sanalari.
//!
//! Mavzu sahifasi (`/forum/{id}`): muallif posti, so'rovnoma yoki versus, javoblar (savolda — eng yaxshi javob).
//! Yangi mavzu (`/forum/new`): bo'lim, shakl, sarlavha, anime, matn. Yozish — `POST` yo'llar (pastda), ma'lumot —
//! `crate::forum` (baza; bazasiz — namuna, faqat o'qish). Moderator: mavzuni qadash/yopish/o'chirish, `/forum/reports`.

use std::time::Duration;

use axum::Json;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use maud::{Markup, PreEscaped, html};
use serde::Deserialize;
use serde_json::json;

use super::anime::{avatar, compact};
use super::home::topic_style;
use super::icons::icon;
use super::layout::{self, Meta};
use super::me::{clean_full as clean, err, html_part};
use super::ui::id_avatar;
use crate::api;
use crate::auth::{self, Auth};
use crate::data::TopicKind;
use crate::fmt::{ago_dt, num};
use crate::forum::{self, Format, Ref, Topic};

struct Board {
    slug: &'static str,
    kind: TopicKind,
    name: &'static str,
    desc: &'static str,
    group: usize,
    /// Faqat ma'muriyat yozadi
    staff: bool,
}

const GROUPS: [&str; 3] = ["Anime va manga", "Hamjamiyat", "Kawaii"];

const BOARDS: [Board; 11] = [
    Board {
        slug: "discussion",
        kind: TopicKind::Discussion,
        name: "Muhokama",
        desc: "Animelar, fasllar va epizodlar haqida suhbat",
        group: 0,
        staff: false,
    },
    Board {
        slug: "spoiler",
        kind: TopicKind::Spoiler,
        name: "Nazariya va spoylerlar",
        desc: "Koʻrib yoki oʻqib boʻlganlar uchun ochiq gap",
        group: 0,
        staff: false,
    },
    Board {
        slug: "versus",
        kind: TopicKind::Versus,
        name: "Versus",
        desc: "Kim kuchliroq — tarafingizni tanlang",
        group: 0,
        staff: false,
    },
    Board {
        slug: "recommendations",
        kind: TopicKind::Recommendation,
        name: "Tavsiyalar",
        desc: "Nima koʻrsam ekan? Roʻyxatlar va maslahatlar",
        group: 0,
        staff: false,
    },
    Board {
        slug: "manga",
        kind: TopicKind::Manga,
        name: "Manga",
        desc: "Boblar, tarjimalar va nashrlar",
        group: 0,
        staff: false,
    },
    Board {
        slug: "dubbing",
        kind: TopicKind::Dubbing,
        name: "Dublyaj",
        desc: "Oʻzbekcha ovozlar, fandublar va ovoz berishni oʻrganish",
        group: 1,
        staff: false,
    },
    Board {
        slug: "events",
        kind: TopicKind::Event,
        name: "Tadbirlar",
        desc: "Uchrashuvlar, kinokechalar va festivallar",
        group: 1,
        staff: false,
    },
    Board {
        slug: "creative",
        kind: TopicKind::Creative,
        name: "Ijod",
        desc: "Fan-art, AMV, kosplay va fanfiklar",
        group: 1,
        staff: false,
    },
    Board {
        slug: "offtop",
        kind: TopicKind::Offtop,
        name: "Erkin suhbat",
        desc: "Anime boʻlmasa ham — hamjamiyat ichida",
        group: 1,
        staff: false,
    },
    Board {
        slug: "news",
        kind: TopicKind::News,
        name: "Eʼlonlar",
        desc: "Kawaii yangiliklari va forum qoidalari",
        group: 2,
        staff: true,
    },
    Board {
        slug: "feedback",
        kind: TopicKind::Feedback,
        name: "Taklif va xatolar",
        desc: "Sayt haqida fikr; xato topsangiz — shu yerga",
        group: 2,
        staff: false,
    },
];

/// (URL qiymati, nomi) — ro'yxat tartibi (`app.js` joyida qayta tartiblaydi)
const SORTS: [(&str, &str); 3] = [("active", "Faol"), ("new", "Yangi"), ("unanswered", "Javobsiz")];

/// Forumning yuqori panellari: (URL qiymati, nomi)
const TABS: [(&str, &str); 3] = [("topics", "Mavzular"), ("arena", "Arena"), ("events", "Tadbirlar")];

#[derive(Deserialize, Default)]
pub struct ListQuery {
    board: Option<String>,
    tab: Option<String>,
    q: Option<String>,
}

fn board(slug: &str) -> &'static Board {
    BOARDS.iter().find(|b| b.slug == slug).unwrap_or(&BOARDS[0])
}

/// Bo'lim turi (bosh sahifadagi forum kartalari rangi va belgisi uchun)
pub fn kind_of(slug: &str) -> TopicKind {
    board(slug).kind
}

fn color(slug: &str) -> &'static str {
    topic_style(board(slug).kind).1
}

fn href(id: i64) -> String {
    format!("/forum/{id}")
}

/// Bo'lim belgisi: rangli nuqta va nomi
fn board_tag(slug: &str, link: bool) -> Markup {
    let b = board(slug);
    html! {
        @if link { a.fm-btag.(color(slug)) href={ "/forum?board=" (b.slug) } { i.fm-dot {} (b.name) } }
        @else { span.fm-btag.(color(slug)) { i.fm-dot {} (b.name) } }
    }
}

/// Shakl belgisi (oddiy muhokamada — yo'q)
fn format_tag(t: &Topic) -> Markup {
    html! {
        @match t.format {
            Format::Question { solved: true } => span.fm-ftag.is-solved { (icon("check", "i-3_5")) "Hal qilindi" },
            Format::Question { solved: false } => span.fm-ftag { "Savol" },
            Format::Poll => span.fm-ftag { @if t.board == "versus" { "Versus" } @else { "Soʻrovnoma" } },
            // "Eʼlonlar" bo'limida e'lon belgisi bo'lim nomini takrorlaydi
            Format::Announce if t.board != "news" => span.fm-ftag.is-staff { "Eʼlon" },
            Format::Announce => {},
            Format::Talk => {},
        }
        @if t.spoiler { span.fm-ftag { "Spoyler" } }
        @if t.locked { span.fm-ftag { (icon("lock", "i-3_5")) "Yopiq" } }
    }
}

// ── Forum: panellar (mavzular, arena, tadbirlar) ────────────────────────────

/// `/forum` (`?board=` — bo'lim, `?tab=` — panel, `?q=` — qidiruv). Panellar va bo'limlar `app.js` da joyida almashadi
/// (sahifa qayta yuklanmaydi, manzil yangilanadi); JS'siz — oddiy havolalar shu sahifani kerakli holatda ochadi.
pub async fn list(Query(q): Query<ListQuery>) -> Response {
    let tab = q.tab.as_deref().filter(|t| TABS.iter().any(|x| x.0 == *t)).unwrap_or("topics");
    shell(tab, q.board.as_deref(), q.q.as_deref().unwrap_or(""), None).await
}

/// Arena manzillari (`/forum/arena`, `/forum/arena/{slug}`) — forumning "Arena" paneli
pub async fn arena(slug: Option<&str>) -> Response {
    shell("arena", None, "", slug).await
}

async fn shell(tab: &str, board_slug: Option<&str>, text: &str, contest: Option<&str>) -> Response {
    let board = board_slug.and_then(|b| BOARDS.iter().find(|x| x.slug == b));
    let text: String = text.trim().chars().take(80).collect();
    let needle = text.to_lowercase();
    let counts = async {
        match crate::db::get() {
            Some(db) => forum::arena_counts(db).await,
            None => Default::default(),
        }
    };
    let (all, arena, votes) = tokio::join!(forum::list(300), super::arena::contests(), counts);
    let topics: Vec<&Topic> = all.iter().filter(|t| needle.is_empty() || t.subject.to_lowercase().contains(&needle) || t.body.to_lowercase().contains(&needle)).collect();
    if contest.is_some_and(|s| s != "hamjamiyat" && s != "arxiv" && !arena.iter().any(|c| c.slug == s)) {
        return layout::not_found();
    }
    let events = super::arena::events(&arena);
    let live = arena.iter().filter(|c| c.status() == super::arena::Status::Active).count();
    let upcoming = events.iter().filter(|e| e.to >= super::arena::today()).count();
    let counts = [topics.len(), live, upcoming];
    let (title, path) = match (tab, board, contest) {
        ("arena", _, Some("arxiv")) => ("Arxiv — Kawaii Awards gʻoliblari — Kawaii forum".to_string(), "/forum/arena/arxiv".to_string()),
        ("arena", _, Some("hamjamiyat")) => ("Hamjamiyat soʻrovnomalari — Arena — Kawaii forum".to_string(), "/forum/arena/hamjamiyat".to_string()),
        ("arena", _, Some(s)) => (format!("{} — Arena — Kawaii forum", arena.iter().find(|c| c.slug == s).map_or("", |c| c.title)), format!("/forum/arena/{s}")),
        ("arena", _, None) => ("Arena — Kawaii Awards va hamjamiyat ovozlari — Kawaii forum".to_string(), "/forum/arena".to_string()),
        ("events", _, _) => ("Tadbirlar — Kawaii forum".to_string(), "/forum?tab=events".to_string()),
        (_, Some(b), _) => (format!("{} — Kawaii forum", b.name), format!("/forum?board={}", b.slug)),
        _ => ("Forum — anime haqida savollar, bahslar va nazariyalar — Kawaii".to_string(), "/forum".to_string()),
    };
    let shown = |t: &Topic| board.is_none_or(|b| t.board == b.slug);
    layout::page(
        Meta {
            title: &title,
            description: "Anime va manga muhokamalari, versus bahslar, tavsiyalar, oʻzbekcha dublyaj, mavsum yakunlari va personajlar turnirlari.",
            path: &path,
            crumbs: vec![layout::Crumb::here("Forum")],
        },
        html! {
            header.fm-top {
                h1 { "Forum" }
                div.fm-top-act {
                    (search(&text))
                    a.btn-watch.fm-add href=(board.map_or("/forum/new".to_string(), |b| format!("/forum/new?board={}", b.slug))) aria-label="Yangi mavzu" { (icon("plus", "i-5")) span { "Yangi mavzu" } }
                }
            }
            nav.tabs.fm-tabs role="tablist" aria-label="Forum" data-tabs {
                i.tabs-ind aria-hidden="true" {}
                @for (i, (v, n)) in TABS.iter().enumerate() {
                    a.tab role="tab" id={ "t-" (v) } href={ "/forum?tab=" (v) } data-url=(if *v == "topics" { "/forum".to_string() } else if *v == "arena" { "/forum/arena".to_string() } else { format!("/forum?tab={v}") })
                        aria-controls={ "p-" (v) } aria-selected=(if tab == *v { "true" } else { "false" }) {
                        (n) @if counts[i] > 0 { small.mono { (counts[i]) } }
                    }
                }
            }
            section.fm-panel #p-topics role="tabpanel" aria-labelledby="t-topics" hidden[tab != "topics"] {
                div.fm-shell {
                    nav.fm-nav aria-label="Boʻlimlar" data-boards {
                        i.fm-nav-hl aria-hidden="true" {}
                        a.is-on[board.is_none()] href="/forum" data-board="" data-name="Barcha mavzular" data-desc="Hamma boʻlimlar, soʻnggi faollik boʻyicha" {
                            i.fm-dot {} span { "Barcha mavzular" } small.mono { (topics.len()) }
                        }
                        @for (gi, g) in GROUPS.iter().enumerate() {
                            p.fm-nav-g { (g) }
                            @for b in BOARDS.iter().filter(|b| b.group == gi) {
                                a.(color(b.slug)).is-on[board.is_some_and(|x| x.slug == b.slug)] href={ "/forum?board=" (b.slug) } data-board=(b.slug) data-name=(b.name) data-desc=(b.desc) {
                                    i.fm-dot {} span { (b.name) } small.mono { (topics.iter().filter(|t| t.board == b.slug).count()) }
                                }
                            }
                        }
                        a.fm-nav-rules href="/rules" { (icon("note", "i-4")) span { "Qoidalar" } }
                    }
                    div.fm-feed {
                        div.fm-feed-h {
                            div {
                                h2 data-board-name { (board.map_or("Barcha mavzular", |b| b.name)) }
                                p data-board-desc { (board.map_or("Hamma boʻlimlar, soʻnggi faollik boʻyicha", |b| b.desc)) }
                            }
                            div.seg role="group" aria-label="Tartib" data-sort {
                                @for (i, (v, n)) in SORTS.iter().enumerate() { button.seg-btn.is-on[i == 0] type="button" data-sort-by=(v) aria-pressed=(if i == 0 { "true" } else { "false" }) { (n) } }
                            }
                        }
                        @if !text.is_empty() {
                            p.fm-found { "«" (text) "» boʻyicha " b { (topics.len()) } " ta mavzu · " a href="/forum" { "Tozalash" } }
                        }
                        div.fm-list data-topics {
                            @for t in &topics { (row(t, !shown(t))) }
                        }
                        div.fm-none data-empty hidden[topics.iter().any(|t| shown(t))] {
                            (super::ui::empty_state("forum", "Bu yerda hozircha mavzu yoʻq", "Birinchi boʻlib siz oching"))
                        }
                    }
                }
            }
            section.fm-panel #p-arena role="tabpanel" aria-labelledby="t-arena" hidden[tab != "arena"] {
                (super::arena::panel(&arena, contest, &votes, &all.iter().filter(|t| matches!(t.format, Format::Poll)).take(20).collect::<Vec<_>>()))
            }
            section.fm-panel #p-events role="tabpanel" aria-labelledby="t-events" hidden[tab != "events"] {
                (super::arena::events_table(&events))
            }
        },
    )
}

fn search(text: &str) -> Markup {
    html! {
        form.fm-search action="/forum" method="get" role="search" {
            (icon("search", "i-4_5"))
            input type="search" name="q" value=(text) placeholder="Mavzu qidirish" maxlength="80" aria-label="Forumdan qidirish" enterkeyhint="search";
        }
    }
}

/// Mavzu qatori: sarlavha va shakli, ostida bo'lim · muallif · vaqt; o'ngda javoblar, ko'rishlar, oxirgi javob.
/// Anime sahifasidagi "Forum" bo'limi ham shuni ishlatadi.
pub fn row(t: &Topic, hide: bool) -> Markup {
    html! {
        a.fm-row.is-pin[t.pinned] href=(href(t.id)) hidden[hide] data-board=(t.board) data-pin=(u8::from(t.pinned))
            data-last=(t.last_at.timestamp()) data-new=(t.created_at.timestamp()) data-replies=(t.replies) {
            span.fm-row-main {
                span.fm-row-t { (t.subject) (format_tag(t)) }
                span.fm-row-m {
                    (board_tag(&t.board, false))
                    span { (t.author.display()) " · " time datetime=(t.created_at.to_rfc3339()) { (ago_dt(t.created_at)) } }
                    @if let Some((k, n)) = &t.about { span.fm-anime { (icon(ref_kind(k).1, "i-3_5")) (n) } }
                }
            }
            span.fm-row-c.mono aria-hidden="true" { (icon("comment", "i-3_5")) (compact(t.replies.max(0) as u64)) }
            span.fm-row-n.mono { b { (num(t.replies.max(0) as u64)) } small { "javob" } }
            span.fm-row-n.mono { b { (compact(t.views.max(0) as u64)) } small { "koʻrish" } }
            span.fm-row-last {
                @if let Some(a) = &t.last_author {
                    (avatar(None, a, "av-vp"))
                    span { b { (a) } time datetime=(t.last_at.to_rfc3339()) { (ago_dt(t.last_at)) } }
                } @else {
                    span.muted { "Javob kutmoqda" }
                }
            }
        }
    }
}

// ── Mavzu ───────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct TopicQuery {
    page: Option<i64>,
    /// Bildirishnomadan: shu post qaysi sahifada bo'lsa o'sha yerga
    post: Option<i64>,
}

pub async fn topic(Path(id): Path<String>, Query(q): Query<TopicQuery>) -> Response {
    let Ok(id) = id.parse::<i64>() else {
        return layout::not_found();
    };
    let db = crate::db::get();
    let page = q.page.unwrap_or(1).max(1);
    let (t, posts, total, poll) = match db {
        Some(db) => {
            let Some(t) = forum::topic_by_id(db, id).await else {
                return layout::not_found();
            };
            if let Some(pid) = q.post {
                let pos = forum::post_position(db, id, pid).await;
                return Redirect::to(&format!("/forum/{id}?page={}#p{pid}", (pos - 1) / forum::PAGE + 1)).into_response();
            }
            forum::count_view(db, id);
            let ((posts, total), poll) = tokio::join!(forum::posts(db, id, page), async {
                if t.format == Format::Poll { forum::poll(db, id).await } else { Vec::new() }
            });
            (t, posts, total, poll)
        }
        None => {
            let Some(t) = forum::sample_topic(id) else {
                return layout::not_found();
            };
            let posts = forum::sample_posts(&t);
            let poll = if t.format == Format::Poll { forum::sample_poll(&t) } else { Vec::new() };
            let total = posts.len() as i64;
            (t, posts, total, poll)
        }
    };
    if posts.is_empty() && page > 1 {
        return Redirect::to(&format!("/forum/{id}")).into_response();
    }
    let b = board(&t.board);
    let refs: Vec<Ref> = match (db, t.title_id) {
        (Some(db), _) => forum::refs(db, id).await,
        // Namuna: biriktirilgan anime — kawaii-api'dan
        (None, Some(aid)) => lookup("anime", aid).await.into_iter().collect(),
        (None, None) => Vec::new(),
    };
    let related: Vec<Topic> = forum::list(300).await.into_iter().filter(|x| x.board == t.board && x.id != t.id).take(4).collect();
    let path = format!("/forum/{id}");
    let mut people: Vec<&forum::Post> = Vec::new();
    for p in &posts {
        if !p.deleted && !people.iter().any(|x| x.author.id == p.author.id && x.author.username == p.author.username) {
            people.push(p);
        }
    }
    let pages = ((total - 1).max(0) / forum::PAGE) + 1;
    let first = (page - 1) * forum::PAGE;
    let question = matches!(t.format, Format::Question { .. });
    let writable = db.is_some();
    layout::page(
        Meta {
            title: &format!("{} — Kawaii forum", t.subject),
            description: &crate::social::excerpt(&plain(&t.body), 160),
            path: &path,
            crumbs: vec![
                layout::Crumb::link("Forum", "/forum"),
                layout::Crumb::link(b.name, format!("/forum?board={}", b.slug)),
                layout::Crumb::here(t.subject.clone()),
            ],
        },
        html! {
            header.fm-thead data-ftopic=(t.id) data-owner=(t.author.id) {
                div.fm-row-top { (board_tag(&t.board, true)) (format_tag(&t)) }
                h1 { (t.subject) }
                div.fm-thead-m {
                    span.mono { (num(t.replies.max(0) as u64)) " javob" }
                    span.mono { (num(t.views.max(0) as u64)) " koʻrish" }
                    span.mono { (people.len()) " ishtirokchi" }
                    @if let Some(s) = t.solved { a href={ "/forum/" (t.id) "?post=" (s) } { (icon("check", "i-4")) "Eng yaxshi javobga oʻtish" } }
                }
                div.fm-thead-act {
                    @if writable {
                        button.btn-ghost type="button" data-ffollow aria-pressed="false" title="Yangi javoblar bildirishnomada keladi" aria-label="Kuzatish" { (icon("bell", "i-4_5")) span { "Kuzatish" } }
                    }
                    button.btn-ghost type="button" data-share aria-label="Ulashish" { (icon("share", "i-4_5")) span { "Ulashish" } }
                    @if writable {
                        div.fm-mod data-fmod-box hidden {
                            button.btn-ghost type="button" data-fmod=(if t.pinned { "unpin" } else { "pin" }) { (if t.pinned { "Qadashni olish" } else { "Qadash" }) }
                            button.btn-ghost type="button" data-fmod=(if t.locked { "unlock" } else { "lock" }) { (icon("lock", "i-4")) (if t.locked { "Ochish" } else { "Yopish" }) }
                            button.btn-ghost.fm-danger type="button" data-fmod="delete" { "Oʻchirish" }
                        }
                    }
                }
            }
            div.fm-grid.fm-topic {
                div.fm-main {
                    @if !refs.is_empty() {
                        div.fm-refs aria-label="Mavzu nima haqida" {
                            @for r in &refs {
                                @let (label, ic) = ref_kind(&r.kind);
                                a.fm-ref.(format!("is-{}", r.kind)) href=(r.href) {
                                    span.fm-ref-img { @if let Some(u) = &r.image { img src=(u) alt="" loading="lazy" decoding="async"; } @else { (icon(ic, "i-5")) } }
                                    span.fm-ref-t { small { (label) } b { (r.name) } @if !r.sub.is_empty() { span { (r.sub) } } }
                                }
                            }
                        }
                    }
                    @if !poll.is_empty() {
                        @let total_votes: i32 = poll.iter().map(|o| o.votes).sum();
                        @let top = poll.iter().map(|o| o.votes).max().unwrap_or(0);
                        section.fm-poll aria-label="Soʻrovnoma" data-fpoll {
                            h2.fm-h { @if t.board == "versus" { "Sizningcha kim?" } @else { "Soʻrovnoma" } }
                            ul.fm-opts {
                                @for o in &poll {
                                    @let pc = o.votes as f32 / total_votes.max(1) as f32 * 100.0;
                                    li.is-lead[o.votes == top && top > 0] style={ "--w:" (format!("{pc:.1}")) "%" } {
                                        button type="button" data-fvote=(o.id) disabled[!writable || t.locked] aria-pressed="false" {
                                            span { (o.label) } span.mono { (format!("{pc:.0}%")) }
                                        }
                                    }
                                }
                            }
                            p.fm-note.mono { span data-poll-total { (num(total_votes.max(0) as u64)) } " ovoz" @if writable && !t.locked { " · tanlang — ovozni keyin oʻzgartirsa boʻladi" } }
                        }
                    }
                    ol.fm-posts data-fposts {
                        @for (i, p) in posts.iter().enumerate() { (post_item(&t, p, first + i as i64 + 1)) }
                    }
                    @if pages > 1 {
                        nav.fm-pages aria-label="Sahifalar" {
                            @for n in 1..=pages {
                                @if n == page { span.is-on aria-current="page" { (n) } }
                                @else { a href={ (path) "?page=" (n) } { (n) } }
                            }
                        }
                    }
                    // Postni tahrirlashda muharrir tugmalari shu nusxadan olinadi (`app.js` `[data-fedit]`)
                    template #rte-tools { (super::ui::full_tools()) }
                    @if !writable {
                        div.fm-closed { (icon("lock", "i-5")) span { "Namuna rejimi: baza ulanmagan — faqat oʻqish" } }
                    } @else if t.locked {
                        div.fm-closed { (icon("lock", "i-5")) span { "Mavzu yopiq — faqat oʻqish uchun" } }
                    } @else {
                        div.fm-reply #reply {
                            h2.fm-h { "Javobingiz" }
                            form.fm-reply-form data-fcompose action={ "/forum/" (t.id) "/posts" } {
                                input type="hidden" name="reply_to" value="";
                                div.fm-replying data-replying hidden {
                                    (icon("reply", "i-4")) span { "Javob: " b data-replying-name {} }
                                    button type="button" data-replying-x aria-label="Bekor qilish" { (icon("x", "i-4")) }
                                }
                                (super::ui::editor_full("body", "Fikringizni yozing", 10000, html! {
                                    button.btn-watch type="submit" { (icon("send", "i-4_5")) span { "Yuborish" } }
                                }))
                            }
                            div.fm-closed.fm-reply-login {
                                span { "Javob yozish uchun Kawaii ID bilan kiring" }
                                a.btn-watch href=(super::account::login_href(&path)) data-no-spa { (icon("user", "i-5")) span { "Kirish" } }
                            }
                        }
                    }
                }
                aside.fm-side {
                    div.side-card {
                        h2.side-h { "Mavzu haqida" }
                        dl.fm-facts {
                            div { dt { "Boʻlim" } dd { a href={ "/forum?board=" (b.slug) } { (b.name) } } }
                            div { dt { "Ochilgan" } dd { time datetime=(t.created_at.to_rfc3339()) { (ago_dt(t.created_at)) } } }
                            div { dt { "Soʻnggi javob" } dd { time datetime=(t.last_at.to_rfc3339()) { (ago_dt(t.last_at)) } } }
                        }
                        div.fm-people {
                            @for p in people.iter().take(10) {
                                span.fm-person {
                                    (id_avatar(p.author.avatar.as_deref(), p.author.frame.as_deref(), p.author.frame_wide, p.author.display(), "idav-cm"))
                                    span { b { (p.author.display()) } small.mono { "LVL " (p.author.level) } }
                                }
                            }
                        }
                    }
                    @if !related.is_empty() {
                        div.side-card {
                            h2.side-h { "Shu boʻlimda" }
                            div.fm-rel {
                                @for r in &related { a href=(href(r.id)) { span { (r.subject) } small.mono { (r.replies) " javob" } } }
                            }
                        }
                    }
                    @if question && writable {
                        p.fm-note { "Savol muallifi eng yaxshi javobni belgilaydi — keyingilar tezroq topadi." }
                    }
                }
            }
        },
    )
}

/// HTML'dan oddiy matn (tavsif va bildirishnoma uchun)
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => {
                tag = false;
                out.push(' ');
            }
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

/// Post: muallif kartasi, matn, amallar. Egasi/moderator tugmalari (`hidden`) — `app.js` holatdan keyin ochadi.
pub fn post_item(t: &Topic, p: &forum::Post, n: i64) -> Markup {
    let best = t.solved == Some(p.id);
    let who = p.author.display();
    html! {
        li.fm-post.is-op[p.is_op].is-best[best].is-del[p.deleted] id={ "p" (p.id) } data-post=(p.id) data-owner=(p.author.id) {
            div.fm-author {
                (id_avatar(p.author.avatar.as_deref(), p.author.frame.as_deref(), p.author.frame_wide, who, "idav-fr"))
                span.fm-author-t {
                    b { (who) }
                    small.mono { "LVL " (p.author.level) " · " (num(p.author_posts.max(0) as u64)) " xabar" }
                    @if p.author.id == t.author.id && p.author.username == t.author.username { span.fm-badge { "Muallif" } }
                }
            }
            div.fm-post-main {
                div.fm-post-head {
                    @if best { span.fm-ftag.is-solved { (icon("check", "i-3_5")) "Eng yaxshi javob" } }
                    time datetime=(p.created_at.to_rfc3339()) { (ago_dt(p.created_at)) }
                    @if p.edited { span.fm-edited { "tahrirlangan" } }
                    a.fm-num.mono href={ "#p" (p.id) } aria-label={ (n) "-xabarga havola" } { "#" (n) }
                }
                @if let Some(r) = p.reply_to { a.fm-replyto href={ "/forum/" (t.id) "?post=" (r) } { (icon("reply", "i-3_5")) "Xabarga javob" } }
                @if p.deleted {
                    p.fm-gone { "Xabar oʻchirilgan" }
                } @else {
                    div.fm-post-body.rich data-body { (crate::rich::render_full(&p.body)) }
                    div.fm-post-act {
                        button.cm-act type="button" data-flike=(p.id) aria-pressed="false" aria-label="Yoqdi" { (icon("like", "i-4")) span.mono { (p.likes) } }
                        @if !t.locked {
                            button.cm-act type="button" data-freply=(p.id) data-name=(who) { (icon("reply", "i-4")) "Javob" }
                            button.cm-act type="button" data-fquote=(p.id) data-name=(who) { (icon("quote", "i-4")) "Iqtibos" }
                        }
                        @if matches!(t.format, Format::Question { .. }) && !p.is_op {
                            button.cm-act.fm-solve type="button" data-fsolve=(p.id) hidden { (icon("check", "i-4")) (if best { "Belgini olish" } else { "Eng yaxshi javob" }) }
                        }
                        button.cm-act type="button" data-fedit=(p.id) hidden { "Tahrirlash" }
                        button.cm-act type="button" data-fdel=(p.id) hidden { "Oʻchirish" }
                        button.cm-act.fm-report type="button" data-freport=(p.id) title="Moderatorga xabar berish" { (icon("warning", "i-4")) span { "Shikoyat" } }
                    }
                }
            }
        }
    }
}

// ── Biriktirish: anime, manga, personaj, studiya, fandub (kawaii-api) ─────

/// (nomi, belgi)
pub fn ref_kind(k: &str) -> (&'static str, &'static str) {
    match k {
        "anime" => ("Anime", "tv"),
        "manga" => ("Manga", "book"),
        "character" => ("Personaj", "user"),
        "studio" => ("Studiya", "building"),
        "fandub" => ("Fandub", "t-dubbing"),
        _ => ("", "hash"),
    }
}

fn ref_placeholder(k: &str) -> &'static str {
    match k {
        "manga" => "Manga nomi",
        "character" => "Personaj ismi",
        "studio" => "Studiya nomi",
        "fandub" => "Fandub nomi",
        _ => "Anime nomi",
    }
}

fn small_url(i: Option<&api::Image>) -> Option<String> {
    i.and_then(|x| x.small()).map(|v| v.url.clone())
}

fn card_ref(kind: &str, c: &api::Card) -> Ref {
    let sub: Vec<String> = [c.format.as_deref().map(|f| crate::fmt::label("format", f)), c.year.map(|y| y.to_string())].into_iter().flatten().collect();
    Ref {
        kind: kind.to_string(),
        ref_id: c.id,
        name: c.title.clone(),
        sub: sub.join(" · "),
        image: if super::gate::sensitive_card(c) { None } else { small_url(c.poster.as_ref()) },
        href: if kind == "manga" { format!("/manga/{}", c.id) } else { super::layout::anime_href(c.id) },
    }
}

/// Bitta narsa kawaii-api'dan (nomi, rasmi, havolasi — serverda, brauzerga ishonilmaydi).
pub async fn lookup(kind: &str, id: i64) -> Option<Ref> {
    let a = api::get();
    let t = Duration::from_secs(4);
    let r = match kind {
        "anime" | "manga" => {
            let x = tokio::time::timeout(t, a.title(id)).await.ok()?.ok()?;
            if x.kind != kind {
                return None;
            }
            let adult = !super::gate::reasons(&x).is_empty();
            Ref {
                kind: kind.to_string(),
                ref_id: x.id,
                sub: [x.format.as_deref().map(|f| crate::fmt::label("format", f)), x.year.map(|y| y.to_string())].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                image: if adult { None } else { small_url(x.images.poster.as_ref()) },
                href: if kind == "manga" { format!("/manga/{}", x.id) } else { super::layout::anime_href(x.id) },
                name: x.title,
            }
        }
        "character" => {
            let x = tokio::time::timeout(t, a.character(id)).await.ok()?.ok()?;
            Ref { kind: kind.into(), ref_id: x.id, sub: x.name_native.clone().unwrap_or_default(), image: small_url(x.image.as_ref()), href: super::people::character_href(x.id), name: x.name }
        }
        "studio" => {
            let x = tokio::time::timeout(t, a.studio(id)).await.ok()?.ok()?;
            Ref { kind: kind.into(), ref_id: x.id, sub: "Studiya".into(), image: small_url(x.logo.as_ref()), href: super::studio::href(x.id), name: x.name }
        }
        "fandub" => {
            let x = tokio::time::timeout(t, a.fandub_info(&id.to_string())).await.ok()?.ok()?;
            Ref { kind: kind.into(), ref_id: x.id, sub: "Fandub".into(), image: small_url(x.logo.as_ref()), href: super::fandub::href(&x.slug, x.id), name: x.name }
        }
        _ => return None,
    };
    Some(r)
}

#[derive(Deserialize)]
pub struct PickQuery {
    k: String,
    q: Option<String>,
}

/// `GET /forum/pick?k=anime|manga|character|studio|fandub&q=` — yangi mavzuda tanlash uchun qidiruv (8 tagacha)
pub async fn pick(Query(p): Query<PickQuery>) -> Response {
    let q: String = p.q.unwrap_or_default().trim().chars().take(60).collect();
    if q.chars().count() < 2 {
        return Json(json!({ "data": [] })).into_response();
    }
    let a = api::get();
    let enc: String = form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let list: Vec<Ref> = match p.k.as_str() {
        "anime" => a.quick_search(&q).await.titles.data.iter().take(8).map(|c| card_ref("anime", c)).collect(),
        "manga" => a.titles(&format!("kind=manga&limit=8&q={enc}")).await.map(|l| l.data.iter().map(|c| card_ref("manga", c)).collect()).unwrap_or_default(),
        "character" => a.search_people(&q).await.characters.iter().take(8).map(|c| Ref {
            kind: "character".into(),
            ref_id: c.id,
            name: c.name.clone(),
            sub: c.name_native.clone().unwrap_or_default(),
            image: small_url(c.image.as_ref()),
            href: super::people::character_href(c.id),
        }).collect(),
        "studio" => a.studios(&q, "titles", "studio", 1, 8).await.map(|l| l.data.iter().map(|x| Ref {
            kind: "studio".into(),
            ref_id: x.id,
            name: x.name.clone(),
            sub: format!("{} anime", x.titles),
            image: small_url(x.logo.as_ref()),
            href: super::studio::href(x.id),
        }).collect()).unwrap_or_default(),
        "fandub" => a.quick_search(&q).await.fandubs.data.iter().take(8).map(|x| Ref {
            kind: "fandub".into(),
            ref_id: x.id,
            name: x.name.clone(),
            sub: format!("{} anime", x.titles),
            image: small_url(x.logo.as_ref()),
            href: super::fandub::href(&x.slug, x.id),
        }).collect(),
        _ => Vec::new(),
    };
    Json(json!({ "data": list })).into_response()
}

/// "Nima haqida" tanlovi: yashirin `refs`, tanlanganlar chiplari, tur va qidiruv (`app.js` `[data-picker]`).
/// Yangi mavzu va fandub posti formasi ishlatadi (o'rab turgan element `data-picker` bo'lishi kerak).
pub fn picker(prefill: &[Ref]) -> Markup {
    html! {
        input type="hidden" name="refs" value=(prefill.iter().map(|r| format!("{}:{}", r.kind, r.ref_id)).collect::<Vec<_>>().join(","));
        div.fm-chips data-picked { @for r in prefill { (chip(r)) } }
        div.fm-picker {
            div.seg.fm-pick-kinds role="group" aria-label="Turi" {
                @for (i, k) in forum::REF_KINDS.iter().enumerate() {
                    @let (label, ic) = ref_kind(k);
                    button.seg-btn.is-on[i == 0] type="button" data-kind=(k) data-ph=(ref_placeholder(k)) aria-pressed=(if i == 0 { "true" } else { "false" }) { (icon(ic, "i-4")) span { (label) } }
                }
            }
            div.fm-search.fm-pick-q {
                (icon("search", "i-4_5"))
                input type="search" data-pick-q placeholder=(ref_placeholder("anime")) autocomplete="off" maxlength="60" aria-label="Qidirish" aria-controls="fm-pick-list" aria-expanded="false";
            }
            div.fm-pick-list #fm-pick-list data-pick-list role="listbox" hidden {}
        }
    }
}

/// Tanlangan narsa (yangi mavzu formasida; `app.js` ham shu shaklda yasaydi)
fn chip(r: &Ref) -> Markup {
    let (label, ic) = ref_kind(&r.kind);
    html! {
        span.fm-chip data-ref={ (r.kind) ":" (r.ref_id) } {
            span.fm-chip-img { @if let Some(u) = &r.image { img src=(u) alt="" loading="lazy"; } @else { (icon(ic, "i-4")) } }
            span.fm-chip-t { b { (r.name) } small { (label) } }
            button type="button" data-unpick aria-label={ (r.name) " — olib tashlash" } { (icon("x", "i-4")) }
        }
    }
}

// ── Yangi mavzu ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct NewQuery {
    board: Option<String>,
    anime: Option<i64>,
    /// Oldindan tanlangan shakl (`?format=poll` — Arenadagi "So'rovnoma ochish")
    format: Option<String>,
}

pub async fn new(Query(q): Query<NewQuery>, headers: HeaderMap) -> Response {
    let staff = matches!(auth::auth(&headers), Auth::In(s) if s.claims.adm);
    let cur = q.board.as_deref().and_then(|b| BOARDS.iter().find(|x| x.slug == b && (!x.staff || staff))).map_or("discussion", |b| b.slug);
    let prefill: Vec<Ref> = match q.anime {
        Some(id) => lookup("anime", id).await.into_iter().collect(),
        None => Vec::new(),
    };
    let shapes: [(&str, &str, &str); 3] = [
        ("talk", "Muhokama", "Fikr almashish, taassurot, roʻyxat"),
        ("question", "Savol", "Javob kutasiz — topilsa «hal qilindi» deb belgilaysiz"),
        ("poll", "Soʻrovnoma", "2–6 variant, har kim bir marta ovoz beradi"),
    ];
    let writable = crate::db::get().is_some();
    // Muallif satri (mavzu sahifasidagidek): kirgan bo'lsa — o'zi, aks holda namuna
    let me = match auth::auth(&headers) {
        Auth::In(s) => Some(s.claims),
        _ => None,
    };
    let who = me.as_ref().map_or("Siz".to_string(), |c| if c.name.is_empty() { c.usr.clone() } else { c.name.clone() });
    let cur_board = board(cur);
    // Blok menyusi: (buyruq, belgi, nomi, izoh)
    let blocks: [(&str, &str, &str, &str); 10] = [
        ("p", "align-left", "Matn", "Oddiy paragraf"),
        ("h2", "heading", "Sarlavha", "Boʻlim nomi"),
        ("h3", "heading", "Kichik sarlavha", "Boʻlim ichida"),
        ("image", "image", "Rasm", "Havola orqali, oʻlchamini tanlaysiz"),
        ("youtube", "youtube", "YouTube video", "Treyler, AMV, klip — pleyer boʻlib"),
        ("card", "external", "Havola kartasi", "Telegram, Instagram, MAL va boshqa saytlar"),
        ("quote", "quote", "Iqtibos", "Kimningdir soʻzlari"),
        ("ul", "list", "Roʻyxat", "Belgili"),
        ("ol", "list-ol", "Raqamli roʻyxat", "1, 2, 3…"),
        ("hr", "minus", "Ajratuvchi", "Boʻlimlar orasida"),
    ];
    layout::page(
        Meta {
            title: "Yangi mavzu — Kawaii forum",
            description: "Forumda yangi mavzu ochish: boʻlim, shakl, sarlavha va matn.",
            path: "/forum/new",
            crumbs: vec![layout::Crumb::link("Forum", "/forum"), layout::Crumb::here("Yangi mavzu")],
        },
        html! {
            form.fw data-fnew action="/forum/new" {
                // Yuqori panel: orqaga, holat, e'lon qilish
                div.fw-top {
                    a.fw-back href="/forum" { (icon("chevron-left", "i-4")) "Forum" }
                    span.fw-state { "Yangi mavzu · " span data-fw-count { "0" } " belgi" }
                    div.fw-top-r {
                        @if writable {
                            button.btn-watch.fm-new-go type="submit" { (icon("send", "i-5")) span { "Eʼlon qilish" } }
                            a.btn-watch.fm-new-login href=(super::account::login_href("/forum/new")) data-no-spa { (icon("user", "i-5")) span { "Kirish va eʼlon qilish" } }
                        } @else {
                            span.fm-note { "Namuna rejimi: baza ulanmagan" }
                        }
                    }
                }
                div.fw-grid {
                    // Varaq: mavzu sahifasida qanday ko'rinsa, shunday yoziladi
                    article.fw-doc {
                        div.fm-row-top.fw-tags {
                            span class={ "fm-btag " (color(cur)) } data-fw-btag { i.fm-dot {} span { (cur_board.name) } }
                            span.fm-ftag data-fw-ftag hidden {}
                        }
                        textarea.fw-title #fm-title name="subject" rows="1" minlength="5" maxlength="120" required placeholder="Sarlavha" aria-label="Sarlavha" {}
                        p.fw-tip { "Mavzuning oʻzini ayting — «Yordam», «Savol bor» kabi sarlavhalar yopiladi" }
                        div.fw-who {
                            (id_avatar(me.as_ref().and_then(|c| c.avatar.as_deref()), me.as_ref().map(|c| c.frm.as_str()).filter(|f| !f.is_empty()), false, &who, "idav-fr"))
                            span { b { (who) } small { "hozir · muallif" } }
                        }
                        div.fw-refs data-picker {
                            (picker(&prefill))
                        }
                        button.fw-addref type="button" data-fw-refs { (icon("plus", "i-4")) "Anime, personaj yoki fandubni biriktirish" }
                        // So'rovnoma (shakli "So'rovnoma" bo'lsa) — mavzudagidek, variantlar shu yerda yoziladi
                        section.fw-poll {
                            h2.fm-h { "Soʻrovnoma" }
                            ol.fw-opts {
                                @for i in 1..=6 {
                                    li { span.mono { (i) } input type="text" name={ "option" (i) } maxlength="80" placeholder={ @if i <= 2 { (i) "-variant" } @else { (i) "-variant · ixtiyoriy" } } aria-label={ (i) "-variant" }; }
                                }
                            }
                            p.fw-tip { "Kamida 2 ta. Versus boʻlimida «A yoki B — …» sarlavhasidan ovoz berish oʻzi yasaladi." }
                        }
                        div.rte.rte-full.fw-body.is-empty data-rich data-full data-max="10000" data-fw {
                            div.rte-area.rich contenteditable="true" role="textbox" aria-multiline="true" aria-label="Mavzu matni" spellcheck="true"
                                data-placeholder="Yozishni boshlang… Rasm, video, havola yoki sarlavha — chapdagi «+» yoki «/» bilan" {}
                            input type="hidden" name="body";
                            button.fw-plus type="button" data-fw-plus hidden aria-label="Blok qoʻshish" title="Blok qoʻshish" { (icon("plus", "i-4")) }
                            div.fw-menu role="menu" data-fw-menu hidden {
                                p { "Blok qoʻshish" }
                                @for (cmd, ic, name, d) in blocks {
                                    button type="button" role="menuitem" data-blk=(cmd) { span.fw-menu-ic { (icon(ic, "i-4")) } span { b { (name) } small { (d) } } }
                                }
                            }
                            // Belgilangan matn ustida — uslublar
                            div.fw-bubble role="toolbar" aria-label="Matn uslubi" data-fw-bubble hidden {
                                @for (cmd, ic, t) in [("bold", "bold", "Qalin"), ("italic", "italic", "Kursiv"), ("underline", "underline", "Tagiga chizilgan"), ("strike", "strike", "Oʻchirilgan"), ("spoiler", "t-spoiler", "Spoyler"), ("link", "link", "Havola")] {
                                    button.rte-btn type="button" data-cmd=(cmd) title=(t) aria-label=(t) tabindex="-1" { (icon(ic, "")) }
                                }
                                i {}
                                @for (cmd, ic, t) in [("h2", "heading", "Sarlavha"), ("quote", "quote", "Iqtibos"), ("al-l", "align-left", "Chapga"), ("al-c", "align-center", "Oʻrtaga"), ("al-r", "align-right", "Oʻngga")] {
                                    button.rte-btn type="button" data-cmd=(cmd) title=(t) aria-label=(t) tabindex="-1" { (icon(ic, "")) }
                                }
                            }
                            // Rasm / video / karta tanlanganda — o'lcham, joyi, o'chirish
                            div.fw-mtool role="toolbar" aria-label="Blok" data-fw-mtool hidden {
                                span.fw-sizes {
                                    button type="button" data-m="s" title="Kichik" { "S" }
                                    button type="button" data-m="m" title="Oʻrta" { "M" }
                                    button type="button" data-m="l" title="Toʻliq kenglik" { "L" }
                                    i {}
                                }
                                button type="button" data-m="up" title="Yuqoriga" aria-label="Yuqoriga" { (icon("chevron-up", "i-4")) }
                                button type="button" data-m="down" title="Pastga" aria-label="Pastga" { (icon("chevron-down", "i-4")) }
                                button type="button" data-m="del" title="Oʻchirish" aria-label="Oʻchirish" { (icon("trash", "i-4")) }
                            }
                        }
                        // Manbalar: mavzu oxirida ro'yxat bo'lib chiqadi
                        section.fw-src data-fw-src {
                            div.fw-src-h { h2.fm-h { "Manbalar" } small { "ixtiyoriy · maʼlumot qayerdan olingan" } }
                            ol.fw-src-l data-fw-src-l {}
                            button.fw-addref type="button" data-fw-src-add { (icon("plus", "i-4")) "Manba qoʻshish" }
                        }
                    }
                    aside.fw-side {
                        div.fw-card {
                            h3 { "Boʻlim" }
                            div.fw-boards {
                                @for b in BOARDS.iter().filter(|b| !b.staff || staff) {
                                    label.fw-opt.(color(b.slug)) title=(b.desc) {
                                        input type="radio" name="board" value=(b.slug) checked[b.slug == cur] data-name=(b.name);
                                        i.fm-dot {} span { (b.name) }
                                    }
                                }
                            }
                        }
                        div.fw-card {
                            h3 { "Shakli" }
                            div.fw-shapes {
                                @for (i, (v, n, d)) in shapes.iter().enumerate() {
                                    label.fw-shape {
                                        input type="radio" name="format" value=(v) checked[q.format.as_deref().map_or(i == 0, |f| f == *v)] data-name=(n);
                                        span { b { (n) } small { (d) } }
                                    }
                                }
                                @if staff {
                                    label.fw-shape {
                                        input type="radio" name="format" value="announce" data-name="Eʼlon";
                                        span { b { "Eʼlon" } small { "Maʼmuriyat nomidan" } }
                                    }
                                }
                            }
                        }
                        div.fw-card {
                            label.fm-check { input type="checkbox" name="spoiler" value="1"; span { b { "Spoyler bor" } small { "Roʻyxatlarda belgi bilan koʻrinadi" } } }
                        }
                        div.fw-card.fw-keys {
                            h3 { "Tezkor" }
                            ul {
                                li { kbd { "/" } "blok qoʻshish" }
                                li { kbd { "Ctrl B" } "qalin" }
                                li { kbd { "Ctrl Enter" } "eʼlon qilish" }
                                li { "YouTube havolasini joylashtiring — video boʻladi" }
                            }
                        }
                    }
                }
            }
        },
    )
}

// ── Yozish (`app.js`, `X-Kawaii: 1`; tekshiruv — `me::writer`) ───────────────

fn forum_err(e: forum::Error) -> Response {
    match e {
        forum::Error::NotFound => err(StatusCode::NOT_FOUND, "Topilmadi"),
        forum::Error::Locked => err(StatusCode::FORBIDDEN, "Mavzu yopiq"),
        forum::Error::Forbidden => err(StatusCode::FORBIDDEN, "Ruxsat yoʻq"),
        forum::Error::Bad(m) => err(StatusCode::BAD_REQUEST, m),
        forum::Error::Db(e) => {
            tracing::error!("forum: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

macro_rules! writer {
    ($h:expr) => {
        match super::me::writer(&$h).await {
            Ok(x) => x,
            Err(r) => return r,
        }
    };
}

#[derive(Deserialize)]
pub struct NewForm {
    board: String,
    format: String,
    subject: String,
    /// "tur:id,tur:id" (masalan `anime:973,character:7241`) — server qaytadan tekshiradi
    refs: Option<String>,
    body: String,
    spoiler: Option<String>,
    option1: Option<String>,
    option2: Option<String>,
    option3: Option<String>,
    option4: Option<String>,
    option5: Option<String>,
    option6: Option<String>,
}

/// `POST /forum/new` → `{ "url": "/forum/123" }`
pub async fn create(headers: HeaderMap, Form(f): Form<NewForm>) -> Response {
    let (s, pool) = writer!(headers);
    let Some(b) = BOARDS.iter().find(|b| b.slug == f.board) else {
        return err(StatusCode::BAD_REQUEST, "Boʻlimni tanlang");
    };
    if b.staff && !s.claims.adm {
        return err(StatusCode::FORBIDDEN, "Bu boʻlimda faqat maʼmuriyat mavzu ochadi");
    }
    let Some(mut format) = Format::parse(&f.format) else {
        return err(StatusCode::BAD_REQUEST, "Shaklni tanlang");
    };
    if format == Format::Announce && !s.claims.adm {
        return err(StatusCode::FORBIDDEN, "Eʼlonni faqat maʼmuriyat yozadi");
    }
    let subject = f.subject.split_whitespace().collect::<Vec<_>>().join(" ");
    if !(5..=120).contains(&subject.chars().count()) {
        return err(StatusCode::BAD_REQUEST, "Sarlavha 5–120 belgi boʻlsin");
    }
    let body = match clean(&f.body, 10000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let mut options: Vec<String> = [f.option1, f.option2, f.option3, f.option4, f.option5, f.option6]
        .into_iter()
        .flatten()
        .map(|o| o.trim().to_string())
        .filter(|o| !o.is_empty())
        .collect();
    if options.iter().any(|o| o.chars().count() > 80) {
        return err(StatusCode::BAD_REQUEST, "Variant 80 belgidan oshmasin");
    }
    if b.slug == "versus" && format == Format::Talk {
        if let Some((a, z)) = forum::versus_sides(&subject) {
            format = Format::Poll;
            options = vec![a, z];
        }
    }
    if format == Format::Poll {
        if !(2..=6).contains(&options.len()) {
            return err(StatusCode::BAD_REQUEST, "Soʻrovnomada 2–6 variant boʻlsin");
        }
    } else {
        options.clear();
    }
    let mut wanted: Vec<(&str, i64)> = Vec::new();
    for part in f.refs.as_deref().unwrap_or("").split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let Some((k, id)) = part.split_once(':').and_then(|(k, id)| Some((forum::REF_KINDS.iter().find(|x| **x == k)?, id.parse::<i64>().ok()?))) else {
            return err(StatusCode::BAD_REQUEST, "Biriktirilgan narsa notoʻgʻri");
        };
        if !wanted.contains(&(k, id)) {
            wanted.push((k, id));
        }
    }
    if wanted.len() > forum::MAX_REFS {
        return err(StatusCode::BAD_REQUEST, "Koʻpi bilan 5 ta biriktiring");
    }
    let refs: Vec<Option<Ref>> = futures::future::join_all(wanted.iter().map(|(k, id)| lookup(k, *id))).await;
    if refs.iter().any(Option::is_none) {
        return err(StatusCode::BAD_REQUEST, "Biriktirilgan narsa topilmadi — qayta tanlang");
    }
    let refs: Vec<Ref> = refs.into_iter().flatten().collect();
    if forum::too_fast(pool, s.claims.sub, true).await {
        return err(StatusCode::TOO_MANY_REQUESTS, "Juda tez — bir necha daqiqadan keyin urinib koʻring");
    }
    let n = forum::NewTopic { board: b.slug, format, subject: &subject, refs, body: &body, spoiler: f.spoiler.is_some(), options };
    match forum::create(pool, s.claims.sub, n).await {
        Ok(id) => Json(json!({ "url": href(id) })).into_response(),
        Err(e) => forum_err(e),
    }
}

#[derive(Deserialize)]
pub struct ReplyForm {
    body: String,
    reply_to: Option<String>,
}

/// `POST /forum/{id}/posts` → yangi post (HTML bo'lak)
pub async fn reply(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<ReplyForm>) -> Response {
    let (s, pool) = writer!(headers);
    let body = match clean(&f.body, 10000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    if forum::too_fast(pool, s.claims.sub, false).await {
        return err(StatusCode::TOO_MANY_REQUESTS, "Juda tez — biroz kuting");
    }
    let reply_to = f.reply_to.as_deref().and_then(|r| r.parse().ok());
    let pid = match forum::reply(pool, s.claims.sub, id, reply_to, &body).await {
        Ok(p) => p,
        Err(e) => return forum_err(e),
    };
    let (Some(t), Some(p)) = (forum::topic_by_id(pool, id).await, forum::post_by_id(pool, pid).await) else {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi");
    };
    let n = forum::post_position(pool, id, pid).await;
    html_part(post_item(&t, &p, n))
}

#[derive(Deserialize)]
pub struct OnForm {
    on: Option<String>,
}

/// `POST /forum/posts/{id}/like`
pub async fn like(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<OnForm>) -> Response {
    let (s, pool) = writer!(headers);
    match forum::like(pool, s.claims.sub, id, f.on.as_deref() == Some("1")).await {
        Ok((on, n)) => Json(json!({ "on": on, "count": n })).into_response(),
        Err(e) => forum_err(e.into()),
    }
}

#[derive(Deserialize)]
pub struct BodyForm {
    body: String,
}

/// `POST /forum/posts/{id}/edit` → yangi matn (HTML)
pub async fn edit(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<BodyForm>) -> Response {
    let (s, pool) = writer!(headers);
    let body = match clean(&f.body, 10000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    match forum::edit_post(pool, s.claims.sub, id, &body).await {
        Ok(()) => html_part(crate::rich::render_full(&body)),
        Err(e) => forum_err(e),
    }
}

/// `DELETE /forum/posts/{id}` (o'ziniki yoki moderator) → `{ "topic": id }`
pub async fn delete(headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let (s, pool) = writer!(headers);
    match forum::delete_post(pool, s.claims.sub, id, s.claims.adm).await {
        Ok(t) => Json(json!({ "ok": true, "topic": t })).into_response(),
        Err(e) => forum_err(e),
    }
}

#[derive(Deserialize)]
pub struct PostForm {
    post: i64,
}

/// `POST /forum/{id}/solve` — eng yaxshi javob
pub async fn solve(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<PostForm>) -> Response {
    let (s, pool) = writer!(headers);
    match forum::solve(pool, s.claims.sub, id, f.post, s.claims.adm).await {
        Ok(v) => Json(json!({ "solved": v })).into_response(),
        Err(e) => forum_err(e),
    }
}

#[derive(Deserialize)]
pub struct VoteForm {
    option: i64,
}

/// `POST /forum/{id}/vote` — so'rovnoma → variantlar ovozlari
pub async fn vote(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<VoteForm>) -> Response {
    let (s, pool) = writer!(headers);
    match forum::vote(pool, s.claims.sub, id, f.option).await {
        Ok(c) => Json(json!({ "counts": c, "mine": f.option })).into_response(),
        Err(e) => forum_err(e),
    }
}

/// `POST /forum/{id}/follow`
pub async fn follow(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<OnForm>) -> Response {
    let (s, pool) = writer!(headers);
    let on = f.on.as_deref() == Some("1");
    match forum::follow(pool, s.claims.sub, id, on).await {
        Ok(()) => Json(json!({ "on": on })).into_response(),
        Err(e) => forum_err(e.into()),
    }
}

#[derive(Deserialize)]
pub struct ReportForm {
    reason: String,
}

/// `POST /forum/posts/{id}/report`
pub async fn report(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<ReportForm>) -> Response {
    let (s, pool) = writer!(headers);
    match forum::report(pool, s.claims.sub, id, &f.reason).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => forum_err(e),
    }
}

#[derive(Deserialize)]
pub struct ModForm {
    action: String,
}

/// `POST /forum/{id}/mod` — qadash, yopish, o'chirish (moderator)
pub async fn moderate(headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<ModForm>) -> Response {
    let (s, pool) = writer!(headers);
    if !s.claims.adm {
        return err(StatusCode::FORBIDDEN, "Ruxsat yoʻq");
    }
    match forum::moderate(pool, id, &f.action).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => forum_err(e),
    }
}

/// `GET /forum/{id}/state` — shaxsiy holat: yoqtirilganlar, ovoz, kuzatish, kim kirgan
pub async fn state(headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let (Auth::In(s), Some(db)) = (auth::auth(&headers), crate::db::get()) else {
        return Json(json!({ "me": null })).into_response();
    };
    let (liked, vote, follow) = forum::state(db, s.claims.sub, id).await;
    Json(json!({ "me": { "id": s.claims.sub, "adm": s.claims.adm }, "liked": liked, "vote": vote, "follow": follow })).into_response()
}

/// `GET /forum/reports` — ochiq shikoyatlar (moderator)
pub async fn reports(headers: HeaderMap) -> Response {
    let (Auth::In(s), Some(db)) = (auth::auth(&headers), crate::db::get()) else {
        return layout::not_found();
    };
    if !s.claims.adm {
        return layout::not_found();
    }
    let list = forum::reports(db).await;
    let reason = |r: &str| forum::REASONS.iter().find(|x| x.0 == r).map_or("Boshqa", |x| x.1);
    let mut res = layout::page(
        Meta { title: "Shikoyatlar — Kawaii forum", description: "", path: "/forum/reports", crumbs: vec![layout::Crumb::link("Forum", "/forum"), layout::Crumb::here("Shikoyatlar")] },
        html! {
            header.fm-bhead {
                div.fm-bhead-t { h1 { "Shikoyatlar" } p.fm-lead { "Koʻrib chiqilmaganlar — eng koʻp shikoyat qilinganlari oldin" } }
            }
            @if list.is_empty() {
                (super::ui::empty_state("check", "Ochiq shikoyat yoʻq", "Hammasi koʻrib chiqilgan"))
            } @else {
                div.fm-reports {
                    @for r in &list {
                        div.fm-report-i data-report=(r.post_id) {
                            div.fm-report-h {
                                span.fm-ftag { (reason(&r.reason)) }
                                span.mono { (r.count) " ta shikoyat" }
                                time datetime=(r.created_at.to_rfc3339()) { (ago_dt(r.created_at)) }
                            }
                            a href={ "/forum/" (r.topic_id) "?post=" (r.post_id) } { b { (r.subject) } }
                            p { b { (r.author) ": " } (PreEscaped(&r.excerpt)) }
                            div.fm-report-act {
                                button.btn-ghost type="button" data-fresolve=(r.post_id) { (icon("check", "i-4")) "Qoidabuzarlik yoʻq" }
                                button.btn-ghost.fm-danger type="button" data-fdel=(r.post_id) data-fdel-mod { "Xabarni oʻchirish" }
                            }
                        }
                    }
                }
            }
        },
    );
    res.headers_mut().insert(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("no-store"));
    res
}

/// `POST /forum/posts/{id}/resolve` — shikoyatlar yopiladi (moderator)
pub async fn resolve(headers: HeaderMap, Path(id): Path<i64>) -> Response {
    let (s, pool) = writer!(headers);
    if !s.claims.adm {
        return err(StatusCode::FORBIDDEN, "Ruxsat yoʻq");
    }
    match forum::resolve_reports(pool, id).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => forum_err(e.into()),
    }
}

// ── Arena ovozlari ──────────────────────────────────────────────────────────

/// Ovoz berish uchun akkaunt kamida 7 kunlik (Kawaii ID ochiq profilidagi `created_at`). Natija xotirada.
async fn old_enough(username: &str, id: uuid::Uuid) -> Option<bool> {
    static SEEN: std::sync::Mutex<Option<std::collections::HashMap<uuid::Uuid, bool>>> = std::sync::Mutex::new(None);
    if let Some(v) = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&id).copied()).filter(|v| *v) {
        return Some(v);
    }
    let p = crate::auth::public_profile(username).await?;
    let at = p.get("created_at").and_then(|v| v.as_str()).and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())?;
    let ok = chrono::Utc::now().signed_duration_since(at.with_timezone(&chrono::Utc)) >= chrono::Duration::days(7);
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(id, ok);
    Some(ok)
}

#[derive(Deserialize)]
pub struct ArenaForm {
    contest: String,
    slot: String,
    choice: String,
}

/// `POST /forum/arena/vote` → `{ "counts": { nomzod: ovozlar } }`
pub async fn arena_vote(headers: HeaderMap, Form(f): Form<ArenaForm>) -> Response {
    let (s, pool) = writer!(headers);
    let all = super::arena::contests().await;
    if !super::arena::can_vote(&all, &f.contest, &f.slot, &f.choice) {
        return err(StatusCode::BAD_REQUEST, "Bu ovoz berish yopiq");
    }
    match old_enough(&s.claims.usr, s.claims.sub).await {
        Some(true) => {}
        Some(false) => return err(StatusCode::FORBIDDEN, "Ovoz berish uchun akkaunt kamida 7 kunlik boʻlishi kerak"),
        None => return err(StatusCode::SERVICE_UNAVAILABLE, "Akkauntni tekshirib boʻlmadi — keyinroq urinib koʻring"),
    }
    match forum::arena_vote(pool, s.claims.sub, &f.contest, &f.slot, &f.choice).await {
        Ok(c) => Json(json!({ "counts": c })).into_response(),
        Err(e) => forum_err(e.into()),
    }
}

/// `GET /forum/arena/state` → `{ "votes": [[tadbir, kalit, tanlov]] }`
pub async fn arena_state(headers: HeaderMap) -> Response {
    let (Auth::In(s), Some(db)) = (auth::auth(&headers), crate::db::get()) else {
        return Json(json!({ "me": null, "votes": [] })).into_response();
    };
    Json(json!({ "me": { "id": s.claims.sub }, "votes": forum::arena_mine(db, s.claims.sub).await })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sample_board_exists() {
        for t in forum::sample_topics() {
            assert_eq!(board(&t.board).slug, t.board, "{}", t.id);
        }
    }

    #[test]
    fn plain_text_from_html() {
        assert_eq!(plain("<b>Salom</b> &amp; xayr").trim(), "Salom  & xayr");
    }
}
