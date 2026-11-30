# Kawaii Manga — manga.kawaii.uz

Kawaii Anime saytining manga uchun nusxasi: bosh sahifa, katalog, asar sahifasi, forum, radio, yangiliklar,
fandublar, studiyalar, franshizalar, personajlar, profil va bildirishnomalar — hammasi anime saytidagidek. Asarlar —
kawaii-api `kind=manga` (manga, manhwa, manhua, ranobe — `src/kinds.rs`), asar sahifasi `/manga/{id}`; anime
moslashuvlari va anime kartalari anime.kawaii.uz'ga olib boradi. Boblar va o'quvchi — keyingi bosqich.

## Sahifalar

| Yoʻl | Nima | Maʼlumot |
|---|---|---|
| `/` | bosh sahifa | hozircha namuna (`src/data.rs`) — keyingi bosqich: kawaii-api va kawaii-id |
| `/catalog` | katalog: qidiruv, 7 xil tartib, keng filtrlar (janr/teg bor-yoʻq, format, holat, fasl, yil va epizod oraligʻi, baho, mamlakat, manba, saytda/botda bor), 30 tadan sahifalash | kawaii-api `GET /titles`, `/genres`, `/tags` (2 daqiqa / 6 soat kesh) |
| `/anime/{id}` (yoki `/anime/{id}-nom`) | anime sahifasi: hero, tablar (Asosiy / Izohlar / Sharhlar / Taqrizlar / Forum), tavsif, epizodlar, fandublar, personajlar, jamoa, musiqa, rasmlar, bogʻliqlar, qayerda koʻrish, treylerlar | kawaii-api: title va 10 boʻlim parallel, 10 daqiqa kesh, API ishlamasa 24 soatgacha eski nusxa. Izoh/sharh — saytning bazasi; anime «Forum» tabida — shu animega biriktirilgan mavzular |
| `/forum` (`?board=`, `?tab=arena\|events`, `?q=`) | forum: uchta panel joyida almashadi — Mavzular (bo'limlar, tartib), Arena, Tadbirlar | saytning bazasi (`src/forum.rs`); bazasiz — namuna, faqat oʻqish |
| `/forum/{id}` (`?page=`, `?post=`) | mavzu: muallif posti, soʻrovnoma/versus, javoblar (30 tadan), eng yaxshi javob, javob yozish | baza |
| `/forum/new` (`?board=`, `?anime=`) | yangi mavzu: boʻlim, shakl (muhokama/savol/soʻrovnoma), sarlavha, «Nima haqida» (anime, manga, personaj, studiya, fandub — 5 tagacha, qidiruv `GET /forum/pick?k=&q=`), matn | `POST /forum/new` |
| `/forum/arena`, `/forum/arena/{slug}` | mavsum yakunlari (nominatsiyalar) va personajlar turniri | nomzodlar — kawaii-api, ovozlar — baza (`arena_votes`) |
| `/forum/reports` | ochiq shikoyatlar (faqat maʼmuriyat) | baza |
| `/fandub/{slug}` | fandub sahifasi: statistika va ovozlashtirgan animelari | kawaii-api `/fandubs/{slug}`, `/fandubs/{slug}/titles` |
| `/search/quick?q=&t=` | tezkor qidiruv (HTML boʻlak), `t` — tab: animelar, fandublar, studiyalar (qolganlari — "tez orada") | kawaii-api `/titles?q=&kind=anime`, `/fandubs?q=` (60 s kesh), `/studios?q=` |
| `/catalog/peek/{id}` | katalog kartasiga sichqoncha ~1 s tursa chiqadigan oyna (HTML boʻlak): holati, sanasi, epizodlar, tavsif, janr va teglar | kawaii-api `/titles/{id}` (10 daqiqa xotirada) |
| `/random` | tasodifiy anime (eng mashhur ~600 tadan) — uning sahifasiga yoʻnaltiradi | kawaii-api `/titles` (kesh) |
| `/catalog/tags?q=` | filtrdagi teg takliflari (oʻzbekcha + inglizcha nom) | keshdagi teglar roʻyxati |
| `POST /age` | yosh tasdigʻi (kattalar uchun anime) — cookie qoʻyib qaytaradi | — |
| `/anime/{id}/episodes`, `/characters`, `/staff`, `/comments`, `/reviews`, `/replies/{id}` `?page=N` | "Yana yuklash" uchun HTML boʻlaklar | — |

## Asosiy imkoniyatlar

- **SPA** (`assets/app.js`, oxiri): havola bosilganda faqat `<main>` serverdan olinib almashadi — panellar, fon va
  menyu joyida. Bosilgan zahoti shu sahifa shaklidagi shimmer skelet, kontent kelganda u yumshoq almashadi.
  Havola ustida (yoki barmoq tekkanda) oldindan olinadi. Sahifalar `localStorage`da 30 daqiqa saqlanadi (24 ta,
  yangi versiyada tozalanadi, `no-store` javoblar saqlanmaydi) — qayta ochilganda darhol, yangisi fonda.
  Shu sessiyada ochilgan sahifada kirish animatsiyalari qayta oʻynamaydi. Xato boʻlsa — oddiy oʻtish; JS oʻchiq
  boʻlsa ham hamma narsa ishlaydi.
- **Yosh cheklovi** (`src/views/gate.rs`): ecchi, `nsfw_flags` yoki 18+ (R+) anime sahifasi oʻrniga serverda
  ogohlantirish (rasmlar umuman yuborilmaydi), Steam kabi tugʻilgan sana va masʼuliyat tasdigʻi. Eslab qolish —
  24 soat, 18 dan kichiklarga brauzer yopilguncha yopiq. Roʻyxatlarda bunday posterlar xira + "18+".
- **Rasm darajasida 18+** (`images.nsfw`, kawaii-api): Kawaii CC (upscale boʻlimi) tekshiradi. Kattalar animesida
  "toza" deb tasdiqlanmagan rasmlar xira, oddiy animelarda faqat uyatli deb belgilanganlari (`GalleryImage::hidden`).
- **Treylerlar**: avval Kawaii CDN'ga yuklangan MP4 (AV1, CC yuklaydi) — ostida oʻzbekcha nomi; yuklanmagan promo
  videolar vaqtincha YouTube'dan (faqat bosilganda). Brauzer AV1'ni oʻynatolmasa — shu videoning YouTube nusxasi.
- **Tezkor qidiruv**: kompyuterda qidiruv tugmasi yoki `/`, telefonda yuqoridagi qidiruv qatori; yozish toʻxtagach
  (250 ms) animelar va fandublar, ↑↓ bilan tanlash, Enter — katalog.
- **Telefon**: yuqorida faqat qidiruv qatori; profil, mavzu va boʻlimlar oʻngdan chiqadigan menyuda; pastki panelda
  tanlangan boʻlim oq.
- **Fon**: kompyuterda yengil piksel bulutlar (canvas, ~0.7 ms/kadr), telefonda yoʻq.

## Nega shunday qurilgan (tezlik)

- **Server tomonda chiziladi** (axum + maud): brauzerga tayyor HTML boradi, freymvork yoʻq.
- **Statik fayllar build paytida** (`build.rs`): nomiga mazmun xeshi qoʻshiladi, CSS/JS kichraytiriladi va oldindan
  brotli/gzip bilan siqiladi, binarga joylanadi. Fayllar 1 yil `immutable` keshlanadi (KAWAII_STANDARD §14),
  HTML — `no-cache`. Bosh va anime sahifalari 30 s oldindan siqilgan holda keshlanadi (`src/cache.rs`).
- **Rasmlar**: `width/height` (sakrash yoʻq), birinchi ekrandagi asosiy rasm `fetchpriority=high`, qolganlari
  `lazy`; kichik kartalarda API'ning `small` varianti. Yuklanguncha shimmer, kelgach yumshoq paydo boʻladi.
- **CSP**: inline skriptga faqat xeshi bilan ruxsat (mavzu skripti), tashqi skript yoʻq.

## Tuzilma

```
src/main.rs            ishga tushirish, marshrutlar, /health, SIGTERM, testlar
src/config.rs          sozlama (KAWAII_MANGA_ENV_FILE)
src/assets.rs          statik fayllarni berish (oldindan siqilgan)
src/api.rs             kawaii-api mijozi: turlar, parallel olish, kesh (Memo), katalog/qidiruv/fandub
src/cache.rs           oldindan siqilgan sahifa keshi
src/community.rs       forum namunasi (bazasiz ishga tushirilganda)
src/forum.rs           forum bazada: mavzular, postlar, layklar, soʻrovnomalar, kuzatish, shikoyatlar, Arena ovozlari
src/views/forum.rs     forum sahifalari va yozish yoʻllari
src/views/arena.rs     Arena: mavsum yakunlari, turnir, tadbirlar taqvimi
src/data.rs            bosh sahifa maʼlumotlari (hozircha namuna)
src/fmt.rs             "3 kun oldin", "28 302", oʻzbekcha yorliqlar
src/views/layout.rs    qobiq: yuqori panel, telefon qidiruvi, tezkor qidiruv oynasi, pastki panel, menyu, footer, CSP
src/views/home.rs      bosh sahifa
src/views/anime.rs     anime sahifasi va HTML boʻlaklar
src/views/catalog.rs   katalog va filtrlar
src/views/fandub.rs    fandub sahifasi
src/views/search.rs    tezkor qidiruv boʻlagi
src/views/gate.rs      yosh cheklovi
src/views/icons.rs     SVG toʻplam
tests/fixtures/        haqiqiy kawaii-api javoblari (anime sahifasi testi uchun)
assets/                app.css, app.js, theme.js, fonts/, img/
build.rs               statik fayllar: xesh, kichraytirish, siqish
deploy/                systemd, nginx, install.sh, package.sh (KAWAII_STANDARD §4)
```

`assets/app.js` tartibi: umumiy qism (menyu, mavzu, tezkor qidiruv, fon, shimmer, rasm koʻrish oynasi, roʻyxat
tanlash komponenti) → `initPage()` (sahifaga xos: karusel, anime sahifasi, katalog, yosh formasi) → SPA router.
`initPage` har SPA almashishda qayta ishga tushadi; oldingi sahifaning tinglovchilari, taymerlari va kuzatuvchilari
avtomatik tozalanadi (`runPage`).

## Forum: yozish yoʻllari

Hammasi `POST` (`X-Kawaii: 1`, shu saytdan, Kawaii ID bilan; tekshiruv — `views::me::writer`), javob — JSON yoki HTML boʻlak:

| Yoʻl | Nima |
|---|---|
| `POST /forum/new` | mavzu (`board`, `format`, `subject`, `refs` — `tur:id,…`, `body`, `spoiler`, `option1..6`) → `{ "url" }`. Biriktirilganlar serverda kawaii-api'dan qayta olinadi (nom, rasm, havola). Versus boʻlimida «A yoki B» sarlavhadan soʻrovnoma oʻzi yasaladi |
| `POST /forum/{id}/posts` | javob (`body`, `reply_to`) → post HTML. Kuzatuvchilarga bildirishnoma (`forum_reply`) |
| `POST /forum/{id}/vote`, `/follow`, `/solve`, `/mod` | soʻrovnoma ovozi; kuzatish; eng yaxshi javob (muallif); qadash/yopish/oʻchirish (maʼmuriyat) |
| `POST /forum/posts/{id}/like`, `/edit`, `/report`, `/resolve`; `DELETE /forum/posts/{id}` | layk; tahrirlash (oʻziniki); shikoyat; shikoyatni yopish (maʼmuriyat); oʻchirish (oʻziniki yoki maʼmuriyat) |
| `GET /forum/{id}/state`, `GET /forum/arena/state` | shaxsiy holat: yoqtirilganlar, ovoz, kuzatish, Arena ovozlari |
| `POST /forum/arena/vote` | Arena ovozi (`contest`, `slot`, `choice`); akkaunt kamida 7 kunlik (Kawaii ID profili) |

Flud cheklovi: 10 daqiqada 3 tadan koʻp mavzu, daqiqada 6 tadan koʻp xabar yoʻq.

## Fandub postlari

Fandub sahifasidagi "Postlar" tabi (YouTube kanalidagi "Hamjamiyat" kabi) va bosh sahifadagi "Fandublardan" qatori
(mehmonga — hamma fandublarning, obunasi borga — o'z fandublarining postlari, `GET /me/feed`). Post: matn, biriktirilganlar
(anime, personaj… — `GET /forum/pick`), so'rovnoma, layk, izohlar, qadash. Yozadi — fandub rahbari yoki moderatori
(kawaii-api a'zolari ro'yxati, Kawaii ID taxallusi bo'yicha) yoki sayt ma'muriyati. Yangi post — fandub qo'ng'iroqchasini
yoqqanlarga bildirishnoma (`fandub_post`). Rasm yuklash hozircha yo'q (R2'ga faqat kawaii-api yuklaydi — §16).

| Yoʻl | Nima |
|---|---|
| `GET /fandub/{id}/posts?before=`, `GET /fandub/{id}/posts/state?ids=` | eski postlar (HTML boʻlak); yozish huquqi, yoqtirilganlar, ovozlar |
| `POST /fandub/{key}/posts` | post (`body`, `refs`, `option1..4`) → post HTML |
| `POST /posts/{id}/like`, `/vote`, `/pin`, `/edit`; `DELETE /posts/{id}` | layk; soʻrovnoma; qadash (bittadan); tahrirlash (muallif); oʻchirish |
| `GET|POST /posts/{id}/comments`, `DELETE /posts/comments/{id}` | izohlar |

Fandub sahifasidagi animelar roʻyxati cheksiz: keyingi sahifa `X-Fragment: 1` bilan boʻlak boʻlib keladi.

## Ishga tushirish

```bash
cargo run                         # http://127.0.0.1:8510 (BIND bilan oʻzgartiriladi)
cargo test
```

Diqqat: `cargo test` alohida test binarini quradi — ishlab turgan serverni yangilash uchun `cargo build` kerak.
Serverga oʻrnatish: `deploy/README.md` (domen hali ulanmagan).

## Scraping himoyasi (`src/guard.rs`)

Ochiq saytni scrape qilishni butunlay imkonsiz qilib bo'lmaydi, lekin qimmat va sekin qilinadi:

- **Vositalar** (curl, wget, python-requests, scrapy, Go-http-client, HeadlessChrome, puppeteer, …) va User-Agent'siz so'rov → 403.
- **AI/SEO crawlerlar** (GPTBot, ClaudeBot, CCBot, Bytespider, Ahrefs, Semrush, …) → 403 va `robots.txt` da taqiq.
- **Qidiruv tizimlari** (Google, Bing, Yandex, Apple) teskari DNS bilan tasdiqlanadi; soxta "Googlebot" oddiy mijoz kabi cheklanadi.
  Telegram/WhatsApp kabi havola ko'rinishi botlari ishlaydi.
- **Tezlik — sessiya bo'yicha** (`kv_s` cookie): mobil operatorlar CGNAT ishlatgani uchun (minglab odam bitta IP da) cheklov IP ga emas,
  har brauzerga beriladi — zaxira 60 (yangi sessiyada 30), sekundiga 1. Cookie'siz so'rovlar IP bo'yicha (60, sekundiga 1),
  bitta IP dan daqiqasiga ~60 ta yangi sessiya. 10 daqiqada 20 marta oshsa — 30 daqiqaga blok. Oldindan yuklash (`x-spa: prefetch`)
  va tezkor qidiruv limitdan oshsa ham blokka hisoblanmaydi.
- **Tuzoq**: footer'dagi ko'rinmas havola (`/sitemap-v2`, `robots.txt` da taqiqlangan) — ochgan sessiya 24 soatga, cookie'siz IP 1 soatga bloklanadi.
- IP: ulanish lokal nginx'dan bo'lsa `CF-Connecting-IP`, keyin `X-Real-IP` (boshqa holatda sarlavhaga ishonilmaydi).

Kuchliroq himoya — Cloudflare'da: *Bot Fight Mode*, *Block AI bots*, WAF rate limiting. Ma'lumot kawaii-api'dan ochiq keladi,
shuning uchun API'ning o'z cheklovi ham kerak (sayt himoyasini chetlab o'tib API'ni to'g'ridan-to'g'ri o'qish mumkin).
Lokal sinovda Playwright'ga oddiy Chrome User-Agent bering (aks holda "HeadlessChrome" sifatida 403).

## Animatsiyalar

Faqat `transform` va `opacity` (GPU, sahifa qayta joylashtirilmaydi), bitta egri chiziq (`--ease`). Boʻlimlar
ekranga kirganda paydo boʻladi (`.reveal`, sessiyada birinchi marta), ochish/yopishda roʻyxat balandligi silliq
oʻzgaradi va yopishda tugma joyida qoladi. "Harakatni kamaytirish" yoqilgan boʻlsa hammasi oʻchadi.
