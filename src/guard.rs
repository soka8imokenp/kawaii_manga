//! Scraping'ga qarshi himoya (sahifa so'rovlari uchun; `/a/…` statik fayllar, `/health`, `/robots.txt` — erkin).
//!
//! Ochiq va qidiruv tizimlarida ko'rinadigan saytni scrape qilishni 100% imkonsiz qilib bo'lmaydi (haqiqiy brauzer
//! odamdan farq qilmaydi), lekin qimmat va sekin qilish mumkin:
//! - **vositalar**: curl, wget, python-requests, scrapy, Go-http-client, HeadlessChrome, … va User-Agent'siz → 403;
//! - **AI/SEO crawlerlar** (GPTBot, ClaudeBot, CCBot, Bytespider, Ahrefs, Semrush, …) → 403 (`robots.txt` da ham);
//! - **qidiruv tizimlari** (Google, Bing, Yandex, Apple) — teskari DNS bilan tasdiqlanadi (PTR → domen → shu IP);
//!   o'zini Googlebot deb ko'rsatgan soxta mijoz oddiy mijoz kabi cheklanadi. Havola ko'rinishi botlari (Telegram,
//!   WhatsApp, …) erkin, lekin cheklov ostida;
//! - **tezlik — sessiya bo'yicha**: O'zbekiston mobil operatorlari CGNAT ishlatadi (minglab odam bitta IP da), shuning
//!   uchun cheklov IP ga emas, brauzerga berilgan sessiya cookie'siga (`kv_s`) bog'langan: 40 talik zaxira, sekundiga 1.
//!   Cookie'siz so'rovlar (cookie saqlamaydigan scraper) — IP bo'yicha; bitta IP dan daqiqasiga ko'pi bilan ~60 ta yangi
//!   sessiya, yangisining boshlang'ich zaxirasi kichik — cookie almashtirib aylanib o'tish ham sekin;
//! - **blok**: cheklov 10 daqiqada 20 marta oshsa — 30 daqiqaga;
//! - **tuzoq**: ko'rinmas havola [`TRAP`] (`robots.txt` da taqiqlangan) — ochgan sessiya 24 soatga, cookie'siz bo'lsa
//!   IP 1 soatga bloklanadi (CGNAT ortidagi boshqalar uzoq jazolanmasin).
//!
//! Haqiqiy IP: ulanish lokal nginx'dan (loopback) bo'lsa `CF-Connecting-IP`, keyin `X-Real-IP` (ngrok — `X-Forwarded-For`); boshqa holatda — ulanish
//! manzili (sarlavhani soxtalashtirib cheklovni chetlab o'tib bo'lmaydi).

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Ko'rinmas tuzoq havola (layout'da yashirin, `robots.txt` da taqiqlangan)
pub const TRAP: &str = "/sitemap-v2";
const COOKIE: &str = "kv_s";

/// (zaxira, sekundiga, yangi yozuvning boshlang'ich zaxirasi)
#[derive(Clone, Copy)]
struct Limit {
    burst: f64,
    rate: f64,
    start: f64,
}
/// Brauzer sessiyasi (cookie bor)
const SESSION: Limit = Limit {
    burst: 60.0,
    rate: 1.0,
    start: 30.0,
};
/// Cookie'siz so'rovlar, IP bo'yicha (CGNAT da har yangi tashrif bitta shunday so'rov qiladi)
const ANON: Limit = Limit {
    burst: 60.0,
    rate: 1.0,
    start: 60.0,
};

const STRIKES: u32 = 20;
const STRIKE_WINDOW: Duration = Duration::from_secs(600);
const BAN: Duration = Duration::from_secs(1800);
const TRAP_BAN_SESSION: Duration = Duration::from_secs(24 * 3600);
const TRAP_BAN_IP: Duration = Duration::from_secs(3600);
const VERIFY_TTL: Duration = Duration::from_secs(24 * 3600);
/// Sessiya shuncha vaqt ishlatilmasa — unutiladi (cookie keyingi safar yangilanadi)
const SESSION_IDLE: Duration = Duration::from_secs(24 * 3600);
const MAX_ENTRIES: usize = 300_000;

/// Scraping vositalari (User-Agent'da, kichik harf)
const TOOLS: &[&str] = &[
    "curl/",
    "wget",
    "python-requests",
    "python-urllib",
    "python-httpx",
    "aiohttp",
    "httpx",
    "scrapy",
    "go-http-client",
    "java/",
    "okhttp",
    "node-fetch",
    "axios/",
    "undici",
    "got (",
    "libwww-perl",
    "lwp::",
    "php/",
    "guzzle",
    "ruby",
    "headlesschrome",
    "phantomjs",
    "puppeteer",
    "playwright",
    "selenium",
    "webdriver",
    "httpclient",
    "postmanruntime",
    "insomnia",
    "mechanize",
    "colly",
    "nutch",
    "heritrix",
    "httrack",
    "zgrab",
    "masscan",
    "nmap",
    "nikto",
    "sqlmap",
    "crawler4j",
    "apache-httpclient",
    "jakarta",
    "winhttp",
    "powershell",
    "dart:io",
    "rust-reqwest",
    "reqwest/",
];
/// AI, SEO va arxiv crawlerlari — kontentni yig'ib, boshqa joyda ishlatadi
const CRAWLERS: &[&str] = &[
    "gptbot",
    "chatgpt-user",
    "oai-searchbot",
    "ccbot",
    "claudebot",
    "claude-web",
    "anthropic-ai",
    "google-extended",
    "bytespider",
    "perplexitybot",
    "amazonbot",
    "meta-externalagent",
    "facebookbot",
    "cohere-ai",
    "diffbot",
    "omgili",
    "imagesiftbot",
    "youbot",
    "petalbot",
    "semrushbot",
    "ahrefsbot",
    "mj12bot",
    "dotbot",
    "dataforseobot",
    "blexbot",
    "serpstatbot",
    "seznambot",
    "megaindex",
    "barkrowler",
    "ia_archiver",
    "archive.org_bot",
    "timpibot",
    "velenpublic",
    "friendlycrawler",
    "awario",
    "magpie-crawler",
    "img2dataset",
];
/// Qidiruv tizimlari: (User-Agent belgisi, ruxsat etilgan teskari DNS domenlari)
const SEARCH: &[(&str, &[&str])] = &[
    (
        "googlebot",
        &[".googlebot.com", ".google.com", ".googleusercontent.com"],
    ),
    ("google-inspectiontool", &[".googlebot.com", ".google.com"]),
    ("bingbot", &[".search.msn.com"]),
    ("yandex", &[".yandex.ru", ".yandex.net", ".yandex.com"]),
    ("applebot", &[".applebot.apple.com"]),
];
/// Havola ko'rinishi (preview) botlari — erkin, lekin oddiy tezlik cheklovi ostida
const PREVIEW: &[&str] = &[
    "telegrambot",
    "twitterbot",
    "facebookexternalhit",
    "whatsapp",
    "discordbot",
    "slackbot",
    "linkedinbot",
    "vkshare",
    "skypeuripreview",
    "viber",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    /// Bizning bergan sessiyamiz
    Session(u128),
    /// Cookie'siz so'rovlar (IPv6 — /64 tarmoq)
    Ip(IpAddr),
    /// Shu IP dan yangi sessiya ochish tezligi
    NewSession(IpAddr),
}

struct Entry {
    tokens: f64,
    at: Instant,
    strikes: u32,
    strike_from: Option<Instant>,
    banned_until: Option<Instant>,
}

#[derive(Default)]
struct Inner {
    entries: HashMap<Key, Entry>,
    /// Qidiruv boti IP si tasdiqlanganmi (teskari DNS), qachon tekshirilgan
    verified: HashMap<IpAddr, (bool, Instant)>,
}

#[derive(Clone)]
pub struct Guard {
    inner: Arc<Mutex<Inner>>,
    seed: RandomState,
    counter: Arc<AtomicU64>,
}

impl Default for Guard {
    fn default() -> Self {
        Self {
            inner: Arc::default(),
            seed: RandomState::new(),
            counter: Arc::default(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Tool,
    Crawler,
    Search(&'static [&'static str]),
    Preview,
    Browser,
}

fn classify(ua: &str) -> Kind {
    let ua = ua.to_ascii_lowercase();
    if ua.trim().is_empty() {
        return Kind::Tool;
    }
    if CRAWLERS.iter().any(|k| ua.contains(k)) {
        return Kind::Crawler;
    }
    if let Some((_, domains)) = SEARCH.iter().find(|(k, _)| ua.contains(k)) {
        return Kind::Search(domains);
    }
    if PREVIEW.iter().any(|k| ua.contains(k)) {
        return Kind::Preview;
    }
    if TOOLS.iter().any(|k| ua.contains(k)) {
        return Kind::Tool;
    }
    // Oddiy brauzer UA si "Mozilla/5.0 (…)" bilan boshlanadi; qolgan noma'lum avtomatlar — vosita
    if !ua.starts_with("mozilla/") && !ua.starts_with("opera/") {
        return Kind::Tool;
    }
    Kind::Browser
}

/// IPv4 — o'zi, IPv6 — /64 tarmoq (bitta mijoz manzilni almashtirib aylanib o'tmasin)
fn net(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>) -> Option<IpAddr> {
    let from_proxy = peer.is_none_or(|p| p.ip().is_loopback());
    if from_proxy {
        // `X-Forwarded-For` — kompyuterda ngrok orqali ochilganda (birinchi manzil — mijoz)
        for h in ["cf-connecting-ip", "x-real-ip", "x-forwarded-for"] {
            if let Some(ip) = headers
                .get(h)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(',').next())
                .and_then(|v| v.trim().parse().ok())
            {
                return Some(ip);
            }
        }
    }
    peer.map(|p| p.ip())
}

fn cookie_session(headers: &HeaderMap) -> Option<u128> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .and_then(|(_, v)| u128::from_str_radix(v, 16).ok())
}

fn blocked(status: StatusCode, retry: Option<u64>) -> Response {
    let mut r = (
        status,
        [
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            ),
        ],
        if status == StatusCode::TOO_MANY_REQUESTS {
            "Juda ko'p so'rov — biroz kutib, qayta urinib ko'ring."
        } else {
            "Ruxsat yo'q."
        },
    )
        .into_response();
    if let Some(s) = retry {
        r.headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(s));
    }
    r
}

impl Guard {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn new_id(&self) -> u128 {
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let t = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut a = self.seed.build_hasher();
        a.write_u64(n);
        a.write_u128(t);
        let mut b = self.seed.build_hasher();
        b.write_u128(t);
        b.write_u64(!n);
        ((a.finish() as u128) << 64) | b.finish() as u128
    }

    fn known(&self, id: u128) -> bool {
        self.lock().entries.contains_key(&Key::Session(id))
    }

    /// `Ok` — o'tkaziladi; `Err((holat, Retry-After soniya))` — tezlik cheklovi yoki blok.
    /// `soft` — oldindan yuklash, tezkor qidiruv: limitdan oshsa ham blokka hisoblanmaydi (odam sichqonchani tez
    /// yurgizsa yoki tez yozsa bloklanib qolmasin).
    fn take(
        &self,
        key: Key,
        lim: Limit,
        now: Instant,
        soft: bool,
    ) -> Result<(), (StatusCode, u64)> {
        let mut g = self.lock();
        if g.entries.len() > MAX_ENTRIES {
            // Xotira cheksiz o'smasin: uzoq ishlatilmagan, bloksiz yozuvlar tashlanadi
            g.entries.retain(|_, e| {
                e.banned_until.is_some_and(|b| b > now) || now - e.at < Duration::from_secs(600)
            });
        }
        let e = g.entries.entry(key).or_insert(Entry {
            tokens: lim.start,
            at: now,
            strikes: 0,
            strike_from: None,
            banned_until: None,
        });
        if let Some(until) = e.banned_until {
            if until > now {
                return Err((StatusCode::FORBIDDEN, (until - now).as_secs().max(1)));
            }
            e.banned_until = None;
        }
        e.tokens = (e.tokens + (now - e.at).as_secs_f64() * lim.rate).min(lim.burst);
        e.at = now;
        if e.tokens >= 1.0 {
            e.tokens -= 1.0;
            return Ok(());
        }
        let retry = ((1.0 - e.tokens) / lim.rate).ceil().max(1.0) as u64;
        if soft {
            return Err((StatusCode::TOO_MANY_REQUESTS, retry));
        }
        if e.strike_from.is_none_or(|f| now - f > STRIKE_WINDOW) {
            e.strike_from = Some(now);
            e.strikes = 0;
        }
        e.strikes += 1;
        if e.strikes >= STRIKES {
            e.banned_until = Some(now + BAN);
            tracing::warn!(
                ?key,
                "scraping: tezlik cheklovi qayta-qayta oshdi — {} daqiqaga blok",
                BAN.as_secs() / 60
            );
        }
        Err((StatusCode::TOO_MANY_REQUESTS, retry))
    }

    fn ban(&self, key: Key, dur: Duration) {
        let now = Instant::now();
        self.lock()
            .entries
            .entry(key)
            .or_insert(Entry {
                tokens: 0.0,
                at: now,
                strikes: 0,
                strike_from: None,
                banned_until: None,
            })
            .banned_until = Some(now + dur);
    }

    /// Ishlatilmayotgan sessiyalarni tozalash (har soatda chaqiriladi)
    fn prune(&self, now: Instant) {
        self.lock().entries.retain(|k, e| {
            e.banned_until.is_some_and(|b| b > now)
                || now - e.at
                    < if matches!(k, Key::Session(_)) {
                        SESSION_IDLE
                    } else {
                        Duration::from_secs(600)
                    }
        });
    }

    /// Qidiruv boti haqiqiymi: IP → PTR nom (ruxsat etilgan domenda) → o'sha nom shu IP ga qaytadi. 24 soat keshlanadi.
    async fn verified(&self, ip: IpAddr, domains: &'static [&'static str]) -> bool {
        let now = Instant::now();
        if let Some((ok, at)) = self.lock().verified.get(&ip).copied()
            && now - at < VERIFY_TTL
        {
            return ok;
        }
        let check = tokio::task::spawn_blocking(move || {
            let name = dns_lookup::lookup_addr(&ip).ok()?.to_ascii_lowercase();
            if !domains.iter().any(|d| name.ends_with(d)) {
                return Some(false);
            }
            Some(dns_lookup::lookup_host(&name).ok()?.contains(&ip))
        });
        let ok = matches!(
            tokio::time::timeout(Duration::from_secs(2), check).await,
            Ok(Ok(Some(true)))
        );
        let mut g = self.lock();
        if g.verified.len() > 50_000 {
            g.verified.clear();
        }
        g.verified.insert(ip, (ok, now));
        ok
    }

    /// Fon vazifasi: eski sessiyalar va yozuvlarni tozalab turadi
    pub fn spawn_janitor(&self) {
        let g = self.clone();
        tokio::spawn(async move {
            let mut t = tokio::time::interval(Duration::from_secs(3600));
            loop {
                t.tick().await;
                g.prune(Instant::now());
            }
        });
    }
}

fn exempt(path: &str) -> bool {
    path.starts_with("/a/") || path == "/health" || path == "/robots.txt" || path == "/favicon.ico"
}

pub async fn check(State(guard): State<Guard>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    if exempt(path) {
        return next.run(req).await;
    }
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0);
    let ip = client_ip(req.headers(), peer);
    let ua = req
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let kind = classify(ua);
    let session = cookie_session(req.headers()).filter(|id| guard.known(*id));
    let soft = req.headers().get("x-spa").is_some_and(|v| v == "prefetch")
        || path.starts_with("/search/")
        || path == "/catalog/tags";
    let now = Instant::now();

    if path == TRAP {
        // Ko'rinmas havolani faqat robots.txt ni e'tiborsiz qoldiradigan dastur ochadi
        tracing::warn!(?ip, ua, "scraping: tuzoq havola ochildi — blok");
        match (session, ip) {
            (Some(id), _) => guard.ban(Key::Session(id), TRAP_BAN_SESSION),
            (None, Some(ip)) => guard.ban(Key::Ip(net(ip)), TRAP_BAN_IP),
            _ => {}
        }
        return blocked(StatusCode::FORBIDDEN, None);
    }
    match kind {
        Kind::Tool | Kind::Crawler => return blocked(StatusCode::FORBIDDEN, None),
        Kind::Search(domains) => {
            // Tasdiqlangan qidiruv boti cheklovsiz (cookie ham berilmaydi); soxtasi — oddiy mijoz kabi
            if let Some(ip) = ip
                && guard.verified(ip, domains).await
            {
                return next.run(req).await;
            }
        }
        Kind::Preview | Kind::Browser => {}
    }

    // Sessiyasi bor — o'z limiti bilan; yo'q bo'lsa — IP limiti, keyin yangi sessiya beriladi
    let mut issue = None;
    let res = match (session, ip) {
        (Some(id), _) => guard.take(Key::Session(id), SESSION, now, soft),
        (None, Some(ip)) => {
            let ip = net(ip);
            guard.take(Key::Ip(ip), ANON, now, soft).map(|()| {
                // Bitta IP dan yangi sessiya ochish ham cheklangan (cookie almashtirib aylanib o'tish sekin bo'lsin)
                if guard.take(Key::NewSession(ip), ANON, now, true).is_ok() {
                    let id = guard.new_id();
                    guard.take(Key::Session(id), SESSION, now, true).ok();
                    issue = Some(id);
                }
            })
        }
        (None, None) => Ok(()),
    };
    if let Err((status, retry)) = res {
        return blocked(status, Some(retry));
    }
    let mut resp = next.run(req).await;
    if let Some(id) = issue {
        let h = resp.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&format!(
            "{COOKIE}={id:032x}; Path=/; Max-Age=2592000; HttpOnly; Secure; SameSite=Lax"
        )) {
            h.append(header::SET_COOKIE, v);
            // Cookie bilan javob umumiy keshlarga (CDN) tushmasin
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-cache"),
            );
        }
    }
    resp
}

/// `robots.txt`: qidiruv tizimlari uchun ochiq (tuzoq va xizmat yo'llaridan tashqari), AI/SEO crawlerlarga yopiq.
pub async fn robots() -> Response {
    let mut body = String::new();
    for ua in [
        "GPTBot",
        "ChatGPT-User",
        "OAI-SearchBot",
        "CCBot",
        "ClaudeBot",
        "Claude-Web",
        "anthropic-ai",
        "Google-Extended",
        "Bytespider",
        "PerplexityBot",
        "Amazonbot",
        "meta-externalagent",
        "FacebookBot",
        "cohere-ai",
        "Diffbot",
        "Omgilibot",
        "ImagesiftBot",
        "YouBot",
        "PetalBot",
        "SemrushBot",
        "AhrefsBot",
        "MJ12bot",
        "DotBot",
        "DataForSeoBot",
        "BLEXBot",
        "serpstatbot",
        "ia_archiver",
        "img2dataset",
    ] {
        body.push_str(&format!("User-agent: {ua}\nDisallow: /\n\n"));
    }
    body.push_str(&format!(
        "User-agent: *\nDisallow: {TRAP}\nDisallow: /search/\nDisallow: /age\nCrawl-delay: 2\n"
    ));
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=3600"),
            ),
        ],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHROME: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

    #[test]
    fn classifies_user_agents() {
        assert_eq!(classify(CHROME), Kind::Browser);
        assert_eq!(classify(""), Kind::Tool);
        assert_eq!(classify("curl/8.5.0"), Kind::Tool);
        assert_eq!(classify("python-requests/2.32"), Kind::Tool);
        assert_eq!(classify("Scrapy/2.11 (+https://scrapy.org)"), Kind::Tool);
        assert_eq!(
            classify(
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/141.0 Safari/537.36"
            ),
            Kind::Tool
        );
        assert_eq!(
            classify(
                "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; GPTBot/1.2; +https://openai.com/gptbot)"
            ),
            Kind::Crawler
        );
        assert_eq!(
            classify("Mozilla/5.0 (compatible; AhrefsBot/7.0; +http://ahrefs.com/robot/)"),
            Kind::Crawler
        );
        assert!(matches!(
            classify("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"),
            Kind::Search(_)
        ));
        assert_eq!(classify("TelegramBot (like TwitterBot)"), Kind::Preview);
        assert_eq!(classify("SomeRandomTool/1.0"), Kind::Tool);
    }

    #[test]
    fn rate_limit_and_ban() {
        let g = Guard::default();
        let key = Key::Session(7);
        let t = Instant::now();
        // yangi sessiya kichik zaxira bilan boshlanadi, vaqt o'tsa to'ladi
        for _ in 0..SESSION.start as usize {
            assert!(g.take(key, SESSION, t, false).is_ok());
        }
        assert_eq!(
            g.take(key, SESSION, t, false).unwrap_err().0,
            StatusCode::TOO_MANY_REQUESTS
        );
        let later = t + Duration::from_secs(120);
        for _ in 0..SESSION.burst as usize {
            assert!(g.take(key, SESSION, later, false).is_ok());
        }
        // oldindan yuklash qancha oshsa ham blok bo'lmaydi
        for _ in 0..STRIKES * 3 {
            assert_eq!(
                g.take(key, SESSION, later, true).unwrap_err().0,
                StatusCode::TOO_MANY_REQUESTS
            );
        }
        // oddiy so'rovlar qayta-qayta oshsa — blok (403); boshqa sessiyaga ta'sir qilmaydi
        for _ in 0..STRIKES {
            let _ = g.take(key, SESSION, later, false);
        }
        assert_eq!(
            g.take(key, SESSION, later + Duration::from_secs(60), false)
                .unwrap_err()
                .0,
            StatusCode::FORBIDDEN
        );
        assert!(g.take(Key::Session(8), SESSION, later, false).is_ok());
    }

    #[test]
    fn ipv6_same_subnet_shares_bucket() {
        assert_eq!(
            net("2001:db8:1:2:aaaa::1".parse().unwrap()),
            net("2001:db8:1:2:bbbb::9".parse().unwrap())
        );
        assert_ne!(
            net("2001:db8:1:2::1".parse().unwrap()),
            net("2001:db8:1:3::1".parse().unwrap())
        );
    }

    #[test]
    fn forwarded_ip_trusted_only_from_loopback() {
        let mut h = HeaderMap::new();
        h.insert("cf-connecting-ip", HeaderValue::from_static("203.0.113.9"));
        let local: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        let remote: SocketAddr = "198.51.100.4:5000".parse().unwrap();
        assert_eq!(
            client_ip(&h, Some(local)),
            Some("203.0.113.9".parse().unwrap())
        );
        assert_eq!(
            client_ip(&h, Some(remote)),
            Some("198.51.100.4".parse().unwrap())
        );
    }

    #[test]
    fn session_cookie_parsed_and_ids_unique() {
        let g = Guard::default();
        let (a, b) = (g.new_id(), g.new_id());
        assert_ne!(a, b);
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("theme=dark; {COOKIE}={a:032x}")).unwrap(),
        );
        assert_eq!(cookie_session(&h), Some(a));
    }
}
