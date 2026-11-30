# Kawaii Manga — manga.kawaii.uz

Manga, manhwa, manhua va ranobe oʻzbek tilida — bir joyda. Rust (axum + maud) serverda chiziladi, ustida kichik SPA
qatlami bor. Dizayn tizimi, akkaunt (Kawaii ID) va profil qobigʻi — Kawaii Anime bilan bir xil; roʻyxatlar, izohlar va
sharhlar — shu servisning oʻz bazasida.

## Maʼlumot

kawaii-api'da hammasi `kind=manga`: ranobe — `format=NOVEL`, manhwa va manhua alohida format emas, mamlakati bilan
ajraladi (`country=KR` / `CN`). Sayt turi ↔ API soʻrovi — `src/kinds.rs`. Boblar (sahifalar, ranobe matni) kawaii-api'da
yoʻq — oʻquvchi keyingi bosqichda.

## Sahifalar

| Yoʻl | Nima | Maʼlumot |
|---|---|---|
| `/` | kun tanlovi va haftaning topi, toʻrt tur (muqovalar va soni), javonlar: mashhur, eng yuqori baho, davom etmoqda, ranobe; soʻnggi sharhlar | kawaii-api `GET /titles` (2 daqiqa kesh), sharhlar — baza |
| `/catalog` (`?type=manga\|manhwa\|manhua\|ranobe`) | katalog: tur tablari, qidiruv, tartib, filtrlar (janr/teg bor-yoʻq, holat, yil, baho, asl manba, nashriyot), sahifalash | kawaii-api `GET /titles`, `/genres`, `/tags` |
| `/manga`, `/manhwa`, `/manhua`, `/ranobe` | katalogning shu turiga (308) | — |
| `/manga/{id}` | asar sahifasi: banner, tablar (Asosiy / Boblar / Personajlar / Mualliflar / Izohlar / Sharhlar), tavsif va teglar, anime moslashuvlari (anime.kawaii.uz'ga), bogʻliq asarlar, maʼlumot (hajmi, mualliflar, nashriyot, nashr) | kawaii-api: title, personajlar, jamoa, bogʻliqlar |
| `/manga/{id}/characters`, `/staff` | toʻliq roʻyxatlar | kawaii-api |
| `/profil`, `/u/{username}` | profil (Kawaii qobigʻi) | Kawaii ID + baza |
| `/notifications` | bildirishnomalar | baza |

Personaj va odam sahifalari, forum va radio — hozircha anime.kawaii.uz'da (umumiy hamjamiyat, maʼlumot bir xil).

## Nega shunday qurilgan (tezlik)

- **Server tomonda chiziladi** (axum + maud): brauzerga tayyor HTML boradi, freymvork yoʻq.
- **Statik fayllar build paytida** (`build.rs`): nomiga mazmun xeshi qoʻshiladi, CSS/JS kichraytiriladi va oldindan
  brotli/gzip bilan siqiladi, binarga joylanadi. Fayllar 1 yil `immutable` keshlanadi (KAWAII_STANDARD §14),
  HTML — `no-cache`. Bosh va asar sahifalari 30 s oldindan siqilgan holda keshlanadi (`src/cache.rs`).
- **Rasmlar**: `width/height` (sakrash yoʻq), birinchi ekrandagi asosiy rasm `fetchpriority=high`, qolganlari
  `lazy`; kichik kartalarda API'ning `small` varianti. Yuklanguncha shimmer, kelgach yumshoq paydo boʻladi.
- **CSP**: inline skriptga faqat xeshi bilan ruxsat (mavzu skripti), tashqi skript yoʻq.

## Tuzilma

```
src/main.rs            ishga tushirish, marshrutlar, /health, SIGTERM, testlar
src/config.rs          sozlama (KAWAII_MANGA_ENV_FILE)
src/assets.rs          statik fayllarni berish (oldindan siqilgan)
src/api.rs             kawaii-api mijozi: turlar, parallel olish, kesh (Memo), katalog/qidiruv
src/kinds.rs           asar turlari (manga, manhwa, manhua, ranobe) ↔ kawaii-api soʻrovi
src/cache.rs           oldindan siqilgan sahifa keshi
src/social.rs, lists.rs  baza: roʻyxatlar, sevimlilar, izohlar, sharhlar, bildirishnomalar
src/fmt.rs             "3 kun oldin", "28 302", oʻzbekcha yorliqlar
src/views/layout.rs    qobiq: yuqori panel, telefon qidiruvi, tezkor qidiruv oynasi, pastki panel, menyu, footer, CSP
src/views/home.rs      bosh sahifa
src/views/title.rs     asar sahifasi va HTML boʻlaklar
src/views/catalog.rs   katalog, tur tablari va filtrlar
src/views/search.rs    tezkor qidiruv boʻlagi
src/views/gate.rs      yosh cheklovi
src/views/icons.rs     SVG toʻplam
tests/fixtures/        haqiqiy kawaii-api javoblari (asar sahifasi testi uchun)
assets/                app.css, app.js, theme.js, fonts/, img/
build.rs               statik fayllar: xesh, kichraytirish, siqish
deploy/                systemd, nginx, install.sh, package.sh (KAWAII_STANDARD §4)
```

`assets/app.js` tartibi: umumiy qism (menyu, mavzu, tezkor qidiruv, fon, shimmer, rasm koʻrish oynasi, roʻyxat
tanlash komponenti) → `initPage()` (sahifaga xos: asar sahifasi, katalog, yosh formasi) → SPA router.
`initPage` har SPA almashishda qayta ishga tushadi; oldingi sahifaning tinglovchilari, taymerlari va kuzatuvchilari
avtomatik tozalanadi (`runPage`).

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
