//! Forum bazada (`migrations/0005_forum.sql`): mavzular, postlar (muallifning birinchi posti ham), layklar,
//! so'rovnomalar, kuzatish, shikoyatlar, moderatsiya va Arena ovozlari. Shablonlar (`views::forum`, `views::arena`)
//! faqat shu tuzilmalarni biladi. Baza bo'lmasa forum namunaviy ma'lumot bilan faqat o'qish uchun ishlaydi
//! (`community::forum_*`).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub use crate::community::Format;
use crate::social::{self, Author};

/// Mavzu sahifasida bir sahifadagi postlar soni.
pub const PAGE: i64 = 30;

pub struct Topic {
    pub id: i64,
    /// Bo'lim (`views::forum::BOARDS` dagi slug)
    pub board: String,
    pub format: Format,
    pub author: Author,
    pub title_id: Option<i64>,
    pub title_name: Option<String>,
    pub subject: String,
    /// Birinchi post (HTML, tozalangan)
    pub body: String,
    pub spoiler: bool,
    pub pinned: bool,
    pub locked: bool,
    pub solved: Option<i64>,
    pub replies: i32,
    pub views: i32,
    pub created_at: DateTime<Utc>,
    pub last_at: DateTime<Utc>,
    /// Oxirgi javob muallifi (javob bo'lmasa — yo'q)
    pub last_author: Option<String>,
    /// Birinchi biriktirilgan narsa (ro'yxatda belgi): (tur, nomi)
    pub about: Option<(String, String)>,
}

/// Mavzu nima haqida: kawaii-api'dagi anime, manga, personaj, studiya yoki fandub (nusxa).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ref {
    pub kind: String,
    #[serde(rename = "id")]
    pub ref_id: i64,
    pub name: String,
    pub sub: String,
    pub image: Option<String>,
    pub href: String,
}

pub const REF_KINDS: [&str; 5] = ["anime", "manga", "character", "studio", "fandub"];
/// Bitta mavzuga ko'pi bilan nechta
pub const MAX_REFS: usize = 5;

pub struct Post {
    pub id: i64,
    pub author: Author,
    /// Muallifning forumdagi postlari soni
    pub author_posts: i64,
    pub is_op: bool,
    pub reply_to: Option<i64>,
    pub body: String,
    pub likes: i32,
    pub created_at: DateTime<Utc>,
    pub edited: bool,
    pub deleted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PollOption {
    pub id: i64,
    pub label: String,
    pub votes: i32,
}

#[derive(Debug)]
pub enum Error {
    NotFound,
    Locked,
    Forbidden,
    Bad(&'static str),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

impl Format {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "talk" => Self::Talk,
            "question" => Self::Question { solved: false },
            "poll" => Self::Poll,
            "announce" => Self::Announce,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Talk => "talk",
            Self::Question { .. } => "question",
            Self::Poll => "poll",
            Self::Announce => "announce",
        }
    }
}

const TOPIC_COLS: &str = "t.id, t.board, t.format, t.title_id, t.title_name, t.subject, t.spoiler, t.pinned, t.locked, t.solved_post_id,
    t.replies_count, t.views_count, t.created_at, t.last_post_at, coalesce(op.body, '') AS body,
    a.id AS account_id, a.username, a.name, a.avatar, a.level, a.frame, a.frame_wide,
    nullif(coalesce(nullif(la.name, ''), la.username), '') AS last_name,
    (SELECT r.kind FROM forum_topic_refs r WHERE r.topic_id = t.id ORDER BY r.position LIMIT 1) AS about_kind,
    (SELECT r.name FROM forum_topic_refs r WHERE r.topic_id = t.id ORDER BY r.position LIMIT 1) AS about_name";

const TOPIC_FROM: &str = "forum_topics t JOIN accounts a ON a.id = t.account_id
    LEFT JOIN forum_posts op ON op.topic_id = t.id AND op.is_op
    LEFT JOIN accounts la ON la.id = t.last_account_id";

fn topic(r: &sqlx::postgres::PgRow) -> Topic {
    let solved: Option<i64> = r.get("solved_post_id");
    let format = match Format::parse(r.get::<&str, _>("format")).unwrap_or(Format::Talk) {
        Format::Question { .. } => Format::Question { solved: solved.is_some() },
        f => f,
    };
    let replies: i32 = r.get("replies_count");
    Topic {
        id: r.get("id"),
        board: r.get("board"),
        format,
        author: social::author(r),
        title_id: r.get("title_id"),
        title_name: r.get("title_name"),
        subject: r.get("subject"),
        body: r.get("body"),
        spoiler: r.get("spoiler"),
        pinned: r.get("pinned"),
        locked: r.get("locked"),
        solved,
        replies,
        views: r.get("views_count"),
        created_at: r.get("created_at"),
        last_at: r.get("last_post_at"),
        last_author: if replies > 0 { r.get("last_name") } else { None },
        about: r.get::<Option<String>, _>("about_kind").zip(r.get::<Option<String>, _>("about_name")),
    }
}

/// Mavzuga biriktirilganlar (tartib bilan).
pub async fn refs(db: &PgPool, topic: i64) -> Vec<Ref> {
    sqlx::query("SELECT kind, ref, name, sub, image, href FROM forum_topic_refs WHERE topic_id = $1 ORDER BY position")
        .bind(topic)
        .fetch_all(db)
        .await
        .map(|rows| {
            rows.iter()
                .map(|r| Ref { kind: r.get("kind"), ref_id: r.get("ref"), name: r.get("name"), sub: r.get("sub"), image: r.get("image"), href: r.get("href") })
                .collect()
        })
        .unwrap_or_default()
}

/// Hamma mavzular (qadalganlari oldin, keyin oxirgi faollik bo'yicha) — ro'yxat sahifada joyida filtrlanadi.
pub async fn topics(db: &PgPool, limit: i64) -> Vec<Topic> {
    sqlx::query(&format!(
        "SELECT {TOPIC_COLS} FROM {TOPIC_FROM} WHERE t.deleted_at IS NULL ORDER BY t.pinned DESC, t.last_post_at DESC LIMIT $1"
    ))
    .bind(limit)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(topic).collect())
    .unwrap_or_else(|e| {
        tracing::error!("forum: mavzular: {e}");
        Vec::new()
    })
}

pub async fn topic_by_id(db: &PgPool, id: i64) -> Option<Topic> {
    sqlx::query(&format!("SELECT {TOPIC_COLS} FROM {TOPIC_FROM} WHERE t.id = $1 AND t.deleted_at IS NULL"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| topic(&r))
}

/// Ko'rishlar (sahifa ochilganda, javobni kutmasdan).
pub fn count_view(db: &'static PgPool, id: i64) {
    tokio::spawn(async move {
        let _ = sqlx::query("UPDATE forum_topics SET views_count = views_count + 1 WHERE id = $1").bind(id).execute(db).await;
    });
}

const POST_COLS: &str = "p.id, p.is_op, p.reply_to, p.body, p.likes_count, p.created_at, p.edited_at IS NOT NULL AS edited,
    p.deleted_at IS NOT NULL AS deleted,
    a.id AS account_id, a.username, a.name, a.avatar, a.level, a.frame, a.frame_wide,
    (SELECT count(*) FROM forum_posts x WHERE x.account_id = a.id AND x.deleted_at IS NULL) AS author_posts";

fn post(r: &sqlx::postgres::PgRow) -> Post {
    let deleted: bool = r.get("deleted");
    Post {
        id: r.get("id"),
        author: social::author(r),
        author_posts: r.get("author_posts"),
        is_op: r.get("is_op"),
        reply_to: r.get("reply_to"),
        body: if deleted { String::new() } else { r.get("body") },
        likes: r.get("likes_count"),
        created_at: r.get("created_at"),
        edited: r.get("edited"),
        deleted,
    }
}

/// Mavzu postlari (birinchisi — muallifniki), sahifalab → (postlar, jami).
pub async fn posts(db: &PgPool, topic: i64, page: i64) -> (Vec<Post>, i64) {
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM forum_posts WHERE topic_id = $1")
        .bind(topic)
        .fetch_one(db)
        .await
        .unwrap_or(0);
    let list = sqlx::query(&format!(
        "SELECT {POST_COLS} FROM forum_posts p JOIN accounts a ON a.id = p.account_id WHERE p.topic_id = $1 ORDER BY p.id LIMIT $2 OFFSET $3"
    ))
    .bind(topic)
    .bind(PAGE)
    .bind((page.max(1) - 1) * PAGE)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(post).collect())
    .unwrap_or_default();
    (list, total)
}

pub async fn post_by_id(db: &PgPool, id: i64) -> Option<Post> {
    sqlx::query(&format!("SELECT {POST_COLS} FROM forum_posts p JOIN accounts a ON a.id = p.account_id WHERE p.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| post(&r))
}

/// Post tartib raqami mavzuda (1 — muallifniki) va qaysi sahifada.
pub async fn post_position(db: &PgPool, topic: i64, post: i64) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM forum_posts WHERE topic_id = $1 AND id <= $2")
        .bind(topic)
        .bind(post)
        .fetch_one(db)
        .await
        .unwrap_or(1)
}

pub async fn poll(db: &PgPool, topic: i64) -> Vec<PollOption> {
    sqlx::query("SELECT id, label, votes_count FROM forum_poll_options WHERE topic_id = $1 ORDER BY position")
        .bind(topic)
        .fetch_all(db)
        .await
        .map(|rows| rows.iter().map(|r| PollOption { id: r.get("id"), label: r.get("label"), votes: r.get("votes_count") }).collect())
        .unwrap_or_default()
}

// ── Yozish ──────────────────────────────────────────────────────────────────

pub struct NewTopic<'a> {
    pub board: &'a str,
    pub format: Format,
    pub subject: &'a str,
    /// Biriktirilganlar (birinchi anime — `title_id`: anime sahifasining "Forum" bo'limi)
    pub refs: Vec<Ref>,
    pub body: &'a str,
    pub spoiler: bool,
    pub options: Vec<String>,
}

/// Yangi mavzu: mavzu, muallifning birinchi posti, so'rovnoma variantlari; muallif o'z mavzusini kuzatadi.
pub async fn create(db: &PgPool, account: Uuid, n: NewTopic<'_>) -> Result<i64, Error> {
    let mut tx = db.begin().await?;
    let anime = n.refs.iter().find(|r| r.kind == "anime");
    let (title_id, title_name) = (anime.map(|r| r.ref_id), anime.map(|r| r.name.clone()));
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO forum_topics (board, format, account_id, title_id, title_name, subject, spoiler, last_account_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $3) RETURNING id",
    )
    .bind(n.board)
    .bind(n.format.as_str())
    .bind(account)
    .bind(title_id)
    .bind(title_name)
    .bind(n.subject)
    .bind(n.spoiler)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO forum_posts (topic_id, account_id, is_op, body) VALUES ($1, $2, TRUE, $3)")
        .bind(id)
        .bind(account)
        .bind(n.body)
        .execute(&mut *tx)
        .await?;
    for (i, o) in n.options.iter().enumerate() {
        sqlx::query("INSERT INTO forum_poll_options (topic_id, position, label) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(i as i16)
            .bind(o)
            .execute(&mut *tx)
            .await?;
    }
    for (i, r) in n.refs.iter().take(MAX_REFS).enumerate() {
        sqlx::query(
            "INSERT INTO forum_topic_refs (topic_id, position, kind, ref, name, sub, image, href) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(i as i16)
        .bind(&r.kind)
        .bind(r.ref_id)
        .bind(&r.name)
        .bind(&r.sub)
        .bind(&r.image)
        .bind(&r.href)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("INSERT INTO forum_follows (topic_id, account_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(account)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

/// Javob. Mavzu yopiq bo'lsa — rad; `reply_to` shu mavzudagi post bo'lishi kerak. Javob beruvchi mavzuni kuzatadi,
/// kuzatuvchilar va javob berilgan post muallifiga bildirishnoma (bir mavzu — bitta yangilanadigan bildirishnoma).
pub async fn reply(db: &PgPool, account: Uuid, topic: i64, reply_to: Option<i64>, body: &str) -> Result<i64, Error> {
    let mut tx = db.begin().await?;
    let row: Option<(bool, String)> = sqlx::query_as("SELECT locked, subject FROM forum_topics WHERE id = $1 AND deleted_at IS NULL FOR UPDATE")
        .bind(topic)
        .fetch_optional(&mut *tx)
        .await?;
    let Some((locked, subject)) = row else { return Err(Error::NotFound) };
    if locked {
        return Err(Error::Locked);
    }
    let reply_owner: Option<Uuid> = match reply_to {
        Some(p) => {
            let owner: Option<Uuid> =
                sqlx::query_scalar("SELECT account_id FROM forum_posts WHERE id = $1 AND topic_id = $2 AND deleted_at IS NULL")
                    .bind(p)
                    .bind(topic)
                    .fetch_optional(&mut *tx)
                    .await?;
            Some(owner.ok_or(Error::Bad("Javob berilayotgan xabar topilmadi"))?)
        }
        None => None,
    };
    let id: i64 = sqlx::query_scalar("INSERT INTO forum_posts (topic_id, account_id, reply_to, body) VALUES ($1, $2, $3, $4) RETURNING id")
        .bind(topic)
        .bind(account)
        .bind(reply_to)
        .bind(body)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("UPDATE forum_topics SET replies_count = replies_count + 1, last_post_at = now(), last_account_id = $2 WHERE id = $1")
        .bind(topic)
        .bind(account)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO forum_follows (topic_id, account_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(topic)
        .bind(account)
        .execute(&mut *tx)
        .await?;
    let author: (String, String) = sqlx::query_as("SELECT username, name FROM accounts WHERE id = $1").bind(account).fetch_one(&mut *tx).await?;
    let data = serde_json::json!({
        "topic_id": topic,
        "post_id": id,
        "subject": subject,
        "author": if author.1.trim().is_empty() { author.0 } else { author.1 },
        "excerpt": crate::social::excerpt(&strip_tags(body), 120),
    });
    // Kuzatuvchilar va javob berilgan post muallifi (o'zidan tashqari); o'qilgan bo'lsa ham yangilanib qayta chiqadi
    sqlx::query(
        "INSERT INTO notifications (account_id, kind, ref, data)
         SELECT DISTINCT x, 'forum_reply', $2, $3 FROM (
             SELECT account_id AS x FROM forum_follows WHERE topic_id = $1
             UNION SELECT $5::uuid WHERE $5::uuid IS NOT NULL
         ) s WHERE x <> $4
         ON CONFLICT (account_id, kind, ref) DO UPDATE SET data = EXCLUDED.data, created_at = now(), read_at = NULL",
    )
    .bind(topic)
    .bind(format!("topic:{topic}"))
    .bind(data)
    .bind(account)
    .bind(reply_owner)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

/// Flud cheklovi: mavzu — 10 daqiqada 3 tadan, xabar — daqiqada 6 tadan ko'p bo'lmasin.
pub async fn too_fast(db: &PgPool, account: Uuid, topic: bool) -> bool {
    let sql = if topic {
        "SELECT count(*) >= 3 FROM forum_topics WHERE account_id = $1 AND created_at > now() - interval '10 minutes'"
    } else {
        "SELECT count(*) >= 6 FROM forum_posts WHERE account_id = $1 AND created_at > now() - interval '1 minute'"
    };
    sqlx::query_scalar(sql).bind(account).fetch_one(db).await.unwrap_or(false)
}

/// Bildirishnoma uchun oddiy matn (teglarsiz; spoyler o'rniga "spoyler")
pub(crate) fn strip_tags(html: &str) -> String {
    let html = html.replace("<span class=\"spoiler\">", " [spoyler] <s>");
    let mut out = String::new();
    let (mut tag, mut hidden) = (false, false);
    let mut i = 0;
    let b = html.as_bytes();
    while i < b.len() {
        if html[i..].starts_with("<s>") {
            hidden = true;
            i += 3;
            continue;
        }
        if hidden && html[i..].starts_with("</span>") {
            hidden = false;
            i += 7;
            continue;
        }
        let c = html[i..].chars().next().unwrap_or(' ');
        match c {
            '<' => tag = true,
            '>' => {
                tag = false;
                out.push(' ');
            }
            _ if !tag && !hidden => out.push(c),
            _ => {}
        }
        i += c.len_utf8();
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

pub async fn like(db: &PgPool, account: Uuid, post: i64, on: bool) -> sqlx::Result<(bool, i32)> {
    social::like(db, "forum_posts", "forum_post_likes", "post_id", account, post, on).await
}

/// Postni o'chirish (o'ziniki yoki moderator). Birinchi post o'chsa — butun mavzu o'chadi. → mavzu ID'si.
pub async fn delete_post(db: &PgPool, account: Uuid, post: i64, moderator: bool) -> Result<i64, Error> {
    let mut tx = db.begin().await?;
    let row: Option<(i64, Uuid, bool)> =
        sqlx::query_as("SELECT topic_id, account_id, is_op FROM forum_posts WHERE id = $1 AND deleted_at IS NULL")
            .bind(post)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((topic, owner, is_op)) = row else { return Err(Error::NotFound) };
    if owner != account && !moderator {
        return Err(Error::Forbidden);
    }
    if is_op {
        sqlx::query("UPDATE forum_topics SET deleted_at = now() WHERE id = $1").bind(topic).execute(&mut *tx).await?;
    } else {
        sqlx::query("UPDATE forum_posts SET deleted_at = now() WHERE id = $1").bind(post).execute(&mut *tx).await?;
        sqlx::query("UPDATE forum_topics SET replies_count = greatest(replies_count - 1, 0), solved_post_id = nullif(solved_post_id, $2) WHERE id = $1")
            .bind(topic)
            .bind(post)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(topic)
}

/// Postni tahrirlash (faqat o'ziniki, mavzu yopiq bo'lmasa).
pub async fn edit_post(db: &PgPool, account: Uuid, post: i64, body: &str) -> Result<(), Error> {
    let row: Option<(Uuid, bool)> = sqlx::query_as(
        "SELECT p.account_id, t.locked FROM forum_posts p JOIN forum_topics t ON t.id = p.topic_id
         WHERE p.id = $1 AND p.deleted_at IS NULL AND t.deleted_at IS NULL",
    )
    .bind(post)
    .fetch_optional(db)
    .await?;
    let Some((owner, locked)) = row else { return Err(Error::NotFound) };
    if owner != account {
        return Err(Error::Forbidden);
    }
    if locked {
        return Err(Error::Locked);
    }
    sqlx::query("UPDATE forum_posts SET body = $2, edited_at = now() WHERE id = $1").bind(post).bind(body).execute(db).await?;
    Ok(())
}

/// Savolda eng yaxshi javobni belgilash (mavzu muallifi yoki moderator). Shu post qayta tanlansa — belgi olinadi.
/// → hozirgi eng yaxshi javob.
pub async fn solve(db: &PgPool, account: Uuid, topic: i64, post: i64, moderator: bool) -> Result<Option<i64>, Error> {
    let row: Option<(Uuid, String, Option<i64>)> =
        sqlx::query_as("SELECT account_id, format, solved_post_id FROM forum_topics WHERE id = $1 AND deleted_at IS NULL")
            .bind(topic)
            .fetch_optional(db)
            .await?;
    let Some((owner, format, current)) = row else { return Err(Error::NotFound) };
    if owner != account && !moderator {
        return Err(Error::Forbidden);
    }
    if format != "question" {
        return Err(Error::Bad("Bu savol emas"));
    }
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM forum_posts WHERE id = $1 AND topic_id = $2 AND NOT is_op AND deleted_at IS NULL)",
    )
    .bind(post)
    .bind(topic)
    .fetch_one(db)
    .await?;
    if !ok {
        return Err(Error::Bad("Javob topilmadi"));
    }
    let next = if current == Some(post) { None } else { Some(post) };
    sqlx::query("UPDATE forum_topics SET solved_post_id = $2 WHERE id = $1").bind(topic).bind(next).execute(db).await?;
    Ok(next)
}

/// So'rovnomada ovoz (o'zgartirsa bo'ladi) → variantlar ovozlari.
pub async fn vote(db: &PgPool, account: Uuid, topic: i64, option: i64) -> Result<Vec<(i64, i32)>, Error> {
    let mut tx = db.begin().await?;
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM forum_poll_options o JOIN forum_topics t ON t.id = o.topic_id
         WHERE o.id = $1 AND o.topic_id = $2 AND t.deleted_at IS NULL AND NOT t.locked)",
    )
    .bind(option)
    .bind(topic)
    .fetch_one(&mut *tx)
    .await?;
    if !ok {
        return Err(Error::NotFound);
    }
    let prev: Option<i64> = sqlx::query_scalar("SELECT option_id FROM forum_poll_votes WHERE topic_id = $1 AND account_id = $2 FOR UPDATE")
        .bind(topic)
        .bind(account)
        .fetch_optional(&mut *tx)
        .await?;
    if prev != Some(option) {
        if let Some(p) = prev {
            sqlx::query("UPDATE forum_poll_options SET votes_count = greatest(votes_count - 1, 0) WHERE id = $1").bind(p).execute(&mut *tx).await?;
        }
        sqlx::query(
            "INSERT INTO forum_poll_votes (topic_id, account_id, option_id) VALUES ($1, $2, $3)
             ON CONFLICT (topic_id, account_id) DO UPDATE SET option_id = EXCLUDED.option_id, created_at = now()",
        )
        .bind(topic)
        .bind(account)
        .bind(option)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE forum_poll_options SET votes_count = votes_count + 1 WHERE id = $1").bind(option).execute(&mut *tx).await?;
    }
    let counts: Vec<(i64, i32)> = sqlx::query_as("SELECT id, votes_count FROM forum_poll_options WHERE topic_id = $1 ORDER BY position")
        .bind(topic)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(counts)
}

pub async fn follow(db: &PgPool, account: Uuid, topic: i64, on: bool) -> sqlx::Result<()> {
    let sql = if on {
        "INSERT INTO forum_follows (topic_id, account_id) SELECT $1, $2 WHERE EXISTS (SELECT 1 FROM forum_topics WHERE id = $1) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM forum_follows WHERE topic_id = $1 AND account_id = $2"
    };
    sqlx::query(sql).bind(topic).bind(account).execute(db).await?;
    Ok(())
}

pub const REASONS: [(&str, &str); 5] = [
    ("insult", "Haqorat"),
    ("spoiler", "Yashirilmagan spoyler"),
    ("spam", "Reklama yoki spam"),
    ("offtopic", "Mavzuga aloqasiz"),
    ("other", "Boshqa qoidabuzarlik"),
];

pub async fn report(db: &PgPool, account: Uuid, post: i64, reason: &str) -> Result<(), Error> {
    if !REASONS.iter().any(|r| r.0 == reason) {
        return Err(Error::Bad("Sababni tanlang"));
    }
    let n = sqlx::query(
        "INSERT INTO forum_reports (post_id, account_id, reason) SELECT $1, $2, $3
         WHERE EXISTS (SELECT 1 FROM forum_posts WHERE id = $1 AND deleted_at IS NULL)
         ON CONFLICT (post_id, account_id) DO UPDATE SET reason = EXCLUDED.reason, created_at = now(), resolved_at = NULL",
    )
    .bind(post)
    .bind(account)
    .bind(reason)
    .execute(db)
    .await?
    .rows_affected();
    if n == 0 { Err(Error::NotFound) } else { Ok(()) }
}

/// Moderator amallari: qadash, yopish, o'chirish.
pub async fn moderate(db: &PgPool, topic: i64, action: &str) -> Result<(), Error> {
    let sql = match action {
        "pin" => "UPDATE forum_topics SET pinned = TRUE WHERE id = $1",
        "unpin" => "UPDATE forum_topics SET pinned = FALSE WHERE id = $1",
        "lock" => "UPDATE forum_topics SET locked = TRUE WHERE id = $1",
        "unlock" => "UPDATE forum_topics SET locked = FALSE WHERE id = $1",
        "delete" => "UPDATE forum_topics SET deleted_at = now() WHERE id = $1",
        _ => return Err(Error::Bad("Nomaʼlum amal")),
    };
    let n = sqlx::query(sql).bind(topic).execute(db).await?.rows_affected();
    if n == 0 { Err(Error::NotFound) } else { Ok(()) }
}

/// Mavzu sahifasidagi shaxsiy holat: yoqtirilgan postlar, so'rovnomadagi ovoz, kuzatish.
pub async fn state(db: &PgPool, account: Uuid, topic: i64) -> (Vec<i64>, Option<i64>, bool) {
    let liked = sqlx::query_scalar(
        "SELECT l.post_id FROM forum_post_likes l JOIN forum_posts p ON p.id = l.post_id WHERE p.topic_id = $1 AND l.account_id = $2",
    )
    .bind(topic)
    .bind(account);
    let vote = sqlx::query_scalar("SELECT option_id FROM forum_poll_votes WHERE topic_id = $1 AND account_id = $2").bind(topic).bind(account);
    let follow = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM forum_follows WHERE topic_id = $1 AND account_id = $2)").bind(topic).bind(account);
    let (l, v, f) = tokio::join!(liked.fetch_all(db), vote.fetch_optional(db), follow.fetch_one(db));
    (l.unwrap_or_default(), v.ok().flatten(), f.unwrap_or(false))
}

/// Ochiq shikoyatlar (moderator sahifasi): (shikoyat, post, mavzu, sabab, nechta odam, matn qisqasi).
pub struct Report {
    pub post_id: i64,
    pub topic_id: i64,
    pub subject: String,
    pub reason: String,
    pub count: i64,
    pub excerpt: String,
    pub author: String,
    pub created_at: DateTime<Utc>,
}

pub async fn reports(db: &PgPool) -> Vec<Report> {
    sqlx::query(
        "SELECT r.post_id, p.topic_id, t.subject, mode() WITHIN GROUP (ORDER BY r.reason) AS reason, count(*) AS n,
                p.body, coalesce(nullif(a.name, ''), a.username) AS author, max(r.created_at) AS at
         FROM forum_reports r JOIN forum_posts p ON p.id = r.post_id JOIN forum_topics t ON t.id = p.topic_id
         JOIN accounts a ON a.id = p.account_id
         WHERE r.resolved_at IS NULL AND p.deleted_at IS NULL AND t.deleted_at IS NULL
         GROUP BY r.post_id, p.topic_id, t.subject, p.body, a.name, a.username ORDER BY n DESC, at DESC LIMIT 100",
    )
    .fetch_all(db)
    .await
    .map(|rows| {
        rows.iter()
            .map(|r| Report {
                post_id: r.get("post_id"),
                topic_id: r.get("topic_id"),
                subject: r.get("subject"),
                reason: r.get("reason"),
                count: r.get("n"),
                excerpt: crate::rich::excerpt(r.get::<&str, _>("body"), 200).into_string(),
                author: r.get("author"),
                created_at: r.get("at"),
            })
            .collect()
    })
    .unwrap_or_default()
}

pub async fn resolve_reports(db: &PgPool, post: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE forum_reports SET resolved_at = now() WHERE post_id = $1 AND resolved_at IS NULL").bind(post).execute(db).await?;
    Ok(())
}

// ── Arena ovozlari ──────────────────────────────────────────────────────────

/// Ovoz (bir kalitga bitta, o'zgartirsa bo'ladi) → shu kalitdagi nomzodlar ovozlari.
pub async fn arena_vote(db: &PgPool, account: Uuid, contest: &str, slot: &str, choice: &str) -> sqlx::Result<HashMap<String, i64>> {
    sqlx::query(
        "INSERT INTO arena_votes (contest, slot, account_id, choice) VALUES ($1, $2, $3, $4)
         ON CONFLICT (contest, slot, account_id) DO UPDATE SET choice = EXCLUDED.choice, updated_at = now()",
    )
    .bind(contest)
    .bind(slot)
    .bind(account)
    .bind(choice)
    .execute(db)
    .await?;
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT choice, count(*) FROM arena_votes WHERE contest = $1 AND slot = $2 GROUP BY choice")
        .bind(contest)
        .bind(slot)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

/// Tadbirdagi hamma ovozlar: kalit → (nomzod → ovozlar).
pub async fn arena_counts(db: &PgPool) -> HashMap<(String, String), HashMap<String, i64>> {
    let rows: Vec<(String, String, String, i64)> =
        sqlx::query_as("SELECT contest, slot, choice, count(*) FROM arena_votes GROUP BY contest, slot, choice")
            .fetch_all(db)
            .await
            .unwrap_or_default();
    let mut out: HashMap<(String, String), HashMap<String, i64>> = HashMap::new();
    for (c, s, ch, n) in rows {
        out.entry((c, s)).or_default().insert(ch, n);
    }
    out
}

/// Foydalanuvchining ovozlari: (tadbir, kalit, tanlov).
pub async fn arena_mine(db: &PgPool, account: Uuid) -> Vec<(String, String, String)> {
    sqlx::query_as("SELECT contest, slot, choice FROM arena_votes WHERE account_id = $1")
        .bind(account)
        .fetch_all(db)
        .await
        .unwrap_or_default()
}

/// Anime sahifasidagi "Forum" bo'limi: shu animega biriktirilgan mavzular.
pub async fn topics_for_title(db: &PgPool, title: i64, limit: i64) -> Vec<Topic> {
    sqlx::query(&format!(
        "SELECT {TOPIC_COLS} FROM {TOPIC_FROM} WHERE t.title_id = $1 AND t.deleted_at IS NULL ORDER BY t.last_post_at DESC LIMIT $2"
    ))
    .bind(title)
    .bind(limit)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(topic).collect())
    .unwrap_or_default()
}

/// Forum ro'yxati manbai: baza bo'lsa — undan, bo'lmasa — namuna (faqat o'qish).
pub async fn list(limit: i64) -> Vec<Topic> {
    match crate::db::get() {
        Some(db) => topics(db, limit).await,
        None => sample_topics(),
    }
}

// ── Namuna (bazasiz ishga tushirilganda) ────────────────────────────────────

fn sample_author(name: &str, level: u32) -> Author {
    Author { id: Uuid::nil(), username: name.to_string(), name: String::new(), avatar: None, level: level as i32, frame: None, frame_wide: false }
}

fn sample_time(iso: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(iso).map_or_else(|_| Utc::now(), |t| t.with_timezone(&Utc))
}

fn sample_board(k: crate::data::TopicKind) -> &'static str {
    use crate::data::TopicKind as K;
    match k {
        K::Discussion => "discussion",
        K::Spoiler => "spoiler",
        K::Versus => "versus",
        K::Recommendation => "recommendations",
        K::Manga => "manga",
        K::Dubbing => "dubbing",
        K::Event => "events",
        K::Creative => "creative",
        K::Offtop => "offtop",
        K::News => "news",
        K::Feedback => "feedback",
    }
}

/// Namunaviy mavzular (ID — tartib raqami, 1 dan).
pub fn sample_topics() -> Vec<Topic> {
    crate::community::forum_topics()
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let id = i as i64 + 1;
            Topic {
                id,
                board: sample_board(t.kind).to_string(),
                format: if t.kind == crate::data::TopicKind::Versus { Format::Poll } else { t.format },
                author: sample_author(t.author, t.level),
                title_id: t.anime.map(|a| a.0),
                title_name: t.anime.map(|a| a.1.to_string()).filter(|n| !n.is_empty()),
                subject: t.title.to_string(),
                body: t.excerpt.to_string(),
                spoiler: false,
                pinned: t.pinned,
                locked: t.locked,
                solved: matches!(t.format, Format::Question { solved: true }).then_some(id * 1000 + 2).filter(|_| t.replies >= 2),
                replies: t.replies as i32,
                views: t.views as i32,
                created_at: sample_time(&t.created_at),
                last_at: sample_time(&t.last_at),
                last_author: (t.replies > 0).then(|| t.last_author.to_string()),
                about: t.anime.filter(|a| !a.1.is_empty()).map(|a| ("anime".to_string(), a.1.to_string())),
            }
        })
        .collect()
}

pub fn sample_topic(id: i64) -> Option<Topic> {
    sample_topics().into_iter().find(|t| t.id == id)
}

/// Namunaviy postlar: birinchisi — muallifniki, keyin javoblar.
pub fn sample_posts(t: &Topic) -> Vec<Post> {
    let seed = crate::community::forum_topics().into_iter().nth(t.id as usize - 1);
    let replies = seed.as_ref().map(crate::community::forum_posts).unwrap_or_default();
    let op = Post {
        id: t.id * 1000,
        author: t.author.clone(),
        author_posts: crate::community::user_posts(&t.author.username) as i64,
        is_op: true,
        reply_to: None,
        body: t.body.clone(),
        likes: seed.map_or(0, |s| s.likes as i32),
        created_at: t.created_at,
        edited: false,
        deleted: false,
    };
    std::iter::once(op)
        .chain(replies.into_iter().enumerate().map(|(i, c)| Post {
            id: t.id * 1000 + 1 + i as i64,
            author: sample_author(c.author, c.level),
            author_posts: crate::community::user_posts(c.author) as i64,
            is_op: false,
            reply_to: None,
            body: c.body,
            likes: c.likes as i32,
            created_at: sample_time(&c.created_at),
            edited: false,
            deleted: false,
        }))
        .collect()
}

/// Namunaviy so'rovnoma (versus — sarlavhadagi ikki taraf).
pub fn sample_poll(t: &Topic) -> Vec<PollOption> {
    let Some(seed) = crate::community::forum_topics().into_iter().nth(t.id as usize - 1) else { return Vec::new() };
    if let Some(opts) = crate::community::forum_poll(seed.id) {
        return opts.iter().enumerate().map(|(i, (l, n))| PollOption { id: i as i64 + 1, label: l.to_string(), votes: *n as i32 }).collect();
    }
    match versus_sides(&t.subject) {
        Some((a, b)) => {
            let h = t.subject.bytes().fold(7u32, |a, b| a.wrapping_mul(33).wrapping_add(b as u32));
            let total = t.replies.max(0) as u32 * 9 + 140;
            let left = total * (38 + h % 25) / 100;
            vec![PollOption { id: 1, label: a, votes: left as i32 }, PollOption { id: 2, label: b, votes: (total - left) as i32 }]
        }
        None => Vec::new(),
    }
}

/// Versus sarlavhasidan ikki taraf: "Godjo yoki Sukuna — ..." / "Asta yoki Yuno: ..."
pub fn versus_sides(title: &str) -> Option<(String, String)> {
    let head = title.split([':', '—', '?']).next()?.trim();
    let (a, b) = head.split_once(" yoki ")?;
    let (a, b) = (a.trim(), b.trim());
    (!a.is_empty() && !b.is_empty() && a.chars().count() <= 80 && b.chars().count() <= 80).then(|| (a.to_string(), b.to_string()))
}

/// Haqiqiy bazada (lokal): `KAWAII_MANGA_TEST_DB=postgres://… cargo test forum -- --ignored`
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
        let id = Uuid::from_u128(0xf0f0_0000 + n);
        sqlx::query("INSERT INTO accounts (id, username, name) VALUES ($1, $2, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(format!("forum{n}"))
            .execute(db)
            .await
            .unwrap();
        id
    }

    #[test]
    fn notification_text_hides_spoilers() {
        let t = strip_tags("Oxirida <b>u</b> <span class=\"spoiler\">oʻladi</span> &amp; tamom");
        assert!(!t.contains("oʻladi"), "{t}");
        assert!(t.contains("[spoyler]") && t.contains("& tamom"), "{t}");
        assert_eq!(versus_sides("Godjo yoki Sukuna — kim kuchliroq?"), Some(("Godjo".into(), "Sukuna".into())));
        assert_eq!(versus_sides("Oddiy mavzu"), None);
    }

    #[tokio::test]
    #[ignore]
    async fn topics_posts_likes_polls_moderation() {
        let db = pool().await;
        let (a, b) = (account(&db, 1).await, account(&db, 2).await);
        sqlx::query("DELETE FROM forum_topics WHERE account_id IN ($1, $2)").bind(a).bind(b).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM notifications WHERE account_id IN ($1, $2)").bind(a).bind(b).execute(&db).await.unwrap();

        // Savol: mavzu + birinchi post, muallif kuzatadi
        let q = create(&db, a, NewTopic { board: "discussion", format: Format::Question { solved: false }, subject: "Frirenni qaysi tartibda?", refs: vec![Ref { kind: "anime".into(), ref_id: 973, name: "Parazit".into(), sub: String::new(), image: None, href: "/anime/973".into() }, Ref { kind: "character".into(), ref_id: 7241, name: "Maomao".into(), sub: String::new(), image: None, href: "/character/7241".into() }], body: "Qaysi biridan boshlash kerak?", spoiler: false, options: vec![] }).await.unwrap();
        let t = topic_by_id(&db, q).await.unwrap();
        assert_eq!((t.subject.as_str(), t.replies, t.title_id), ("Frirenni qaysi tartibda?", 0, Some(973)));
        assert_eq!(t.body, "Qaysi biridan boshlash kerak?");
        assert_eq!(t.about, Some(("anime".into(), "Parazit".into())));
        assert_eq!(refs(&db, q).await.iter().map(|r| r.kind.as_str()).collect::<Vec<_>>(), vec!["anime", "character"]);

        // Javob: hisoblagich, muallifga bildirishnoma, javob beruvchi ham kuzatadi
        let r = reply(&db, b, q, None, "Avval 1-fasl").await.unwrap();
        let t = topic_by_id(&db, q).await.unwrap();
        assert_eq!(t.replies, 1);
        assert_eq!(t.last_author.as_deref(), Some("forum2"));
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications WHERE account_id = $1 AND kind = 'forum_reply'").bind(a).fetch_one(&db).await.unwrap();
        assert_eq!(n, 1);
        let (posts_, total) = posts(&db, q, 1).await;
        assert_eq!((posts_.len(), total, posts_[0].is_op), (2, 2, true));
        // Boshqa mavzudagi postga javob — rad
        assert!(matches!(reply(&db, b, q, Some(999_999_999), "x").await, Err(Error::Bad(_))));

        // Layk (takror bosish soni oshirmaydi)
        assert_eq!(like(&db, a, r, true).await.unwrap(), (true, 1));
        assert_eq!(like(&db, a, r, true).await.unwrap(), (true, 1));
        assert_eq!(like(&db, a, r, false).await.unwrap(), (false, 0));

        // Eng yaxshi javob: faqat muallif; qayta bosilsa olinadi
        assert!(matches!(solve(&db, b, q, r, false).await, Err(Error::Forbidden)));
        assert_eq!(solve(&db, a, q, r, false).await.unwrap(), Some(r));
        assert!(matches!(topic_by_id(&db, q).await.unwrap().format, Format::Question { solved: true }));
        assert_eq!(solve(&db, a, q, r, false).await.unwrap(), None);

        // Tahrirlash: faqat o'ziniki
        assert!(matches!(edit_post(&db, a, r, "x").await, Err(Error::Forbidden)));
        edit_post(&db, b, r, "Avval 1-fasl, keyin maxsus qism").await.unwrap();
        assert!(post_by_id(&db, r).await.unwrap().edited);

        // So'rovnoma: ovoz o'zgartirilsa eski variantdan ayriladi
        let p = create(&db, a, NewTopic { board: "offtop", format: Format::Poll, subject: "Nima yeysiz?", refs: vec![], body: "Tanlang", spoiler: false, options: vec!["Somsa".into(), "Popkorn".into()] }).await.unwrap();
        let opts = poll(&db, p).await;
        assert_eq!(vote(&db, b, p, opts[0].id).await.unwrap(), vec![(opts[0].id, 1), (opts[1].id, 0)]);
        assert_eq!(vote(&db, b, p, opts[1].id).await.unwrap(), vec![(opts[0].id, 0), (opts[1].id, 1)]);
        assert_eq!(state(&db, b, p).await.1, Some(opts[1].id));

        // Shikoyat va moderatsiya: yopiq mavzuga javob yo'q, o'chirilgan mavzu ko'rinmaydi
        report(&db, a, r, "spam").await.unwrap();
        assert!(reports(&db).await.iter().any(|x| x.post_id == r));
        resolve_reports(&db, r).await.unwrap();
        assert!(!reports(&db).await.iter().any(|x| x.post_id == r));
        moderate(&db, q, "lock").await.unwrap();
        assert!(matches!(reply(&db, b, q, None, "x").await, Err(Error::Locked)));
        moderate(&db, q, "unlock").await.unwrap();
        assert_eq!(delete_post(&db, b, r, false).await.unwrap(), q);
        assert_eq!(topic_by_id(&db, q).await.unwrap().replies, 0);
        assert!(matches!(delete_post(&db, b, posts_[0].id, false).await, Err(Error::Forbidden)));
        delete_post(&db, a, posts_[0].id, false).await.unwrap();
        assert!(topic_by_id(&db, q).await.is_none());

        // Arena: bir kalitga bitta ovoz
        sqlx::query("DELETE FROM arena_votes WHERE contest = 'test'").execute(&db).await.unwrap();
        arena_vote(&db, a, "test", "anime", "/anime/1").await.unwrap();
        let c = arena_vote(&db, a, "test", "anime", "/anime/2").await.unwrap();
        assert_eq!((c.get("/anime/1"), c.get("/anime/2")), (None, Some(&1)));
    }
}
