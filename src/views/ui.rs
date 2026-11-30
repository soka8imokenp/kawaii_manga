//! Umumiy UI bo'laklari — butun saytda bir xil ko'rinish uchun:
//! - `anime_card` / `anime_grid` — anime kartasi (poster, nom, qisqa ma'lumot); telefonda 3 ustun;
//! - `scroller` — chapga/o'ngga suriladigan qator (tugmalar, chetlarda yumshoq soya; `app.js` `[data-scroller]`);
//! - `editor` — matn yozish (izoh, javob, sharh, baho): qalin, kursiv, tagiga chizilgan, o'chirilgan, spoyler
//!   (faqat belgilangan so'zlar), iqtibos, havola (`app.js` `[data-rich]`, server — `crate::rich`);
//! - `description` — uzun matn: qisqa ko'rinishda, "To'liq o'qish" bilan animatsiya bilan ochiladi va yopiladi
//!   (`app.js` `[data-descs]`). Anime, epizod, personaj, odam, studiya va fandub tavsiflari shu bilan.

use maud::{Markup, html};

use super::anime::{avatar, href, img};
use super::icons::icon;
use crate::api::Card;
use crate::fmt::label;

/// Anime kartasi. `badge` — poster tepasida (masalan bog'liqlik turi: "Davomi"); `class`/`style` — ro'yxat
/// cheklovlari uchun qo'shimcha (masalan "Barchasini ko'rsatish" bilan yashiriladiganlar).
pub struct CardOpts<'a> {
    pub badge: Option<&'a str>,
    pub class: &'a str,
    pub style: Option<&'a str>,
}

impl Default for CardOpts<'_> {
    fn default() -> Self {
        Self { badge: None, class: "", style: None }
    }
}

pub fn anime_card(c: &Card, i: usize) -> Markup {
    anime_card_with(c, i, &CardOpts::default())
}

pub fn anime_card_with(c: &Card, i: usize, o: &CardOpts) -> Markup {
    let meta: Vec<String> = [
        c.year.map(|y| y.to_string()),
        c.episodes.filter(|n| *n > 1).map(|n| format!("{n} ep")),
        c.chapters.filter(|_| c.kind == "manga").map(|n| format!("{n} bob")),
        c.status.as_deref().filter(|s| *s == "RELEASING").map(|s| label("status", s)),
    ]
    .into_iter()
    .flatten()
    .collect();
    // Anime (moslashuvlar, franshizalar) — anime.kawaii.uz'da
    let anime = c.kind == "anime";
    let link = if anime { super::layout::anime_href(c.id) } else { href(c.id) };
    let adult = super::gate::sensitive_card(c);
    html! {
        a class={ "ct-card" @if adult { " adult" } @if !o.class.is_empty() { " " (o.class) } } href=(link) data-no-spa[anime] style={ "--n:" (i.min(11)) @if let Some(s) = o.style { ";" (s) } } {
            span.ct-poster {
                @if let Some(v) = c.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", i < 6)) } @else { (avatar(None, &c.title, "av-poster")) }
                @if let Some(b) = o.badge { span.ct-badge { (b) } }
                @else if let Some(fm) = &c.format { span.ct-fmt { (label("format", fm)) } }
                @if let Some(s) = c.score { span.ct-sc { (icon("star", "i-3_5")) (format!("{s:.1}")) } }
                @if adult { span.nsfw-badge { "18+" } }
                @if c.has_video { span.ct-live { (icon("play", "i-3_5")) "Saytda" } }
            }
            span.ct-name { (c.title) }
            span.ct-meta { (meta.join(" · ")) }
        }
    }
}

/// Chapga/o'ngga suriladigan qator: ichidagi elementlar bitta qatorda, tugmalar bilan (kompyuterda) va barmoq bilan
/// suriladi. `class` — ichki qatorga qo'shimcha klass, `role` — qator roli (tablar uchun `tablist`).
pub fn scroller(class: &str, label: &str, role: Option<&str>, items: Markup) -> Markup {
    html! {
        div.hscroll data-scroller {
            button.hs-btn type="button" data-dir="-1" aria-label="Orqaga" tabindex="-1" { (icon("chevron-left", "i-6")) }
            div class={ "hs-track" @if !class.is_empty() { " " (class) } } role=[role] aria-label=(label) tabindex="0" { (items) }
            button.hs-btn type="button" data-dir="1" aria-label="Oldinga" tabindex="-1" { (icon("chevron-right", "i-6")) }
        }
    }
}

/// Tavsif: bir yoki bir nechta til (`(til, matn)`, birinchisi ko'rinadi — boshqalari til tugmalari bilan,
/// `data-desc`). Qisqa matnda tugma chiqmaydi.
pub fn description(texts: &[(&str, Markup)]) -> Markup {
    html! {
        div.an-desc data-descs {
            @for (i, (l, body)) in texts.iter().enumerate() {
                div.desc-text.is-on[i == 0] data-lang=(l) lang=(l) { (body) }
            }
            button.desc-more type="button" hidden aria-expanded="false" data-off="Toʻliq oʻqish" data-on="Yopish" {
                span.tgl-t { "Toʻliq oʻqish" } (icon("chevron-down", "i-4"))
            }
        }
    }
}

/// Matnni paragraflarga bo'ladi (bo'sh qator — yangi paragraf, oddiy yangi qator — `<br>`).
pub fn paragraphs(text: &str) -> Markup {
    html! {
        @for p in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
            p { @for (i, line) in p.lines().enumerate() { @if i > 0 { br; } (line) } }
        }
    }
}

/// Umumiy matn muharriri: yozish maydoni va pastda uslub tugmalari; o'ng tomonda `actions` (bekor qilish, yuborish).
/// Matn yashirin `name` maydoniga cheklangan HTML bo'lib yoziladi (server baribir tozalaydi — `crate::rich`).
pub fn editor(name: &str, placeholder: &str, max: usize, actions: Markup) -> Markup {
    const TOOLS: [(&str, &str, &str); 7] = [
        ("bold", "bold", "Qalin (Ctrl+B)"),
        ("italic", "italic", "Kursiv (Ctrl+I)"),
        ("underline", "underline", "Tagiga chizilgan (Ctrl+U)"),
        ("strike", "strike", "Oʻchirilgan"),
        ("spoiler", "t-spoiler", "Spoyler — belgilangan soʻzlar yashiriladi"),
        ("quote", "quote", "Iqtibos"),
        ("link", "link", "Havola"),
    ];
    html! {
        div.rte.is-empty data-rich data-max=(max) {
            div.rte-area contenteditable="true" role="textbox" aria-multiline="true" aria-label=(placeholder) data-placeholder=(placeholder) spellcheck="true" {}
            input type="hidden" name=(name);
            div.rte-bar {
                div.rte-tools role="toolbar" aria-label="Matn uslubi" {
                    @for (cmd, ic, title) in TOOLS {
                        button.rte-btn type="button" data-cmd=(cmd) title=(title) aria-label=(title) tabindex="-1" { (icon(ic, "")) }
                    }
                }
                div.rte-actions { (actions) }
            }
        }
    }
}

/// Forum muharririning tugmalari (maqola va javob; postni tahrirlashda `app.js` shu nusxani `template#rte-tools`
/// dan oladi): sarlavhalar · uslub · tekislash · ro'yxat, iqtibos, chiziq · havola, rasm, YouTube.
pub fn full_tools() -> Markup {
    const GROUPS: [&[(&str, &str, &str)]; 5] = [
        &[("h2", "heading", "Sarlavha"), ("h3", "heading", "Kichik sarlavha")],
        &[
            ("bold", "bold", "Qalin (Ctrl+B)"),
            ("italic", "italic", "Kursiv (Ctrl+I)"),
            ("underline", "underline", "Tagiga chizilgan (Ctrl+U)"),
            ("strike", "strike", "Oʻchirilgan"),
            ("spoiler", "t-spoiler", "Spoyler — belgilangan soʻzlar yashiriladi"),
        ],
        &[("al-l", "align-left", "Chapga"), ("al-c", "align-center", "Oʻrtaga"), ("al-r", "align-right", "Oʻngga")],
        &[("ul", "list", "Roʻyxat"), ("ol", "list-ol", "Raqamli roʻyxat"), ("quote", "quote", "Iqtibos"), ("hr", "minus", "Ajratuvchi chiziq")],
        &[("link", "link", "Havola"), ("image", "image", "Rasm (havola orqali)"), ("youtube", "youtube", "YouTube video yoki treyler")],
    ];
    html! {
        div.rte-top role="toolbar" aria-label="Matn uslubi" {
            @for g in GROUPS {
                div.rte-grp {
                    @for (cmd, ic, title) in g {
                        button.rte-btn.is-sm[*cmd == "h3"] type="button" data-cmd=(cmd) title=(title) aria-label=(title) tabindex="-1" { (icon(ic, "")) }
                    }
                }
            }
        }
    }
}

/// Forum muharriri: tepada to'liq uslublar paneli, yozish maydoni (maqola kabi keng), pastda maslahat va `actions`.
/// Server kengaytirilgan ro'yxat bo'yicha tozalaydi (`rich::clean_full`).
pub fn editor_full(name: &str, placeholder: &str, max: usize, actions: Markup) -> Markup {
    html! {
        div.rte.rte-full.is-empty data-rich data-full data-max=(max) {
            (full_tools())
            div.rte-area contenteditable="true" role="textbox" aria-multiline="true" aria-label=(placeholder) data-placeholder=(placeholder) spellcheck="true" {}
            input type="hidden" name=(name);
            div.rte-bar {
                span.rte-hint { "YouTube havolasini joylashtirsangiz — video boʻlib qoʻshiladi" }
                div.rte-actions { (actions) }
            }
        }
    }
}

/// Kawaii ID avatari ramkasi bilan (kawaii-id README: ramka avatar ustiga markazlab, oddiy — 132%, keng — 160%).
/// Rasm bo'lmasa — ismning birinchi harfi. `class` — o'lcham (`idav-cm`, `idav-ld`, …).
pub fn id_avatar(avatar: Option<&str>, frame: Option<&str>, wide: bool, name: &str, class: &str) -> Markup {
    let hue = name.bytes().fold(0u32, |a, b| a.wrapping_add(b as u32)) % 360;
    let initial = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let avatar = avatar.filter(|a| a.starts_with("https://"));
    let frame = frame.filter(|f| f.starts_with("https://"));
    html! {
        span class={ "idav " (class) @if frame.is_some() { " has-frame" } } style={ "--h:" (hue) } aria-hidden="true" {
            span.idav-face {
                @if let Some(a) = avatar { img src=(a) alt="" loading="lazy" decoding="async" referrerpolicy="no-referrer"; } @else { span { (initial) } }
            }
            @if let Some(f) = frame { img.idav-frame.is-wide[wide] src=(f) alt="" loading="lazy" decoding="async"; }
        }
    }
}

/// Bo'sh holat (hali izoh / sharh / baho yo'q): o'rtada, konteyner ichida — belgi, sarlavha va qisqa izoh.
pub fn empty_state(ic: &str, title: &str, text: &str) -> Markup {
    html! {
        div.empty-card {
            span.empty-card-ic { (icon(ic, "i-6")) }
            b { (title) }
            span { (text) }
        }
    }
}
