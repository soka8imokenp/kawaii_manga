//! Kawaii Radio (`/radio`): jonli efir — stansiyalar (J-POP, OST, RIOT), aylanadigan muqova va qo'shiq chizig'i,
//! efirdagi navbat, qo'shiq matni (romaji / o'zbekcha / kanji) va tavsifi.
//!
//! Sahifa hamma uchun bir xil (qobiq); ma'lumot va ijro — `assets/radio.js` (`/radio/now`, `/radio/track/{id}`,
//! `crate::radio`). Radio boshqa sahifalarga o'tganda ham chalishda davom etadi (pastda kichik pleyer).

use axum::response::Response;
use maud::html;

use super::icons::icon;
use super::layout::{self, Crumb, Meta};
use crate::assets;
use crate::radio::STATIONS;

pub async fn page() -> Response {
    layout::page(
        Meta {
            title: "Kawaii Radio — jonli efir",
            description: "Kawaii Radio: J-pop, anime saundtreklari va o'yin musiqasi — jonli efir, qo'shiq matnlari va tavsifi bilan.",
            path: "/radio",
            crumbs: vec![Crumb::here("Radio")],
        },
        html! {
            section.rd data-radio data-js=(assets::url("radio.js")) {
                header.rd-head {
                    div.rd-ttl {
                        h1 { "Kawaii Radio" }
                        p { span.rd-live { i {} "Jonli efir" } " Hamma bir vaqtda bir xil qoʻshiqni tinglaydi" }
                    }
                    div.rd-st role="tablist" aria-label="Stansiyalar" {
                        @for (i, (id, name, sub)) in STATIONS.iter().enumerate() {
                            button.rd-st-b.is-on[i == 0] type="button" role="tab" aria-selected=(i == 0) data-rd-station=(id) title=(sub) {
                                // Stansiyadagi tinglovchilar soni (`radio.js`, `/radio/listeners`)
                                b { (name) i.rd-stn data-rd-stc=(id) hidden {} } small { (sub) }
                            }
                        }
                    }
                }
                div.rd-card data-tab="lyr" {
                    // Efirdagi navbat (kompyuterda chap ustun, telefonda — "Navbat" tabi)
                    aside.rd-q aria-label="Efirdagi navbat" {
                        div.rd-cap { "Efirda" }
                        ol.rd-ql data-rd-queue {
                            @for _ in 0..6 { li.rd-qi.is-sk { span.rd-qc {} span.rd-qt { i.sk {} i.sk {} } } }
                        }
                    }
                    div.rd-main {
                        div.rd-disc data-rd-disc {
                            svg.rd-ring viewBox="0 0 100 100" aria-hidden="true" {
                                circle cx="50" cy="50" r="48.5" {}
                                circle.rd-ring-p cx="50" cy="50" r="48.5" pathLength="100" data-rd-ring {}
                            }
                            div.rd-cover { img data-rd-cover alt="" decoding="async" hidden; }
                            button.rd-play type="button" data-rd-play aria-label="Tinglash" {
                                (icon("play", "i-7 rd-i-play")) (icon("pause", "i-7 rd-i-pause"))
                                span.rd-spin aria-hidden="true" {}
                            }
                        }
                        div.rd-row {
                            div.rd-meta {
                                p.rd-cat { i.rd-dot {} span data-rd-cat { "\u{00a0}" } }
                                h2.rd-title data-rd-title { "Yuklanmoqda…" }
                                p.rd-artist data-rd-artist { "\u{00a0}" }
                                // Hozir shu stansiyani saytda tinglayotganlar (`radio.js`): avatarlar o'rnida rangli doirachalar
                                p.rd-on data-rd-on hidden {
                                    span.rd-on-ppl aria-hidden="true" { i {} i {} i {} }
                                    b.mono data-rd-on-n { "0" }
                                    span data-rd-on-t { "kishi tinglayapti" }
                                }
                            }
                            // Telefon: katta tugma nom yonida (muqova ustidagisi — kompyuterda)
                            button.rd-play2 type="button" data-rd-play aria-label="Tinglash" {
                                (icon("play", "rd-i-play")) (icon("pause", "rd-i-pause"))
                                span.rd-spin aria-hidden="true" {}
                            }
                        }
                        div.rd-ctrl {
                            span.mono.rd-time data-rd-pos { "0:00" }
                            div.rd-bar { i data-rd-bar {} }
                            span.mono.rd-time data-rd-dur { "0:00" }
                        }
                        div.rd-vol {
                            button.rd-mute type="button" data-rd-mute aria-label="Ovozni oʻchirish" { (icon("volume", "i-4_5 rd-i-vol")) (icon("mute", "i-4_5 rd-i-mute")) }
                            input type="range" min="0" max="1" step="0.01" value="0.8" aria-label="Ovoz balandligi" data-rd-vol;
                        }
                    }
                    div.rd-tabs role="tablist" aria-label="Qoʻshiq" {
                        button.rd-tab.rd-tab-q type="button" role="tab" data-rd-tab="q" { (icon("playlist", "i-4")) span { "Navbat" } }
                        button.rd-tab.is-on type="button" role="tab" data-rd-tab="lyr" { (icon("music", "i-4")) span { "Matn" } }
                        button.rd-tab type="button" role="tab" data-rd-tab="info" { (icon("note", "i-4")) span { "Tavsif" } }
                    }
                    div.rd-lyr {
                        div.rd-langs data-rd-langs hidden {
                            button type="button" data-rd-lang="romaji" { "Romaji" }
                            button type="button" data-rd-lang="kanji" { "Kanji" }
                        }
                        div.rd-lines data-rd-lines { p.rd-empty { "Matn yuklanmoqda…" } }
                    }
                    div.rd-info data-rd-info { p.rd-empty { "Tavsif yuklanmoqda…" } }
                }
                p.rd-note {
                    "Telefon va kompyuter uchun ilovalar — "
                    a href=(crate::radio::BASE) data-no-spa { "radio.kawaii.uz" }
                }
            }
        },
    )
}
