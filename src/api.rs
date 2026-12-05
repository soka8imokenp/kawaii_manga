//! Kawaii API mijozi (anime ma'lumotlarining yagona manbai — KAWAII_STANDARD §6). Qo'llanma: `kawaii-api/docs/API.md`.
//!
//! Anime sahifasi uchun `GET /titles/{id}` va 9 ta bo'lim parallel olinadi (`Bundle`). Natija xotirada keshlanadi
//! (`FRESH`); API vaqtincha javob bermasa — eskirgan nusxa (`STALE` gacha) beriladi, sahifa yiqilmaydi. Bo'limlardan
//! biri xato qaytarsa — faqat o'sha bo'lim ko'rinmaydi.

// API sxemasi to'liq yozilgan (qo'llanma bilan bir xil) — ba'zi maydonlar hali sahifada ishlatilmaydi.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde::de::DeserializeOwned;

const FRESH: Duration = Duration::from_secs(10 * 60);
const STALE: Duration = Duration::from_secs(24 * 3600);
const MAX_ENTRIES: usize = 2000;
/// Bir sahifada nechta personaj/jamoa a'zosi (qolgani "Yana ko'rsatish" bilan)
pub const PAGE: u32 = 24;

/// `GET /voices/recent` elementi.
#[derive(Deserialize, Clone)]
pub struct Voice {
    pub id: i64,
    pub episode: VoiceEpisode,
    pub title: Card,
    pub fandub: VoiceFandub,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Deserialize, Clone)]
pub struct VoiceEpisode {
    pub id: i64,
    pub number: f64,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct VoiceFandub {
    pub id: i64,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub logo: Option<Image>,
}

// ── Ma'lumot turlari (API javobi; noma'lum maydonlar e'tiborsiz, yo'qlari — standart qiymat) ─────────────────────

#[derive(Deserialize, Clone, Default)]
pub struct ImgVariant {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Deserialize, Clone, Default)]
pub struct Image {
    pub small: Option<ImgVariant>,
    pub max: Option<ImgVariant>,
}

impl Image {
    /// Bitta havoladan (masalan Kawaii ID avatari) — o'lchami noma'lum.
    pub fn single(url: &str) -> Self {
        let v = ImgVariant { url: url.to_string(), width: 0, height: 0 };
        Self { small: Some(v.clone()), max: Some(v) }
    }

    pub fn small(&self) -> Option<&ImgVariant> {
        self.small.as_ref().or(self.max.as_ref())
    }
    pub fn max(&self) -> Option<&ImgVariant> {
        self.max.as_ref().or(self.small.as_ref())
    }
}

#[derive(Deserialize, Clone, Default)]
pub struct Named {
    pub id: i64,
    pub name: String,
}

#[derive(Deserialize, Clone, Default)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub rank: Option<u32>,
    #[serde(default)]
    pub spoiler: bool,
}

#[derive(Deserialize, Clone, Default)]
pub struct Studio {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub main: bool,
}

#[derive(Deserialize, Clone, Default)]
pub struct AltTitle {
    pub lang: String,
    pub value: String,
}

#[derive(Deserialize, Clone, Default)]
pub struct Dates {
    pub start: Option<String>,
    pub end: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
pub struct MalScore {
    pub score: Option<f32>,
    pub scored_by: Option<u64>,
    pub rank: Option<u64>,
    pub popularity: Option<u64>,
    pub members: Option<u64>,
    pub favorites: Option<u64>,
}

#[derive(Deserialize, Clone, Default)]
pub struct AnilistScore {
    pub score: Option<f32>,
    pub popularity: Option<u64>,
    pub favorites: Option<u64>,
}

#[derive(Deserialize, Clone, Default)]
pub struct OneScore {
    pub score: Option<f32>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Scores {
    #[serde(default)]
    pub mal: MalScore,
    #[serde(default)]
    pub anilist: AnilistScore,
    #[serde(default)]
    pub kitsu: OneScore,
    #[serde(default)]
    pub anidb: OneScore,
}

#[derive(Deserialize, Clone, Default)]
pub struct Images {
    pub poster: Option<Image>,
    pub banner: Option<Image>,
    pub backdrop: Option<Image>,
    pub logo: Option<Image>,
}

#[derive(Deserialize, Clone, Default)]
pub struct NextAiring {
    pub episode: Option<u32>,
    pub at: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Counts {
    #[serde(default)]
    pub episodes: u64,
    #[serde(default)]
    pub characters: u64,
    #[serde(default)]
    pub staff: u64,
    #[serde(default)]
    pub relations: u64,
    #[serde(default)]
    pub videos: u64,
    #[serde(default)]
    pub trailers: u64,
    #[serde(default)]
    pub fandubs: u64,
}

/// To'liq title (`GET /titles/{id}`).
#[derive(Deserialize, Clone, Default)]
pub struct Title {
    pub id: i64,
    #[serde(default)]
    pub kind: String,
    pub format: Option<String>,
    pub status: Option<String>,
    pub title: String,
    #[serde(default)]
    pub titles: HashMap<String, String>,
    #[serde(default)]
    pub alt_titles: Vec<AltTitle>,
    #[serde(default)]
    pub descriptions: HashMap<String, String>,
    pub season: Option<String>,
    pub year: Option<u16>,
    #[serde(default)]
    pub dates: Dates,
    pub episodes: Option<u32>,
    pub episode_duration: Option<u32>,
    pub chapters: Option<u32>,
    pub volumes: Option<u32>,
    pub source_material: Option<String>,
    pub country: Option<String>,
    pub age_rating: Option<String>,
    #[serde(default)]
    pub scores: Scores,
    #[serde(default)]
    pub genres: Vec<Named>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub studios: Vec<Studio>,
    #[serde(default)]
    pub nsfw_flags: Vec<String>,
    #[serde(default)]
    pub images: Images,
    pub trailer_youtube: Option<String>,
    pub next_airing: Option<NextAiring>,
    #[serde(default)]
    pub external_ids: HashMap<String, String>,
    #[serde(default)]
    pub counts: Counts,
    pub updated_at: Option<String>,
}

impl Title {
    /// To'liq title'dan kartochka (ro'yxatlarda bir xil ko'rinish uchun).
    pub fn card(&self) -> Card {
        Card {
            id: self.id,
            kind: self.kind.clone(),
            format: self.format.clone(),
            status: self.status.clone(),
            title: self.title.clone(),
            season: self.season.clone(),
            year: self.year,
            episodes: self.episodes,
            chapters: self.chapters,
            volumes: self.volumes,
            score: self.scores.mal.score,
            genres: self.genres.clone(),
            poster: self.images.poster.clone(),
            has_video: self.counts.videos > 0,
        }
    }
}

/// Kartochka (bog'liq anime'lar, ro'yxatlar).
#[derive(Deserialize, Clone, Default)]
pub struct Card {
    pub id: i64,
    #[serde(default)]
    pub kind: String,
    pub format: Option<String>,
    pub status: Option<String>,
    pub title: String,
    pub season: Option<String>,
    pub year: Option<u16>,
    pub episodes: Option<u32>,
    pub chapters: Option<u32>,
    pub volumes: Option<u32>,
    pub score: Option<f32>,
    #[serde(default)]
    pub genres: Vec<Named>,
    pub poster: Option<Image>,
    #[serde(default)]
    pub has_video: bool,
}

#[derive(Deserialize, Clone, Default)]
pub struct FandubCard {
    pub id: i64,
    #[serde(default)]
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub verified: bool,
    pub logo: Option<Image>,
    pub banner: Option<Image>,
    #[serde(default)]
    pub subscribers: u64,
    #[serde(default)]
    pub titles: u64,
    #[serde(default)]
    pub rating: FandubRating,
}

/// Fandub reytingi (0–10): baholar o'rtachasi, nechta baho va taqsimot (`dist[i]` — `i` ball berganlar).
#[derive(Deserialize, Clone, Default)]
pub struct FandubRating {
    pub score: Option<f32>,
    #[serde(default)]
    pub votes: u64,
    #[serde(default)]
    pub dist: Vec<u64>,
}

/// Fandubga baho va sharh (`GET /fandubs/{key}/reviews`).
#[derive(Deserialize, Clone, Default)]
pub struct FandubReview {
    pub account: ReviewAccount,
    pub score: i16,
    pub body: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Deserialize, Clone, Default)]
pub struct ReviewAccount {
    pub kawaii_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub username: String,
    pub avatar: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
pub struct FandubReviews {
    #[serde(default)]
    pub data: Vec<FandubReview>,
    pub meta: Option<Meta>,
    #[serde(default)]
    pub rating: FandubRating,
}

#[derive(Deserialize, Clone, Default)]
pub struct Track {
    pub track: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub default: bool,
    pub fandub: Option<FandubCard>,
}

#[derive(Deserialize, Clone, Default)]
pub struct EpisodeVideo {
    #[serde(default)]
    pub qualities: Vec<String>,
    pub duration: Option<u32>,
    /// Katta lavhalar soni (`Api::still_url`)
    #[serde(default)]
    pub stills: u32,
    #[serde(default)]
    pub audio: Vec<Track>,
    #[serde(default)]
    pub subtitles: Vec<Track>,
}

impl EpisodeVideo {
    fn uzbek_audio(t: &Track) -> bool {
        t.fandub.is_some() || t.language.as_deref() == Some("uz")
    }

    /// Saytdagi treklar qoidasi (kawaii-api ham shunday cheklaydi): ovoz — yaponcha original va o'zbekcha (fandub),
    /// subtitr — faqat o'zbekcha. O'zbekcha ovoz ham, subtitr ham bo'lmasa — `false` (saytda ko'rsatilmaydi).
    pub fn apply_site_policy(&mut self) -> bool {
        self.audio.retain(|a| Self::uzbek_audio(a) || a.language.as_deref() == Some("ja"));
        self.subtitles.retain(|s| s.language.as_deref() == Some("uz"));
        self.audio.iter().any(Self::uzbek_audio) || !self.subtitles.is_empty()
    }

    /// O'zbek fandub ovozlari (tanlash oynasi uchun)
    pub fn fandubs(&self) -> impl Iterator<Item = &FandubCard> {
        self.audio.iter().filter_map(|a| a.fandub.as_ref())
    }
}

/// Epizodlarga sayt qoidasi: o'zbekcha ovozi yoki subtitri bo'lmagan video saytda "yo'q".
pub fn apply_site_policy(eps: &mut List<Episode>) {
    for e in &mut eps.data {
        if e.video.as_mut().is_some_and(|v| !v.apply_site_policy()) {
            e.video = None;
        }
    }
}

#[derive(Deserialize, Clone, Default)]
pub struct Episode {
    pub id: i64,
    pub number: f64,
    pub title: Option<String>,
    #[serde(default)]
    pub titles: HashMap<String, String>,
    pub synopsis: Option<String>,
    pub aired: Option<String>,
    pub duration: Option<u32>,
    pub video: Option<EpisodeVideo>,
    #[serde(default)]
    pub filler: bool,
    #[serde(default)]
    pub recap: bool,
}

#[derive(Deserialize, Clone, Default)]
pub struct VoiceActor {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    pub language: Option<String>,
    pub image: Option<Image>,
}

#[derive(Deserialize, Clone, Default)]
pub struct FandubCast {
    pub fandub: Option<FandubCard>,
    pub kawaii_id: Option<serde_json::Value>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Character {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    pub role: Option<String>,
    pub image: Option<Image>,
    #[serde(default)]
    pub voice_actors: Vec<VoiceActor>,
    #[serde(default)]
    pub fandub_cast: Vec<FandubCast>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Staff {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    #[serde(default)]
    pub roles: Vec<String>,
    pub image: Option<Image>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Relation {
    pub relation: String,
    pub title: Card,
}

#[derive(Deserialize, Clone, Default)]
pub struct GalleryImage {
    pub id: i64,
    pub kind: String,
    #[serde(default)]
    pub primary: bool,
    pub small: Option<ImgVariant>,
    pub max: Option<ImgVariant>,
    pub source: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Service {
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
    pub icon: Option<Image>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Streaming {
    pub service: Service,
    pub url: String,
}

#[derive(Deserialize, Clone, Default)]
pub struct Theme {
    pub kind: String,
    pub sequence: Option<u32>,
    pub song: Option<String>,
    pub artist: Option<String>,
    pub episodes: Option<String>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Trailer {
    pub id: i64,
    #[serde(default)]
    pub kind: String,
    /// O'zbekcha nom (tarjima → promo nomi → admin bergan nom)
    pub name: Option<String>,
    #[serde(default)]
    pub name_original: Option<String>,
    pub language: Option<String>,
    pub manifest: Option<String>,
    /// Eski API: ochiq CDN'dagi MP4. Yangisida yo'q — havola faqat kirgan foydalanuvchiga
    /// (`GET /trailers/{id}/playback`, pleyer o'zi so'raydi)
    #[serde(default)]
    pub video: Option<String>,
    /// Kawaii CDN'da video bor (yangi API)
    #[serde(default)]
    pub playable: bool,
    pub poster: Option<String>,
    pub duration: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub promo_id: Option<i64>,
}

/// Promo video (YouTube): Kawaii CDN'ga yuklanmaganlari saytda vaqtincha shu yerdan ko'rsatiladi.
#[derive(Deserialize, Clone, Default)]
pub struct Promo {
    pub id: i64,
    #[serde(default)]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub name_original: Option<String>,
    pub youtube: Option<String>,
    /// CDN'ga yuklangan treyler (bo'lsa — YouTube kerak emas)
    pub trailer_id: Option<i64>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Work {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    pub note: Option<String>,
    pub started_on: Option<String>,
    pub finished_on: Option<String>,
    pub episodes_done: Option<u32>,
}

#[derive(Deserialize, Clone, Default)]
pub struct TitleFandub {
    #[serde(flatten)]
    pub card: FandubCard,
    #[serde(default)]
    pub work: Work,
}

#[derive(Deserialize, Clone, Default)]
pub struct Meta {
    pub page: Option<u32>,
    pub limit: Option<u32>,
    pub total: Option<u64>,
}

#[derive(Deserialize, Clone)]
pub struct List<T> {
    pub data: Vec<T>,
    #[serde(default)]
    pub meta: Option<Meta>,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            meta: None,
        }
    }
}

impl<T> List<T> {
    pub fn total(&self) -> u64 {
        self.meta
            .as_ref()
            .and_then(|m| m.total)
            .unwrap_or(self.data.len() as u64)
    }
}

/// Anime sahifasi uchun hammasi.
#[derive(Clone, Default)]
pub struct Bundle {
    pub title: Title,
    pub episodes: List<Episode>,
    pub characters: List<Character>,
    pub staff: List<Staff>,
    pub relations: List<Relation>,
    pub images: List<GalleryImage>,
    pub streaming: List<Streaming>,
    pub themes: List<Theme>,
    pub trailers: List<Trailer>,
    pub promos: List<Promo>,
    pub fandubs: List<TitleFandub>,
}

/// Janr (katalog filtri uchun).
#[derive(Deserialize, Clone, Default)]
pub struct Genre {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub titles: u64,
}

/// Teg (katalog filtri; `name` — o'zbekcha, `original` — inglizcha).
#[derive(Deserialize, Clone, Default)]
pub struct TagInfo {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub original: String,
    #[serde(default)]
    pub category: Option<String>,
}

/// Fandub (qidiruv natijasi / ro'yxat).
#[derive(Deserialize, Clone, Default)]
pub struct FandubLite {
    pub id: i64,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub titles: u64,
    #[serde(default)]
    pub verified: bool,
    pub logo: Option<Image>,
}

#[derive(Deserialize, Clone, Default)]
pub struct FandubStats {
    #[serde(default)]
    pub titles: u64,
    #[serde(default)]
    pub members: u64,
    #[serde(default)]
    pub subscribers: u64,
    #[serde(default)]
    pub completed: u64,
    #[serde(default)]
    pub ongoing: u64,
    #[serde(default)]
    pub episodes_with_audio: u64,
}

/// Kawaii ID profili (kawaii-api `account` sifatida qo'shadi; Kawaii ID javob bermasa — yo'q).
#[derive(Deserialize, Clone, Default)]
pub struct Account {
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar: Option<String>,
    pub level: Option<u32>,
}

/// Fandub rahbari (`leaders`).
#[derive(Deserialize, Clone, Default)]
pub struct FandubLeader {
    pub nickname: Option<String>,
    pub account: Option<Account>,
}

/// Fandub sahifasi (`GET /fandubs/{slug}`).
#[derive(Deserialize, Clone, Default)]
pub struct FandubInfo {
    pub id: i64,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    pub language: Option<String>,
    #[serde(default)]
    pub verified: bool,
    pub founded_on: Option<String>,
    #[serde(default)]
    pub alt_names: Vec<String>,
    pub description: Option<String>,
    pub logo: Option<Image>,
    pub banner: Option<Image>,
    /// `{"telegram": "...", "youtube": "...", ...}` — qiymati matn bo'lmaganlari tashlanadi
    #[serde(default)]
    pub links: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub leaders: Vec<FandubLeader>,
    #[serde(default)]
    pub stats: FandubStats,
    #[serde(default)]
    pub rating: FandubRating,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

/// Fandub ovozlashtirgan anime (`GET /fandubs/{slug}/titles`).
#[derive(Deserialize, Clone, Default)]
pub struct FandubTitleRow {
    pub title: Card,
    #[serde(default)]
    pub work: Work,
}

/// Fandub a'zosi (`GET /fandubs/{slug}/members`).
#[derive(Deserialize, Clone, Default)]
pub struct FandubMember {
    #[serde(default)]
    pub roles: Vec<String>,
    pub nickname: Option<String>,
    pub joined_on: Option<String>,
    pub left_on: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub voiced_count: u64,
    pub account: Option<Account>,
}

#[derive(Deserialize, Clone, Default)]
pub struct CastCharacter {
    pub id: i64,
    pub name: String,
    pub image: Option<Image>,
}

/// Fandub ovoz bergan personaj (`GET /fandubs/{slug}/cast`).
#[derive(Deserialize, Clone, Default)]
pub struct FandubCastRow {
    pub title: Card,
    pub character: CastCharacter,
    pub account: Option<Account>,
}

/// Fandub sahifasi uchun hammasi.
#[derive(Clone, Default)]
pub struct FandubBundle {
    pub info: FandubInfo,
    pub titles: List<FandubTitleRow>,
    pub members: List<FandubMember>,
    pub cast: List<FandubCastRow>,
}

/// Studiya kartasi (`GET /studios`).
#[derive(Deserialize, Clone, Default)]
pub struct StudioCard {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    pub logo: Option<Image>,
    pub established: Option<String>,
    pub favorites: Option<u64>,
    #[serde(default)]
    pub titles: u64,
    #[serde(default)]
    pub animated: u64,
}

#[derive(Deserialize, Clone, Default)]
pub struct StudioLink {
    pub name: String,
    pub url: String,
}

#[derive(Deserialize, Clone, Default)]
pub struct StudioStats {
    #[serde(default)]
    pub titles: u64,
    #[serde(default)]
    pub roles: HashMap<String, u64>,
    #[serde(default)]
    pub formats: HashMap<String, u64>,
    pub first_year: Option<i32>,
    pub last_year: Option<i32>,
    pub avg_score: Option<f32>,
    #[serde(default)]
    pub members: u64,
}

#[derive(Deserialize, Clone, Default)]
pub struct YearCount {
    pub year: i32,
    pub count: u64,
}

#[derive(Deserialize, Clone, Default)]
pub struct GenreCount {
    pub id: i64,
    pub name: String,
    pub count: u64,
}

/// Studiya sahifasi (`GET /studios/{id}`).
#[derive(Deserialize, Clone, Default)]
pub struct StudioInfo {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    #[serde(default)]
    pub alt_names: Vec<String>,
    pub mal_id: Option<i64>,
    pub about: Option<String>,
    pub about_lang: Option<String>,
    pub established: Option<String>,
    pub favorites: Option<u64>,
    #[serde(default)]
    pub links: Vec<StudioLink>,
    pub logo: Option<Image>,
    #[serde(default)]
    pub stats: StudioStats,
    #[serde(default)]
    pub years: Vec<YearCount>,
    #[serde(default)]
    pub genres: Vec<GenreCount>,
    #[serde(default)]
    pub popular: Vec<Card>,
}

/// Studiya anime'si (`GET /studios/{id}/titles`).
#[derive(Deserialize, Clone, Default)]
pub struct StudioTitleRow {
    pub title: Card,
    #[serde(default)]
    pub role: String,
}

#[derive(Clone, Default)]
pub struct StudioBundle {
    pub info: StudioInfo,
    pub titles: List<StudioTitleRow>,
}

/// Tug'ilgan / vafot etgan sana (qismlari bo'lmasligi mumkin).
#[derive(Deserialize, Clone, Default)]
pub struct PartialDate {
    pub year: Option<i32>,
    pub month: Option<u32>,
    pub day: Option<u32>,
}

#[derive(Deserialize, Clone, Default)]
pub struct PersonRef {
    pub id: i64,
    pub name: String,
    pub language: Option<String>,
    pub image: Option<Image>,
}

/// Personaj qaysi animeda (rol, ovoz aktyorlari, o'zbekcha ovoz bergan fandublar).
#[derive(Deserialize, Clone, Default)]
pub struct Appearance {
    pub title: Card,
    pub role: Option<String>,
    #[serde(default)]
    pub voice_actors: Vec<PersonRef>,
    #[serde(default)]
    pub fandub_cast: Vec<FandubCast>,
}

/// Personaj sahifasi (`GET /characters/{id}`).
#[derive(Deserialize, Clone, Default)]
pub struct CharacterInfo {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    #[serde(default)]
    pub alt_names: Vec<String>,
    pub description: Option<String>,
    pub gender: Option<String>,
    pub age: Option<serde_json::Value>,
    pub blood_type: Option<String>,
    pub favorites: Option<u64>,
    #[serde(default)]
    pub birth: PartialDate,
    pub image: Option<Image>,
    #[serde(default)]
    pub appearances: Vec<Appearance>,
}

#[derive(Deserialize, Clone, Default)]
pub struct VoicedCharacter {
    pub id: i64,
    pub name: String,
    pub role: Option<String>,
    pub image: Option<Image>,
}

/// Ovoz bergan roli: anime + personaj.
#[derive(Deserialize, Clone, Default)]
pub struct VoiceRole {
    pub title: Card,
    pub language: Option<String>,
    pub character: VoicedCharacter,
}

/// Ishlagan animesi (jamoada): rollari.
#[derive(Deserialize, Clone, Default)]
pub struct StaffRole {
    pub title: Card,
    #[serde(default)]
    pub roles: Vec<String>,
}

/// Odam sahifasi (`GET /people/{id}`): ovoz aktyori, rejissyor, mangaka ...
#[derive(Deserialize, Clone, Default)]
pub struct PersonInfo {
    pub id: i64,
    pub name: String,
    pub name_native: Option<String>,
    #[serde(default)]
    pub alt_names: Vec<String>,
    pub description: Option<String>,
    pub gender: Option<String>,
    pub language: Option<String>,
    pub age: Option<serde_json::Value>,
    pub home_town: Option<String>,
    pub blood_type: Option<String>,
    #[serde(default)]
    pub years_active: Vec<serde_json::Value>,
    #[serde(default)]
    pub occupations: Vec<String>,
    pub website: Option<String>,
    pub favorites: Option<u64>,
    #[serde(default)]
    pub birth: PartialDate,
    pub death: Option<PartialDate>,
    pub image: Option<Image>,
    #[serde(default)]
    pub voiced: Vec<VoiceRole>,
    #[serde(default)]
    pub staff: Vec<StaffRole>,
}

/// Tezkor qidiruvdagi personaj yoki odam (kawaii-api `GET /search`).
#[derive(Deserialize, Clone, Default)]
pub struct PersonHit {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub name_native: Option<String>,
    #[serde(default)]
    pub image: Option<Image>,
}

#[derive(Deserialize, Clone, Default)]
pub struct PeopleHits {
    #[serde(default)]
    pub characters: Vec<PersonHit>,
    #[serde(default)]
    pub people: Vec<PersonHit>,
}

/// Franshiza (kawaii-api `GET /franchises`): birinchi chiqqan animesi, animelar soni, yillar.
#[derive(Deserialize, Clone, Default)]
pub struct FranchiseHit {
    pub id: i64,
    pub title: Card,
    pub titles: i64,
    #[serde(default)]
    pub year_from: Option<i32>,
    #[serde(default)]
    pub year_to: Option<i32>,
}

#[derive(Deserialize, Default)]
struct FranchiseList {
    #[serde(default)]
    franchises: Vec<FranchiseHit>,
}

/// Franshiza (`/franchise/{id}`): bog'lanishlar (`/titles/{id}/relations`) bo'ylab topilgan barcha animelar.
/// kawaii-api franshiza tarkibini bermaydi — `Api::franchise` uni o'zi yig'adi (natija uzoq keshlanadi).
#[derive(Clone, Default)]
pub struct Franchise {
    /// Kanonik id — eng birinchi chiqqan anime (kawaii-api'ning franshiza id'si ham shu)
    pub id: i64,
    /// Asosiy taytl (birinchi TV seriya, bo'lmasa birinchisi) — nom, banner, tavsif shundan
    pub main: Title,
    /// Ko'rish tartibida (yil, fasl)
    pub titles: Vec<FranchiseTitle>,
    /// Asl manba (manga, ranobe…)
    pub sources: Vec<Card>,
}

#[derive(Clone, Default)]
pub struct FranchiseTitle {
    pub card: Card,
    /// Asosiy hikoya: asosiy taytldan davomi/oldingisi (SEQUEL/PREQUEL) zanjiri
    pub main: bool,
}

/// Fasl tartibi (yil ichida)
fn season_rank(s: Option<&str>) -> u8 {
    match s {
        Some("WINTER") => 0,
        Some("SPRING") => 1,
        Some("SUMMER") => 2,
        Some("FALL") => 3,
        _ => 4,
    }
}

/// Ko'rish tartibi kaliti: yil, fasl, id (yili yo'qlari oxirida)
pub fn watch_order(c: &Card) -> (u16, u8, i64) {
    (c.year.unwrap_or(u16::MAX), season_rank(c.season.as_deref()), c.id)
}

/// Franshizaga qo'shilmaydigan bog'lanishlar (faqat personaj umumiy yoki tasodifiy aloqa)
const FRANCHISE_SKIP: &[&str] = &["CHARACTER", "OTHER"];
/// Bitta franshizada ko'pi bilan shuncha anime (API'ga so'rovlar chegarasi)
const FRANCHISE_MAX: usize = 120;

/// Tezkor qidiruv natijasi.
#[derive(Clone, Default)]
pub struct QuickResults {
    pub titles: List<Card>,
    pub fandubs: List<FandubLite>,
}

// ── Mijoz ───────────────────────────────────────────────────────────────────

/// Kalit → (vaqt, qiymat) xotira keshi: `fresh` ichida — API'ga bormaydi; API yiqilsa `STALE` gacha eski nusxa.
struct Memo<T> {
    map: Mutex<HashMap<String, (Instant, Arc<T>)>>,
    max: usize,
}

impl<T> Memo<T> {
    fn new(max: usize) -> Self {
        Self {
            map: Mutex::new(HashMap::new()),
            max,
        }
    }

    /// (yangi bo'lsa — qiymat, eskirgan bo'lsa — zaxira)
    fn get(&self, key: &str, fresh: Duration) -> (Option<Arc<T>>, Option<Arc<T>>) {
        let m = self.map.lock().unwrap_or_else(|e| e.into_inner());
        match m.get(key) {
            Some((at, v)) if at.elapsed() < fresh => (Some(v.clone()), None),
            Some((at, v)) if at.elapsed() < STALE => (None, Some(v.clone())),
            _ => (None, None),
        }
    }

    fn put(&self, key: String, v: Arc<T>) {
        let mut m = self.map.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() >= self.max
            && let Some(old) = m
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(k, _)| k.clone())
        {
            m.remove(&old);
        }
        m.insert(key, (Instant::now(), v));
    }
}

/// Katalog ro'yxati tez-tez o'zgarmaydi; janr/teg ro'yxati — juda kam
const LIST_FRESH: Duration = Duration::from_secs(120);
const META_FRESH: Duration = Duration::from_secs(6 * 3600);

pub enum Error {
    NotFound,
    Unavailable(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => f.write_str("topilmadi"),
            Error::Unavailable(e) => f.write_str(e),
        }
    }
}

struct Cached {
    at: Instant,
    bundle: Arc<Bundle>,
}

pub struct Api {
    base: String,
    http: reqwest::Client,
    cache: Mutex<HashMap<i64, Cached>>,
    lists: Memo<List<Card>>,
    franchises: Memo<Franchise>,
    popular_franchises: Memo<Vec<FranchiseHit>>,
    quick: Memo<QuickResults>,
    genres: Memo<Vec<Genre>>,
    tags: Memo<Vec<TagInfo>>,
}

static API: OnceLock<Api> = OnceLock::new();

pub fn init(base: &str) {
    let _ = API.set(Api::new(base));
}

pub fn get() -> &'static Api {
    API.get_or_init(|| Api::new("https://api.kawaii.uz/v1"))
}

impl Api {
    /// kawaii-api manzili (`https://api.kawaii.uz/v1`) — brauzer pleyeri ham shu yerdan so'raydi.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Epizod lavhasi (`n` = 1…`stills`): kawaii-api yopiq bucket'dagi rasmga imzolangan havola bilan yo'naltiradi.
    pub fn still_url(&self, episode_id: i64, n: u32) -> String {
        format!("{}/episodes/{episode_id}/stills/{n}", self.base)
    }

    /// API'ning origin'i (`https://api.kawaii.uz`) — CSP `connect-src` uchun.
    pub fn origin(&self) -> &str {
        let rest = self.base.split_once("://").map_or(0, |(s, _)| s.len() + 3);
        let end = self.base[rest..].find('/').map_or(self.base.len(), |i| rest + i);
        &self.base[..end]
    }

    fn new(base: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("kawaii-manga/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(8))
            .connect_timeout(Duration::from_secs(3))
            .pool_idle_timeout(Duration::from_secs(90))
            .build()
            .expect("reqwest");
        Self {
            base: base.trim_end_matches('/').to_string(),
            http,
            cache: Mutex::new(HashMap::new()),
            lists: Memo::new(500),
            franchises: Memo::new(300),
            popular_franchises: Memo::new(1),
            quick: Memo::new(500),
            genres: Memo::new(1),
            tags: Memo::new(1),
        }
    }

    /// Fandub ovozi epizodga qo'shilgan voqealar (`GET /voices/recent`): `after` — shundan keyingilari (eskisidan
    /// yangisiga), bo'lmasa eng yangilari.
    pub async fn recent_voices(&self, after: Option<i64>, fandub: Option<&str>, limit: u32) -> Result<List<Voice>, Error> {
        let mut q = format!("/voices/recent?limit={limit}&lang=uz");
        if let Some(a) = after {
            q.push_str(&format!("&after={a}"));
        }
        if let Some(f) = fandub {
            q.push_str(&format!("&fandub={}", form_urlencoded::byte_serialize(f.as_bytes()).collect::<String>()));
        }
        self.fetch(&q).await
    }

    async fn fetch<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        let url = format!("{}{path}", self.base);
        let res = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| Error::Unavailable(format!("{url}: {e}")))?;
        match res.status().as_u16() {
            404 => Err(Error::NotFound),
            200..=299 => res
                .json::<T>()
                .await
                .map_err(|e| Error::Unavailable(format!("{url}: javob o'qilmadi: {e}"))),
            s => Err(Error::Unavailable(format!("{url}: {s}"))),
        }
    }

    /// Kirgan foydalanuvchi nomidan (Kawaii ID JWT bilan) GET — pleyer uchun (`/play/*`). Holat va JSON qaytadi
    /// (401/403/404 ham — chaqiruvchi o'zi hal qiladi).
    pub async fn user_json(&self, path: &str, token: &str) -> Result<(u16, serde_json::Value), Error> {
        let url = format!("{}{path}", self.base);
        let res = self
            .http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| Error::Unavailable(format!("{url}: {e}")))?;
        let status = res.status().as_u16();
        let body = res.json::<serde_json::Value>().await.unwrap_or(serde_json::Value::Null);
        Ok((status, body))
    }

    /// Kirgan foydalanuvchi nomidan JSON tana bilan (`PUT /fandubs/{key}/review`). Holat va JSON.
    pub async fn user_send_json(&self, method: reqwest::Method, path: &str, token: &str, body: &serde_json::Value) -> Result<(u16, serde_json::Value), Error> {
        let url = format!("{}{path}", self.base);
        let res = self
            .http
            .request(method, &url)
            .bearer_auth(token)
            .json(body)
            .send()
            .await
            .map_err(|e| Error::Unavailable(format!("{url}: {e}")))?;
        let status = res.status().as_u16();
        let body = res.json::<serde_json::Value>().await.unwrap_or(serde_json::Value::Null);
        Ok((status, body))
    }

    /// Kirgan foydalanuvchi nomidan yozish (`POST`/`DELETE`, masalan fandubga obuna). Holat va JSON.
    pub async fn user_send(&self, method: reqwest::Method, path: &str, token: &str) -> Result<(u16, serde_json::Value), Error> {
        let url = format!("{}{path}", self.base);
        let res = self
            .http
            .request(method, &url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| Error::Unavailable(format!("{url}: {e}")))?;
        let status = res.status().as_u16();
        let body = res.json::<serde_json::Value>().await.unwrap_or(serde_json::Value::Null);
        Ok((status, body))
    }

    /// Imzolangan HLS playlist/VTT (`/stream/{token}/{path}`) — token yo'lda, cookie kerak emas. Sayt orqali
    /// o'tkaziladi (brauzer uchun bir xil origin — CORS kerak emas). Holat, Content-Type va tana.
    pub async fn stream(&self, token: &str, path: &str) -> Result<(u16, String, Vec<u8>), Error> {
        let url = format!("{}/stream/{token}/{path}", self.base);
        let res = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| Error::Unavailable(format!("{url}: {e}")))?;
        let status = res.status().as_u16();
        let ctype = res
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();
        let body = res
            .bytes()
            .await
            .map_err(|e| Error::Unavailable(format!("{url}: {e}")))?;
        Ok((status, ctype, body.to_vec()))
    }

    /// Bo'lim: xato bo'lsa — bo'sh (sahifaning qolgani ko'rinaveradi).
    async fn section<T>(&self, path: String) -> List<T>
    where
        T: DeserializeOwned,
    {
        match self.fetch::<List<T>>(&path).await {
            Ok(l) => l,
            Err(Error::NotFound) => List::default(),
            Err(Error::Unavailable(e)) => {
                tracing::warn!("kawaii-api bo'limi olinmadi: {e}");
                List::default()
            }
        }
    }

    /// Faqat title (bosh sahifa kartalari): anime sahifasi keshida bo'lsa — o'sha, bo'lmasa `GET /titles/{id}`.
    pub async fn title(&self, id: i64) -> Result<Title, Error> {
        if id == crate::local_ranobe::VIVARIUM_ID {
            return Ok(crate::local_ranobe::title());
        }
        if let Some(e) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).get(&id) {
            if e.at.elapsed() < STALE {
                return Ok(e.bundle.title.clone());
            }
        }
        self.fetch::<Title>(&format!("/titles/{id}")).await
    }

    /// Anime sahifasi ma'lumotlari (keshdan yoki API'dan).
    pub async fn bundle(&self, id: i64) -> Result<Arc<Bundle>, Error> {
        if id == crate::local_ranobe::VIVARIUM_ID {
            return Ok(crate::local_ranobe::bundle());
        }
        let stale = {
            let c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            match c.get(&id) {
                Some(e) if e.at.elapsed() < FRESH => return Ok(e.bundle.clone()),
                Some(e) if e.at.elapsed() < STALE => Some(e.bundle.clone()),
                _ => None,
            }
        };
        let base = format!("/titles/{id}");
        let title = match self.fetch::<Title>(&base).await {
            Ok(t) => t,
            Err(Error::NotFound) => {
                self.cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&id);
                return Err(Error::NotFound);
            }
            Err(Error::Unavailable(e)) => {
                return match stale {
                    Some(b) => {
                        tracing::warn!("kawaii-api javob bermadi, eski nusxa: {e}");
                        Ok(b)
                    }
                    None => Err(Error::Unavailable(e)),
                };
            }
        };
        let (
            episodes,
            characters,
            staff,
            relations,
            images,
            streaming,
            themes,
            trailers,
            promos,
            fandubs,
        ) = futures::join!(
            self.section(format!("{base}/episodes")),
            self.section(format!("{base}/characters?limit={PAGE}")),
            self.section(format!("{base}/staff?limit={PAGE}")),
            self.section(format!("{base}/relations")),
            self.section(format!("{base}/images")),
            self.section(format!("{base}/streaming")),
            self.section(format!("{base}/themes")),
            self.section(format!("{base}/trailers")),
            self.section(format!("{base}/promos")),
            self.section(format!("{base}/fandubs")),
        );
        let mut episodes = episodes;
        apply_site_policy(&mut episodes);
        let bundle = Arc::new(Bundle {
            title,
            episodes,
            characters,
            staff,
            relations,
            images,
            streaming,
            themes,
            trailers,
            promos,
            fandubs,
        });
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if c.len() >= MAX_ENTRIES {
            // Eng eskisi chiqariladi
            if let Some(old) = c.iter().min_by_key(|(_, v)| v.at).map(|(k, _)| *k) {
                c.remove(&old);
            }
        }
        c.insert(
            id,
            Cached {
                at: Instant::now(),
                bundle: bundle.clone(),
            },
        );
        Ok(bundle)
    }

    /// Personajlar / jamoa keyingi sahifasi ("Yana ko'rsatish").
    /// Anime opening/endinglari (Arena nominatsiyalari uchun)
    pub async fn themes(&self, id: i64) -> List<Theme> {
        self.section(format!("/titles/{id}/themes")).await
    }

    /// Asar rasmlari (posterlar, tom muqovalari, bannerlar).
    pub async fn images(&self, id: i64) -> List<GalleryImage> {
        self.section(format!("/titles/{id}/images")).await
    }

    pub async fn characters(&self, id: i64, page: u32) -> List<Character> {
        self.section(format!("/titles/{id}/characters?limit={PAGE}&page={page}"))
            .await
    }

    pub async fn staff(&self, id: i64, page: u32) -> List<Staff> {
        self.section(format!("/titles/{id}/staff?limit={PAGE}&page={page}"))
            .await
    }

    /// Katalog: `GET /titles?{query}` (keshlangan; API yiqilsa — eski nusxa).
    pub async fn titles(&self, query: &str) -> Result<Arc<List<Card>>, Error> {
        let (fresh, stale) = self.lists.get(query, LIST_FRESH);
        if let Some(v) = fresh {
            return Ok(v);
        }
        match self.fetch::<List<Card>>(&format!("/titles?{query}")).await {
            Ok(mut l) => {
                let q_low = query.to_ascii_lowercase();
                let is_ranobe_or_match = q_low.contains("format=novel")
                    || q_low.contains("vivarium")
                    || q_low.contains("ado");
                let first_page = !q_low.contains("page=") || q_low.contains("page=1&") || q_low.ends_with("page=1");
                if is_ranobe_or_match && first_page && !l.data.iter().any(|c| c.id == crate::local_ranobe::VIVARIUM_ID) {
                    let cap = q_low
                        .split('&')
                        .find_map(|p| p.strip_prefix("limit=").and_then(|v| v.parse::<usize>().ok()));
                    l.data.insert(0, crate::local_ranobe::card());
                    if let Some(n) = cap {
                        l.data.truncate(n);
                    }
                }
                let v = Arc::new(l);
                self.lists.put(query.to_string(), v.clone());
                Ok(v)
            }
            Err(e) => match (stale, e) {
                (Some(v), Error::Unavailable(m)) => {
                    tracing::warn!("katalog: eski nusxa ({m})");
                    Ok(v)
                }
                (_, e) => Err(e),
            },
        }
    }

    /// Tezkor qidiruv: animelar (mashhurlik bo'yicha) va fandublar, parallel; 60 s keshlanadi. Xato bo'lsa — bo'sh.
    pub async fn quick_search(&self, q: &str) -> Arc<QuickResults> {
        let key = q.trim().to_lowercase();
        let (fresh, stale) = self.quick.get(&key, Duration::from_secs(60));
        if let Some(v) = fresh {
            return v;
        }
        let enc: String = form_urlencoded::byte_serialize(key.as_bytes()).collect();
        let (tp, fp) = (
            format!("/titles?kind=manga&limit=8&q={enc}"),
            format!("/fandubs?limit=6&q={enc}"),
        );
        let (titles, fandubs) = futures::join!(
            self.fetch::<List<Card>>(&tp),
            self.fetch::<List<FandubLite>>(&fp)
        );
        match (titles, fandubs) {
            (Ok(t), f) => {
                let v = Arc::new(QuickResults {
                    titles: t,
                    fandubs: f.unwrap_or_default(),
                });
                self.quick.put(key, v.clone());
                v
            }
            (Err(_), _) => stale.unwrap_or_default(),
        }
    }

    /// Fandub sahifasi: ma'lumot, animelari (`status` bo'yicha, sahifalab), a'zolari va ovoz bergan personajlari —
    /// parallel. Fandub topilmasa / API ishlamasa — xato; qolgan bo'limlar xato bo'lsa bo'sh.
    pub async fn fandub_bundle(
        &self,
        slug: &str,
        status: Option<&str>,
        page: u32,
        limit: u32,
    ) -> Result<FandubBundle, Error> {
        let enc: String = form_urlencoded::byte_serialize(slug.as_bytes()).collect();
        let st = status.map(|s| format!("&status={s}")).unwrap_or_default();
        let info_path = format!("/fandubs/{enc}");
        let (info, titles, members, cast) = futures::join!(
            self.fetch::<FandubInfo>(&info_path),
            self.section(format!(
                "/fandubs/{enc}/titles?page={page}&limit={limit}{st}"
            )),
            self.section(format!("/fandubs/{enc}/members")),
            self.section(format!("/fandubs/{enc}/cast")),
        );
        Ok(FandubBundle {
            info: info?,
            titles,
            members,
            cast,
        })
    }

    /// Fandub a'zolari (`GET /fandubs/{key}/members`) — post yozish huquqi uchun.
    pub async fn fandub_members(&self, key: &str) -> List<FandubMember> {
        let enc: String = form_urlencoded::byte_serialize(key.as_bytes()).collect();
        self.section(format!("/fandubs/{enc}/members")).await
    }

    /// Faqat fandub ma'lumoti (`GET /fandubs/{key}`, `key` — ID yoki slug): forum mavzusiga biriktirish uchun.
    pub async fn fandub_info(&self, key: &str) -> Result<FandubInfo, Error> {
        let enc: String = form_urlencoded::byte_serialize(key.as_bytes()).collect();
        self.fetch(&format!("/fandubs/{enc}")).await
    }

    /// Fandub baholari (`GET /fandubs/{key}/reviews`) — baholar tabi ochilganda.
    pub async fn fandub_reviews(&self, key: &str, page: u32) -> Result<FandubReviews, Error> {
        let enc: String = form_urlencoded::byte_serialize(key.as_bytes()).collect();
        self.fetch(&format!("/fandubs/{enc}/reviews?page={page}&limit=20")).await
    }

    /// Studiya sahifasi: ma'lumot va anime'lari (`role`, `sort` bo'yicha, sahifalab) — parallel.
    /// Faqat studiya ma'lumoti (profildagi sevimlilar ro'yxati).
    pub async fn studio(&self, id: i64) -> Result<StudioInfo, Error> {
        self.fetch::<StudioInfo>(&format!("/studios/{id}")).await
    }

    pub async fn studio_bundle(
        &self,
        id: i64,
        role: &str,
        sort: &str,
        page: u32,
        limit: u32,
    ) -> Result<StudioBundle, Error> {
        let info_path = format!("/studios/{id}");
        let (info, titles) = futures::join!(
            self.fetch::<StudioInfo>(&info_path),
            self.section(format!(
                "/studios/{id}/titles?role={role}&sort={sort}&page={page}&limit={limit}"
            )),
        );
        Ok(StudioBundle {
            info: info?,
            titles,
        })
    }

    /// Studiyalar ro'yxati (`sort`: titles | favorites | name | newest; `role`: studio | all).
    pub async fn studios(
        &self,
        q: &str,
        sort: &str,
        role: &str,
        page: u32,
        limit: u32,
    ) -> Result<List<StudioCard>, Error> {
        let enc: String = form_urlencoded::byte_serialize(q.as_bytes()).collect();
        self.fetch::<List<StudioCard>>(&format!(
            "/studios?sort={sort}&role={role}&page={page}&limit={limit}&q={enc}"
        ))
        .await
    }

    /// Tezkor qidiruv: personajlar va odamlar (bitta so'rov). Xato bo'lsa — bo'sh.
    pub async fn search_people(&self, q: &str) -> PeopleHits {
        let enc: String = form_urlencoded::byte_serialize(q.trim().as_bytes()).collect();
        self.fetch::<PeopleHits>(&format!("/search?limit=8&q={enc}")).await.unwrap_or_default()
    }

    /// Tezkor qidiruv: franshizalar. Xato bo'lsa — bo'sh.
    pub async fn franchises(&self, q: &str) -> Vec<FranchiseHit> {
        let enc: String = form_urlencoded::byte_serialize(q.trim().as_bytes()).collect();
        self.fetch::<FranchiseList>(&format!("/franchises?limit=8&q={enc}")).await.map(|l| l.franchises).unwrap_or_default()
    }

    /// Franshiza: `id` dagi animedan boshlab bog'lanishlar bo'ylab (qatlam-qatlam, parallel) barcha animelar.
    /// 6 soat keshlanadi; API yiqilsa — eski nusxa. `id` anime bo'lmasa yoki topilmasa — `NotFound`.
    pub async fn franchise(&self, id: i64) -> Result<Arc<Franchise>, Error> {
        let key = id.to_string();
        let (fresh, stale) = self.franchises.get(&key, Duration::from_secs(6 * 3600));
        if let Some(v) = fresh {
            return Ok(v);
        }
        match self.build_franchise(id).await {
            Ok(f) => {
                let v = Arc::new(f);
                // Tarkibidagi har bir anime id'si bo'yicha ham — boshqa fasldan kirilsa ham qayta yig'ilmaydi
                for t in &v.titles {
                    self.franchises.put(t.card.id.to_string(), v.clone());
                }
                self.franchises.put(key, v.clone());
                Ok(v)
            }
            Err(Error::Unavailable(m)) if stale.is_some() => {
                tracing::warn!("franshiza: eski nusxa ({m})");
                Ok(stale.unwrap_or_default())
            }
            Err(e) => Err(e),
        }
    }

    async fn build_franchise(&self, id: i64) -> Result<Franchise, Error> {
        let start = self.title(id).await?;
        if start.kind != "anime" {
            return Err(Error::NotFound);
        }
        let mut cards: HashMap<i64, Card> = HashMap::from([(id, start.card())]);
        let mut sources: HashMap<i64, Card> = HashMap::new();
        // Davomi/oldingisi bog'lanishlari — asosiy hikoya zanjiri uchun
        let mut chain: Vec<(i64, i64)> = Vec::new();
        let mut level = vec![id];
        while !level.is_empty() && cards.len() < FRANCHISE_MAX {
            let found = futures::future::join_all(level.iter().map(|t| async move {
                (*t, self.fetch::<List<Relation>>(&format!("/titles/{t}/relations?limit=50")).await)
            }))
            .await;
            let mut next = Vec::new();
            for (from, res) in found {
                let rels = match res {
                    Ok(l) => l.data,
                    // Bitta bo'g'in ochilmasa ham qolgani ko'rsatiladi; boshlang'ichi ochilmasa — xato
                    Err(e) if from == id => return Err(e),
                    Err(_) => continue,
                };
                for r in rels {
                    if FRANCHISE_SKIP.contains(&r.relation.as_str()) {
                        continue;
                    }
                    if r.title.kind != "anime" {
                        if r.relation == "SOURCE" || r.relation == "ADAPTATION" {
                            sources.entry(r.title.id).or_insert(r.title);
                        }
                        continue;
                    }
                    if matches!(r.relation.as_str(), "SEQUEL" | "PREQUEL") {
                        chain.push((from, r.title.id));
                    }
                    if !cards.contains_key(&r.title.id) && cards.len() < FRANCHISE_MAX {
                        next.push(r.title.id);
                        cards.insert(r.title.id, r.title);
                    }
                }
            }
            level = next;
        }
        let mut list: Vec<Card> = cards.into_values().collect();
        list.sort_by_key(watch_order);
        let root = list.first().map_or(id, |c| c.id);
        // Asosiy taytl: birinchi TV seriya (bo'lmasa — birinchisi)
        let main_id = list.iter().find(|c| c.format.as_deref() == Some("TV")).map_or(root, |c| c.id);
        // Asosiy hikoya: asosiy taytldan SEQUEL/PREQUEL bo'ylab yetib boriladiganlar (TV, film, ONA)
        let mut main: Vec<i64> = vec![main_id];
        let mut i = 0;
        while i < main.len() {
            let cur = main[i];
            for (a, b) in &chain {
                let other = if *a == cur { *b } else if *b == cur { *a } else { continue };
                let ok = list.iter().any(|c| c.id == other && matches!(c.format.as_deref(), Some("TV" | "MOVIE" | "ONA" | "TV_SHORT")));
                if ok && !main.contains(&other) {
                    main.push(other);
                }
            }
            i += 1;
        }
        let main_title = if main_id == id { start } else { self.title(main_id).await.unwrap_or(start) };
        let mut sources: Vec<Card> = sources.into_values().collect();
        sources.sort_by_key(watch_order);
        Ok(Franchise {
            id: root,
            main: main_title,
            titles: list.into_iter().map(|c| FranchiseTitle { main: main.contains(&c.id), card: c }).collect(),
            sources,
        })
    }

    /// Mashhur franshizalar (`/franchises` sahifasi): kawaii-api franshizalarni faqat qidiruv bilan beradi —
    /// eng mashhur animelarning nomi bilan qidirib, har biri tegishli franshizani oladi (2+ animeli, takrorsiz).
    /// 6 soat keshlanadi.
    pub async fn popular_franchises(&self) -> Arc<Vec<FranchiseHit>> {
        let (fresh, stale) = self.popular_franchises.get("", Duration::from_secs(6 * 3600));
        if let Some(v) = fresh {
            return v;
        }
        let Ok(top) = self.titles("kind=anime&sort=popularity&limit=30").await else {
            return stale.unwrap_or_default();
        };
        let hits = futures::future::join_all(top.data.iter().map(|t| async move {
            let q: String = t.title.chars().take(40).collect();
            self.franchises(&q).await.into_iter().find(|h| h.title.kind == "anime")
        }))
        .await;
        let mut out: Vec<FranchiseHit> = Vec::new();
        for h in hits.into_iter().flatten() {
            if h.titles >= 2 && !out.iter().any(|x| x.id == h.id) {
                out.push(h);
            }
        }
        if out.is_empty() {
            return stale.unwrap_or_default();
        }
        let v = Arc::new(out);
        self.popular_franchises.put(String::new(), v.clone());
        v
    }

    /// Franshizalar qidiruvi (sahifa uchun — 24 tagacha, faqat animelar)
    pub async fn search_franchises(&self, q: &str) -> Vec<FranchiseHit> {
        let enc: String = form_urlencoded::byte_serialize(q.trim().as_bytes()).collect();
        self.fetch::<FranchiseList>(&format!("/franchises?limit=24&q={enc}"))
            .await
            .map(|l| l.franchises.into_iter().filter(|h| h.title.kind == "anime").collect())
            .unwrap_or_default()
    }

    /// Personaj sahifasi.
    pub async fn character(&self, id: i64) -> Result<CharacterInfo, Error> {
        self.fetch::<CharacterInfo>(&format!("/characters/{id}"))
            .await
    }

    /// Odam sahifasi.
    pub async fn person(&self, id: i64) -> Result<PersonInfo, Error> {
        self.fetch::<PersonInfo>(&format!("/people/{id}")).await
    }

    /// Fandublar ro'yxati (`sort`: titles | subscribers | name | newest).
    pub async fn fandubs(
        &self,
        q: &str,
        sort: &str,
        page: u32,
        limit: u32,
    ) -> Result<List<FandubCard>, Error> {
        let enc: String = form_urlencoded::byte_serialize(q.as_bytes()).collect();
        self.fetch::<List<FandubCard>>(&format!(
            "/fandubs?sort={sort}&page={page}&limit={limit}&q={enc}"
        ))
        .await
    }

    /// Hamma janrlar (soni bilan). Xato bo'lsa — eski nusxa yoki bo'sh.
    pub async fn genres(&self) -> Arc<Vec<Genre>> {
        let (fresh, stale) = self.genres.get("", META_FRESH);
        if let Some(v) = fresh {
            return v;
        }
        match self.fetch::<List<Genre>>("/genres").await {
            Ok(l) if !l.data.is_empty() => {
                let v = Arc::new(l.data);
                self.genres.put(String::new(), v.clone());
                v
            }
            Ok(_) | Err(_) => stale.unwrap_or_default(),
        }
    }

    /// Hamma teglar (kattalar uchun teglarsiz, ~700 ta): 100 tadan parallel olinadi.
    pub async fn tags(&self) -> Arc<Vec<TagInfo>> {
        let (fresh, stale) = self.tags.get("", META_FRESH);
        if let Some(v) = fresh {
            return v;
        }
        let first = match self.fetch::<List<TagInfo>>("/tags?limit=100&page=1").await {
            Ok(l) => l,
            Err(_) => return stale.unwrap_or_default(),
        };
        let pages = first.total().div_ceil(100).min(30) as u32;
        let rest = futures::future::join_all((2..=pages).map(|p| async move {
            self.fetch::<List<TagInfo>>(&format!("/tags?limit=100&page={p}"))
                .await
        }))
        .await;
        let mut all = first.data;
        for r in rest {
            match r {
                Ok(l) => all.extend(l.data),
                // Bir bo'lagi kelmasa — to'liq bo'lmagan ro'yxatni keshlamaymiz
                Err(_) => return stale.unwrap_or_else(|| Arc::new(all)),
            }
        }
        let v = Arc::new(all);
        self.tags.put(String::new(), v.clone());
        v
    }
}
