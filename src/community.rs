//! Hamjamiyat: izohlar, sharhlar (baho + nega shu bahoni bergani), taqrizlar va forum mavzulari.
//!
//! **Faqat forum uchun namuna ma'lumot** (forum dizayni yangilanadi, keyin `social` bazasiga ulanadi). Izohlar,
//! sharhlar va reyting — `crate::social` (saytning o'z bazasi).
//! Namuna anime ID'sidan deterministik yasaladi (har ochilganda bir xil), shablonlar faqat shu tuzilmalarni biladi.


pub struct Comment {
    pub id: u64,
    pub author: &'static str,
    pub level: u32,
    pub body: String,
    pub likes: u32,
    pub created_at: String,
    pub replies: u32,
}





const USERS: &[(&str, u32)] = &[
    ("Sayanora", 99),
    ("Kitsune", 87),
    ("animeqiroli", 74),
    ("Hinata_uz", 61),
    ("Otaku777", 45),
    ("sakura.chan", 23),
    ("Gatsu", 52),
    ("Nezuko_fan", 38),
    ("Levi.Ackerman", 66),
    ("Mikasa", 41),
    ("ToshkentOtaku", 29),
    ("Zoro_uz", 57),
];





/// Oddiy deterministik tasodif (anime ID + raqam → bir xil natija).
fn rnd(seed: u64, n: u64) -> u64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ n.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 29)
}

/// `n` kun/soat oldingi vaqt (RFC 3339, hozirgi vaqtdan).
fn ago_iso(hours: u64) -> String {
    let t = chrono::Utc::now() - chrono::Duration::hours(hours as i64);
    t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}









// ── Forum ───────────────────────────────────────────────────────────────────

use crate::data::TopicKind;

/// Mavzu shakli: oddiy muhokama, savol (javob topilganmi), so'rovnoma yoki ma'muriyat e'loni.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Talk,
    Question { solved: bool },
    Poll,
    Announce,
}

pub struct ForumTopic {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: TopicKind,
    pub format: Format,
    pub author: &'static str,
    pub level: u32,
    pub excerpt: &'static str,
    /// Bog'liq anime: (kawaii-api ID, nomi)
    pub anime: Option<(i64, &'static str)>,
    pub pinned: bool,
    /// Yopiq: faqat o'qish (qoidalar, tugagan tadbirlar)
    pub locked: bool,
    pub replies: u32,
    pub views: u32,
    pub likes: u32,
    pub created_at: String,
    pub last_at: String,
    pub last_author: &'static str,
}

/// (id, sarlavha, bo'lim, shakli, muallif, kirish matni, anime, qadalgan)
type ForumSeed = (&'static str, &'static str, TopicKind, Format, &'static str, &'static str, Option<(i64, &'static str)>, bool);
const FORUM: &[ForumSeed] = &[
    (
        "t0",
        "Forum qoidalari va yangi kelganlar uchun qoʻllanma",
        TopicKind::News,
        Format::Announce,
        "kawaii",
        "Qaysi boʻlimga nima yoziladi, spoylerni qanday yashirish va savolni «hal qilindi» deb belgilash — hammasi bir sahifada.",
        None,
        true,
    ),
    (
        "t6",
        "Godjo yoki Sukuna — kim kuchliroq?",
        TopicKind::Versus,
        Format::Talk,
        "Otaku777",
        "Mangadagi soʻnggi jangni hisobga olsak ham, savol ochiq qolmoqda. Dalillar bilan yozing.",
        None,
        false,
    ),
    (
        "t5",
        "Jodugarlar jangi: mangadagi yakun",
        TopicKind::Spoiler,
        Format::Talk,
        "Kitsune",
        "Yakuniy boblarni oʻqiganlar — fikrlaringiz? Bu boʻlimda spoylerlar ochiq.",
        None,
        false,
    ),
    (
        "t1",
        "Solo Leveling 3-fasli qachon chiqadi?",
        TopicKind::Discussion,
        Format::Question { solved: false },
        "animeqiroli",
        "Studiya hali rasmiy sana bermadi, lekin ayrim manbalar 2027-yilni aytmoqda.",
        None,
        false,
    ),
    (
        "t7",
        "Eng yaxshi oʻzbekcha dublyaj qaysi?",
        TopicKind::Dubbing,
        Format::Talk,
        "sakura.chan",
        "Ovozlar, tarjima sifati va tezligi — sizningcha qaysi fandub eng zoʻri?",
        None,
        false,
    ),
    (
        "t4",
        "Friren yoqqanlar uchun 10 ta anime",
        TopicKind::Recommendation,
        Format::Talk,
        "Hinata_uz",
        "Sokin, chuqur va chiroyli hikoyalar yoqsa — bu roʻyxat siz uchun.",
        None,
        false,
    ),
    (
        "t2",
        "Kawaii kinokechasi: 15-noyabr, Toshkent",
        TopicKind::Event,
        Format::Announce,
        "kawaii",
        "Katta ekranda birga koʻramiz: chiptalar bepul, joylar cheklangan.",
        None,
        true,
    ),
    (
        "t3",
        "Berserk mangasining oʻzbekcha tarjimasi",
        TopicKind::Manga,
        Format::Talk,
        "Gatsu",
        "Tarjima jamoasiga qoʻshilmoqchi boʻlganlar va kutayotganlar uchun.",
        None,
        false,
    ),
    (
        "t8",
        "Vermilion niqobi: 1-epizod taassurotlari",
        TopicKind::Discussion,
        Format::Talk,
        "Levi.Ackerman",
        "Yangi faslning eng koʻp kutilgan animelaridan biri — boshlanishi qanday?",
        Some((5415, "Vermilion niqobi")),
        false,
    ),
    (
        "t9",
        "Parazitning yakuni sizga yoqdimi?",
        TopicKind::Discussion,
        Format::Talk,
        "Mikasa",
        "Klassik, lekin yakunini koʻpchilik turlicha qabul qiladi.",
        Some((973, "Parazit: Hayot saboqlari")),
        false,
    ),
    (
        "t10",
        "Asta yoki Yuno: kim birinchi sehrgarlar qiroli boʻladi?",
        TopicKind::Versus,
        Format::Talk,
        "Zoro_uz",
        "Ikki doʻst, bitta orzu. Har kim oʻz tarafini tanlasin.",
        Some((53, "Qora Klever 2-fasl")),
        false,
    ),
    (
        "t11",
        "Yigʻlatadigan animelar: eng kuchli 5 tasi",
        TopicKind::Recommendation,
        Format::Talk,
        "Nezuko_fan",
        "Roʻmolchani tayyorlab qoʻying. Har biriga qisqa izoh bilan.",
        None,
        false,
    ),
    (
        "t12",
        "Kuz fasli: eng yaxshi opening qaysi?",
        TopicKind::Discussion,
        Format::Poll,
        "Sayanora",
        "Bu faslning opening'larini birga tanlaymiz. Ovoz bering, sababini javobda yozing.",
        None,
        false,
    ),
    (
        "t13",
        "One Piece mangasi: 1130-bob muhokamasi",
        TopicKind::Spoiler,
        Format::Talk,
        "Zoro_uz",
        "Yangi bob — yangi sirlar. Nazariyalaringizni yozing.",
        None,
        false,
    ),
    (
        "t14",
        "Dublyajga ovoz berishni qayerdan boshlash kerak?",
        TopicKind::Dubbing,
        Format::Question { solved: false },
        "ToshkentOtaku",
        "Mikrofon, dastur va birinchi rol — tajribalilardan maslahat kutaman.",
        None,
        false,
    ),
    (
        "t15",
        "Kosplay tanlovi: ishtirokchilar roʻyxati",
        TopicKind::Event,
        Format::Talk,
        "kawaii",
        "14–15-dekabr festivalida qatnashmoqchi boʻlganlar shu yerda yoziladi.",
        None,
        false,
    ),
    (
        "t16",
        "Friren va Fern: akvarel bilan chizdim",
        TopicKind::Creative,
        Format::Talk,
        "Hinata_uz",
        "Ikki hafta ketdi. Tanqid va maslahatlarga ochiqman — ayniqsa ranglar boʻyicha.",
        None,
        false,
    ),
    (
        "t17",
        "AMV: «Jodugarlar jangi» — 3 daqiqalik montaj",
        TopicKind::Creative,
        Format::Talk,
        "Levi.Ackerman",
        "Birinchi AMV'im. Musiqa tanlovi va kesishlar haqida fikringiz qiziq.",
        None,
        false,
    ),
    (
        "t18",
        "Anime koʻrayotganda nima yeysiz?",
        TopicKind::Offtop,
        Format::Poll,
        "sakura.chan",
        "Somsa, popkorn yoki ramen — haqiqiy otaku nimani tanlaydi?",
        None,
        false,
    ),
    (
        "t19",
        "Yaponiyaga borganlar bormi? Qayerdan boshlash kerak",
        TopicKind::Offtop,
        Format::Question { solved: true },
        "Mikasa",
        "Viza, narxlar va Akihabaradan tashqari nimani koʻrish kerak.",
        None,
        false,
    ),
    (
        "t20",
        "Kawaii yangilandi: tomosha tarixi va sevimli studiyalar",
        TopicKind::News,
        Format::Announce,
        "kawaii",
        "Endi qayerda toʻxtaganingiz saqlanadi, sevimli studiyalaringizning yangi animelari esa bildirishnomada keladi.",
        None,
        false,
    ),
    (
        "t21",
        "Pleyerda 1080p tanlanmayapti",
        TopicKind::Feedback,
        Format::Question { solved: true },
        "ToshkentOtaku",
        "Telefonda (Android, Chrome) sifat menyusida faqat 720p chiqadi. Kompyuterda hammasi joyida.",
        None,
        false,
    ),
    (
        "t22",
        "Taklif: epizod tugagach keyingisi oʻzi boshlansin",
        TopicKind::Feedback,
        Format::Talk,
        "Mikasa",
        "Oxirgi titrlarda 5 soniyalik hisoblagich va «Bekor qilish» tugmasi yetarli boʻlardi.",
        None,
        false,
    ),
    (
        "t23",
        "Frirenni qaysi tartibda koʻrish kerak?",
        TopicKind::Discussion,
        Format::Question { solved: true },
        "Nezuko_fan",
        "Doʻstimga tavsiya qilmoqchiman: fasllar, maxsus qismlar va manga — qaysi biridan boshlash kerak?",
        None,
        false,
    ),
];

/// So'rovnoma variantlari va ovozlar (namuna).
const POLLS: &[(&str, &[(&str, u32)])] = &[
    ("t12", &[("Jodugarlar jangi", 412), ("Friren", 356), ("Iblislar qotili", 288), ("Solo Leveling", 197), ("Boshqasi — javobda yozaman", 64)]),
    ("t18", &[("Somsa", 238), ("Popkorn", 121), ("Ramen yoki lagʻmon", 176), ("Hech narsa — diqqat ekranda", 59)]),
];

const FORUM_POSTS: &[&str] = &[
    "Toʻliq qoʻshilaman. Ayniqsa oxirgi qismdagi burilish kutilmagan boʻldi.",
    "Men boshqacha fikrdaman: hikoya biroz shoshilinch tugadi, lekin baribir yoqdi.",
    "Kim mangasini oʻqigan? Animedagi farqlar haqida yozinglar.",
    "Bu mavzuni kutayotgandim. Nihoyat kimdir ochdi.",
    "Dalil sifatida 214-bobni eslatib oʻtaman — u yerda hammasi aniq koʻrsatilgan.",
    "Oʻzbekcha dublyajda bu sahna yanada taʼsirli chiqqan, rahmat fandubga.",
    "Spoyler qilmanglar, hali koʻrmaganlar bor.",
    "Mening bahoyim: 9/10. Musiqasi uchun alohida ball.",
    "Roʻyxatga yana bittasini qoʻshardim — keyingi postda yozaman.",
    "Kim festivalga boradi? Birga uchrashamiz.",
];

fn participants_of(seed: u64, n: u64) -> Vec<&'static str> {
    (0..n)
        .map(|k| USERS[(rnd(seed, k) % USERS.len() as u64) as usize].0)
        .fold(Vec::new(), |mut v, u| {
            if !v.contains(&u) {
                v.push(u);
            }
            v
        })
}

/// Forum mavzulari (namuna).
pub fn forum_topics() -> Vec<ForumTopic> {
    FORUM
        .iter()
        .enumerate()
        .map(|(i, (id, title, kind, format, author, excerpt, anime, pinned))| {
            let r = rnd(9000 + i as u64, 7);
            let replies = match (kind, format) {
                (_, Format::Announce) => 8 + (r % 20) as u32,
                (TopicKind::Versus, _) => 90 + (r % 80) as u32,
                (TopicKind::Spoiler, _) => 40 + (r % 40) as u32,
                _ => (r % 60) as u32 + if i % 5 == 0 { 0 } else { 2 },
            };
            let replies = if *id == "t14" { 0 } else { replies };
            let participants = participants_of(r, u64::from(replies.min(6)));
            ForumTopic {
                id,
                title,
                kind: *kind,
                format: *format,
                author,
                level: user_level(author),
                excerpt,
                anime: *anime,
                pinned: *pinned,
                locked: *id == "t0",
                replies,
                views: replies * 23 + (r >> 8) as u32 % 900 + 60,
                likes: ((r >> 20) % 120) as u32 + 3,
                created_at: ago_iso(i as u64 * 9 + 20),
                last_at: ago_iso(if *pinned { 30 } else { i as u64 * 2 + (r >> 16) % 3 }),
                last_author: participants.first().copied().unwrap_or(author),
            }
        })
        .collect()
}

/// So'rovnoma: (variant, ovozlar).
pub fn forum_poll(id: &str) -> Option<&'static [(&'static str, u32)]> {
    POLLS.iter().find(|p| p.0 == id).map(|p| p.1)
}

pub fn user_level(name: &str) -> u32 {
    USERS.iter().find(|u| u.0 == name).map_or(10, |u| u.1)
}

/// Foydalanuvchining forumdagi xabarlari soni (namuna).
pub fn user_posts(name: &str) -> u32 {
    let l = user_level(name);
    l * 7 + (rnd(u64::from(l), 9) % 40) as u32
}

/// Mavzu javoblari (eskisi oldin).
pub fn forum_posts(topic: &ForumTopic) -> Vec<Comment> {
    let seed = topic
        .title
        .bytes()
        .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
    (0..topic.replies.min(24) as u64)
        .map(|i| {
            let r = rnd(seed, 500 + i);
            let (author, level) = USERS[(r % USERS.len() as u64) as usize];
            Comment {
                id: (seed % 1_000_000_000_000).wrapping_mul(100).wrapping_add(i),
                author,
                level,
                body: FORUM_POSTS[(r >> 8) as usize % FORUM_POSTS.len()].to_string(),
                likes: (r >> 16) as u32 % 45,
                created_at: ago_iso((topic.replies.min(24) as u64 - i) * 2),
                replies: 0,
            }
        })
        .collect()
}
