//! Personaj (`/character/{id}`) va odam (`/person/{id}`) sahifalari. Ma'lumot — kawaii-api `/characters/{id}`,
//! `/people/{id}` (MAL / AniList).
//!
//! - Personaj: "o'yin kartasi" portreti, tavsifdagi `__Bo'yi:__ 170 sm` qatorlari alohida ma'lumot jadvali,
//!   spoylerlar (`~!…!~`) yashirin; ishtirok etgan animelari — rol, ovoz aktyorlari, o'zbekcha ovoz bergan fandublar.
//! - Odam: dumaloq foto, ma'lumot qatori; ovoz bergan rollari (personaj + anime juft kartalar, sahifalab) va
//!   ishlagan animelari (yillar bo'yicha).

use axum::extract::{Path, Query};
use axum::response::Response;
use maud::{Markup, PreEscaped, html};
use serde::Deserialize;

use super::anime::{avatar, img, unavailable};
use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{self, CharacterInfo, PersonInfo};
use crate::fmt::{label, num, partial_date};

const ROLES_PER_PAGE: usize = 48;

pub fn character_href(id: i64) -> String {
    format!("/character/{id}")
}

pub fn person_href(id: i64) -> String {
    format!("/person/{id}")
}

fn parse_id(key: &str) -> Option<i64> {
    key.parse::<i64>().ok().filter(|n| *n > 0)
}

fn gender(g: &str) -> String {
    match g.to_ascii_lowercase().as_str() {
        "male" => "Erkak".into(),
        "female" => "Ayol".into(),
        "non-binary" => "Nobinar".into(),
        _ => g.to_string(),
    }
}

/// `"17"`, `17`, `"16-17"` → matn
fn value_text(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

// ── Tavsif: AniList/MAL belgilari ───────────────────────────────────────────

/// Tavsif: `(faktlar, xatboshilar)`. `__Kalit:__ qiymat` / `**Kalit:** qiymat` qatorlari — fakt.
fn parse_desc(text: &str) -> (Vec<(String, String)>, Vec<String>) {
    let text = text
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("\r", "");
    let mut facts = Vec::new();
    let mut paras: Vec<String> = Vec::new();
    let mut cur = String::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some((k, v)) = fact(l) {
            facts.push((k, v));
            continue;
        }
        if l.is_empty() {
            if !cur.trim().is_empty() {
                paras.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if !cur.is_empty() {
            cur.push('\n');
        }
        cur.push_str(l);
    }
    if !cur.trim().is_empty() {
        paras.push(cur);
    }
    (facts, paras)
}

fn fact(l: &str) -> Option<(String, String)> {
    for m in ["__", "**"] {
        if let Some(rest) = l.strip_prefix(m)
            && let Some(end) = rest.find(m)
        {
            let key = rest[..end].trim().trim_end_matches(':').trim();
            let val = rest[end + m.len()..].trim().trim_start_matches(':').trim();
            if !key.is_empty()
                && key.len() <= 40
                && !val.is_empty()
                && rest[..end].trim_end().ends_with(':')
            {
                return Some((key.to_string(), val.to_string()));
            }
        }
    }
    None
}

/// Matn ichidagi spoyler (`~!…!~`), qalin (`__…__`, `**…**`) va qator ko'chishi — xavfsiz HTML.
fn inline(text: &str) -> Markup {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("~!") {
        out.push_str(&plain(&rest[..i]));
        match rest[i + 2..].find("!~") {
            Some(j) => {
                out.push_str(
                    "<span class=\"spl\" tabindex=\"0\" title=\"Spoyler — koʻrish uchun bosing\">",
                );
                out.push_str(&plain(&rest[i + 2..i + 2 + j]));
                out.push_str("</span>");
                rest = &rest[i + 2 + j + 2..];
            }
            None => {
                rest = &rest[i + 2..];
            }
        }
    }
    out.push_str(&plain(rest));
    PreEscaped(out)
}

fn plain(s: &str) -> String {
    let esc = maud::html! { (s) }.into_string();
    let mut out = String::new();
    let mut bold = false;
    let mut it = esc.as_str();
    loop {
        let next = [it.find("__"), it.find("**")].into_iter().flatten().min();
        match next {
            Some(i) => {
                out.push_str(&it[..i]);
                out.push_str(if bold { "</b>" } else { "<b>" });
                bold = !bold;
                it = &it[i + 2..];
            }
            None => {
                out.push_str(it);
                break;
            }
        }
    }
    if bold {
        out.push_str("</b>");
    }
    out.replace('\n', "<br>")
}

fn description(paras: &[String]) -> Markup {
    html! {
        @if !paras.is_empty() {
            div.pp-desc { (super::ui::description(&[("en", html! { @for p in paras { p { (inline(p)) } } })])) }
        }
    }
}

// ── Personaj ────────────────────────────────────────────────────────────────

pub async fn character(Path(key): Path<String>) -> Response {
    let Some(id) = parse_id(&key) else {
        return layout::not_found();
    };
    match api::get().character(id).await {
        Ok(c) => {
            let desc = format!(
                "{}{} — anime personaji: {} ta animeda. Kawaii'da oʻzbekcha tomosha qiling.",
                c.name,
                c.name_native
                    .as_deref()
                    .map(|n| format!(" ({n})"))
                    .unwrap_or_default(),
                c.appearances.len()
            );
            layout::page(
                Meta {
                    title: &format!("{} — personaj — Kawaii", c.name),
                    description: &desc,
                    path: &character_href(id),
                    crumbs: c
                        .appearances
                        .first()
                        .map(|a| layout::Crumb::link(a.title.title.clone(), super::anime::kind_href(&a.title.kind, a.title.id)))
                        .into_iter()
                        .chain([layout::Crumb::here(c.name.clone())])
                        .collect(),
                },
                render_character(&c),
            )
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("personaj {id}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

/// Asosiy roli: animelardagi eng "katta" roli (bosh qahramon > ikkinchi darajali > epizodik)
fn main_role(c: &CharacterInfo) -> Option<&str> {
    ["MAIN", "SUPPORTING", "BACKGROUND"]
        .into_iter()
        .find(|r| c.appearances.iter().any(|a| a.role.as_deref() == Some(*r)))
}

fn render_character(c: &CharacterInfo) -> Markup {
    let (facts, paras) = c.description.as_deref().map(parse_desc).unwrap_or_default();
    let birthday = partial_date(c.birth.year, c.birth.month, c.birth.day);
    let chips: Vec<(&str, String)> = [
        ("Jinsi", c.gender.as_deref().map(gender)),
        ("Yoshi", c.age.as_ref().and_then(value_text)),
        ("Tugʻilgan kuni", birthday),
        ("Qon guruhi", c.blood_type.clone()),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    html! {
        section.chp-hero {
            div.chp-main {
                div.chp-card {
                    div.chp-art {
                        @if let Some(p) = &c.image {
                            a href=[p.max().map(|m| m.url.as_str())] data-lb="poster" data-lb-caption=(c.name) aria-label="Rasmni kattalashtirish" { (img(p.max(), &c.name, true)) }
                        } @else { (avatar(None, &c.name, "av-poster")) }
                    }
                    button.btn-ghost.chp-like.fav-btn type="button" data-mark={ "fav_character:" (c.id) } aria-pressed="false" { (icon("heart", "i-5")) span { "Sevimli" } }
                }
                div.chp-info {
                    p.chp-kicker { "Personaj" @if let Some(r) = main_role(c) { " · " (label("role", r)) } }
                    h1.chp-name { (c.name) }
                    @if let Some(n) = &c.name_native { p.chp-native lang="ja" { (n) } }
                    @if !c.alt_names.is_empty() { p.chp-alt { "Boshqa ismlari: " (c.alt_names.join(" · ")) } }
                    @if !chips.is_empty() || c.favorites.is_some_and(|f| f > 0) {
                        dl.chp-chips {
                            @for (k, v) in &chips { div { dt { (k) } dd { (v) } } }
                            @if let Some(f) = c.favorites.filter(|f| *f > 0) { div { dt { "Sevimli" } dd { (icon("heart", "i-4 t-pink")) (num(f)) } } }
                        }
                    }
                    @if !facts.is_empty() {
                        dl.chp-facts { @for (k, v) in &facts { div { dt { (k) } dd { (inline(v)) } } } }
                    }
                    (description(&paras))
                }
            }
        }
        @if !c.appearances.is_empty() {
            section.sec.reveal #titles aria-labelledby="h-ap" {
                div.sec-head { div { h2 #h-ap { "Ishtirok etgan animelari" " " span.sec-count { (num(c.appearances.len() as u64)) } } p { "Rol, ovoz aktyorlari va oʻzbekcha ovoz" } } }
                div.chp-apps {
                    @for a in &c.appearances {
                        article.chp-app {
                            a.chp-app-poster.adult[super::gate::sensitive_card(&a.title)] href=(super::anime::kind_href(&a.title.kind, a.title.id)) {
                                @if let Some(v) = a.title.poster.as_ref().and_then(|p| p.small()) { (img(Some(v), "", false)) } @else { (avatar(None, &a.title.title, "av-poster")) }
                            }
                            div.chp-app-body {
                                a.chp-app-title href=(super::anime::kind_href(&a.title.kind, a.title.id)) { (a.title.title) }
                                span.chp-app-meta {
                                    @if let Some(r) = &a.role { span.ch-role.(format!("r-{}", r.to_lowercase())) { (label("role", r)) } }
                                    @if let Some(f) = &a.title.format { span { (label("format", f)) } }
                                    @if let Some(y) = a.title.year { span { (y) } }
                                }
                                @if !a.voice_actors.is_empty() || !a.fandub_cast.is_empty() {
                                    div.chp-vas {
                                        @for f in &a.fandub_cast {
                                            @if let Some(fd) = &f.fandub {
                                                a.chp-va.is-uz href=(super::fandub::href(&fd.slug, fd.id)) { (avatar(fd.logo.as_ref(), &fd.name, "av-va")) span { b { (fd.name) } small { "Oʻzbekcha" } } }
                                            }
                                        }
                                        @let vas = sorted_vas(&a.voice_actors);
                                        @for v in vas.iter().take(3) { (va_chip(v)) }
                                        @if vas.len() > 3 {
                                            details.chp-more {
                                                summary { "+" (vas.len() - 3) " tilda" }
                                                div.chp-vas { @for v in vas.iter().skip(3) { (va_chip(v)) } }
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
    }
}

/// Ovoz aktyorlari: yaponcha, inglizcha, keyin qolganlari (til nomi bo'yicha)
fn sorted_vas(list: &[api::PersonRef]) -> Vec<&api::PersonRef> {
    let rank = |l: Option<&str>| match l {
        Some("Japanese") => 0,
        Some("English") => 1,
        _ => 2,
    };
    let mut v: Vec<&api::PersonRef> = list.iter().collect();
    v.sort_by(|a, b| {
        (rank(a.language.as_deref()), a.language.as_deref())
            .cmp(&(rank(b.language.as_deref()), b.language.as_deref()))
    });
    v
}

fn va_chip(v: &api::PersonRef) -> Markup {
    html! { a.chp-va href=(person_href(v.id)) { (avatar(v.image.as_ref(), &v.name, "av-va")) span { b { (v.name) } small { (label("lang", v.language.as_deref().unwrap_or(""))) } } } }
}

// ── Odam ────────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct PersonQuery {
    page: Option<usize>,
}

pub async fn person(Path(key): Path<String>, Query(q): Query<PersonQuery>) -> Response {
    let Some(id) = parse_id(&key) else {
        return layout::not_found();
    };
    match api::get().person(id).await {
        Ok(p) => {
            let what = if p.occupations.is_empty() {
                "anime ijodkori".to_string()
            } else {
                p.occupations.join(", ")
            };
            let desc = format!(
                "{} — {what}: {} ta rol, {} ta anime. Kawaii'da oʻzbekcha tomosha qiling.",
                p.name,
                p.voiced.len(),
                p.staff.len()
            );
            layout::page(
                Meta {
                    title: &format!("{} — Kawaii", p.name),
                    description: &desc,
                    path: &person_href(id),
                    crumbs: vec![layout::Crumb::here(p.name.clone())],
                },
                render_person(&p, q.page.unwrap_or(1)),
            )
        }
        Err(api::Error::NotFound) => layout::not_found(),
        Err(api::Error::Unavailable(e)) => {
            tracing::error!("odam {id}: kawaii-api ishlamayapti: {e}");
            unavailable()
        }
    }
}

fn occupation(o: &str) -> String {
    match o.to_ascii_lowercase().as_str() {
        "voice actor" | "voice actress" => "Ovoz aktyori".into(),
        "director" => "Rejissyor".into(),
        "mangaka" => "Mangaka".into(),
        "animator" => "Animator".into(),
        "composer" | "musician" => "Bastakor".into(),
        "singer" => "Qoʻshiqchi".into(),
        "actor" | "actress" => "Aktyor".into(),
        "writer" | "author" | "novelist" => "Yozuvchi".into(),
        "screenwriter" | "scriptwriter" => "Ssenariy muallifi".into(),
        "producer" => "Prodyuser".into(),
        "illustrator" | "artist" => "Rassom".into(),
        "character designer" => "Personaj dizayneri".into(),
        _ => o.to_string(),
    }
}

fn render_person(p: &PersonInfo, page: usize) -> Markup {
    let (facts, paras) = p.description.as_deref().map(parse_desc).unwrap_or_default();
    let born = partial_date(p.birth.year, p.birth.month, p.birth.day);
    let died = p
        .death
        .as_ref()
        .and_then(|d| partial_date(d.year, d.month, d.day));
    let years: Vec<String> = p.years_active.iter().filter_map(value_text).collect();
    let website = p.website.as_deref().filter(|w| w.starts_with("https://"));
    let strip: Vec<(&str, String)> = [
        (
            "Tugʻilgan",
            born.map(|b| {
                match p
                    .age
                    .as_ref()
                    .and_then(value_text)
                    .filter(|_| died.is_none())
                {
                    Some(a) => format!("{b} ({a} yosh)"),
                    None => b,
                }
            }),
        ),
        ("Vafot etgan", died),
        (
            "Tugʻilgan joyi",
            p.home_town.clone().filter(|h| !h.trim().is_empty()),
        ),
        ("Jinsi", p.gender.as_deref().map(gender)),
        ("Tili", p.language.as_deref().map(|l| label("lang", l))),
        (
            "Faol yillari",
            (!years.is_empty()).then(|| years.join(" – ")),
        ),
        ("Qon guruhi", p.blood_type.clone()),
        ("Sevimli", p.favorites.filter(|f| *f > 0).map(num)),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k, v)))
    .collect();
    // Ovoz bergan rollari: sahifalab; bir nechta tilda bo'lsa — til belgisi
    let pages = p.voiced.len().div_ceil(ROLES_PER_PAGE).max(1);
    let page = page.clamp(1, pages);
    let langs: std::collections::BTreeSet<&str> = p
        .voiced
        .iter()
        .filter_map(|v| v.language.as_deref())
        .collect();
    let roles = p
        .voiced
        .iter()
        .skip((page - 1) * ROLES_PER_PAGE)
        .take(ROLES_PER_PAGE);
    // Ishlagan animelari — yillar bo'yicha (yangilari oldin)
    let mut by_year: Vec<(Option<u16>, Vec<&api::StaffRole>)> = Vec::new();
    for s in &p.staff {
        match by_year.last_mut() {
            Some((y, v)) if *y == s.title.year => v.push(s),
            _ => by_year.push((s.title.year, vec![s])),
        }
    }
    let base = person_href(p.id);
    html! {
        section.pp-hero {
            div.pp-head {
                div.pp-photo {
                    @if let Some(i) = &p.image {
                        a href=[i.max().map(|m| m.url.as_str())] data-lb="poster" data-lb-caption=(p.name) aria-label="Rasmni kattalashtirish" { (img(i.max(), &p.name, true)) }
                    } @else { (avatar(None, &p.name, "av-poster")) }
                }
                div.pp-id {
                    @if !p.occupations.is_empty() { p.pp-occ { @for o in &p.occupations { span { (occupation(o)) } } } }
                    h1.pp-name { (p.name) }
                    @if let Some(n) = &p.name_native { p.chp-native lang="ja" { (n) } }
                    @if !p.alt_names.is_empty() { p.chp-alt { "Boshqa ismlari: " (p.alt_names.join(" · ")) } }
                    div.pp-counts {
                        @if !p.voiced.is_empty() { a href="#roles" { b { (num(p.voiced.len() as u64)) } " rol" } }
                        @if !p.staff.is_empty() { a href="#works" { b { (num(p.staff.len() as u64)) } " anime ustida ishlagan" } }
                        @if let Some(w) = website { a href=(w) target="_blank" rel="noopener nofollow" { (icon("external", "i-3_5")) "Rasmiy sayt" } }
                    }
                }
            }
            @if !strip.is_empty() {
                dl.pp-strip { @for (k, v) in &strip { div { dt { (k) } dd { (v) } } } }
            }
            @if !facts.is_empty() {
                dl.chp-facts { @for (k, v) in &facts { div { dt { (k) } dd { (inline(v)) } } } }
            }
            (description(&paras))
        }
        @if !p.voiced.is_empty() {
            section.sec.reveal #roles aria-labelledby="h-vr" {
                div.sec-head { div { h2 #h-vr { "Ovoz bergan rollari" " " span.sec-count { (num(p.voiced.len() as u64)) } } p { "Personaj va anime" } } }
                div.pp-roles {
                    @for v in roles {
                        a.pp-role href=(character_href(v.character.id)) {
                            @let char_img = v.character.image.as_ref().and_then(|i| i.small());
                            @let poster = v.title.poster.as_ref().and_then(|i| i.small());
                            @let adult = super::gate::sensitive_card(&v.title);
                            // Personaj rasmi bo'lmasa — anime posteri (burchakda esa personaj harfi)
                            span.pp-role-art.adult[adult && char_img.is_none()] {
                                @if let Some(i) = char_img { (img(Some(i), "", false)) }
                                @else if let Some(i) = poster { (img(Some(i), "", false)) }
                                @else { (avatar(None, &v.character.name, "av-poster")) }
                                @if char_img.is_some() {
                                    span.pp-role-poster.adult[adult] {
                                        @if let Some(i) = poster { (img(Some(i), "", false)) } @else { (avatar(None, &v.title.title, "av-poster")) }
                                    }
                                } @else if poster.is_some() {
                                    span.pp-role-badge { (avatar(None, &v.character.name, "av-va")) }
                                }
                            }
                            span.pp-role-name { (v.character.name) }
                            span.pp-role-title { (v.title.title) }
                            span.pp-role-meta {
                                @if let Some(r) = &v.character.role { span.ch-role.(format!("r-{}", r.to_lowercase())) { (label("role", r)) } }
                                @if langs.len() > 1 { @if let Some(l) = &v.language { span { (label("lang", l)) } } }
                                @if let Some(y) = v.title.year { span { (y) } }
                            }
                        }
                    }
                }
                (super::fandub::pager(|n| if n > 1 { format!("{base}?page={n}#roles") } else { format!("{base}#roles") }, page as u32, pages as u32))
            }
        }
        @if !p.staff.is_empty() {
            section.sec.reveal #works aria-labelledby="h-wk" {
                div.sec-head { div { h2 #h-wk { "Ishlagan animelari" " " span.sec-count { (num(p.staff.len() as u64)) } } p { "Jamoadagi vazifalari, yillar boʻyicha" } } }
                div.pp-years {
                    @for (y, list) in &by_year {
                        div.pp-year {
                            span.pp-y.mono { @if let Some(y) = y { (y) } @else { "—" } }
                            div.pp-works {
                                @for s in list {
                                    a.pp-work href=(super::anime::kind_href(&s.title.kind, s.title.id)) {
                                        span.pp-work-thumb.adult[super::gate::sensitive_card(&s.title)] {
                                            @if let Some(i) = s.title.poster.as_ref().and_then(|i| i.small()) { (img(Some(i), "", false)) } @else { (avatar(None, &s.title.title, "av-poster")) }
                                        }
                                        span.pp-work-body {
                                            span.pp-work-title { (s.title.title) }
                                            span.pp-work-roles { (s.roles.join(" · ")) }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn description_markup() {
        let (facts, paras) = parse_desc(
            "__Height:__ 170 cm\n__Age:__ ~!17!~\n\nShinichi is __brave__.<br>He has ~!a secret!~ <script>x</script>\n\n(Source: AniList)",
        );
        assert_eq!(
            facts,
            vec![
                ("Height".into(), "170 cm".into()),
                ("Age".into(), "~!17!~".into())
            ]
        );
        assert_eq!(paras.len(), 2);
        let h = inline(&paras[0]).into_string();
        assert!(
            h.contains("<b>brave</b>")
                && h.contains("class=\"spl\"")
                && h.contains("&lt;script&gt;")
                && h.contains("<br>")
        );
        assert!(!h.contains("<script>"));
    }

    #[test]
    fn renders_character() {
        let c: CharacterInfo = serde_json::from_str(
            r#"{"id":1,"name":"Shinichi Izumi","name_native":"泉新一","alt_names":["Shin"],"description":"__Height:__ 170\n\nText","gender":"Male","age":"17",
            "favorites":3820,"birth":{"month":6,"day":15},"appearances":[{"title":{"id":973,"title":"Parazit"},"role":"MAIN",
            "voice_actors":[{"id":5,"name":"Nobunaga Shimazaki","language":"Japanese"}],"fandub_cast":[{"fandub":{"id":2,"slug":"anibla","name":"Anibla"}}]}]}"#,
        )
        .unwrap();
        let h = render_character(&c).into_string();
        for s in [
            "Shinichi Izumi",
            "泉新一",
            "Shin",
            "Erkak",
            "17",
            "15-iyun",
            "3\u{202F}820",
            "Height",
            "Bosh qahramon",
            "/person/5",
            "Yaponcha",
            "/fandub/anibla",
            "Oʻzbekcha",
            "/manga/973",
        ] {
            assert!(h.contains(s), "yo'q: {s}");
        }
    }

    #[test]
    fn renders_person() {
        let p: PersonInfo = serde_json::from_str(
            r#"{"id":5,"name":"Adam Gibbs","birth":{"year":1986,"month":6,"day":15},"age":40,"gender":"Male","occupations":["Voice Actor"],
            "language":"English","home_town":"Athens, Texas","favorites":377,
            "voiced":[{"title":{"id":53,"title":"Qora Klever","year":2026},"language":"English","character":{"id":9,"name":"Asta","role":"MAIN"}}],
            "staff":[{"title":{"id":1,"title":"A","year":2020},"roles":["Director"]},{"title":{"id":2,"title":"B","year":2020},"roles":["ADR"]}]}"#,
        )
        .unwrap();
        let h = render_person(&p, 1).into_string();
        for s in [
            "Adam Gibbs",
            "Ovoz aktyori",
            "15-iyun, 1986 (40 yosh)",
            "Athens, Texas",
            "Inglizcha",
            "/character/9",
            "Asta",
            "Qora Klever",
            "Director",
            "2020",
        ] {
            assert!(h.contains(s), "yo'q: {s}");
        }
        // 2020-yil ikki animesi bitta guruhda
        assert_eq!(h.matches("class=\"pp-year\"").count(), 1);
    }
}
