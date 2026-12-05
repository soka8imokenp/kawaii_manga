//! Mahalliy ranobelar (masalan, KAWAII jamoasi tarjima qilgan «Vivarium. Ado va Men»).
//! `kawaii-api` ga tayanmasdan ham to'liq asar sahifasi, katalog kartasi va barcha boblarni beradi.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;

use crate::api::{
    AltTitle, Bundle, Card, Dates, GalleryImage, Image, Images, ImgVariant, List, Named, Scores,
    Staff, Tag, Title,
};
use crate::assets;
use crate::chapters::{Chapter, ChapterLite};

pub const VIVARIUM_ID: i64 = 258_722;

struct ChapDef {
    num: f64,
    name: &'static str,
    img_asset: &'static str,
    html: &'static str,
}

const CHAPTERS: [ChapDef; 10] = [
    ChapDef {
        num: 0.1,
        name: "Prolog. Shahar chiroqlari",
        img_asset: "img/vivarium/01_Prolog.png",
        html: include_str!("../data/vivarium/01.html"),
    },
    ChapDef {
        num: 1.0,
        name: "Ishonchli katta odam",
        img_asset: "img/vivarium/02_Bob_1.png",
        html: include_str!("../data/vivarium/02.html"),
    },
    ChapDef {
        num: 2.0,
        name: "«Usseewa» nomli bo‘ron",
        img_asset: "img/vivarium/03_Bob_2.png",
        html: include_str!("../data/vivarium/03.html"),
    },
    ChapDef {
        num: 3.0,
        name: "Suyukli malika",
        img_asset: "img/vivarium/04_Bob_3.png",
        html: include_str!("../data/vivarium/04.html"),
    },
    ChapDef {
        num: 4.0,
        name: "Ado’ning tug‘ilishi",
        img_asset: "img/vivarium/05_Bob_4.png",
        html: include_str!("../data/vivarium/05.html"),
    },
    ChapDef {
        num: 5.0,
        name: "Ikki ma’noli xabar",
        img_asset: "img/vivarium/06_Bob_5.png",
        html: include_str!("../data/vivarium/06.html"),
    },
    ChapDef {
        num: 6.0,
        name: "Muvaffaqiyatsizliklar va ambitsiyalar",
        img_asset: "img/vivarium/07_Bob_6.png",
        html: include_str!("../data/vivarium/07.html"),
    },
    ChapDef {
        num: 7.0,
        name: "Xayol bilan cheklanmagan dunyo",
        img_asset: "img/vivarium/08_Bob_7.png",
        html: include_str!("../data/vivarium/08.html"),
    },
    ChapDef {
        num: 8.0,
        name: "Jahon turi va Milliy stadiondagi konsert",
        img_asset: "img/vivarium/09_Bob_8.png",
        html: include_str!("../data/vivarium/09.html"),
    },
    ChapDef {
        num: 9.0,
        name: "Epilog. Vivarium",
        img_asset: "img/vivarium/10_Epilog.png",
        html: include_str!("../data/vivarium/10.html"),
    },
];

fn cover_image() -> Image {
    let v = ImgVariant {
        url: assets::url("img/vivarium/00_Cover.jpg").to_string(),
        width: 375,
        height: 551,
    };
    Image { small: Some(v.clone()), max: Some(v) }
}

fn banner_image() -> Image {
    let v = ImgVariant {
        url: assets::url("img/vivarium/00_Banner.jpg").to_string(),
        width: 956,
        height: 218,
    };
    Image { small: Some(v.clone()), max: Some(v) }
}

pub fn title() -> Title {
    let mut titles = HashMap::new();
    titles.insert("uz".into(), "Vivarium. Ado va Men".into());
    titles.insert("ru".into(), "Вивариум. Ado и Я".into());
    titles.insert("en".into(), "Vivarium: Ado and I".into());
    titles.insert("ja-Latn".into(), "Bibariumu: Ado to Watashi".into());
    titles.insert("ja".into(), "ビバリウム Adoと私".into());

    let mut descriptions = HashMap::new();
    descriptions.insert(
        "uz".into(),
        "Mashhur yapon qo‘shiqchisi Ado’ning shaxsiy xotiralari va intervyulari asosida yozuvchi Narumi Komatsu tomonidan yaratilgan hujjatli-biografik roman.\n\nO‘ziga ishonchsiz, maktabdan uzoqlashib uyda qamalib qolgan qizaloqdan to butun dunyo sahnalarini zabt etgan va Milliy stadionda chiqish qilgan afsonaviy utaite’gacha bo‘lgan yo‘l. Bolalikdagi og‘riqlar, shkaf ichidagi ilk yozuvlar, menejer Takuya Chigira bilan kutilmagan uchrashuv, «Usseewa» bo‘roni, «ONE PIECE FILM RED» va jahon turlari ortidagi chinakam tuyg‘ular hamda kurashlar haqida samimiy hikoya."
            .into(),
    );

    let mut scores = Scores::default();
    scores.mal.score = Some(9.2);

    Title {
        id: VIVARIUM_ID,
        kind: "manga".into(),
        format: Some("NOVEL".into()),
        status: Some("FINISHED".into()),
        title: "Vivarium. Ado va Men".into(),
        titles,
        alt_titles: vec![
            AltTitle { lang: "ja".into(), value: "ビバリウム Adoと私".into() },
            AltTitle { lang: "ja-Latn".into(), value: "Bibariumu: Ado to Watashi".into() },
            AltTitle { lang: "en".into(), value: "Vivarium: Ado and I".into() },
        ],
        descriptions,
        season: None,
        year: Some(2026),
        dates: Dates { start: Some("2026-02-26".into()), end: Some("2026-02-26".into()) },
        episodes: None,
        episode_duration: None,
        chapters: Some(CHAPTERS.len() as u32),
        volumes: Some(1),
        source_material: Some("NOVEL".into()),
        country: Some("JP".into()),
        age_rating: Some("PG_13".into()),
        scores,
        genres: vec![
            Named { id: 9001, name: "Biografiya".into() },
            Named { id: 8, name: "Drama".into() },
            Named { id: 19, name: "Musiqa".into() },
            Named { id: 40, name: "Psixologiya".into() },
            Named { id: 36, name: "Kundalik hayot".into() },
        ],
        tags: vec![
            Tag { id: 9101, name: "Utaite".into(), rank: Some(98), spoiler: false },
            Tag { id: 9102, name: "Vocaloid".into(), rank: Some(95), spoiler: false },
            Tag { id: 9103, name: "Musiqa industriyasi".into(), rank: Some(92), spoiler: false },
            Tag { id: 9104, name: "Shaxsiy o‘sish".into(), rank: Some(88), spoiler: false },
            Tag { id: 9105, name: "Yolg‘izlik".into(), rank: Some(85), spoiler: false },
            Tag { id: 9106, name: "Haqiqiy voqealarga asoslangan".into(), rank: Some(99), spoiler: false },
        ],
        studios: vec![],
        nsfw_flags: vec![],
        images: Images {
            poster: Some(cover_image()),
            banner: Some(banner_image()),
            backdrop: Some(banner_image()),
            logo: None,
        },
        trailer_youtube: None,
        next_airing: None,
        external_ids: HashMap::new(),
        counts: Default::default(),
        updated_at: None,
    }
}

pub fn card() -> Card {
    title().card()
}

pub fn bundle() -> Arc<Bundle> {
    let mut gallery = vec![GalleryImage {
        id: 1,
        kind: "poster".into(),
        primary: true,
        small: cover_image().small,
        max: cover_image().max,
        source: Some("KAWAII".into()),
    }];
    for (idx, ch) in CHAPTERS.iter().enumerate() {
        let v = ImgVariant {
            url: assets::url(ch.img_asset).to_string(),
            width: 1395,
            height: 1022,
        };
        gallery.push(GalleryImage {
            id: (idx + 2) as i64,
            kind: "illustration".into(),
            primary: false,
            small: Some(v.clone()),
            max: Some(v),
            source: Some("ORIHARA".into()),
        });
    }

    Arc::new(Bundle {
        title: title(),
        staff: List {
            data: vec![
                Staff {
                    id: 9501,
                    name: "Narumi Komatsu".into(),
                    name_native: Some("小松成美".into()),
                    roles: vec!["Muallif".into()],
                    image: None,
                },
                Staff {
                    id: 9502,
                    name: "Ado".into(),
                    name_native: Some("Ado".into()),
                    roles: vec!["Asl hikoya".into()],
                    image: None,
                },
                Staff {
                    id: 9503,
                    name: "ORIHARA".into(),
                    name_native: Some("ORIHARA".into()),
                    roles: vec!["Illyustrator".into(), "Imij-direktor".into()],
                    image: None,
                },
                Staff {
                    id: 9504,
                    name: "KAWAII".into(),
                    name_native: None,
                    roles: vec!["O‘zbek tiliga tarjima".into()],
                    image: None,
                },
            ],
            meta: None,
        },
        images: List { data: gallery, meta: None },
        ..Default::default()
    })
}

pub fn chapters_list() -> Vec<ChapterLite> {
    let base = Utc::now();
    CHAPTERS
        .iter()
        .enumerate()
        .map(|(i, c)| ChapterLite {
            id: -(VIVARIUM_ID * 100 + (i as i64) + 1),
            number: c.num,
            volume: Some(1),
            name: Some(c.name.to_string()),
            team: Some("KAWAII".into()),
            pages: 1,
            created_at: base - chrono::Duration::days((CHAPTERS.len() - i) as i64),
        })
        .collect()
}

pub fn chapter_get(number: f64) -> Option<Chapter> {
    let (idx, c) = CHAPTERS
        .iter()
        .enumerate()
        .find(|(_, c)| (c.num - number).abs() < 1e-6)?;
    let img_url = assets::url(c.img_asset);
    let body = format!(
        "<figure class=\"rdr-ill\"><img src=\"{img_url}\" alt=\"{}\" loading=\"eager\"></figure>\n{}",
        c.name, c.html
    );
    Some(Chapter {
        id: -(VIVARIUM_ID * 100 + (idx as i64) + 1),
        number: c.num,
        volume: Some(1),
        name: Some(c.name.to_string()),
        team: Some("KAWAII".into()),
        pages: Vec::new(),
        body: Some(body),
    })
}
