//! Tezkor qidiruv (`GET /search/quick?q=&t=`): yuqori paneldagi qidiruv oynasi uchun HTML bo'lak. `t` — nima
//! qidirilishi (oynadagi tablar): animelar, fandublar, studiyalar, personajlar, odamlar, franshizalar, nashriyotlar
//! (kawaii-api) va foydalanuvchilar (Kawaii ID). Enter bosilsa forma katalogga (`/catalog?q=`) o'tadi; bu bo'lak faqat
//! yozish paytidagi takliflar.

use axum::extract::Query;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::anime::{avatar, href, img};
use super::icons::icon;
use crate::api::{self, Card, FandubLite, FranchiseHit, PersonHit, StudioCard};
use crate::auth::UserHit;
use crate::fmt::label;

/// Oynadagi tablar: (kalit, nom). Birinchisi — standart.
pub const TABS: &[(&str, &str)] = &[
    ("anime", "Asarlar"),
    ("fandub", "Fandublar"),
    ("studio", "Studiyalar"),
    ("character", "Personajlar"),
    ("person", "Odamlar"),
    ("franchise", "Franshizalar"),
    ("publisher", "Nashriyotlar"),
    ("user", "Foydalanuvchilar"),
];

#[derive(Deserialize)]
pub struct QuickQuery {
    q: Option<String>,
    t: Option<String>,
}

pub async fn quick(Query(q): Query<QuickQuery>) -> Response {
    let tab = q
        .t
        .as_deref()
        .and_then(|t| TABS.iter().find(|x| x.0 == t))
        .unwrap_or(&TABS[0]);
    let q =
        q.q.unwrap_or_default()
            .trim()
            .chars()
            .take(100)
            .collect::<String>();
    let body = if q.chars().count() < 2 {
        hint(tab.0)
    } else {
        match tab.0 {
            "anime" => {
                let r = api::get().quick_search(&q).await;
                titles(&q, &r.titles.data)
            }
            "fandub" => {
                let r = api::get().quick_search(&q).await;
                fandubs(&q, &r.fandubs.data)
            }
            "studio" => {
                let r = api::get().studios(&q, "titles", "studio", 1, 8).await;
                studios(&q, r.map(|l| l.data).unwrap_or_default().as_slice())
            }
            "publisher" => {
                let r = api::get().studios(&q, "titles", "publisher", 1, 8).await;
                studios(&q, r.map(|l| l.data).unwrap_or_default().as_slice())
            }
            "character" => people(&q, &api::get().search_people(&q).await.characters, "/character/"),
            "person" => people(&q, &api::get().search_people(&q).await.people, "/person/"),
            "franchise" => franchises(&q, &api::get().franchises(&q).await),
            "user" => users(&q, &crate::auth::search_users(&q).await),
            _ => soon(tab.1),
        }
    };
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=60"),
    );
    (h, body.into_string()).into_response()
}

fn catalog_link(q: &str) -> String {
    let enc: String = form_urlencoded::byte_serialize(q.as_bytes()).collect();
    format!("/catalog?q={enc}")
}

/// Hali hech narsa yozilmagan: nima qidirish mumkinligi va kengaytirilgan qidiruv (katalog) havolasi.
fn hint(tab: &str) -> Markup {
    let (text, link) = match tab {
        "fandub" => ("Fandub nomini yozing — barcha jamoalar roʻyxati", ("/fandubs", "fandublar sahifasida")),
        "studio" => ("Studiya nomini yozing — masalan, MAPPA yoki ufotable", ("/studios", "studiyalar sahifasida")),
        "publisher" => ("Nashriyot nomini yozing — masalan, Shueisha yoki Kodansha", ("/studios", "studiyalar sahifasida")),
        "character" => ("Personaj ismini yozing — masalan, Gojo yoki Frieren", ("/catalog", "katalogda")),
        "person" => ("Seiyuu, rejissyor yoki muallif ismini yozing", ("/catalog", "katalogda")),
        "franchise" => ("Franshiza nomini yozing — barcha fasllar va filmlar bitta qatorda", ("/catalog", "katalogda")),
        "user" => ("Foydalanuvchi ismi yoki @username", ("/catalog", "katalogda")),
        _ => ("Kengaytirilgan qidiruv — janr, yil, format va boshqa filtrlar bilan", ("/catalog", "katalogda")),
    };
    html! {
        div.qs-hint {
            span.qs-hint-ic { (icon("search", "i-5")) }
            p { (text) " — " a href=(link.0) { (link.1) } }
        }
    }
}

fn soon(name: &str) -> Markup {
    html! {
        div.qs-hint {
            span.qs-hint-ic { (icon("clock", "i-5")) }
            p { b { (name) } " boʻyicha qidiruv tez orada ishga tushadi" }
        }
    }
}

fn empty(q: &str) -> Markup {
    html! { div.qs-empty { span.qs-hint-ic { (icon("search", "i-5")) } p { "«" (q) "» boʻyicha hech narsa topilmadi" } } }
}

/// Pastki qator: katalogdagi to'liq natijalar (Enter bilan ham).
fn all_link(q: &str) -> Markup {
    html! {
        a.qs-all href=(catalog_link(q)) {
            span.qs-all-txt { "Barcha natijalar" small { "«" (q) "» — katalogda, filtrlar bilan" } }
            span.qs-all-go { kbd { "Enter" } (icon("chevron-right", "i-4")) }
        }
    }
}

fn titles(q: &str, titles: &[Card]) -> Markup {
    html! {
        @if titles.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for c in titles {
                    a.qs-item href=(href(c.id)) {
                        span.qs-poster.adult[super::gate::sensitive_card(c)] {
                            @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", false)) } @else { (avatar(None, &c.title, "av-poster")) }
                        }
                        span.qs-body {
                            span.qs-name { (c.title) }
                            span.qs-meta {
                                @if let Some(f) = &c.format { span.qs-chip { (label("format", f)) } }
                                @if let Some(y) = c.year { span { (y) } }
                                @if let Some(n) = c.chapters { span { (n) " bob" } }
                            }
                        }
                        @if let Some(s) = c.score { span.qs-score { (icon("star", "i-3_5")) (format!("{s:.1}")) } }
                    }
                }
            }
        }
        (all_link(q))
    }
}

fn fandubs(q: &str, fandubs: &[FandubLite]) -> Markup {
    html! {
        @if fandubs.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for f in fandubs {
                    a.qs-item href={ "/fandub/" (f.slug) } {
                        (avatar(f.logo.as_ref(), &f.name, "av-qs"))
                        span.qs-body {
                            span.qs-name { (f.name) @if f.verified { (icon("verified", "i-4 t-p")) } }
                            span.qs-meta { span { (f.titles) " ta anime" } }
                        }
                    }
                }
            }
        }
    }
}

/// Personajlar yoki odamlar (`base` — sahifa yo'li: `/character/` yoki `/person/`).
fn people(q: &str, list: &[PersonHit], base: &str) -> Markup {
    html! {
        @if list.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for p in list {
                    a.qs-item href={ (base) (p.id) } {
                        (avatar(p.image.as_ref(), &p.name, "av-qs"))
                        span.qs-body {
                            span.qs-name { (p.name) }
                            @if let Some(n) = p.name_native.as_deref().filter(|n| !n.is_empty()) { span.qs-meta { span { (n) } } }
                        }
                    }
                }
            }
        }
    }
}

/// Franshizalar: franshiza sahifasiga (ko'rish tartibi) olib boradi; mangalar franshizasi — ko'rsatilmaydi.
fn franchises(q: &str, list: &[FranchiseHit]) -> Markup {
    let list: Vec<&FranchiseHit> = list.iter().filter(|f| f.title.kind == "anime").collect();
    html! {
        @if list.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for f in list {
                    a.qs-item href=(super::franchise::href(f.id)) {
                        span.qs-poster.adult[super::gate::sensitive_card(&f.title)] {
                            @if let Some(v) = f.title.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", false)) } @else { (avatar(None, &f.title.title, "av-poster")) }
                        }
                        span.qs-body {
                            span.qs-name { (f.title.title) }
                            span.qs-meta {
                                span.qs-chip { (f.titles) " ta anime" }
                                @match (f.year_from, f.year_to) {
                                    (Some(a), Some(b)) if a != b => { span { (a) "–" (b) } }
                                    (Some(a), _) => { span { (a) } }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Foydalanuvchilar (Kawaii ID): avatar ramkasi bilan, profil sahifasiga.
fn users(q: &str, list: &[UserHit]) -> Markup {
    html! {
        @if list.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for u in list {
                    a.qs-item href={ "/u/" (u.username) } {
                        (super::ui::id_avatar(u.avatar_url.as_deref(), u.frame_url.as_deref(), u.frame_wide, &u.display_name, "qs-user"))
                        span.qs-body {
                            span.qs-name { (u.display_name) }
                            span.qs-meta { span { "@" (u.username) } span.qs-chip { (u.level) "-daraja" } }
                        }
                    }
                }
            }
        }
    }
}

fn studios(q: &str, list: &[StudioCard]) -> Markup {
    html! {
        @if list.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for s in list {
                    a.qs-item href={ "/studio/" (s.id) } {
                        (super::studio::logo(s.logo.as_ref(), &s.name, "qs-st", false))
                        span.qs-body {
                            span.qs-name { (s.name) }
                            span.qs-meta { span { (s.titles) " ta anime" } }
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

    #[test]
    fn renders_titles_fandubs_and_catalog_link() {
        let t = vec![Card {
            id: 4847,
            title: "Naruto".into(),
            kind: "manga".into(),
            format: Some("MANGA".into()),
            year: Some(2002),
            chapters: Some(700),
            score: Some(8.03),
            ..Default::default()
        }];
        let f = vec![FandubLite {
            id: 2,
            slug: "anibla".into(),
            name: "Anibla".into(),
            titles: 119,
            ..Default::default()
        }];
        let html = titles("naru to", &t).into_string();
        for s in ["/manga/4847", "Naruto", "Manga", "2002", "700 bob", "8.0", "/catalog?q=naru+to"] {
            assert!(html.contains(s), "yo'q: {s}");
        }
        let html = fandubs("anib", &f).into_string();
        for s in ["/fandub/anibla", "119 ta anime"] {
            assert!(html.contains(s), "yo'q: {s}");
        }
        assert!(titles("xyz", &[]).into_string().contains("hech narsa topilmadi"));
    }
}
