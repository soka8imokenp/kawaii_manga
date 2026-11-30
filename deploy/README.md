# kawaii-manga: serverga o'rnatish

Reliz: admin kompyuterida `release.sh kawaii-manga` (KAWAII_STANDARD §4) → R2 → serverdagi `kawaii-pull` (har daqiqa) → `install.sh` →
`/health` → xato bo'lsa oldingi versiyaga avtomatik qaytish. GitHub'da faqat kod turadi.

| | |
|---|---|
| Servis | `kawaii-manga` (systemd, foydalanuvchi `kawaii-manga`), `127.0.0.1:8510` |
| Kod | `/opt/kawaii-manga/releases/<vaqt>-<commit>`, ishlayotgani `/opt/kawaii-manga/current` (oxirgi 3 tasi saqlanadi) |
| Sozlama | `/etc/kawaii-manga/env` (`640 root:kawaii-manga`), namuna: `.env.example` |
| Doimiy fayllar | `/var/lib/kawaii-manga` |
| Domen | `manga.kawaii.uz` (nginx: `deploy/nginx.conf`, sertifikat `/etc/ssl/kawaii`) |

Statik fayllar (CSS, JS, shriftlar, rasmlar) binar ichida — alohida papka kerak emas.

## Birinchi o'rnatish (bir marta, root)

```bash
# 1. Serverda /etc/kawaii-pull/services ga kawaii-manga qo'shilgan bo'lishi kerak (kawaii-api/deploy/release/setup-pull.sh)
# 2. Cloudflare'da manga.kawaii.uz DNS yozuvi, so'ng release.sh kawaii-manga. Birinchi deploy `kawaii-manga` foydalanuvchisi va
#    /etc/kawaii-manga papkasini yaratadi; env yo'qligi uchun servis hali ishga tushmaydi.
# 3. Sozlama, keyin qayta o'rnatish: rm /var/lib/kawaii-pull/kawaii-manga.failed (kawaii-pull 1 daqiqada qayta urinadi)
printf 'BIND=127.0.0.1:8510\n' > /etc/kawaii-manga/env
chown root:kawaii-manga /etc/kawaii-manga/env && chmod 640 /etc/kawaii-manga/env
# 4. Monitoring: /etc/kawaii/monitor.env dagi HEALTH_URLS ga https://manga.kawaii.uz/health (KAWAII_STANDARD §12)
```

```bash
systemctl status kawaii-manga
journalctl -u kawaii-manga -f
curl -s https://manga.kawaii.uz/health
sudo bash /opt/kawaii-manga/current/install.sh --rollback   # oldingi versiyaga qaytish
```
