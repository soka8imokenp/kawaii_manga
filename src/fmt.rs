//! Matn formatlash: nisbiy vaqt ("3 kun oldin") va raqamlar ("28 302").

use chrono::{DateTime, FixedOffset, Utc};

/// RFC 3339 vaqtni hozirga nisbatan o'zbekcha yozadi. O'qib bo'lmasa — bo'sh qator.
pub fn ago(iso: &str) -> String {
    match DateTime::parse_from_rfc3339(iso) {
        Ok(t) => ago_from(t, Utc::now()),
        Err(_) => String::new(),
    }
}

/// Bazadagi vaqt uchun ("3 kun oldin").
pub fn ago_dt(t: DateTime<Utc>) -> String {
    ago_from(t.fixed_offset(), Utc::now())
}

pub fn ago_from(t: DateTime<FixedOffset>, now: DateTime<Utc>) -> String {
    let s = (now - t.with_timezone(&Utc)).num_seconds();
    if s < 0 {
        return "hozirgina".into();
    }
    let (n, unit) = match s {
        0..60 => return "hozirgina".into(),
        60..3_600 => (s / 60, "daqiqa"),
        3_600..86_400 => (s / 3_600, "soat"),
        86_400..2_592_000 => (s / 86_400, "kun"),
        2_592_000..31_536_000 => (s / 2_592_000, "oy"),
        _ => (s / 31_536_000, "yil"),
    };
    format!("{n} {unit} oldin")
}

/// Minglik ajratuvchi — tor bo'shliq (o'zbek yozuvi): 28302 → "28 302".
pub fn num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 * 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time() {
        let now = DateTime::parse_from_rfc3339("2026-11-06T12:00:00+05:00")
            .unwrap()
            .with_timezone(&Utc);
        let t = |s: &str| ago_from(DateTime::parse_from_rfc3339(s).unwrap(), now);
        assert_eq!(t("2026-11-06T11:59:30+05:00"), "hozirgina");
        assert_eq!(t("2026-11-06T11:15:00+05:00"), "45 daqiqa oldin");
        assert_eq!(t("2026-11-06T02:00:00+05:00"), "10 soat oldin");
        assert_eq!(t("2026-11-03T12:00:00+05:00"), "3 kun oldin");
        assert_eq!(t("2026-05-20T07:56:12+00:00"), "5 oy oldin");
        assert_eq!(t("2024-10-01T00:00:00+00:00"), "2 yil oldin");
        assert_eq!(ago("noto'g'ri"), "");
    }

    #[test]
    fn numbers() {
        assert_eq!(num(7), "7");
        assert_eq!(num(1000), "1\u{202F}000");
        assert_eq!(num(28302), "28\u{202F}302");
        assert_eq!(num(1234567), "1\u{202F}234\u{202F}567");
    }
}

const MONTHS: [&str; 12] = [
    "yanvar", "fevral", "mart", "aprel", "may", "iyun", "iyul", "avgust", "sentyabr", "oktyabr",
    "noyabr", "dekabr",
];

/// `2020-10-03` → "3-oktyabr, 2020". Faqat yil yoki oy bo'lsa — borini. O'qib bo'lmasa — o'zi.
pub fn date(s: &str) -> String {
    let p: Vec<&str> = s.get(..10).unwrap_or(s).split('-').collect();
    let month = |m: &str| {
        m.parse::<usize>()
            .ok()
            .filter(|m| (1..=12).contains(m))
            .map(|m| MONTHS[m - 1])
    };
    match p.as_slice() {
        [y, m, d] => match (month(m), d.parse::<u32>()) {
            (Some(m), Ok(d)) => format!("{d}-{m}, {y}"),
            _ => s.to_string(),
        },
        [y, m] => month(m).map_or_else(|| s.to_string(), |m| format!("{m}, {y}")),
        _ => s.to_string(),
    }
}

/// Yuqori registrdagi API qiymatlari → o'zbekcha nom. Noma'lum qiymat o'zgarishsiz qaytadi.
pub fn label(group: &str, v: &str) -> String {
    let s = match (group, v) {
        ("format", "TV") => "TV serial",
        ("format", "TV_SHORT") => "Qisqa serial",
        ("format", "MOVIE") => "Film",
        ("format", "SPECIAL") => "Maxsus",
        ("format", "OVA") => "OVA",
        ("format", "ONA") => "ONA",
        ("format", "MUSIC") => "Musiqiy klip",
        ("format", "MANGA") => "Manga",
        ("format", "NOVEL") => "Ranobe",
        ("format", "ONE_SHOT") => "Bir boblik",
        ("status", "FINISHED") => "Tugallangan",
        ("status", "RELEASING") => "Davom etmoqda",
        ("status", "NOT_YET_RELEASED") => "Hali chiqmagan",
        ("status", "CANCELLED") => "Bekor qilingan",
        ("status", "HIATUS") => "Toʻxtab turibdi",
        ("season", "WINTER") => "Qish",
        ("season", "SPRING") => "Bahor",
        ("season", "SUMMER") => "Yoz",
        ("season", "FALL") => "Kuz",
        ("source", "ORIGINAL") => "Original",
        ("source", "MANGA") => "Manga",
        ("source", "LIGHT_NOVEL") => "Ranobe",
        ("source", "VISUAL_NOVEL") => "Vizual roman",
        ("source", "VIDEO_GAME") => "Video oʻyin",
        ("source", "NOVEL") => "Roman",
        ("source", "DOUJINSHI") => "Doujinshi",
        ("source", "ANIME") => "Anime",
        ("source", "WEB_NOVEL") => "Veb-roman",
        ("source", "LIVE_ACTION") => "Badiiy film",
        ("source", "GAME") => "Oʻyin",
        ("source", "COMIC") => "Komiks",
        ("source", "MULTIMEDIA_PROJECT") => "Multimedia loyiha",
        ("source", "PICTURE_BOOK") => "Rasmli kitob",
        ("source", "OTHER") => "Boshqa",
        ("relation", "PREQUEL") => "Oldingi qism",
        ("relation", "SEQUEL") => "Davomi",
        ("relation", "PARENT") => "Asosiy hikoya",
        ("relation", "SOURCE") => "Asl manba",
        ("relation", "ADAPTATION") => "Moslashtirish",
        ("relation", "SIDE_STORY") => "Yon hikoya",
        ("relation", "SPIN_OFF") => "Spin-off",
        ("relation", "ALTERNATIVE") => "Muqobil versiya",
        ("relation", "SUMMARY") => "Qisqacha",
        ("relation", "COMPILATION") => "Toʻplam",
        ("relation", "CONTAINS") => "Tarkibida",
        ("relation", "CHARACTER") => "Umumiy personajlar",
        ("relation", "OTHER") => "Boshqa",
        ("country", "JP") => "Yaponiya",
        ("country", "CN") => "Xitoy",
        ("country", "KR") => "Janubiy Koreya",
        ("country", "TW") => "Tayvan",
        ("country", "US") => "AQSH",
        ("role", "MAIN") => "Bosh qahramon",
        ("role", "SUPPORTING") => "Ikkinchi darajali",
        ("role", "BACKGROUND") => "Epizodik",
        ("studio", "studio") => "Studiya",
        ("studio", "producer") => "Prodyuser",
        ("studio", "licensor") => "Litsenziar",
        ("studio", "publisher") => "Nashriyot",
        ("work", "dub") => "Dublyaj",
        ("work", "voiceover") => "Ovozli tarjima",
        ("work", "sub") => "Subtitr",
        ("workstatus", "planned") => "Rejada",
        ("workstatus", "ongoing") => "Jarayonda",
        ("workstatus", "completed") => "Tugatilgan",
        ("workstatus", "dropped") => "Toʻxtatilgan",
        ("trailer", "trailer") => "Treyler",
        ("trailer", "teaser") => "Tizer",
        ("trailer", "pv") => "Promo-video",
        ("trailer", "cm") => "Reklama",
        ("trailer", "opening") => "Opening",
        ("trailer", "ending") => "Ending",
        ("img", "banner") => "Banner",
        ("img", "backdrop") => "Fon rasmi",
        ("img", "logo") => "Logo",
        ("lang", "Japanese") => "Yaponcha",
        ("lang", "English") => "Inglizcha",
        ("lang", "Russian") => "Ruscha",
        ("lang", "Korean") => "Koreyscha",
        ("lang", "Chinese") => "Xitoycha",
        ("lang", "French") => "Fransuzcha",
        ("lang", "German") => "Nemischa",
        ("lang", "Spanish") => "Ispancha",
        ("lang", "Portuguese") => "Portugalcha",
        ("lang", "Italian") => "Italyancha",
        ("lang", "Hindi") => "Hindcha",
        ("lang", "Indonesian") => "Indonezcha",
        ("lang", "Hungarian") => "Vengercha",
        ("lang", "Hebrew") => "Ivritcha",
        ("lang", "uz") => "Oʻzbekcha",
        ("lang", "en") => "Inglizcha",
        ("lang", "ru") => "Ruscha",
        ("lang", "ja") => "Yaponcha",
        ("lang", "ja-Latn") => "Romaji",
        ("lang", "ko") => "Koreyscha",
        ("lang", "zh") => "Xitoycha",
        ("lang", "ar") => "Arabcha",
        ("lang", "th") => "Taycha",
        ("lang", "und") => "Boshqa",
        ("fdkind", "team") => "Jamoa",
        ("fdkind", "solo") => "Yakka ovozchi",
        ("fdstatus", "active") => "Faol",
        ("fdstatus", "inactive") => "Nofaol",
        ("fdstatus", "closed") => "Yopilgan",
        ("member", "leader") => "Rahbar",
        ("member", "voice_actor") => "Ovoz aktyori",
        ("member", "translator") => "Tarjimon",
        ("member", "editor") => "Muharrir",
        ("member", "timer") => "Taymer",
        ("member", "sound_engineer") => "Ovoz muhandisi",
        ("member", "typesetter") => "Yozuvlar dizayneri",
        ("member", "moderator") => "Moderator",
        ("member", "designer") => "Dizayner",
        ("site", "telegram") => "Telegram",
        ("site", "youtube") => "YouTube",
        ("site", "instagram") => "Instagram",
        ("site", "tiktok") => "TikTok",
        ("site", "website") => "Veb-sayt",
        ("site", "vk") => "VKontakte",
        ("site", "discord") => "Discord",
        ("site", "boosty") => "Boosty",
        ("site", "patreon") => "Patreon",
        _ => return v.replace('_', " "),
    };
    s.to_string()
}

#[cfg(test)]
mod tests_date {
    use super::*;

    #[test]
    fn dates_and_labels() {
        assert_eq!(date("2020-10-03"), "3-oktyabr, 2020");
        assert_eq!(date("2021-03"), "mart, 2021");
        assert_eq!(date("2021"), "2021");
        assert_eq!(label("status", "RELEASING"), "Davom etmoqda");
        assert_eq!(label("relation", "NEW_KIND"), "NEW KIND");
    }
}

/// Qisman sana: (yil, oy, kun) — borini. `15-iyun, 1986` / `15-iyun` / `iyun, 1986` / `1986`.
pub fn partial_date(y: Option<i32>, m: Option<u32>, d: Option<u32>) -> Option<String> {
    let month = m
        .filter(|m| (1..=12).contains(m))
        .map(|m| MONTHS[m as usize - 1]);
    match (y, month, d.filter(|d| (1..=31).contains(d))) {
        (Some(y), Some(m), Some(d)) => Some(format!("{d}-{m}, {y}")),
        (None, Some(m), Some(d)) => Some(format!("{d}-{m}")),
        (Some(y), Some(m), None) => Some(format!("{m}, {y}")),
        (Some(y), None, _) => Some(y.to_string()),
        _ => None,
    }
}
