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

/// Bitta bob (raqami bo'yicha).
pub async fn get(db: &PgPool, title_id: i64, number: f64) -> Option<Chapter> {
    let r = sqlx::query("SELECT id, number, volume, name, team, pages, body FROM chapters WHERE title_id = $1 AND number = $2")
        .bind(title_id)
        .bind(number)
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

#[cfg(test)]
mod tests {
    #[test]
    fn labels() {
        assert_eq!(super::label(110.0), "110");
        assert_eq!(super::label(110.5), "110.5");
    }
}
