//! Tezkor qidiruv (`GET /search/quick?q=&t=`): yuqori paneldagi qidiruv oynasi uchun HTML bo'lak. `t` — nima
//! qidirilishi (oynadagi tablar): asarlar (manga, manhwa, manhua, ranobe), personajlar, mualliflar, nashriyotlar
//! (kawaii-api) va foydalanuvchilar (Kawaii ID). Personaj va odam sahifalari — anime.kawaii.uz'da. Enter bosilsa forma katalogga (`/catalog?q=`) o'tadi; bu bo'lak faqat
//! yozish paytidagi takliflar.

use axum::extract::Query;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::title::{avatar, href, img};
use super::icons::icon;
use crate::api::{self, Card, PersonHit, StudioCard};
use crate::auth::UserHit;
use crate::fmt::label;

/// Oynadagi tablar: (kalit, nom). Birinchisi — standart.
pub const TABS: &[(&str, &str)] = &[
    ("title", "Asarlar"),
    ("character", "Personajlar"),
    ("person", "Mualliflar"),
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
            "title" => {
                let enc: String = form_urlencoded::byte_serialize(q.as_bytes()).collect();
                let r = api::get().titles(&format!("kind=manga&limit=8&sort=popularity&q={enc}")).await;
                titles(&q, r.map(|l| l.data.clone()).unwrap_or_default().as_slice())
            }
            "publisher" => {
                let r = api::get().studios(&q, "titles", "publisher", 1, 8).await;
                studios(&q, r.map(|l| l.data).unwrap_or_default().as_slice())
            }
            "character" => people(&q, &api::get().search_people(&q).await.characters, "/character/"),
            "person" => people(&q, &api::get().search_people(&q).await.people, "/person/"),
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
        "publisher" => ("Nashriyot nomini yozing — masalan, Shueisha yoki Kodansha", ("/catalog", "katalogda")),
        "character" => ("Personaj ismini yozing — masalan, Luffy yoki Frieren", ("/catalog", "katalogda")),
        "person" => ("Mangaka yoki yozuvchi ismini yozing — masalan, Eiichiro Oda", ("/catalog", "katalogda")),
        "user" => ("Foydalanuvchi ismi yoki @username", ("/catalog", "katalogda")),
        _ => ("Kengaytirilgan qidiruv — tur, janr, yil va boshqa filtrlar bilan", ("/catalog", "katalogda")),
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

/// Personajlar yoki odamlar (`base` — anime saytidagi sahifa yo'li: `/character/` yoki `/person/`).
fn people(q: &str, list: &[PersonHit], base: &str) -> Markup {
    html! {
        @if list.is_empty() { (empty(q)) } @else {
            div.qs-list {
                @for p in list {
                    a.qs-item href={ (super::layout::ANIME_URL) (base) (p.id) } data-no-spa {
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
                    a.qs-item href={ "/catalog?studio=" (s.id) } {
                        (avatar(s.logo.as_ref(), &s.name, "av-qs"))
                        span.qs-body {
                            span.qs-name { (s.name) }
                            span.qs-meta { span { "Nashriyot" } }
                        }
                    }
                }
            }
        }
    }
}

