//! Asar turlari: manga (Yaponiya), manhwa (Koreya), manhua (Xitoy) va ranobe (yengil roman).
//!
//! kawaii-api'da hammasi `kind=manga`: ranobe — `format=NOVEL`, manhwa va manhua alohida format emas, faqat
//! mamlakati bilan ajraladi (`country=KR` / `CN`). Shu yerda sayt turi ↔ API so'rovi bir joyda.

use crate::api::{Card, Title};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Manga,
    Manhwa,
    Manhua,
    Ranobe,
}

pub const ALL: [Kind; 4] = [Kind::Manga, Kind::Manhwa, Kind::Manhua, Kind::Ranobe];

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Manga => "manga",
            Kind::Manhwa => "manhwa",
            Kind::Manhua => "manhua",
            Kind::Ranobe => "ranobe",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Manga => "Manga",
            Kind::Manhwa => "Manhwa",
            Kind::Manhua => "Manhua",
            Kind::Ranobe => "Ranobe",
        }
    }

    /// Ko'plikda, sarlavhalar uchun: "Mangalar", "Ranobelar".
    pub fn plural(self) -> &'static str {
        match self {
            Kind::Manga => "Mangalar",
            Kind::Manhwa => "Manhwalar",
            Kind::Manhua => "Manhualar",
            Kind::Ranobe => "Ranobelar",
        }
    }

    pub fn parse(v: &str) -> Option<Kind> {
        ALL.into_iter().find(|k| k.key().eq_ignore_ascii_case(v))
    }

    /// kawaii-api `GET /titles` juftliklari (`kind=manga` dan tashqari).
    pub fn api_pairs(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Kind::Manga => &[("format", "MANGA,ONE_SHOT"), ("country", "JP")],
            Kind::Manhwa => &[("country", "KR")],
            Kind::Manhua => &[("country", "CN")],
            Kind::Ranobe => &[("format", "NOVEL")],
        }
    }

    /// To'liq asar ma'lumotidan (mamlakat bor).
    pub fn of(t: &Title) -> Kind {
        if t.format.as_deref() == Some("NOVEL") {
            return Kind::Ranobe;
        }
        match t.country.as_deref() {
            Some("KR") => Kind::Manhwa,
            Some("CN" | "TW") => Kind::Manhua,
            _ => Kind::Manga,
        }
    }

    /// Kartochkadan (ro'yxatlarda mamlakat kelmaydi — faqat ranobe ajraladi).
    pub fn of_card(c: &Card) -> Kind {
        if c.format.as_deref() == Some("NOVEL") { Kind::Ranobe } else { Kind::Manga }
    }

    /// O'qish birligi: ranobe'da ham bob, lekin matn.
    pub fn is_text(self) -> bool {
        self == Kind::Ranobe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip() {
        for k in ALL {
            assert_eq!(Kind::parse(k.key()), Some(k));
        }
        assert_eq!(Kind::parse("anime"), None);
    }

    #[test]
    fn kind_from_title() {
        let mut t = Title { format: Some("MANGA".into()), country: Some("KR".into()), ..Default::default() };
        assert_eq!(Kind::of(&t), Kind::Manhwa);
        t.country = Some("JP".into());
        assert_eq!(Kind::of(&t), Kind::Manga);
        t.format = Some("NOVEL".into());
        assert_eq!(Kind::of(&t), Kind::Ranobe);
    }
}
