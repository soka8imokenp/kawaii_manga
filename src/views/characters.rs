//! Personajlar (`/characters`): katalogdagi kabi bitta "pult" (`form[data-catalog]`, `app.js` — filtr o'zgarsa
//! ro'yxat joyida yangilanadi, cheksiz ro'yxat) va bitta umumiy personajlar panjarasi.
//! kawaii-api'da umumiy personajlar ro'yxati yo'q — personajlar animelar orqali olinadi: katalog filtrlari
//! (`catalog::Filters`: qidiruv, janr, tur, yil…) bilan animelar, keyin ularning personajlari bitta ro'yxatga
//! (bosh qahramonlar birinchi, takrorlanganlar bir marta). Qidiruvda yana ism bo'yicha topilganlar (`/search`) —
//! "naruto": Naruto ismli personajlar va Naruto animelaridagi hamma personajlar.

use std::collections::HashSet;

use axum::extract::RawQuery;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};

use super::anime::avatar;
use super::catalog::{Filters, PER_PAGE, SORTS, chip_text, filters_with, group};
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Card, Genre, Image, TagInfo};
use crate::fmt::num;

/// Bir sahifada nechta animening personajlari olinadi
const TITLES_PER_PAGE: u32 = 4;
const MAX_PAGE: u32 = 200;
/// Tartib: catalog SORTS dagi kalitlar (animelar tartibi — personajlar shu tartibda)
const CH_SORTS: [&str; 4] = ["popular", "score", "newest", "oldest"];

struct View {
    f: Filters,
    main_only: bool,
}

impl View {
    fn parse(raw: &str) -> Self {
        let mut f = Filters::parse(raw);
        if !CH_SORTS.contains(&SORTS[f.sort].0) {
            f.sort = 0;
        }
        let main_only = form_urlencoded::parse(raw.as_bytes()).any(|(k, v)| k == "role" && v == "main");
        View { f, main_only }
    }

    /// Filtr juftliklari (faol filtr "chip"lari ham shulardan)
    fn pairs(&self) -> Vec<(&'static str, String)> {
        let mut p = self.f.pairs();
        if self.main_only {
            p.push(("role", "main".into()));
        }
        p
    }

    fn url_with(&self, pairs: &[(&'static str, String)], page: u32) -> String {
        let mut s = form_urlencoded::Serializer::new(String::new());
        for (k, v) in pairs {
            s.append_pair(k, v);
        }
        if self.f.sort > 0 {
            s.append_pair("sort", SORTS[self.f.sort].0);
        }
        if page > 1 {
            s.append_pair("page", &page.to_string());
        }
        let q = s.finish();
        if q.is_empty() { "/characters".into() } else { format!("/characters?{q}") }
    }

    fn url(&self, page: u32) -> String {
        self.url_with(&self.pairs(), page)
    }

    fn url_without(&self, key: &str, value: &str) -> String {
        let p: Vec<_> = self.pairs().into_iter().filter(|(k, v)| !(*k == key && v == value)).collect();
        self.url_with(&p, 1)
    }

    /// kawaii-api `/titles` so'rovi (katalogniki, sahifa hajmi kichikroq)
    fn api_query(&self) -> String {
        self.f.api_query().replacen(&format!("limit={PER_PAGE}"), &format!("limit={TITLES_PER_PAGE}"), 1)
    }
}

/// Panjaradagi bitta personaj: qaysi animedan (qidiruvda ism bo'yicha topilganlarda — yo'q)
struct Item {
    id: i64,
    name: String,
    image: Option<Image>,
    main: bool,
    from: Option<(i64, String)>,
}

/// Bir sahifa personajlari va sahifalar soni (`None` — API ishlamayapti)
async fn page_items(v: &View) -> Option<(Vec<Item>, u32)> {
    let a = api::get();
    let page = v.f.page;
    let query = v.api_query();
    let (list, hits) = tokio::join!(a.titles(&query), async {
        // Ism bo'yicha — faqat birinchi sahifada (API kamida 2 ta belgi talab qiladi)
        if page == 1 && v.f.q.chars().count() >= 2 && !v.main_only { a.search_people(&v.f.q).await.characters } else { Vec::new() }
    });
    let list = list.ok()?;
    let pages = (list.total().div_ceil(u64::from(TITLES_PER_PAGE)) as u32).clamp(1, MAX_PAGE);
    let titles: Vec<&Card> = list.data.iter().filter(|c| !super::gate::sensitive_card(c)).collect();
    let chars = futures::future::join_all(titles.iter().map(|t| a.characters(t.id, 1))).await;
    let mut seen = HashSet::new();
    let mut out: Vec<Item> = Vec::new();
    for h in hits {
        if seen.insert(h.id) {
            out.push(Item { id: h.id, name: h.name, image: h.image, main: false, from: None });
        }
    }
    // Avval hamma animelarning bosh qahramonlari, keyin qolganlari
    let mut rest: Vec<Item> = Vec::new();
    for (t, l) in titles.iter().zip(chars) {
        for c in l.data {
            let main = c.role.as_deref() == Some("MAIN");
            if (v.main_only && !main) || !seen.insert(c.id) {
                continue;
            }
            let it = Item { id: c.id, name: c.name, image: c.image, main, from: Some((t.id, t.title.clone())) };
            if main { out.push(it) } else { rest.push(it) }
        }
    }
    out.extend(rest);
    Some((out, pages))
}

pub async fn list(RawQuery(raw): RawQuery, headers: HeaderMap) -> Response {
    let v = View::parse(raw.as_deref().unwrap_or(""));
    let a = api::get();
    let (res, genres, tags) = tokio::join!(page_items(&v), a.genres(), a.tags());
    let body = results(&v, res.as_ref(), &genres, &tags);
    if headers.contains_key("x-fragment") {
        let mut h = HeaderMap::new();
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        h.insert(header::VARY, HeaderValue::from_static("X-Fragment"));
        h.insert("x-active", HeaderValue::from(v.pairs().iter().filter(|(k, _)| *k != "q").count()));
        return (h, body.into_string()).into_response();
    }
    let active = v.pairs().iter().filter(|(k, _)| *k != "q").count();
    let title = if v.f.q.is_empty() { "Anime personajlari — Kawaii".to_string() } else { format!("«{}» — personajlar — Kawaii", v.f.q) };
    layout::page(
        Meta {
            title: &title,
            description: "Anime personajlari: qidiruv (personaj yoki anime nomi), janr, tur, yil va boshqa filtrlar bilan.",
            path: "/characters",
            crumbs: vec![layout::Crumb::here("Personajlar")],
        },
        html! {
            form.ct.ct-chr action="/characters" method="get" role="search" aria-label="Personajlar" data-catalog {
                div.ctx {
                    div.ctx-top {
                        div.ctx-h { h1 { "Personajlar" } }
                        div.ctx-tools {
                            label.ct-sort {
                                span.sr-only { "Tartib" }
                                select name="sort" {
                                    @for (i, (key, _, text)) in SORTS.iter().enumerate() {
                                        @if CH_SORTS.contains(key) { option value=(key) selected[i == v.f.sort] { (text) } }
                                    }
                                }
                                (icon("chevron-down", "i-4"))
                            }
                            button.ct-open type="button" data-ct-open aria-controls="ct-side" aria-expanded="false" {
                                (icon("filter", "i-5")) span { "Filtrlar" }
                                span.ct-badge data-ct-badge hidden[active == 0] { (active) }
                            }
                        }
                    }
                    label.ct-search {
                        (icon("search", "i-5"))
                        span.sr-only { "Qidiruv" }
                        input type="search" name="q" value=(v.f.q) placeholder="Personaj yoki anime nomi — masalan, Naruto" autocomplete="off" enterkeyhint="search" maxlength="100";
                    }
                    div.ct-layout {
                        div.ct-main #ct-results data-ct-results aria-live="polite" { (body) }
                        button.ct-top type="button" data-ct-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
                        div.ct-scrim data-ct-close {}
                        aside.ct-side #ct-side aria-label="Filtrlar" {
                            div.ct-side-head {
                                h2 { "Filtrlar" }
                                button.icon-btn type="button" data-ct-close aria-label="Yopish" { (icon("x", "i-5")) }
                            }
                            // "Faqat bosh qahramonlar", qolganlari — anime filtrlari (personajlar shu animelardan)
                            div.ct-side-body {
                                (filters_with(&v.f, &genres, &tags, group("Personaj", html! {
                                    div.ct-switches {
                                        label.switch { input type="checkbox" name="role" value="main" checked[v.main_only]; span.switch-ui {} span { "Faqat bosh qahramonlar" } }
                                    }
                                })))
                            }
                            div.ct-side-foot {
                                a.btn-ghost href="/characters" data-ct-reset { "Tozalash" }
                                button.btn-p type="submit" data-ct-apply { span.ct-apply-t { "Koʻrsatish" } span.ct-apply-n {} }
                            }
                        }
                    }
                }
            }
        },
    )
}

/// Natijalar: faol filtrlar, personajlar panjarasi va sahifalash (cheksiz ro'yxat shundan keyingisini oladi)
fn results(v: &View, res: Option<&(Vec<Item>, u32)>, genres: &[Genre], tags: &[TagInfo]) -> Markup {
    let pairs = v.pairs();
    html! {
        @if !pairs.is_empty() {
            div.ct-active {
                @for (k, val) in &pairs {
                    a.ct-act.ex[k.ends_with("_not")] href=(v.url_without(k, val)) data-ct-rm={ (k) ":" (val) } title="Olib tashlash" {
                        span { @if *k == "role" { "Bosh qahramonlar" } @else { (chip_text(k, val, genres, tags)) } } (icon("x", "i-3_5"))
                    }
                }
                a.ct-act-clear href="/characters" data-ct-reset { "Hammasini tozalash" }
            }
        }
        @match res {
            None => {
                div.ct-empty {
                    (icon("warning", "i-6"))
                    h2 { "Personajlar vaqtincha yuklanmadi" }
                    p { "Maʼlumot manbai javob bermadi. Birozdan keyin qayta urinib koʻring." }
                    a.btn-ghost href=(v.url(v.f.page)) { "Qayta urinish" }
                }
            }
            Some((items, _)) if items.is_empty() => {
                div.ct-empty {
                    (icon("users", "i-6"))
                    h2 { "Personaj topilmadi" }
                    p { "Boshqa nom bilan qidirib yoki filtrlarni kamaytirib koʻring." }
                    @if !pairs.is_empty() { a.btn-ghost href="/characters" data-ct-reset { "Filtrlarni tozalash" } }
                }
            }
            Some((items, pages)) => {
                div.ct-grid.chr-grid {
                    @for (i, it) in items.iter().enumerate() { (card(it, i)) }
                }
                (pager(v, *pages))
            }
        }
    }
}

/// Personaj kartasi: portret (bosh qahramon — belgi), ismi va qaysi animedan
fn card(it: &Item, i: usize) -> Markup {
    html! {
        a.chr href=(super::people::character_href(it.id)) data-key=(it.id) style={ "--n:" (i % 12) } {
            span.chr-pic {
                (avatar(it.image.as_ref(), &it.name, "av-chr"))
                @if it.main { span.chr-main { "Bosh" } }
            }
            span.chr-name { (it.name) }
            @if let Some((_, t)) = &it.from { span.chr-sub { (t) } }
        }
    }
}

/// Sahifalash (katalogdagi bilan bir xil ko'rinish: `app.js` cheksiz ro'yxat `a[rel=next][data-page]` ni kuzatadi)
fn pager(v: &View, pages: u32) -> Markup {
    let cur = v.f.page.min(pages);
    if pages <= 1 {
        return html! {};
    }
    html! {
        nav.pager aria-label="Sahifalar" {
            @if cur > 1 { a.pg.pg-nav href=(v.url(cur - 1)) data-page=(cur - 1) rel="prev" aria-label="Oldingi sahifa" { (icon("chevron-left", "i-4")) } }
            span.pg.is-on aria-current="page" { (num(u64::from(cur))) }
            @if cur < pages { a.pg.pg-nav href=(v.url(cur + 1)) data-page=(cur + 1) rel="next" aria-label="Keyingi sahifa" { (icon("chevron-right", "i-4")) } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_filters_and_builds_urls() {
        let v = View::parse("q=naruto&sort=title&format=movie&genre=3&role=main&page=2");
        // "Nomi (A–Z)" — anime nomi bo'yicha, personajlarga to'g'ri kelmaydi: standart tartib
        assert_eq!(v.f.sort, 0);
        assert!(v.main_only);
        assert_eq!(v.url(3), "/characters?q=naruto&genre=3&role=main&page=3");
        assert_eq!(v.url_without("role", "main"), "/characters?q=naruto&genre=3");
        assert!(v.api_query().contains(&format!("limit={TITLES_PER_PAGE}")));
        assert_eq!(View::parse("").url(1), "/characters");
    }
}
