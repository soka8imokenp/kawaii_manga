//! O'quvchi (`/manga/{id}/read/{bob}[?team=]`): sayt paneli yashiriladi, ekranning hammasi — bob.
//!
//! - Tepa panel: asarga qaytish, asar nomi (asl va o'zbekcha) va "1-tom 3-bob"; o'rtada oldingi bob, "Mundarija"
//!   va keyingi bob; o'ngda — ro'yxatga qo'shish, eslatmalar, shikoyat, sozlamalar. Pastga aylantirilsa yashirinadi.
//! - Pastki qator: "Sahifa 3 / 8" va o'qish chizig'i (sozlamalarda yashirish mumkin).
//! - Rejimlar: gorizontal (sahifalab; chap/o'ng yarmi — oldingi/keyingi), vertikal (oraliq bilan) va lenta
//!   (oraliqsiz). Mavzu, almashish zonasi, sig'dirish, kichik rasmlarni kattalashtirish, yorqinlik, konteyner
//!   kengligi, tezkor tugmalar — brauzerda saqlanadi (`app.js` `[data-reader]`). Ranobe: matn sozlamalari.
//! - Bob oxiri: kim tarjima qilgani, "Rahmat" va tarjima bahosi, keyingi bob, bob muhokamasi.
//! - Yozish yo'llari: `POST /reader/thanks`, `/reader/rate`, `/reader/notes`, `/reader/report`; holat —
//!   `GET /reader/state?ch=`.

use axum::Json;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use maud::{Markup, html};
use serde::Deserialize;
use serde_json::json;

use super::anime;
use super::icons::icon;
use super::layout::{self, Meta};
use super::me::{err, writer};
use crate::api::{self, Title};
use crate::chapters::{self, Chapter, ChapterLite, REPORT_REASONS, label};
use crate::kinds::Kind;

pub fn href(title_id: i64, number: f64) -> String {
    format!("{}/read/{}", anime::href(title_id), label(number))
}

/// Jamoa tanlangan bob manzili (bir bobni bir nechta jamoa tarjima qilgan bo'lsa).
fn href_team(title_id: i64, number: f64, team: Option<&str>, many: bool) -> String {
    match team.filter(|_| many) {
        Some(t) => format!("{}?team={}", href(title_id, number), form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>()),
        None => href(title_id, number),
    }
}

#[derive(Deserialize)]
pub struct ReadQuery {
    team: Option<String>,
}

pub async fn handler(Path((key, num)): Path<(String, String)>, Query(q): Query<ReadQuery>, headers: HeaderMap) -> Response {
    let (Some(id), Ok(number)) = (anime::parse_id(&key), num.parse::<f64>()) else {
        return layout::not_found();
    };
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
    // Baza yo'q (sinov nusxasi) — namuna boblar
    let (list, ch, total) = match crate::db::get() {
        Some(db) => {
            let (list, ch) = tokio::join!(chapters::list(db, id), chapters::get(db, id, number, q.team.as_deref()));
            let total = match &ch {
                Some(c) => crate::social::comments_total(db, id, Some(c.id)).await,
                None => 0,
            };
            (list, ch, total)
        }
        None => (chapters::demo_list(id), chapters::demo_get(id, number).await, 0),
    };
    let Some(ch) = ch else { return layout::not_found() };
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

/// "3-bob" yoki "3-bob: Tizim".
fn chapter_name(n: f64, name: Option<&str>) -> String {
    match name.filter(|s| !s.trim().is_empty()) {
        Some(s) => format!("{}-bob: {s}", label(n)),
        None => format!("{}-bob", label(n)),
    }
}

/// "1-tom 3-bob" (tom bo'lmasa — faqat bob).
fn where_label(volume: Option<i32>, n: f64) -> String {
    match volume {
        Some(v) => format!("{v}-tom {}-bob", label(n)),
        None => format!("{}-bob", label(n)),
    }
}

/// Bir jamoa ichida oldingi va keyingi bob (shu jamoada yo'q bo'lsa — istalgan jamoaniki).
fn neighbours<'a>(list: &'a [ChapterLite], ch: &Chapter) -> (Option<&'a ChapterLite>, Option<&'a ChapterLite>) {
    let same = |c: &&ChapterLite| c.team == ch.team;
    let prev = list.iter().filter(|c| c.number < ch.number).filter(same).next_back().or_else(|| list.iter().filter(|c| c.number < ch.number).next_back());
    let next = list.iter().filter(|c| c.number > ch.number).find(same).or_else(|| list.iter().find(|c| c.number > ch.number));
    (prev, next)
}

pub fn render(t: &Title, ch: &Chapter, list: &[ChapterLite], comments: i64) -> Markup {
    let kind = Kind::of(t);
    let teams: Vec<&str> = list.iter().filter_map(|c| c.team.as_deref()).fold(Vec::new(), |mut v, x| {
        if !v.contains(&x) {
            v.push(x);
        }
        v
    });
    let many = teams.len() > 1;
    let (prev, next) = neighbours(list, ch);
    let text = kind.is_text() || (ch.pages.is_empty() && ch.body.is_some());
    // Manhwa/manhua — lenta, manga — gorizontal (foydalanuvchi o'zgartirsa — brauzerda saqlanadi)
    let mode = if matches!(kind, Kind::Manhwa | Kind::Manhua) { "strip" } else { "paged" };
    let back = anime::href(t.id);
    let pages = ch.pages.len();
    let original = ["en", "ja-Latn"].iter().filter_map(|l| t.titles.get(*l)).find(|v| **v != t.title);
    let nav = |c: Option<&ChapterLite>, dir: &str, ic: &str, aria: &str| match c {
        Some(c) => html! { a.rdr-btn href=(href_team(t.id, c.number, c.team.as_deref(), many)) aria-label=(aria) title=(aria) data-rdr-chap=(dir) { (icon(ic, "i-5")) } },
        None => html! { span.rdr-btn.is-off aria-hidden="true" { (icon(ic, "i-5")) } },
    };
    html! {
        div.rdr data-reader data-title=(t.id) data-ch=(label(ch.number)) data-chid=(ch.id) data-text[text] data-mode=(mode) data-pages=(pages)
            data-tname=(t.title) data-cname=(chapter_name(ch.number, ch.name.as_deref()))
            data-poster=[t.images.poster.as_ref().and_then(|p| p.small()).map(|v| v.url.as_str())] {
            header.rdr-top {
                div.rdr-l {
                    a.rdr-btn href=(back) aria-label="Asarga qaytish" title="Asarga qaytish" { (icon("chevron-left", "i-5")) }
                    a.rdr-name href={ (back) "#chapters" } {
                        @if let Some(o) = original { small { (o) } }
                        b { (t.title) }
                        span { (where_label(ch.volume, ch.number)) }
                    }
                }
                div.rdr-c {
                    (nav(prev, "prev", "chevron-left", "Oldingi bob"))
                    button.rdr-where type="button" data-rdr-open="toc" {
                        b { "Mundarija" }
                        span { (where_label(ch.volume, ch.number)) }
                    }
                    (nav(next, "next", "chevron-right", "Keyingi bob"))
                }
                div.rdr-r {
                    // Ro'yxatga qo'shish (asar sahifasidagi bilan bir xil menyu)
                    div.ls-pick.rdr-ls data-list=(t.id) {
                        button.rdr-btn.ls-btn type="button" aria-haspopup="menu" aria-expanded="false" aria-label="Roʻyxatga qoʻshish" title="Roʻyxatga qoʻshish" {
                            (icon("bookmark", "i-5")) span.ls-t.sr-only { "Roʻyxatga" }
                        }
                        div.ls-menu.ls-panel role="menu" {
                            p.ls-head { "Roʻyxatga qoʻshish" }
                            @for (key, name) in &crate::lists::STATUSES {
                                button type="button" role="menuitemradio" aria-checked="false" data-st=(key) { i.ls-dot.(format!("st-{key}")) {} (name) }
                            }
                            button.ls-rm type="button" role="menuitem" data-st="" hidden { (icon("x", "i-4")) "Roʻyxatdan olib tashlash" }
                        }
                    }
                    button.rdr-btn type="button" data-rdr-open="notes" aria-label="Eslatmalar" title="Eslatmalar" { (icon("note", "i-5")) }
                    button.rdr-btn type="button" data-rdr-open="report" aria-label="Shikoyat" title="Xato haqida xabar berish" { (icon("warning", "i-5")) }
                    button.rdr-btn type="button" data-rdr-open="set" aria-label="Sozlamalar" title="Sozlamalar" { (icon("settings", "i-5")) }
                }
            }

            main.rdr-stage data-rdr-stage {
                @if text {
                    article.rdr-text {
                        h1 { (chapter_name(ch.number, ch.name.as_deref())) }
                        @if let Some(b) = &ch.body {
                            div.rdr-body {
                                @if t.id == crate::local_ranobe::VIVARIUM_ID {
                                    (maud::PreEscaped(b.as_str()))
                                } @else {
                                    (crate::rich::render(b))
                                }
                            }
                        }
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
                }
            }

            section.rdr-end aria-label="Bob tugadi" {
                // Kim tarjima qilgani, rahmat va baho
                div.rdr-team {
                    div.rdr-team-h {
                        span.rdr-team-av { (icon("users", "i-5")) }
                        span { small { "Bob ustida ishladi" } b { (ch.team.as_deref().unwrap_or("Kawaii")) } }
                    }
                    div.rdr-team-acts {
                        button.rdr-thx type="button" data-rdr-thanks aria-pressed="false" {
                            (icon("heart", "i-5")) span { "Rahmat aytish" } span.mono data-rdr-thanks-n { "0" }
                        }
                        div.rdr-rate {
                            span.rdr-rate-t { "Tarjimani baholash" small data-rdr-rate-sum { "Hali baho yoʻq" } }
                            div.rdr-stars role="radiogroup" aria-label="Tarjima bahosi" {
                                @for n in 1..=5 { button type="button" role="radio" aria-checked="false" aria-label={ (n) " ball" } data-rdr-rate=(n) { (icon("star", "i-5")) } }
                            }
                        }
                    }
                }
                @match next {
                    Some(n) => {
                        a.rdr-next href=(href_team(t.id, n.number, n.team.as_deref(), many)) {
                            span { small { "Keyingi bob" } b { (chapter_name(n.number, n.name.as_deref())) } }
                            (icon("chevron-right", "i-6"))
                        }
                    }
                    None => {
                        div.rdr-next.is-last {
                            span { small { "Bu oxirgi bob" } b { "Yangi bob chiqqanda xabar beramiz" } }
                        }
                    }
                }
                // Shu bob izohlari (asar izohlari jadvalida, `episode` = bob id)
                section.ep-cm.cm-disc #comments data-more-scope aria-labelledby="h-rdr-cm" {
                    div.cm-disc-head {
                        h2 #h-rdr-cm { "Bob muhokamasi" @if comments > 0 { " " span.sec-count { (comments) } } }
                        a.rdr-rules href="/rules" { "Qoidalar" }
                    }
                    (anime::composer(&format!("{back}/comments"), "Izoh yozing…", None, Some(ch.id)))
                    div.cm-list data-more-list data-lazy={ (back) "/comments?page=1&episode=" (ch.id) } data-lazy-empty="Hali izoh yoʻq — birinchi boʻlib yozing." {}
                }
            }

            // Pastki qator: sahifa raqami va o'qish chizig'i
            footer.rdr-foot {
                i.rdr-bar aria-hidden="true" { i data-rdr-bar {} }
                @if !text && pages > 0 {
                    span.rdr-foot-t { "Sahifa " span data-rdr-pg { "1" } " / " (pages) }
                } @else {
                    span.rdr-foot-t { span data-rdr-pct { "0" } "%" }
                }
            }

            div.rdr-scrim data-rdr-close hidden {}
            (toc(t, ch, list, &teams))
            (settings(text))
            (notes(pages))
            (report())
        }
    }
}

/// Mundarija: jamoa tablari (bir nechta bo'lsa), tartib, "Hozirgi bobga", tomlar bo'yicha ro'yxat.
fn toc(t: &Title, ch: &Chapter, list: &[ChapterLite], teams: &[&str]) -> Markup {
    let many = teams.len() > 1;
    let cur_team = ch.team.as_deref().or(teams.first().copied());
    html! {
        aside.rdr-sheet.rdr-toc data-rdr-sheet="toc" aria-label="Boblar roʻyxati" hidden {
            div.rdr-sheet-h {
                h2 { "Boblar roʻyxati" }
                button.rdr-btn type="button" data-rdr-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            @if many {
                div.rdr-seg.rdr-teams role="tablist" aria-label="Jamoalar" {
                    @for tm in teams {
                        button type="button" role="tab" aria-selected=(Some(*tm) == cur_team) data-rdr-team=(tm) { (tm) }
                    }
                }
            }
            div.rdr-toc-tools {
                label.rdr-find {
                    (icon("search", "i-4"))
                    input type="search" placeholder="Bob raqami yoki nomi…" autocomplete="off" aria-label="Bob qidirish" data-rdr-find;
                }
                button.rdr-tool type="button" data-rdr-sort title="Tartibni almashtirish" { (icon("sort", "i-4")) span { "Tartib" } }
                button.rdr-tool type="button" data-rdr-here title="Hozirgi bobga" { (icon("pin", "i-4")) span { "Hozirgi bob" } }
            }
            div.rdr-toc-list data-rdr-toc {
                @for c in list.iter().rev() {
                    a.rdr-ch.is-on[c.id == ch.id] href=(href_team(t.id, c.number, c.team.as_deref(), many)) data-ch=(label(c.number)) data-team=[c.team.as_deref()]
                        hidden[many && c.team.as_deref() != cur_team] aria-current=[(c.id == ch.id).then_some("page")] {
                        span.rdr-ch-b {
                            b {
                                (where_label(c.volume, c.number))
                                @if let Some(n) = c.name.as_deref().filter(|s| !s.is_empty()) { span.muted { " — " (n) } }
                            }
                        }
                        small.rdr-ch-d { (c.created_at.format("%d.%m.%Y")) }
                        i.rdr-ch-read aria-hidden="true" { (icon("check", "i-4")) }
                    }
                }
            }
        }
    }
}

/// Sozlamalar. Manga: rejim, mavzu, almashish zonasi, sig'dirish, kattalashtirish, yorqinlik, kenglik, sahifa
/// raqami, tezkor tugmalar. Ranobe: mavzu, shrift, o'lcham, qator oralig'i, kenglik, yorqinlik.
fn settings(text: bool) -> Markup {
    let seg = |key: &str, items: &[(&str, &str)]| html! {
        div.rdr-seg role="radiogroup" data-rdr-set=(key) {
            @for (v, name) in items { button type="button" role="radio" aria-checked="false" data-v=(v) { (name) } }
        }
    };
    let range = |key: &str, min: u32, max: u32, step: u32, label: &str| html! {
        div.rdr-opt.rdr-opt-row {
            span { (label) " " b.mono data-rdr-val=(key) {} }
            input type="range" min=(min) max=(max) step=(step) data-rdr-range=(key) aria-label=(label);
        }
    };
    html! {
        aside.rdr-sheet.rdr-set data-rdr-sheet="set" aria-label="Sozlamalar" hidden {
            div.rdr-sheet-h {
                h2 { "Sozlamalar" }
                button.rdr-btn type="button" data-rdr-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            div.rdr-set-body {
                @if !text {
                    div.rdr-opt { span { "Oʻqish rejimi" } (seg("mode", &[("paged", "Gorizontal"), ("vertical", "Vertikal"), ("strip", "Lenta")])) }
                }
                div.rdr-opt { span { "Mavzu" } (seg("theme", &[("dark", "Qorongʻi"), ("light", "Yorugʻ"), ("system", "Tizim")])) }
                @if text {
                    div.rdr-opt { span { "Fon" } (seg("paper", &[("", "Oddiy"), ("sepia", "Sepiya")])) }
                    div.rdr-opt { span { "Shrift" } (seg("font", &[("serif", "Serif"), ("sans", "Sans")])) }
                    (range("fs", 15, 26, 1, "Shrift oʻlchami"))
                    (range("lh", 14, 22, 1, "Qator oraligʻi"))
                    (range("tw", 520, 900, 20, "Matn kengligi"))
                } @else {
                    div.rdr-opt data-rdr-only="paged" { span { "Sahifa almashish zonasi" } (seg("zone", &[("image", "Rasm"), ("screen", "Butun ekran")])) }
                    div.rdr-opt { span { "Rasmni sigʻdirish" } (seg("fit", &[("width", "Kenglik boʻyicha"), ("height", "Ekran balandligi")])) }
                    div.rdr-opt { span { "Kichik rasmlarni kattalashtirish" } (seg("upscale", &[("0", "Yoʻq"), ("1", "Ha")])) }
                    (range("pw", 30, 100, 5, "Konteyner kengligi"))
                    label.rdr-opt.rdr-switch { span { "Sahifa raqamini yashirish" } input type="checkbox" data-rdr-check="hidepg"; i.switch-ui {} }
                }
                (range("br", 30, 100, 5, "Yorqinlik"))
                // Telefonda tepa panelda joy yo'q — eslatmalar va shikoyat shu yerda
                div.rdr-opt.rdr-m-acts {
                    button.rdr-tool type="button" data-rdr-open="notes" { (icon("note", "i-4")) span { "Eslatmalar" } }
                    button.rdr-tool type="button" data-rdr-open="report" { (icon("warning", "i-4")) span { "Xato haqida xabar" } }
                }
                @if !text {
                    details.rdr-opt.rdr-keys-set {
                        summary { span { "Tezkor tugmalar" } (icon("chevron-down", "i-4")) }
                        p.muted { "Oʻzgartirish uchun tugmani bosing, soʻng klaviaturada yangisini bosing." }
                        @for (k, name) in [("prev", "Oldingi sahifa"), ("next", "Keyingi sahifa"), ("prevCh", "Oldingi bob"), ("nextCh", "Keyingi bob"), ("toc", "Mundarija"), ("full", "Toʻliq ekran")] {
                            div.rdr-key { span { (name) } button.rdr-kbd type="button" data-rdr-key=(k) {} }
                        }
                        button.rdr-tool type="button" data-rdr-keys-reset { "Standart tugmalar" }
                    }
                }
            }
        }
    }
}

/// Eslatmalar: sahifaga bog'langan shaxsiy yozuvlar (200 belgigacha) — saqlansa, asar "Rejada"ga qo'shiladi.
fn notes(pages: usize) -> Markup {
    html! {
        aside.rdr-sheet.rdr-notes data-rdr-sheet="notes" aria-label="Eslatmalar" hidden {
            div.rdr-sheet-h {
                h2 { "Eslatmalar" }
                button.rdr-btn type="button" data-rdr-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            p.muted { "Eslatma saqlansa, asar saqlanganlaringizga qoʻshiladi." }
            form.rdr-notes-f data-rdr-notes data-max=(pages.max(1)) {
                div.rdr-notes-list data-rdr-notes-list {}
                template data-rdr-note-tpl {
                    div.rdr-note {
                        label { span { "Sahifa raqami" } input type="number" name="page" min="1" max=(pages.max(1)) value="1" required; }
                        label.rdr-note-b {
                            textarea name="body" maxlength="200" rows="3" placeholder="Eslatma matni…" required {}
                            span.rdr-note-n.mono { "0 / 200" }
                        }
                        button.rdr-btn.rdr-note-x type="button" data-rdr-note-rm aria-label="Oʻchirish" { (icon("trash", "i-4")) }
                    }
                }
                button.rdr-tool type="button" data-rdr-note-add { (icon("plus", "i-4")) span { "Yana eslatma qoʻshish" } }
                p.rdr-msg role="status" data-rdr-msg {}
                button.btn-watch type="submit" { span { "Saqlash" } }
            }
        }
    }
}

/// Shikoyat: sabab va izoh (majburiy). Kirmagan foydalanuvchiga — kirish kerakligi.
fn report() -> Markup {
    html! {
        aside.rdr-sheet.rdr-report data-rdr-sheet="report" aria-label="Shikoyat yuborish" hidden {
            div.rdr-sheet-h {
                h2 { "Shikoyat yuborish" }
                button.rdr-btn type="button" data-rdr-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            form.rdr-report-f data-rdr-report {
                fieldset.rdr-opt {
                    legend { "Sabab" }
                    div.ct-checks.one {
                        @for (i, (k, name)) in REPORT_REASONS.iter().enumerate() {
                            label.chip-f { input.sr-only type="radio" name="reason" value=(k) checked[i == 0]; span { (name) } }
                        }
                    }
                }
                p.rdr-hint { "Takror bob boʻlsa — asl bob havolasini yozing. Boshqa jamoaning tarjimasi takror hisoblanmaydi." }
                label.rdr-opt {
                    span { "Izoh (majburiy)" }
                    textarea name="body" maxlength="1000" rows="4" required placeholder="Nima notoʻgʻri — sahifa raqami, havola…" {}
                }
                p.rdr-msg role="status" data-rdr-msg {}
                button.btn-watch type="submit" { span { "Yuborish" } }
            }
        }
    }
}

// ── Yozish yo'llari ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct StateQuery {
    ch: i64,
}

/// `GET /reader/state?ch=` — rahmatlar, baho, foydalanuvchining eslatmalari (keshlanmaydi).
pub async fn state(headers: HeaderMap, Query(q): Query<StateQuery>) -> Response {
    let Some(db) = crate::db::get() else { return Json(json!({})).into_response() };
    let account = match crate::auth::auth(&headers) {
        crate::auth::Auth::In(s) => Some(s.claims.sub),
        _ => None,
    };
    match chapters::extras(db, q.ch, account).await {
        Ok(x) => {
            let mut r = Json(json!({ "user": account.is_some(), "extras": x })).into_response();
            r.headers_mut().insert(axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("private, no-store"));
            r
        }
        Err(e) => {
            tracing::error!("o'quvchi holati: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Vaqtincha ishlamayapti")
        }
    }
}

#[derive(Deserialize)]
pub struct ThanksForm {
    ch: i64,
    on: Option<String>,
}

/// `POST /reader/thanks`
pub async fn thanks(headers: HeaderMap, Form(f): Form<ThanksForm>) -> Response {
    let (s, db) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if chapters::exists(db, f.ch).await.is_none() {
        return err(StatusCode::NOT_FOUND, "Bob topilmadi");
    }
    match chapters::set_thanks(db, s.claims.sub, f.ch, f.on.as_deref() == Some("1")).await {
        Ok(()) => extras_json(db, f.ch, s.claims.sub).await,
        Err(e) => {
            tracing::error!("rahmat: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

#[derive(Deserialize)]
pub struct RateForm {
    ch: i64,
    score: i16,
}

/// `POST /reader/rate`
pub async fn rate(headers: HeaderMap, Form(f): Form<RateForm>) -> Response {
    let (s, db) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    if !(1..=5).contains(&f.score) {
        return err(StatusCode::BAD_REQUEST, "Baho 1 dan 5 gacha");
    }
    if chapters::exists(db, f.ch).await.is_none() {
        return err(StatusCode::NOT_FOUND, "Bob topilmadi");
    }
    match chapters::rate(db, s.claims.sub, f.ch, f.score).await {
        Ok(()) => extras_json(db, f.ch, s.claims.sub).await,
        Err(e) => {
            tracing::error!("tarjima bahosi: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi")
        }
    }
}

async fn extras_json(db: &sqlx::PgPool, ch: i64, account: uuid::Uuid) -> Response {
    match chapters::extras(db, ch, Some(account)).await {
        Ok(x) => Json(json!({ "user": true, "extras": x })).into_response(),
        Err(_) => Json(json!({ "ok": true })).into_response(),
    }
}

#[derive(Deserialize)]
pub struct NotesForm {
    ch: i64,
    /// JSON: `[{"page":3,"body":"…"}]`
    notes: String,
}

/// `POST /reader/notes` — bob eslatmalarini almashtiradi; asar "Rejada" (saqlangan) bo'ladi.
pub async fn save_notes(headers: HeaderMap, Form(f): Form<NotesForm>) -> Response {
    let (s, db) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let Some(title) = chapters::exists(db, f.ch).await else { return err(StatusCode::NOT_FOUND, "Bob topilmadi") };
    #[derive(Deserialize)]
    struct N {
        page: i32,
        body: String,
    }
    let Ok(list) = serde_json::from_str::<Vec<N>>(&f.notes) else { return err(StatusCode::BAD_REQUEST, "Notoʻgʻri maʼlumot") };
    let clean: Vec<(i32, String)> = list
        .into_iter()
        .filter_map(|n| {
            let b: String = n.body.trim().chars().take(200).collect();
            (n.page >= 1 && !b.is_empty()).then_some((n.page, b))
        })
        .collect();
    if let Err(e) = chapters::save_notes(db, s.claims.sub, f.ch, &clean).await {
        tracing::error!("eslatmalar: {e}");
        return err(StatusCode::INTERNAL_SERVER_ERROR, "Saqlanmadi");
    }
    // Ro'yxatda yo'q bo'lsa — "Rejada" (bor holat o'zgarmaydi)
    if !clean.is_empty()
        && crate::lists::statuses(db, s.claims.sub, &[title]).await.is_empty()
        && let Err(e) = crate::lists::set_status(db, s.claims.sub, title, Some("planned"), None).await
    {
        tracing::warn!("eslatma — ro'yxatga qo'shilmadi: {e}");
    }
    extras_json(db, f.ch, s.claims.sub).await
}

#[derive(Deserialize)]
pub struct ReportForm {
    ch: i64,
    reason: String,
    body: String,
}

/// `POST /reader/report`
pub async fn report_post(headers: HeaderMap, Form(f): Form<ReportForm>) -> Response {
    let (s, db) = match writer(&headers).await {
        Ok(x) => x,
        Err(r) => return r,
    };
    let Some(reason) = REPORT_REASONS.iter().map(|r| r.0).find(|r| *r == f.reason) else {
        return err(StatusCode::BAD_REQUEST, "Sababni tanlang");
    };
    let body: String = f.body.trim().chars().take(1000).collect();
    if body.is_empty() {
        return err(StatusCode::BAD_REQUEST, "Izoh yozing");
    }
    if chapters::exists(db, f.ch).await.is_none() {
        return err(StatusCode::NOT_FOUND, "Bob topilmadi");
    }
    match chapters::report(db, s.claims.sub, f.ch, reason, &body).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => {
            tracing::error!("shikoyat: {e}");
            err(StatusCode::INTERNAL_SERVER_ERROR, "Yuborilmadi")
        }
    }
}
