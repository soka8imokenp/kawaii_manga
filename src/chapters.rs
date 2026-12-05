//! Boblar bazada (`migrations/0012_chapters.sql`): manga/manhwa — sahifa rasmlari ro'yxati, ranobe — matn.
//! O'quvchi (`views::reader`) va asar sahifasidagi "Boblar" tabi shu tuzilmalarni biladi.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

/// Sahifa rasmi: havola va o'lchami (joy oldindan ajraladi — yuklanayotganda sahifa sakramaydi).
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Page {
    pub url: String,
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
}

/// Ro'yxatdagi bob (sahifalarsiz).
#[derive(Clone)]
pub struct ChapterLite {
    pub id: i64,
    pub number: f64,
    pub volume: Option<i32>,
    pub name: Option<String>,
    pub team: Option<String>,
    pub pages: i32,
    pub created_at: DateTime<Utc>,
}

/// O'qiladigan bob: sahifalar yoki matn.
#[derive(Clone)]
pub struct Chapter {
    pub id: i64,
    pub number: f64,
    pub volume: Option<i32>,
    pub name: Option<String>,
    pub team: Option<String>,
    pub pages: Vec<Page>,
    pub body: Option<String>,
}

/// `110` yoki `110.5` (manzil va yozuvlar uchun).
pub fn label(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

/// Asarning hamma boblari, raqam bo'yicha. Baza yo'q yoki xato — bo'sh.
pub async fn list(db: &PgPool, title_id: i64) -> Vec<ChapterLite> {
    if title_id == crate::local_ranobe::VIVARIUM_ID {
        return crate::local_ranobe::chapters_list();
    }
    let rows = sqlx::query(
        "SELECT id, number, volume, name, team, jsonb_array_length(pages) AS pages, created_at
         FROM chapters WHERE title_id = $1 ORDER BY number",
    )
    .bind(title_id)
    .fetch_all(db)
    .await;
    match rows {
        Ok(rows) => rows
            .iter()
            .map(|r| ChapterLite {
                id: r.get("id"),
                number: r.get("number"),
                volume: r.get("volume"),
                name: r.get("name"),
                team: r.get("team"),
                pages: r.get("pages"),
                created_at: r.get("created_at"),
            })
            .collect(),
        Err(e) => {
            tracing::error!("boblar ro'yxati: {e}");
            Vec::new()
        }
    }
}

/// Bitta bob (raqami va jamoasi bo'yicha; jamoa berilmasa yoki topilmasa — eng birinchi qo'shilgani).
pub async fn get(db: &PgPool, title_id: i64, number: f64, team: Option<&str>) -> Option<Chapter> {
    if title_id == crate::local_ranobe::VIVARIUM_ID {
        return crate::local_ranobe::chapter_get(number);
    }
    let r = sqlx::query(
        "SELECT id, number, volume, name, team, pages, body FROM chapters WHERE title_id = $1 AND number = $2
         ORDER BY (team IS NOT DISTINCT FROM $3) DESC, id LIMIT 1",
    )
        .bind(title_id)
        .bind(number)
        .bind(team)
        .fetch_optional(db)
        .await
        .map_err(|e| tracing::error!("bob: {e}"))
        .ok()??;
    let pages: serde_json::Value = r.get("pages");
    Some(Chapter {
        id: r.get("id"),
        number: r.get("number"),
        volume: r.get("volume"),
        name: r.get("name"),
        team: r.get("team"),
        pages: serde_json::from_value(pages).unwrap_or_default(),
        body: r.get("body"),
    })
}

/// Shikoyat sabablari: (kalit, yozuv).
pub const REPORT_REASONS: [(&str, &str); 5] = [
    ("duplicate", "Bob takrorlangan"),
    ("pages_repeat", "Sahifalar takrorlangan"),
    ("missing_images", "Bobda rasmlar yoʻq"),
    ("untranslated", "Tarjima qilinmagan matn bor"),
    ("wrong_order", "Sahifalar tartibi notoʻgʻri"),
];

/// Bob oxiridagi holat: rahmatlar soni, tarjima bahosi (o'rtacha, nechta), foydalanuvchiniki va eslatmalari.
#[derive(Serialize, Default)]
pub struct Extras {
    pub thanks: i64,
    pub thanked: bool,
    pub rating: f64,
    pub votes: i64,
    pub mine: Option<i16>,
    pub notes: Vec<Note>,
}

#[derive(Serialize)]
pub struct Note {
    pub id: i64,
    pub page: i32,
    pub body: String,
}

pub async fn extras(db: &PgPool, chapter: i64, account: Option<uuid::Uuid>) -> Result<Extras, sqlx::Error> {
    let r = sqlx::query(
        "SELECT (SELECT count(*) FROM chapter_thanks WHERE chapter_id = $1) AS thanks,
                EXISTS (SELECT 1 FROM chapter_thanks WHERE chapter_id = $1 AND account_id = $2) AS thanked,
                (SELECT coalesce(avg(score), 0)::float8 FROM chapter_ratings WHERE chapter_id = $1) AS rating,
                (SELECT count(*) FROM chapter_ratings WHERE chapter_id = $1) AS votes,
                (SELECT score FROM chapter_ratings WHERE chapter_id = $1 AND account_id = $2) AS mine",
    )
    .bind(chapter)
    .bind(account)
    .fetch_one(db)
    .await?;
    let notes = match account {
        Some(a) => sqlx::query("SELECT id, page, body FROM chapter_notes WHERE chapter_id = $1 AND account_id = $2 ORDER BY page, id")
            .bind(chapter)
            .bind(a)
            .fetch_all(db)
            .await?
            .iter()
            .map(|r| Note { id: r.get("id"), page: r.get("page"), body: r.get("body") })
            .collect(),
        None => Vec::new(),
    };
    Ok(Extras { thanks: r.get("thanks"), thanked: r.get("thanked"), rating: r.get("rating"), votes: r.get("votes"), mine: r.get("mine"), notes })
}

pub async fn set_thanks(db: &PgPool, account: uuid::Uuid, chapter: i64, on: bool) -> Result<(), sqlx::Error> {
    let q = if on {
        "INSERT INTO chapter_thanks (account_id, chapter_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM chapter_thanks WHERE account_id = $1 AND chapter_id = $2"
    };
    sqlx::query(q).bind(account).bind(chapter).execute(db).await.map(|_| ())
}

pub async fn rate(db: &PgPool, account: uuid::Uuid, chapter: i64, score: i16) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO chapter_ratings (account_id, chapter_id, score) VALUES ($1, $2, $3)
         ON CONFLICT (account_id, chapter_id) DO UPDATE SET score = EXCLUDED.score, updated_at = now()",
    )
    .bind(account)
    .bind(chapter)
    .bind(score)
    .execute(db)
    .await
    .map(|_| ())
}

/// Eslatmalarni almashtiradi (oynadagi ro'yxat — butunligicha saqlanadi), 20 tagacha.
pub async fn save_notes(db: &PgPool, account: uuid::Uuid, chapter: i64, notes: &[(i32, String)]) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM chapter_notes WHERE account_id = $1 AND chapter_id = $2").bind(account).bind(chapter).execute(&mut *tx).await?;
    for (page, body) in notes.iter().take(20) {
        sqlx::query("INSERT INTO chapter_notes (account_id, chapter_id, page, body) VALUES ($1, $2, $3, $4)")
            .bind(account)
            .bind(chapter)
            .bind(page)
            .bind(body)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

pub async fn report(db: &PgPool, account: uuid::Uuid, chapter: i64, reason: &str, body: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO chapter_reports (account_id, chapter_id, reason, body) VALUES ($1, $2, $3, $4)")
        .bind(account)
        .bind(chapter)
        .bind(reason)
        .bind(body)
        .execute(db)
        .await
        .map(|_| ())
}

/// Bob bormi (yozishdan oldin) — asar id'si bilan.
pub async fn exists(db: &PgPool, chapter: i64) -> Option<i64> {
    sqlx::query_scalar("SELECT title_id FROM chapters WHERE id = $1").bind(chapter).fetch_optional(db).await.ok().flatten()
}

// ── Namuna boblar (baza ulanmagan joyda — masalan Vercel'dagi sinov nusxasi) ─────────────────────────────────
// O'quvchini ko'rib chiqish uchun: uchta asar — manhwa (lenta), manga (gorizontal) va ranobe (matn). Sahifalar —
// asarning kawaii-api'dagi posterlari va tom muqovalari, ranobe matni — asl asardan emas, sinov uchun yozilgan.

/// (asar, jamoa, boblar soni)
const DEMO: [(i64, &str, u32); 3] = [(2647, "Kawaii Scans", 5), (1623, "Mugiwara UZ", 5), (1369, "Ranobe UZ", 3)];
const DEMO_NAMES: [&str; 5] = ["Eng zaif ovchi", "Ikkinchi imkoniyat", "Tizim", "Qorongʻu zindon", "Yangi kuch"];
const DEMO_TEXT: [&str; 5] = [
    "Bu sinov matni — oʻquvchi qanday koʻrinishini tekshirish uchun yozilgan, asl asardan olinmagan.",
    "Ertalab shahar ustida yengil tuman bor edi. Koʻcha chiroqlari hali oʻchmagan, birinchi avtobus bekatdan sekin jildi.",
    "U daftarini ochdi va kechagi yozuvlarni qayta oʻqidi. Har bir satr endi boshqacha maʼno berayotgandek tuyuldi.",
    "— Bugun hammasi oʻzgaradi, — dedi u oʻziga-oʻzi va derazadan tashqariga qaradi.",
    "Shrift oʻlchami, qator oraligʻi, matn kengligi va fonni sozlamalardan oʻzgartirib koʻring: oʻqish qulayligi shundan boshlanadi.",
];

fn demo_of(title_id: i64) -> Option<(&'static str, u32)> {
    DEMO.iter().find(|d| d.0 == title_id).map(|d| (d.1, d.2))
}

/// Namuna boblar ro'yxati (asar namunalarda bo'lmasa — bo'sh).
pub fn demo_list(title_id: i64) -> Vec<ChapterLite> {
    if title_id == crate::local_ranobe::VIVARIUM_ID {
        return crate::local_ranobe::chapters_list();
    }
    let Some((team, n)) = demo_of(title_id) else { return Vec::new() };
    (1..=n)
        .map(|i| ChapterLite {
            id: -(title_id * 100 + i64::from(i)),
            number: f64::from(i),
            volume: Some(if i < 4 { 1 } else { 2 }),
            name: Some(DEMO_NAMES[(i - 1) as usize].to_string()),
            team: Some(team.to_string()),
            pages: 8,
            created_at: Utc::now() - chrono::Duration::days(i64::from(n - i) + 1),
        })
        .collect()
}

/// Namuna bob: sahifalar — asar rasmlari (har bobda boshqa tartibda), ranobe — sinov matni.
pub async fn demo_get(title_id: i64, number: f64) -> Option<Chapter> {
    if title_id == crate::local_ranobe::VIVARIUM_ID {
        return crate::local_ranobe::chapter_get(number);
    }
    let c = demo_list(title_id).into_iter().find(|c| c.number == number)?;
    let text = title_id == 1369;
    let pages: Vec<Page> = if text {
        Vec::new()
    } else {
        let imgs = crate::api::get().images(title_id).await;
        let all: Vec<Page> = imgs
            .data
            .iter()
            .filter(|x| x.kind == "poster" || x.kind == "volume_cover")
            .filter_map(|x| x.max.as_ref().or(x.small.as_ref()))
            .map(|v| Page { url: v.url.clone(), w: v.width, h: v.height })
            .collect();
        if all.is_empty() {
            return None;
        }
        let start = number as usize;
        (0..8).map(|k| all[(start + k) % all.len()].clone()).collect()
    };
    let body = text.then(|| DEMO_TEXT.iter().cycle().take(20).map(|p| format!("<p>{p}</p>")).collect::<String>());
    Some(Chapter { id: c.id, number: c.number, volume: c.volume, name: c.name, team: c.team, pages, body })
}

#[cfg(test)]
mod tests {
    #[test]
    fn labels() {
        assert_eq!(super::label(110.0), "110");
        assert_eq!(super::label(110.5), "110.5");
    }
}
