//! Namuna ma'lumot — hali manbasi yo'q bo'limlar uchun: yangiliklar (kawaii-api'da yangiliklar hali yo'q) va forum
//! bo'limlari turlari (`TopicKind`). Qolgan hamma narsa — haqiqiy manbadan.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TopicKind {
    Discussion,
    Event,
    Manga,
    Recommendation,
    Spoiler,
    Versus,
    Dubbing,
    Creative,
    Offtop,
    News,
    Feedback,
}

pub struct News {
    pub id: &'static str,
    pub source: &'static str,
    /// Toifa: `anime`, `kawaii`, `dublyaj`, `tadbir`, `manga` (URL'da inglizcha — `views::news::CATEGORIES`)
    pub category: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub image: &'static str,
    pub created_at: &'static str,
    /// Matn xatboshilari
    pub body: &'static [&'static str],
    pub views: u32,
}

const P_OP: &str = "https://i.pinimg.com/736x/30/ff/42/30ff422aac17703702e408efe865df95.jpg";
const P_BOCCHI: &str = "https://i.pinimg.com/736x/30/1e/92/301e9240f301566506dfd36e12352c1f.jpg";
const P_FRIEREN: &str = "https://i.pinimg.com/736x/8e/be/b1/8ebeb169c655dc07f0a2182805e6168d.jpg";
const P_NARUTO: &str = "https://i.pinimg.com/1200x/9b/b9/66/9bb9666f00edc6bc952fc3504ad54fd5.jpg";
const P_JJK2: &str = "https://i.pinimg.com/1200x/7c/71/43/7c7143ffb542602826bf5a0717a8f59f.jpg";
const P_AOT: &str = "https://i.pinimg.com/736x/42/e0/40/42e0406a36ab6d4c05ac40293a673f0c.jpg";
const P_KNY: &str = "https://i.pinimg.com/736x/16/c3/34/16c3344c6ce12db8aaa8cefade1ecb29.jpg";
const P_YOURNAME: &str = "https://i.pinimg.com/1200x/35/9c/ca/359cca0bb27026175d3c9ea958770235.jpg";
const P_SOLO: &str = "https://i.pinimg.com/736x/ab/87/ed/ab87ed2111befc2b954b8a95617725c0.jpg";
const P_VINLAND: &str = "https://i.pinimg.com/736x/cc/37/47/cc3747d8462fe3d9732cb108550e67de.jpg";
const P_SPIRITED: &str = "https://i.pinimg.com/736x/e7/e8/d3/e7e8d38be3db7602dbd9cbfd4df944da.jpg";
const P_KIKI: &str = "https://i.pinimg.com/736x/be/56/e1/be56e11c6a37425626a3b47e08a46995.jpg";
const P_HOWL: &str = "https://i.pinimg.com/1200x/46/f9/55/46f9552430ea825fe01527f501f78393.jpg";
const P_NEWS: &str = "https://a.storyblok.com/f/178900/1460x821/8d9d2d9324/isshiki-san-wants-to-know-about-love.jpg/m/576x0/filters:quality(95)format(webp)";

const LOREM: &[&str] = &[
    "Eʼlon rasmiy saytda va studiyaning ijtimoiy tarmoqlaridagi sahifalarida eʼlon qilindi. Unga koʻra, ishlab chiqarish jadvalga muvofiq davom etmoqda va asosiy jamoa oʻzgarishsiz qoladi.",
    "Muxlislar yangilikni iliq kutib olishdi: eʼlondan keyingi bir necha soat ichida treyler millionlab marta koʻrildi, ijtimoiy tarmoqlarda esa mavzu eng koʻp muhokama qilinganlar qatoriga chiqdi.",
    "Kawaii jamoasi oʻzbekcha dublyajni premyeradan keyin imkon qadar tez chiqarishni rejalashtirmoqda. Yangi epizodlar chiqishi bilan Telegram botda va saytda bildirishnoma keladi.",
    "Batafsil maʼlumot va yangiliklarni kuzatib borish uchun Kawaii Telegram kanaliga obuna boʻling.",
];

/// Yangiliklar (namunaviy — kawaii-api'da yangiliklar hali yo'q). Yangilari oldin.
pub fn news() -> Vec<News> {
    let n = |id, category, title, summary, image, created_at, views| News {
        id,
        source: "Kawaii Uz",
        category,
        title,
        summary,
        image,
        created_at,
        body: LOREM,
        views,
    };
    vec![
        n(
            "n1",
            "anime",
            "„Jodugarlar jangi“ning 3-fasli 2026-yil kuzida chiqadi",
            "MAPPA studiyasi yangi fasl treylerini eʼlon qildi: premyera oktyabr oyiga belgilangan, oʻzbekcha dublyaj Kawaii’da birinchi boʻlib chiqadi.",
            P_NEWS,
            "2026-11-05T08:00:00+00:00",
            12_480,
        ),
        n(
            "n2",
            "kawaii",
            "Kawaii Radio’da yangi kechki dastur",
            "Har kuni soat 21:00 da eng sevimli anime saundtreklari va tinglovchilar soʻrovlari jonli efirda.",
            P_HOWL,
            "2026-11-02T08:00:00+00:00",
            3_120,
        ),
        n(
            "n3",
            "kawaii",
            "Katalogga 120 ta yangi anime qoʻshildi",
            "Oʻtgan oyda katalog 120 ta anime va 3 mingdan ortiq epizod bilan boyidi — hammasi oʻzbekcha dublyaj bilan.",
            P_SPIRITED,
            "2026-10-28T08:00:00+00:00",
            5_870,
        ),
        n(
            "n4",
            "dublyaj",
            "„Frieren“ toʻliq oʻzbekcha dublyajda",
            "28 epizodning barchasi endi oʻzbek tilida: ovozlarni uchta fandub birgalikda yozdi.",
            P_FRIEREN,
            "2026-10-26T10:00:00+00:00",
            8_940,
        ),
        n(
            "n5",
            "anime",
            "„Van Pis“ 1100-epizodi: rekord tomoshalar",
            "Yangi arkning ochilish epizodi Kawaii’da bir kunda eng koʻp koʻrilgan epizodga aylandi.",
            P_OP,
            "2026-10-24T09:00:00+00:00",
            15_200,
        ),
        n(
            "n6",
            "tadbir",
            "Toshkentda anime festivali: 14–15-dekabr",
            "Kosplay tanlovi, fandublar bilan uchrashuv va mini-kinoteatr — chiptalar sotuvda.",
            P_KIKI,
            "2026-10-22T12:00:00+00:00",
            9_310,
        ),
        n(
            "n7",
            "manga",
            "„Solo Leveling“ manga-romani oʻzbek tilida",
            "Birinchi tom tarjimasi tayyor: bosma va raqamli nashr bir vaqtda chiqadi.",
            P_SOLO,
            "2026-10-20T08:00:00+00:00",
            4_450,
        ),
        n(
            "n8",
            "anime",
            "„Iblislarni qiruvchi“ yakuniy filmi treyleri",
            "Ufotable trilogiyaning birinchi qismi uchun yangi treylerni namoyish qildi.",
            P_KNY,
            "2026-10-18T08:00:00+00:00",
            11_030,
        ),
        n(
            "n9",
            "dublyaj",
            "Yangi fandub jamoasi: „Meteor Dubbing“",
            "Jamoa birinchi loyihasi sifatida „Bocchi the Rock!“ni ovozlashtirmoqda.",
            P_BOCCHI,
            "2026-10-15T08:00:00+00:00",
            2_760,
        ),
        n(
            "n10",
            "anime",
            "„Titanlar hujumi“ — yakuniy qism kinoteatrlarda",
            "Final epizodlari kino formatida qayta montaj qilindi va keng ekranga chiqdi.",
            P_AOT,
            "2026-10-12T08:00:00+00:00",
            7_640,
        ),
        n(
            "n11",
            "kawaii",
            "Kawaii ID: missiyalar va darajalar yangilandi",
            "Har haftalik missiyalar, yangi nishonlar va XP uchun bonuslar qoʻshildi.",
            P_JJK2,
            "2026-10-10T08:00:00+00:00",
            3_980,
        ),
        n(
            "n12",
            "anime",
            "„Ismingiz“ rejissyori yangi film ustida ishlamoqda",
            "Makoto Shinkaining navbatdagi filmi 2027-yilga moʻljallangan.",
            P_YOURNAME,
            "2026-10-07T08:00:00+00:00",
            6_210,
        ),
        n(
            "n13",
            "tadbir",
            "Onlayn viktorina: „Naruto“ bilimdoni",
            "Gʻoliblar Kawaii Pass va maxsus nishon oladi — roʻyxatdan oʻtish ochiq.",
            P_NARUTO,
            "2026-10-03T08:00:00+00:00",
            2_150,
        ),
        n(
            "n14",
            "anime",
            "„Vinland dostoni“ 3-fasli rasman tasdiqlandi",
            "Studiya davomini tasdiqladi, ammo chiqish sanasi hali aytilmadi.",
            P_VINLAND,
            "2026-09-30T08:00:00+00:00",
            5_390,
        ),
    ]
}
