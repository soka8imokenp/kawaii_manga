//! Arena (`/forum/arena`, `/forum/arena/{slug}`): Kawaii Awards — har fasl (va yil) bitta tadbir, ichida barcha
//! nominatsiyalar (anime, personaj, davomi, yangi anime, opening, ending, o'zbekcha dublyaj), har birida bitta ovoz.
//! Nomzodlar — kawaii-api'dagi haqiqiy animelar, personajlar, qo'shiqlar va fandublar (fasl bo'yicha eng mashhurlari,
//! 10 daqiqa kesh). Tugagan fasllar — "Arxiv"da: har nominatsiyaning top-3 (podium) va qolganlar. Hamjamiyat
//! so'rovnomalari (forumdagi so'rovnoma/versus mavzulari) — alohida, norasmiy.
//! Bosqich sanalari — `build()` jadvalida, holat (kutilmoqda / faol / yakunlangan) hozirgi vaqtdan (Toshkent, UTC+5).
//! Forum sahifasi `panel` (Arena) va `events_table` (Tadbirlar) ni oladi.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::Path;
use axum::response::Response;
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, TimeZone, Utc};
use maud::{Markup, html};

use super::anime::{avatar, img};
use super::icons::icon;
use crate::api::{self, ImgVariant};

#[derive(Clone)]
pub struct Nominee {
    pub name: String,
    pub sub: String,
    pub image: Option<ImgVariant>,
    /// Nomzod sahifasi (anime, personaj, fandub) — ovoz kaliti ham shu
    pub href: String,
    pub votes: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Upcoming,
    Active,
    Finished,
}

/// Nomzod kartasining ko'rinishi: poster (anime, personaj) yoki qator (qo'shiq — anime muqovasi bilan, fandub — logo)
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Poster,
    Song,
    Logo,
}

pub struct Stage {
    pub name: &'static str,
    pub from: NaiveDate,
    pub to: NaiveDate,
}

pub struct Category {
    pub slug: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub shape: Shape,
    pub nominees: Vec<Nominee>,
}

/// Bitta Kawaii Awards tadbiri (fasl yoki yil)
pub struct Contest {
    pub slug: &'static str,
    /// Qisqa nom ("Kuz 2026")
    pub name: &'static str,
    pub title: &'static str,
    pub lead: &'static str,
    pub stages: Vec<Stage>,
    pub categories: Vec<Category>,
}

fn tz() -> FixedOffset {
    FixedOffset::east_opt(5 * 3600).expect("UTC+5")
}

pub fn today() -> NaiveDate {
    Utc::now().with_timezone(&tz()).date_naive()
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("sana")
}

/// Kun oxiri (23:59:59, Toshkent)
fn end_of(d: NaiveDate) -> DateTime<FixedOffset> {
    tz().from_local_datetime(&d.and_hms_opt(23, 59, 59).expect("vaqt")).single().expect("vaqt")
}

fn start_of(d: NaiveDate) -> DateTime<FixedOffset> {
    tz().from_local_datetime(&d.and_hms_opt(0, 0, 0).expect("vaqt")).single().expect("vaqt")
}

const MONTHS: [&str; 12] = ["yan", "fev", "mar", "apr", "may", "iyun", "iyul", "avg", "sen", "okt", "noy", "dek"];

pub fn short_date(d: NaiveDate) -> String {
    format!("{} {}", d.day(), MONTHS[d.month0() as usize])
}

fn span_dates(a: NaiveDate, b: NaiveDate) -> String {
    if a == b {
        short_date(a)
    } else if a.month() == b.month() {
        format!("{}–{} {}", a.day(), b.day(), MONTHS[b.month0() as usize])
    } else {
        format!("{} – {}", short_date(a), short_date(b))
    }
}

impl Contest {
    pub fn status(&self) -> Status {
        let t = today();
        if t < self.stages[0].from {
            Status::Upcoming
        } else if t > self.stages[self.stages.len() - 1].to {
            Status::Finished
        } else {
            Status::Active
        }
    }

    /// Hozirgi bosqich (faol bo'lsa)
    pub fn stage(&self) -> Option<usize> {
        let t = today();
        self.stages.iter().position(|s| t >= s.from && t <= s.to)
    }

    /// Ovoz berish ochiqmi ("Ovoz berish" bosqichi)
    pub fn voting(&self) -> bool {
        self.stage().is_some_and(|i| self.stages[i].name == "Ovoz berish")
    }

    /// Natijalar ko'rsatiladimi (natijalar bosqichi boshlangan yoki tadbir tugagan)
    pub fn results(&self) -> bool {
        let last = &self.stages[self.stages.len() - 1];
        today() >= last.from
    }

    /// Hisoblagich: nima tugaydi / boshlanadi va qachon
    pub fn countdown(&self) -> Option<(&'static str, DateTime<FixedOffset>)> {
        match self.status() {
            Status::Upcoming => Some(("Boshlanishiga", start_of(self.stages[0].from))),
            Status::Active => {
                let i = self.stage()?;
                let label = if self.stages[i].name == "Ovoz berish" { "Ovoz yopilishiga" } else { "Keyingi bosqichga" };
                Some((label, end_of(self.stages[i].to)))
            }
            Status::Finished => None,
        }
    }

    pub fn href(&self) -> String {
        format!("/forum/arena/{}", self.slug)
    }
}

/// Namunaviy ovozlar: nom va tadbirdan barqaror
fn votes(slug: &str, name: &str) -> u32 {
    let h = slug.bytes().chain(name.bytes()).fold(2166136261u32, |a, b| (a ^ b as u32).wrapping_mul(16777619));
    180 + h % 1400
}

fn with_votes(slug: &str, mut v: Vec<Nominee>) -> Vec<Nominee> {
    for n in &mut v {
        n.votes = votes(slug, &n.name);
    }
    v
}

// ── Ma'lumot (kawaii-api, 10 daqiqa kesh) ───────────────────────────────────

pub async fn contests() -> Arc<Vec<Contest>> {
    static CACHE: Mutex<Option<(Instant, Arc<Vec<Contest>>)>> = Mutex::new(None);
    if let Some((at, v)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && at.elapsed() < Duration::from_secs(600)
    {
        return v.clone();
    }
    let built = match tokio::time::timeout(Duration::from_secs(8), build()).await {
        Ok(v) if v.iter().any(|c| !c.categories.is_empty()) => Arc::new(v),
        _ => {
            if let Some((_, v)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                return v.clone();
            }
            return Arc::new(Vec::new());
        }
    };
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), built.clone()));
    built
}

fn title_nominee(c: &api::Card) -> Nominee {
    Nominee {
        name: c.title.clone(),
        sub: [c.format.as_deref().map(|f| crate::fmt::label("format", f)), c.episodes.map(|e| format!("{e} ep"))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
        image: c.poster.as_ref().and_then(|p| p.small()).cloned(),
        href: super::layout::anime_href(c.id),
        votes: 0,
    }
}

/// Har animedan bosh personajlar (rasmi borlari)
async fn main_characters(cards: &[&api::Card], per: usize) -> Vec<Nominee> {
    let lists = futures::future::join_all(cards.iter().map(|c| api::get().characters(c.id, 1))).await;
    let mut out = Vec::new();
    for (c, l) in cards.iter().zip(lists) {
        for ch in l.data.iter().filter(|ch| ch.role.as_deref() == Some("MAIN")).filter(|ch| ch.image.as_ref().and_then(|i| i.small()).is_some()).take(per) {
            out.push(Nominee {
                name: ch.name.clone(),
                sub: c.title.clone(),
                image: ch.image.as_ref().and_then(|i| i.small()).cloned(),
                href: super::people::character_href(ch.id),
                votes: 0,
            });
        }
    }
    out
}

/// Opening va endinglar: har animedan birinchisi (qo'shiq nomi va ijrochisi bori). Kalit — anime sahifasi.
async fn songs(cards: &[&api::Card]) -> (Vec<Nominee>, Vec<Nominee>) {
    let lists = futures::future::join_all(cards.iter().map(|c| api::get().themes(c.id))).await;
    let (mut op, mut ed) = (Vec::new(), Vec::new());
    for (c, l) in cards.iter().zip(lists) {
        for (kind, out) in [("OP", &mut op), ("ED", &mut ed)] {
            if let Some(t) = l.data.iter().find(|t| t.kind == kind && t.song.as_deref().is_some_and(|s| !s.is_empty())) {
                out.push(Nominee {
                    name: t.song.clone().unwrap_or_default(),
                    sub: [t.artist.clone(), Some(c.title.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                    image: c.poster.as_ref().and_then(|p| p.small()).cloned(),
                    href: super::layout::anime_href(c.id),
                    votes: 0,
                });
            }
        }
    }
    (op, ed)
}

fn is_sequel(c: &api::Card) -> bool {
    c.title.contains("fasl") || c.title.contains("bo'lim") || c.title.contains("boʻlim") || c.title.chars().last().is_some_and(|ch| ch.is_ascii_digit())
}

fn cat(slug: &'static str, name: &'static str, icon: &'static str, shape: Shape, nominees: Vec<Nominee>) -> Category {
    Category { slug, name, icon, shape, nominees }
}

async fn build() -> Vec<Contest> {
    let a = api::get();
    let q = |s: &str, n: u32| format!("kind=anime&season={s}&year=2026&sort=popularity&limit={n}");
    let (qf, qs) = (q("FALL", 20), q("SUMMER", 12));
    let (fall, summer, voices) = tokio::join!(a.titles(&qf), a.titles(&qs), a.recent_voices(None, None, 100));
    let clean = |r: Result<Arc<api::List<api::Card>>, api::Error>| -> Vec<api::Card> {
        r.map(|l| l.data.iter().filter(|c| !super::gate::sensitive_card(c) && c.poster.is_some()).cloned().collect()).unwrap_or_default()
    };
    let (fall, summer) = (clean(fall), clean(summer));
    let fall_refs: Vec<&api::Card> = fall.iter().collect();
    let summer_refs: Vec<&api::Card> = summer.iter().collect();
    let (f6, s6) = (&fall_refs[..fall_refs.len().min(6)], &summer_refs[..summer_refs.len().min(6)]);
    let (f8, s8) = (&fall_refs[..fall_refs.len().min(8)], &summer_refs[..summer_refs.len().min(8)]);
    let (fall_chars, summer_chars, (fall_op, fall_ed), (summer_op, summer_ed)) =
        tokio::join!(main_characters(f6, 1), main_characters(s6, 1), songs(f8), songs(s8));
    // Dublyaj: shu davrda eng ko'p epizod ovozlagan fandublar
    let mut dubs: Vec<(String, String, Option<ImgVariant>, u32)> = Vec::new();
    for v in voices.map(|l| l.data).unwrap_or_default() {
        match dubs.iter_mut().find(|d| d.0 == v.fandub.name) {
            Some(d) => d.3 += 1,
            None => dubs.push((v.fandub.name.clone(), v.fandub.slug.clone(), v.fandub.logo.as_ref().and_then(|l| l.small()).cloned(), 1)),
        }
    }
    dubs.sort_by_key(|d| std::cmp::Reverse(d.3));
    let dub_noms: Vec<Nominee> = dubs
        .into_iter()
        .take(6)
        .map(|(name, slug, logo, n)| Nominee { name, sub: format!("{n} ta yangi epizod"), image: logo, href: format!("/fandub/{slug}"), votes: 0 })
        .collect();

    let season = |slug: &str, list: &[api::Card], chars: Vec<Nominee>, op: Vec<Nominee>, ed: Vec<Nominee>, dub: Vec<Nominee>| {
        let mut cats = vec![
            cat("anime", "Mavsum animesi", "trophy", Shape::Poster, list.iter().take(6).map(title_nominee).collect()),
            cat("personaj", "Mavsum personaji", "users", Shape::Poster, chars),
            cat("yangi", "Eng yaxshi yangi anime", "star", Shape::Poster, list.iter().filter(|c| !is_sequel(c)).take(6).map(title_nominee).collect()),
            cat("davomi", "Eng yaxshi davomi", "layers", Shape::Poster, list.iter().filter(|c| is_sequel(c)).take(6).map(title_nominee).collect()),
            cat("opening", "Eng yaxshi opening", "music", Shape::Song, op.into_iter().take(6).collect()),
            cat("ending", "Eng yaxshi ending", "music", Shape::Song, ed.into_iter().take(6).collect()),
            cat("dublyaj", "Eng yaxshi oʻzbekcha dublyaj", "t-dubbing", Shape::Logo, dub),
        ];
        cats.retain(|c| c.nominees.len() >= 2);
        for c in &mut cats {
            c.nominees = with_votes(slug, std::mem::take(&mut c.nominees));
        }
        cats
    };

    let mut out = Vec::new();
    if !fall.is_empty() {
        out.push(Contest {
            slug: "kuz-2026",
            name: "Kuz 2026",
            title: "Kawaii Awards · Kuz 2026",
            lead: "Faslning eng yaxshi animesi, personaji, opening va endingi, oʻzbekcha dublyaji — hammasi bitta byulletenda. Har nominatsiyada bitta ovoz.",
            stages: vec![
                Stage { name: "Nomzodlar", from: date(2026, 11, 10), to: date(2026, 11, 19) },
                Stage { name: "Ovoz berish", from: date(2026, 11, 20), to: date(2026, 12, 20) },
                Stage { name: "Natijalar", from: date(2026, 12, 21), to: date(2026, 12, 22) },
            ],
            categories: season("kuz-2026", &fall, fall_chars, fall_op, fall_ed, dub_noms),
        });
    }
    if !summer.is_empty() {
        out.push(Contest {
            slug: "yoz-2026",
            name: "Yoz 2026",
            title: "Kawaii Awards · Yoz 2026",
            lead: "Yoz faslining gʻoliblari — hamjamiyat ovozi bilan.",
            stages: vec![
                Stage { name: "Nomzodlar", from: date(2026, 8, 25), to: date(2026, 9, 5) },
                Stage { name: "Ovoz berish", from: date(2026, 9, 6), to: date(2026, 9, 25) },
                Stage { name: "Natijalar", from: date(2026, 9, 26), to: date(2026, 9, 27) },
            ],
            categories: season("yoz-2026", &summer, summer_chars, summer_op, summer_ed, Vec::new()),
        });
    }
    out.push(Contest {
        slug: "yil-2026",
        name: "2026-yil",
        title: "Kawaii Awards · 2026-yil",
        lead: "Yilning eng yaxshilari: fasllar gʻoliblari va sizning takliflaringiz bitta katta ovozda.",
        stages: vec![
            Stage { name: "Nomzodlar", from: date(2027, 1, 5), to: date(2027, 1, 12) },
            Stage { name: "Ovoz berish", from: date(2027, 1, 13), to: date(2027, 2, 1) },
            Stage { name: "Natijalar", from: date(2027, 2, 2), to: date(2027, 2, 3) },
        ],
        categories: Vec::new(),
    });
    out
}

// ── Forumning "Arena" paneli ────────────────────────────────────────────────

/// Qisqa holat (tanlash kartasida): klass va matn
fn status_short(c: &Contest) -> (&'static str, &'static str) {
    match c.status() {
        _ if c.results() => ("", "Natijalar"),
        Status::Active if c.voting() => ("is-live", "Ovoz ochiq"),
        Status::Active => ("is-soon", "Nomzodlar"),
        Status::Upcoming => ("is-soon", "Tez orada"),
        Status::Finished => ("", "Yakunlandi"),
    }
}

/// Hisoblagich: kun, soat, daqiqa, soniya (`app.js` `[data-countdown]` har soniyada yangilaydi, raqamlar aylanadi)
fn countdown(label: &str, at: DateTime<FixedOffset>) -> Markup {
    let left = (at.timestamp() - Utc::now().timestamp()).max(0);
    let parts = [(left / 86400, "kun"), (left / 3600 % 24, "soat"), (left / 60 % 60, "daq"), (left % 60, "son")];
    html! {
        div.ar-count data-countdown=(at.to_rfc3339()) {
            span.ar-count-l { (icon("clock", "i-4")) (label) }
            div.ar-count-v {
                @for (v, l) in parts {
                    span.ar-cd { b.mono { @for ch in format!("{v:02}").chars() { span.ar-dg { i { (ch) } } } } small { (l) } }
                }
            }
        }
    }
}

/// Bosqichlar: chiziq ustidagi nuqtalar (o'tgani — belgi, hozirgisi — binafsha)
fn steps(c: &Contest) -> Markup {
    let t = today();
    html! {
        ol.ar-steps {
            @for (i, s) in c.stages.iter().enumerate() {
                @let (done, now) = (t > s.to, t >= s.from && t <= s.to);
                li.is-done[done].is-now[now] {
                    span.ar-step-n.mono { @if done { (icon("check", "i-3_5")) } @else { (i + 1) } }
                    span.ar-step-t { b { (s.name) } small.mono { (span_dates(s.from, s.to)) @if now { " · hozir" } } }
                }
            }
        }
    }
}

/// Qanday ishlaydi: uchta qadam va qoida
fn how() -> Markup {
    let items = [
        ("Nominatsiyani tanlang", "Har birida — alohida ovoz"),
        ("Nomzodga bosing", "Ovoz darhol saqlanadi"),
        ("Fikringiz oʻzgardimi?", "Yopilguncha boshqasini tanlang"),
    ];
    html! {
        div.ar-how {
            ol {
                @for (i, (b, s)) in items.iter().enumerate() {
                    li { span.mono { (i + 1) } span { b { (b) } small { (s) } } }
                }
            }
            p.ar-rule { "Ovoz berish — Kawaii ID bilan, akkaunt kamida 7 kunlik boʻlishi kerak. Ikkinchi akkaunt va uyushgan ovozlar bekor qilinadi. Nomzod haqida oʻqish — nomi ostidagi «Batafsil»." }
        }
    }
}

/// Bazadagi ovozlar: (tadbir, nominatsiya) → (nomzod → ovozlar)
pub type Votes = HashMap<(String, String), HashMap<String, i64>>;

/// Ovoz berish mumkinmi: "Ovoz berish" bosqichi va shu nominatsiyadagi nomzod
pub fn can_vote(list: &[Contest], contest: &str, slot: &str, choice: &str) -> bool {
    list.iter()
        .find(|c| c.slug == contest)
        .is_some_and(|c| c.voting() && c.categories.iter().any(|cat| cat.slug == slot && cat.nominees.iter().any(|n| n.href == choice)))
}

/// "Arena" paneli. Yuqorida kartalar: Kawaii Awards (joriy va kelgusi tadbirlar), "Arxiv" (o'tganlari) va
/// "Hamjamiyat" (foydalanuvchilar so'rovnomalari, norasmiy). Tugagan tadbir tanlansa — "Arxiv" ichida ochiladi.
pub fn panel(list: &[Contest], pick: Option<&str>, votes: &Votes, polls: &[&crate::forum::Topic]) -> Markup {
    if list.is_empty() {
        return super::ui::empty_state("trophy", "Arena hozircha yopiq", "Maʼlumot yuklanmadi — birozdan keyin qayta oching");
    }
    let live: Vec<&Contest> = list.iter().filter(|c| !c.results()).collect();
    let mut past: Vec<&Contest> = list.iter().filter(|c| c.results()).collect();
    past.sort_by_key(|c| std::cmp::Reverse(c.stages[0].from));
    let picked = pick.and_then(|s| list.iter().find(|c| c.slug == s));
    // Qaysi karta tanlangan: tadbir slug'i, "arxiv" yoki "hamjamiyat"
    let tab = match (pick, picked) {
        (Some("hamjamiyat"), _) => "hamjamiyat",
        (Some("arxiv"), _) => "arxiv",
        (_, Some(c)) if c.results() => "arxiv",
        (_, Some(c)) => c.slug,
        _ => live.iter().find(|c| c.voting()).or(live.first()).map_or("arxiv", |c| c.slug),
    };
    let opened = picked.filter(|c| c.results());
    html! {
        div.ar data-arena {
            nav.ar-pick role="tablist" aria-label="Ovoz berishlar" data-tabs style={ "--n:" (live.len() + 1) } {
                span.ar-pick-l { span.mark aria-hidden="true" {} "Kawaii Awards · rasmiy" }
                span.ar-pick-l.is-com { (icon("users", "i-3_5")) "Hamjamiyat" }
                @for c in &live {
                    @let (sc, st) = status_short(c);
                    a.ar-pc role="tab" id={ "g-" (c.slug) } href=(c.href()) data-url=(c.href()) aria-controls={ "gp-" (c.slug) } aria-selected=(if tab == c.slug { "true" } else { "false" }) {
                        span.ar-pc-top {
                            span.ar-pc-ic { span.mark aria-hidden="true" {} }
                            span class={ "ar-pc-st " (sc) } { i {} (st) }
                        }
                        b { (c.name) }
                        small {
                            @if c.categories.is_empty() { "Nomzodlar " (short_date(c.stages[0].from)) " da" }
                            @else { (c.categories.len()) " nominatsiya" }
                            " · " (span_dates(c.stages[0].from, c.stages[c.stages.len() - 1].to))
                        }
                    }
                }
                a.ar-pc role="tab" id="g-arxiv" href="/forum/arena/arxiv" data-url="/forum/arena/arxiv" aria-controls="gp-arxiv" aria-selected=(if tab == "arxiv" { "true" } else { "false" }) {
                    span.ar-pc-top { span.ar-pc-ic { (icon("trophy", "i-4")) } span.ar-pc-st { (past.len()) " ta" } }
                    b { "Arxiv" }
                    small { "Oʻtgan mavsumlar gʻoliblari" }
                }
                a.ar-pc.is-com role="tab" id="g-hamjamiyat" href="/forum/arena/hamjamiyat" data-url="/forum/arena/hamjamiyat" aria-controls="gp-hamjamiyat" aria-selected=(if tab == "hamjamiyat" { "true" } else { "false" }) {
                    span.ar-pc-top { span.ar-pc-ic { (icon("users", "i-4")) } span.ar-pc-st { (polls.len()) " ta" } }
                    b { "Foydalanuvchilar ovozlari" }
                    small { "Soʻrovnoma va versuslar" }
                }
            }
            @for c in &live {
                div.ar-pane role="tabpanel" id={ "gp-" (c.slug) } aria-labelledby={ "g-" (c.slug) } hidden[tab != c.slug] { (contest(c, votes)) }
            }
            div.ar-pane role="tabpanel" id="gp-arxiv" aria-labelledby="g-arxiv" hidden[tab != "arxiv"] {
                @match opened {
                    Some(c) => {
                        a.ar-back href="/forum/arena/arxiv" { (icon("chevron-left", "i-4")) "Barcha mavsumlar" }
                        (contest(c, votes))
                    }
                    None => (archive(&past, votes)),
                }
            }
            div.ar-pane role="tabpanel" id="gp-hamjamiyat" aria-labelledby="g-hamjamiyat" hidden[tab != "hamjamiyat"] {
                (community_pane(polls))
            }
        }
    }
}

/// Arxiv: tugagan tadbirlar — har biri karta, ichida nominatsiyalar g'oliblari
fn archive(past: &[&Contest], votes: &Votes) -> Markup {
    if past.is_empty() {
        return super::ui::empty_state("trophy", "Arxiv hozircha boʻsh", "Birinchi mavsum yakunlangach gʻoliblar shu yerda saqlanadi");
    }
    html! {
        div.ar-arch {
            @for c in past {
                a.ar-ac href=(c.href()) {
                    div.ar-ac-h {
                        span.ar-kind { span.mark aria-hidden="true" {} "Kawaii Awards" }
                        b { (c.name) }
                        small.mono { (span_dates(c.stages[0].from, c.stages[c.stages.len() - 1].to)) }
                    }
                    ul.ar-ac-w {
                        @for cat in &c.categories {
                            @if let Some(w) = ranked(c, cat, votes).first() {
                                li {
                                    span.ar-ac-img.is-logo[cat.shape == Shape::Logo] { (img(w.0.image.as_ref(), "", false)) }
                                    span { small { (cat.name) } b { (w.0.name) } }
                                }
                            }
                        }
                    }
                    span.ar-ac-go { "Natijalarni koʻrish" (icon("chevron-right", "i-4")) }
                }
            }
        }
    }
}

/// Hamjamiyat: forumdagi so'rovnoma va versus mavzulari (Kawaii yakunlariga kirmaydi)
fn community_pane(polls: &[&crate::forum::Topic]) -> Markup {
    html! {
        div.ar-hero.is-com {
            div.ar-hero-t {
                p.ar-kind { (icon("users", "i-4")) "Hamjamiyat" }
                h2 { "Foydalanuvchilar ovozlari" }
                p { "Forum aʼzolari ochgan soʻrovnoma va versuslar. Bular norasmiy — Kawaii Awards natijalariga kirmaydi, har kim oʻz soʻrovnomasini ochishi mumkin." }
            }
            a.btn-watch.ar-new href="/forum/new?format=poll" { (icon("plus", "i-5")) span { "Soʻrovnoma ochish" } }
        }
        @if polls.is_empty() {
            (super::ui::empty_state("forum", "Hozircha soʻrovnoma yoʻq", "Birinchi boʻlib siz oching"))
        } @else {
            div.fm-list { @for t in polls { (super::forum::row(t, false)) } }
        }
    }
}

fn contest(c: &Contest, votes: &Votes) -> Markup {
    html! {
        div.ar-hero {
            div.ar-hero-t {
                p.ar-kind { span.mark aria-hidden="true" {} "Kawaii Awards" }
                h2 { (c.name) }
                p { (c.lead) }
            }
            @if c.results() {
                div.ar-count.is-over { span.ar-count-l { (icon("trophy", "i-4")) "Yakunlandi" } b { "Gʻoliblar eʼlon qilindi" } }
            } @else if let Some((l, at)) = c.countdown() {
                (countdown(l, at))
            }
            (steps(c))
        }
        @if c.results() {
            (results(c, votes))
        } @else {
            @if c.voting() { (how()) }
            (ballot(c))
        }
    }
}

/// Nomzod sahifasiga havola (ovoz berish kartani bosish bilan, o'qish — shu havola)
fn more(n: &Nominee) -> Markup {
    html! { a.ar-more href=(n.href) { "Batafsil" (icon("chevron-right", "i-3_5")) } }
}

fn ballot(c: &Contest) -> Markup {
    if c.categories.is_empty() {
        return html! {
            div.ar-wait {
                (icon("clock", "i-6"))
                b { "Nomzodlar " (short_date(c.stages[0].from)) " kuni eʼlon qilinadi" }
                p { "Kimni koʻrishni xohlaysiz? Taklifingizni forumda yozing." }
            }
        };
    }
    let voting = c.voting();
    let n = c.categories.len();
    html! {
        form.ar-ballot data-ballot[voting] data-contest=(c.slug) {
            aside.ar-nav {
                div.ar-nav-h {
                    span { "Nominatsiyalar" }
                    @if voting { span.ar-progress.mono { b data-ballot-n { "0" } " / " (n) } }
                }
                @if voting { div.ar-prog aria-hidden="true" { i data-ballot-bar {} } }
                div.ar-cats role="tablist" aria-label="Nominatsiyalar" aria-orientation="vertical" data-tabs {
                    @for (i, cat) in c.categories.iter().enumerate() {
                        button.ar-ct role="tab" type="button" id={ "t-" (c.slug) "-" (cat.slug) } aria-controls={ "p-" (c.slug) "-" (cat.slug) } aria-selected=(if i == 0 { "true" } else { "false" }) {
                            span.ar-ct-n.mono { (icon(cat.icon, "i-3_5")) (icon("check", "i-3_5 ar-ct-ok-i")) }
                            span.ar-ct-t {
                                b { (cat.name) }
                                small {
                                    @if voting { span.ar-ct-no { (cat.nominees.len()) " nomzod" } span.ar-ct-ok { "Ovoz berildi" } }
                                    @else { (cat.nominees.len()) " nomzod" }
                                }
                            }
                        }
                    }
                }
            }
            div.ar-cats-p {
                @for (i, cat) in c.categories.iter().enumerate() {
                    div.ar-cat role="tabpanel" id={ "p-" (c.slug) "-" (cat.slug) } aria-labelledby={ "t-" (c.slug) "-" (cat.slug) } hidden[i != 0] {
                        div.ar-cat-h {
                            h3 { (cat.name) }
                            p {
                                @if voting { "Bittasini tanlang · " (cat.nominees.len()) " nomzod" }
                                @else { "Ovoz berish " (c.stages.iter().find(|s| s.name == "Ovoz berish").map_or(String::new(), |s| short_date(s.from))) " kuni ochiladi" }
                            }
                            span.ar-cat-n.mono { (i + 1) " / " (n) }
                        }
                        @if cat.shape == Shape::Poster {
                            div.ar-noms {
                                @for (k, nm) in cat.nominees.iter().enumerate() {
                                    label.ar-nom style={ "--n:" (k) } {
                                        input type="radio" name=(cat.slug) value=(nm.href) disabled[!voting];
                                        span.ar-nom-img {
                                            @if nm.image.is_some() { (img(nm.image.as_ref(), "", false)) } @else { (avatar(None, &nm.name, "av-poster")) }
                                            @if voting {
                                                span.ar-nom-cta { span.ar-cta-v { "Ovoz berish" } span.ar-cta-ok { (icon("check", "i-4")) "Sizning ovozingiz" } }
                                            }
                                        }
                                        b { (nm.name) }
                                        small { (nm.sub) }
                                        (more(nm))
                                    }
                                }
                            }
                        } @else {
                            div.ar-noms.is-row.is-logo[cat.shape == Shape::Logo] {
                                @for (k, nm) in cat.nominees.iter().enumerate() {
                                    label.ar-nom style={ "--n:" (k) } {
                                        input type="radio" name=(cat.slug) value=(nm.href) disabled[!voting];
                                        span.ar-nom-img { @if nm.image.is_some() { (img(nm.image.as_ref(), "", false)) } @else { (avatar(None, &nm.name, "av-poster")) } }
                                        b { @if cat.shape == Shape::Song { "«" (nm.name) "»" } @else { (nm.name) } }
                                        small { (nm.sub) }
                                        (more(nm))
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

/// Natija tartibi: namunaviy + bazadagi ovozlar, foiz bilan
fn ranked<'a>(c: &Contest, cat: &'a Category, votes: &Votes) -> Vec<(&'a Nominee, f32)> {
    let live = votes.get(&(c.slug.to_string(), cat.slug.to_string()));
    let count = |n: &Nominee| n.votes as i64 + live.and_then(|v| v.get(&n.href)).copied().unwrap_or(0);
    let mut v: Vec<(&Nominee, i64)> = cat.nominees.iter().map(|n| (n, count(n))).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    let total = v.iter().map(|x| x.1).sum::<i64>().max(1) as f32;
    v.into_iter().map(|(n, k)| (n, k as f32 / total * 100.0)).collect()
}

/// Natijalar: har nominatsiya — top-3 podium (1-o'rin o'rtada, kattaroq) va qolganlar ro'yxati
fn results(c: &Contest, votes: &Votes) -> Markup {
    html! {
        div.ar-results {
            @for cat in &c.categories {
                @let r = ranked(c, cat, votes);
                section.ar-rc {
                    div.ar-cat-h {
                        h3 { (icon(cat.icon, "i-4_5")) (cat.name) }
                        p { "Top-3 · " (cat.nominees.len()) " nomzod" }
                    }
                    ol.ar-pod.is-row[cat.shape != Shape::Poster].is-logo[cat.shape == Shape::Logo] {
                        @for (i, (n, pc)) in r.iter().take(3).enumerate() {
                            li class={ "ar-pod-i is-" (i + 1) } {
                                a.ar-pod-img href=(n.href) { (img(n.image.as_ref(), "", false)) span.ar-pod-n.mono { (i + 1) } }
                                a.ar-pod-t href=(n.href) { b { (n.name) } small { (n.sub) } }
                                span.ar-pod-pc.mono { (format!("{pc:.1}%")) }
                            }
                        }
                    }
                    @if r.len() > 3 {
                        ol.ar-res start="4" {
                            @for (i, (n, pc)) in r.iter().enumerate().skip(3) {
                                li style={ "--w:" (format!("{pc:.1}")) "%;--n:" (i) } {
                                    span.mono { (i + 1) }
                                    span.ar-res-img { (img(n.image.as_ref(), "", false)) }
                                    a href=(n.href) { b { (n.name) } small { (n.sub) } }
                                    span.mono { (format!("{pc:.1}%")) }
                                    i.ar-res-bar {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Taqvim yozuvi: arena bosqichi yoki forum tadbiri
pub struct Event {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub name: String,
    pub place: &'static str,
    pub href: String,
}

pub fn events(list: &[Contest]) -> Vec<Event> {
    let t = today();
    let mut v: Vec<Event> = list
        .iter()
        .flat_map(|c| c.stages.iter().map(move |s| (c, s)))
        .filter(|(_, s)| s.to >= t - chrono::Duration::days(30) && s.from <= t + chrono::Duration::days(90))
        .map(|(c, s)| Event { from: s.from, to: s.to, name: format!("{} — {}", c.title, s.name.to_lowercase()), place: "Arena", href: c.href() })
        .collect();
    v.push(Event { from: date(2026, 11, 15), to: date(2026, 11, 15), name: "Kawaii kinokechasi".into(), place: "Toshkent", href: "/forum/t2".into() });
    v.push(Event { from: date(2026, 12, 14), to: date(2026, 12, 15), name: "Kosplay tanlovi".into(), place: "Festival", href: "/forum/t15".into() });
    v.sort_by_key(|e| (e.from, e.to));
    v
}

pub fn events_table(list: &[Event]) -> Markup {
    let t = today();
    html! {
        div.ar-events {
            @for (i, e) in list.iter().enumerate() {
                @let (past, now) = (e.to < t, e.from <= t && e.to >= t);
                a.ar-ev.is-past[past].is-now[now] href=(e.href) style={ "--n:" (i.min(10)) } {
                    span.ar-ev-d.mono { (span_dates(e.from, e.to)) }
                    b { (e.name) }
                    span.ar-ev-p { (e.place) }
                    span.ar-ev-s { @if now { "Hozir" } @else if past { "Oʻtdi" } @else { (short_date(e.from)) " dan" } }
                }
            }
        }
    }
}

// ── Manzillar: forumning "Arena" paneli ─────────────────────────────────────

pub async fn list() -> Response {
    super::forum::arena(None).await
}

pub async fn contest_page(Path(slug): Path<String>) -> Response {
    super::forum::arena(Some(&slug)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_in_uzbek() {
        assert_eq!(short_date(date(2026, 11, 20)), "20 noy");
        assert_eq!(span_dates(date(2026, 11, 10), date(2026, 11, 16)), "10–16 noy");
        assert_eq!(span_dates(date(2026, 11, 20), date(2026, 12, 20)), "20 noy – 20 dek");
    }

    #[test]
    fn votes_are_stable() {
        assert_eq!(votes("a", "Maomao"), votes("a", "Maomao"));
        assert!(votes("a", "Maomao") >= 180);
    }
}
