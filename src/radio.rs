//! Kawaii Radio (radio.kawaii.uz) — saytdagi `/radio` sahifasi uchun ma'lumot.
//!
//! Radio — oqim emas, **jadval**: server har stansiyada qaysi qo'shiq qachon chalinishini oldindan belgilaydi, hamma
//! tinglovchi bir soniyada bir xil qo'shiqni eshitadi. Brauzer jadvaldan hozirgi qo'shiqni topadi va mp3'ni kerakli
//! soniyadan boshlaydi (`assets/radio.js`).
//!
//! Bu yerda faqat o'qish: jadval (stansiya bo'yicha, 15 s keshlanadi) qo'shiq nomlari va muqovalari bilan birga, va
//! bitta qo'shiqning to'liq ma'lumoti (matni, tavsifi). Pleylist (~1250 qo'shiq, bir necha MB) serverda xotirada
//! turadi — brauzer uni yuklamaydi. Kalit va token kerak emas.
//!
//! Tinglovchilar soni (`/radio/ping`, `/radio/listeners`): saytda radio chalayotgan har bir brauzer har 30 soniyada
//! anonim tasodifiy id bilan "shu yerdaman" deydi; 75 soniya ovozi chiqmaganlar hisobdan chiqadi. Faqat xotirada,
//! hech narsa saqlanmaydi. Ilovadagi tinglovchilar (radio.kawaii.uz) bu songa kirmaydi.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{Form, Path, Query};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const BASE: &str = "https://radio.kawaii.uz";

/// Stansiyalar: (id, nom, qisqa izoh).
pub const STATIONS: &[(&str, &str, &str)] = &[
    ("jpop", "J-POP FM", "J-pop, J-rock va vokaloid"),
    ("ost", "OST FM", "Anime saundtreklari"),
    ("riot", "RIOT FM", "League of Legends, Arcane, Valorant"),
];

/// Pleylist qancha vaqtda yangilanadi va noma'lum qo'shiq uchun qayta yuklash orasidagi eng kam vaqt
const PLAYLIST_TTL: Duration = Duration::from_secs(10 * 60);
const PLAYLIST_RETRY: Duration = Duration::from_secs(30);
const SCHEDULE_TTL: Duration = Duration::from_secs(15);

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
struct Track {
    id: String,
    title: String,
    artist: String,
    category: String,
    #[serde(rename = "coverArt")]
    cover_art: String,
    #[serde(rename = "audioSrc")]
    audio_src: String,
    duration: f64,
    bpm: Option<f64>,
    energy: Option<f64>,
    lyrics: Option<Lyrics>,
    info: Option<Info>,
}

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(default)]
/// Qo'shiq matni: yaponcha lotincha (romaji) va ieroglifda (kanji). Radio API'dagi "uzbek" — ko'pincha romaji
/// nusxasi, saytda ko'rsatilmaydi (o'qilmaydi)
struct Lyrics {
    romaji: Option<String>,
    kanji: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(default)]
struct Info {
    description: Option<String>,
    details: Vec<Detail>,
}

#[derive(Deserialize, Serialize, Clone, Default)]
#[serde(default)]
struct Detail {
    title: String,
    text: String,
}

#[derive(Deserialize)]
struct PlaylistFile {
    tracks: Vec<Track>,
}

#[derive(Deserialize, Serialize, Clone)]
struct Slot {
    id: String,
    start: i64,
    duration: i64,
}

#[derive(Deserialize)]
struct ScheduleFile {
    slots: Vec<Slot>,
}

type Tracks = Arc<HashMap<String, Track>>;

#[derive(Default)]
struct State {
    playlist: Option<(Instant, Tracks)>,
    /// Oxirgi muvaffaqiyatsiz yoki "noma'lum qo'shiq" sababli yuklash — tez-tez qayta urinmaslik uchun
    playlist_try: Option<Instant>,
    schedules: HashMap<String, (Instant, Arc<Vec<Slot>>)>,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn http() -> &'static reqwest::Client {
    static HTTP: OnceLock<reqwest::Client> = OnceLock::new();
    HTTP.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(20))
            .build()
            .expect("reqwest")
    })
}

fn abs(path: &str) -> String {
    if path.starts_with("http") { path.to_string() } else { format!("{BASE}{path}") }
}

/// Pleylist (keshdan). `need` — shu qo'shiq keshda yo'q bo'lsa (yangi qo'shilgan), muddatidan oldin yangilanadi.
async fn tracks(need: Option<&str>) -> Option<Tracks> {
    let cached = {
        let s = state().lock().unwrap();
        let fresh = s.playlist.as_ref().filter(|(at, _)| at.elapsed() < PLAYLIST_TTL).map(|(_, t)| t.clone());
        let missing = need.is_some_and(|id| fresh.as_ref().is_some_and(|t| !t.contains_key(id)));
        let may_retry = s.playlist_try.is_none_or(|at| at.elapsed() > PLAYLIST_RETRY);
        match (fresh, missing) {
            (Some(t), false) => return Some(t),
            (Some(t), true) if !may_retry => return Some(t),
            (None, _) if !may_retry => return s.playlist.as_ref().map(|(_, t)| t.clone()),
            _ => s.playlist.as_ref().map(|(_, t)| t.clone()),
        }
    };
    state().lock().unwrap().playlist_try = Some(Instant::now());
    let loaded = async {
        let r = http().get(format!("{BASE}/playlist.json")).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        r.json::<PlaylistFile>().await.ok()
    }
    .await;
    match loaded {
        Some(p) => {
            let map: Tracks = Arc::new(p.tracks.into_iter().map(|t| (t.id.clone(), t)).collect());
            state().lock().unwrap().playlist = Some((Instant::now(), map.clone()));
            Some(map)
        }
        None => {
            tracing::warn!("radio: pleylist olinmadi");
            cached
        }
    }
}

async fn schedule(station: &str) -> Option<Arc<Vec<Slot>>> {
    if let Some((at, s)) = state().lock().unwrap().schedules.get(station)
        && at.elapsed() < SCHEDULE_TTL
    {
        return Some(s.clone());
    }
    let r = http().get(format!("{BASE}/radio")).query(&[("station", station)]).send().await.ok()?;
    if !r.status().is_success() {
        tracing::warn!("radio: {station} jadvali: {}", r.status());
        return None;
    }
    let slots = Arc::new(r.json::<ScheduleFile>().await.ok()?.slots);
    state().lock().unwrap().schedules.insert(station.to_string(), (Instant::now(), slots.clone()));
    Some(slots)
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn no_store(mut r: Response) -> Response {
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

#[derive(Deserialize)]
pub struct StationQuery {
    station: Option<String>,
}

// ── Tinglovchilar ───────────────────────────────────────────────────────────

/// Shuncha vaqt "ping" kelmasa — tinglovchi chiqib ketgan (brauzer har 30 s da yuboradi)
const LISTENER_TTL: Duration = Duration::from_secs(75);
/// Xotiradagi yozuvlar chegarasi (soxta so'rovlar bilan to'ldirib bo'lmasin)
const LISTENER_MAX: usize = 50_000;

/// id → (stansiya, oxirgi ping)
fn listeners() -> &'static Mutex<HashMap<String, (&'static str, Instant)>> {
    static L: OnceLock<Mutex<HashMap<String, (&'static str, Instant)>>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Hozirgi soni: jami va stansiyalar bo'yicha (eskirganlar shu yerda tozalanadi)
fn listener_counts() -> serde_json::Value {
    let mut m = listeners().lock().unwrap_or_else(|e| e.into_inner());
    m.retain(|_, (_, at)| at.elapsed() < LISTENER_TTL);
    let by: serde_json::Map<String, serde_json::Value> = STATIONS
        .iter()
        .map(|(id, ..)| (id.to_string(), json!(m.values().filter(|(s, _)| s == id).count())))
        .collect();
    json!({ "total": m.len(), "stations": by })
}

#[derive(Deserialize)]
pub struct PingForm {
    id: String,
    #[serde(default)]
    station: String,
    /// "0" — to'xtatdi (darhol hisobdan chiqadi)
    #[serde(default)]
    on: String,
}

/// `POST /radio/ping` — radio chalayotgan brauzer (har 30 s); javobda hozirgi soni
pub async fn ping(headers: HeaderMap, Form(f): Form<PingForm>) -> Response {
    // Faqat saytning o'z skripti (boshqa saytlar sonni sun'iy oshira olmasin)
    let site = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()).unwrap_or("same-origin");
    if !site.eq_ignore_ascii_case("same-origin") || headers.get("x-kawaii").is_none_or(|v| v != "1") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ok_id = (8..=40).contains(&f.id.len()) && f.id.bytes().all(|c| c.is_ascii_alphanumeric());
    let station = STATIONS.iter().map(|(id, ..)| *id).find(|id| *id == f.station);
    if !ok_id {
        return StatusCode::BAD_REQUEST.into_response();
    }
    {
        let mut m = listeners().lock().unwrap_or_else(|e| e.into_inner());
        match station {
            Some(st) if f.on != "0" && (m.len() < LISTENER_MAX || m.contains_key(&f.id)) => {
                m.insert(f.id, (st, Instant::now()));
            }
            _ => {
                m.remove(&f.id);
            }
        }
    }
    no_store(Json(listener_counts()).into_response())
}

/// `GET /radio/listeners` — hozirgi soni (sahifani ochib, hali yoqmaganlar uchun)
pub async fn listeners_now() -> Response {
    no_store(Json(listener_counts()).into_response())
}

/// `GET /radio/now?station=jpop` — jadval (hozirgi qo'shiq va keyingi ~3 soat) qo'shiq nomi, ijrochisi, muqovasi va
/// audio manzili bilan. `serverTime` — saytning hozirgi vaqti (brauzer soati farqini shu bilan to'g'rilaydi).
pub async fn now(Query(q): Query<StationQuery>) -> Response {
    let station = q.station.as_deref().unwrap_or("jpop");
    if !STATIONS.iter().any(|(id, ..)| *id == station) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "station" }))).into_response();
    }
    let Some(slots) = schedule(station).await else {
        return no_store((StatusCode::BAD_GATEWAY, Json(json!({ "error": "radio" }))).into_response());
    };
    let now = now_ms();
    // Tugagan qo'shiqlar kerak emas; hozirgi va keyingilari
    let live: Vec<&Slot> = slots.iter().filter(|s| s.start + s.duration > now).collect();
    let need = live.first().map(|s| s.id.as_str());
    let mut list = tracks(need).await;
    if let Some(t) = &list
        && let Some(missing) = live.iter().take(3).find(|s| !t.contains_key(&s.id))
    {
        list = tracks(Some(&missing.id)).await;
    }
    let empty = HashMap::new();
    let t = list.as_deref().unwrap_or(&empty);
    let out: Vec<_> = live
        .iter()
        .map(|s| {
            let tr = t.get(&s.id);
            json!({
                "id": s.id, "start": s.start, "duration": s.duration,
                "title": tr.map(|x| x.title.as_str()), "artist": tr.map(|x| x.artist.as_str()),
                "category": tr.map(|x| x.category.as_str()),
                "cover": tr.filter(|x| !x.cover_art.is_empty()).map(|x| abs(&x.cover_art)),
                "audio": tr.filter(|x| !x.audio_src.is_empty()).map(|x| abs(&x.audio_src)),
                "lyrics": tr.and_then(|x| x.lyrics.as_ref()).is_some_and(|l| [&l.romaji, &l.kanji].iter().any(|v| v.as_deref().is_some_and(|v| !v.trim().is_empty()))),
            })
        })
        .collect();
    no_store(Json(json!({ "serverTime": now_ms(), "station": station, "slots": out })).into_response())
}

/// `GET /radio/track/{id}` — bitta qo'shiq: matni (LRC: romaji, o'zbekcha, kanji) va tavsifi.
pub async fn track(Path(id): Path<String>) -> Response {
    let Some(t) = tracks(Some(&id)).await else {
        return no_store((StatusCode::BAD_GATEWAY, Json(json!({ "error": "radio" }))).into_response());
    };
    let Some(x) = t.get(&id) else {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": "not_found" }))).into_response();
    };
    let nonempty = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let lyrics = x.lyrics.as_ref().map(|l| json!({ "romaji": nonempty(&l.romaji), "kanji": nonempty(&l.kanji) }));
    let mut r = Json(json!({
        "id": x.id, "title": x.title, "artist": x.artist, "category": x.category,
        "cover": (!x.cover_art.is_empty()).then(|| abs(&x.cover_art)),
        "duration": x.duration, "bpm": x.bpm, "energy": x.energy,
        "lyrics": lyrics, "info": x.info,
    }))
    .into_response();
    r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=600"));
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_counts_by_station_and_expiry() {
        {
            let mut m = listeners().lock().unwrap();
            m.clear();
            m.insert("aaaaaaaa1".into(), ("jpop", Instant::now()));
            m.insert("aaaaaaaa2".into(), ("ost", Instant::now()));
            m.insert("aaaaaaaa3".into(), ("jpop", Instant::now() - LISTENER_TTL - Duration::from_secs(1)));
        }
        let c = listener_counts();
        assert_eq!(c["total"], 2);
        assert_eq!(c["stations"]["jpop"], 1);
        assert_eq!(c["stations"]["riot"], 0);
    }
}
