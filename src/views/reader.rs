//! O'quvchi (`/manga/{id}/read/{bob}`): sayt paneli yashiriladi, ekranning hammasi — bob.
//!
//! - Tepada: asarga qaytish, nom va "110-bob · 3/24" (bosilsa — mundarija), oldingi/keyingi bob, sozlamalar;
//!   o'qish chizig'i. Pastga aylantirilsa yashirinadi, tepaga — chiqadi, o'rtaga bosilsa — almashadi.
//! - Manga/manhwa: lenta (vertikal, manhwa uchun standart) yoki sahifalab (manga uchun standart; chap/o'ng zonalar,
//!   klaviatura, o'ngdan chapga yo'nalish). Ranobe: matn — shrift, o'lcham, qator oralig'i, kenglik, fon.
//! - Pastda: sahifa surgichi, bob oxirida — keyingi bob kartasi va shu bob izohlari (`comments.episode_id`).
//! - Mundarija: qidiruv, tomlar bo'yicha, o'qilganlar belgilanadi. Sozlamalar va qayerda qolgani — brauzerda
//!   (`app.js` `[data-reader]`).

use axum::extract::Path;
use axum::http::HeaderMap;
use axum::response::Response;
use maud::{Markup, html};

use super::anime;
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, Title};
use crate::chapters::{self, Chapter, ChapterLite, label};
use crate::kinds::Kind;

pub fn href(title_id: i64, number: f64) -> String {
    format!("{}/read/{}", anime::href(title_id), label(number))
}

pub async fn handler(Path((key, num)): Path<(String, String)>, headers: HeaderMap) -> Response {
    let (Some(id), Ok(number)) = (anime::parse_id(&key), num.parse::<f64>()) else {
        return layout::not_found();
    };
    let Some(db) = crate::db::get() else { return layout::not_found() };
    let t = match api::get().title(id).await {
        Ok(t) => t,
        Err(api::Error::NotFound) => return layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("o'quvchi {id}: kawaii-api ishlamayapti: {e}");
            return anime::unavailable();
        }
    };
    let why = super::gate::reasons(&t);
    if !why.is_empty() && super::gate::access(&headers) != super::gate::Access::Allowed {
        return super::gate::page(&t, &why, &super::gate::access(&headers), &anime::href(id));
    }
    let (list, ch) = tokio::join!(chapters::list(db, id), chapters::get(db, id, number));
    let Some(ch) = ch else { return layout::not_found() };
    let total = crate::social::comments_total(db, id, Some(ch.id)).await;
    layout::page(
        Meta {
            title: &format!("{} — {}-bob — Kawaii", t.title, label(ch.number)),
            description: &format!("{} — {}-bob oʻzbek tilida", t.title, label(ch.number)),
            path: &href(id, ch.number),
            crumbs: vec![layout::Crumb::link(t.title.clone(), anime::href(id)), layout::Crumb::here(format!("{}-bob", label(ch.number)))],
        },
        render(&t, &ch, &list, total),
    )
}

/// Bob nomi: "110-bob" yoki "110-bob: Yolg'iz o'yinchi".
fn chapter_name(n: f64, name: Option<&str>) -> String {
    match name.filter(|s| !s.trim().is_empty()) {
        Some(s) => format!("{}-bob: {s}", label(n)),
        None => format!("{}-bob", label(n)),
    }
}

pub fn render(t: &Title, ch: &Chapter, list: &[ChapterLite], comments: i64) -> Markup {
    let kind = Kind::of(t);
    let pos = list.iter().position(|c| c.id == ch.id);
    let prev = pos.and_then(|i| i.checked_sub(1)).and_then(|i| list.get(i));
    let next = pos.and_then(|i| list.get(i + 1));
    let text = kind.is_text() || (ch.pages.is_empty() && ch.body.is_some());
    // Manhwa/manhua — lenta, manga — sahifalab (foydalanuvchi o'zgartirsa — brauzerda saqlanadi)
    let mode = if matches!(kind, Kind::Manhwa | Kind::Manhua) { "scroll" } else { "paged" };
    let back = anime::href(t.id);
    let pages = ch.pages.len();
    html! {
        div.rdr data-reader data-title=(t.id) data-ch=(label(ch.number)) data-text[text] data-mode=(mode) data-pages=(pages) {
            header.rdr-top {
                a.rdr-btn href=(back) aria-label="Asarga qaytish" title="Asarga qaytish" { (icon("chevron-left", "i-5")) }
                button.rdr-where type="button" data-rdr-open="toc" aria-label="Mundarija" {
                    b { (t.title) }
                    span {
                        (chapter_name(ch.number, ch.name.as_deref()))
                        @if !text && pages > 0 { span.rdr-pgn { " · " span data-rdr-pg { "1" } "/" (pages) } }
                    }
                    (icon("chevron-down", "i-4"))
                }
                div.rdr-tools {
                    @match prev {
                        Some(p) => { a.rdr-btn href=(href(t.id, p.number)) aria-label="Oldingi bob" title="Oldingi bob" data-rdr-prev { (icon("chevron-left", "i-5")) } }
                        None => { span.rdr-btn.is-off aria-hidden="true" { (icon("chevron-left", "i-5")) } }
                    }
                    @match next {
                        Some(n) => { a.rdr-btn href=(href(t.id, n.number)) aria-label="Keyingi bob" title="Keyingi bob" data-rdr-next { (icon("chevron-right", "i-5")) } }
                        None => { span.rdr-btn.is-off aria-hidden="true" { (icon("chevron-right", "i-5")) } }
                    }
                    button.rdr-btn type="button" data-rdr-open="set" aria-label="Sozlamalar" title="Sozlamalar" { (icon("settings", "i-5")) }
                }
                i.rdr-bar aria-hidden="true" { i data-rdr-bar {} }
            }

            main.rdr-stage data-rdr-stage {
                @if text {
                    article.rdr-text {
                        h1 { (chapter_name(ch.number, ch.name.as_deref())) }
                        @if let Some(b) = &ch.body { div.rdr-body { (crate::rich::render(b)) } }
                    }
                } @else {
                    h1.sr-only { (t.title) " — " (chapter_name(ch.number, ch.name.as_deref())) }
                    div.rdr-pages {
                        @for (i, p) in ch.pages.iter().enumerate() {
                            figure.rdr-pg.is-on[i == 0] data-i=(i) {
                                img src=(p.url) alt={ (i + 1) "-sahifa" } width=[(p.w > 0).then_some(p.w)] height=[(p.h > 0).then_some(p.h)]
                                    decoding="async" loading=(if i < 3 { "eager" } else { "lazy" }) draggable="false";
                            }
                        }
                    }
                    // Sahifalab rejimida: chap/o'ng chekka — oldingi/keyingi sahifa, o'rta — panelni yashirish/ko'rsatish
                    button.rdr-zone.rdr-zone-l type="button" data-rdr-zone="-1" tabindex="-1" aria-label="Oldingi sahifa" {}
                    button.rdr-zone.rdr-zone-r type="button" data-rdr-zone="1" tabindex="-1" aria-label="Keyingi sahifa" {}
                }
            }

            section.rdr-end aria-label="Bob tugadi" {
                p.rdr-end-cap { (chapter_name(ch.number, ch.name.as_deref())) " tugadi" @if let Some(tm) = &ch.team { " · tarjima: " b { (tm) } } }
                @match next {
                    Some(n) => {
                        a.rdr-next href=(href(t.id, n.number)) {
                            span { small { "Keyingi bob" } b { (chapter_name(n.number, n.name.as_deref())) } }
                            (icon("chevron-right", "i-6"))
                        }
                    }
                    None => {
                        div.rdr-next.is-last {
                            span { small { "Bu oxirgi bob" } b { "Yangi bob chiqqanda xabar beramiz" } }
                            button.btn-ghost type="button" data-list-quick=(t.id) data-mark={ "saved:" (t.id) } aria-pressed="false" { (icon("bookmark", "i-5")) span { "Saqlash" } }
                        }
                    }
                }
                div.rdr-end-acts {
                    a.btn-ghost href=(back) { (icon("book", "i-5")) span { "Asar sahifasi" } }
                    button.btn-ghost type="button" data-rdr-open="toc" { (icon("list", "i-5")) span { "Mundarija" } }
                }
                // Shu bob izohlari (asar izohlari jadvalida, `episode` = bob id)
                section.ep-cm.cm-disc #comments data-more-scope aria-labelledby="h-rdr-cm" {
                    div.cm-disc-head { h2 #h-rdr-cm { "Bob muhokamasi" @if comments > 0 { " " span.sec-count { (comments) } } } }
                    (anime::composer(&format!("{back}/comments"), "Shu bob haqida fikringiz…", None, Some(ch.id)))
                    div.cm-list data-more-list data-lazy={ (back) "/comments?page=1&episode=" (ch.id) } data-lazy-empty="Hali izoh yoʻq — birinchi boʻlib yozing." {}
                }
            }

            // Pastki panel: oldingi bob, sahifa surgichi, keyingi bob
            nav.rdr-foot aria-label="Bob boshqaruvi" {
                @match prev {
                    Some(p) => { a.rdr-btn href=(href(t.id, p.number)) aria-label="Oldingi bob" { (icon("chevron-left", "i-5")) } }
                    None => { span.rdr-btn.is-off aria-hidden="true" { (icon("chevron-left", "i-5")) } }
                }
                @if !text && pages > 1 {
                    label.rdr-seek {
                        span.sr-only { "Sahifa" }
                        input type="range" min="1" max=(pages) value="1" step="1" data-rdr-seek;
                        span.mono { span data-rdr-pg { "1" } "/" (pages) }
                    }
                } @else {
                    span.rdr-seek.mono { span data-rdr-pct { "0" } "%" }
                }
                @match next {
                    Some(n) => { a.rdr-btn href=(href(t.id, n.number)) aria-label="Keyingi bob" { (icon("chevron-right", "i-5")) } }
                    None => { span.rdr-btn.is-off aria-hidden="true" { (icon("chevron-right", "i-5")) } }
                }
            }

            div.rdr-scrim data-rdr-close hidden {}
            (toc(t, ch, list))
            (settings(text))
        }
    }
}

/// Mundarija: qidiruv, tomlar bo'yicha guruhlar, hozirgisi belgilangan; o'qilganlar — JS (brauzer xotirasi).
fn toc(t: &Title, ch: &Chapter, list: &[ChapterLite]) -> Markup {
    let mut groups: Vec<(Option<i32>, Vec<&ChapterLite>)> = Vec::new();
    for c in list.iter().rev() {
        match groups.last_mut() {
            Some((v, items)) if *v == c.volume => items.push(c),
            _ => groups.push((c.volume, vec![c])),
        }
    }
    html! {
        aside.rdr-sheet.rdr-toc data-rdr-sheet="toc" aria-label="Mundarija" hidden {
            div.rdr-sheet-h {
                h2 { "Mundarija" " " span.sec-count { (list.len()) } }
                button.rdr-btn type="button" data-rdr-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            label.rdr-find {
                (icon("search", "i-4"))
                input type="search" placeholder="Bob raqami yoki nomi…" autocomplete="off" aria-label="Bob qidirish" data-rdr-find;
            }
            div.rdr-toc-list {
                @for (v, items) in &groups {
                    div.rdr-vol {
                        @if let Some(v) = v { p.rdr-vol-h { (v) "-tom" } }
                        @for c in items {
                            a.rdr-ch.is-on[c.id == ch.id] href=(href(t.id, c.number)) data-ch=(label(c.number)) aria-current=[(c.id == ch.id).then_some("page")] {
                                span.rdr-ch-n.mono { (label(c.number)) }
                                span.rdr-ch-b {
                                    b { (c.name.as_deref().filter(|s| !s.is_empty()).map_or_else(|| format!("{}-bob", label(c.number)), str::to_string)) }
                                    small { @if let Some(tm) = &c.team { (tm) " · " } (crate::fmt::ago_dt(c.created_at)) }
                                }
                                i.rdr-ch-read aria-hidden="true" { (icon("check", "i-4")) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Sozlamalar: manga — rejim, yo'nalish, kenglik, oraliq, fon; ranobe — shrift, o'lcham, qator oralig'i, kenglik, fon.
fn settings(text: bool) -> Markup {
    let seg = |key: &str, items: &[(&str, &str)]| html! {
        div.rdr-seg role="radiogroup" data-rdr-set=(key) {
            @for (v, name) in items { button type="button" role="radio" aria-checked="false" data-v=(v) { (name) } }
        }
    };
    html! {
        aside.rdr-sheet.rdr-set data-rdr-sheet="set" aria-label="Sozlamalar" hidden {
            div.rdr-sheet-h {
                h2 { "Sozlamalar" }
                button.rdr-btn type="button" data-rdr-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            @if text {
                div.rdr-opt { span { "Shrift" } (seg("font", &[("serif", "Serif"), ("sans", "Sans")])) }
                div.rdr-opt { span { "Oʻlcham" } input type="range" min="15" max="26" step="1" data-rdr-range="fs" aria-label="Shrift oʻlchami"; }
                div.rdr-opt { span { "Qator oraligʻi" } input type="range" min="14" max="22" step="1" data-rdr-range="lh" aria-label="Qator oraligʻi"; }
                div.rdr-opt { span { "Kenglik" } input type="range" min="520" max="900" step="20" data-rdr-range="tw" aria-label="Matn kengligi"; }
                div.rdr-opt { span { "Fon" } (seg("bg", &[("dark", "Qora"), ("sepia", "Sepiya"), ("light", "Oq")])) }
            } @else {
                div.rdr-opt { span { "Rejim" } (seg("mode", &[("scroll", "Lenta"), ("paged", "Sahifalab")])) }
                div.rdr-opt data-rdr-only="paged" { span { "Yoʻnalish" } (seg("dir", &[("ltr", "Chapdan oʻngga"), ("rtl", "Oʻngdan chapga")])) }
                div.rdr-opt data-rdr-only="scroll" { span { "Kenglik" } input type="range" min="40" max="100" step="5" data-rdr-range="pw" aria-label="Sahifa kengligi"; }
                div.rdr-opt data-rdr-only="scroll" { span { "Sahifalar orasi" } (seg("gap", &[("0", "Yoʻq"), ("1", "Bor")])) }
                div.rdr-opt { span { "Fon" } (seg("bg", &[("dark", "Qora"), ("gray", "Kulrang"), ("light", "Oq")])) }
            }
            p.rdr-keys { "Klaviatura: " kbd { "←" } " " kbd { "→" } " sahifa, " kbd { "M" } " mundarija, " kbd { "F" } " toʻliq ekran" }
        }
    }
}
