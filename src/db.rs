//! Saytning o'z bazasi (`kawaii-manga`, KAWAII_STANDARD §5): foydalanuvchi faoliyati — saqlanganlar, sevimlilar,
//! izohlar, sharhlar, fandub qo'ng'iroqchalari, bildirishnomalar. Anime ma'lumoti bu yerda yo'q (kawaii-api).
//!
//! `DATABASE_URL` bo'lmasa sayt baribir ishlaydi: hamjamiyat bo'limlari bo'sh, yozish "vaqtincha ishlamaydi".

use std::sync::OnceLock;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

use crate::auth::Claims;

static POOL: OnceLock<PgPool> = OnceLock::new();

/// Ulanadi va migratsiyalarni bajaradi (`migrations/`). Xato bo'lsa — sayt bazasiz ishlaydi (logda xato).
pub async fn init(url: Option<&str>) {
    let Some(url) = url else {
        tracing::warn!("DATABASE_URL yo'q — izohlar, sharhlar va saqlanganlar o'chiq");
        return;
    };
    let pool = match PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(url)
        .await
    {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("Bazaga ulanib bo'lmadi: {e}");
            return;
        }
    };
    if let Err(e) = sqlx::migrate!("./migrations").run(&pool).await {
        tracing::error!("Migratsiya: {e}");
        return;
    }
    let _ = POOL.set(pool);
}

pub fn get() -> Option<&'static PgPool> {
    POOL.get()
}

/// Muallif nusxasini yangilaydi (ism, avatar, daraja — JWT'dan). Har yozishdan oldin.
pub async fn touch_account(db: &PgPool, c: &Claims) -> sqlx::Result<Uuid> {
    sqlx::query(
        "INSERT INTO accounts (id, username, name, avatar, level, frame, frame_wide) VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (id) DO UPDATE SET username = EXCLUDED.username, name = EXCLUDED.name, avatar = EXCLUDED.avatar,
             level = EXCLUDED.level, frame = EXCLUDED.frame, frame_wide = EXCLUDED.frame_wide, updated_at = now()
         WHERE (accounts.username, accounts.name, accounts.avatar, accounts.level, accounts.frame, accounts.frame_wide)
               IS DISTINCT FROM (EXCLUDED.username, EXCLUDED.name, EXCLUDED.avatar, EXCLUDED.level, EXCLUDED.frame, EXCLUDED.frame_wide)",
    )
    .bind(c.sub)
    .bind(&c.usr)
    .bind(&c.name)
    .bind(&c.avatar)
    .bind(c.lvl)
    .bind(Some(c.frm.as_str()).filter(|f| f.starts_with("https://")))
    .bind(c.fw)
    .execute(db)
    .await?;
    Ok(c.sub)
}
