//! Anime ro'yxatlari va profil ma'lumoti (saytning o'z bazasi): holatlar (ko'ryapman, rejada…), sevimlilar, tomosha
//! jarayoni (`watch_history`), foydalanuvchining izoh/sharh soni va faolligi.
//! "Saqlash" (`saved_titles`) = "Rejada": `set_status` ikkalasini bir xil tutadi.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::api::Card;

/// (holat, nomi) — ro'yxatlar tartibi shu
pub const STATUSES: [(&str, &str); 6] = [
    ("watching", "Oʻqiyapman"),
    ("planned", "Rejada"),
    ("completed", "Oʻqilgan"),
    ("rewatching", "Qayta oʻqiyapman"),
    ("on_hold", "Kechiktirilgan"),
    ("dropped", "Tashlab qoʻyilgan"),
];

pub fn status_name(s: &str) -> &'static str {
    STATUSES.iter().find(|x| x.0 == s).map_or("", |x| x.1)
}

/// Ro'yxatdagi bitta anime
pub struct Entry {
    pub title_id: i64,
    /// Ro'yxatda yo'q, faqat sevimli bo'lsa — `None`
    pub status: Option<String>,
    pub rewatches: i32,
    pub fav: bool,
    pub info: Value,
    pub added_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Oxirigacha o'qilgan boblar soni
    pub done: i64,
    pub watched_at: Option<DateTime<Utc>>,
    /// Oxirgi o'qilgan bob nomi ("12-bob")
    pub last_ep: Option<String>,
}

impl Entry {
    pub fn s(&self, k: &str) -> &str {
        self.info.get(k).and_then(Value::as_str).unwrap_or("")
    }

    pub fn n(&self, k: &str) -> Option<i64> {
        self.info.get(k).and_then(Value::as_i64)
    }
}

/// Ro'yxatda ko'rsatish uchun nusxa (kawaii-api kartasidan)
pub fn snapshot(c: &Card) -> Value {
    json!({
        "title": c.title,
        "poster": c.poster.as_ref().and_then(|p| p.small()).map(|v| v.url.clone()),
        "format": c.format,
        // Manga uchun jami — boblar (anime qolgan ma'lumotlarda — epizodlar)
        "episodes": c.chapters.or(c.episodes),
        "year": c.year,
        "score": c.score,
        "genres": c.genres.iter().map(|g| json!({ "id": g.id, "name": g.name })).collect::<Vec<_>>(),
    })
}

/// Holatni o'rnatadi (`None` — ro'yxatdan olib tashlaydi). "Rejada" — saqlanganlarga ham.
pub async fn set_status(db: &PgPool, account: Uuid, title: i64, status: Option<&str>, info: Option<Value>) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    match status {
        Some(st) => {
            sqlx::query(
                "INSERT INTO anime_lists (account_id, title_id, status, info) VALUES ($1, $2, $3, COALESCE($4, '{}'::jsonb))
                 ON CONFLICT (account_id, title_id) DO UPDATE SET status = EXCLUDED.status, updated_at = now(),
                     info = CASE WHEN $4 IS NULL THEN anime_lists.info ELSE EXCLUDED.info END,
                     rewatches = anime_lists.rewatches + CASE WHEN EXCLUDED.status = 'rewatching' AND anime_lists.status <> 'rewatching' THEN 1 ELSE 0 END",
            )
            .bind(account)
            .bind(title)
            .bind(st)
            .bind(info)
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM anime_lists WHERE account_id = $1 AND title_id = $2").bind(account).bind(title).execute(&mut *tx).await?;
        }
    }
    let saved = if status == Some("planned") {
        "INSERT INTO saved_titles (account_id, title_id) VALUES ($1, $2) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM saved_titles WHERE account_id = $1 AND title_id = $2"
    };
    sqlx::query(saved).bind(account).bind(title).execute(&mut *tx).await?;
    tx.commit().await
}

/// "Saqlash" tugmasi: yoqilsa — ro'yxatda yo'q bo'lsa "Rejada", o'chirilsa — "Rejada" dan olinadi
pub async fn sync_saved(db: &PgPool, account: Uuid, title: i64, on: bool) -> sqlx::Result<()> {
    let q = if on {
        "INSERT INTO anime_lists (account_id, title_id, status) VALUES ($1, $2, 'planned') ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM anime_lists WHERE account_id = $1 AND title_id = $2 AND status = 'planned'"
    };
    sqlx::query(q).bind(account).bind(title).execute(db).await?;
    Ok(())
}

/// Shu animelardagi holatlar (anime sahifasidagi tugma uchun)
pub async fn statuses(db: &PgPool, account: Uuid, titles: &[i64]) -> Vec<(i64, String)> {
    if titles.is_empty() {
        return Vec::new();
    }
    sqlx::query_as("SELECT title_id, status FROM anime_lists WHERE account_id = $1 AND title_id = ANY($2)")
        .bind(account)
        .bind(titles.to_vec())
        .fetch_all(db)
        .await
        .unwrap_or_default()
}

/// Ro'yxatlardagi va sevimli hamma animelar (yangi o'zgargani birinchi)
pub async fn entries(db: &PgPool, account: Uuid) -> Vec<Entry> {
    let rows = sqlx::query(
        "WITH t AS (
             SELECT title_id, status, rewatches, info, added_at, updated_at FROM anime_lists WHERE account_id = $1
             UNION ALL
             SELECT f.ref_id, NULL, 0, '{}'::jsonb, f.created_at, f.created_at FROM favorites f
             WHERE f.account_id = $1 AND f.kind = 'title'
               AND NOT EXISTS (SELECT 1 FROM anime_lists l WHERE l.account_id = $1 AND l.title_id = f.ref_id)
         ), w AS (
             SELECT title_id,
                    count(*) FILTER (WHERE duration > 0 AND position >= duration * 0.85) AS done,
                    max(updated_at) AS watched_at,
                    (array_agg(info->>'title' ORDER BY updated_at DESC))[1] AS last_ep
             FROM watch_history WHERE account_id = $1 GROUP BY title_id
         )
         SELECT t.*, COALESCE(w.done, 0) AS done, w.watched_at, w.last_ep,
                EXISTS (SELECT 1 FROM favorites f WHERE f.account_id = $1 AND f.kind = 'title' AND f.ref_id = t.title_id) AS fav
         FROM t LEFT JOIN w USING (title_id)
         ORDER BY t.updated_at DESC
         LIMIT 2000",
    )
    .bind(account)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.iter()
        .map(|r| Entry {
            title_id: r.get("title_id"),
            status: r.get("status"),
            rewatches: r.get("rewatches"),
            fav: r.get("fav"),
            info: r.get("info"),
            added_at: r.get("added_at"),
            updated_at: r.get("updated_at"),
            done: r.get("done"),
            watched_at: r.get("watched_at"),
            last_ep: r.get("last_ep"),
        })
        .collect()
}

/// Nusxasi yo'q yozuvlar (eski saqlanganlar, sevimlilar) — kawaii-api'dan to'ldiriladi va saqlanadi
pub async fn fill_missing(db: &PgPool, account: Uuid, list: &mut [Entry]) {
    let api = crate::api::get();
    let missing: Vec<usize> = list.iter().enumerate().filter(|(_, e)| e.s("title").is_empty()).map(|(i, _)| i).take(60).collect();
    let got = futures::future::join_all(missing.iter().map(|&i| api.title(list[i].title_id))).await;
    for (i, t) in missing.into_iter().zip(got) {
        let Ok(t) = t else { continue };
        let info = snapshot(&t.card());
        if list[i].status.is_some() {
            let _ = sqlx::query("UPDATE anime_lists SET info = $3 WHERE account_id = $1 AND title_id = $2")
                .bind(account)
                .bind(list[i].title_id)
                .bind(&info)
                .execute(db)
                .await;
        }
        list[i].info = info;
    }
}

/// Profil boshidagi raqamlar
#[derive(Default)]
pub struct Counts {
    pub listed: i64,
    pub completed: i64,
    pub episodes: i64,
    pub minutes: i64,
    pub comments: i64,
}

pub async fn counts(db: &PgPool, account: Uuid) -> Counts {
    let r = sqlx::query(
        "SELECT
             (SELECT count(*) FROM anime_lists WHERE account_id = $1) AS listed,
             (SELECT count(*) FROM anime_lists WHERE account_id = $1 AND status = 'completed') AS completed,
             (SELECT count(*) FROM watch_history WHERE account_id = $1 AND duration > 0 AND position >= duration * 0.85) AS episodes,
             (SELECT COALESCE(sum(LEAST(position, duration)), 0)::bigint FROM watch_history WHERE account_id = $1) AS minutes,
             (SELECT count(*) FROM comments WHERE account_id = $1 AND deleted_at IS NULL) AS comments",
    )
    .bind(account)
    .fetch_one(db)
    .await;
    match r {
        Ok(r) => Counts {
            listed: r.get("listed"),
            completed: r.get("completed"),
            episodes: r.get("episodes"),
            minutes: r.get("minutes"),
            comments: r.get("comments"),
        },
        Err(_) => Counts::default(),
    }
}

/// Faollik grafigi: so'nggi `DAYS` kun, har kuni (o'qilgan sahifalar, oxirigacha o'qilgan boblar) — eskisidan yangisiga
pub const DAYS: usize = 90;

pub async fn activity(db: &PgPool, account: Uuid) -> Vec<(i64, i64)> {
    let rows: Vec<(i32, i64, i64)> = sqlx::query_as(
        "SELECT (current_date - updated_at::date)::int AS ago, sum(LEAST(position, duration))::bigint,
                count(*) FILTER (WHERE duration > 0 AND position >= duration * 0.85)
         FROM watch_history WHERE account_id = $1 AND updated_at > now() - interval '90 days' GROUP BY 1",
    )
    .bind(account)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let mut days = vec![(0i64, 0i64); DAYS];
    for (ago, m, e) in rows {
        if (0..DAYS as i32).contains(&ago) {
            days[DAYS - 1 - ago as usize] = (m, e);
        }
    }
    days
}

/// Foydalanuvchining izohi (qayerga yozilgani bilan)
pub struct MyComment {
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub likes: i32,
    pub title_id: Option<i64>,
    pub news_id: Option<String>,
    pub studio_id: Option<i64>,
}

pub async fn my_comments(db: &PgPool, account: Uuid, limit: i64) -> Vec<MyComment> {
    sqlx::query(
        "SELECT body, created_at, likes_count, title_id, news_id, studio_id FROM comments
         WHERE account_id = $1 AND deleted_at IS NULL ORDER BY id DESC LIMIT $2",
    )
    .bind(account)
    .bind(limit)
    .fetch_all(db)
    .await
    .map(|rows| {
        rows.iter()
            .map(|r| MyComment {
                body: r.get("body"),
                created_at: r.get("created_at"),
                likes: r.get("likes_count"),
                title_id: r.get("title_id"),
                news_id: r.get("news_id"),
                studio_id: r.get("studio_id"),
            })
            .collect()
    })
    .unwrap_or_default()
}

/// Ochiq profil: foydalanuvchi nomi bo'yicha akkaunt (saytda biror marta yozgan/kirgan bo'lsa)
pub async fn account_by_username(db: &PgPool, username: &str) -> Option<Uuid> {
    sqlx::query_scalar("SELECT id FROM accounts WHERE lower(username) = lower($1) LIMIT 1").bind(username).fetch_optional(db).await.ok().flatten()
}

/// Haqiqiy bazada (lokal): `KAWAII_MANGA_TEST_DB=postgres://… cargo test lists -- --ignored`
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn statuses_sync_with_saved() {
        let url = std::env::var("KAWAII_MANGA_TEST_DB").expect("KAWAII_MANGA_TEST_DB");
        let db = sqlx::PgPool::connect(&url).await.unwrap();
        let a = Uuid::from_u128(0xabc0_1100);
        sqlx::query("INSERT INTO accounts (id, username, name) VALUES ($1, 'lists1', 'lists1') ON CONFLICT DO NOTHING").bind(a).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM anime_lists WHERE account_id = $1").bind(a).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM saved_titles WHERE account_id = $1").bind(a).execute(&db).await.unwrap();
        let t = 900_000_111;
        set_status(&db, a, t, Some("planned"), Some(json!({"title": "X"}))).await.unwrap();
        let saved: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM saved_titles WHERE account_id = $1 AND title_id = $2)").bind(a).bind(t).fetch_one(&db).await.unwrap();
        assert!(saved);
        set_status(&db, a, t, Some("rewatching"), None).await.unwrap();
        let e = entries(&db, a).await;
        assert_eq!(e[0].status.as_deref(), Some("rewatching"));
        assert_eq!(e[0].rewatches, 1);
        assert_eq!(e[0].s("title"), "X");
        sync_saved(&db, a, t + 1, true).await.unwrap();
        assert_eq!(statuses(&db, a, &[t, t + 1]).await.len(), 2);
        set_status(&db, a, t, None, None).await.unwrap();
        assert_eq!(counts(&db, a).await.listed, 1);
        sqlx::query("DELETE FROM anime_lists WHERE account_id = $1").bind(a).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM saved_titles WHERE account_id = $1").bind(a).execute(&db).await.unwrap();
    }
}
