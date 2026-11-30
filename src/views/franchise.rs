//! Franshizalar: ro'yxat (`/franchises` — mashhurlari va qidiruv) va franshiza sahifasi (`/franchise/{id}`).
//! Sahifada: asosiy taytl banneri, umumiy raqamlar, ko'rish tartibi (chiqqan vaqti bo'yicha chiziq; asosiy hikoya
//! raqamlangan, qo'shimchalari xiraroq, tur bo'yicha filtr), foydalanuvchi ro'yxatidagi holatlar (`app.js`) va
//! asl manba. Franshiza tarkibi kawaii-api'da yo'q — `api::Api::franchise` bog'lanishlar bo'ylab yig'adi.

use axum::extract::{Path, Query};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Redirect, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::anime::{avatar, img, unavailable};
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Card, Franchise, FranchiseHit};
use crate::fmt::{label, num};

pub fn href(id: i64) -> String {
    format!("/franchise/{id}")
}

/// Filtr guruhi: seriyalar, filmlar, OVA va maxsus, boshqa
fn group(c: &Card) -> &'static str {
    match c.format.as_deref() {
        Some("TV" | "TV_SHORT" | "ONA") => "series",
        Some("MOVIE") => "movie",
        Some("OVA" | "SPECIAL") => "extra",
        _ => "other",
    }
}

const GROUPS: &[(&str, &str)] = &[("series", "Seriyalar"), ("movie", "Filmlar"), ("extra", "OVA va maxsus"), ("other", "Boshqa")];

fn years(from: Option<u16>, to: Option<u16>) -> Option<String> {
    match (from, to) {
        (Some(a), Some(b)) if a != b => Some(format!("{a}–{b}")),
        (Some(a), _) => Some(a.to_string()),
        _ => None,
    }
}

/// Eng ko'p uchraydigan janrlar (6 tagacha)
fn top_genres(f: &Franchise) -> Vec<String> {
    let mut n: Vec<(String, usize)> = Vec::new();
    for t in &f.titles {
        for g in &t.card.genres {
            match n.iter_mut().find(|x| x.0 == g.name) {
                Some(x) => x.1 += 1,
                None => n.push((g.name.clone(), 1)),
            }
        }
    }
    n.sort_by(|a, b| b.1.cmp(&a.1));
    n.into_iter().take(6).map(|x| x.0).collect()
}

/// `GET /franchise/{id}` — boshqa fasl id'si bilan kirilsa, kanonik (birinchi chiqqan anime) manzilga
pub async fn page(Path(id): Path<i64>) -> Response {
    match api::get().franchise(id).await {
        Ok(f) if f.id != id => Redirect::permanent(&href(f.id)).into_response(),
        Ok(f) => {
            let name = f.main.title.clone();
            let desc = format!("{name} franshizasi: {} ta anime koʻrish tartibida — fasllar, filmlar, OVA va maxsus qismlar.", f.titles.len());
            layout::page(
                Meta {
                    title: &format!("{name} — franshiza, koʻrish tartibi — Kawaii"),
                    description: &desc,
                    path: &href(f.id),
                    crumbs: vec![layout::Crumb::link("Franshizalar", "/franchises"), layout::Crumb::here(name.clone())],
                },
                render(&f),
            )
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("franshiza {id}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

fn render(f: &Franchise) -> Markup {
    let m = &f.main;
    let total = f.titles.len();
    let main_n = f.titles.iter().filter(|t| t.main).count();
    let episodes: u32 = f.titles.iter().filter_map(|t| t.card.episodes).sum();
    let scored: Vec<f32> = f.titles.iter().filter_map(|t| t.card.score).filter(|s| *s > 0.0).collect();
    let avg = (!scored.is_empty()).then(|| scored.iter().sum::<f32>() / scored.len() as f32);
    let span = years(f.titles.iter().filter_map(|t| t.card.year).min(), f.titles.iter().filter_map(|t| t.card.year).max());
    let first_main = f.titles.iter().find(|t| t.main).map(|t| t.card.id).unwrap_or(m.id);
    let banner = m.images.banner.as_ref().or(m.images.backdrop.as_ref()).and_then(|i| i.max.as_ref().or(i.small.as_ref()));
    let desc = m.descriptions.get("uz").map(String::as_str).filter(|d| !d.trim().is_empty());
    let genres = top_genres(f);
    let count = |g: &str| f.titles.iter().filter(|t| group(&t.card) == g).count();
    // Ro'yxat holatlari nomlari (`app.js` foydalanuvchi holatini yozadi)
    let names: serde_json::Map<String, serde_json::Value> = crate::lists::STATUSES.iter().map(|(k, n)| (k.to_string(), serde_json::Value::from(*n))).collect();
    let mut main_no = 0;
    let mut last_year: Option<u16> = None;
    html! {
        div.fr data-fr data-fr-names=(serde_json::Value::Object(names)) {
            section.fr-hero {
                div.fr-bg aria-hidden="true" {
                    @if let Some(b) = banner {
                        img.fr-bg-blur src=(b.url) alt="";
                        img.fr-bg-img src=(b.url) alt="" fetchpriority="high";
                    } @else if let Some(p) = m.images.poster.as_ref().and_then(|p| p.small()) {
                        img.fr-bg-blur.is-only src=(p.url) alt="";
                    }
                    i.fr-bg-fade {}
                }
                div.fr-head {
                    span.fr-k.mono { (icon("nodes", "i-4")) "Franshiza" }
                    h1.fr-name { (m.title) }
                    p.fr-meta {
                        span { (total) " ta anime" }
                        @if let Some(y) = &span { span { (y) } }
                        @if episodes > 0 { span { (num(episodes as u64)) " epizod" } }
                    }
                    @if !genres.is_empty() { div.fr-genres { @for g in &genres { span { (g) } } } }
                    div.fr-acts {
                        a.btn-watch href=(super::layout::anime_href(first_main)) { (icon("play", "i-5")) "Boshidan koʻrish" }
                        a.btn-ghost href="#fr-order" { (icon("layers", "i-5")) "Koʻrish tartibi" }
                    }
                }
                dl.fr-stats {
                    div { dd { (total) } dt { "Anime" } }
                    div { dd { (main_n) } dt { "Asosiy hikoya" } }
                    div { dd { (num(episodes as u64)) } dt { "Epizod" } }
                    @if let Some(a) = avg { div { dd { (format!("{a:.1}")) } dt { "Oʻrtacha baho" } } }
                    // Foydalanuvchi ro'yxatlari bo'yicha (`app.js`): ko'rilganlari / jami
                    div.fr-mine data-fr-mine hidden { dd { b data-fr-done { "0" } span { " / " (total) } } dt { "Siz koʻrgansiz" } }
                }
            }
            @if let Some(d) = desc {
                div.fr-about {
                    p.fr-desc data-fr-desc { (d) }
                    button.fr-more type="button" data-fr-more hidden { "Toʻliq oʻqish" }
                }
            }
            section.fr-order #fr-order aria-labelledby="fr-order-h" {
                div.fr-order-h {
                    div {
                        h2 #fr-order-h { "Koʻrish tartibi" }
                        p { "Chiqqan vaqti boʻyicha. Raqamlilari — asosiy hikoya, qolgani qoʻshimcha qismlar." }
                    }
                    div.fr-chips role="group" aria-label="Turi" {
                        button.fr-chip type="button" data-fr-f="" aria-pressed="true" { "Hammasi" small.mono { (total) } }
                        @if main_n > 0 && main_n < total { button.fr-chip type="button" data-fr-f="main" aria-pressed="false" { "Asosiy hikoya" small.mono { (main_n) } } }
                        @for (k, n) in GROUPS {
                            @let c = count(k);
                            @if c > 0 && c < total { button.fr-chip type="button" data-fr-f=(k) aria-pressed="false" { (n) small.mono { (c) } } }
                        }
                    }
                }
                ol.fr-line {
                    @for (i, t) in f.titles.iter().enumerate() {
                        @let c = &t.card;
                        @let new_year = c.year != last_year;
                        @let _ = { last_year = c.year; };
                        @let no = if t.main { main_no += 1; Some(main_no) } else { None };
                        li.fr-item.is-main[t.main] data-fr-id=(c.id) data-fr-g=(group(c)) data-fr-main=[t.main.then_some("1")] style={ "--n:" (i.min(20)) } {
                            div.fr-when {
                                @if new_year {
                                    @if let Some(y) = c.year { b.mono { (y) } } @else { b.mono { "?" } }
                                }
                                @if let Some(s) = c.season.as_deref() { small { (label("season", s)) } }
                            }
                            span.fr-dot { @if let Some(n) = no { (n) } }
                            a.fr-card href=(super::layout::anime_href(c.id)) {
                                span.fr-poster.adult[super::gate::sensitive_card(c)] {
                                    @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", false)) } @else { (avatar(None, &c.title, "av-poster")) }
                                }
                                span.fr-body {
                                    b.fr-t { (c.title) }
                                    span.fr-tags {
                                        @if let Some(fm) = c.format.as_deref() { span.fr-tag { (label("format", fm)) } }
                                        @if let Some(e) = c.episodes.filter(|e| *e > 0) { span { (e) " ep" } }
                                        @if c.status.as_deref() == Some("RELEASING") { span.fr-live { "Chiqmoqda" } }
                                        @if c.status.as_deref() == Some("NOT_YET_RELEASED") { span { "Tez kunda" } }
                                    }
                                }
                                span.fr-side {
                                    @if let Some(s) = c.score.filter(|s| *s > 0.0) { span.fr-score { (icon("star", "i-3_5")) (format!("{s:.1}")) } }
                                    // Ro'yxatdagi holati (`app.js`)
                                    span.fr-st data-fr-st hidden {}
                                }
                            }
                        }
                    }
                }
                p.fr-none data-fr-none hidden { "Bu turda anime yoʻq" }
            }
            button.ct-top type="button" data-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
            @if !f.sources.is_empty() {
                section.fr-src aria-labelledby="fr-src-h" {
                    h2 #fr-src-h { "Asl manba" }
                    div.fr-src-row {
                        @for s in &f.sources {
                            div.fr-src-i {
                                span.fr-src-img { @if let Some(v) = s.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", false)) } @else { (avatar(None, &s.title, "av-poster")) } }
                                span.fr-src-t {
                                    b { (s.title) }
                                    small {
                                        @if let Some(fm) = s.format.as_deref() { (label("format", fm)) }
                                        @if let Some(y) = s.year { " · " (y) }
                                        @if let Some(c) = s.chapters.filter(|c| *c > 0) { " · " (c) " bob" }
                                        @if let Some(v) = s.volumes.filter(|v| *v > 0) { " · " (v) " tom" }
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

#[derive(Deserialize, Default)]
pub struct ListQuery {
    #[serde(default)]
    q: String,
}

/// `GET /franchises` — mashhur franshizalar va qidiruv (`X-Fragment: 1` — faqat natijalar, yozish bilan yangilanadi)
pub async fn list(headers: HeaderMap, Query(lq): Query<ListQuery>) -> Response {
    let q: String = lq.q.trim().chars().take(60).collect();
    let searching = q.chars().count() >= 2;
    let hits: Vec<FranchiseHit> = if searching { api::get().search_franchises(&q).await } else { api::get().popular_franchises().await.to_vec() };
    let results = results(&q, searching, &hits);
    if headers.contains_key("x-fragment") {
        let mut r = super::me::html_part(results);
        r.headers_mut().insert(header::VARY, HeaderValue::from_static("X-Fragment"));
        return r;
    }
    layout::page(
        Meta {
            title: "Franshizalar — barcha fasllar va filmlar koʻrish tartibida — Kawaii",
            description: "Anime franshizalari: har bir franshizaning fasllari, filmlari, OVA va maxsus qismlari — chiqqan vaqti boʻyicha koʻrish tartibida.",
            path: "/franchises",
            crumbs: vec![layout::Crumb::here("Franshizalar")],
        },
        html! {
            section.frl {
                div.frl-head {
                    h1 { "Franshizalar" }
                    form.frl-q action="/franchises" method="get" role="search" data-frl {
                        label.fm-search { (icon("search", "i-4_5")) input type="search" name="q" value=(q) placeholder="Franshiza nomi: naruto, titanlar…" aria-label="Franshiza qidirish" autocomplete="off"; }
                    }
                }
                div #frl-res { (results) }
                // Uzun ro'yxatda "Yuqoriga" (`app.js` `[data-top]`)
                button.ct-top type="button" data-top { span.ct-top-ic aria-hidden="true" { (icon("chevron-up", "i-5")) (icon("chevron-up", "i-5 ct-top-gh")) } span { "Yuqoriga" } }
            }
        },
    )
}

fn results(q: &str, searching: bool, hits: &[FranchiseHit]) -> Markup {
    html! {
        h2.frl-cap { @if searching { "«" (q) "» boʻyicha" } @else { "Mashhur franshizalar" } }
        @if hits.is_empty() {
            (super::ui::empty_state("nodes", "Franshiza topilmadi", "Boshqa nom bilan qidirib koʻring — oʻzbekcha yoki asl nomi bilan."))
        } @else {
            div.frl-grid {
                @for (i, h) in hits.iter().enumerate() {
                    a.frl-card href=(href(h.id)) style={ "--n:" (i.min(16)) } {
                        span.frl-stack {
                            span.frl-poster.adult[super::gate::sensitive_card(&h.title)] {
                                @if let Some(v) = h.title.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", false)) } @else { (avatar(None, &h.title.title, "av-poster")) }
                            }
                            span.frl-n.mono { (h.titles) }
                        }
                        span.frl-t {
                            b { (h.title.title) }
                            small { (h.titles) " ta anime" @if let Some(y) = years(h.year_from.map(|y| y as u16), h.year_to.map(|y| y as u16)) { " · " (y) } }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::FranchiseTitle;

    fn card(id: i64, fmt: &str, year: u16, season: &str) -> Card {
        serde_json::from_value(serde_json::json!({ "id": id, "kind": "anime", "format": fmt, "title": format!("T{id}"), "year": year, "season": season, "episodes": 12, "score": 8.0 })).unwrap()
    }

    #[test]
    fn order_numbers_main_story_and_filters_groups() {
        let mut titles = vec![
            FranchiseTitle { card: card(3, "MOVIE", 2015, "SUMMER"), main: false },
            FranchiseTitle { card: card(1, "TV", 2013, "SPRING"), main: true },
            FranchiseTitle { card: card(2, "TV", 2015, "WINTER"), main: true },
        ];
        titles.sort_by_key(|t| api::watch_order(&t.card));
        let f = Franchise { id: 1, main: Default::default(), titles, sources: vec![] };
        let html = render(&f).into_string();
        assert!(html.find("data-fr-id=\"1\"").unwrap() < html.find("data-fr-id=\"2\"").unwrap());
        assert!(html.find("data-fr-id=\"2\"").unwrap() < html.find("data-fr-id=\"3\"").unwrap());
        assert!(html.contains("data-fr-f=\"movie\""));
        assert!(html.contains("<span class=\"fr-dot\">2</span>"));
        assert!(html.contains("3 ta anime"));
    }
}
