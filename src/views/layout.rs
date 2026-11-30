//! Umumiy sahifa qobig'i: `<head>` (shrift oldindan yuklanadi, mavzu chizishdan oldin qo'yiladi), yuqori panel,
//! pastki panel (telefon), footer va xavfsizlik sarlavhalari (CSP — inline skript faqat xeshi bilan).

use std::sync::OnceLock;

use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use maud::{DOCTYPE, Markup, PreEscaped, html};

use super::icons::{icon, sprite};
use crate::assets::{self, THEME_SCRIPT, THEME_SCRIPT_SHA256};

/// Tashqi sahifalar (hozircha boshqa servislar). Ichki sahifalar tayyor bo'lgach shu yerda almashtiriladi.
pub const ID_URL: &str = "https://id.kawaii.uz";
/// Radio — saytning o'z sahifasi (jonli efir, `views::radio`); ilovalar va asl sayt — `crate::radio::BASE`
pub const RADIO_URL: &str = "/radio";
pub const BOT_URL: &str = "https://t.me/kawaii_uz_bot";
/// Anime sayti (asarlarning anime moslashuvlari shu yerda tomosha qilinadi)
pub const ANIME_URL: &str = "https://anime.kawaii.uz";

pub fn anime_href(id: i64) -> String {
    format!("{ANIME_URL}/anime/{id}")
}
/// Video segmentlari shu yerdan keladi (kawaii-api imzolagan R2 havolalari) — CSP `connect-src`.
const STREAM_ORIGIN: &str = "https://*.r2.cloudflarestorage.com";

pub struct Meta<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub path: &'a str,
    /// Yo'l ("Bosh sahifa" dan keyingi bo'laklar). Sahifada ko'rinmaydi — qidiruv tizimlari uchun
    /// `BreadcrumbList` (JSON-LD) bo'lib boradi.
    pub crumbs: Vec<Crumb>,
}

/// Yo'l bo'lagi: havola yoki joriy sahifa (odatda oxirgisi).
pub struct Crumb {
    pub label: String,
    pub href: Option<String>,
}

impl Crumb {
    pub fn link(label: impl Into<String>, href: impl Into<String>) -> Self {
        Self { label: label.into(), href: Some(href.into()) }
    }
    pub fn here(label: impl Into<String>) -> Self {
        Self { label: label.into(), href: None }
    }
}

/// HTML sahifa sarlavhalari: kesh (`no-cache` — har safar tekshiriladi, KAWAII_STANDARD §14), CSP (inline skript
/// faqat xeshi bilan), siqish (`encoding`).
pub fn html_headers(encoding: Option<&'static str>) -> HeaderMap {
    static CSP: OnceLock<HeaderValue> = OnceLock::new();
    let csp = CSP.get_or_init(|| {
        // Pleyer: manifest kawaii-api'dan, video segmentlari R2'dan (imzolangan havolalar), MSE — `blob:`; hls.js (shifrlangan
        // video: AES-128 ochish va transmux) Web Worker'da — `worker-src blob:` (aks holda asosiy oqimda, sekinroq)
        let api = crate::api::get().origin();
        HeaderValue::from_str(&format!(
            "default-src 'self'; script-src 'self' 'sha256-{THEME_SCRIPT_SHA256}'; style-src 'self' 'unsafe-inline'; img-src 'self' https: data:; font-src 'self'; connect-src 'self' {api} {STREAM_ORIGIN}; media-src 'self' https: blob:; worker-src 'self' blob:; frame-src https://www.youtube-nocookie.com; base-uri 'none'; form-action 'self'; frame-ancestors 'none'; object-src 'none'"
        ))
        .expect("CSP")
    });
    let mut h = HeaderMap::with_capacity(7);
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert(header::CONTENT_SECURITY_POLICY, csp.clone());
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    if let Some(e) = encoding {
        h.insert(header::CONTENT_ENCODING, HeaderValue::from_static(e));
    }
    h
}

/// Sahifani chizadi (siqishni marshrutdagi `CompressionLayer` qiladi). Bosh sahifa kabi hamma uchun bir xil
/// sahifalar `render` + `crate::cache` orqali oldindan siqilib keshlanadi.
pub fn page(meta: Meta, body: Markup) -> Response {
    (html_headers(None), render(meta, body)).into_response()
}

pub fn render(meta: Meta, body: Markup) -> String {
    document(meta, body).into_string()
}

fn document(meta: Meta, body: Markup) -> Markup {
    let canonical = format!("https://manga.kawaii.uz{}", meta.path);
    html! {
        (DOCTYPE)
        html lang="uz" {
            head {
                meta charset="utf-8";
                // Telefonda masshtablash o'chiq (sahifa ilova kabi; tasodifiy kichrayish/kattalashish bo'lmasin)
                meta name="viewport" content="width=device-width, initial-scale=1, minimum-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover";
                title { (meta.title) }
                meta name="description" content=(meta.description);
                link rel="canonical" href=(canonical);
                meta property="og:type" content="website";
                meta property="og:site_name" content="Kawaii";
                meta property="og:title" content=(meta.title);
                meta property="og:description" content=(meta.description);
                meta property="og:url" content=(canonical);
                meta name="color-scheme" content="dark light";
                // Tizim panellari (status bar, Android navigatsiyasi) rangi — sahifa foniga teng; mavzu skripti moslaydi
                meta name="theme-color" content="#000000";
                link rel="icon" type="image/svg+xml" href=(assets::url("img/mark.svg"));
                // PWA: telefonda "ilova" sifatida o'rnatish (alohida oyna, brauzer qatorlarisiz)
                link rel="manifest" href="/manifest.webmanifest";
                link rel="apple-touch-icon" href=(assets::url("img/pwa/apple-touch-icon.png"));
                meta name="mobile-web-app-capable" content="yes";
                meta name="apple-mobile-web-app-capable" content="yes";
                meta name="apple-mobile-web-app-title" content="Kawaii";
                meta name="apple-mobile-web-app-status-bar-style" content="black";
                meta name="format-detection" content="telephone=no";
                // Asosiy shrift darhol yuklanadi — matn "sakrab" almashmasin
                link rel="preload" href=(assets::url("fonts/manrope.woff2")) as="font" type="font/woff2" crossorigin;
                link rel="preload" href=(assets::url("fonts/unbounded.woff2")) as="font" type="font/woff2" crossorigin;
                link rel="stylesheet" href=(assets::url("app.css"));
                @if !meta.crumbs.is_empty() { (breadcrumbs(&meta.crumbs)) }
                script { (PreEscaped(THEME_SCRIPT)) }
                script src=(assets::url("app.js")) defer {}
            }
            body {
                (sprite())
                a.skip href="#main" { "Asosiy qismga oʻtish" }
                div.spot aria-hidden="true" {}
                (topbar())
                (mobile_bar())
                (quick_search())
                main #main .wrap { (body) }
                (footer(meta.path == "/"))
                (bottom_bar(meta.path))
                (menu())
                (services_pop())
            }
        }
    }
}

/// Yo'l — qidiruv tizimlari uchun (`schema.org/BreadcrumbList`). Ma'lumot skripti bajarilmaydi (CSP'ga tegmaydi);
/// `</` qochiriladi — matn `<script>` ni yopib qo'ya olmaydi.
fn breadcrumbs(crumbs: &[Crumb]) -> Markup {
    let mut items = vec![serde_json::json!({ "@type": "ListItem", "position": 1, "name": "Bosh sahifa", "item": "https://manga.kawaii.uz/" })];
    for (i, c) in crumbs.iter().enumerate() {
        let mut it = serde_json::json!({ "@type": "ListItem", "position": i + 2, "name": c.label });
        if let Some(h) = &c.href {
            it["item"] = format!("https://manga.kawaii.uz{h}").into();
        }
        items.push(it);
    }
    let json = serde_json::json!({ "@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": items })
        .to_string()
        .replace("</", "<\\/");
    html! { script type="application/ld+json" { (PreEscaped(json)) } }
}

fn logo() -> Markup {
    html! { a.logo href="/" aria-label="Kawaii — bosh sahifa" { "Kawa" span { "ii" } } }
}

fn theme_button() -> Markup {
    html! {
        button.icon-btn type="button" data-theme-toggle aria-label="Mavzuni almashtirish" title="Mavzuni almashtirish" {
            (icon("moon", "i-5 only-light")) (icon("sun", "i-5 only-dark"))
        }
    }
}

fn avatar() -> Markup {
    // Kirgan bo'lsa app.js avatarni qo'yadi va `/profil` ga yo'naltiradi (sahifa hamma uchun bir xil — keshlanadi)
    html! { a.avatar href=(super::player::login_base()) data-login data-no-spa data-me aria-label="Kawaii ID — kirish" title="Kirish" { (icon("user", "i-5")) } }
}

/// Katalog bo'limlari (yuqori paneldagi "Katalog" ro'yxati va telefon menyusi): (manzil, ikonka, nom).
/// Birinchisi — taytllar (o'ng ustunda formatlar bo'yicha).
const CATALOG: &[(&str, &str, &str)] = &[
    ("/catalog", "layers", "Taytllar"),
    ("/fandubs", "t-dubbing", "Fandublar"),
    ("/studios", "play-outline", "Studiyalar"),
    ("/franchises", "nodes", "Franshizalar"),
    ("/characters", "users", "Personajlar"),
];

/// Boshqa Kawaii servislari (katalog ostidagi panel, telefonda — belgini bosib turganda chiqadigan panel):
/// (manzil, nom, qisqa izoh, belgi rangi). Manzili yo'qlari — hali ishga tushmagan ("Tez kunda").
const SERVICES: &[(Option<&str>, &str, &str, &str)] = &[
    (Some(ANIME_URL), "Anime", "Oʻzbekcha anime", "#8a60c2"),
    // Radio — ilovani yuklab olish sahifasi (Android, Windows, Linux); saytdagi efir — menyudagi "Radio"
    (Some(crate::radio::BASE), "Radio", "J-pop va OST", "#ff9f40"),
    (None, "Wiki", "Anime ensiklopediyasi", "#2fc6a8"),
    (Some(ID_URL), "ID", "Yagona akkaunt", "#4d8dff"),
];

/// Servislar: har biri — o'z rangidagi Kawaii belgisi va nomi.
fn services() -> Markup {
    html! {
        @for (url, name, sub, c) in SERVICES {
            @let inner = html! {
                span.mark style={ "background:" (c) } aria-hidden="true" {}
                span.svc-t { b { (name) } small { @if url.is_some() { (sub) } @else { "Tez kunda" } } }
            };
            @if let Some(u) = url {
                // Saytning o'z sahifasi (radio) — SPA bilan (chalayotgan radio to'xtamaydi), boshqa servislar — oddiy havola
                a.svc href=(u) role="menuitem" data-no-spa[!u.starts_with('/')] { (inner) }
            } @else {
                span.svc.is-soon aria-disabled="true" title="Tez kunda" { (inner) }
            }
        }
    }
}

/// Telefon: pastdagi Kawaii belgisi bosib turilganda tepaga silliq chiqadigan servislar paneli.
fn services_pop() -> Markup {
    html! {
        div.svc-scrim data-svc-close hidden {}
        div.svc-pop #svc-pop role="menu" aria-label="Kawaii servislari" hidden {
            p.svc-cap { "Kawaii servislari" }
            div.svc-grid { (services()) }
        }
    }
}

/// Taytllar ro'yxatidagi turlar (katalog filtri `type=`).
const TITLE_KINDS: [crate::kinds::Kind; 4] = crate::kinds::ALL;

/// Kompyuter: "Katalog" — bosilganda ochiladigan ikki ustunli ro'yxat: chapda bo'limlar, o'ngda taytl formatlari va
/// "Tasodifiy asar". JS'siz havolaning o'zi katalogga olib boradi.
fn catalog_menu() -> Markup {
    html! {
        div.nav-cat data-drop {
            a.nav-btn href="/catalog" aria-haspopup="menu" aria-expanded="false" aria-controls="cat-drop" data-drop-btn {
                (icon("book", "i-4_5")) span { "Katalog" } (icon("chevron-down", "i-4 nav-caret"))
            }
            div.cat-drop #cat-drop role="menu" aria-label="Katalog" {
                div.cat-col {
                    @for (i, (href, ic, name)) in CATALOG.iter().enumerate() {
                        a.cat-row.is-on[i == 0] href=(href) role="menuitem" {
                            span.cat-ic { (icon(ic, "i-4_5")) }
                            span { (name) }
                            @if i == 0 { (icon("chevron-right", "i-4 cat-arr")) }
                        }
                    }
                }
                div.cat-sub {
                    span.cat-cap { "Turi" }
                    @for k in TITLE_KINDS {
                        a.cat-link href={ "/catalog?type=" (k.key()) } role="menuitem" { (k.name()) }
                    }
                    a.cat-random href="/random" role="menuitem" data-no-spa {
                        (icon("dice", "i-5")) span { "Tasodifiy asar" }
                    }
                }
                div.cat-svc {
                    span.cat-cap { "Kawaii servislari" }
                    div.svc-grid { (services()) }
                }
            }
        }
    }
}

/// Kompyuter: menyu tugmasi ostidan ochiladigan ro'yxat (yangiliklar va bot). Telefondagi o'ngdan chiqadigan panel —
/// alohida (`menu`).
fn more_menu() -> Markup {
    html! {
        div.nav-more data-drop {
            button.nav-btn type="button" aria-label="Boshqa boʻlimlar" title="Boshqa boʻlimlar" aria-haspopup="menu" aria-expanded="false" aria-controls="nav-drop" data-drop-btn { (icon("menu", "i-5")) }
            div.nav-drop #nav-drop role="menu" aria-label="Boshqa boʻlimlar" {
                a.cat-row.drop-row href="/news" role="menuitem" { span.cat-ic { (icon("calendar", "i-4_5")) } span { b { "Yangiliklar" } small { "Anime olamidagi yangiliklar" } } }
                a.cat-row.drop-row href=(BOT_URL) role="menuitem" { span.cat-ic { (icon("telegram", "i-4_5")) } span { b { "Telegram bot" } small { "Botda tomosha qilish" } } }
            }
        }
    }
}

/// Kompyuter (lg+): logotip, bo'limlar, mavzu, bildirishnomalar, profil.
fn topbar() -> Markup {
    html! {
        header.topbar {
            div.topbar-in {
                (logo())
                nav.topnav aria-label="Asosiy boʻlimlar" {
                    a.nav-btn href="/catalog" aria-label="Qidiruv" title="Qidiruv (/)" data-qs-open aria-controls="qs" { (icon("search", "i-4_5")) }
                    (catalog_menu())
                    a.nav-btn href="/forum" { (icon("forum", "i-4_5")) span { "Forumlar" } }
                    // Radio: ustiga kelinganda (yoki radio sahifasidan chiqilganda) ostida kichik pleyer — `radio.js`
                    div.nav-rd data-rd-nav data-js=(crate::assets::url("radio.js")) {
                        a.nav-btn href=(RADIO_URL) { (icon("radio", "i-4_5 nav-rd-ic")) i.rd-eq.nav-rd-eq aria-hidden="true" { i {} i {} i {} } span { "Radio" } }
                    }
                    (more_menu())
                }
                div.topbar-end {
                    (theme_button())
                    span.ntf-wrap { a.icon-btn href="/notifications" data-ntf aria-label="Bildirishnomalar" title="Bildirishnomalar" { (icon("bell", "i-5")) } }
                    (avatar())
                }
            }
        }
    }
}

/// Telefon: yuqorida faqat qidiruv qatori (katalog qidiruvi). Profil, mavzu va qolgani — pastki "Menyu"da.
fn mobile_bar() -> Markup {
    html! {
        header.mbar {
            // "Ortga" — telefonda yuqori panelda (alohida qator o'rniga); bosh sahifada animatsiya bilan yo'qoladi
            a.mb-back href="/" data-back aria-label="Ortga" { (icon("chevron-left", "i-5")) }
            form.msearch action="/catalog" method="get" role="search" {
                (icon("search", "i-5"))
                input type="search" name="q" placeholder="Manga qidirish…" aria-label="Manga qidirish" autocomplete="off" enterkeyhint="search" maxlength="100";
            }
        }
    }
}

/// Tezkor qidiruv oynasi: kompyuterda yuqori panel ostida (o'z qatori bilan), telefonda yuqoridagi qidiruv qatori
/// ostida (natijalar). Yuqorida nima qidirilishi (tablar), yozish to'xtagach API'dan natijalar; Enter — katalog.
fn quick_search() -> Markup {
    html! {
        div.qs-scrim data-qs-close hidden {}
        div.qs #qs role="dialog" aria-label="Tezkor qidiruv" hidden {
            form.qs-form action="/catalog" method="get" role="search" {
                span.qs-ic { (icon("search", "i-5")) }
                input type="search" name="q" placeholder="Nimani qidiramiz?" autocomplete="off" enterkeyhint="search" maxlength="100" aria-label="Qidiruv" data-qs-input;
                kbd { "Esc" }
            }
            div.qs-tabs role="tablist" aria-label="Qidiruv turi" data-qs-tabs {
                @for (i, (key, name)) in super::search::TABS.iter().enumerate() {
                    button.qs-tab.is-on[i == 0] type="button" role="tab" aria-selected=(i == 0) data-qs-tab=(key) { (name) }
                }
                i.qs-ink aria-hidden="true" {}
            }
            div.qs-res data-qs-res aria-live="polite" {}
        }
    }
}

/// Telefon: pastki navigatsiya. Tanlangan bo'lim oq, qolganlari kulrang; tanlov belgisi sahifalar orasida suriladi
/// (`view-transition-name`).
fn bottom_bar(path: &str) -> Markup {
    let on = |p: &str| {
        if p == "/" {
            path == "/"
        } else {
            path == p || path.starts_with(&format!("{p}/"))
        }
    };
    html! {
        nav.bbar aria-label="Pastki menyu" {
            // Saqlangan — profildagi anime ro'yxatlari ("Hammasi")
            a.bbar-btn.is-on[on("/profil")] href="/profil#lists" data-no-spa aria-current=[on("/profil").then_some("page")] {
                (icon("bookmark", "i-6")) span { "Saqlangan" } @if on("/profil") { i.bbar-dot {} }
            }
            a.bbar-btn.is-on[on("/catalog")] href="/catalog" aria-current=[on("/catalog").then_some("page")] {
                (icon("book", "i-6")) span { "Katalog" } @if on("/catalog") { i.bbar-dot {} }
            }
            a.bbar-home.is-on[on("/")] href="/" aria-label="Bosh sahifa (bosib turing — Kawaii servislari)" data-svc-hold aria-current=[on("/").then_some("page")] {
                span.mark {} @if on("/") { i.bbar-dot {} }
            }
            a.bbar-btn.is-on[on("/radio")] href=(RADIO_URL) aria-current=[on("/radio").then_some("page")] {
                (icon("radio", "i-6")) span { "Radio" } @if on("/radio") { i.bbar-dot {} }
            }
            button.bbar-btn type="button" data-menu-open aria-controls="menu" aria-expanded="false" { (icon("menu", "i-6")) span { "Menyu" } }
        }
    }
}

/// Menyu: o'ngdan chiqadigan panel (telefonda pastki "Menyu"). Tepada tezkor tugmalar (mavzu, bildirishnomalar,
/// qidiruv), profil kartasi (saqlangan / bildirishnomalar / tarix), keyin ochilib-yopiladigan guruhlar (`<details>` —
/// JS'siz ishlaydi), pastda — chiqish (faqat kirgan bo'lsa).
fn menu() -> Markup {
    let row = |href: &str, ic: &str, name: &str| html! { a.mn-row href=(href) { (icon(ic, "i-4_5")) span { (name) } } };
    html! {
        div.menu-scrim data-menu-close {}
        aside.menu #menu aria-label="Menyu" aria-hidden="true" {
            div.mn-top {
                button.mn-tb type="button" data-theme-toggle { (icon("moon", "i-4 only-light")) (icon("sun", "i-4 only-dark")) span { "Mavzu" } }
                a.mn-tb href="/notifications" data-ntf { (icon("bell", "i-4")) span { "Xabarlar" } }
                button.mn-tb type="button" data-menu-search { (icon("search", "i-4")) span { "Qidiruv" } }
                button.mn-x type="button" data-menu-close aria-label="Yopish" { (icon("x", "i-5")) }
            }
            div.mn-card {
                a.menu-profile href=(super::player::login_base()) data-login data-no-spa data-me-menu {
                    span.menu-av { (icon("user", "i-5")) }
                    span.menu-pt { b { "Kirish" } span { "Kawaii ID — Telegram orqali, parolsiz" } }
                    (icon("chevron-right", "i-4"))
                }
                div.mn-acts {
                    a href="/profil#lists" data-no-spa aria-label="Saqlangan" title="Saqlangan" { (icon("bookmark", "i-4_5")) }
                    a href="/notifications" aria-label="Bildirishnomalar" title="Bildirishnomalar" { (icon("bell", "i-4_5")) }
                    a href="/profil" data-no-spa aria-label="Oʻqish tarixi" title="Oʻqish tarixi" { (icon("clock", "i-4_5")) }
                }
            }
            // Kirgan bo'lsa (app.js `/play/stats` dan to'ldiradi): LEVEL va XP chizig'i, KC, KS, mavsum reytingi
            div.mn-stats data-me-stats hidden {
                a.mn-lvl href=(ID_URL) data-no-spa {
                    span.mn-lvl-b { small { "LVL" } b data-st="level" { "—" } }
                    span.mn-lvl-t {
                        span.mn-lvl-h { b { "Daraja" } span.mono data-st="xp" {} }
                        span.mn-lvl-bar { i data-st-bar {} }
                        small data-st="xp-left" {}
                    }
                }
                // Mavsum rangi: katta belgi, nomi, reytingdagi o'rin va keyingi rangga qadar
                a.mn-rank href={ (ID_URL) "/season" } data-no-spa {
                    span.mn-rank-ic { img data-st-rank alt="" width="56" height="56" hidden; (icon("trophy", "i-6")) }
                    span.mn-rank-t {
                        span.mn-lvl-h { b data-st="rank" { "Reyting" } span.mono data-st="pos" {} }
                        span.mn-lvl-bar { i data-st-rbar {} }
                        small data-st="rank-left" {}
                    }
                }
                div.mn-tiles {
                    a.mn-tile.t-kc href=(ID_URL) data-no-spa title="Kawaii Coin" {
                        span.mn-tile-ic { (icon("carrot", "i-5")) }
                        span { b.mono data-st="kc" { "—" } small { "Kawaii Coin" } }
                    }
                    a.mn-tile.t-ks href=(ID_URL) data-no-spa title="Kawaii Shard" {
                        span.mn-tile-ic { (icon("shard", "i-5")) }
                        span { b.mono data-st="ks" { "—" } small { "Kawaii Shard" } }
                    }
                }
            }
            details.mn-grp open {
                summary { "Katalog" (icon("chevron-down", "i-4")) }
                nav.mn-in aria-label="Katalog" {
                    @for (href, ic, name) in CATALOG { (row(href, ic, name)) }
                    a.mn-row href="/random" data-no-spa { (icon("dice", "i-4_5")) span { "Tasodifiy asar" } }
                }
            }
            details.mn-grp {
                summary { "Hamjamiyat" (icon("chevron-down", "i-4")) }
                nav.mn-in aria-label="Hamjamiyat" {
                    (row("/forum", "forum", "Forumlar"))
                    (row("/news", "calendar", "Yangiliklar"))
                }
            }
            details.mn-grp {
                summary { "Kawaii saytlari" (icon("chevron-down", "i-4")) }
                nav.mn-in aria-label="Kawaii saytlari" {
                    (row(RADIO_URL, "radio", "Radio"))
                    (row(BOT_URL, "telegram", "Telegram bot"))
                    (row(ID_URL, "user", "Kawaii ID"))
                }
            }
            details.mn-grp {
                summary { "Yordam" (icon("chevron-down", "i-4")) }
                nav.mn-in aria-label="Yordam" {
                    (row("/rules", "book", "Qoidalar"))
                    (row("/privacy", "lock", "Maxfiylik"))
                    (row("/contact", "send", "Bogʻlanish"))
                }
            }
            a.mn-logout href="/logout" data-no-spa { (icon("logout", "i-4_5")) span { "Akkauntdan chiqish" } }
        }
    }
}

/// Telefonda pastki qism faqat bosh sahifada (`ft-sub` — boshqa sahifalarda, CSS telefonda yashiradi).
fn footer(home: bool) -> Markup {
    html! {
        footer.footer.ft-sub[!home] {
            div.footer-in {
                div.footer-about {
                    (logo())
                    p { "Manga, manhwa, manhua va ranobe oʻzbek tilida: oʻqing, taqriz yozing, forumda muhokama qiling va reytingda koʻtariling." }
                    div.footer-social {
                        a href="https://instagram.com/kawaii.uz.official" aria-label="Instagram" { (icon("instagram", "i-5")) }
                        a href="https://t.me/kawaii_uz_official" aria-label="Telegram" { (icon("telegram", "i-5")) }
                    }
                }
                nav.footer-col aria-label="Navigatsiya" {
                    h2 { "Navigatsiya" }
                    a href="/" { "Asosiy" }
                    a href="/catalog" { "Katalog" }
                    a href="/forum" { "Forumlar" }
                    a href="/news" { "Yangiliklar" }
                    a href=(RADIO_URL) { "Radio" }
                }
                nav.footer-col aria-label="Yordam" {
                    h2 { "Yordam" }
                    a href=(ID_URL) { "Kawaii ID" }
                    a href=(BOT_URL) { "Telegram bot" }
                    a href="/rules" { "Qoidalar" }
                    a href="/privacy" { "Maxfiylik siyosati" }
                    a href="/contact" { "Bogʻlanish" }
                }
            }
            div.footer-copy { "© 2026 Kawaii" }
            // Scraping tuzog'i: odam ko'rmaydi va bosa olmaydi, robots.txt da taqiqlangan — ochgan dastur bloklanadi
            a hidden href=(crate::guard::TRAP) rel="nofollow" tabindex="-1" aria-hidden="true" { "Sahifalar xaritasi" }
        }
    }
}

pub fn not_found() -> Response {
    let mut r = page(
        Meta {
            title: "Sahifa topilmadi — Kawaii",
            description: "Bunday sahifa yoʻq.",
            path: "/404",
            crumbs: vec![Crumb::here("Sahifa topilmadi")],
        },
        html! {
            section.empty {
                p.empty-code { "404" }
                h1 { "Sahifa topilmadi" }
                p { "Bu sahifa hali tayyor emas yoki manzil notoʻgʻri." }
                a.btn-watch href="/" { (icon("chevron-left", "i-5")) span { "Bosh sahifa" } }
            }
        },
    );
    *r.status_mut() = axum::http::StatusCode::NOT_FOUND;
    r
}
