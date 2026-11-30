//! Umumiy pleyer (Kawaii Player): epizodlar va treylerlar uchun bitta komponent.
//!
//! Server faqat "qobiq"ni chizadi: muqova, katta "Tomosha" tugmasi va ro'yxat (`ol.kp-items` — JS uchun ma'lumot).
//! `<video>` da manba yo'q va `preload="none"` — bosilmaguncha hech narsa yuklanmaydi. Bosilganda `assets/player.js`
//! (sahifada pleyer bo'lsa `app.js` yuklaydi) shu saytdan (`/play/*`, `views::account` — kawaii-api'ga Kawaii ID JWT
//! bilan) havola oladi:
//! - epizod — `/play/episode/{id}` (HLS; Kawaii Pass'siz server 360p bilan cheklaydi, 1080p "qulflangan");
//! - treyler — `/play/trailer/{id}` (eng yuqori sifat);
//! - YouTube promo — kirganligi `/play/me` bilan tekshiriladi, keyin youtube-nocookie.
//!
//! Kirilmagan bo'lsa — "Kawaii ID bilan kirish". Bir nechta video bo'lsa "Keyingi" (tugaganda 5 soniyalik ortga
//! sanash bilan avtomatik o'tish). Ovoz va subtitr tanlovi — pleyerdan tashqaridagi panelda (`voice_panel`).

use maud::{Markup, html};

use super::icons::icon;
use crate::api;
use crate::assets;

/// Video manbasi.
pub enum Source<'a> {
    /// Epizod (`episodes.id`)
    Episode(i64),
    /// Kawaii CDN'dagi treyler (`title_trailers.id`); brauzer AV1'ni o'ynatolmasa — shu promo'ning YouTube nusxasi
    Trailer(i64, Option<&'a str>),
    /// Faqat YouTube'dagi promo (ID)
    YouTube(&'a str),
}

pub struct Item<'a> {
    pub source: Source<'a>,
    pub title: String,
    /// Ikkinchi qator (masalan "Treyler" yoki anime nomi)
    pub sub: Option<String>,
    pub poster: Option<String>,
    /// Davomiylik, soniya
    pub duration: Option<u32>,
    /// Bosilganda boshqa sahifaga o'tiladigan element (epizodlar) — aks holda shu pleyerda ochiladi
    pub href: Option<String>,
    /// Mavjud sifatlar (`["1080p", "360p"]`) — Kawaii Pass'siz yuqorisi "qulflangan" bo'lib ko'rinadi
    pub qualities: Vec<String>,
}

pub struct Player<'a> {
    pub items: Vec<Item<'a>>,
    pub current: usize,
    /// Pleyer ichidagi ro'yxat sarlavhasi ("Epizodlar", "Videolar")
    pub list_title: &'a str,
    /// Muqova (bo'lmasa — joriy elementning posteri)
    pub cover: Option<&'a str>,
    /// Muqovada navbat bilan almashadigan lavhalar (epizoddan, 4 tagacha) — bo'lsa `cover` o'rniga
    pub frames: Vec<String>,
    /// Epizod pleyeri: anime nomi va havolasi — tomosha tarixi uchun (profil, shu qurilmada)
    pub anime: Option<(&'a str, String)>,
}

/// Ovoz: fandub (o'zbekcha) yoki yaponcha original (`fandub: None`). `track` — HLS'dagi papka nomi (`audio/<track>/`).
pub struct Voice<'a> {
    pub track: &'a str,
    pub fandub: Option<&'a api::FandubCard>,
}

/// Ovoz tanlash paneli — pleyerdan tashqarida (epizod sahifasida, pleyer yonida): "Ovoz" va (bo'lsa) "Subtitr"
/// tablari, saralash (odatiy / mashhurlik / nomi), pastda "Ko'rildi" va eslatmalar. Tanlov shu anime uchun eslab
/// qolinadi (`key`); 2+ fandub bo'lsa va hali tanlanmagan bo'lsa ▶ bosilganda pleyer shu panelni ko'rsatadi.
/// `player.js` panelni `[data-kp-voices]` bo'yicha topadi; saralash, "Ko'rildi" va eslatmalar — `app.js`.
pub fn voice_panel(voices: &[Voice], uz_subs: bool, key: Option<&str>, episode: i64) -> Markup {
    let n = voices.len();
    html! {
        aside.vp data-kp-voices data-key=[key] data-uzsub[uz_subs] aria-label="Ovoz va subtitr" {
            div.vp-tabs {
                div.vp-tabs-l role="tablist" {
                    button.vp-tab.is-on type="button" role="tab" data-vp-tab="voice" aria-selected="true" { "Ovoz" span { (n) } }
                    @if uz_subs { button.vp-tab type="button" role="tab" data-vp-tab="sub" aria-selected="false" { "Subtitr" span { "1" } } }
                }
                div.vp-sort {
                    button.vp-sort-btn type="button" data-vp-sort aria-haspopup="true" aria-expanded="false" title="Saralash" aria-label="Saralash" { (icon("sort", "i-4")) }
                    div.vp-sortm data-vp-sortm hidden {
                        b { "Saralash" }
                        @for (k, name) in [("default", "Odatiy"), ("popular", "Mashhurlik"), ("name", "Nomi")] {
                            button.vp-radio.is-on[k == "default"] type="button" data-vp-order=(k) { i {} (name) }
                        }
                    }
                }
            }
            div.vp-list data-vp="voice" {
                @for (i, v) in voices.iter().enumerate() {
                    @if let Some(f) = v.fandub {
                        button.vp-item type="button" data-voice=(f.id) data-track=(v.track) data-name=(f.name) data-i=(i) data-subs=(f.subscribers)
                            data-logo=[f.logo.as_ref().and_then(|l| l.small()).map(|x| x.url.as_str())] aria-pressed="false" {
                            (super::anime::avatar(f.logo.as_ref(), &f.name, "av-vp"))
                            span.vp-t {
                                b { (f.name) @if f.verified { (icon("verified", "vp-ver")) } }
                                span { "Oʻzbekcha" @if f.subscribers > 0 { " · " (crate::fmt::num(f.subscribers)) " obunachi" } }
                            }
                            span.vp-on { (icon("check", "")) }
                        }
                    } @else {
                        button.vp-item.is-ja type="button" data-voice="ja" data-track=(v.track) data-name="Yaponcha original" data-i=(i) aria-pressed="false" {
                            span.av.av-vp.vp-ja { "あ" }
                            span.vp-t { b { "Yaponcha original" } span { @if uz_subs { "Oʻzbekcha subtitr bilan" } @else { "Asl ovoz" } } }
                            span.vp-on { (icon("check", "")) }
                        }
                    }
                }
            }
            @if uz_subs {
                div.vp-list data-vp="sub" hidden {
                    button.vp-item type="button" data-sub="off" aria-pressed="false" {
                        span.av.av-vp.vp-ic { (icon("x", "")) }
                        span.vp-t { b { "Oʻchiq" } span { "Subtitrsiz" } }
                        span.vp-on { (icon("check", "")) }
                    }
                    button.vp-item type="button" data-sub="uz" aria-pressed="false" {
                        span.av.av-vp.vp-ic { (icon("cc", "")) }
                        span.vp-t { b { "Oʻzbekcha" } span { "Yaponcha ovoz bilan — avtomatik" } }
                        span.vp-on { (icon("check", "")) }
                    }
                }
            }
            div.vp-foot {
                button.vp-seen type="button" data-vp-seen=(episode) aria-pressed="false" { (icon("eye", "i-4")) span { "Koʻrildi deb belgilash" } }
                button.vp-note type="button" data-notes-open title="Eslatmalar" aria-label="Eslatmalar" { (icon("note", "i-4")) }
            }
        }
    }
}

/// Kirish havolasining boshi (`?return=<sahifa>` JS qo'shadi): Kawaii ID (muddati o'tgan bo'lsa yangilaydi, sessiya
/// bo'lmasa kirish sahifasi), kompyuterda sinashda — `/dev/login`.
pub fn login_base() -> String {
    if crate::auth::handoff() {
        "/login".into()
    } else if crate::auth::dev_login() {
        "/dev/login".into()
    } else {
        format!("{}/auth/refresh", crate::auth::id_url())
    }
}

pub fn yt_thumb(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
}

/// `1368` → `22:48`, `3725` → `1:02:05`
pub fn clock(s: u32) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn render(p: &Player) -> Markup {
    let cur = p.items.get(p.current);
    let cover = p.cover.or(cur.and_then(|c| c.poster.as_deref()));
    html! {
        div.kp data-kp
            data-login=(login_base())
            data-id-logo=(assets::url("img/kawaii-id.svg"))
            data-pass={ (crate::auth::id_url()) "/wallet" }
            data-hls=(assets::url("vendor/hls.min.js"))
            data-js=(assets::url("player.js"))
            data-list=(p.list_title)
            data-anime=[p.anime.as_ref().map(|a| a.0)]
            data-anime-href=[p.anime.as_ref().map(|a| a.1.as_str())]
        {
            div.kp-stage {
                @if p.frames.len() > 1 {
                    // Lavhalar navbat bilan almashadi (faqat CSS); birinchisi darhol, qolganlari kechroq yuklanadi
                    div.kp-cover.kp-frames style={ "--n:" (p.frames.len()) } {
                        @for (i, f) in p.frames.iter().enumerate() {
                            img src=(f) alt="" decoding="async" style={ "--i:" (i) } loading=(if i == 0 { "eager" } else { "lazy" });
                        }
                    }
                } @else if let Some(f) = p.frames.first().map(String::as_str).or(cover) {
                    img.kp-cover src=(f) alt="" decoding="async" fetchpriority="high";
                }
                // Manbasiz, `preload=none`: bosilmaguncha hech narsa yuklanmaydi. Yuklab olish/uzatish menyusi yo'q;
                // "Rasm ichida rasm" — pleyerning o'z tugmasi bilan (boshqa varaqda ham ko'rish uchun)
                video.kp-video preload="none" playsinline disableremoteplayback
                    controlslist="nodownload noplaybackrate noremoteplayback" hidden {}
                @if let Some(c) = cur {
                    // Faqat ▶ (markazda) — nom va davomiylik pleyer tepasida/sahifada
                    button.kp-big type="button" data-kp-play aria-label={ (c.title) " — tomosha qilish" } {
                        span.kp-big-ic { (icon("play", "")) }
                    }
                    @if c.qualities.iter().any(|q| q == "1080p") { span.kp-hd { "1080p" } }
                }
                div.kp-msg role="status" aria-live="polite" hidden {}
            }
            ol.kp-items hidden {
                @for (i, it) in p.items.iter().enumerate() {
                    @let (kind, id, yt) = match &it.source {
                        Source::Episode(id) => ("episode", id.to_string(), None),
                        Source::Trailer(id, yt) => ("trailer", id.to_string(), *yt),
                        Source::YouTube(yt) => ("youtube", String::new(), Some(*yt)),
                    };
                    li data-kind=(kind) data-id=(id) data-yt=[yt] data-href=[it.href.as_deref()]
                        data-poster=[it.poster.as_deref()] data-title=(it.title) data-sub=[it.sub.as_deref()]
                        data-dur=[it.duration] data-q=(it.qualities.join(",")) data-current[i == p.current] {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_has_no_media_source_until_play() {
        crate::api::init("https://api.kawaii.uz/v1");
        let html = render(&Player {
            items: vec![
                Item {
                    source: Source::Episode(7),
                    title: "Qayta tug'ilish".into(),
                    sub: Some("1-epizod".into()),
                    poster: None,
                    duration: Some(1368),
                    href: Some("/anime/256/episode/1".into()),
                    qualities: vec!["1080p".into(), "360p".into()],
                },
                Item {
                    source: Source::YouTube("abc"),
                    title: "PV".into(),
                    sub: None,
                    poster: Some(yt_thumb("abc")),
                    duration: None,
                    href: None,
                    qualities: vec![],
                },
            ],
            current: 0,
            list_title: "Epizodlar",
            cover: Some("https://cdn/x.avif"),
            frames: vec![],
            anime: None,
        })
        .into_string();
        assert!(html.contains("preload=\"none\""));
        assert!(!html.contains(" src=\"https://cdn.kawaii.uz/api/title"), "videoga manba berilmaydi");
        assert!(!html.contains("<video") || !html.contains("<video src"));
        assert!(html.contains("controlslist=\"nodownload"));
        assert!(html.contains("data-kind=\"episode\" data-id=\"7\""));
        assert!(html.contains("data-kind=\"youtube\" data-id=\"\" data-yt=\"abc\""));
        assert!(html.contains("class=\"kp-hd\""));
        assert_eq!(html.matches("data-current").count(), 1);
    }

    #[test]
    fn clock_format() {
        assert_eq!(clock(59), "0:59");
        assert_eq!(clock(1368), "22:48");
        assert_eq!(clock(3725), "1:02:05");
    }
}
