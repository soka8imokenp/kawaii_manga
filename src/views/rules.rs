//! Sayt qoidalari (`/rules`): izohlar, sharhlar, forum va profil uchun. Matn bitta joyda — sahifada ham, epizod
//! izohlari ostidagi "Qoidalar" oynasida ham (`content`).

use axum::response::Response;
use maud::{Markup, html};

use super::layout::{self, Crumb, Meta};

/// Qoida bo'limi: sarlavha, eng kam cheklov muddati (bo'lsa) va bandlar.
struct Rule {
    title: &'static str,
    term: Option<&'static str>,
    lead: Option<&'static str>,
    items: &'static [&'static str],
}

const RULES: &[Rule] = &[
    Rule {
        title: "Haqorat",
        term: Some("7 kundan"),
        lead: Some("Haqiqiy odamga qaratilgan har qanday haqorat taqiqlanadi."),
        items: &[
            "Toʻgʻridan-toʻgʻri, savol koʻrinishidagi yoki yashirin (qisqartma, boshqa tildagi) haqorat",
            "Foydalanuvchilar guruhini, yaqinlarini, millati, dini, irqi yoki qarashlarini kamsitish",
            "Fandub, tarjimon va muallif mehnatini haqorat qilish: «tezroq qiling», «tashlab ketdinglarmi?» va shu kabi talablar. Xotirjam, asosli tanqid mumkin — ular koʻpincha oʻz vaqtini bepul sarflaydi",
        ],
    },
    Rule {
        title: "Maʼnosiz izoh, flud va mavzudan tashqari",
        term: Some("1 kundan"),
        lead: None,
        items: &[
            "Maʼno bermaydigan izohlar: «++++», «qoʻshilaman», tasodifiy belgilar — buning uchun «yoqdi» bor",
            "Haddan tashqari katta harf yoki emoji (15 tadan ortiq), bir xil soʻz va harflarni takrorlash",
            "Bir xil izohni qayta-qayta yozish, «keyingi qism qachon?», «nihoyat chiqdi!» kabi xabarlar",
            "Uzoq bahslar anime yoki epizodga aloqasi boʻlmasa — forumda yoki shaxsiy xabarda davom ettiring",
        ],
    },
    Rule {
        title: "Spoylerlar",
        term: Some("2 kundan"),
        lead: Some("Syujetdagi muhim voqealarni oshkor qilish — faqat spoyler belgisi ostida."),
        items: &[
            "Epizod izohlarida keyingi epizodlar va manga voqealarini ochiq yozmang",
            "Spoyler belgisi izoh yozish oynasidagi tugma bilan qoʻyiladi",
        ],
    },
    Rule {
        title: "Reklama va spam",
        term: Some("5 kundan"),
        lead: None,
        items: &[
            "Boshqa saytlarga havola, ularning nomi yoki «u yerda koʻproq qism bor» degan chaqiriq",
            "Obuna boʻlish, ovoz berish, biror joyga oʻtishga chaqiriq",
            "Mahsulot, xizmat va boshqa resurslar reklamasi; maʼmuriyat bilan kelishilmagan konkurslar",
        ],
    },
    Rule {
        title: "Provokatsiya va nizolar",
        term: Some("3 kundan"),
        lead: None,
        items: &[
            "Siyosat, din va mafkura mavzulari (agar ular anime syujetining oʻzi boʻlmasa)",
            "Janr ustidan janjal: «yana shu janr», «buni kim koʻradi?» kabi ataylab bahs qoʻzgʻatadigan xabarlar",
            "Kimnidir ayblash, kamsitish yoki nizoga undash; nizoda qatnashganlar ham cheklanishi mumkin",
        ],
    },
    Rule {
        title: "Soʻkinish",
        term: None,
        lead: Some("Asosan soʻkinishdan iborat izohlar oʻchiriladi, koʻp takrorlansa — flud kabi cheklanadi."),
        items: &[],
    },
    Rule {
        title: "Taqiqlangan kontent",
        term: Some("7 kundan"),
        lead: None,
        items: &[
            "Oʻz joniga qasd qilish usullari yoki unga undash",
            "Zoʻravonlikka, taʼqibga chaqiriq; qonli va shafqatsiz tasvirlar",
            "Jinsiy kontent: havola, rasm yoki batafsil tasvir",
            "Oʻzbekiston qonunchiligiga koʻra taqiqlangan va ekstremistik materiallar, har qanday tashviqot",
        ],
    },
    Rule {
        title: "Shaxsiy maʼlumotlar",
        term: Some("7 kundan"),
        lead: Some("Boshqa odamni topishga imkon beradigan maʼlumot: rasm, manzil, telefon, e-pochta, toʻliq ism-familiya."),
        items: &["Oʻzingizning ijtimoiy tarmoq havolangiz va mashhur shaxslarning ochiq sahifalari bundan mustasno"],
    },
    Rule {
        title: "Avatar, profil foni va taxallus",
        term: Some("3 oydan"),
        lead: Some("Qoidalar profilga ham tegishli — buzilsa oʻzgartirish imkoniyati yopiladi."),
        items: &["Tez miltillaydigan, koʻzni charchatadigan animatsiyalar", "Odobsiz va 18+ kontent"],
    },
    Rule {
        title: "Reydlar va ikkinchi akkaunt",
        term: Some("doimiy"),
        lead: None,
        items: &[
            "Izohlar yoki anime bahosiga uyushgan hujum — qatnashganlarning hammasi cheklanadi",
            "Cheklovni chetlab oʻtish uchun boshqa akkaunt ochish — asosiy akkaunt ham yopilishi mumkin",
        ],
    },
];

/// Qoidalar matni (sahifa va oyna uchun umumiy).
pub fn content() -> Markup {
    html! {
        div.rules {
            p.rules-lead {
                "Kawaii — anime ixlosmandlari uchun doʻstona joy. Qarorlarni maʼmuriyat va moderatorlar shu qoidalar asosida qabul qiladi; "
                "qoidalarda koʻzda tutilmagan holatlar sogʻlom fikr bilan alohida koʻrib chiqiladi."
            }
            p.rules-note {
                "Cheklov izoh yozish, baho berish, forum va xabarlarga tegishli. Koʻrsatilgan muddat — eng kami, takrorlansa uzayadi. "
                "Moderator butun izohlar tarmogʻini oʻchirishi mumkin."
            }
            ol.rules-list {
                @for r in RULES {
                    li.rl {
                        div.rl-h {
                            b { (r.title) }
                            @if let Some(t) = r.term { span.rl-term { (t) } }
                        }
                        @if let Some(l) = r.lead { p { (l) } }
                        @if !r.items.is_empty() { ul { @for i in r.items { li { (i) } } } }
                    }
                }
            }
            p.rules-note {
                "Cheklov xato berilgan deb hisoblasangiz — "
                a href=(layout::BOT_URL) target="_blank" rel="noopener" { "Telegram bot" }
                " orqali profilingiz havolasi bilan murojaat qiling."
            }
        }
    }
}

/// `GET /rules`
pub async fn page() -> Response {
    layout::page(
        Meta {
            title: "Qoidalar — Kawaii",
            description: "Kawaii sayti qoidalari: izohlar, sharhlar, forum va profil.",
            path: "/rules",
            crumbs: vec![Crumb::here("Qoidalar")],
        },
        html! {
            section.sec.rules-page {
                div.sec-head { div { h1 { "Qoidalar" } p { "Izohlar, sharhlar, forum va profil uchun" } } }
                (content())
            }
        },
    )
}
