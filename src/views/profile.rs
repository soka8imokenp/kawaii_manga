//! Profil (`/profil`, boshqaniki — `/u/{username}`). Hamma Kawaii servislarida bir xil qobiq (`shell`): tepasi —
//! Kawaii ID'dan (banner va uning "nuri", avatar va ramka, ism, sarlavha, daraja, rang, Pass, bio, ulashish), ostida —
//! shu servisning raqamlari, vitrina (hozir ko'rayotgani) va tablar. Tablar ichi servisniki: bu yerda — anime
//! ro'yxatlari (holatlar, filtr, tartib, tahrirlash), sevimlilar, izohlar, faollik va Kawaii ID (daraja, Pass, nishonlar).
//!
//! Kawaii ID ma'lumoti `GET id.kawaii.uz/api/v1/me` dan foydalanuvchining o'z cookie'si bilan (server tomondan) olinadi;
//! olib bo'lmasa — JWT'dagi qisqa ma'lumot bilan. Servis ma'lumoti — saytning o'z bazasi (`lists`, `social`).

use std::collections::HashMap;

use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Redirect, Response};
use maud::{Markup, html};
use serde::Deserialize;

use super::account::login_href;
use super::icons::icon;
use super::layout::{self, Crumb, Meta};
use crate::auth::{self, Auth, Claims};
use crate::fmt::{date, label, num};
use crate::lists;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    pub account: Account,
    pub level: i32,
    pub xp_total: i64,
    pub xp_into_level: i64,
    pub xp_needed: i64,
    pub rank: Rank,
    pub honor_level: i16,
    pub honor_name: String,
    pub streak_days: i32,
    pub best_streak: i32,
    pub kawaii_pass_until: Option<String>,
    pub equipped: HashMap<String, Item>,
    pub badges: Vec<Badge>,
    pub showcase: Vec<Showcase>,
    pub is_admin: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Account {
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub bio: Option<String>,
    pub created_at: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Rank {
    /// Mavsum ranki: WOOD, IRON, GOLD…
    pub rank: String,
    pub label: String,
    /// Ko'rinadigan rank: egasi maxsus rankni tanlagan bo'lsa — `PATROL`, aks holda mavsum ranki
    pub display_rank: String,
    pub display_label: String,
    pub image_url: Option<String>,
    pub season_xp: i64,
    pub next_label: Option<String>,
    pub next_xp: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Item {
    pub name: String,
    pub image_url: Option<String>,
    pub css_class: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Badge {
    pub name: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub rarity: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Showcase {
    pub name: String,
    pub icon_url: Option<String>,
    pub rarity: String,
}

impl Profile {
    /// Kawaii ID olinmasa — JWT'dagi ma'lumotdan (ism, avatar, daraja, rang, Pass, ramka)
    fn from_claims(c: &Claims) -> Self {
        let mut equipped = HashMap::new();
        if !c.frm.is_empty() {
            equipped.insert(
                "FRAME".into(),
                Item {
                    image_url: Some(c.frm.clone()),
                    css_class: c.fw.then(|| "frame-wide".into()),
                    ..Default::default()
                },
            );
        }
        Self {
            account: Account {
                username: c.usr.clone(),
                display_name: c.name.clone(),
                avatar_url: c.avatar.clone(),
                ..Default::default()
            },
            level: c.lvl,
            rank: Rank {
                rank: c.rank.clone(),
                label: c.rank.clone(),
                display_rank: c.rank.clone(),
                ..Default::default()
            },
            kawaii_pass_until: c
                .kp
                .filter(|_| c.has_pass())
                .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
                .map(|d| d.to_rfc3339()),
            equipped,
            is_admin: c.adm,
            ..Default::default()
        }
    }

    /// Kawaii ID rasmlari nisbiy manzil bilan kelishi mumkin (`/static/…`) — to'liq manzilga
    fn absolute(mut self) -> Self {
        let id = auth::id_url();
        let fix = |u: &mut Option<String>| {
            if let Some(v) = u.as_mut()
                && v.starts_with('/')
                && !v.starts_with("//")
            {
                *v = format!("{id}{v}");
            }
        };
        fix(&mut self.account.avatar_url);
        fix(&mut self.account.banner_url);
        fix(&mut self.rank.image_url);
        self.equipped.values_mut().for_each(|i| fix(&mut i.image_url));
        self.badges.iter_mut().for_each(|b| fix(&mut b.icon_url));
        self.showcase.iter_mut().for_each(|b| fix(&mut b.icon_url));
        self
    }

    fn has_pass(&self) -> bool {
        self.kawaii_pass_until
            .as_deref()
            .and_then(|u| chrono::DateTime::parse_from_rfc3339(u).ok())
            .is_some_and(|u| u > chrono::Utc::now())
    }

    fn rank_label(&self) -> &str {
        if self.rank.display_label.is_empty() { &self.rank.label } else { &self.rank.display_label }
    }

    /// Maxsus "Patrol" ranki ko'rsatilganmi (egasi Kawaii ID'da o'zi tanlaydi)
    fn is_patrol(&self) -> bool {
        self.rank.display_rank.eq_ignore_ascii_case("PATROL")
    }

    /// Rank emblemasi — Kawaii ID'dagi kabi: Patrol — o'z nishoni; mavsum ranki — admin bergan rasm yoki standart
    /// nishon (`static/img/ranks/<rank>.webp`)
    fn emblem(&self) -> Option<String> {
        let id = auth::id_url();
        if self.is_patrol() {
            return Some(format!("{id}/static/img/ranks/patrol.webp"));
        }
        if let Some(u) = self.rank.image_url.as_deref().filter(|u| !u.is_empty()) {
            return Some(u.to_string());
        }
        let r = if self.rank.rank.is_empty() { self.rank.label.split_whitespace().next().unwrap_or("") } else { &self.rank.rank };
        let r = r.to_lowercase();
        ["wood", "iron", "gold", "emerald", "ruby", "amethyst"].contains(&r.as_str()).then(|| format!("{id}/static/img/ranks/{r}.webp"))
    }
}

/// Profil sahifasining shu servisga oid ma'lumoti (saytning o'z bazasi)
#[derive(Default)]
struct Service {
    counts: lists::Counts,
    entries: Vec<lists::Entry>,
    characters: Vec<crate::api::CharacterInfo>,
    studios: Vec<crate::api::StudioInfo>,
    comments: Vec<(lists::MyComment, String, String)>,
    activity: Vec<(i64, i64)>,
    history: Vec<crate::social::Progress>,
}

impl Service {
    async fn load(account: Option<uuid::Uuid>) -> Self {
        let (Some(db), Some(account)) = (crate::db::get(), account) else { return Self::default() };
        use crate::social::{Mark, history, library};
        let (counts, mut entries, chars, studios, comments, activity, history) = tokio::join!(
            lists::counts(db, account),
            lists::entries(db, account),
            library(db, account, Mark::FavCharacter, 24),
            library(db, account, Mark::FavStudio, 24),
            lists::my_comments(db, account, 30),
            lists::activity(db, account),
            history(db, account, 12)
        );
        let api = crate::api::get();
        let (_, characters, studios, comments) = tokio::join!(
            lists::fill_missing(db, account, &mut entries),
            async { futures::future::join_all(chars.into_iter().map(|id| api.character(id))).await.into_iter().filter_map(Result::ok).collect::<Vec<_>>() },
            async { futures::future::join_all(studios.into_iter().map(|id| api.studio(id))).await.into_iter().filter_map(Result::ok).collect::<Vec<_>>() },
            comment_targets(comments)
        );
        Self { counts, entries, characters, studios, comments, activity, history }
    }
}

/// Izoh qayerga yozilgani: (havola, nomi) — anime/studiya nomi kawaii-api'dan, yangilik — namunaviy ma'lumotdan
async fn comment_targets(list: Vec<lists::MyComment>) -> Vec<(lists::MyComment, String, String)> {
    let api = crate::api::get();
    let news = crate::data::news();
    let names = futures::future::join_all(list.iter().map(|c| async {
        if let Some(t) = c.title_id {
            let name = api.title(t).await.map(|t| t.title).unwrap_or_else(|_| "Asar".into());
            (super::anime::href(t), name)
        } else if let Some(n) = &c.news_id {
            let name = news.iter().find(|x| x.id == n).map_or("Yangilik".to_string(), |x| x.title.to_string());
            (format!("/news/{n}"), name)
        } else if let Some(st) = c.studio_id {
            let name = api.studio(st).await.map(|s| s.name).unwrap_or_else(|_| "Studiya".into());
            (super::studio::href(st), name)
        } else {
            ("/".into(), String::new())
        }
    }))
    .await;
    list.into_iter().zip(names).map(|(c, (h, n))| (c, format!("{h}#comments"), n)).collect()
}

/// `GET /profil` — kirmagan bo'lsa Kawaii ID'ga (qaytishda shu sahifa).
/// Vercel'dagi sinov nusxasi (`*.vercel.app`): Kawaii ID kirishi u yerda ishlamaydi (sessiya cookie'si `.kawaii.uz`
/// domenida, qaytish manzili — manga.kawaii.uz), shuning uchun profil o'rnida namuna ko'rsatiladi.
fn preview_host(headers: &HeaderMap) -> bool {
    headers.get(header::HOST).and_then(|h| h.to_str().ok()).is_some_and(|h| h.ends_with(".vercel.app"))
}

pub async fn handler(headers: HeaderMap) -> Response {
    let s = match auth::auth(&headers) {
        Auth::In(s) => s,
        _ if preview_host(&headers) => return sample(true).await,
        _ => return private(Redirect::to(&login_href("/profil")).into_response()),
    };
    let (p, svc) = tokio::join!(
        async {
            let parsed = auth::id_profile(&s.token).await.map(serde_json::from_value::<Profile>);
            match parsed {
                Some(Ok(p)) if !p.account.username.is_empty() => p.absolute(),
                Some(Err(e)) => {
                    tracing::warn!("Kawaii ID profili o'qilmadi: {e}");
                    Profile::from_claims(&s.claims)
                }
                _ => Profile::from_claims(&s.claims),
            }
        },
        Service::load(Some(s.claims.sub))
    );
    private(layout::page(
        Meta { title: "Profil — Kawaii", description: "Kawaii profilingiz.", path: "/profil", crumbs: vec![Crumb::here("Profil")] },
        page(&p, true, &svc),
    ))
}

/// `GET /dev/profil-demo` — faqat kompyuterda sinash (`KAWAII_DEV_LOGIN=1`): dizaynni namunaviy ma'lumot bilan ko'rish.
pub async fn demo() -> Response {
    if !auth::dev_login() {
        return layout::not_found();
    }
    sample(false).await
}

/// Namunaviy profil (dizaynni ko'rish uchun); `notice` — sinov nusxasida tepada izoh.
async fn sample(notice: bool) -> Response {
    let p: Profile = serde_json::from_value(serde_json::json!({
        "account": {"username": "amirkhan", "display_name": "Amirkhan",
                    "avatar_url": "https://cdn.kawaii.uz/api/title/4895/poster/fd8d380eb6ef27e8_s_small.avif",
                    "banner_url": "https://cdn.kawaii.uz/api/title/4895/banner/06ff2b8b6f3b9a46_s_max.avif",
                    "bio": "Manga ishqibozi. Manhwa va ranobe o'qishni yaxshi ko'raman.", "created_at": "2025-11-12T10:00:00Z"},
        "level": 6, "xp_total": 1342, "xp_into_level": 342, "xp_needed": 400,
        "rank": {"label": "GOLD II", "display_label": "GOLD II", "season_xp": 1200, "next_label": "GOLD I", "next_xp": 1500},
        "honor_level": 5, "streak_days": 4, "kawaii_pass_until": "2099-01-01T00:00:00Z",
        "equipped": {"TITLE": {"name": "Sakura ustasi"}},
        "badges": [{"name": "Collector", "rarity": "EPIC"}, {"name": "Critic", "rarity": "RARE"}, {"name": "First step", "rarity": "COMMON"},
                   {"name": "Forum sage", "rarity": "LEGENDARY"}],
        "showcase": [{"name": "Archon", "rarity": "MYTHIC"}, {"name": "Collector", "rarity": "EPIC"}, {"name": "Critic", "rarity": "RARE"}]
    }))
    .unwrap_or_default();
    // Namuna: lokal bazadagi birinchi akkauntning ro'yxatlari (bo'lsa)
    let account = match crate::db::get() {
        Some(db) => sqlx::query_scalar::<_, uuid::Uuid>("SELECT account_id FROM anime_lists GROUP BY account_id ORDER BY count(*) DESC LIMIT 1").fetch_optional(db).await.ok().flatten(),
        None => None,
    };
    let svc = Service::load(account).await;
    private(layout::page(
        Meta { title: "Profil (namuna) — Kawaii", description: "", path: "/profil", crumbs: vec![Crumb::here("Profil (namuna)")] },
        html! {
            @if notice {
                p.prf-note { (icon("warning", "i-4")) "Bu namuna profil: sinov nusxasida Kawaii ID bilan kirib boʻlmaydi. Oʻz profilingiz manga.kawaii.uz ishga tushganda ochiladi." }
            }
            (page(&p, true, &svc))
        },
    ))
}

fn private(mut r: Response) -> Response {
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    r
}

/// Nodirlik → rang klassi (ramka, nishon)
fn rarity(r: &str) -> &'static str {
    match r {
        "RARE" => "r-rare",
        "EPIC" => "r-epic",
        "LEGENDARY" => "r-legend",
        "MYTHIC" => "r-myth",
        _ => "r-common",
    }
}

/// Nodirlik nomi (ko'rgazmada)
fn rarity_name(r: &str) -> &'static str {
    match r {
        "RARE" => "Noyob",
        "EPIC" => "Epik",
        "LEGENDARY" => "Afsonaviy",
        "MYTHIC" => "Mifik",
        _ => "Oddiy",
    }
}

fn logout_href() -> String {
    if auth::dev_login() && !auth::handoff() { "/dev/logout".into() } else { "/logout".into() }
}

// ── Profil qobig'i (hamma Kawaii servislarida bir xil) ──────────────────────────────────────────────────────────
// Tepasi — Kawaii ID'dan: banner, avatar va ramka, ism, sarlavha, daraja, rang, Pass, bio, ulashish. Ostida — shu
// servisning raqamlari, "moment" (hozir ko'rayotgani / sevimlilari) va tablar: tablar ichi har servisda o'ziniki.

/// `stats` — (yozuv, qiymat); `moment` — banner ostidagi vitrina; `tabs` — (kalit, nomi, soni); `views` — tablar ichi
fn shell(p: &Profile, own: bool, stats: &[(&str, String)], moment: Markup, tabs: &[(&str, &str, Option<i64>, Markup)]) -> Markup {
    let a = &p.account;
    let name = if a.display_name.is_empty() { &a.username } else { &a.display_name };
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let frame = p.equipped.get("FRAME").and_then(|i| i.image_url.as_deref()).or(p.rank.image_url.as_deref());
    let wide = p.equipped.get("FRAME").and_then(|i| i.css_class.as_deref()).is_some_and(|c| c.contains("wide"));
    let title = p.equipped.get("TITLE").map(|i| i.name.as_str()).filter(|t| !t.is_empty());
    let pass = p.has_pass();
    let id = auth::id_url();
    let public = format!("{}/u/{}", auth::site_url(), a.username);
    let xp_pct = if p.xp_needed > 0 { (p.xp_into_level * 100 / p.xp_needed).clamp(0, 100) } else { 0 };
    let season_pct = p.rank.next_xp.filter(|n| *n > 0).map(|n| (p.rank.season_xp * 100 / n).clamp(0, 100)).unwrap_or(100);
    // "Kawaii Pass · HONOR 5 · 4 kun ketma-ket" — bitta qator, plashkalarsiz
    let mut perks: Vec<Markup> = Vec::new();
    if pass {
        perks.push(html! { span.prf-perk.is-pass title={ (p.kawaii_pass_until.as_deref().map(date).unwrap_or_default()) " gacha" } { (icon("crown", "i-3_5")) "Kawaii Pass" } });
    }
    if p.honor_level > 0 {
        perks.push(html! { span.prf-perk { "HONOR " (p.honor_level) } });
    }
    if p.streak_days > 0 {
        perks.push(html! { span.prf-perk { (p.streak_days) " kun ketma-ket" } });
    }
    html! {
        div.prf data-pf {
            section.prf-hero.is-pass[pass] {
                // Banner — sahifa eni bo'ylab; pastga qarab xira nusxasiga va sahifa foniga silliq o'tadi.
                // Urg'u rangi bannerdan (`app.js`)
                div.prf-bg aria-hidden="true" {
                    @if let Some(b) = &a.banner_url {
                        img.prf-bg-blur src=(b) alt="";
                        img.prf-bg-img src=(b) alt="" data-pf-banner fetchpriority="high";
                    } @else { div.prf-bg-empty {} }
                    i.prf-bg-fade {}
                }
                // Telefon: mbar o'rniga banner ustidagi "Ortga" (anime sahifasidagidek)
                div.prf-mtop { a.an-mbtn href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) } }
                div.prf-head {
                    div.prf-av.wide[wide] {
                        @if let Some(u) = &a.avatar_url { img.prf-face src=(u) alt="" width="148" height="148" data-pf-avatar; } @else { span.prf-face { (initial) } }
                        @if let Some(f) = frame { img.prf-frame src=(f) alt=""; }
                    }
                    div.prf-who {
                        @if let Some(t) = title { span.prf-title { (t) } }
                        // Rol — ism yonida, oxirgi harf tepasida
                        h1.prf-name { (name) @if p.is_admin { sup.prf-adm { "Admin" } } }
                        div.prf-meta {
                            span.mono.prf-tag { "@" (a.username) }
                            @if a.created_at.len() >= 10 { span.prf-since { "Kawaii'da " (date(&a.created_at)) " dan beri" } }
                        }
                        div.prf-acts {
                            button.prf-act type="button" data-share data-share-url=(public) { (icon("share", "i-4")) span { "Ulashish" } }
                            a.prf-act href={ (id) "/u/" (a.username) } target="_blank" rel="noopener" title="Kawaii ID sahifasi" { span.prf-id-ic { "ID" } span { "Kawaii ID" } }
                            @if own {
                                a.prf-act href={ (id) "/settings" } target="_blank" rel="noopener" title="Ism, bio, avatar, ramka va banner — Kawaii ID'da" { (icon("settings", "i-4")) span { "Sozlamalar" } }
                                a.prf-act href=(logout_href()) data-no-spa title="Chiqish" { (icon("logout", "i-4")) span { "Chiqish" } }
                            }
                        }
                    }
                    // Daraja va mavsum rangi — kartasiz, katta raqam va ingichka chiziqlar
                    div.prf-lv {
                        div.prf-lv-top {
                            // Rang emblemasi (Kawaii ID: WOOD, IRON, GOLD…) — rasm bo'lmasa, rang nomining bosh harfi
                            span.prf-emblem.is-patrol[p.is_patrol()] title=(p.rank_label()) {
                                @if let Some(i) = p.emblem() { img src=(i) alt=(p.rank_label()) width="72" height="72"; }
                                @else { span { (p.rank_label().chars().next().unwrap_or('?')) } }
                            }
                            div.prf-lv-num {
                                span.prf-lv-k { "LEVEL" }
                                span.prf-lv-n { (p.level) }
                            }
                        }
                        div.prf-line { i style={ "width:" (xp_pct) "%" } {} }
                        div.prf-lv-x.mono { span { (num(p.xp_into_level.max(0) as u64)) " / " (num(p.xp_needed.max(0) as u64)) " XP" } span { (num(p.xp_total.max(0) as u64)) " jami" } }
                        @if !p.rank_label().is_empty() {
                            div.prf-rank {
                                div {
                                    b { @if p.is_patrol() { "Patrol" } @else { (p.rank_label()) } }
                                    div.prf-line.thin { i style={ "width:" (season_pct) "%" } {} }
                                    @if let (Some(n), Some(x)) = (&p.rank.next_label, p.rank.next_xp) {
                                        small.mono { "Mavsum" @if p.is_patrol() && !p.rank.label.is_empty() { " " (p.rank.label) } " · " (num(p.rank.season_xp.max(0) as u64)) " / " (num(x.max(0) as u64)) " → " (n) }
                                    }
                                }
                            }
                        }
                        @if !perks.is_empty() { div.prf-perks { @for x in &perks { (x) } } }
                    }
                }
                @if let Some(b) = a.bio.as_deref().filter(|b| !b.trim().is_empty()) { p.prf-bio { (b) } }
                @if !stats.is_empty() {
                    dl.prf-stats { @for (k, v) in stats { div { dd { (v) } dt { (k) } } } }
                }
                // Ko'rgazma: o'zi tanlagan eng qimmatli nishonlari (Archon va h.k.) — alohida, kattaroq
                @if !p.showcase.is_empty() {
                    section.prf-vitrine aria-label="Koʻrgazma" {
                        div.prf-vitrine-h {
                            h2 { "Koʻrgazma" }
                            a href={ (id) "/u/" (a.username) } target="_blank" rel="noopener" { "Barcha nishonlar " span.mono { (p.badges.len()) } (icon("chevron-right", "i-4")) }
                        }
                        div.prf-vitrine-row {
                            @for (i, s) in p.showcase.iter().enumerate() {
                                div.prf-trophy.(rarity(&s.rarity)) style={ "--n:" (i) } {
                                    span.prf-trophy-ic { @if let Some(u) = &s.icon_url { img src=(u) alt="" loading="lazy"; } @else { (icon("trophy", "i-6")) } }
                                    b { (s.name) }
                                    small.mono { (rarity_name(&s.rarity)) }
                                }
                            }
                        }
                    }
                }
                (moment)
            }
            // Tablar: belgi suriladi, panel joyida almashadi (`app.js` `[data-tabs]`), manzilda #kalit
            nav.tabs.prf-tabs role="tablist" aria-label="Profil" data-tabs {
                i.tabs-ind aria-hidden="true" {}
                @for (i, (key, label, n, _)) in tabs.iter().enumerate() {
                    a.tab role="tab" id={ "pt-" (key) } href={ "#" (key) } data-url={ "#" (key) } aria-controls={ "pv-" (key) } aria-selected=(if i == 0 { "true" } else { "false" }) {
                        (label) @if let Some(n) = n.filter(|n| *n > 0) { small.mono { (num(n as u64)) } }
                    }
                }
            }
            div.prf-views {
                @for (i, (key, _, _, body)) in tabs.iter().enumerate() {
                    div.prf-view id={ "pv-" (key) } role="tabpanel" aria-labelledby={ "pt-" (key) } hidden[i > 0] { (body) }
                }
            }
        }
    }
}

// ── Manga servisining profili ───────────────────────────────────────────────────────────────────────────────

fn page(p: &Profile, own: bool, s: &Service) -> Markup {
    let c = &s.counts;
    // O'quvchidan: o'qilgan boblar va sahifalar (`watch_history` — bob = `episode_id`, sahifa = `position`)
    let stats: Vec<(&str, String)> = vec![
        ("Roʻyxatda", num(c.listed as u64)),
        ("Oʻqilgan", num(c.completed as u64)),
        ("Bob", num(c.episodes as u64)),
        ("Sahifa", num(c.minutes as u64)),
        ("Izoh", num(c.comments as u64)),
    ];
    let favs = s.entries.iter().filter(|e| e.fav).count() as i64 + s.characters.len() as i64 + s.studios.len() as i64;
    let tabs = [
        ("lists", "Asarlar", Some(s.entries.len() as i64), lists_view(own, &s.entries)),
        ("favorites", "Sevimlilar", Some(favs), favorites_view(s)),
        ("comments", "Izohlar", Some(c.comments), comments_view(&s.comments)),
        ("activity", "Faollik", None, activity_view(s)),
    ];
    shell(p, own, &stats, moment(&s.entries), &tabs)
}

/// Banner ostidagi vitrina: hozir o'qiyotganlari (jarayon chizig'i bilan), bo'lmasa — sevimli asarlari
fn moment(entries: &[lists::Entry]) -> Markup {
    let now: Vec<&lists::Entry> = entries.iter().filter(|e| matches!(e.status.as_deref(), Some("watching" | "rewatching"))).take(6).collect();
    let (title, list) = if now.is_empty() { ("Sevimlilari", entries.iter().filter(|e| e.fav).take(6).collect::<Vec<_>>()) } else { ("Hozir oʻqiyapti", now) };
    if list.is_empty() {
        return html! {};
    }
    html! {
        div.prf-moment {
            h2.prf-moment-h { (title) }
            div.prf-shelf {
                @for (i, e) in list.iter().enumerate() {
                    @let total = e.n("episodes");
                    @let pct = total.filter(|t| *t > 0).map_or(0, |t| (e.done * 100 / t).clamp(0, 100));
                    a.prf-now href=(super::anime::href(e.title_id)) style={ "--n:" (i) } {
                        span.prf-now-img { @if !e.s("poster").is_empty() { img src=(e.s("poster")) alt="" loading="lazy" decoding="async"; } }
                        span.prf-now-t { (e.s("title")) }
                        @if e.status.is_some() && !e.fav || e.done > 0 {
                            span.prf-now-p { i style={ "width:" (pct) "%" } {} }
                            span.prf-now-n.mono { (e.done) " / " @if let Some(t) = total { (t) } @else { "?" } }
                        }
                    }
                }
            }
        }
    }
}

/// Jarayon matni (boblar): "Boshlash 0 / 13", "Davom etish 5 / 24", "Oʻqilgan 12 / 12"
fn progress(e: &lists::Entry) -> (String, i64) {
    let total = e.n("episodes");
    let t = total.map_or("?".to_string(), |t| t.to_string());
    // Ko'rildi deb belgilangan — saytda ko'rmagan bo'lsa ham to'liq
    let done = if e.status.as_deref() == Some("completed") { total.unwrap_or(e.done).max(e.done) } else { e.done };
    let pct = total.filter(|t| *t > 0).map_or(0, |t| (done * 100 / t).clamp(0, 100));
    let label = match e.status.as_deref() {
        Some("completed") => "Oʻqilgan",
        _ if done == 0 => "Boshlash",
        _ => "Davom etish",
    };
    (format!("{label} {done} / {t}"), pct)
}

/// "Asarlar": chapda ro'yxatlar, ko'rinish, tur, janr va tartib; o'ngda nom bo'yicha filtr, tahrirlash va ro'yxat.
/// Filtrlash va tartib — brauzerda (`app.js` `[data-plist]`), holat o'zgarishi — `POST /me/list`.
fn lists_view(own: bool, entries: &[lists::Entry]) -> Markup {
    let count = |st: &str| entries.iter().filter(|e| e.status.as_deref() == Some(st)).count();
    let favs = entries.iter().filter(|e| e.fav).count();
    let mut formats: Vec<String> = entries.iter().map(|e| e.s("format").to_string()).filter(|f| !f.is_empty()).collect();
    formats.sort();
    formats.dedup();
    let mut genres: Vec<(i64, String)> = entries
        .iter()
        .flat_map(|e| e.info.get("genres").and_then(|g| g.as_array()).cloned().unwrap_or_default())
        .filter_map(|g| Some((g.get("id")?.as_i64()?, g.get("name")?.as_str()?.to_string())))
        .collect();
    genres.sort_by(|a, b| a.1.cmp(&b.1));
    genres.dedup_by_key(|g| g.0);
    let ts = |t: chrono::DateTime<chrono::Utc>| t.timestamp();
    html! {
        div.lst data-plist data-own[own] {
            aside.lst-side {
                div.lst-sec {
                    h3.lst-h { "Roʻyxatlar" }
                    div.lst-lists role="tablist" aria-label="Roʻyxatlar" {
                        button.lst-li.is-on type="button" data-pl-list="all" { span { "Hammasi" } b.mono data-pl-n="all" { (entries.len()) } }
                        @for (key, name) in &lists::STATUSES {
                            button.lst-li type="button" data-pl-list=(key) { i.ls-dot.(format!("st-{key}")) {} span { (name) } b.mono data-pl-n=(key) { (count(key)) } }
                        }
                        button.lst-li type="button" data-pl-list="fav" { (icon("heart", "i-3_5 lst-heart")) span { "Sevimlilar" } b.mono data-pl-n="fav" { (favs) } }
                    }
                }
                // Telefonda: ko'rinish, filtr va tartib — pastdan chiqadigan varaq (`data-pl-sheet`)
                div.lst-more id="pl-sheet" {
                div.lst-sheet-h { b { "Filtr va tartib" } button.btn-ghost.btn-sq type="button" data-pl-sheet-close aria-label="Yopish" { (icon("x", "i-5")) } }
                div.lst-sec {
                    h3.lst-h { "Koʻrinish" }
                    div.lst-seg {
                        button.is-on type="button" data-pl-view="list" { (icon("menu", "i-4")) "Roʻyxat" }
                        button type="button" data-pl-view="grid" { (icon("layers", "i-4")) "Plitka" }
                    }
                }
                div.lst-sec {
                    h3.lst-h { "Filtr" }
                    label.lst-sel { span { "Turi" }
                        select data-pl-format { option value="" { "Hammasi" } @for f in &formats { option value=(f) { (label("format", f)) } } }
                    }
                    label.lst-sel { span { "Janr" }
                        select data-pl-genre { option value="" { "Hammasi" } @for (id, n) in &genres { option value=(id) { (n) } } }
                    }
                }
                div.lst-sec {
                    h3.lst-h { "Tartib" }
                    div.lst-radios {
                        @for (i, (key, name)) in [("upd", "Oʻzgartirilgan"), ("added", "Qoʻshilgan sana"), ("title", "Nomi"), ("score", "Asar bahosi"), ("watched", "Oʻqilgan sana"), ("year", "Chiqqan yili")].iter().enumerate() {
                            label.lst-radio { input type="radio" name="pl-sort" value=(key) checked[i == 0] data-pl-sort; span { (name) } }
                        }
                    }
                    div.lst-seg.lst-order {
                        button.is-on type="button" data-pl-order="desc" { (icon("chevron-down", "i-4")) "Kamayish" }
                        button type="button" data-pl-order="asc" { (icon("chevron-up", "i-4")) "Oʻsish" }
                    }
                }
                }
            }
            i.lst-scrim data-pl-sheet-close aria-hidden="true" {}
            div.lst-main {
                div.lst-top {
                    label.fm-search.lst-q { (icon("search", "i-4_5")) input type="search" placeholder="Nomi boʻyicha filtr" aria-label="Nomi boʻyicha filtr" data-pl-q; }
                    button.btn-ghost.btn-sq.lst-ftog type="button" data-pl-sheet aria-controls="pl-sheet" aria-expanded="false" title="Filtr va tartib" { (icon("filter", "i-5")) }
                    @if own { button.btn-ghost.btn-sq.lst-edit type="button" data-pl-edit title="Tahrirlash: bir nechtasini tanlab, holatini oʻzgartirish" aria-pressed="false" { (icon("check", "i-5")) } }
                }
                @if own {
                    div.lst-bulk data-pl-bulk hidden {
                        span { b data-pl-sel-n { "0" } " ta tanlandi" }
                        div.lst-bulk-acts {
                            @for (key, name) in &lists::STATUSES { button.chip type="button" data-pl-bulk-st=(key) { i.ls-dot.(format!("st-{key}")) {} (name) } }
                            button.chip.lst-bulk-rm type="button" data-pl-bulk-st="" { (icon("x", "i-3_5")) "Olib tashlash" }
                        }
                    }
                }
                div.lst-items.is-list data-pl-items {
                    @for e in entries {
                        @let (prog, pct) = progress(e);
                        @let st = e.status.as_deref().unwrap_or("");
                        @let gids: Vec<String> = e.info.get("genres").and_then(|g| g.as_array()).map(|a| a.iter().filter_map(|g| g.get("id").and_then(|i| i.as_i64()).map(|i| i.to_string())).collect()).unwrap_or_default();
                        article.lst-row data-id=(e.title_id) data-status=(st) data-fav=(if e.fav { "1" } else { "" }) data-format=(e.s("format")) data-genres={ "," (gids.join(",")) "," }
                            data-title=(e.s("title").to_lowercase()) data-added=(ts(e.added_at)) data-upd=(ts(e.updated_at)) data-watched=(e.watched_at.map_or(0, ts))
                            data-score=(e.info.get("score").and_then(|v| v.as_f64()).unwrap_or(0.0)) data-year=(e.n("year").unwrap_or(0)) {
                            @if own { label.lst-check { input type="checkbox" data-pl-pick aria-label="Tanlash"; } }
                            a.lst-poster href=(super::anime::href(e.title_id)) tabindex="-1" aria-hidden="true" {
                                @if !e.s("poster").is_empty() { img src=(e.s("poster")) alt="" loading="lazy" decoding="async"; }
                                @if let Some(sc) = e.info.get("score").and_then(|v| v.as_f64()).filter(|v| *v > 0.0) { span.lst-score { (format!("{sc:.1}")) } }
                            }
                            div.lst-body {
                                a.lst-name href=(super::anime::href(e.title_id)) { (e.s("title")) }
                                span.lst-meta {
                                    @if !e.s("format").is_empty() { span { (label("format", e.s("format"))) } }
                                    @if let Some(y) = e.n("year") { span { (y) } }
                                    @if let Some(l) = e.last_ep.as_deref().filter(|l| !l.is_empty()) { span { "Oxirgisi: " (l) } }
                                }
                                span.lst-prog { span.mono { (prog) } i { i style={ "width:" (pct) "%" } {} } }
                            }
                            div.lst-date { small { "Qoʻshilgan" } time.mono datetime=(e.added_at.to_rfc3339()) { (e.added_at.format("%d.%m.%Y")) } }
                            div.lst-tags {
                                @if e.fav { span.lst-tag title="Sevimli" { (icon("heart", "i-4")) } }
                                @if e.rewatches > 0 { span.lst-tag title="Qayta oʻqishlar soni" { (icon("replay", "i-4")) b.mono { (e.rewatches) } } }
                            }
                            @if own {
                                div.ls-pick.lst-act data-list=(e.title_id) data-st=(st) {
                                    button.ls-btn.lst-st type="button" aria-haspopup="menu" aria-expanded="false" title="Holatni oʻzgartirish" {
                                        i.ls-dot.(format!("st-{st}")) {} span.ls-t { @if st.is_empty() { "Roʻyxatga" } @else { (lists::status_name(st)) } } (icon("chevron-down", "i-4 ls-caret"))
                                    }
                                    div.ls-menu role="menu" {
                                        @for (key, name) in &lists::STATUSES {
                                            button type="button" role="menuitemradio" aria-checked=(if *key == st { "true" } else { "false" }) data-st=(key) { i.ls-dot.(format!("st-{key}")) {} (name) }
                                        }
                                        button.ls-rm type="button" role="menuitem" data-st="" hidden[st.is_empty()] { (icon("x", "i-4")) "Roʻyxatdan olib tashlash" }
                                    }
                                }
                            } @else if !st.is_empty() {
                                span.lst-stname { i.ls-dot.(format!("st-{st}")) {} (lists::status_name(st)) }
                            }
                        }
                    }
                }
                p.lst-none data-pl-none hidden { "Bu roʻyxatda hozircha asar yoʻq" }
                @if entries.is_empty() {
                    (super::ui::empty_state("bookmark", "Roʻyxatlar boʻsh", "Asar sahifasidagi «Roʻyxatga» tugmasi bilan qoʻshing: oʻqiyapman, rejada, oʻqilgan va boshqalar."))
                }
            }
        }
    }
}

fn favorites_view(s: &Service) -> Markup {
    let favs: Vec<&lists::Entry> = s.entries.iter().filter(|e| e.fav).collect();
    html! {
        div.prf-favs {
            section.prf-sec {
                div.prf-sec-h { h2 { "Asarlar" } span.mono { (favs.len()) } button.prf-more type="button" data-more hidden { span { "Barchasi" } (icon("chevron-down", "i-4")) } }
                @if favs.is_empty() { p.prf-empty { "Hali sevimli asar yoʻq — asar sahifasidagi yurakcha bilan qoʻshing." } }
                @else {
                    div.prf-posters.is-row data-more-box {
                        @for e in &favs {
                            a.prf-poster href=(super::anime::href(e.title_id)) {
                                span.prf-poster-img { @if !e.s("poster").is_empty() { img src=(e.s("poster")) alt="" loading="lazy" decoding="async"; } }
                                span.prf-poster-t { (e.s("title")) }
                            }
                        }
                    }
                }
            }
            section.prf-sec {
                div.prf-sec-h { h2 { "Personajlar" } span.mono { (s.characters.len()) } button.prf-more type="button" data-more hidden { span { "Barchasi" } (icon("chevron-down", "i-4")) } }
                @if s.characters.is_empty() { p.prf-empty { "Hali sevimli personaj yoʻq — personaj sahifasida «Sevimli» tugmasini bosing." } }
                @else {
                    div.prf-posters.is-row data-more-box {
                        @for c in &s.characters {
                            a.prf-poster href=(super::people::character_href(c.id)) {
                                span.prf-poster-img.is-ch { @if let Some(v) = c.image.as_ref().and_then(|i| i.small()) { img src=(v.url) alt="" loading="lazy" decoding="async"; } }
                                span.prf-poster-t { (c.name) }
                            }
                        }
                    }
                }
            }
            @if !s.studios.is_empty() {
                section.prf-sec {
                    div.prf-sec-h { h2 { "Studiyalar" } span.mono { (s.studios.len()) } }
                    div.prf-studios {
                        @for st in &s.studios {
                            a.prf-studio href=(super::studio::href(st.id)) { (super::studio::logo(st.logo.as_ref(), &st.name, "st-logo-sm", false)) span { (st.name) } }
                        }
                    }
                }
            }
        }
    }
}

fn comments_view(list: &[(lists::MyComment, String, String)]) -> Markup {
    html! {
        @if list.is_empty() {
            (super::ui::empty_state("comment", "Hali izoh yoʻq", "Asarlar, boblar va nashriyotlar ostidagi izohlar shu yerda chiqadi."))
        } @else {
            div.prf-cms {
                @for (c, href, target) in list {
                    article.prf-cm {
                        a.prf-cm-to href=(href) { (icon("comment", "i-4")) span { (target) } }
                        div.prf-cm-b { (crate::rich::render(&c.body)) }
                        div.prf-cm-m.mono {
                            time datetime=(c.created_at.to_rfc3339()) { (crate::fmt::ago_dt(c.created_at)) }
                            @if c.likes > 0 { span { (icon("like", "i-3_5")) (c.likes) } }
                        }
                    }
                }
            }
        }
    }
}

fn activity_view(s: &Service) -> Markup {
    let total: i64 = s.activity.iter().map(|d| d.0).sum();
    let eps: i64 = s.activity.iter().map(|d| d.1).sum();
    let active = s.activity.iter().filter(|d| d.0 > 0).count();
    // Grafik ma'lumoti: [kun boshi (unix, UTC), daqiqa, epizod] — `app.js` uPlot bilan chizadi (tab ochilganda)
    let today = chrono::Utc::now().date_naive();
    let n = s.activity.len() as i64;
    let points: Vec<serde_json::Value> = s
        .activity
        .iter()
        .enumerate()
        .map(|(i, (m, e))| {
            let d = today - chrono::Duration::days(n - 1 - i as i64);
            serde_json::json!([d.and_hms_opt(12, 0, 0).map_or(0, |t| t.and_utc().timestamp()), m, e])
        })
        .collect();
    html! {
        div.prf-activity {
            section.prf-sec {
                div.prf-act-h {
                    div.prf-act-sum {
                        div { b { (num(total as u64)) } span { "sahifa" } }
                        div { b { (num(eps as u64)) } span { "bob" } }
                        div { b { (active) } span { "faol kun" } }
                    }
                    div.lst-seg.prf-range role="group" aria-label="Davr" {
                        button type="button" data-range="7" { "7 kun" }
                        button.is-on type="button" data-range="30" { "30 kun" }
                        button type="button" data-range="90" { "90 kun" }
                    }
                }
                div.prf-chart data-chart=(serde_json::Value::Array(points)) data-js=(crate::assets::url("vendor/uplot.min.js")) {
                    div.prf-chart-tip data-chart-tip aria-live="polite" {}
                }
            }
            section.prf-sec {
                div.prf-sec-h { h2 { "Oʻqish tarixi" } }
                @if s.history.is_empty() { p.prf-empty { "Hali hech narsa oʻqilmagan. Bob oʻqisangiz, shu yerdan qolgan joyidan davom ettirasiz." } }
                @else {
                    div.prf-hist {
                        @for h in &s.history {
                            @let pct = if h.duration > 0 { (h.position as i64 * 100 / h.duration as i64).clamp(0, 100) } else { 0 };
                            @let info = |k: &str| h.info.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
                            a.prf-ep href=(if info("href").is_empty() { super::anime::href(h.title_id) } else { info("href") }) {
                                span.prf-ep-img { @if !info("img").is_empty() { img src=(info("img")) alt="" loading="lazy" decoding="async"; } i style={ "width:" (pct) "%" } {} }
                                span.prf-ep-t { b { (info("anime")) } span { (info("title")) } small.mono { (crate::fmt::ago_dt(h.updated_at)) } }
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

    fn entry(status: Option<&str>, fav: bool, done: i64) -> lists::Entry {
        lists::Entry {
            title_id: 5,
            status: status.map(str::to_string),
            rewatches: 2,
            fav,
            info: serde_json::json!({"title": "Naruto", "episodes": 220, "format": "TV", "year": 2002, "genres": [{"id": 3, "name": "Jangari"}]}),
            added_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            done,
            watched_at: None,
            last_ep: Some("35-epizod".into()),
        }
    }

    #[test]
    fn renders_full_kawaii_id_profile() {
        let v = serde_json::json!({
            "account": {"username": "amirkhan", "display_name": "Amirkhan", "avatar_url": "https://cdn/a.webp",
                        "banner_url": "https://cdn/b.webp", "bio": "Anime ishqibozi", "created_at": "2025-11-12T10:00:00Z"},
            "level": 6, "xp_total": 1342, "xp_into_level": 342, "xp_needed": 400,
            "rank": {"label": "GOLD II", "display_label": "GOLD II", "image_url": "https://id/r.webp", "season_xp": 1200,
                     "next_label": "GOLD I", "next_xp": 1500},
            "honor_level": 5, "honor_name": "EXEMPLARY", "streak_days": 4, "best_streak": 9,
            "kawaii_pass_until": "2099-01-01T00:00:00Z",
            "equipped": {"TITLE": {"name": "Sakura ustasi"}, "FRAME": {"name": "f", "image_url": "https://id/f.webp", "css_class": "frame-wide"}},
            "badges": [{"name": "Collector", "description": "100 ta anime", "icon_url": "https://id/c.webp", "rarity": "EPIC"}],
            "showcase": [{"name": "Critic", "icon_url": "https://id/cr.webp", "rarity": "LEGENDARY"}],
            "kc": 30, "roles": [], "is_admin": false, "unknown_field": 1
        });
        let p: Profile = serde_json::from_value(v).unwrap();
        let svc = Service { entries: vec![entry(Some("watching"), true, 188)], ..Default::default() };
        let html = page(&p, true, &svc).into_string();
        for s in [
            "Amirkhan", "@amirkhan", "Sakura ustasi", "Anime ishqibozi", "prf-lv-n\">6<", "GOLD II", "HONOR 5", "Kawaii Pass",
            "Critic", "r-legend", "width:80%", "width:85%", "data-pf-banner", "12-noyabr, 2025", "https://id.kawaii.uz/u/amirkhan",
            "Hozir oʻqiyapti", "Davom etish 188 / 220", "Oxirgisi: 35-epizod", "data-list=\"5\"", "Jangari", "Ulashish",
        ] {
            assert!(html.contains(s), "yo'q: {s}");
        }
        assert!(html.contains("class=\"prf-av wide\""));
    }

    #[test]
    fn patrol_rank_uses_its_emblem() {
        let p: Profile = serde_json::from_value(serde_json::json!({
            "account": {"username": "soka"},
            "rank": {"rank": "GOLD", "label": "GOLD II", "display_rank": "PATROL", "display_label": "PATROL", "image_url": null, "season_xp": 10}
        }))
        .unwrap();
        assert!(p.is_patrol());
        assert!(p.emblem().unwrap().ends_with("/static/img/ranks/patrol.webp"));
        let html = page(&p, true, &Service::default()).into_string();
        assert!(html.contains("prf-emblem is-patrol") && html.contains(">Patrol<"));
        // Oddiy rank, rasmsiz — standart nishon
        let g: Profile = serde_json::from_value(serde_json::json!({"account": {"username": "a"}, "rank": {"rank": "GOLD", "label": "GOLD II", "display_rank": "GOLD"}})).unwrap();
        assert!(g.emblem().unwrap().ends_with("/static/img/ranks/gold.webp"));
    }

    #[test]
    fn falls_back_to_jwt_and_read_only_for_others() {
        let c: Claims = serde_json::from_value(serde_json::json!({"sub": "00000000-0000-0000-0000-000000000001", "usr": "x", "name": "X", "lvl": 2, "rank": "WOOD"})).unwrap();
        let svc = Service { entries: vec![entry(Some("completed"), false, 220)], ..Default::default() };
        let html = page(&Profile::from_claims(&c), false, &svc).into_string();
        assert!(html.contains("@x") && html.contains("prf-lv-n\">2<") && !html.contains("is-pass"));
        assert!(html.contains("prf-bg-empty") && html.contains("Oʻqilgan 220 / 220"));
        // Boshqaning profili: tahrirlash yo'q
        assert!(!html.contains("data-pl-edit") && !html.contains("data-list="));
    }
}

/// `GET /u/{username}` — boshqa foydalanuvchi profili (Kawaii ID ochiq profili + shu saytdagi ro'yxatlari, sevimlilari,
/// izohlari). O'zi bo'lsa — `/profil` ga.
pub async fn public(axum::extract::Path(username): axum::extract::Path<String>, headers: HeaderMap) -> Response {
    let username: String = username.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.').take(40).collect();
    if username.is_empty() {
        return layout::not_found();
    }
    if let Auth::In(s) = auth::auth(&headers)
        && s.claims.usr.eq_ignore_ascii_case(&username)
    {
        return Redirect::to("/profil").into_response();
    }
    let Some(p) = auth::public_profile(&username).await.and_then(|v| serde_json::from_value::<Profile>(v).ok()).map(Profile::absolute) else {
        return layout::not_found();
    };
    let account = match crate::db::get() {
        Some(db) => lists::account_by_username(db, &p.account.username).await,
        None => None,
    };
    let svc = Service::load(account).await;
    let name = if p.account.display_name.trim().is_empty() { p.account.username.clone() } else { p.account.display_name.clone() };
    let title = format!("{name} — Kawaii");
    let path = format!("/u/{}", p.account.username);
    layout::page(
        Meta { title: &title, description: "Kawaii foydalanuvchisi profili: manga roʻyxatlari, sevimlilari va izohlari.", path: &path, crumbs: vec![Crumb::here(name.clone())] },
        page(&p, false, &svc),
    )
}
