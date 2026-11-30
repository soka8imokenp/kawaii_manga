//! Foydalanuvchi faoliyati bazada (`db.rs`): saqlanganlar, sevimlilar, izohlar, sharhlar (baho), fandub
//! qo'ng'iroqchasi, bildirishnomalar, mashhurlik. Shablonlar faqat shu tuzilmalarni biladi.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Bir sahifada nechta izoh/sharh (qolgani "Ko'proq" bilan).
pub const PAGE: i64 = 8;

#[derive(Clone, Serialize)]
pub struct Author {
    pub id: Uuid,
    pub username: String,
    pub name: String,
    pub avatar: Option<String>,
    pub level: i32,
    /// Kawaii ID ramkasi va keng ramkami
    pub frame: Option<String>,
    pub frame_wide: bool,
}

impl Author {
    pub fn display(&self) -> &str {
        if self.name.trim().is_empty() { &self.username } else { &self.name }
    }
}

pub struct Comment {
    pub id: i64,
    pub author: Author,
    pub body: String,
    pub spoiler: bool,
    pub likes: i32,
    pub replies: i32,
    pub created_at: DateTime<Utc>,
    pub deleted: bool,
    /// Javob bo'lsa — qaysi izohga (bir daraja: javobga javob ham shu izoh ostida)
    pub parent: Option<i64>,
}

pub struct Review {
    pub id: i64,
    pub author: Author,
    pub score: i16,
    pub body: String,
    pub spoiler: bool,
    pub likes: i32,
    pub created_at: DateTime<Utc>,
}

/// Kawaii reytingi: sharh ballari o'rtachasi (1–10) va taqsimot.
#[derive(Default)]
pub struct Rating {
    pub score: f32,
    pub votes: u32,
    /// 10 dan 1 gacha har bir ball nechta
    pub dist: [u32; 10],
}

pub(crate) fn author(r: &sqlx::postgres::PgRow) -> Author {
    Author {
        id: r.get("account_id"),
        username: r.get("username"),
        name: r.get("name"),
        avatar: r.get("avatar"),
        level: r.get("level"),
        frame: r.get("frame"),
        frame_wide: r.get("frame_wide"),
    }
}

const COMMENT_COLS: &str = "c.id, c.parent_id, c.body, c.spoiler, c.likes_count, c.replies_count, c.created_at, c.deleted_at IS NOT NULL AS deleted,
    a.id AS account_id, a.username, a.name, a.avatar, a.level, a.frame, a.frame_wide";

fn comment(r: &sqlx::postgres::PgRow) -> Comment {
    let deleted: bool = r.get("deleted");
    Comment {
        id: r.get("id"),
        author: author(r),
        body: if deleted { String::new() } else { r.get("body") },
        spoiler: r.get("spoiler"),
        likes: r.get("likes_count"),
        replies: r.get("replies_count"),
        created_at: r.get("created_at"),
        deleted,
        parent: r.get("parent_id"),
    }
}

// ── Izohlar ─────────────────────────────────────────────────────────────────

/// Animening (yoki epizodining) yuqori darajadagi izohlari soni.
/// Izohlar soni: `episode` — epizod sahifasidagi izohlar, `None` — anime sahifasidagilar (epizodnikilar kirmaydi).
pub async fn comments_total(db: &PgPool, title: i64, episode: Option<i64>) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM comments WHERE title_id = $1 AND episode_id IS NOT DISTINCT FROM $2 AND parent_id IS NULL AND deleted_at IS NULL",
    )
        .bind(title)
        .bind(episode)
        .fetch_one(db)
        .await
        .unwrap_or(0)
}

pub async fn comments(db: &PgPool, title: i64, episode: Option<i64>, page: i64) -> Vec<Comment> {
    sqlx::query(&format!(
        "SELECT {COMMENT_COLS} FROM comments c JOIN accounts a ON a.id = c.account_id
         WHERE c.title_id = $1 AND c.episode_id IS NOT DISTINCT FROM $4 AND c.parent_id IS NULL
           AND (c.deleted_at IS NULL OR c.replies_count > 0)
         ORDER BY c.id DESC LIMIT $2 OFFSET $3"
    ))
    .bind(title)
    .bind(PAGE)
    .bind((page.max(1) - 1) * PAGE)
    .bind(episode)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(comment).collect())
    .unwrap_or_default()
}

/// Bir sahifada nechta javob (qolgani "Yana javoblar" bilan).
pub const REPLIES_PAGE: i64 = 20;

/// Izohga javoblar (eskisidan yangisiga), sahifalab → (javoblar, yana bormi).
pub async fn replies(db: &PgPool, parent: i64, page: i64) -> (Vec<Comment>, bool) {
    let mut list: Vec<Comment> = sqlx::query(&format!(
        "SELECT {COMMENT_COLS} FROM comments c JOIN accounts a ON a.id = c.account_id
         WHERE c.parent_id = $1 AND c.deleted_at IS NULL ORDER BY c.id LIMIT $2 OFFSET $3"
    ))
    .bind(parent)
    .bind(REPLIES_PAGE + 1)
    .bind((page.max(1) - 1) * REPLIES_PAGE)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(comment).collect())
    .unwrap_or_default();
    let more = list.len() as i64 > REPLIES_PAGE;
    list.truncate(REPLIES_PAGE as usize);
    (list, more)
}

pub async fn comment_by_id(db: &PgPool, id: i64) -> Option<Comment> {
    sqlx::query(&format!("SELECT {COMMENT_COLS} FROM comments c JOIN accounts a ON a.id = c.account_id WHERE c.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| comment(&r))
}

pub enum WriteError {
    /// Javob berilayotgan izoh yo'q yoki boshqa animeniki
    BadParent,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for WriteError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// Izoh qayerga yoziladi: anime (epizodi bilan), yangilik (`data::News.id`) yoki studiya
#[derive(Clone, Copy)]
pub enum Subject<'a> {
    Title(i64, Option<i64>),
    News(&'a str),
    Studio(i64),
}

/// Yangi izoh (yoki javob — bir daraja: javobga javob ham shu izoh ostiga). Javob muallifiga bildirishnoma.
pub async fn add_comment(
    db: &PgPool,
    account: Uuid,
    title: i64,
    episode: Option<i64>,
    parent: Option<i64>,
    body: &str,
    spoiler: bool,
) -> Result<i64, WriteError> {
    add_to(db, account, Subject::Title(title, episode), parent, body, spoiler).await
}

pub async fn add_to(db: &PgPool, account: Uuid, at: Subject<'_>, parent: Option<i64>, body: &str, spoiler: bool) -> Result<i64, WriteError> {
    let (title, episode, news, studio) = match at {
        Subject::Title(t, e) => (Some(t), e, None, None),
        Subject::News(n) => (None, None, Some(n), None),
        Subject::Studio(s) => (None, None, None, Some(s)),
    };
    let mut tx = db.begin().await?;
    let parent = match parent {
        Some(p) => {
            let row: Option<(Option<i64>, Option<String>, Option<i64>, Option<i64>, Uuid)> =
                sqlx::query_as("SELECT title_id, news_id, studio_id, parent_id, account_id FROM comments WHERE id = $1 AND deleted_at IS NULL")
                    .bind(p)
                    .fetch_optional(&mut *tx)
                    .await?;
            let Some((t, n, st, pp, owner)) = row else { return Err(WriteError::BadParent) };
            // Javob — faqat shu anime/yangilik/studiya izohiga
            if t != title || n.as_deref() != news || st != studio {
                return Err(WriteError::BadParent);
            }
            Some((pp.unwrap_or(p), owner))
        }
        None => None,
    };
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO comments (title_id, news_id, studio_id, account_id, parent_id, body, spoiler, episode_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(title)
    .bind(news)
    .bind(studio)
    .bind(account)
    .bind(parent.map(|p| p.0))
    .bind(body)
    .bind(spoiler)
    // Javob — izohning o'zida (epizodi asosiy izohdan ma'lum)
    .bind(if parent.is_some() { None } else { episode })
    .fetch_one(&mut *tx)
    .await?;
    if let Some((root, owner)) = parent {
        sqlx::query("UPDATE comments SET replies_count = replies_count + 1 WHERE id = $1")
            .bind(root)
            .execute(&mut *tx)
            .await?;
        if owner != account {
            let mut data = serde_json::json!({ "comment_id": id, "parent_id": root, "excerpt": excerpt(body, 120) });
            match at {
                Subject::Title(t, _) => data["title_id"] = t.into(),
                Subject::News(n) => data["news_id"] = n.into(),
                Subject::Studio(st) => data["studio_id"] = st.into(),
            }
            notify(&mut *tx, owner, "comment_reply", &id.to_string(), data).await?;
        }
    }
    tx.commit().await?;
    Ok(id)
}

/// Yangilik yoki studiya izohlari: ustun va qiymat (anime izohlari — `comments`, epizod bilan)
fn subject_filter(at: Subject<'_>) -> (&'static str, Option<&str>, Option<i64>) {
    match at {
        Subject::News(n) => ("c.news_id = $1", Some(n), None),
        Subject::Studio(s) => ("c.studio_id = $1", None, Some(s)),
        Subject::Title(t, _) => ("c.title_id = $1", None, Some(t)),
    }
}

/// Asosiy izohlar soni
pub async fn comments_total_of(db: &PgPool, at: Subject<'_>) -> i64 {
    let (cond, text, id) = subject_filter(at);
    let sql = format!("SELECT count(*) FROM comments c WHERE {cond} AND c.parent_id IS NULL AND c.deleted_at IS NULL");
    let q = sqlx::query_scalar(&sql);
    let q = match (text, id) {
        (Some(t), _) => q.bind(t.to_string()),
        (None, i) => q.bind(i.unwrap_or(0)),
    };
    q.fetch_one(db).await.unwrap_or(0)
}

/// Izohlar: `top` — eng ko'p yoqtirilganlari birinchi, aks holda yangisi birinchi
pub async fn comments_of(db: &PgPool, at: Subject<'_>, page: i64, top: bool) -> Vec<Comment> {
    let (cond, text, id) = subject_filter(at);
    let order = if top { "c.likes_count DESC, c.replies_count DESC, c.id DESC" } else { "c.id DESC" };
    let sql = format!(
        "SELECT {COMMENT_COLS} FROM comments c JOIN accounts a ON a.id = c.account_id
         WHERE {cond} AND c.parent_id IS NULL AND (c.deleted_at IS NULL OR c.replies_count > 0)
         ORDER BY {order} LIMIT $2 OFFSET $3"
    );
    let q = sqlx::query(&sql);
    let q = match (text, id) {
        (Some(t), _) => q.bind(t.to_string()),
        (None, i) => q.bind(i.unwrap_or(0)),
    };
    q.bind(PAGE).bind((page.max(1) - 1) * PAGE).fetch_all(db).await.map(|rows| rows.iter().map(comment).collect()).unwrap_or_default()
}

/// O'z izohini o'chirish (javoblari bo'lsa "o'chirilgan" bo'lib qoladi).
pub async fn delete_comment(db: &PgPool, account: Uuid, id: i64) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let row: Option<Option<i64>> =
        sqlx::query_scalar("UPDATE comments SET deleted_at = now() WHERE id = $1 AND account_id = $2 AND deleted_at IS NULL RETURNING parent_id")
            .bind(id)
            .bind(account)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(parent) = row else { return Ok(false) };
    if let Some(p) = parent {
        sqlx::query("UPDATE comments SET replies_count = greatest(replies_count - 1, 0) WHERE id = $1")
            .bind(p)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Yoqtirish / qaytarish → (yoqtirilganmi, jami).
pub async fn like_comment(db: &PgPool, account: Uuid, id: i64, on: bool) -> sqlx::Result<(bool, i32)> {
    like(db, "comments", "comment_likes", "comment_id", account, id, on).await
}

pub async fn like_review(db: &PgPool, account: Uuid, id: i64, on: bool) -> sqlx::Result<(bool, i32)> {
    like(db, "reviews", "review_likes", "review_id", account, id, on).await
}

pub(crate) async fn like(db: &PgPool, table: &str, likes: &str, col: &str, account: Uuid, id: i64, on: bool) -> sqlx::Result<(bool, i32)> {
    let mut tx = db.begin().await?;
    let sql = if on {
        format!("INSERT INTO {likes} ({col}, account_id) SELECT $1, $2 WHERE EXISTS (SELECT 1 FROM {table} WHERE id = $1) ON CONFLICT DO NOTHING")
    } else {
        format!("DELETE FROM {likes} WHERE {col} = $1 AND account_id = $2")
    };
    let changed = sqlx::query(&sql)
    .bind(id)
    .bind(account)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let d = if on { 1 } else { -1 };
    let n: i32 = sqlx::query_scalar(&format!(
        "UPDATE {table} SET likes_count = greatest(likes_count + $2, 0) WHERE id = $1 RETURNING likes_count"
    ))
    .bind(id)
    .bind(if changed > 0 { d } else { 0 })
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or(0);
    tx.commit().await?;
    Ok((on, n))
}

// ── Sharhlar va reyting ──────────────────────────────────────────────────────

const REVIEW_COLS: &str = "r.id, r.score, r.body, r.spoiler, r.likes_count, r.created_at,
    a.id AS account_id, a.username, a.name, a.avatar, a.level, a.frame, a.frame_wide";

fn review(r: &sqlx::postgres::PgRow) -> Review {
    Review {
        id: r.get("id"),
        author: author(r),
        score: r.get("score"),
        body: r.get("body"),
        spoiler: r.get("spoiler"),
        likes: r.get("likes_count"),
        created_at: r.get("created_at"),
    }
}

pub async fn reviews_total(db: &PgPool, title: i64) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM reviews WHERE title_id = $1")
        .bind(title)
        .fetch_one(db)
        .await
        .unwrap_or(0)
}

pub async fn reviews(db: &PgPool, title: i64, page: i64) -> Vec<Review> {
    sqlx::query(&format!(
        "SELECT {REVIEW_COLS} FROM reviews r JOIN accounts a ON a.id = r.account_id
         WHERE r.title_id = $1 ORDER BY r.likes_count DESC, r.id DESC LIMIT $2 OFFSET $3"
    ))
    .bind(title)
    .bind(PAGE)
    .bind((page.max(1) - 1) * PAGE)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(review).collect())
    .unwrap_or_default()
}

pub async fn review_by_id(db: &PgPool, id: i64) -> Option<Review> {
    sqlx::query(&format!("SELECT {REVIEW_COLS} FROM reviews r JOIN accounts a ON a.id = r.account_id WHERE r.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| review(&r))
}

/// So'nggi sharhlar (bosh sahifa): (sharh, title_id).
pub async fn recent_reviews(db: &PgPool, limit: i64) -> Vec<(Review, i64)> {
    sqlx::query(&format!(
        "SELECT {REVIEW_COLS}, r.title_id FROM reviews r JOIN accounts a ON a.id = r.account_id
         WHERE length(r.body) >= 20 ORDER BY r.id DESC LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(|r| (review(r), r.get("title_id"))).collect())
    .unwrap_or_default()
}

/// Sharh yozish yoki yangilash (har kim har animega bitta).
pub async fn upsert_review(db: &PgPool, account: Uuid, title: i64, score: i16, body: &str, spoiler: bool) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO reviews (title_id, account_id, score, body, spoiler) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (title_id, account_id) DO UPDATE SET score = EXCLUDED.score, body = EXCLUDED.body,
             spoiler = EXCLUDED.spoiler, updated_at = now()
         RETURNING id",
    )
    .bind(title)
    .bind(account)
    .bind(score)
    .bind(body)
    .bind(spoiler)
    .fetch_one(db)
    .await
}

pub async fn delete_review(db: &PgPool, account: Uuid, id: i64) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM reviews WHERE id = $1 AND account_id = $2")
        .bind(id)
        .bind(account)
        .execute(db)
        .await?
        .rows_affected()
        > 0)
}

pub async fn rating(db: &PgPool, title: i64) -> Rating {
    let rows: Vec<(i16, i64)> = sqlx::query_as("SELECT score, count(*) FROM reviews WHERE title_id = $1 GROUP BY score")
        .bind(title)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    let mut r = Rating::default();
    let mut sum = 0i64;
    for (s, n) in rows {
        if (1..=10).contains(&s) {
            r.dist[(10 - s) as usize] = n as u32;
            r.votes += n as u32;
            sum += i64::from(s) * n;
        }
    }
    if r.votes > 0 {
        r.score = sum as f32 / r.votes as f32;
    }
    r
}

// ── Saqlanganlar, sevimlilar, qo'ng'iroqcha ──────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Saqlangan anime ("keyin ko'raman")
    Saved,
    /// Sevimli anime
    FavTitle,
    /// Sevimli personaj
    FavCharacter,
    /// Sevimli studiya
    FavStudio,
    /// Fandub bildirishnomalari
    Bell,
}

impl Mark {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "saved" => Self::Saved,
            "fav_title" => Self::FavTitle,
            "fav_character" => Self::FavCharacter,
            "fav_studio" => Self::FavStudio,
            "bell" => Self::Bell,
            _ => return None,
        })
    }
}

pub async fn set_mark(db: &PgPool, account: Uuid, mark: Mark, id: i64, on: bool) -> sqlx::Result<()> {
    let q = match (mark, on) {
        (Mark::Saved, true) => "INSERT INTO saved_titles (account_id, title_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        (Mark::Saved, false) => "DELETE FROM saved_titles WHERE account_id = $1 AND title_id = $2",
        (Mark::FavTitle, true) => "INSERT INTO favorites (account_id, kind, ref_id) VALUES ($1, 'title', $2) ON CONFLICT DO NOTHING",
        (Mark::FavTitle, false) => "DELETE FROM favorites WHERE account_id = $1 AND kind = 'title' AND ref_id = $2",
        (Mark::FavCharacter, true) => {
            "INSERT INTO favorites (account_id, kind, ref_id) VALUES ($1, 'character', $2) ON CONFLICT DO NOTHING"
        }
        (Mark::FavCharacter, false) => "DELETE FROM favorites WHERE account_id = $1 AND kind = 'character' AND ref_id = $2",
        (Mark::FavStudio, true) => "INSERT INTO favorites (account_id, kind, ref_id) VALUES ($1, 'studio', $2) ON CONFLICT DO NOTHING",
        (Mark::FavStudio, false) => "DELETE FROM favorites WHERE account_id = $1 AND kind = 'studio' AND ref_id = $2",
        (Mark::Bell, true) => "INSERT INTO fandub_bells (account_id, fandub_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        (Mark::Bell, false) => "DELETE FROM fandub_bells WHERE account_id = $1 AND fandub_id = $2",
    };
    sqlx::query(q).bind(account).bind(id).execute(db).await?;
    Ok(())
}

/// Sahifadagi narsalardan qaysilari belgilangan (JS tugmalarni shunga ko'ra yoqadi).
#[derive(Default, Serialize)]
pub struct Marks {
    pub saved: Vec<i64>,
    pub fav_title: Vec<i64>,
    pub fav_character: Vec<i64>,
    pub fav_studio: Vec<i64>,
    pub bell: Vec<i64>,
    pub liked_comments: Vec<i64>,
    pub liked_reviews: Vec<i64>,
    /// Shu animelarga o'zi yozgan sharhi (title_id, review_id, score)
    pub my_reviews: Vec<(i64, i64, i16)>,
}

pub struct MarkQuery<'a> {
    pub titles: &'a [i64],
    pub characters: &'a [i64],
    pub studios: &'a [i64],
    pub fandubs: &'a [i64],
    pub comments: &'a [i64],
    pub reviews: &'a [i64],
}

pub async fn marks(db: &PgPool, account: Uuid, q: &MarkQuery<'_>) -> sqlx::Result<Marks> {
    let ids = |sql: &'static str, list: &[i64]| {
        let list = list.to_vec();
        async move {
            if list.is_empty() {
                return Ok(Vec::new());
            }
            sqlx::query_scalar::<_, i64>(sql).bind(account).bind(list).fetch_all(db).await
        }
    };
    let (saved, fav_title, fav_character, fav_studio, bell, liked_comments, liked_reviews) = tokio::try_join!(
        ids("SELECT title_id FROM saved_titles WHERE account_id = $1 AND title_id = ANY($2)", q.titles),
        ids("SELECT ref_id FROM favorites WHERE account_id = $1 AND kind = 'title' AND ref_id = ANY($2)", q.titles),
        ids("SELECT ref_id FROM favorites WHERE account_id = $1 AND kind = 'character' AND ref_id = ANY($2)", q.characters),
        ids("SELECT ref_id FROM favorites WHERE account_id = $1 AND kind = 'studio' AND ref_id = ANY($2)", q.studios),
        ids("SELECT fandub_id FROM fandub_bells WHERE account_id = $1 AND fandub_id = ANY($2)", q.fandubs),
        ids("SELECT comment_id FROM comment_likes WHERE account_id = $1 AND comment_id = ANY($2)", q.comments),
        ids("SELECT review_id FROM review_likes WHERE account_id = $1 AND review_id = ANY($2)", q.reviews),
    )?;
    let my_reviews = if q.titles.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as("SELECT title_id, id, score FROM reviews WHERE account_id = $1 AND title_id = ANY($2)")
            .bind(account)
            .bind(q.titles.to_vec())
            .fetch_all(db)
            .await?
    };
    Ok(Marks { saved, fav_title, fav_character, fav_studio, bell, liked_comments, liked_reviews, my_reviews })
}

/// Profil ro'yxatlari: saqlangan yoki sevimli anime ID'lari (yangisi birinchi).
pub async fn library(db: &PgPool, account: Uuid, mark: Mark, limit: i64) -> Vec<i64> {
    let q = match mark {
        Mark::Saved => "SELECT title_id FROM saved_titles WHERE account_id = $1 ORDER BY created_at DESC LIMIT $2",
        Mark::FavTitle => "SELECT ref_id FROM favorites WHERE account_id = $1 AND kind = 'title' ORDER BY created_at DESC LIMIT $2",
        Mark::FavCharacter => {
            "SELECT ref_id FROM favorites WHERE account_id = $1 AND kind = 'character' ORDER BY created_at DESC LIMIT $2"
        }
        Mark::FavStudio => "SELECT ref_id FROM favorites WHERE account_id = $1 AND kind = 'studio' ORDER BY created_at DESC LIMIT $2",
        Mark::Bell => "SELECT fandub_id FROM fandub_bells WHERE account_id = $1 ORDER BY created_at DESC LIMIT $2",
    };
    sqlx::query_scalar(q).bind(account).bind(limit).fetch_all(db).await.unwrap_or_default()
}

// ── Mashhurlik ───────────────────────────────────────────────────────────────

pub async fn count_view(db: &PgPool, title: i64) {
    let _ = sqlx::query(
        "INSERT INTO title_views (title_id, day, views) VALUES ($1, (now() AT TIME ZONE 'Asia/Tashkent')::date, 1)
         ON CONFLICT (title_id, day) DO UPDATE SET views = title_views.views + 1",
    )
    .bind(title)
    .execute(db)
    .await;
}

/// Oxirgi 7 kunda eng ko'p ochilgan va saqlangan animelar (ball: ko'rish + 5 × saqlash/sevimli).
pub async fn popular(db: &PgPool, limit: i64) -> Vec<i64> {
    sqlx::query_scalar(
        "SELECT title_id FROM (
             SELECT title_id, sum(views) AS s FROM title_views WHERE day > (now() AT TIME ZONE 'Asia/Tashkent')::date - 7 GROUP BY title_id
             UNION ALL
             SELECT title_id, 5 * count(*) FROM saved_titles WHERE created_at > now() - interval '7 days' GROUP BY title_id
             UNION ALL
             SELECT ref_id, 5 * count(*) FROM favorites WHERE kind = 'title' AND created_at > now() - interval '7 days' GROUP BY ref_id
         ) x GROUP BY title_id ORDER BY sum(s) DESC, title_id LIMIT $1",
    )
    .bind(limit)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}

// ── Tomosha tarixi ───────────────────────────────────────────────────────────

pub struct Progress {
    pub episode_id: i64,
    pub title_id: i64,
    pub position: i32,
    pub duration: i32,
    /// `{ anime, title, sub, img, href }` — ko'rsatish uchun
    pub info: serde_json::Value,
    pub updated_at: DateTime<Utc>,
}

pub async fn save_progress(db: &PgPool, account: Uuid, p: &Progress) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO watch_history (account_id, episode_id, title_id, position, duration, info) VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (account_id, episode_id) DO UPDATE SET title_id = EXCLUDED.title_id, position = EXCLUDED.position,
             duration = greatest(EXCLUDED.duration, watch_history.duration), info = EXCLUDED.info, updated_at = now()",
    )
    .bind(account)
    .bind(p.episode_id)
    .bind(p.title_id)
    .bind(p.position)
    .bind(p.duration)
    .bind(&p.info)
    .execute(db)
    .await?;
    Ok(())
}

/// Har animening oxirgi ko'rilgan epizodi (yangisi birinchi).
pub async fn history(db: &PgPool, account: Uuid, limit: i64) -> Vec<Progress> {
    sqlx::query_as::<_, (i64, i64, i32, i32, serde_json::Value, DateTime<Utc>)>(
        "SELECT DISTINCT ON (title_id) episode_id, title_id, position, duration, info, updated_at
         FROM watch_history WHERE account_id = $1 ORDER BY title_id, updated_at DESC",
    )
    .bind(account)
    .fetch_all(db)
    .await
    .map(|mut v| {
        v.sort_by(|a, b| b.5.cmp(&a.5));
        v.truncate(limit as usize);
        v.into_iter()
            .map(|(episode_id, title_id, position, duration, info, updated_at)| Progress { episode_id, title_id, position, duration, info, updated_at })
            .collect()
    })
    .unwrap_or_default()
}

// ── Bildirishnomalar ─────────────────────────────────────────────────────────

pub struct Notification {
    pub id: i64,
    pub kind: String,
    pub data: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub read: bool,
}

pub async fn notify<'e, E: sqlx::PgExecutor<'e>>(
    ex: E,
    account: Uuid,
    kind: &str,
    reference: &str,
    data: serde_json::Value,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO notifications (account_id, kind, ref, data) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING")
        .bind(account)
        .bind(kind)
        .bind(reference)
        .bind(data)
        .execute(ex)
        .await?;
    Ok(())
}

/// Bildirishnoma toifalari: kalit, nom, ichidagi turlar (`kind`). "Hammasi" — bo'sh kalit.
pub const NTF_CATS: &[(&str, &str, &[&str])] = &[
    ("episodes", "Boblar", &["fandub_voice", "new_chapter"]),
    ("replies", "Javoblar", &["comment_reply", "forum_reply"]),
    ("fandub", "Jamoalar", &["fandub_post"]),
    ("other", "Boshqa", &["system"]),
];

/// Toifa kalitlaridan turlar ro'yxati (noma'lum kalitlar tashlanadi)
fn ntf_kinds<'a>(cats: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    cats.into_iter()
        .filter_map(|c| NTF_CATS.iter().find(|x| x.0 == c))
        .flat_map(|x| x.2.iter().map(|k| k.to_string()))
        .collect()
}

/// Tur qaysi toifada
pub fn ntf_cat(kind: &str) -> &'static str {
    NTF_CATS.iter().find(|c| c.2.contains(&kind)).map_or("other", |c| c.0)
}

/// Bildirishnomalar sahifasi filtri: toifa, holat (all/unread/read), tartib (new/old), nom bo'yicha qidiruv
#[derive(Debug, Clone, Default)]
pub struct NtfFilter {
    pub cat: String,
    pub state: String,
    pub old_first: bool,
    pub q: String,
}

/// LIKE uchun maxsus belgilarni qochirish
fn like_pattern(q: &str) -> String {
    let e: String = q.trim().chars().flat_map(|c| match c { '%' | '_' | '\\' => vec!['\\', c], c => vec![c] }).collect();
    if e.is_empty() { String::new() } else { format!("%{e}%") }
}

/// Umumiy shart: $1 akkaunt, $2 o'chirilgan turlar, $3 holat, $4 qidiruv
const NTF_WHERE: &str = "account_id = $1 AND kind <> ALL($2::text[])
    AND ($3 = 'all' OR ($3 = 'unread') = (read_at IS NULL))
    AND ($4 = '' OR data::text ILIKE $4)";

pub async fn ntf_mutes(db: &PgPool, account: Uuid) -> Vec<String> {
    sqlx::query_scalar("SELECT cat FROM notification_mutes WHERE account_id = $1")
        .bind(account)
        .fetch_all(db)
        .await
        .unwrap_or_default()
}

pub async fn set_ntf_mutes(db: &PgPool, account: Uuid, cats: &[String]) -> sqlx::Result<()> {
    let cats: Vec<&str> = cats.iter().map(String::as_str).filter(|c| NTF_CATS.iter().any(|x| x.0 == *c)).collect();
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM notification_mutes WHERE account_id = $1").bind(account).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO notification_mutes (account_id, cat) SELECT $1, unnest($2::text[])")
        .bind(account)
        .bind(&cats)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// O'qilmaganlar soni (o'chirilgan toifalarsiz) — nishoncha uchun
pub async fn unread(db: &PgPool, account: Uuid) -> i64 {
    let muted = ntf_kinds(ntf_mutes(db, account).await.iter().map(String::as_str));
    sqlx::query_scalar("SELECT count(*) FROM notifications WHERE account_id = $1 AND read_at IS NULL AND kind <> ALL($2::text[])")
        .bind(account)
        .bind(&muted)
        .fetch_one(db)
        .await
        .unwrap_or(0)
}

/// Filtr bo'yicha sahifa va jami soni
pub async fn ntf_page(db: &PgPool, account: Uuid, f: &NtfFilter, page: i64, per: i64) -> (Vec<Notification>, i64) {
    let muted = ntf_kinds(ntf_mutes(db, account).await.iter().map(String::as_str));
    let only = ntf_kinds([f.cat.as_str()]);
    let q = like_pattern(&f.q);
    let state = if matches!(f.state.as_str(), "unread" | "read") { f.state.as_str() } else { "all" };
    let cond = format!("{NTF_WHERE} AND (cardinality($5::text[]) = 0 OR kind = ANY($5::text[]))");
    let order = if f.old_first { "ASC" } else { "DESC" };
    let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM notifications WHERE {cond}"))
        .bind(account)
        .bind(&muted)
        .bind(state)
        .bind(&q)
        .bind(&only)
        .fetch_one(db)
        .await
        .unwrap_or(0);
    let list = sqlx::query_as::<_, (i64, String, serde_json::Value, DateTime<Utc>, bool)>(&format!(
        "SELECT id, kind, data, created_at, read_at IS NOT NULL FROM notifications WHERE {cond} ORDER BY created_at {order}, id {order} LIMIT $6 OFFSET $7"
    ))
    .bind(account)
    .bind(&muted)
    .bind(state)
    .bind(&q)
    .bind(&only)
    .bind(per)
    .bind((page.max(1) - 1) * per)
    .fetch_all(db)
    .await
    .map(|v| v.into_iter().map(|(id, kind, data, created_at, read)| Notification { id, kind, data, created_at, read }).collect())
    .unwrap_or_default();
    (list, total)
}

/// Toifalar bo'yicha soni (holat va qidiruv filtri bilan); "" — hammasi
pub async fn ntf_counts(db: &PgPool, account: Uuid, f: &NtfFilter) -> Vec<(&'static str, i64)> {
    let muted = ntf_kinds(ntf_mutes(db, account).await.iter().map(String::as_str));
    let state = if matches!(f.state.as_str(), "unread" | "read") { f.state.as_str() } else { "all" };
    let rows: Vec<(String, i64)> = sqlx::query_as(&format!("SELECT kind, count(*) FROM notifications WHERE {NTF_WHERE} GROUP BY kind"))
        .bind(account)
        .bind(&muted)
        .bind(state)
        .bind(like_pattern(&f.q))
        .fetch_all(db)
        .await
        .unwrap_or_default();
    let mut out = vec![("", rows.iter().map(|r| r.1).sum())];
    for (key, _, _) in NTF_CATS {
        out.push((*key, rows.iter().filter(|r| ntf_cat(&r.0) == *key).map(|r| r.1).sum()));
    }
    out
}

/// Tanlanganlarni o'qildi deb belgilash
pub async fn mark_read_ids(db: &PgPool, account: Uuid, ids: &[i64]) -> sqlx::Result<()> {
    sqlx::query("UPDATE notifications SET read_at = now() WHERE account_id = $1 AND id = ANY($2) AND read_at IS NULL")
        .bind(account)
        .bind(ids)
        .execute(db)
        .await?;
    Ok(())
}

/// Hammasini o'chirish
pub async fn clear_notifications(db: &PgPool, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM notifications WHERE account_id = $1").bind(account).execute(db).await?;
    Ok(())
}

pub async fn mark_read(db: &PgPool, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE notifications SET read_at = now() WHERE account_id = $1 AND read_at IS NULL")
        .bind(account)
        .execute(db)
        .await?;
    Ok(())
}

pub fn excerpt(s: &str, n: usize) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= n {
        t
    } else {
        format!("{}…", t.chars().take(n).collect::<String>().trim_end())
    }
}

/// Haqiqiy bazada (lokal): `KAWAII_MANGA_TEST_DB=postgres://… cargo test social -- --ignored`
#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> PgPool {
        let url = std::env::var("KAWAII_MANGA_TEST_DB").expect("KAWAII_MANGA_TEST_DB");
        let db = PgPool::connect(&url).await.unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        db
    }

    async fn account(db: &PgPool, n: u128) -> Uuid {
        let id = Uuid::from_u128(0xabc0_0000 + n);
        sqlx::query("INSERT INTO accounts (id, username, name) VALUES ($1, $2, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(format!("test{n}"))
            .execute(db)
            .await
            .unwrap();
        id
    }

    #[tokio::test]
    #[ignore]
    async fn comments_reviews_marks_notifications() {
        let db = pool().await;
        let (a, b) = (account(&db, 1).await, account(&db, 2).await);
        let title = 900_000_001;
        sqlx::query("DELETE FROM comments WHERE title_id = $1").bind(title).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM reviews WHERE title_id = $1").bind(title).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM notifications WHERE account_id IN ($1, $2)").bind(a).bind(b).execute(&db).await.unwrap();

        // Izoh, javob va javob muallifiga bildirishnoma
        let c = add_comment(&db, a, title, None, None, "Zo'r anime", false).await.ok().unwrap();
        let r = add_comment(&db, b, title, None, Some(c), "Qo'shilaman", false).await.ok().unwrap();
        assert!(matches!(add_comment(&db, b, title + 1, None, Some(c), "x", false).await, Err(WriteError::BadParent)));
        assert_eq!(comments_total(&db, title, None).await, 1);
        assert_eq!(comments(&db, title, None, 1).await[0].replies, 1);
        assert_eq!(replies(&db, c, 1).await.0[0].id, r);
        assert_eq!(unread(&db, a).await, 1);
        assert_eq!(ntf_page(&db, a, &NtfFilter { state: "all".into(), ..Default::default() }, 1, 10).await.0[0].kind, "comment_reply");
        mark_read(&db, a).await.unwrap();
        assert_eq!(unread(&db, a).await, 0);

        // Yangilik izohi: anime izohiga javob bo'lib qo'shilmaydi, bildirishnomada yangilik ID'si
        sqlx::query("DELETE FROM comments WHERE news_id = 'n-test'").execute(&db).await.unwrap();
        assert!(matches!(add_to(&db, b, Subject::News("n-test"), Some(c), "x", false).await, Err(WriteError::BadParent)));
        let nc = add_to(&db, b, Subject::News("n-test"), None, "Ajoyib yangilik", false).await.ok().unwrap();
        add_to(&db, a, Subject::News("n-test"), Some(nc), "Rahmat", false).await.ok().unwrap();
        assert_eq!(comments_total_of(&db, Subject::News("n-test")).await, 1);
        assert_eq!(comments_of(&db, Subject::News("n-test"), 1, true).await[0].replies, 1);
        assert_eq!(ntf_page(&db, b, &NtfFilter { state: "all".into(), ..Default::default() }, 1, 10).await.0[0].data["news_id"], "n-test");
        sqlx::query("DELETE FROM comments WHERE news_id = 'n-test'").execute(&db).await.unwrap();

        // Yoqtirish ikki marta bosilsa ham bitta
        assert_eq!(like_comment(&db, b, c, true).await.unwrap(), (true, 1));
        assert_eq!(like_comment(&db, b, c, true).await.unwrap(), (true, 1));
        assert_eq!(like_comment(&db, b, c, false).await.unwrap(), (false, 0));

        // Faqat o'zinikini o'chiradi; javobi bor izoh "o'chirilgan" bo'lib qoladi
        assert!(!delete_comment(&db, b, c).await.unwrap());
        assert!(delete_comment(&db, a, c).await.unwrap());
        assert!(comments(&db, title, None, 1).await[0].deleted);

        // Sharh: har kim bitta, qayta yozilsa yangilanadi; reyting
        upsert_review(&db, a, title, 9, "A'lo", false).await.unwrap();
        upsert_review(&db, a, title, 7, "Yaxshi", false).await.unwrap();
        upsert_review(&db, b, title, 10, "Eng zo'ri", false).await.unwrap();
        let rt = rating(&db, title).await;
        assert_eq!(rt.votes, 2);
        assert!((rt.score - 8.5).abs() < 0.01);
        assert_eq!(rt.dist[0], 1); // 10 ball
        assert_eq!(rt.dist[3], 1); // 7 ball

        // Belgilar
        set_mark(&db, a, Mark::Saved, title, true).await.unwrap();
        set_mark(&db, a, Mark::FavCharacter, 77, true).await.unwrap();
        set_mark(&db, a, Mark::Bell, 54, true).await.unwrap();
        let m = marks(&db, a, &MarkQuery { titles: &[title], characters: &[77, 78], studios: &[], fandubs: &[54], comments: &[], reviews: &[] })
            .await
            .unwrap();
        assert_eq!(m.saved, vec![title]);
        assert_eq!(m.fav_character, vec![77]);
        assert_eq!(m.bell, vec![54]);
        assert_eq!(m.my_reviews.len(), 1);
        set_mark(&db, a, Mark::Saved, title, false).await.unwrap();
        set_mark(&db, a, Mark::Bell, 54, false).await.unwrap();
        set_mark(&db, a, Mark::FavCharacter, 77, false).await.unwrap();

        // Bildirishnoma takrorlanmaydi (kuzatuvchi qayta ishlasa ham)
        notify(&db, b, "fandub_voice", "voice:1", serde_json::json!({})).await.unwrap();
        notify(&db, b, "fandub_voice", "voice:1", serde_json::json!({})).await.unwrap();
        assert_eq!(ntf_page(&db, b, &NtfFilter { state: "all".into(), ..Default::default() }, 1, 10).await.0.iter().filter(|n| n.kind == "fandub_voice").count(), 1);

        // Toifa, holat, qidiruv va o'chirilgan toifa
        notify(&db, b, "comment_reply", "reply:1", serde_json::json!({ "excerpt": "Salom 100%" })).await.unwrap();
        let all = NtfFilter { state: "all".into(), ..Default::default() };
        // b'da yuqoridagi yangilik izohiga javob ham bor
        let (_, n) = ntf_page(&db, b, &NtfFilter { cat: "replies".into(), ..all.clone() }, 1, 20).await;
        assert_eq!(n, 2);
        let (_, n) = ntf_page(&db, b, &NtfFilter { q: "100%".into(), ..all.clone() }, 1, 20).await;
        assert_eq!(n, 1);
        let counts = ntf_counts(&db, b, &all).await;
        assert_eq!(counts.iter().find(|c| c.0 == "episodes").map(|c| c.1), Some(1));
        set_ntf_mutes(&db, b, &["replies".into(), "bogus".into()]).await.unwrap();
        assert_eq!(ntf_mutes(&db, b).await, vec!["replies".to_string()]);
        assert_eq!(unread(&db, b).await, 1);
        let ids: Vec<i64> = ntf_page(&db, b, &all, 1, 20).await.0.iter().map(|n| n.id).collect();
        mark_read_ids(&db, b, &ids).await.unwrap();
        assert_eq!(unread(&db, b).await, 0);
        clear_notifications(&db, b).await.unwrap();
        set_ntf_mutes(&db, b, &[]).await.unwrap();
        assert_eq!(ntf_page(&db, b, &all, 1, 20).await.1, 0);
    }
}
