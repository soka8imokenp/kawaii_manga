//! Yangiliklar.
//! - Ro'yxat (`/news`, `?category=`, `?q=`): toifalar — tablar, har biri o'z paneli (`app.js` `[data-tabs]`: panel joyida
//!   almashadi, belgi suriladi). Ochiq panel sahifa bilan keladi, qolganlari birinchi ochilganda (`X-News-Panel: 1` —
//!   panel bo'lagi). Panel: bosh xabar (katta rasm + sarlavha, ostida yana 3 tasi), keyin sanalar bo'yicha guruhlangan
//!   lenta (Bugun, Kecha, Shu hafta…). Lenta cheksiz (`X-Fragment: 1` — keyingi sahifa bo'lagi, `[data-infinite]`).
//!   Yonda — ko'p o'qilganlar.
//! - Maqola (`/news/{id}`): o'qish chizig'i, sarlavha, kirish, ma'lumot qatori, rasm, matn, ulashish, oldingi/keyingi,
//!   izohlar (anime izohlari bilan umumiy: layk, javob, o'chirish — `social::Subject::News`); yonda ko'p o'qilganlar.
//!
//! Ma'lumot hozircha namunaviy (`data::news`) — kawaii-api'da yangiliklar hali yo'q.

use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use maud::{Markup, html};
use serde::Deserialize;

use super::anime::{comment_at, compact, discussion, live_fragment};
use super::icons::icon;
use super::layout::{self, Meta};
use super::me::{clean, err, html_part, writer};
use crate::data::{self, News};
use crate::fmt::{ago, date};
use crate::social::{self, Subject};

const PER_PAGE: usize = 8;

/// (URL qiymati, ma'lumotdagi toifa, nomi)
pub const CATEGORIES: [(&str, &str, &str); 5] = [
    ("anime", "anime", "Anime"),
    ("dubbing", "dublyaj", "Dublyaj"),
    ("kawaii", "kawaii", "Kawaii"),
    ("events", "tadbir", "Tadbirlar"),
    ("manga", "manga", "Manga"),
];

#[derive(Deserialize)]
pub struct ListQuery {
    category: Option<String>,
    page: Option<usize>,
    q: Option<String>,
}

pub(super) fn category_name(c: &str) -> &'static str {
    CATEGORIES.iter().find(|x| x.1 == c).map_or("Yangilik", |x| x.2)
}

fn category_slug(c: &str) -> &'static str {
    CATEGORIES.iter().find(|x| x.1 == c).map_or("anime", |x| x.0)
}

fn href(n: &News) -> String {
    format!("/news/{}", n.id)
}

fn when(n: &News) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(n.created_at).ok().map(|t| t.with_timezone(&Utc))
}

/// Lenta guruhi: yangilik qachon chiqqani bo'yicha
fn group(n: &News) -> &'static str {
    let Some(t) = when(n) else { return "Avvalroq" };
    let days = (Utc::now().date_naive() - t.date_naive()).num_days();
    match days {
        ..=0 => "Bugun",
        1 => "Kecha",
        2..=6 => "Shu hafta",
        7..=30 => "Oʻtgan haftalar",
        _ => "Avvalroq",
    }
}

/// O'qish vaqti (daqiqa, kamida 1): ~180 so'z/daqiqa
fn read_min(n: &News) -> usize {
    let words: usize = n.body.iter().map(|p| p.split_whitespace().count()).sum::<usize>() + n.summary.split_whitespace().count();
    words.div_ceil(180).max(1)
}

fn img(n: &News, eager: bool) -> Markup {
    html! { img src=(n.image) alt="" loading=(if eager { "eager" } else { "lazy" }) decoding="async" referrerpolicy="no-referrer"; }
}

fn kicker(n: &News) -> Markup {
    html! {
        span.nw-k {
            span { (category_name(n.category)) }
            time datetime=(n.created_at) { (ago(n.created_at)) }
        }
    }
}

/// Lenta qatori: rasm chapda, o'ngda toifa · vaqt, sarlavha, qisqa matn, o'qish vaqti va ko'rishlar
fn row(n: &News, i: usize) -> Markup {
    html! {
        article.nw-row style={ "--n:" (i.min(11)) } {
            a.nw-row-img href=(href(n)) tabindex="-1" aria-hidden="true" { (img(n, false)) }
            div.nw-row-t {
                (kicker(n))
                a.nw-row-h href=(href(n)) { (n.title) }
                p { (n.summary) }
                span.nw-row-m.mono { (read_min(n)) " daq oʻqish" i {} (icon("eye", "i-3_5")) (compact(u64::from(n.views))) }
            }
        }
    }
}

/// Lenta: guruh sarlavhalari (oldingi sahifaning oxirgi guruhi bilan bir xil bo'lsa — takrorlanmaydi) va qatorlar,
/// oxirida sahifalash (cheksiz ro'yxat shuni kuzatadi)
fn feed(items: &[&News], prev: Option<&str>, page: usize, pages: usize, url: &dyn Fn(usize) -> String) -> Markup {
    let mut last = prev.map(str::to_string);
    html! {
        @for (i, n) in items.iter().enumerate() {
            @let g = group(n);
            @if last.as_deref() != Some(g) {
                h3.nw-day { span { (g) } }
                @let _ = { last = Some(g.to_string()); };
            }
            (row(n, i))
        }
        div.nw-pager data-infinite-pager { (super::fandub::pager(|p| url(p as usize), page as u32, pages as u32)) }
    }
}

/// Ro'yxat manzili: toifa, qidiruv, sahifa
fn list_url(cat: Option<&str>, text: &str, p: usize) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(c) = cat {
        parts.push(format!("category={c}"));
    }
    if !text.is_empty() {
        parts.push(format!("q={}", form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>()));
    }
    if p > 1 {
        parts.push(format!("page={p}"));
    }
    if parts.is_empty() { "/news".to_string() } else { format!("/news?{}", parts.join("&")) }
}

/// Bitta toifa (yoki hammasi) bo'yicha tanlov
struct Slice<'a> {
    cat: Option<&'static str>,
    text: &'a str,
    lead: Vec<&'a News>,
    rest: Vec<&'a News>,
    total: usize,
}

fn slice<'a>(all: &'a [News], cat: Option<&'static (&'static str, &'static str, &'static str)>, text: &'a str) -> Slice<'a> {
    let needle = text.to_lowercase();
    let list: Vec<&News> = all
        .iter()
        .filter(|n| cat.is_none_or(|c| n.category == c.1))
        .filter(|n| needle.is_empty() || n.title.to_lowercase().contains(&needle) || n.summary.to_lowercase().contains(&needle))
        .collect();
    // Bosh xabar va ostidagi 3 tasi — qidiruvsiz va kamida 4 ta yangilik bo'lsa
    let lead_n = if text.is_empty() && list.len() >= 4 { 4 } else { 0 };
    let total = list.len();
    let (lead, rest) = list.split_at(lead_n);
    Slice { cat: cat.map(|c| c.0), text, lead: lead.to_vec(), rest: rest.to_vec(), total }
}

impl Slice<'_> {
    fn pages(&self) -> usize {
        self.rest.len().div_ceil(PER_PAGE).max(1)
    }

    fn feed(&self, page: usize) -> Markup {
        let page = page.clamp(1, self.pages());
        let items: Vec<&News> = self.rest.iter().skip((page - 1) * PER_PAGE).take(PER_PAGE).copied().collect();
        let prev = (page > 1).then(|| self.rest.get((page - 1) * PER_PAGE - 1).map(|n| group(n))).flatten();
        let (cat, text) = (self.cat, self.text);
        feed(&items, prev, page, self.pages(), &|p| list_url(cat, text, p))
    }

    /// Panel: bosh xabar va lenta
    fn panel(&self, page: usize) -> Markup {
        html! {
            @if let [first, others @ ..] = self.lead.as_slice() {
                section.nw-lead aria-label="Bosh xabar" {
                    a.nw-lead-img href=(href(first)) tabindex="-1" aria-hidden="true" { (img(first, true)) }
                    div.nw-lead-t {
                        (kicker(first))
                        a.nw-lead-h href=(href(first)) { (first.title) }
                        p { (first.summary) }
                        div.nw-lead-m {
                            a.btn-watch href=(href(first)) { span { "Oʻqish" } span.mono { (read_min(first)) " daq" } }
                            span.mono { (icon("eye", "i-3_5")) (compact(u64::from(first.views))) }
                        }
                    }
                }
                @if !others.is_empty() {
                    ul.nw-also {
                        @for n in others {
                            li { a href=(href(n)) { span.nw-also-img { (img(n, true)) } span { (kicker(n)) b { (n.title) } } } }
                        }
                    }
                }
            }
            @if !self.text.is_empty() {
                p.fm-found { "«" (self.text) "» boʻyicha " b { (self.total) } " ta yangilik · " a href="/news" { "Tozalash" } }
            }
            @if self.rest.is_empty() && self.lead.is_empty() {
                (super::ui::empty_state("calendar", "Bu yerda hozircha yangilik yoʻq", "Boshqa toifani tanlang yoki qidiruvni oʻzgartiring"))
            } @else if !self.rest.is_empty() {
                div.nw-list data-infinite { div data-infinite-list { (self.feed(page)) } }
            }
        }
    }
}

/// Panel yuklanguncha — lenta shaklidagi shimmer
fn panel_skeleton() -> Markup {
    html! {
        div.nw-sk aria-hidden="true" {
            @for _ in 0..4 { div.nw-row { div.nw-row-img.sk {} div.nw-row-t { i.sk.nw-sk-k {} i.sk.nw-sk-h {} i.sk.nw-sk-p {} } } }
        }
    }
}

fn top5(list: &[&News]) -> Markup {
    html! {
        div.side-card {
            h2.side-h { "Koʻp oʻqilgan" }
            ol.nw-top5 {
                @for (i, n) in list.iter().take(5).enumerate() {
                    li { span.mono { (format!("{:02}", i + 1)) } a href=(href(n)) { b { (n.title) } small.mono { (icon("eye", "i-3_5")) (compact(u64::from(n.views))) } } }
                }
            }
        }
    }
}

pub async fn list(Query(q): Query<ListQuery>, headers: HeaderMap) -> Response {
    let cat = q.category.as_deref().and_then(|c| CATEGORIES.iter().find(|x| x.0 == c));
    let text: String = q.q.as_deref().unwrap_or("").trim().chars().take(80).collect();
    let all = data::news();
    let cur = slice(&all, cat, &text);
    let page = q.page.unwrap_or(1);
    if headers.contains_key("x-fragment") {
        return html_part(cur.feed(page));
    }
    if headers.contains_key("x-news-panel") {
        return html_part(cur.panel(1));
    }
    let mut popular: Vec<&News> = all.iter().collect();
    popular.sort_by_key(|n| std::cmp::Reverse(n.views));
    // Tablar: "Hammasi" va toifalar; qidiruvda faqat ochiq tab paneli (boshqalari qidiruvsiz ochiladi)
    let tabs: Vec<(Option<&'static (&str, &str, &str)>, &str, usize)> = std::iter::once((None, "all", all.len()))
        .chain(CATEGORIES.iter().map(|c| (Some(c), c.0, all.iter().filter(|x| x.category == c.1).count())))
        .collect();
    let open = cat.map_or("all", |c| c.0);
    layout::page(
        Meta {
            title: "Anime yangiliklari — Kawaii",
            description: "Anime olamidagi yangiliklar, oʻzbekcha dublyaj, Kawaii yangilanishlari va tadbirlar.",
            path: "/news",
            crumbs: vec![layout::Crumb::here("Yangiliklar")],
        },
        html! {
            header.fm-top.nw-top {
                h1 { "Yangiliklar" }
                form.fm-search.nw-search action="/news" method="get" role="search" {
                    (icon("search", "i-4_5"))
                    input type="search" name="q" value=(text) placeholder="Yangilik qidirish" maxlength="80" aria-label="Yangiliklardan qidirish" enterkeyhint="search";
                    @if let Some(c) = cat { input type="hidden" name="category" value=(c.0); }
                }
            }
            nav.tabs.nw-tabs role="tablist" aria-label="Toifalar" data-tabs {
                i.tabs-ind aria-hidden="true" {}
                @for (c, key, n) in &tabs {
                    @let u = list_url(c.map(|c| c.0), "", 1);
                    a.tab role="tab" id={ "nt-" (key) } href=(u) data-url=(u) aria-controls={ "np-" (key) } aria-selected=(if *key == open { "true" } else { "false" }) {
                        (c.map_or("Hammasi", |c| c.2)) small.mono { (n) }
                    }
                }
            }
            div.nw-grid {
                div.nw-main {
                    @for (c, key, _) in &tabs {
                        @if *key == open {
                            div.nw-panel id={ "np-" (key) } role="tabpanel" aria-labelledby={ "nt-" (key) } { (cur.panel(page)) }
                        } @else {
                            div.nw-panel id={ "np-" (key) } role="tabpanel" aria-labelledby={ "nt-" (key) } hidden data-nw-src=(list_url(c.map(|c| c.0), "", 1)) { (panel_skeleton()) }
                        }
                    }
                }
                aside.nw-side { (top5(&popular)) }
            }
            button.ct-top type="button" data-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
        },
    )
}

// ── Maqola ──────────────────────────────────────────────────────────────────

pub async fn article(Path(id): Path<String>) -> Response {
    let all = data::news();
    let Some(pos) = all.iter().position(|n| n.id == id) else {
        return layout::not_found();
    };
    let n = &all[pos];
    // Ro'yxat yangidan eskiga: "keyingi" — yangiroq, "oldingi" — eskiroq
    let (newer, older) = (pos.checked_sub(1).and_then(|i| all.get(i)), all.get(pos + 1));
    let mut same: Vec<&News> = all.iter().filter(|x| x.id != n.id && x.category == n.category).collect();
    same.extend(all.iter().filter(|x| x.id != n.id && x.category != n.category));
    same.truncate(4);
    let mut popular: Vec<&News> = all.iter().filter(|x| x.id != n.id).collect();
    popular.sort_by_key(|x| std::cmp::Reverse(x.views));
    let total = match crate::db::get() {
        Some(db) => social::comments_total_of(db, Subject::News(n.id)).await,
        None => 0,
    };
    let path = href(n);
    let title = format!("{} — Kawaii yangiliklari", n.title);
    let full = format!("https://manga.kawaii.uz{path}");
    let tg = format!(
        "https://t.me/share/url?url={}&text={}",
        form_urlencoded::byte_serialize(full.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(n.title.as_bytes()).collect::<String>()
    );
    layout::page(
        Meta {
            title: &title,
            description: n.summary,
            path: &path,
            crumbs: vec![
                layout::Crumb::link("Yangiliklar", "/news"),
                layout::Crumb::link(category_name(n.category), format!("/news?category={}", category_slug(n.category))),
                layout::Crumb::here(n.title),
            ],
        },
        html! {
            div.nw-progress aria-hidden="true" data-read-progress { i {} }
            div.nwa-grid {
                article.nwa {
                    header.nwa-head {
                        span.nw-k {
                            a href={ "/news?category=" (category_slug(n.category)) } { (category_name(n.category)) }
                            time datetime=(n.created_at) { (ago(n.created_at)) }
                        }
                        h1 { (n.title) }
                        p.nwa-lead { (n.summary) }
                        div.nwa-meta.mono {
                            span { (n.source) }
                            i {}
                            time datetime=(n.created_at) { (date(n.created_at)) }
                            i {}
                            span { (read_min(n)) " daqiqa oʻqish" }
                            i {}
                            span { (icon("eye", "i-3_5")) (compact(u64::from(n.views))) }
                            i {}
                            a href="#comments" { (icon("comment", "i-3_5")) (total) }
                        }
                    }
                    figure.nwa-img {
                        img src=(n.image) alt=(n.title) decoding="async" fetchpriority="high" referrerpolicy="no-referrer";
                        figcaption { "Rasm: " (n.source) }
                    }
                    div.nwa-text { @for p in n.body { p { (p) } } }
                    footer.nwa-share {
                        span { "Ulashish" }
                        a.btn-ghost href=(tg) target="_blank" rel="noopener" { (icon("telegram", "i-4")) span { "Telegram" } }
                        button.btn-ghost type="button" data-share { (icon("share", "i-4")) span { "Havolani nusxalash" } }
                    }
                    @if newer.is_some() || older.is_some() {
                        nav.nwa-nav aria-label="Boshqa yangiliklar" {
                            @if let Some(o) = older {
                                a.nwa-nav-i href=(href(o)) { span.nwa-nav-img { (img(o, false)) } span { small { (icon("chevron-left", "i-3_5")) "Oldingi" } b { (o.title) } } }
                            }
                            @if let Some(x) = newer {
                                a.nwa-nav-i.is-next href=(href(x)) { span { small { "Keyingi" (icon("chevron-right", "i-3_5")) } b { (x.title) } } span.nwa-nav-img { (img(x, false)) } }
                            }
                        }
                    }
                    (comments_section(n, total))
                }
                aside.nwa-side { (top5(&popular)) }
            }
            @if !same.is_empty() {
                section.sec.reveal aria-labelledby="h-more" {
                    div.sec-head { div { h2 #h-more { "Shu mavzuda" } p { (category_name(n.category)) " va eng soʻnggi yangiliklar" } } }
                    div.nw-cards.stagger {
                        @for (i, m) in same.iter().enumerate() {
                            a.nw-card href=(href(m)) style={ "--n:" (i) } {
                                span.nw-card-img { (img(m, false)) }
                                (kicker(m))
                                b { (m.title) }
                            }
                        }
                    }
                }
            }
        },
    )
}

fn comments_section(n: &News, total: i64) -> Markup {
    discussion(&format!("{}/comments", href(n)), total, "Yangilik haqida fikringizni yozing…")
}

fn news_by_id(id: &str) -> Option<News> {
    data::news().into_iter().find(|n| n.id == id)
}

#[derive(Deserialize)]
pub struct CommentsQuery {
    page: Option<i64>,
    sort: Option<String>,
}

/// `GET /news/{id}/comments?page=N[&sort=top]`
pub async fn comments(Path(id): Path<String>, Query(q): Query<CommentsQuery>) -> Response {
    let (Some(n), Some(db)) = (news_by_id(&id), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1);
    let top = q.sort.as_deref() == Some("top");
    let (total, list) = tokio::join!(social::comments_total_of(db, Subject::News(n.id)), social::comments_of(db, Subject::News(n.id), page, top));
    let next = (page * social::PAGE < total).then_some(page + 1);
    let base = href(&n);
    if page == 1 {
        if list.is_empty() {
            return live_fragment(super::ui::empty_state("comment", "Hali izoh yoʻq", "Yangilik haqidagi fikringizni birinchi boʻlib yozing."), None);
        }
        return live_fragment(html! { @for c in &list { (comment_at(&base, c, false)) } }, next);
    }
    live_fragment(html! { @for (i, c) in list.iter().enumerate() { div.x style={ "--k:" (i) } { (comment_at(&base, c, false)) } } }, next)
}

/// `GET /news/{id}/replies/{izoh}`
pub async fn replies(Path((id, parent)): Path<(String, i64)>, Query(q): Query<CommentsQuery>) -> Response {
    let (Some(n), Some(db)) = (news_by_id(&id), crate::db::get()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = q.page.unwrap_or(1).max(1);
    let (list, more) = social::replies(db, parent, page).await;
    let base = href(&n);
    live_fragment(html! { @for c in &list { (comment_at(&base, c, true)) } }, more.then_some(page + 1))
}

#[derive(Deserialize)]
pub struct CommentForm {
    body: String,
    parent: Option<i64>,
}

/// `POST /news/{id}/comments` → yangi izoh (HTML)
pub async fn add_comment(headers: HeaderMap, Path(id): Path<String>, Form(f): Form<CommentForm>) -> Response {
    let Some(n) = news_by_id(&id) else {
        return err(StatusCode::NOT_FOUND, "Yangilik topilmadi");
    };
    let (s, pool) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let body = match clean(&f.body, 4000) {
        Ok(b) => b,
        Err(r) => return r,
    };
    match social::add_to(pool, s.claims.sub, Subject::News(n.id), f.parent, &body, false).await {
        Ok(cid) => match social::comment_by_id(pool, cid).await {
            Some(c) => html_part(comment_at(&href(&n), &c, f.parent.is_some())),
            None => err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi"),
        },
        Err(social::WriteError::BadParent) => err(StatusCode::BAD_REQUEST, "Izoh topilmadi"),
        Err(social::WriteError::Db(e)) => {
            tracing::error!("yangilik izohi: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_cover_data() {
        for n in data::news() {
            assert!(CATEGORIES.iter().any(|c| c.1 == n.category), "toifa yo'q: {}", n.category);
            assert!(n.id.starts_with('n'));
        }
    }

    #[test]
    fn feed_groups_by_day_without_repeats() {
        let all = data::news();
        let items: Vec<&News> = all.iter().take(5).collect();
        let g = group(items[0]);
        let h = feed(&items, Some(g), 2, 3, &|p| format!("/news?page={p}")).into_string();
        // Oldingi sahifaning oxirgi guruhi bilan bir xil bo'lsa — sarlavha takrorlanmaydi
        assert!(!h.contains(&format!("<span>{g}</span>")) || items.iter().any(|n| group(n) != g));
        assert!(h.contains("/news/n1") && h.contains("data-infinite-pager"));
    }

    #[test]
    fn panels_lead_only_without_search() {
        let all = data::news();
        assert_eq!(slice(&all, None, "").lead.len(), 4);
        assert!(slice(&all, None, "anime").lead.is_empty());
        // Dublyaj — 4 tadan kam: bosh xabarsiz, faqat lenta
        let dub = CATEGORIES.iter().find(|c| c.0 == "dubbing");
        assert!(slice(&all, dub, "").lead.is_empty());
        assert_eq!(list_url(Some("anime"), "a b", 2), "/news?category=anime&q=a+b&page=2");
    }
}
