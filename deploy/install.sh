#!/usr/bin/env bash
# Kawaii standart o'rnatuvchi (kawaii-id, kawaii-radio bilan bir xil). Odatda serverdagi kawaii-pull chaqiradi:
#   release.sh kawaii-manga (admin kompyuteri) → R2 → kawaii-pull (root) → shu skript.
# Papkalar: /opt/kawaii-manga/{releases,current}, /etc/kawaii-manga/env, /var/lib/kawaii-manga.
# Oldingi versiyaga qaytish: sudo bash /opt/kawaii-manga/current/install.sh --rollback
set -Eeuo pipefail
NAME=kawaii-manga
UNITS=(kawaii-manga)
SITE=kawaii-manga
ROOT="/opt/$NAME"
ENV_FILE="/etc/$NAME/env"
KEEP=3

health() { # javob berishini kutadi
    local url
    for url in 127.0.0.1:8510/health; do
        local ok=0
        for _ in $(seq 1 30); do
            curl -fsS -m 3 -o /dev/null "http://$url" && { ok=1; break; }
            sleep 1
        done
        [[ $ok == 1 ]] || { echo "✖ javob yo'q: $url" >&2; return 1; }
    done
}
restart() { systemctl daemon-reload; systemctl restart "${UNITS[@]/%/.service}"; }
logs() { for u in "${UNITS[@]}"; do journalctl -u "$u" -n 15 --no-pager -o cat || true; done; }

if [[ "${1:-}" == --rollback ]]; then
    cur="$(readlink -f "$ROOT/current")"
    prev="$(ls -1dt "$ROOT"/releases/* | grep -vxF "$cur" | head -n1)"
    [[ -n "$prev" ]] || { echo "oldingi versiya yo'q" >&2; exit 1; }
    ln -sfn "$prev" "$ROOT/current.new" && mv -Tf "$ROOT/current.new" "$ROOT/current"
    restart; health; echo "✔ qaytarildi: $(basename "$prev")"; exit 0
fi

SRC="$(cd "$(dirname "$0")" && pwd)"
SHA="$(cut -c1-7 "$SRC/REVISION" 2>/dev/null || echo manual)"
REL="$ROOT/releases/$(date +%Y%m%d-%H%M%S)-$SHA"

id "$NAME" >/dev/null 2>&1 || useradd --system --home "/var/lib/$NAME" --shell /usr/sbin/nologin "$NAME"
install -d -o "$NAME" -g "$NAME" -m 750 "/var/lib/$NAME"
install -d -m 755 "$ROOT/releases"
install -d -m 750 -g "$NAME" "/etc/$NAME"
mkdir -p "$REL"
cp -a "$SRC/." "$REL/"
# GitHub artifact fayl huquqlarini saqlamaydi — binarlarga ishga tushirish huquqi shu yerda beriladi.
chown -R root:root "$REL"
find "$REL" -type d -exec chmod 755 {} +
find "$REL" -type f -exec chmod 644 {} +
chmod 755 "$REL"/bin/* "$REL/install.sh"
install -m 644 "$SRC"/systemd/*.service /etc/systemd/system/
systemctl daemon-reload

# Sozlama hali ko'chirilmagan — faqat release joylanadi, ishlab turgan servisga tegilmaydi.
if [[ ! -f "$ENV_FILE" ]]; then
    ln -sfn "$REL" "$ROOT/current"
    echo "⚠ $ENV_FILE yo'q — release joylandi, servislar ishga tushirilmadi: $REL"
    exit 0
fi

prev="$(readlink -f "$ROOT/current" 2>/dev/null || true)"
ln -sfn "$REL" "$ROOT/current.new" && mv -Tf "$ROOT/current.new" "$ROOT/current"
systemctl enable "${UNITS[@]/%/.service}" >/dev/null 2>&1
restart
if ! health; then
    logs
    if [[ -n "$prev" && -d "$prev" ]]; then
        echo "✖ yangi versiya ishlamadi — oldingisiga qaytarilmoqda: $(basename "$prev")" >&2
        ln -sfn "$prev" "$ROOT/current.new" && mv -Tf "$ROOT/current.new" "$ROOT/current"
        restart; health || true
    fi
    exit 1
fi

# nginx: sozlama xato bo'lsa eskisi qoladi
conf="/etc/nginx/sites-available/$SITE"
if ! cmp -s "$SRC/nginx.conf" "$conf"; then
    old=""; [[ -f "$conf" ]] && { old="$(mktemp)"; cp -a "$conf" "$old"; }
    install -m 644 "$SRC/nginx.conf" "$conf"; ln -sfn "$conf" "/etc/nginx/sites-enabled/$SITE"
    if nginx -t 2>/dev/null; then systemctl reload nginx; else
        echo "⚠ nginx sozlamasi xato — eskisi qaytarildi" >&2
        if [[ -n "$old" ]]; then cp -a "$old" "$conf"; else rm -f "$conf" "/etc/nginx/sites-enabled/$SITE"; fi
    fi
    [[ -n "$old" ]] && rm -f "$old"
fi

cur="$(readlink -f "$ROOT/current")"
# O'chiriladigan versiya bo'lmasa grep 1 qaytaradi — bu xato emas.
{ ls -1dt "$ROOT"/releases/* | tail -n +$((KEEP + 1)) | grep -vxF "$cur" | grep -vxF "${prev:-/}" || true; } | xargs -r rm -rf
echo "✔ $NAME: $(basename "$REL")"
