//! Yosh cheklovi: ecchi, kattalar uchun (`nsfw_flags`) va 18+ animelar sahifasi ochilishidan oldin ogohlantirish.
//!
//! Sahifa o'rniga serverda ogohlantirish chiziladi — poster, banner, rasmlar umuman yuborilmaydi. Tug'ilgan sana
//! (Steam'dagidek) va mas'uliyatni o'z zimmasiga olish tasdiqlangach, `POST /age` cookie qo'yadi va qaytaradi:
//! - `kawaii_age` — tug'ilgan yil (18 dan kichik bo'lsa — shu seansda bunday sahifalar yopiq);
//! - `kawaii_ok=1` — ogohlantirish qabul qilingan (seans davomida yoki "eslab qolish" bilan 24 soat).
//!
//! Ro'yxatlardagi (katalog, bog'liqlar) bunday animelar posteri xira ko'rsatiladi; `kawaii_ok` bo'lsa JS
//! xiralikni oladi (`html.age-ok`).

use axum::Form;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Datelike;
use maud::{Markup, html};
use serde::Deserialize;

use super::icons::icon;
use super::layout::{self, Meta};
use crate::api::{Card, Named, Title};

const COOKIE_AGE: &str = "kawaii_age";
const COOKIE_OK: &str = "kawaii_ok";
pub const ADULT_AGE: i32 = 18;
/// "Eslab qolish" — faqat 24 soat: ertasi kuni yana tasdiqlanadi
const DAY: u32 = 24 * 3600;
/// kawaii-api'dagi "Ecchi" janri
const ECCHI_GENRE: i64 = 96;

fn is_ecchi(genres: &[Named]) -> bool {
    genres.iter().any(|g| {
        g.id == ECCHI_GENRE
            || g.name.eq_ignore_ascii_case("echi")
            || g.name.eq_ignore_ascii_case("ecchi")
    })
}

/// Yosh chegarasi raqami: "R+ - Mild Nudity" → 18 (R+), "R (17+ …)" → 17, "18+" → 18.
fn age_limit(rating: &str) -> u32 {
    let r = rating.trim_start();
    if r.starts_with("R+") || r.starts_with("Rx") {
        return 18;
    }
    r.chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// Nega cheklangan (bo'sh bo'lsa — cheklov yo'q).
pub fn reasons(t: &Title) -> Vec<&'static str> {
    let mut r = Vec::new();
    if is_ecchi(&t.genres) || t.nsfw_flags.iter().any(|f| f == "ecchi") {
        r.push("Ecchi — uyatli, ochiq-sochiq sahnalar");
    }
    if t.age_rating.as_deref().is_some_and(|a| age_limit(a) >= 18) {
        r.push("18+ yosh chegarasi");
    }
    if t.nsfw_flags.iter().any(|f| f != "ecchi") {
        r.push("Kattalar uchun kontent");
    }
    r
}

/// Ro'yxat kartochkasi xira ko'rsatilsinmi (kartochkada faqat janrlar bor).
pub fn sensitive_card(c: &Card) -> bool {
    is_ecchi(&c.genres)
}

fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

#[derive(Debug, PartialEq)]
pub enum Access {
    Allowed,
    /// Ogohlantirish ko'rsatiladi; `age_known` — tug'ilgan sana allaqachon kiritilgan (faqat rozilik so'raladi)
    Ask {
        age_known: bool,
    },
    Minor,
}

pub fn access(headers: &HeaderMap) -> Access {
    let year = chrono::Local::now().year();
    let birth = cookie(headers, COOKIE_AGE)
        .and_then(|v| v.parse::<i32>().ok())
        .filter(|y| (1900..=year).contains(y));
    match birth {
        // Yil bo'yicha taxminiy (aniq sana POST paytida tekshirilgan)
        Some(b) if year - b < ADULT_AGE => Access::Minor,
        Some(_) if cookie(headers, COOKIE_OK) == Some("1") => Access::Allowed,
        Some(_) => Access::Ask { age_known: true },
        None => Access::Ask { age_known: false },
    }
}

const MONTHS: [&str; 12] = [
    "Yanvar", "Fevral", "Mart", "Aprel", "May", "Iyun", "Iyul", "Avgust", "Sentyabr", "Oktyabr",
    "Noyabr", "Dekabr",
];

/// Ogohlantirish sahifasi (anime sahifasi o'rnida). Indekslanmaydi, keshlanmaydi.
pub fn page(t: &Title, reasons: &[&str], acc: &Access, back: &str) -> Response {
    let year = chrono::Local::now().year();
    let body = html! {
        section.gate {
            div.gate-card {
                div.gate-top {
                    span.gate-badge { "18+" }
                }
                h1.gate-h { @if matches!(acc, Access::Minor) { "Bu sahifa siz uchun emas" } @else { "Ogohlantirish: kattalar uchun anime" } }
                p.gate-name { (t.title) }
                ul.gate-why { @for r in reasons { li { (icon("warning", "i-4")) (r) } } }
                @if matches!(acc, Access::Minor) {
                    p.gate-text { "Bu anime 18 yoshdan kattalar uchun moʻljallangan. Kiritgan tugʻilgan sanangizga koʻra, uni ochib boʻlmaydi." }
                    div.gate-actions { (back_link()) }
                } @else {
                    p.gate-text {
                        "Bu animeda uyatli, ochiq-sochiq yoki shafqatsiz sahnalar boʻlishi mumkin. Baʼzi bunday asarlarning syujeti va maʼnosi kuchli ishlangan boʻlsa-da, "
                        b { "Kawaii ularni hammaga tavsiya qilmaydi va targʻib qilmaydi." }
                    }
                    div.gate-duty {
                        (icon("verified", "i-5"))
                        p {
                            "Sahifani ochish — faqat sizning shaxsiy qaroringiz. Davom etsangiz, bu yerda va epizodlarda koʻrgan narsalaringiz uchun "
                            b { "barcha masʼuliyat — shu jumladan diniy va axloqiy jihatdan — toʻliq oʻzingizda" }
                            " ekanini tasdiqlaysiz. Ochmaslik ham mumkin: ortga qaytish tugmasi pastda."
                        }
                    }
                    form.gate-form method="post" action="/age" {
                        input type="hidden" name="qaytish" value=(back);
                        @if !matches!(acc, Access::Ask { age_known: true }) {
                            fieldset.gate-dob {
                                legend { "Tugʻilgan sanangiz" }
                                div.gate-selects {
                                    label { span.sr-only { "Kun" }
                                        select name="kun" required data-dd="Kun" { option value="" { "Kun" } @for d in 1..=31 { option value=(d) { (d) } } }
                                    }
                                    label { span.sr-only { "Oy" }
                                        select name="oy" required data-dd="Oy" { option value="" { "Oy" } @for (i, m) in MONTHS.iter().enumerate() { option value=(i + 1) { (m) } } }
                                    }
                                    label { span.sr-only { "Yil" }
                                        select name="yil" required data-dd="Yil" { option value="" { "Yil" } @for y in (1920..=year).rev() { option value=(y) { (y) } } }
                                    }
                                }
                            }
                        }
                        label.gate-check {
                            input type="checkbox" name="rozilik" value="1" required;
                            span { "18 yoshdan kattaman va masʼuliyatni oʻz zimmamga olaman" }
                        }
                        label.gate-check.gate-check-soft {
                            input type="checkbox" name="eslab" value="1";
                            span { "24 soat davomida qayta soʻralmasin" }
                        }
                        div.gate-actions {
                            (back_link())
                            button.gate-go type="submit" { "Baribir ochish" }
                        }
                    }
                }
            }
        }
    };
    let title = format!("Yosh cheklovi — {} — Kawaii", t.title);
    let mut r = layout::page(
        Meta {
            title: &title,
            description: "Bu anime kattalar uchun: ochishdan oldin yoshingizni tasdiqlang.",
            path: back,
            crumbs: Vec::new(),
        },
        body,
    );
    let h = r.headers_mut();
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    h.insert("x-robots-tag", HeaderValue::from_static("noindex"));
    r
}

fn back_link() -> Markup {
    html! { a.gate-back href="/catalog" data-gate-back { (icon("chevron-left", "i-5")) "Ortga qaytish" } }
}

#[derive(Deserialize)]
pub struct GateForm {
    kun: Option<u32>,
    oy: Option<u32>,
    yil: Option<i32>,
    rozilik: Option<String>,
    eslab: Option<String>,
    qaytish: Option<String>,
}

/// To'liq yosh (bugungi sana bo'yicha).
fn age_on(today: chrono::NaiveDate, y: i32, m: u32, d: u32) -> Option<i32> {
    chrono::NaiveDate::from_ymd_opt(y, m, d)?;
    let mut a = today.year() - y;
    if (today.month(), today.day()) < (m, d) {
        a -= 1;
    }
    Some(a)
}

/// `POST /age` — sana va rozilikni qabul qiladi, cookie qo'yib anime sahifasiga qaytaradi.
pub async fn submit(headers: HeaderMap, Form(f): Form<GateForm>) -> Response {
    // Faqat o'z anime sahifamizga qaytamiz (boshqa saytga yo'naltirish mumkin emas)
    let back = f
        .qaytish
        .as_deref()
        .filter(|p| p.starts_with("/manga/") && !p.contains("//") && p.len() < 200)
        .unwrap_or("/catalog")
        .to_string();
    let remember = f.eslab.is_some();
    let mut cookies: Vec<String> = Vec::new();
    let secure = if headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| h.starts_with("127.0.0.1") || h.starts_with("localhost"))
    {
        ""
    } else {
        "; Secure"
    };
    let set = |name: &str, value: &str, max_age: Option<u32>| {
        format!(
            "{name}={value}; Path=/; SameSite=Lax{secure}{}",
            max_age
                .map(|s| format!("; Max-Age={s}"))
                .unwrap_or_default()
        )
    };
    let age = match (f.yil, f.oy, f.kun) {
        (Some(y), Some(m), Some(d)) => {
            age_on(chrono::Local::now().date_naive(), y, m, d).map(|a| (y, a))
        }
        _ => None,
    };
    match age {
        Some((y, a)) if a < ADULT_AGE => {
            // Kichik yosh — shu seans davomida (brauzer yopilguncha)
            cookies.push(set(COOKIE_AGE, &y.to_string(), None));
            cookies.push(set(COOKIE_OK, "0", Some(0)));
        }
        Some((y, _)) => {
            cookies.push(set(COOKIE_AGE, &y.to_string(), remember.then_some(DAY)));
            if f.rozilik.is_some() {
                cookies.push(set(COOKIE_OK, "1", remember.then_some(DAY)));
            }
        }
        // Sana allaqachon ma'lum — faqat rozilik
        None if f.rozilik.is_some()
            && matches!(access(&headers), Access::Ask { age_known: true }) =>
        {
            cookies.push(set(COOKIE_OK, "1", remember.then_some(DAY)));
        }
        None => {}
    }
    let mut h = HeaderMap::new();
    for c in cookies {
        if let Ok(v) = HeaderValue::from_str(&c) {
            h.append(header::SET_COOKIE, v);
        }
    }
    h.insert(
        header::LOCATION,
        HeaderValue::from_str(&back).unwrap_or(HeaderValue::from_static("/catalog")),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    (StatusCode::SEE_OTHER, h).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdr(c: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_str(c).unwrap());
        h
    }

    #[test]
    fn limits_and_reasons() {
        assert_eq!(age_limit("R+ - Mild Nudity"), 18);
        assert_eq!(age_limit("R (17+ (violence & profanity))"), 17);
        assert_eq!(age_limit("PG (Teens 13 or older)"), 13);
        let mut t = Title::default();
        assert!(reasons(&t).is_empty());
        t.age_rating = Some("R (17+ (violence & profanity))".into());
        assert!(reasons(&t).is_empty(), "17+ (zo'ravonlik) cheklanmaydi");
        t.nsfw_flags = vec!["ecchi".into()];
        assert_eq!(reasons(&t).len(), 1);
        t.age_rating = Some("R+ - Mild Nudity".into());
        assert_eq!(reasons(&t).len(), 2);
    }

    #[test]
    fn access_from_cookies() {
        let y = chrono::Local::now().year();
        assert_eq!(access(&HeaderMap::new()), Access::Ask { age_known: false });
        assert_eq!(
            access(&hdr(&format!("kawaii_age={}", y - 30))),
            Access::Ask { age_known: true }
        );
        assert_eq!(
            access(&hdr(&format!(
                "theme=dark; kawaii_age={}; kawaii_ok=1",
                y - 30
            ))),
            Access::Allowed
        );
        assert_eq!(
            access(&hdr(&format!("kawaii_age={}; kawaii_ok=1", y - 10))),
            Access::Minor
        );
    }

    #[test]
    fn exact_age() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 6).unwrap();
        assert_eq!(age_on(today, 2008, 11, 6), Some(18));
        assert_eq!(age_on(today, 2008, 11, 7), Some(17));
        assert_eq!(age_on(today, 2008, 2, 30), None);
    }
}
