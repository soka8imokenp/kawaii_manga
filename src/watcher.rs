//! Fon ishi: fandubga yangi ovoz qo'shilsa (kawaii-api `GET /voices/recent`), shu fandubning qo'ng'iroqchasini
//! yoqqan foydalanuvchilarga bildirishnoma.
//!
//! Kursor (`worker_state.voices`) — oxirgi ko'rilgan voqea. Birinchi ishga tushishda eng oxirgisidan boshlanadi
//! (eski ovozlar uchun bildirishnoma yuborilmaydi). Qayta ishlash xavfsiz: `notifications (account, kind, ref)`
//! UNIQUE — bir voqea bir odamga bir marta (KAWAII_STANDARD §13).

use std::time::Duration;

use sqlx::PgPool;
use uuid::Uuid;

use crate::{api, social};

const KEY: &str = "voices";
const EVERY: Duration = Duration::from_secs(60);

pub fn spawn() {
    tokio::spawn(async {
        // Server ishga tushishi bilan emas — biroz keyin (kawaii-api ham qayta ishga tushayotgan bo'lishi mumkin)
        tokio::time::sleep(Duration::from_secs(10)).await;
        loop {
            if let Some(db) = crate::db::get() {
                if let Err(e) = tick(db).await {
                    tracing::warn!("ovozlar kuzatuvchisi: {e}");
                }
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}

async fn tick(db: &PgPool) -> anyhow::Result<()> {
    let cursor: Option<i64> = sqlx::query_scalar("SELECT value FROM worker_state WHERE key = $1").bind(KEY).fetch_optional(db).await?;
    let Some(mut cursor) = cursor else {
        // Birinchi marta: eng oxirgi voqeani kursor qilamiz
        let latest = api::get().recent_voices(None, None, 1).await.map_err(|e| anyhow::anyhow!("{e}"))?;
        let id = latest.data.first().map_or(0, |v| v.id);
        save(db, id).await?;
        return Ok(());
    };
    // Bir martada ko'pi bilan 5 sahifa (500 voqea) — qolgani keyingi daqiqada
    for _ in 0..5 {
        let page = api::get().recent_voices(Some(cursor), None, 100).await.map_err(|e| anyhow::anyhow!("{e}"))?;
        if page.data.is_empty() {
            break;
        }
        for v in &page.data {
            deliver(db, v).await?;
            cursor = cursor.max(v.id);
        }
        save(db, cursor).await?;
        if page.data.len() < 100 {
            break;
        }
    }
    Ok(())
}

async fn deliver(db: &PgPool, v: &api::Voice) -> anyhow::Result<()> {
    let people: Vec<Uuid> = sqlx::query_scalar("SELECT account_id FROM fandub_bells WHERE fandub_id = $1")
        .bind(v.fandub.id)
        .fetch_all(db)
        .await?;
    if people.is_empty() {
        return Ok(());
    }
    let data = serde_json::json!({
        "fandub": v.fandub.name,
        "fandub_slug": v.fandub.slug,
        "title": v.title.title,
        "title_id": v.title.id,
        "episode": v.episode.number,
        "poster": v.title.poster.as_ref().and_then(|p| p.small()).map(|i| i.url.clone()),
    });
    let reference = format!("voice:{}", v.id);
    for who in people {
        social::notify(db, who, "fandub_voice", &reference, data.clone()).await?;
    }
    Ok(())
}

async fn save(db: &PgPool, id: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO worker_state (key, value) VALUES ($1, $2)
         ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
    )
    .bind(KEY)
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}
