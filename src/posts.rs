//! Fandub postlari bazada (`migrations/0007_fandub_posts.sql`): matn, biriktirilganlar, so'rovnoma, layklar,
//! izohlar, qadash. Yozish huquqini `views::posts` tekshiradi (kawaii-api a'zolari); bu yerda — faqat ma'lumot.

use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::forum::Ref;
use crate::social::{self, Author};

/// Fandub sahifasida bir martada nechta post
pub const PAGE: i64 = 10;

/// Fandub nusxasi (ro'yxatlarda — kawaii-api'ni so'ramaslik uchun)
#[derive(Clone)]
pub struct Fandub {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub logo: Option<String>,
    pub banner: Option<String>,
}

pub struct Post {
    pub id: i64,
    pub fandub: Fandub,
    pub author: Author,
    pub body: String,
    pub refs: Vec<Ref>,
    pub poll: Vec<crate::forum::PollOption>,
    pub pinned: bool,
    pub likes: i32,
    pub comments: i32,
    pub created_at: DateTime<Utc>,
    pub edited: bool,
}

pub struct Comment {
    pub id: i64,
    pub author: Author,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

const COLS: &str = "p.id, p.fandub_id, p.fandub_slug, p.fandub_name, p.fandub_logo, p.fandub_banner, p.body, p.refs, p.pinned, p.likes_count,
    p.comments_count, p.created_at, p.edited_at IS NOT NULL AS edited,
    a.id AS account_id, a.username, a.name, a.avatar, a.level, a.frame, a.frame_wide";

fn post(r: &sqlx::postgres::PgRow) -> Post {
    let refs: serde_json::Value = r.get("refs");
    Post {
        id: r.get("id"),
        fandub: Fandub { id: r.get("fandub_id"), slug: r.get("fandub_slug"), name: r.get("fandub_name"), logo: r.get("fandub_logo"), banner: r.get("fandub_banner") },
        author: social::author(r),
        body: r.get("body"),
        refs: serde_json::from_value(refs).unwrap_or_default(),
        poll: Vec::new(),
        pinned: r.get("pinned"),
        likes: r.get("likes_count"),
        comments: r.get("comments_count"),
        created_at: r.get("created_at"),
        edited: r.get("edited"),
    }
}

/// So'rovnoma variantlarini postlarga qo'shadi (bitta so'rov)
async fn with_polls(db: &PgPool, mut list: Vec<Post>) -> Vec<Post> {
    let ids: Vec<i64> = list.iter().map(|p| p.id).collect();
    if ids.is_empty() {
        return list;
    }
    let rows = sqlx::query("SELECT id, post_id, label, votes_count FROM fandub_post_options WHERE post_id = ANY($1) ORDER BY post_id, position")
        .bind(&ids)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    for r in rows {
        let pid: i64 = r.get("post_id");
        if let Some(p) = list.iter_mut().find(|p| p.id == pid) {
            p.poll.push(crate::forum::PollOption { id: r.get("id"), label: r.get("label"), votes: r.get("votes_count") });
        }
    }
    list
}

/// Fandub postlari: qadalgani oldin, keyin yangisidan; `before` — shu ID'dan eskilari (cheksiz ro'yxat).
pub async fn for_fandub(db: &PgPool, fandub: i64, before: Option<i64>) -> Vec<Post> {
    let list = sqlx::query(&format!(
        "SELECT {COLS} FROM fandub_posts p JOIN accounts a ON a.id = p.account_id
         WHERE p.fandub_id = $1 AND p.deleted_at IS NULL AND ($2::bigint IS NULL OR (p.id < $2 AND NOT p.pinned))
         ORDER BY ($2::bigint IS NULL AND p.pinned) DESC, p.id DESC LIMIT $3"
    ))
    .bind(fandub)
    .bind(before)
    .bind(PAGE)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(post).collect())
    .unwrap_or_else(|e| {
        tracing::error!("postlar: {e}");
        Vec::new()
    });
    with_polls(db, list).await
}

pub async fn count(db: &PgPool, fandub: i64) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM fandub_posts WHERE fandub_id = $1 AND deleted_at IS NULL")
        .bind(fandub)
        .fetch_one(db)
        .await
        .unwrap_or(0)
}

/// Bosh sahifa: `fandubs` bo'sh bo'lsa — hamma fandublarning so'nggi postlari, bo'lmasa — faqat shularniki.
pub async fn recent(db: &PgPool, fandubs: Option<&[i64]>, limit: i64) -> Vec<Post> {
    let list = sqlx::query(&format!(
        "SELECT {COLS} FROM fandub_posts p JOIN accounts a ON a.id = p.account_id
         WHERE p.deleted_at IS NULL AND ($1::bigint[] IS NULL OR p.fandub_id = ANY($1)) ORDER BY p.id DESC LIMIT $2"
    ))
    .bind(fandubs)
    .bind(limit)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(post).collect())
    .unwrap_or_default();
    with_polls(db, list).await
}

pub async fn by_id(db: &PgPool, id: i64) -> Option<Post> {
    let p = sqlx::query(&format!("SELECT {COLS} FROM fandub_posts p JOIN accounts a ON a.id = p.account_id WHERE p.id = $1 AND p.deleted_at IS NULL"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| post(&r))?;
    with_polls(db, vec![p]).await.pop()
}

/// Post qaysi fandubniki (huquq tekshiruvi uchun) va muallifi
pub async fn owner(db: &PgPool, id: i64) -> Option<(Fandub, Uuid)> {
    sqlx::query("SELECT fandub_id, fandub_slug, fandub_name, fandub_logo, fandub_banner, account_id FROM fandub_posts WHERE id = $1 AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| (Fandub { id: r.get("fandub_id"), slug: r.get("fandub_slug"), name: r.get("fandub_name"), logo: r.get("fandub_logo"), banner: r.get("fandub_banner") }, r.get("account_id")))
}

/// Yangi post (+ so'rovnoma variantlari); qo'ng'iroqchani yoqqanlarga bildirishnoma.
pub async fn create(db: &PgPool, account: Uuid, f: &Fandub, body: &str, refs: &[Ref], options: &[String]) -> sqlx::Result<i64> {
    let mut tx = db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO fandub_posts (fandub_id, fandub_slug, fandub_name, fandub_logo, fandub_banner, account_id, body, refs)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
    )
    .bind(f.id)
    .bind(&f.slug)
    .bind(&f.name)
    .bind(&f.logo)
    .bind(&f.banner)
    .bind(account)
    .bind(body)
    .bind(serde_json::to_value(refs).unwrap_or_default())
    .fetch_one(&mut *tx)
    .await?;
    for (i, o) in options.iter().enumerate() {
        sqlx::query("INSERT INTO fandub_post_options (post_id, position, label) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(i as i16)
            .bind(o)
            .execute(&mut *tx)
            .await?;
    }
    let data = serde_json::json!({
        "post_id": id,
        "fandub": f.name,
        "slug": f.slug,
        "fandub_id": f.id,
        "logo": f.logo,
        "excerpt": social::excerpt(&crate::forum::strip_tags(body), 120),
    });
    sqlx::query(
        "INSERT INTO notifications (account_id, kind, ref, data)
         SELECT account_id, 'fandub_post', $2, $3 FROM fandub_bells WHERE fandub_id = $1 AND account_id <> $4
         ON CONFLICT DO NOTHING",
    )
    .bind(f.id)
    .bind(format!("post:{id}"))
    .bind(data)
    .bind(account)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn edit(db: &PgPool, id: i64, body: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE fandub_posts SET body = $2, edited_at = now() WHERE id = $1 AND deleted_at IS NULL").bind(id).bind(body).execute(db).await?;
    Ok(())
}

pub async fn delete(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE fandub_posts SET deleted_at = now(), pinned = FALSE WHERE id = $1").bind(id).execute(db).await?;
    Ok(())
}

/// Qadash: fandubda bitta — oldingisi olinadi. Qayta bosilsa — olinadi. → hozirgi holat
pub async fn pin(db: &PgPool, id: i64, fandub: i64) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let was: bool = sqlx::query_scalar("SELECT pinned FROM fandub_posts WHERE id = $1").bind(id).fetch_one(&mut *tx).await?;
    sqlx::query("UPDATE fandub_posts SET pinned = FALSE WHERE fandub_id = $1 AND pinned").bind(fandub).execute(&mut *tx).await?;
    if !was {
        sqlx::query("UPDATE fandub_posts SET pinned = TRUE WHERE id = $1").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(!was)
}

pub async fn like(db: &PgPool, account: Uuid, id: i64, on: bool) -> sqlx::Result<(bool, i32)> {
    social::like(db, "fandub_posts", "fandub_post_likes", "post_id", account, id, on).await
}

/// So'rovnomada ovoz (o'zgartirsa bo'ladi) → variantlar ovozlari; variant shu postniki bo'lmasa — `None`.
pub async fn vote(db: &PgPool, account: Uuid, post: i64, option: i64) -> sqlx::Result<Option<Vec<(i64, i32)>>> {
    let mut tx = db.begin().await?;
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM fandub_post_options o JOIN fandub_posts p ON p.id = o.post_id WHERE o.id = $1 AND o.post_id = $2 AND p.deleted_at IS NULL)",
    )
    .bind(option)
    .bind(post)
    .fetch_one(&mut *tx)
    .await?;
    if !ok {
        return Ok(None);
    }
    let prev: Option<i64> = sqlx::query_scalar("SELECT option_id FROM fandub_post_votes WHERE post_id = $1 AND account_id = $2 FOR UPDATE")
        .bind(post)
        .bind(account)
        .fetch_optional(&mut *tx)
        .await?;
    if prev != Some(option) {
        if let Some(p) = prev {
            sqlx::query("UPDATE fandub_post_options SET votes_count = greatest(votes_count - 1, 0) WHERE id = $1").bind(p).execute(&mut *tx).await?;
        }
        sqlx::query(
            "INSERT INTO fandub_post_votes (post_id, account_id, option_id) VALUES ($1, $2, $3)
             ON CONFLICT (post_id, account_id) DO UPDATE SET option_id = EXCLUDED.option_id, created_at = now()",
        )
        .bind(post)
        .bind(account)
        .bind(option)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE fandub_post_options SET votes_count = votes_count + 1 WHERE id = $1").bind(option).execute(&mut *tx).await?;
    }
    let counts: Vec<(i64, i32)> = sqlx::query_as("SELECT id, votes_count FROM fandub_post_options WHERE post_id = $1 ORDER BY position")
        .bind(post)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(counts))
}

/// Shaxsiy holat: yoqtirilgan postlar va so'rovnomadagi ovozlar (post → variant)
pub async fn state(db: &PgPool, account: Uuid, ids: &[i64]) -> (Vec<i64>, Vec<(i64, i64)>) {
    let liked = sqlx::query_scalar("SELECT post_id FROM fandub_post_likes WHERE account_id = $1 AND post_id = ANY($2)").bind(account).bind(ids);
    let votes = sqlx::query_as("SELECT post_id, option_id FROM fandub_post_votes WHERE account_id = $1 AND post_id = ANY($2)").bind(account).bind(ids);
    let (l, v) = tokio::join!(liked.fetch_all(db), votes.fetch_all(db));
    (l.unwrap_or_default(), v.unwrap_or_default())
}

const COMMENT_COLS: &str = "c.id, c.body, c.created_at, a.id AS account_id, a.username, a.name, a.avatar, a.level, a.frame, a.frame_wide";

pub async fn comments(db: &PgPool, post: i64) -> Vec<Comment> {
    sqlx::query(&format!(
        "SELECT {COMMENT_COLS} FROM fandub_post_comments c JOIN accounts a ON a.id = c.account_id
         WHERE c.post_id = $1 AND c.deleted_at IS NULL ORDER BY c.id LIMIT 200"
    ))
    .bind(post)
    .fetch_all(db)
    .await
    .map(|rows| rows.iter().map(|r| Comment { id: r.get("id"), author: social::author(r), body: r.get("body"), created_at: r.get("created_at") }).collect())
    .unwrap_or_default()
}

pub async fn add_comment(db: &PgPool, account: Uuid, post: i64, body: &str) -> sqlx::Result<Option<i64>> {
    let mut tx = db.begin().await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM fandub_posts WHERE id = $1 AND deleted_at IS NULL)").bind(post).fetch_one(&mut *tx).await?;
    if !exists {
        return Ok(None);
    }
    let id: i64 = sqlx::query_scalar("INSERT INTO fandub_post_comments (post_id, account_id, body) VALUES ($1, $2, $3) RETURNING id")
        .bind(post)
        .bind(account)
        .bind(body)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("UPDATE fandub_posts SET comments_count = comments_count + 1 WHERE id = $1").bind(post).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(id))
}

pub async fn comment_by_id(db: &PgPool, id: i64) -> Option<Comment> {
    sqlx::query(&format!("SELECT {COMMENT_COLS} FROM fandub_post_comments c JOIN accounts a ON a.id = c.account_id WHERE c.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|r| Comment { id: r.get("id"), author: social::author(&r), body: r.get("body"), created_at: r.get("created_at") })
}

/// Izohni o'chirish: muallif yoki post egasi fandub boshqaruvchisi (`manager`). → post ID'si
pub async fn delete_comment(db: &PgPool, account: Uuid, id: i64, manager_of: impl Fn(i64) -> bool) -> sqlx::Result<Option<i64>> {
    let row: Option<(i64, Uuid, i64)> = sqlx::query_as(
        "SELECT c.post_id, c.account_id, p.fandub_id FROM fandub_post_comments c JOIN fandub_posts p ON p.id = c.post_id WHERE c.id = $1 AND c.deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((post, owner, fandub)) = row else { return Ok(None) };
    if owner != account && !manager_of(fandub) {
        return Ok(None);
    }
    sqlx::query("UPDATE fandub_post_comments SET deleted_at = now() WHERE id = $1").bind(id).execute(db).await?;
    sqlx::query("UPDATE fandub_posts SET comments_count = greatest(comments_count - 1, 0) WHERE id = $1").bind(post).execute(db).await?;
    Ok(Some(post))
}

/// Flud cheklovi: post — soatiga 10 tadan, izoh — daqiqada 6 tadan ko'p emas
pub async fn too_fast(db: &PgPool, account: Uuid, post: bool) -> bool {
    let sql = if post {
        "SELECT count(*) >= 10 FROM fandub_posts WHERE account_id = $1 AND created_at > now() - interval '1 hour'"
    } else {
        "SELECT count(*) >= 6 FROM fandub_post_comments WHERE account_id = $1 AND created_at > now() - interval '1 minute'"
    };
    sqlx::query_scalar(sql).bind(account).fetch_one(db).await.unwrap_or(false)
}

/// Haqiqiy bazada (lokal): `KAWAII_MANGA_TEST_DB=postgres://… cargo test posts -- --ignored`
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn posts_likes_polls_comments_pin() {
        let db = PgPool::connect(&std::env::var("KAWAII_MANGA_TEST_DB").expect("KAWAII_MANGA_TEST_DB")).await.unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        let (a, b) = (Uuid::from_u128(0xfd00_0001), Uuid::from_u128(0xfd00_0002));
        for (id, n) in [(a, "lead"), (b, "fan")] {
            sqlx::query("INSERT INTO accounts (id, username, name) VALUES ($1, $2, $2) ON CONFLICT DO NOTHING").bind(id).bind(n).execute(&db).await.unwrap();
        }
        let f = Fandub { id: 990_001, slug: "test-fd".into(), name: "Test FD".into(), logo: None, banner: None };
        sqlx::query("DELETE FROM fandub_posts WHERE fandub_id = $1").bind(f.id).execute(&db).await.unwrap();
        sqlx::query("DELETE FROM notifications WHERE account_id = $1 AND kind = 'fandub_post'").bind(b).execute(&db).await.unwrap();
        sqlx::query("INSERT INTO fandub_bells (account_id, fandub_id) VALUES ($1, $2) ON CONFLICT DO NOTHING").bind(b).bind(f.id).execute(&db).await.unwrap();

        let r = Ref { kind: "anime".into(), ref_id: 973, name: "Parazit".into(), sub: String::new(), image: None, href: "/anime/973".into() };
        let p1 = create(&db, a, &f, "12-epizod tayyor!", std::slice::from_ref(&r), &[]).await.unwrap();
        let p2 = create(&db, a, &f, "Keyingi loyiha? <span class=\"spoiler\">Berserk</span>", &[], &["A".into(), "B".into()]).await.unwrap();
        // Bildirishnomada spoyler ochilmaydi
        let ex: String = sqlx::query_scalar("SELECT data->>'excerpt' FROM notifications WHERE account_id = $1 AND ref = $2").bind(b).bind(format!("post:{p2}")).fetch_one(&db).await.unwrap();
        assert!(!ex.contains("Berserk"), "{ex}");
        // Qo'ng'iroqchani yoqqan muxlisga bildirishnoma
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications WHERE account_id = $1 AND kind = 'fandub_post'").bind(b).fetch_one(&db).await.unwrap();
        assert_eq!(n, 2);

        // Ro'yxat: yangisi oldin; qadalgani eng tepada
        assert_eq!(for_fandub(&db, f.id, None).await.iter().map(|p| p.id).collect::<Vec<_>>(), vec![p2, p1]);
        assert!(pin(&db, p1, f.id).await.unwrap());
        let list = for_fandub(&db, f.id, None).await;
        assert_eq!((list[0].id, list[0].pinned, list[0].refs[0].ref_id), (p1, true, 973));
        assert!(pin(&db, p2, f.id).await.unwrap());
        assert!(!by_id(&db, p1).await.unwrap().pinned);

        // Layk, ovoz (o'zgartirish), izoh
        assert_eq!(like(&db, b, p1, true).await.unwrap(), (true, 1));
        let opts = by_id(&db, p2).await.unwrap().poll;
        assert_eq!(vote(&db, b, p2, opts[0].id).await.unwrap(), Some(vec![(opts[0].id, 1), (opts[1].id, 0)]));
        assert_eq!(vote(&db, b, p2, opts[1].id).await.unwrap(), Some(vec![(opts[0].id, 0), (opts[1].id, 1)]));
        assert_eq!(vote(&db, b, p1, opts[0].id).await.unwrap(), None);
        assert_eq!(state(&db, b, &[p1, p2]).await, (vec![p1], vec![(p2, opts[1].id)]));
        let c = add_comment(&db, b, p1, "Rahmat!").await.unwrap().unwrap();
        assert_eq!(by_id(&db, p1).await.unwrap().comments, 1);
        assert_eq!(delete_comment(&db, a, c, |_| false).await.unwrap(), None);
        assert_eq!(delete_comment(&db, b, c, |_| false).await.unwrap(), Some(p1));
        assert_eq!(by_id(&db, p1).await.unwrap().comments, 0);

        // Bosh sahifa: faqat obuna bo'lingan fandublar
        assert!(recent(&db, Some(&[f.id]), 10).await.iter().all(|p| p.fandub.id == f.id));
        assert!(recent(&db, Some(&[1]), 10).await.iter().all(|p| p.fandub.id != f.id));
        delete(&db, p2).await.unwrap();
        assert!(by_id(&db, p2).await.is_none());
        sqlx::query("DELETE FROM fandub_posts WHERE fandub_id = $1").bind(f.id).execute(&db).await.unwrap();
    }
}
