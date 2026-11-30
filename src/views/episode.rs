//! Epizod sahifasi (`/anime/{id}/episode/{n}`): tepada anime qatori, pleyer va yonida ovoz/subtitr paneli, ostida
//! epizodlar lentasi (to'liq ro'yxat — yon panelda, qidiruv va tartib bilan), epizod nomi, tavsifi va shu epizod
//! izohlari ("Qoidalar" oynasi bilan).
//!
//! Sahifa hamma uchun bir xil (server faqat ma'lumotni chizadi). Video brauzerda boshlanadi: "Tomosha" bosilganda
//! `app.js` kawaii-api'dan (`GET /v1/episodes/{id}/playback`, Kawaii ID cookie bilan) imzolangan HLS manifestini oladi
//! va ijro etadi — `vendor/hls.min.js` bilan (faqat "Tomosha" bosilganda yuklanadi; MSE yo'q eski iPhone'da — o'zi).
//! Kirilmagan bo'lsa — "Kawaii ID bilan kirish" (qaytishda shu sahifaga).

use axum::extract::Path;
use axum::http::HeaderMap;
use axum::response::Response;
use maud::{Markup, html};

use super::anime::{episode_label, href, parse_id, unavailable};
use super::gate;
use super::icons::icon;
use super::layout::{self, Crumb, Meta};
use super::player;
use crate::api::{self, Bundle, Episode, Title};
use crate::fmt::{date, label};

/// Pleyer navbatida (videosi borlar) joriy atrofida — "Keyingi" uchun
const PLAYER_WINDOW: usize = 60;

pub async fn handler(Path((key, num)): Path<(String, String)>, headers: HeaderMap) -> Response {
    let (Some(id), Ok(number)) = (parse_id(&key), num.parse::<f64>()) else {
        return layout::not_found();
    };
    match api::get().bundle(id).await {
        Ok(b) => {
            let Some(i) = b.episodes.data.iter().position(|e| e.number == number) else {
                return layout::not_found();
            };
            // Kattalar uchun anime: anime sahifasidagi kabi avval yosh tasdig'i
            let why = gate::reasons(&b.title);
            if !why.is_empty() {
                let acc = gate::access(&headers);
                if acc != gate::Access::Allowed {
                    return gate::page(&b.title, &why, &acc, &path(id, &b.episodes.data[i]));
                }
            }
            let comments = match crate::db::get() {
                Some(db) => crate::social::comments_total(db, id, Some(b.episodes.data[i].id)).await,
                None => 0,
            };
            with_meta(&b, i, |m| layout::page(m, body(&b, i, comments)))
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("epizod {id}/{num}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

pub fn path(title_id: i64, e: &Episode) -> String {
    format!("{}/episode/{}", href(title_id), episode_label(e.number))
}

fn ep_name(e: &Episode) -> String {
    e.title
        .clone()
        .unwrap_or_else(|| format!("{}-epizod", episode_label(e.number)))
}

/// Sahifa sarlavhalari (`Meta` satrlarni qarzga oladi — shuning uchun yopiq funksiya ichida).
fn with_meta<R>(b: &Bundle, i: usize, f: impl FnOnce(Meta) -> R) -> R {
    let t = &b.title;
    let e = &b.episodes.data[i];
    let n = episode_label(e.number);
    let title = format!("{} — {n}-epizod — Kawaii", t.title);
    let description = e
        .synopsis
        .clone()
        .unwrap_or_else(|| format!("{} — {n}-epizod: oʻzbekcha tomosha qiling.", t.title));
    let path = path(t.id, e);
    f(Meta {
        title: &title,
        description: &description,
        path: &path,
        crumbs: vec![
            Crumb::link("Katalog", "/catalog"),
            Crumb::link(t.title.clone(), href(t.id)),
            Crumb::here(format!("{n}-epizod")),
        ],
    })
}

#[cfg(test)]
fn render(b: &Bundle, i: usize) -> String {
    with_meta(b, i, |m| layout::render(m, body(b, i, 0)))
}

fn body(b: &Bundle, i: usize, comments: i64) -> Markup {
    let t = &b.title;
    let list = &b.episodes.data;
    let e = &list[i];
    let n = episode_label(e.number);
    let others: Vec<(&String, &String)> = ["ja-Latn", "en", "ja"]
        .iter()
        .filter_map(|l| e.titles.get_key_value(*l))
        .filter(|(_, v)| Some(*v) != e.title.as_ref())
        .collect();
    let voices = e.video.as_ref().map(voices).unwrap_or_default();
    let has_stills = e.video.as_ref().is_some_and(|v| v.stills > 0);
    html! {
        div.ep {
            (top(b))
            div.ep-stage.has-vp[!voices.is_empty()] {
                (player(b, e))
                @if let Some(v) = e.video.as_ref().filter(|_| !voices.is_empty()) {
                    (player::voice_panel(&voices, !v.subtitles.is_empty(), Some(&format!("kv-voice-{}", t.id)), e.id))
                }
            }
            // Telefon: pleyer ostida tanlangan ovoz (bosilsa — pastdan panel) va eslatmalar; epizodlar — « N-epizod »
            @if !voices.is_empty() {
                div.ep-vbar {
                    button.ep-vbar-v type="button" data-vp-open {
                        span data-vp-current { "Ovozni tanlang" }
                        small { (voices.len()) " ta ovoz" }
                        (icon("chevron-up", "i-4"))
                    }
                    button.ep-vbar-n type="button" data-notes-open aria-label="Eslatmalar" { (icon("note", "i-4_5")) }
                }
            }
            (mobile_nav(b, i))
            (strip(b, i))
            // Kompyuter: ikki ustun (o'ngi — ovoz paneli eni): epizod haqida | kadrlar, izohlar | bog'liq taytllar
            div.ep-body.has-shots[has_stills].has-rel[!b.relations.data.is_empty()] {
            div.ep-info {
                p.ep-kicker {
                    span { (n) "-epizod" }
                    @if e.filler { span.badge.b-filler { "Filler" } }
                    @if e.recap { span.badge.b-recap { "Takror" } }
                }
                h1.ep-title { (ep_name(e)) }
                @if !others.is_empty() {
                    p.ep-orig { @for (k, (l, v)) in others.iter().enumerate() { @if k > 0 { span.sep { " / " } } span lang=(l) { (v) } } }
                }
                p.ep-meta {
                    @if let Some(a) = &e.aired { span { (icon("calendar", "i-4")) (date(a)) } }
                    @if let Some(d) = e.video.as_ref().and_then(|v| v.duration).map(|s| s.div_ceil(60)).or(e.duration) { span { (icon("clock", "i-4")) (d) " daqiqa" } }
                    @if let Some(v) = e.video.as_ref().filter(|v| !v.qualities.is_empty()) {
                        span.ep-qs { @for q in &v.qualities { @if q == "1080p" { b.wt-q.is-gold { (icon("crown-fill", "")) (q) } } @else { b.wt-q { (q) } } } }
                    }
                }
                @if let Some(s) = &e.synopsis {
                    div.ep-desc { (super::ui::description(&[("uz", html! { @for p in s.split('\n').map(str::trim).filter(|p| !p.is_empty()) { p { (p) } } })])) }
                }
                // Epizod lavhalari (kawaii-api: ochiq, imzolangan havolaga yo'naltiradi) — bosilsa kattalashadi
                @if let Some(v) = e.video.as_ref().filter(|v| v.stills > 0) {
                    // Lenta: sichqoncha bilan tortib yoki barmoq bilan suriladi (inersiya bilan), chetlari yumshoq eriydi
                    div.hscroll.nwr.ep-stills data-scroller {
                        div.hs-track data-drag {
                        @for k in 1..=v.stills {
                            @let u = api::get().still_url(e.id, k);
                            a.wt-still href=(u) data-lb="lavhalar" data-lb-caption={ (ep_name(e)) " · " (k) "-lavha" } aria-label={ (k) "-lavhani kattalashtirish" } {
                                img src=(u) alt="" loading="lazy" decoding="async" draggable="false";
                            }
                        }
                        }
                    }
                }
            }
            @if let Some(v) = e.video.as_ref().filter(|v| v.stills > 0) { (shots(e, v.stills)) }
            (comments_section(t.id, e, comments))
            @if !b.relations.data.is_empty() { (related(b)) }
            }
            (drawer(b, i))
            (notes(e))
            (notify_dialog(b))
            dialog.rules-dlg data-rules aria-labelledby="h-rules" {
                div.rules-dlg-head {
                    h2 #h-rules { "Qoidalar" }
                    button.icon-btn type="button" data-rules-close aria-label="Yopish" { (icon("x", "i-5")) }
                }
                div.rules-dlg-body { (super::rules::content()) }
            }
        }
    }
}

/// Kompyuter: epizod nomi va tavsifi yonida — kadrlar to'ri (birinchisi katta, keyin to'rttasi, oxirgisida "+N"; bosilsa barchasi
/// kattalashtirib ko'riladi). Telefonda — tavsif ostidagi lenta.
fn shots(e: &Episode, n: u32) -> Markup {
    const SHOW: u32 = 5;
    html! {
        section.ep-shots aria-labelledby="h-ep-shots" {
            div.ep-side-h { h2 #h-ep-shots { "Kadrlar" } span { (n) } }
            div.ep-shots-g {
                @for k in 1..=n {
                    @let u = api::get().still_url(e.id, k);
                    a.ep-shot.is-more[k == SHOW && n > SHOW] href=(u) data-lb="kadrlar" data-lb-caption={ (ep_name(e)) " · " (k) "-kadr" } aria-label={ (k) "-kadrni kattalashtirish" } {
                        img src=(u) alt="" loading="lazy" decoding="async";
                        @if k == SHOW && n > SHOW { span { "+" (n - SHOW) } }
                    }
                }
            }
        }
    }
}

/// Kompyuter: izohlar yonida — bog'liq taytllar (oldingi/keyingi qismlar, asl manba).
fn related(b: &Bundle) -> Markup {
    const RELS: usize = 6;
    let t = &b.title;
    let rels = &b.relations.data;
    html! {
        section.ep-rel aria-labelledby="h-ep-rel" {
            div.ep-side-h {
                h2 #h-ep-rel { "Bogʻliq" }
                @if rels.len() > RELS { a href={ (href(t.id)) "#related" } { "Barchasi " (rels.len()) } } @else { span { (rels.len()) } }
            }
            @for r in rels.iter().take(RELS) {
                @let c = &r.title;
                @let link = if c.kind == "manga" { format!("/manga/{}", c.id) } else { href(c.id) };
                a.ep-rel-row href=(link) {
                    span.ep-rel-p {
                        @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) {
                            img src=(v.url) alt="" loading="lazy" decoding="async";
                        }
                    }
                    span.ep-rel-t {
                        small { (label("relation", &r.relation)) }
                        b { (c.title) }
                        span {
                            @if let Some(f) = &c.format { (label("format", f)) }
                            @if let Some(y) = c.year { " · " (y) }
                            @if let Some(sc) = c.score { " · " (icon("star", "i-3")) (super::anime::score_fmt(sc)) }
                        }
                    }
                }
            }
        }
    }
}

/// Ro'yxat holatlari (anime qaysi ro'yxatda).
const LISTS: [(&str, &str); 7] = [
    ("watching", "Koʻryapman"),
    ("planned", "Rejada"),
    ("dropped", "Tashlab qoʻyilgan"),
    ("completed", "Koʻrilgan"),
    ("on_hold", "Kechiktirilgan"),
    ("favorite", "Sevimli"),
    ("rewatching", "Qayta koʻryapman"),
];

/// Tepadagi qator: poster, anime nomi (sahifasiga havola), qisqa ma'lumot; o'ngda "Bildirishnomalar" va ro'yxat
/// tugmasi (bosilganda holatlar, yangi papka va kalendar sozlamalari).
fn top(b: &Bundle) -> Markup {
    let t = &b.title;
    html! {
        header.ep-top {
            a.ep-poster href=(href(t.id)) aria-label=(t.title) tabindex="-1" {
                @if let Some(v) = t.images.poster.as_ref().and_then(|p| p.small()) {
                    img src=(v.url) alt="" width=(v.width) height=(v.height) decoding="async";
                }
            }
            div.ep-anime {
                a.ep-anime-t href=(href(t.id)) { (t.title) }
                p.ep-anime-m {
                    @if let Some(f) = &t.format { span { (label("format", f)) } }
                    @if let Some(s) = &t.status { span { (label("status", s)) } }
                    @if let Some(y) = t.year { span { (y) } }
                    @if let Some(n) = t.episodes { span { (n) " epizod" } }
                    @if let Some(s) = t.scores.mal.score { span.ep-score { (icon("star", "i-3_5")) (super::anime::score_fmt(s)) } }
                }
            }
            div.ep-acts data-ep-acts=(t.id) {
                // Telefon: qidiruv qatori o'rnida — "Ortga" (tarixda oldingi sahifa bo'lsa — unga)
                a.ep-back href=(href(t.id)) data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
                button.ep-act.ep-ntf type="button" data-ntf-open aria-label="Bildirishnomalar" { (icon("bell", "i-4")) span { "Bildirishnomalar" } }
                (lists(t))
            }
        }
    }
}

/// Ro'yxat tugmasi va menyusi (holatlar, yangi papka, kalendar) — epizod va anime sahifalarida (`app.js`,
/// `[data-ep-acts]` ichida).
pub(super) fn lists(t: &Title) -> Markup {
    html! {
        div.ep-lists {
            button.ep-act.ep-lists-main type="button" data-lists-toggle aria-haspopup="true" aria-expanded="false" {
                (icon("bookmark", "i-4")) span data-lists-label { "Roʻyxatga qoʻshish" }
            }
            button.ep-act.ep-lists-arrow type="button" data-lists-toggle aria-haspopup="true" aria-expanded="false" aria-label="Roʻyxatlar" { (icon("chevron-down", "i-4")) }
            div.ep-lm data-lists-menu {
                div.ep-lm-list data-lists-items {
                    @for (k, name) in LISTS { button.ep-lm-i type="button" data-list=(k) { span { (name) } (icon("check", "i-4")) } }
                }
                form.ep-lm-new data-lists-new {
                    input type="text" maxlength="40" placeholder="Yangi papka yaratish" aria-label="Yangi papka nomi";
                    button type="submit" aria-label="Papka yaratish" { (icon("plus", "i-4")) }
                }
                div.ep-lm-sec {
                    b { "Kalendar va bildirishnomalar" }
                    label.switch { span { "Kalendarimda koʻrsatish" } input type="checkbox" data-lists-opt="calendar"; span.switch-ui {} }
                    label.switch { span { "Yangi epizod haqida xabar" } input type="checkbox" data-lists-opt="notify"; span.switch-ui {} }
                }
            }
            // Kirgan foydalanuvchida ro'yxat — "saqlanganlar" bilan sinxron (sayt bazasi)
            button data-mark={ "saved:" (t.id) } aria-pressed="false" hidden tabindex="-1" {}
        }
    }
}

/// "Yangi epizodlar haqida xabar": qaysi ovoz va subtitr bilan chiqqanda xabar berilsin.
pub(super) fn notify_dialog(b: &Bundle) -> Markup {
    let t = &b.title;
    let mut fds: Vec<(i64, &str)> = b.fandubs.data.iter().map(|f| (f.card.id, f.card.name.as_str())).collect();
    fds.dedup_by_key(|f| f.0);
    html! {
        dialog.ep-dlg data-ntf-dlg data-key={ "kv-notify-" (t.id) } aria-labelledby="h-ntf" {
            div.ep-dlg-head {
                h2 #h-ntf { "Yangi epizodlar haqida xabar" }
                button.icon-btn type="button" data-dlg-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            div.ep-dlg-body {
                p.ep-dlg-k { "Ovoz" }
                label.ep-chk { input type="checkbox" value="voice:any"; i {} span { "Istalgan" } }
                @for (id, name) in &fds { label.ep-chk { input type="checkbox" value={ "voice:" (id) }; i {} span { (name) } } }
                label.ep-chk { input type="checkbox" value="voice:ja"; i {} span { "Yaponcha original" } }
                p.ep-dlg-k { "Subtitr" }
                label.ep-chk { input type="checkbox" value="sub:any"; i {} span { "Istalgan" } }
                label.ep-chk { input type="checkbox" value="sub:uz"; i {} span { "Oʻzbekcha" } }
            }
            div.ep-dlg-foot { button.ep-dlg-save type="button" data-ntf-save { "Saqlash" } }
        }
    }
}

/// Eslatmalar — o'ngdan chiqadigan panel: vaqt (pleyerdagi joriy joy), matn (200 belgigacha); shu qurilmada saqlanadi.
fn notes(e: &Episode) -> Markup {
    html! {
        aside.ep-drawer.ep-notes data-notes={ "kv-notes-" (e.id) } aria-label="Eslatmalar" aria-hidden="true" {
            div.ep-dr-head {
                b { "Eslatmalar" }
                button.icon-btn type="button" data-notes-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            div.ep-notes-list data-notes-list {}
            div.ep-notes-add { button.ep-notes-more type="button" data-notes-add { (icon("plus", "i-4")) "Yana eslatma qoʻshish" } }
            div.ep-notes-foot { button.ep-notes-save type="button" data-notes-save { "Saqlash" } }
        }
    }
}

/// Ovozlar: fandublar (har biri bir marta), keyin yaponcha original (bo'lsa).
fn voices(v: &api::EpisodeVideo) -> Vec<player::Voice<'_>> {
    let mut out: Vec<player::Voice> = Vec::new();
    for a in &v.audio {
        let Some(track) = a.track.as_deref() else { continue };
        match &a.fandub {
            Some(f) if !out.iter().any(|x| x.fandub.is_some_and(|y| y.id == f.id)) => out.push(player::Voice { track, fandub: Some(f) }),
            None if a.language.as_deref() == Some("ja") && !out.iter().any(|x| x.fandub.is_none()) => {
                out.push(player::Voice { track, fandub: None })
            }
            _ => {}
        }
    }
    out.sort_by_key(|x| x.fandub.is_none());
    out
}

/// Epizodlar lentasi: chapda to'liq ro'yxat tugmasi (yon panel), oldingi/keyingi strelkalar, o'rtada suriladigan
/// "N-epizod" qatori (joriy — belgilangan, videosi yo'qlari xira), oxirida — keyingi epizod efiri (bo'lsa).
fn strip(b: &Bundle, i: usize) -> Markup {
    let t = &b.title;
    let list = &b.episodes.data;
    let prev = i.checked_sub(1).map(|j| &list[j]);
    let next = list.get(i + 1);
    html! {
        nav.ep-bar aria-label="Epizodlar" {
            button.ep-btn type="button" data-ep-open aria-label="Barcha epizodlar" title="Barcha epizodlar" { (icon("playlist", "i-5")) }
            @if let Some(p) = prev {
                a.ep-btn href=(path(t.id, p)) aria-label="Oldingi epizod" title={ "Oldingi: " (ep_name(p)) } { (icon("chevron-left", "i-5")) }
            } @else { span.ep-btn.is-off aria-hidden="true" { (icon("chevron-left", "i-5")) } }
            div.ep-strip data-ep-strip {
                @for (k, x) in list.iter().enumerate() {
                    a.ep-chip.is-on[k == i].no-video[x.video.is_none()] href=(path(t.id, x)) title=(ep_name(x)) aria-current=[(k == i).then_some("page")] {
                        (episode_label(x.number)) "-epizod"
                    }
                }
                @if let Some(na) = &t.next_airing {
                    span.ep-chip.ep-soon {
                        (icon("calendar", "i-4"))
                        span { b { @if let Some(e) = na.episode { (e) "-epizod" } @else { "Keyingi" } } @if let Some(at) = &na.at { small { (date(at)) } } }
                    }
                }
            }
            @if let Some(x) = next {
                a.ep-btn href=(path(t.id, x)) aria-label="Keyingi epizod" title={ "Keyingi: " (ep_name(x)) } { (icon("chevron-right", "i-5")) }
            } @else { span.ep-btn.is-off aria-hidden="true" { (icon("chevron-right", "i-5")) } }
        }
    }
}

/// Telefon: oldingi / "N-epizod" (bosilsa — to'liq ro'yxat) / keyingi.
fn mobile_nav(b: &Bundle, i: usize) -> Markup {
    let t = &b.title;
    let list = &b.episodes.data;
    let prev = i.checked_sub(1).map(|j| &list[j]);
    let next = list.get(i + 1);
    html! {
        nav.ep-mnav aria-label="Epizodlar" {
            @if let Some(p) = prev { a.ep-mnav-a href=(path(t.id, p)) aria-label="Oldingi epizod" { (icon("chevron-left", "i-5")) } }
            @else { span.ep-mnav-a.is-off aria-hidden="true" { (icon("chevron-left", "i-5")) } }
            button.ep-mnav-c type="button" data-ep-open { (episode_label(list[i].number)) "-epizod" (icon("chevron-up", "i-4")) }
            @if let Some(x) = next { a.ep-mnav-a href=(path(t.id, x)) aria-label="Keyingi epizod" { (icon("chevron-right", "i-5")) } }
            @else { span.ep-mnav-a.is-off aria-hidden="true" { (icon("chevron-right", "i-5")) } }
        }
    }
}

/// To'liq ro'yxat — o'ngdan chiqadigan panel: qidiruv (raqam yoki nom) va tartib (boshidan / oxiridan).
fn drawer(b: &Bundle, i: usize) -> Markup {
    let t = &b.title;
    let list = &b.episodes.data;
    html! {
        div.ep-scrim data-ep-close {}
        aside.ep-drawer data-ep-drawer aria-label="Barcha epizodlar" aria-hidden="true" {
            div.ep-dr-head {
                b { "Epizodlar" } span.muted { (list.len()) }
                button.icon-btn type="button" data-ep-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            div.ep-dr-tools {
                label.ep-dr-search { (icon("search", "i-4")) input type="search" placeholder="Raqam yoki nom" data-ep-q autocomplete="off"; }
                button.ep-dr-sort type="button" data-ep-sort aria-pressed="false" title="Tartib: boshidan / oxiridan" { (icon("sort", "i-4")) span { "Boshidan" } }
            }
            ol.ep-dr-list data-ep-list {
                @for (k, x) in list.iter().enumerate() {
                    li data-n=(episode_label(x.number)) data-t=(ep_name(x).to_lowercase()) {
                        a.ep-dr-item.is-on[k == i].no-video[x.video.is_none()] href=(path(t.id, x)) aria-current=[(k == i).then_some("page")] {
                            span.ep-dr-n.mono { (episode_label(x.number)) }
                            span.ep-dr-t { b { (ep_name(x)) } @if let Some(a) = &x.aired { small { (date(a)) } } }
                            @if k == i { span.ep-dr-ic { (icon("play", "i-4")) } }
                        }
                    }
                }
            }
            p.ep-dr-empty.muted hidden { "Hech narsa topilmadi" }
        }
    }
}

/// Shu epizod izohlari: yozish oynasi, ro'yxat (sahifaga kelganda yuklanadi) va "Qoidalar".
fn comments_section(title_id: i64, e: &Episode, total: i64) -> Markup {
    let base = format!("{}/comments", href(title_id));
    html! {
        section.ep-cm data-clp data-more-scope aria-labelledby="h-ep-cm" {
            div.ep-cm-head {
                h2 #h-ep-cm { "Izohlar" @if total > 0 { " " span.sec-count { (total) } } }
                button.ep-rules-btn type="button" data-rules-open { "Qoidalar" }
            }
            (super::anime::composer(&base, "Shu epizod haqida fikringizni yozing…", None, Some(e.id)))
            div.cm-list data-more-list data-clp-body data-lazy={ (base) "?page=1&episode=" (e.id) } data-lazy-empty="Hali izoh yoʻq — birinchi boʻlib yozing." data-lazy-error="Izohlarni yuklab boʻlmadi — sahifani yangilab koʻring." {}
            @if total > crate::social::PAGE { (super::anime::more_buttons(&format!("{base}?page=2&episode={}", e.id), "Koʻproq izohlar")) }
        }
    }
}

/// Pleyer. Video bo'lsa — umumiy Kawaii Player (`player.rs`): ichidagi ro'yxatda videosi bor epizodlar (joriy atrofida),
/// "Keyingi" keyingi epizod sahifasiga o'tadi va u yerda avtomatik boshlanadi. Video yo'q bo'lsa — xabar va botga yoki
/// anime sahifasiga havola.
fn player(b: &Bundle, e: &Episode) -> Markup {
    let t = &b.title;
    let cover = t
        .images
        .backdrop
        .as_ref()
        .or(t.images.banner.as_ref())
        .and_then(|i| i.max())
        .or_else(|| t.images.poster.as_ref().and_then(|i| i.max()));
    let wide = t.images.backdrop.is_some() || t.images.banner.is_some();
    if e.video.is_some() {
        let playable: Vec<&Episode> = b.episodes.data.iter().filter(|x| x.video.is_some()).collect();
        let at = playable.iter().position(|x| x.id == e.id).unwrap_or(0);
        let start = at.saturating_sub(PLAYER_WINDOW / 2);
        let items = playable[start..(start + PLAYER_WINDOW).min(playable.len())]
            .iter()
            .map(|x| player::Item {
                source: player::Source::Episode(x.id),
                title: ep_name(x),
                sub: Some(format!("{}-epizod", episode_label(x.number))),
                // Ro'yxatdagi rasm — epizodning 1-lavhasi (faqat ro'yxat ochilganda yuklanadi)
                poster: x.video.as_ref().filter(|v| v.stills > 0).map(|_| api::get().still_url(x.id, 1)),
                duration: x.video.as_ref().and_then(|v| v.duration).or(x.duration.map(|m| m * 60)),
                href: Some(path(t.id, x)),
                qualities: x.video.as_ref().map(|v| v.qualities.clone()).unwrap_or_default(),
            })
            .collect();
        let v = e.video.as_ref().expect("video");
        return player::render(&player::Player {
            items,
            current: at - start,
            list_title: "Epizodlar",
            cover: cover.map(|v| v.url.as_str()),
            // Muqovada epizodning 4 ta lavhasi navbat bilan (bo'lmasa — anime banneri)
            // (2–3 ta bo'lsa takrorlanadi — CSS animatsiyasi doim 4 kadrlik)
            frames: match v.stills.min(4) {
                0 => vec![],
                1 => vec![api::get().still_url(e.id, 1)],
                n => (0..4).map(|k| api::get().still_url(e.id, k % n + 1)).collect(),
            },
            anime: Some((t.title.as_str(), href(t.id))),
        });
    }
    html! {
        div.pl {
            div.pl-cover.blur[!wide] aria-hidden="true" {
                @if let Some(v) = cover { img src=(v.url) alt="" decoding="async" fetchpriority="high"; }
            }
            div.pl-none {
                span.pl-none-ic { (icon("tv", "i-6")) }
                b { "Bu epizod saytda hali yoʻq" }
                @if let Some(bot) = t.external_ids.get("kawaii_bot") {
                    p { "Hozircha Telegram botda tomosha qilishingiz mumkin." }
                    a.btn-watch href={ (layout::BOT_URL) "?start=b-" (bot) } { (icon("telegram", "i-5")) span { "Botda tomosha" } }
                } @else {
                    p { "Video qoʻshilganda shu yerda paydo boʻladi." }
                    a.btn-ghost href=(href(t.id)) { span { "Anime sahifasi" } }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Bundle {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/anime-4895");
        let read = |f: &str| std::fs::read_to_string(format!("{dir}/{f}.json")).unwrap();
        Bundle {
            title: serde_json::from_str(&read("title")).unwrap(),
            episodes: serde_json::from_str(&read("episodes")).unwrap(),
            fandubs: serde_json::from_str(&read("fandubs")).unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn renders_episode_without_video() {
        api::init("https://api.kawaii.uz/v1");
        let b = fixture();
        let html = render(&b, 0);
        assert!(html.contains("<h1 class=\"ep-title\">Ryomen Sukuna</h1>"));
        assert!(html.contains("Bu epizod saytda hali yoʻq"));
        // Birinchi epizod: "Oldingi" yo'q (o'chiq strelka), "Keyingi" — 2-epizodga
        assert!(html.contains("href=\"/manga/4895/episode/2\""));
        assert!(html.contains("class=\"ep-btn is-off\""));
        // Joriy epizod lentada va yon paneldagi ro'yxatda belgilangan; "Ortga" va yo'l qatori yo'q
        assert_eq!(html.matches("aria-current=\"page\"").count(), 2);
        assert!(!html.contains("navrow"));
        // Shu epizod izohlari va qoidalar oynasi
        assert!(html.contains(&format!("comments?page=1&amp;episode={}", b.episodes.data[0].id)));
        assert!(html.contains(&format!("name=\"episode\" value=\"{}\"", b.episodes.data[0].id)));
        assert!(html.contains("data-rules"));
        assert!(!html.contains("data-kp"));
    }

    #[test]
    fn renders_player_when_video_exists() {
        api::init("https://api.kawaii.uz/v1");
        let mut b = fixture();
        b.episodes.data[1].video = serde_json::from_str(
            r#"{"duration":1368,"qualities":["1080p","360p"],"stills":5,"audio":[{"language":"ja","default":true,"track":"ja","fandub":null}],"subtitles":[]}"#,
        )
        .unwrap();
        let html = render(&b, 1);
        assert!(html.contains("data-kp"));
        assert!(html.contains(&format!("data-kind=\"episode\" data-id=\"{}\"", b.episodes.data[1].id)));
        // Havola sayt orqali (`/play/*`), kirish — Kawaii ID (muddati o'tsa yangilanadi)
        assert!(html.contains("data-login=\"https://id.kawaii.uz/auth/refresh\""));
        assert!(html.contains("vendor/hls."));
        assert!(html.contains("23 daqiqa"));
        // 1080p — oltin "kafel", 360p — oddiy
        assert!(html.contains("class=\"wt-q is-gold\""));
        assert!(html.contains("<b class=\"wt-q\">360p</b>"));
        // Lavhalar: muqovada 4 tasi navbat bilan, ostida galereya (5 ta)
        let id = b.episodes.data[1].id;
        assert_eq!(html.matches("class=\"wt-still\"").count(), 5);
        assert!(html.contains(&format!("https://api.kawaii.uz/v1/episodes/{id}/stills/5")));
        assert!(html.contains("kp-frames"));
        assert!(html.contains("style=\"--n:4\""));
        // Pleyer ro'yxatida epizod rasmi — 1-lavha
        assert!(html.contains(&format!("data-poster=\"https://api.kawaii.uz/v1/episodes/{id}/stills/1\"")));
        // Pleyer ro'yxatida faqat videosi bor epizod (bitta) — joriy
        assert_eq!(html.matches("data-kind=\"episode\"").count(), 1);
        // Oldingi epizod bor
        assert!(html.contains("href=\"/manga/4895/episode/1\""));
    }

    #[test]
    fn voice_chooser_lists_fandubs_then_japanese() {
        api::init("https://api.kawaii.uz/v1");
        let mut b = fixture();
        let mut v: api::EpisodeVideo = serde_json::from_str(
            r#"{"duration":1400,"qualities":["1080p","360p"],
                "audio":[{"track":"ja","language":"ja","default":true,"fandub":null},
                         {"track":"en","language":"en","fandub":null},
                         {"track":"uz-anibla","language":"uz","fandub":{"id":1,"slug":"anibla","name":"Anibla","verified":true,"subscribers":1200}},
                         {"track":"uz-anicity","language":"uz","fandub":{"id":2,"slug":"anicity","name":"AniCity"}}],
                "subtitles":[{"track":"en","language":"en"},{"track":"uz","language":"uz"}]}"#,
        )
        .unwrap();
        assert!(v.apply_site_policy());
        assert_eq!(v.audio.len(), 3, "inglizcha ovoz olib tashlanadi");
        assert_eq!(v.subtitles.len(), 1, "faqat o'zbekcha subtitr");
        b.episodes.data[0].video = Some(v);
        let html = render(&b, 0);
        assert!(html.contains("data-kp-voices"));
        assert!(html.contains("data-key=\"kv-voice-4895\""));
        assert!(html.contains("data-uzsub"));
        let anibla = html.find("data-voice=\"1\"").unwrap();
        let anicity = html.find("data-voice=\"2\"").unwrap();
        let ja = html.find("data-voice=\"ja\"").unwrap();
        assert!(anibla < anicity && anicity < ja, "fandublar avval, yaponcha oxirida");
        assert!(html.contains("Oʻzbekcha subtitr bilan"));
    }

    #[test]
    fn video_without_uzbek_is_hidden_on_site() {
        let mut eps: api::List<api::Episode> = serde_json::from_str(
            r#"{"data":[{"id":1,"number":1,"video":{"audio":[{"track":"ja","language":"ja"}],"subtitles":[{"track":"en","language":"en"}]}},
                        {"id":2,"number":2,"video":{"audio":[{"track":"ja","language":"ja"}],"subtitles":[{"track":"uz","language":"uz"}]}}]}"#,
        )
        .unwrap();
        api::apply_site_policy(&mut eps);
        assert!(eps.data[0].video.is_none(), "faqat yaponcha + inglizcha — saytda yo'q");
        assert!(eps.data[1].video.is_some(), "o'zbekcha subtitr bilan — bor");
    }
}
