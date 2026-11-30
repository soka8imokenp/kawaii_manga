//! Kawaii ID bilan kirish (docs: kawaii-id `docs/API.md`, 3–4-bo'limlar).
//!
//! Foydalanuvchi id.kawaii.uz'da kiradi, u `.kawaii.uz` domeniga `kawaii_id` cookie (30 daqiqalik JWT, EdDSA,
//! `iss = id.kawaii.uz`) yozadi. Bu sayt cookie'ni o'zi tekshiradi — ochiq kalit `/.well-known/kawaii-id.pem` dan,
//! soatiga yangilanadi. Muddati o'tsa — `id.kawaii.uz/auth/refresh?return=…` (sessiya bo'lsa yangi cookie bilan
//! qaytaradi, bo'lmasa kirish sahifasiga).
//!
//! Sahifalar hamma uchun bir xil va keshlanadi — foydalanuvchiga xos narsalar (avatar, pleyer) JS orqali `/play/*`
//! dan olinadi.

use std::sync::{OnceLock, RwLock};
use std::time::Duration;

use axum::http::HeaderMap;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, errors::ErrorKind};
use serde::Deserialize;

pub const COOKIE: &str = "kawaii_id";

struct State {
    id_url: String,
    dev_login: bool,
    site_url: String,
    /// Kod almashish orqali kirish (sayt `kawaii.uz` da bo'lmasa): (servis, kalit)
    handoff: Option<(String, String)>,
    key: RwLock<Option<DecodingKey>>,
}

static STATE: OnceLock<State> = OnceLock::new();

fn st() -> &'static State {
    STATE.get_or_init(|| State {
        id_url: "https://id.kawaii.uz".into(),
        dev_login: false,
        site_url: "https://manga.kawaii.uz".into(),
        handoff: None,
        key: RwLock::new(None),
    })
}

/// Ishga tushganda: sozlama va ochiq kalitni fonda yuklash (keyin soatiga; xato bo'lsa — daqiqada).
pub fn init(cfg: &crate::config::Config) {
    // Sayt kawaii.uz da bo'lmasa (kompyuterda) va servis kaliti berilgan bo'lsa — kod almashish orqali kirish
    let on_kawaii = url_host(&cfg.site_url).is_some_and(|h| h == "kawaii.uz" || h.ends_with(".kawaii.uz"));
    let handoff = match (&cfg.id_service, &cfg.id_secret) {
        (Some(s), Some(k)) if !on_kawaii => Some((s.clone(), k.clone())),
        _ => None,
    };
    let _ = STATE.set(State {
        id_url: cfg.id_url.trim_end_matches('/').to_string(),
        dev_login: cfg.dev_login,
        site_url: cfg.site_url.clone(),
        handoff,
        key: RwLock::new(None),
    });
    tokio::spawn(async {
        let http = reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest");
        loop {
            let url = format!("{}/.well-known/kawaii-id.pem", st().id_url);
            let ok = match http.get(&url).send().await.and_then(|r| r.error_for_status()) {
                Ok(r) => match r.text().await.map(|pem| DecodingKey::from_ed_pem(pem.as_bytes())) {
                    Ok(Ok(k)) => {
                        *st().key.write().unwrap_or_else(|e| e.into_inner()) = Some(k);
                        true
                    }
                    Ok(Err(e)) => {
                        tracing::error!("Kawaii ID kaliti o'qilmadi: {e}");
                        false
                    }
                    Err(e) => {
                        tracing::warn!("Kawaii ID kaliti olinmadi: {e}");
                        false
                    }
                },
                Err(e) => {
                    tracing::warn!("Kawaii ID kaliti olinmadi ({url}): {e}");
                    false
                }
            };
            tokio::time::sleep(Duration::from_secs(if ok { 3600 } else { 60 })).await;
        }
    });
}

/// Kirgan foydalanuvchining to'liq profili (Kawaii ID brauzer API'si `GET /api/v1/me` → `profile`, foydalanuvchining
/// o'z cookie'si bilan — server tomondan). Xato bo'lsa `None` (sahifa JWT ma'lumotlari bilan chiziladi).
pub async fn id_profile(token: &str) -> Option<serde_json::Value> {
    let mut v = id_me(token).await?;
    Some(v.get_mut("profile")?.take())
}

/// `GET /api/v1/me` javobi butunligicha: `{ profile, quests, season }` (KC/KS, LEVEL/XP, rank, mavsumdagi o'rin).
pub async fn id_me(token: &str) -> Option<serde_json::Value> {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    let http = HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(5))
            .build()
            .expect("reqwest")
    });
    let res = http
        .get(format!("{}/api/v1/me", id_url()))
        .header(axum::http::header::COOKIE, format!("{COOKIE}={token}"))
        .send()
        .await
        .map_err(|e| tracing::warn!("Kawaii ID profili olinmadi: {e}"))
        .ok()?;
    if !res.status().is_success() {
        tracing::warn!("Kawaii ID profili: {}", res.status());
        return None;
    }
    res.json().await.ok()
}

/// Kawaii ID mavsum reytingi (ochiq, `GET /api/v1/season/leaderboard`) — joriy (eng oxirgi to'ldirilgan) mavsum.
/// Mavsum raqami ochiq API'da yo'q: 1 dan boshlab bo'sh bo'lmagan oxirgisi topiladi.
pub async fn season_leaders(limit: u32) -> Vec<serde_json::Value> {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    let http = HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(5))
            .build()
            .expect("reqwest")
    });
    let mut best = Vec::new();
    for season in 1..=12 {
        let url = format!("{}/api/v1/season/leaderboard?season={season}&limit={limit}", id_url());
        let rows = match http.get(&url).send().await {
            Ok(r) if r.status().is_success() => r
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|mut v| v.get_mut("rows").map(|r| r.take()))
                .and_then(|r| r.as_array().cloned())
                .unwrap_or_default(),
            _ => break,
        };
        if rows.is_empty() {
            break;
        }
        best = rows;
    }
    best
}

/// Kawaii ID ommaviy API'si uchun HTTP mijoz (5 s chegara).
fn id_http() -> &'static reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(5))
            .build()
            .expect("reqwest")
    })
}

/// Qidiruv oynasidagi foydalanuvchi (Kawaii ID `GET /api/v1/users/search`).
#[derive(serde::Deserialize, Clone, Default)]
pub struct UserHit {
    pub username: String,
    pub display_name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub level: i32,
    #[serde(default)]
    pub frame_url: Option<String>,
    #[serde(default)]
    pub frame_wide: bool,
}

/// Foydalanuvchi qidiruvi (username yoki ism). Xato bo'lsa — bo'sh ro'yxat.
pub async fn search_users(q: &str) -> Vec<UserHit> {
    #[derive(serde::Deserialize)]
    struct R {
        users: Vec<UserHit>,
    }
    let enc: String = form_urlencoded::byte_serialize(q.trim().as_bytes()).collect();
    let Ok(res) = id_http().get(format!("{}/api/v1/users/search?limit=8&q={enc}", id_url())).send().await else { return Vec::new() };
    if !res.status().is_success() {
        return Vec::new();
    }
    res.json::<R>().await.map(|r| r.users).unwrap_or_default()
}

/// Boshqa foydalanuvchining ochiq profili (Kawaii ID `GET /api/v1/u/{username}`). Topilmasa — `None`.
pub async fn public_profile(username: &str) -> Option<serde_json::Value> {
    let res = id_http().get(format!("{}/api/v1/u/{username}", id_url())).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    res.json().await.ok()
}

pub fn id_url() -> &'static str {
    &st().id_url
}

pub fn dev_login() -> bool {
    st().dev_login
}

pub fn site_url() -> &'static str {
    &st().site_url
}

/// Kod almashish orqali kirish yoqilganmi (kompyuterda, servis kaliti bilan)
pub fn handoff() -> bool {
    st().handoff.is_some()
}

fn url_host(u: &str) -> Option<String> {
    let rest = u.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    Some(host.split(':').next()?.to_ascii_lowercase())
}

/// Kawaii ID'ga kod almashish orqali kirish havolasi: kirgach `/auth/callback?return=<yo'l>` ga kod bilan qaytadi.
pub fn handoff_url(path: &str) -> Option<String> {
    let (service, _) = st().handoff.as_ref()?;
    let enc = |s: &str| form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    let callback = format!("{}/auth/callback?return={}", site_url(), enc(path));
    Some(format!("{}/auth/handoff?service={}&return={}", id_url(), enc(service), enc(&callback)))
}

/// Kod almashish rejimida chiqish: Kawaii ID sessiyasini ham yopadi va `return_to` ga qaytaradi.
pub fn handoff_logout_url(return_to: &str) -> Option<String> {
    let (service, _) = st().handoff.as_ref()?;
    let enc = |s: &str| form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    Some(format!("{}/logout?service={}&return={}", id_url(), enc(service), enc(return_to)))
}

/// Bir martalik kodni access JWT'ga almashtirish (`POST /internal/v1/auth/exchange`, servis kaliti bilan).
/// (token, soniyalarda muddati)
pub async fn exchange(code: &str) -> Result<(String, u64), String> {
    let (_, secret) = st().handoff.as_ref().ok_or("kod almashish o'chiq")?;
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    let http = HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest")
    });
    let url = format!("{}/internal/v1/auth/exchange", id_url());
    let r = http
        .post(&url)
        .bearer_auth(secret)
        .json(&serde_json::json!({ "code": code }))
        .send()
        .await
        .map_err(|e| format!("Kawaii ID bilan aloqa yo'q: {e}"))?;
    let status = r.status();
    let v: serde_json::Value = r.json().await.unwrap_or_default();
    if !status.is_success() {
        return Err(v["message"].as_str().or(v["error"]["message"].as_str()).unwrap_or("Kawaii ID kodni qabul qilmadi").to_string());
    }
    let token = v["access_token"].as_str().ok_or("javobda token yo'q")?.to_string();
    Ok((token, v["expires_in"].as_u64().unwrap_or(1800)))
}

/// Kirish: muddati o'tgan bo'lsa ham shu (sessiya bo'lsa id.kawaii.uz darhol qaytaradi, bo'lmasa kirish sahifasi).
pub fn login_url(return_to: &str) -> String {
    format!(
        "{}/auth/refresh?return={}",
        id_url(),
        form_urlencoded::byte_serialize(return_to.as_bytes()).collect::<String>()
    )
}

pub fn logout_url(return_to: &str) -> String {
    format!(
        "{}/logout?return={}",
        id_url(),
        form_urlencoded::byte_serialize(return_to.as_bytes()).collect::<String>()
    )
}

/// JWT ma'lumotlari (kawaii-id `docs/API.md` §4).
#[derive(Deserialize, Clone, Debug)]
pub struct Claims {
    /// Kawaii ID akkaunti
    pub sub: uuid::Uuid,
    #[serde(default)]
    pub usr: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub lvl: i32,
    #[serde(default)]
    pub rank: String,
    /// Kawaii Pass tugash vaqti (unix soniya); o'tgan — yo'q
    #[serde(default)]
    pub kp: Option<i64>,
    #[serde(default)]
    pub adm: bool,
    /// Avatar ramkasi (`""` — yo'q) va keng ramka
    #[serde(default)]
    pub frm: String,
    #[serde(default)]
    pub fw: bool,
}

impl Claims {
    pub fn has_pass(&self) -> bool {
        self.kp.is_some_and(|t| t > chrono::Utc::now().timestamp())
    }
}

pub struct Session {
    /// Xom JWT — kawaii-api'ga `Authorization: Bearer` sifatida uzatiladi
    pub token: String,
    pub claims: Claims,
}

pub enum Auth {
    In(Session),
    /// Cookie bor, lekin muddati o'tgan — `login_url` (refresh) yangilaydi
    Expired,
    Out,
}

pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| kv.trim().strip_prefix(name)?.strip_prefix('='))
        .filter(|v| !v.is_empty())
}

pub fn verify(token: &str) -> Auth {
    let key = st().key.read().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(key) = key else {
        tracing::warn!("Kawaii ID kaliti hali yuklanmagan — kirish tekshirilmadi");
        return Auth::Out;
    };
    let mut v = Validation::new(Algorithm::EdDSA);
    v.set_issuer(&["id.kawaii.uz"]);
    v.leeway = 30;
    match decode::<Claims>(token, &key, &v) {
        Ok(d) => Auth::In(Session {
            token: token.to_string(),
            claims: d.claims,
        }),
        Err(e) if matches!(e.kind(), ErrorKind::ExpiredSignature) => Auth::Expired,
        Err(_) => Auth::Out,
    }
}

/// So'rovdagi foydalanuvchi.
pub fn auth(headers: &HeaderMap) -> Auth {
    match cookie(headers, COOKIE) {
        Some(t) => verify(t),
        None => Auth::Out,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn url_host_parses() {
        assert_eq!(super::url_host("http://localhost:8510/x").as_deref(), Some("localhost"));
        assert_eq!(super::url_host("https://manga.kawaii.uz").as_deref(), Some("manga.kawaii.uz"));
        assert_eq!(super::url_host("nothing"), None);
    }

    use super::*;

    #[test]
    fn reads_cookie_by_exact_name() {
        let mut h = HeaderMap::new();
        h.insert(
            axum::http::header::COOKIE,
            "kawaii_id_rt=x; kawaii_id=abc.def; kv_s=1".parse().unwrap(),
        );
        assert_eq!(cookie(&h, "kawaii_id"), Some("abc.def"));
        assert_eq!(cookie(&h, "kv_s"), Some("1"));
        assert_eq!(cookie(&h, "nope"), None);
        assert!(matches!(verify("garbage"), Auth::Out));
    }

    #[test]
    fn login_returns_to_page() {
        assert_eq!(
            login_url("https://manga.kawaii.uz/anime/1"),
            "https://id.kawaii.uz/auth/refresh?return=https%3A%2F%2Fmanga.kawaii.uz%2Fanime%2F1"
        );
    }
}
