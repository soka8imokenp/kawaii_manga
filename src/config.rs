//! Sozlamalar. Fayl: `KAWAII_MANGA_ENV_FILE` (serverda `/etc/kawaii-manga/env`), bo'lmasa `.env` (bo'lmasa ham
//! ishlaydi — standart qiymatlar). Maxfiy qiymatlar faqat shu faylda (KAWAII_STANDARD §8).

use anyhow::Result;

pub struct Config {
    /// Tinglanadigan manzil. Standart bo'yicha faqat `127.0.0.1` — tashqariga nginx orqali (KAWAII_STANDARD §3).
    pub bind: String,
    /// Kawaii API manzili (anime ma'lumotlari)
    pub api_url: String,
    /// Kawaii ID (kirish, JWT ochiq kaliti)
    pub id_url: String,
    /// Faqat kompyuterda sinash uchun: `/dev/login` — Kawaii ID token'ini qo'lda kiritib localhost'da "kirish"
    /// (`.kawaii.uz` cookie localhost'ga kelmaydi). Serverda hech qachon yoqilmaydi.
    pub dev_login: bool,
    /// Saytning o'z manzili (qaytish havolalari uchun). Standart — `https://manga.kawaii.uz`; kompyuterda
    /// `http://localhost:8510`.
    pub site_url: String,
    /// Kawaii ID'dagi servis (`kawaii-id service-add …`) va uning kaliti. Sayt `kawaii.uz` dan tashqarida bo'lsa
    /// (kompyuterda), kirish shu orqali — bir martalik kod almashish (`/auth/callback`).
    pub id_service: Option<String>,
    pub id_secret: Option<String>,
    /// Saytning o'z bazasi (`postgres://kawaii_manga:…@127.0.0.1/kawaii-manga`)
    pub database_url: Option<String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let file = std::env::var("KAWAII_MANGA_ENV_FILE").unwrap_or_else(|_| ".env".into());
        match dotenvy::from_path(&file) {
            Ok(()) => {}
            Err(e) if e.not_found() => {}
            Err(e) => anyhow::bail!("{file} o'qilmadi: {e}"),
        }
        Ok(Self {
            // `BIND` bo'lmasa: platforma bergan `PORT` (Vercel va shunga o'xshashlar — faqat shu portga ulanadi),
            // bo'lmasa — kompyuterdagi standart
            bind: std::env::var("BIND").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| match std::env::var("PORT") {
                Ok(p) if p.parse::<u16>().is_ok() => format!("0.0.0.0:{p}"),
                _ => "127.0.0.1:8510".into(),
            }),
            api_url: std::env::var("API_URL").unwrap_or_else(|_| "https://api.kawaii.uz/v1".into()),
            id_url: std::env::var("KAWAII_ID_URL").unwrap_or_else(|_| "https://id.kawaii.uz".into()),
            dev_login: std::env::var("KAWAII_DEV_LOGIN").is_ok_and(|v| v == "1"),
            site_url: std::env::var("SITE_URL").unwrap_or_else(|_| "https://manga.kawaii.uz".into()).trim_end_matches('/').to_string(),
            id_service: std::env::var("KAWAII_ID_SERVICE").ok().filter(|v| !v.trim().is_empty()),
            id_secret: std::env::var("KAWAII_ID_SERVICE_SECRET").ok().filter(|v| !v.trim().is_empty()),
            database_url: std::env::var("DATABASE_URL").ok().filter(|v| !v.trim().is_empty()),
        })
    }
}
