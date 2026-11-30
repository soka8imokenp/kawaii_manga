// Kawaii Player — saytdagi umumiy pleyer (epizodlar, treylerlar). Server qobig'i: src/views/player.rs.
// `app.js` sahifada `[data-kp]` bo'lsa shu faylni yuklaydi va `KawaiiPlayer.mount(el, signal)` ni chaqiradi.
// Bosilmaguncha hech narsa yuklanmaydi; video havolasi kawaii-api'dan Kawaii ID bilan olinadi. Kawaii Pass'siz
// epizodlar 360p (cheklov serverda), 1080p doim oltin rangda — Pass bo'lmasa "qulflangan".
(function () {
"use strict";
var SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];
var ic = function (id) { return '<svg class="i" aria-hidden="true"><use href="#i-' + id + '"></use></svg>'; };
var esc = function (t) { return String(t == null ? "" : t).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); };
var clock = function (s) {
s = Math.max(0, Math.floor(s || 0));
var h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, x = s % 60;
return (h ? h + ":" + (m < 10 ? "0" : "") : "") + m + ":" + (x < 10 ? "0" : "") + x;
};
var ls = {
get: function (k) { try { return localStorage.getItem(k); } catch (e) { return null; } },
set: function (k, v) { try { localStorage.setItem(k, v); } catch (e) {} },
del: function (k) { try { localStorage.removeItem(k); } catch (e) {} }
};
var ss = {
get: function (k) { try { return sessionStorage.getItem(k); } catch (e) { return null; } },
set: function (k, v) { try { sessionStorage.setItem(k, v); } catch (e) {} },
del: function (k) { try { sessionStorage.removeItem(k); } catch (e) {} }
};
// Kim kirgan (bitta sahifa yuklanishi davomida bir marta; kirish uchun baribir to'liq qayta yuklanadi). `app.js`
// sarlavhadagi avatar uchun ham shu so'rovdan foydalanadi (`window.KawaiiMe`).
var me = null;
var whoami = function () {
if (!me) me = fetch("/play/me")
.then(function (r) { if (r.status === 401) return null; if (!r.ok) throw new Error(r.status); return r.json(); })
.catch(function (e) { me = null; throw e; });
return me;
};
var hlsP = null;
var loadHls = function (src) {
if (window.Hls) return Promise.resolve(window.Hls);
if (!hlsP) hlsP = new Promise(function (ok, bad) {
var s = document.createElement("script");
s.src = src;
s.onload = function () { ok(window.Hls); };
s.onerror = function () { hlsP = null; bad(new Error("hls")); };
document.head.append(s);
});
return hlsP;
};
// MSE bo'lsa — hls.js (sifat/ovoz/subtitr tanlovi hamma brauzerda bir xil); yo'q bo'lsa (eski iPhone) — o'zi
var wantHls = function (v) { return !!(window.MediaSource || window.ManagedMediaSource) || !v.canPlayType("application/vnd.apple.mpegurl"); };
var av1 = function (v) {
var t = 'video/mp4; codecs="av01.0.08M.08"';
return !!((window.MediaSource && MediaSource.isTypeSupported && MediaSource.isTypeSupported(t)) || v.canPlayType(t));
};
var hms = function (s) { return s.split(":").map(parseFloat).reduce(function (a, x) { return a * 60 + x; }, 0); };
// Klaviatura: oxirgi bosilgan/fokusdagi pleyer
var activeRoot = null;

function mount(root, sig) {
if (root.__kp) return;
root.__kp = true;
var d = root.dataset;
var q = function (s, el) { return (el || root).querySelector(s); };
var stage = q(".kp-stage"), video = q(".kp-video"), big = q("[data-kp-play]"), msg = q(".kp-msg"), cover = q(".kp-cover");
var items = [].map.call(root.querySelectorAll(".kp-items > li"), function (li) {
var x = li.dataset;
return {
kind: x.kind, id: x.id, yt: x.yt || null, href: x.href || null, poster: x.poster || null,
title: x.title || "", sub: x.sub || "", dur: +x.dur || 0, here: x.current != null,
q: (x.q || "").split(",").map(function (s) { return parseInt(s, 10); }).filter(Boolean).sort(function (a, b) { return b - a; })
};
});
if (!items.length) return;
var cur = Math.max(0, items.findIndex(function (x) { return x.here; }));
var many = items.length > 1;
var hls = null, yt = null, meta = null, retries = 0, saved = 0, idleT = 0, nextT = 0, thumbs = null, seq = 0, lastPointer = "mouse", dragging = false;
var opt = { signal: sig };

// ── Boshqaruv paneli (birinchi bosilganda ko'rinadi) ──────────────────────────────────────────────────
var ui = document.createElement("div");
ui.className = "kp-ui";
var canPip = !!(document.pictureInPictureEnabled && video.requestPictureInPicture);
ui.innerHTML =
'<div class="kp-top"><div class="kp-title"><b></b><span></span></div></div>' +
'<div class="kp-bottom">' +
'<div class="kp-seek" role="slider" tabindex="0" aria-label="Vaqt" aria-valuemin="0" aria-valuenow="0">' +
'<div class="kp-rail"><i class="kp-buf"></i><i class="kp-done"></i><i class="kp-knob"></i></div>' +
'<div class="kp-tip" hidden><span class="kp-thumb"></span><b></b></div></div>' +
'<div class="kp-row">' +
'<button class="kp-btn" type="button" data-a="play" aria-label="Ijro / pauza" title="Ijro / pauza (K)">' + ic("play") + "</button>" +
'<button class="kp-btn kp-skip" type="button" data-a="back10" aria-label="10 soniya orqaga" title="10 s orqaga (J)">' + ic("replay") + "<i>10</i></button>" +
'<button class="kp-btn kp-skip is-fwd" type="button" data-a="fwd10" aria-label="10 soniya oldinga" title="10 s oldinga (L)">' + ic("replay") + "<i>10</i></button>" +
(many ? '<button class="kp-btn" type="button" data-a="next" aria-label="Keyingi" title="Keyingi (Shift+N)">' + ic("next") + "</button>" : "") +
// Ovoz: tugma va doim ko'rinadigan ingichka surgich (to'lgan qismi binafsha, dumaloq tutqich ustiga kelganda kattalashadi)
'<div class="kp-vol"><button class="kp-btn" type="button" data-a="mute" aria-label="Ovozni oʻchirish" title="Ovoz (M)">' + ic("volume") + "</button>" +
'<input type="range" min="0" max="1" step="0.02" value="1" aria-label="Ovoz balandligi"></div>' +
'<span class="kp-time"><b>0:00</b><span> / </span><span class="kp-dur">0:00</span></span>' +
'<span class="kp-sp"></span>' +
'<button class="kp-btn kp-set" type="button" data-a="menu" aria-label="Sozlamalar" aria-haspopup="true" aria-expanded="false" title="Sozlamalar: sifat, subtitr, tezlik">' + ic("settings") + '<span class="kp-qb" hidden></span></button>' +
(canPip ? '<button class="kp-btn kp-pip" type="button" data-a="pip" aria-label="Rasm ichida rasm" title="Rasm ichida rasm — boshqa varaqda ham koʻrish (P)">' + ic("pip") + "</button>" : "") +
'<button class="kp-btn" type="button" data-a="fs" aria-label="Toʻliq ekran" title="Toʻliq ekran (F)">' + ic("fullscreen") + "</button>" +
"</div></div>";
var menu = document.createElement("div");
menu.className = "kp-menu sb sb-dark";
menu.hidden = true;
var upnext = document.createElement("div");
upnext.className = "kp-upnext";
upnext.hidden = true;
stage.append(ui, menu, upnext);
var seek = q(".kp-seek", ui), rail = q(".kp-rail", ui), done = q(".kp-done", ui), buf = q(".kp-buf", ui), knob = q(".kp-knob", ui);
var tip = q(".kp-tip", ui), tipThumb = q(".kp-thumb", ui), tipTime = q(".kp-tip b", ui);
var tNow = q(".kp-time b", ui), tDur = q(".kp-dur", ui), vol = q(".kp-vol input", ui), qb = q(".kp-qb", ui);
var btn = function (a) { return q('[data-a="' + a + '"]', ui); };

// ── Ovoz (fandub) va subtitr: pleyer yonidagi panel (`player.rs::voice_panel`) ───────────────────────────
// Foydalanuvchi qaysi fandubda ko'rsa — o'sha fandub uchun hisoblanadi, shuning uchun 2+ fandub bo'lsa so'raymiz.
var choose = q("[data-kp-voices]") || document.querySelector("[data-kp-voices]");
var voices = choose ? [].map.call(choose.querySelectorAll("[data-voice]"), function (b) {
return { id: b.dataset.voice, track: b.dataset.track, name: b.dataset.name, logo: b.dataset.logo || null, el: b };
}) : [];
var vKey = choose ? choose.dataset.key : null;
var uzSub = !!(choose && choose.hasAttribute("data-uzsub"));
// Subtitr tanlovi: null — avtomatik (yaponcha ovozda yoqiladi), "uz" — doim, "off" — o'chiq
var subPref = vKey ? ls.get(vKey + "-sub") : null;
var voice = null, voiceApplied = false;
var findVoice = function (id) { return voices.filter(function (v) { return v.id === id; })[0] || null; };
var voiceByTrack = function (url, name) {
return voices.filter(function (v) { return (url || "").indexOf("/audio/" + v.track + "/") >= 0 || name === v.track; })[0] || null;
};
// Saqlangan tanlov → bitta fandub bo'lsa o'sha → fandub yo'q bo'lsa yaponcha → aks holda so'raymiz (null)
var autoVoice = function () {
var saved = vKey ? ls.get(vKey) : null, v = saved ? findVoice(saved) : null;
// Pass'siz yaponcha mumkin emas — saqlangan bo'lsa ham fandubga o'tamiz
if (v && !(v.id === "ja" && passKnown === false)) return v;
var fds = voices.filter(function (x) { return x.id !== "ja"; });
if (fds.length === 1) return fds[0];
if (!fds.length) return findVoice("ja");
return null;
};
// Kawaii Pass holati (`/play/me` yoki playback javobi): null — noma'lum, false — yo'q (yaponcha ovoz, subtitr,
// 1080p va tezlik qulflanadi — server ham bermaydi, bu faqat ko'rinish)
var passKnown = null;
var markLocks = function () {
voices.forEach(function (v) {
var lock = v.id === "ja" && passKnown === false;
v.el.classList.toggle("is-lock", lock);
var tag = q(".kp-voice-lock", v.el);
if (lock && !tag) v.el.insertAdjacentHTML("beforeend", '<span class="kp-voice-lock">' + ic("lock") + "<em>Pass</em></span>");
if (!lock && tag) tag.remove();
});
};
var renderVoice = function () {
voices.forEach(function (v) { v.el.classList.toggle("is-on", v === voice); v.el.setAttribute("aria-pressed", v === voice ? "true" : "false"); });
if (!choose) return;
[].forEach.call(choose.querySelectorAll("[data-sub]"), function (b) {
var on = b.dataset.sub === (subPref || (voice && voice.id === "ja" ? "uz" : "off"));
b.classList.toggle("is-on", on);
b.setAttribute("aria-pressed", on ? "true" : "false");
});
};
var setVoice = function (v) {
voice = v;
if (v && vKey) ls.set(vKey, v.id);
renderVoice();
};
// Ijro boshlanganda (va treklar yangilanganda bir marta): tanlangan ovoz; yaponcha bo'lsa — o'zbekcha subtitr
var applyVoice = function (force) {
if (!hls || !voice || (voiceApplied && !force)) return;
var at = hls.audioTracks || [], idx = -1;
at.forEach(function (a, i) { if ((a.url || "").indexOf("/audio/" + voice.track + "/") >= 0 || a.name === voice.track) idx = i; });
if (idx < 0) return;
voiceApplied = true;
if (hls.audioTrack !== idx) hls.audioTrack = idx;
applySub();
};
var applySub = function () {
if (!hls) return;
var st = hls.subtitleTracks || [];
var want = subPref ? subPref === "uz" : !!(voice && voice.id === "ja" && uzSub);
if (want && st.length) { hls.subtitleTrack = 0; hls.subtitleDisplay = true; }
else hls.subtitleDisplay = false;
};
// Ovoz hali tanlanmagan (2+ fandub): pleyerda qisqa xabar, yondagi panel ajralib ko'rinadi
var showChoose = function () {
if (!choose) return;
renderVoice();
cover0(false);
say("<b>Ovozni tanlang</b><span>Yondagi roʻyxatdan fandubni tanlang — tanlov shu anime uchun eslab qolinadi.</span>");
choose.classList.remove("is-ask");
void choose.offsetWidth;
choose.classList.add("is-ask");
var first = q(".vp-item", choose);
if (first) first.focus({ preventScroll: true });
};
var hideChoose = function () { if (choose) choose.classList.remove("is-ask"); };
if (choose) choose.addEventListener("click", function (e) {
var tab = e.target.closest("[data-vp-tab]");
if (tab) {
[].forEach.call(choose.querySelectorAll("[data-vp-tab]"), function (t) { var on = t === tab; t.classList.toggle("is-on", on); t.setAttribute("aria-selected", on ? "true" : "false"); });
[].forEach.call(choose.querySelectorAll("[data-vp]"), function (l) { l.hidden = l.dataset.vp !== tab.dataset.vpTab; });
return;
}
var sb = e.target.closest("[data-sub]");
if (sb) {
if (sb.dataset.sub === "uz" && passKnown === false) return passOffer("voice");
subPref = sb.dataset.sub;
if (vKey) ls.set(vKey + "-sub", subPref);
applySub();
renderVoice();
buildMenu();
return;
}
var b = e.target.closest("[data-voice]");
if (!b) return;
activeRoot = root;
if (b.classList.contains("is-lock")) return passOffer("voice");
setVoice(findVoice(b.dataset.voice));
hideChoose();
if (root.classList.contains("is-on") && hls) { applyVoice(true); buildMenu(); var p = video.play(); if (p && p.catch) p.catch(function () {}); }
else { say(""); start(cur); }
});

var v0 = parseFloat(ls.get("kv-vol"));
if (v0 >= 0 && v0 <= 1) { video.volume = v0; vol.value = v0; }
if (ls.get("kv-muted") === "1") video.muted = true;
var paintVol = function () { var v = video.muted ? 0 : video.volume; vol.value = v; vol.style.setProperty("--v", Math.round(v * 100) + "%"); };
paintVol();

// ── Holat ─────────────────────────────────────────────────────────────────────────────────────────────
var say = function (html) { msg.innerHTML = html || ""; msg.hidden = !html; msg.classList.remove("is-pass"); };
var busy = function (on) { root.classList.toggle("is-loading", !!on); };
var posKey = function () { var it = items[cur]; return it.kind === "episode" ? "kv-pos-" + it.id : null; };
// Tomosha tarixi va kunlik vaqt (profil, shu qurilmada): `kv-history` — oxirgi 60 epizod (qolgan joyi bilan),
// `kv-watch` — kun → soniya (120 kun). Sayt bazasi paydo bo'lganda serverga o'tadi
var HIST = "kv-history", WATCH = "kv-watch", watched = 0, lastT = null;
var day = function () { var t = new Date(), p = function (n) { return (n < 10 ? "0" : "") + n; }; return t.getFullYear() + "-" + p(t.getMonth() + 1) + "-" + p(t.getDate()); };
var remember = function () {
var it = items[cur];
if (it.kind !== "episode" || !d.anime || !(video.currentTime > 5)) return;
var list;
try { list = JSON.parse(ls.get(HIST) || "[]"); } catch (e) { list = []; }
if (!Array.isArray(list)) list = [];
list = list.filter(function (x) { return x && x.id !== it.id; });
list.unshift({ id: it.id, href: it.href || location.pathname, anime: d.anime, animeHref: d.animeHref || "", title: it.title, sub: it.sub, img: it.poster || "",
pos: Math.floor(video.currentTime), dur: Math.floor(video.duration || it.dur || 0), at: Date.now() });
ls.set(HIST, JSON.stringify(list.slice(0, 60)));
sync(it);
};
// Kirgan bo'lsa — tarix saytning bazasiga ham (hamma qurilmada bir xil): ko'pi bilan 30 s da bir marta, pauzada darhol
var syncedAt = 0;
var sync = function (it, now) {
var tid = +(String(d.animeHref || "").match(/\/anime\/(\d+)/) || [])[1];
if (!tid || !document.documentElement.classList.contains("is-in")) return;
if (!now && Date.now() - syncedAt < 30000) return;
syncedAt = Date.now();
var b = new URLSearchParams({ episode: it.id, title: tid, pos: Math.floor(video.currentTime), dur: Math.floor(video.duration || it.dur || 0),
anime: d.anime || "", name: (it.sub ? it.sub + " · " : "") + (it.title || ""), img: it.poster || "", href: it.href || location.pathname });
fetch("/me/progress", { method: "POST", credentials: "same-origin", headers: { "x-kawaii": "1", "content-type": "application/x-www-form-urlencoded" }, body: b, keepalive: true }).catch(function () {});
};
var flushWatch = function () {
if (watched < 1) return;
var m;
try { m = JSON.parse(ls.get(WATCH) || "{}"); } catch (e) { m = {}; }
if (!m || typeof m !== "object") m = {};
var k = day();
m[k] = Math.round((m[k] || 0) + watched);
watched = 0;
Object.keys(m).sort().slice(0, -120).forEach(function (x) { delete m[x]; });
ls.set(WATCH, JSON.stringify(m));
};
var save = function () {
var k = posKey();
if (k && video.currentTime > 10 && !(video.duration && video.currentTime > video.duration - 20)) ls.set(k, String(Math.floor(video.currentTime)));
};
var saveAll = function () { save(); remember(); flushWatch(); };
var resume = function () {
var k = posKey(), p = k ? +ls.get(k) : 0;
if (p > 10 && (!video.duration || p < video.duration - 20)) video.currentTime = p;
};
var syncHead = function () {
var it = items[cur];
q(".kp-title b", ui).textContent = it.title;
q(".kp-title span", ui).textContent = it.sub || "";
if (cover && cover.tagName === "IMG" && it.poster && !cover.src.endsWith(it.poster)) cover.src = it.poster;
// Sahifadagi kartalar (treylerlar) — joriysini belgilash
if (scope) [].forEach.call(scope.querySelectorAll("[data-kp-goto]"), function (b) { b.classList.toggle("is-on", +b.dataset.kpGoto === cur); });
};
var isFs = function () { return (document.fullscreenElement || document.webkitFullscreenElement) === root; };
var exitFs = function () { if (isFs()) (document.exitFullscreen || document.webkitExitFullscreen).call(document); };
var teardown = function () {
saveAll();
seq++;
clearTimeout(nextT);
upnext.hidden = true;
menu.hidden = true;
root.classList.remove("has-menu");
if (hls) { hls.destroy(); hls = null; }
if (yt) { yt.remove(); yt = null; }
video.pause();
video.removeAttribute("src");
try { video.load(); } catch (e) {}
meta = null; thumbs = null; retries = 0; voiceApplied = false;
root.classList.remove("is-yt", "is-ended");
qb.hidden = true;
};
if (sig) sig.addEventListener("abort", function () { teardown(); exitFs(); });
// Muqova holati: video yashirin. Xabar (kirish, xato) chiqsa katta ▶ yashiriladi — xabar uning o'rnini oladi
var cover0 = function (withPlay) {
root.classList.remove("is-on", "is-yt");
video.hidden = true;
big.hidden = !withPlay;
busy(false);
};
var needLogin = function () {
cover0(false);
var u = d.login + "?return=" + encodeURIComponent(location.href);
say('<img class="kp-msg-id" src="' + esc(d.idLogo) + '" alt="Kawaii ID" width="88" height="78"><b>Tomosha qilish uchun Kawaii ID bilan kiring</b>' +
"<span>Kirgandan keyin shu videoga qaytasiz.</span>" +
'<a class="btn-watch" href="' + esc(u) + '">Kawaii ID bilan kirish</a>');
};
var oops = function (title, sub) {
teardown();
cover0(false);
say("<b>" + esc(title) + "</b>" + (sub ? "<span>" + esc(sub) + "</span>" : "") +
'<button class="btn-ghost kp-retry" type="button" data-a="retry">' + ic("replay") + "<span>Qayta urinish</span></button>");
};
// Kawaii Pass kerak bo'lgan narsa bosilganda: oltin karta (video to'xtaydi; "Davom etish" — qaytadi)
var PASS_TITLE = {
quality: "1080p — faqat Kawaii Pass bilan",
voice: "Yaponcha ovoz va subtitr — Kawaii Pass bilan",
speed: "Tezlikni oʻzgartirish — Kawaii Pass bilan"
};
var passOffer = function (kind) {
video.pause();
say('<div class="kp-pass-card"><span class="kp-pass-ic">' + ic("crown") + "</span>" +
'<span class="kp-pass-k">Kawaii Pass</span>' +
"<b>" + PASS_TITLE[kind || "quality"] + "</b>" +
"<p>Kawaii Pass’siz: oʻzbekcha fandub ovozi, 360p, oddiy tezlik. Pass bilan: 1080p, yaponcha original va oʻzbekcha subtitr, istalgan tezlik.</p>" +
'<div class="kp-msg-row"><a class="kp-pass-buy" href="' + esc(d.pass) + '" target="_blank" rel="noopener">' + ic("crown") + "<span>Kawaii Pass olish</span></a>" +
(root.classList.contains("is-on") ? '<button class="kp-pass-later" type="button" data-a="close">Davom etish</button>' : "") + "</div></div>");
msg.classList.add("is-pass");
};
var enterPlay = function () {
root.classList.add("is-on");
big.hidden = true;
video.hidden = false;
busy(true);
say("");
wake();
};

// ── Ijro ─────────────────────────────────────────────────────────────────────────────────────────────
var begin = function () {
resume();
var p = video.play();
if (p && p.catch) p.catch(function () { busy(false); });
};
var playFile = function (src) {
enterPlay();
video.src = src;
begin();
};
var playYt = function (id) {
enterPlay();
busy(false);
root.classList.add("is-yt");
video.hidden = true;
yt = document.createElement("iframe");
yt.className = "kp-yt";
yt.src = "https://www.youtube-nocookie.com/embed/" + encodeURIComponent(id) + "?autoplay=1&rel=0&modestbranding=1&playsinline=1";
yt.allow = "autoplay; encrypted-media; fullscreen";
yt.setAttribute("allowfullscreen", "");
yt.title = items[cur].title;
stage.insertBefore(yt, ui);
};
var loadThumbs = function (url) {
var my = seq;
// Havola nisbiy (`/play/stream/…`) — sprite manzillarini hal qilish uchun to'liq manzil kerak
url = new URL(url, location.href).href;
fetch(url).then(function (r) { return r.ok ? r.text() : ""; }).then(function (t) {
if (my !== seq) return;
var out = [];
t.split(/\r?\n\r?\n+/).forEach(function (b) {
var m = b.match(/([\d:.]+)\s*-->\s*([\d:.]+)[^\n]*\n(.+)/);
if (!m) return;
var parts = m[3].trim().split("#xywh=");
out.push({ a: hms(m[1]), b: hms(m[2]), u: new URL(parts[0], url).href, r: parts[1] ? parts[1].split(",").map(Number) : null });
});
thumbs = out.length ? out : null;
}).catch(function () {});
};
var playHls = function (src) {
var my = seq;
enterPlay();
if (meta && meta.thumbnails) loadThumbs(meta.thumbnails);
if (!wantHls(video)) {
video.src = src;
video.addEventListener("loadedmetadata", begin, { once: true });
return;
}
loadHls(d.hls).then(function (Hls) {
if (my !== seq) return;
if (!Hls || !Hls.isSupported()) return oops("Brauzeringiz bu videoni ijro eta olmaydi", "Chrome, Firefox yoki Safari’ning yangi versiyasida oching.");
// AES kaliti server tomonidan niqoblangan (`meta.km`, playlist'da yo'q) — faqat shu pleyer ochadi. Video yuklovchi
// kengaytmalar playlist'dagi kalitni olib, noto'g'ri ochadi (fayl buziladi). hls.js kalitni umumiy `loader` bilan oladi.
var km = meta && meta.km ? meta.km.match(/../g).map(function (h) { return parseInt(h, 16); }) : null;
var BaseLoader = Hls.DefaultConfig.loader;
var KeyLoader = function (cfg) {
var l = new BaseLoader(cfg), load = l.load.bind(l);
l.load = function (ctx, conf, cb) {
if (km && /\/enc\.key(\?|$)/.test(ctx.url)) {
var ok = cb.onSuccess;
cb = Object.assign({}, cb, { onSuccess: function (res, stats, c2, net) {
var d = new Uint8Array(res.data), o = new Uint8Array(d.length);
for (var i = 0; i < d.length; i++) o[i] = d[i] ^ km[i % 16];
ok(Object.assign({}, res, { data: o.buffer }), stats, c2, net);
} });
}
return load(ctx, conf, cb);
};
return l;
};
var DRAWING = /^m(?:\s+(?:[mnlbspc]|-?\d+(?:\.\d+)?))+$/;
var dropDrawings = function (t) {
var c = t.cues;
if (!c || c.length === t.kvClean) return;
for (var i = c.length - 1; i >= 0; i--) if (DRAWING.test(String(c[i].text || "").trim())) t.removeCue(c[i]);
t.kvClean = t.cues ? t.cues.length : 0;
};
video.textTracks.addEventListener("addtrack", function (e) { e.track.addEventListener("cuechange", function () { dropDrawings(e.track); }); });
hls = new Hls({ startLevel: -1, capLevelToPlayerSize: false, loader: KeyLoader });
hls.on(Hls.Events.MANIFEST_PARSED, function () {
applyVoice();
// Kawaii Pass bor — darhol eng yuqori sifat (1080p); "Avto" ga menyudan qaytsa bo'ladi
// Pass'siz: "Avto" ruxsatdan yuqoriga chiqmaydi
if (meta && meta.max_height) {
var cap = -1;
hls.levels.forEach(function (l, i) { if ((l.height || 0) <= meta.max_height && (cap < 0 || l.height > hls.levels[cap].height)) cap = i; });
if (cap >= 0) { hls.autoLevelCapping = cap; hls.currentLevel = cap; }
}
if (meta && meta.pass && hls.levels.length > 1) {
var top = 0;
hls.levels.forEach(function (l, i) { if ((l.height || 0) > (hls.levels[top].height || 0)) top = i; });
hls.currentLevel = top;
}
buildMenu();
begin();
});
hls.on(Hls.Events.LEVEL_SWITCHED, buildMenu);
hls.on(Hls.Events.AUDIO_TRACKS_UPDATED, function () { applyVoice(); buildMenu(); });
hls.on(Hls.Events.AUDIO_TRACK_SWITCHED, buildMenu);
hls.on(Hls.Events.SUBTITLE_TRACKS_UPDATED, buildMenu);
// ASS vektor chizmalari ("m 442 -4 l 416 709 …") — eski siqilgan qismlarda subtitr matni bo'lib qolgan: ko'rsatilmaydi
hls.on(Hls.Events.SUBTITLE_FRAG_PROCESSED, function () { [].forEach.call(video.textTracks, dropDrawings); });
hls.on(Hls.Events.ERROR, function (_, e) {
if (!e.fatal) return;
// Manifest xatosi (hls.js o'zi qayta urinib bo'lgan; muddati o'tgan token ham) — "Qayta urinish" yangi token oladi
if (!/^manifest/i.test(e.details || "") && retries++ < 3) {
if (e.type === Hls.ErrorTypes.NETWORK_ERROR) return hls.startLoad();
if (e.type === Hls.ErrorTypes.MEDIA_ERROR) return hls.recoverMediaError();
}
oops("Videoni ijro etib boʻlmadi", "Internet aloqasini tekshirib, qayta urinib koʻring.");
});
hls.loadSource(src);
hls.attachMedia(video);
}, function () { if (my === seq) oops("Pleyer yuklanmadi", "Sahifani yangilab koʻring."); });
};
var start = function (i) {
var it0 = items[i];
if (it0.kind === "episode" && voices.length && (it0.here || !it0.href) && !voice) {
voice = autoVoice();
if (!voice) { cur = i; syncHead(); big.hidden = true; return showChoose(); }
renderVoice();
}
teardown();
cur = i;
var it = items[cur], my = seq;
syncHead();
say("");
big.hidden = true;
busy(true);
if (it.kind === "youtube") {
whoami().then(function (m) {
if (my !== seq) return;
if (!m) return needLogin();
playYt(it.yt);
}, function () { if (my === seq) oops("Videoni ochib boʻlmadi", "Birozdan keyin qayta urinib koʻring."); });
return;
}
// MSE'siz brauzer (eski iPhone) — o'zining HLS'i kalitni ocha olmaydi: niqobsiz kalit so'raladi
var url = "/play/" + (it.kind === "episode" ? "episode/" : "trailer/") + encodeURIComponent(it.id) + (it.kind === "episode" && !wantHls(video) ? "?native=1" : "");
fetch(url).then(function (r) {
if (my !== seq) return;
if (r.status === 401) return needLogin();
// Faqat yaponcha + subtitrli epizod, Pass yo'q — server bermaydi
if (r.status === 403) return r.json().then(function (j) {
if (j && j.error && j.error.code === "PASS_REQUIRED") { passKnown = false; markLocks(); cover0(false); return passOffer("voice"); }
throw new Error(403);
});
if (!r.ok) throw new Error(r.status);
return r.json().then(function (m) {
if (my !== seq) return;
meta = m;
if (typeof m.pass === "boolean") {
passKnown = m.pass;
markLocks();
// Pass'siz yaponcha tanlangan bo'lsa — fandubga
if (!m.pass && voice && voice.id === "ja") {
voice = voices.filter(function (x) { return x.id !== "ja"; })[0] || voice;
renderVoice();
}
}
if (it.kind === "trailer" && m.video) {
if (av1(video)) return playFile(m.video);
if (it.yt) return playYt(it.yt);
return oops("Brauzeringiz bu videoni ijro eta olmaydi", "Chrome, Firefox yoki Safari’ning yangi versiyasida oching.");
}
if (m.manifest) return playHls(m.manifest);
oops("Video topilmadi");
});
}).catch(function () { if (my === seq) oops("Videoni ochib boʻlmadi", "Birozdan keyin qayta urinib koʻring."); });
};
// Boshqa sahifadagi element (epizod) — SPA orqali o'tiladi va u yerda avtomatik boshlanadi
var goTo = function (i) {
if (i < 0 || i >= items.length) return;
var it = items[i];
if (it.href && !it.here) {
ss.set("kv-autoplay", it.href);
var a = document.createElement("a");
a.href = it.href;
a.hidden = true;
root.append(a);
a.click();
a.remove();
return;
}
start(i);
};
var nextIdx = function () { return cur + 1 < items.length ? cur + 1 : -1; };

// ── Sozlamalar menyusi: asosiy ro'yxat (belgi, nom, joriy qiymat o'ngda) → bosilganda ichki ro'yxat
// ("← Sifat", tanlangani ✓). Sifat: 1080p doim oltin, Pass'siz qulf; subtitr; tezlik (Pass'siz — faqat oddiy).
var menuView = null;
var row = function (k, v, label, on, extra) {
return '<button type="button" class="kp-o' + (on ? " is-on" : "") + (extra || "") + '" data-k="' + k + '" data-v="' + v + '">' +
'<span class="kp-o-l">' + label + '</span><span class="kp-o-r">' + (on ? ic("check") : "") + "</span></button>";
};
var gold = function (h) { return h >= 1080 ? " is-gold" : ""; };
var qLabel = function (h) { return h >= 1080 ? ic("crown-fill") + "<span>" + h + "p</span>" : "<span>" + h + "p</span>"; };
var speedName = function (r) { return r === 1 ? "Oddiy" : r + "×"; };
// Bo'limlar: [kalit, belgi, nom, joriy qiymat, qatorlar]
var sections = function () {
var it = items[cur], out = [], badge = 0;
var rows = [], val = "";
if (hls && hls.levels && hls.levels.length) {
var lv = hls.levels.map(function (l, i) { return { i: i, h: l.height || 0 }; });
var hs = it.q.slice();
lv.forEach(function (l) { if (l.h && hs.indexOf(l.h) < 0) hs.push(l.h); });
hs.sort(function (a, b) { return b - a; });
var auto = hls.autoLevelEnabled;
var curL = hls.levels[hls.currentLevel] || hls.levels[hls.nextLevel] || null;
badge = curL ? curL.height : 0;
val = auto ? "Avto" + (badge ? " · " + badge + "p" : "") : badge + "p";
rows.push(row("q", -1, "<span>Avto</span>" + (auto && badge ? "<em>" + badge + "p</em>" : ""), auto));
var maxH = meta && meta.max_height;
hs.forEach(function (h) {
var l = lv.filter(function (x) { return x.h === h; })[0];
// Pass'siz: ruxsatdan yuqorisi doim qulf (server ham bermaydi — bu faqat ko'rinish)
if (maxH && h > maxH) rows.push(row("lock", h, qLabel(h) + "<em class=\"kp-lock\">" + ic("lock") + "Pass</em>", false, gold(h) + " is-lock"));
else if (l) rows.push(row("q", l.i, qLabel(h), !auto && hls.currentLevel === l.i, gold(h)));
});
} else if (meta && meta.width && meta.height) {
var hh = Math.min(meta.width, meta.height);
badge = hh;
val = hh + "p";
rows.push(row("x", 0, qLabel(hh), true, gold(hh)));
}
var st = hls && hls.subtitleTracks ? hls.subtitleTracks : [];
if (!st.length) out.push(["s", "cc", "Subtitr", "Yoʻq", ['<p class="kp-none">Bu videoda subtitr yoʻq</p>']]);
else {
var sOn = hls.subtitleDisplay && hls.subtitleTrack >= 0;
out.push(["s", "cc", "Subtitr", sOn ? (st[hls.subtitleTrack] && (st[hls.subtitleTrack].name || st[hls.subtitleTrack].lang)) || "Yoqiq" : "Oʻchiq",
[row("s", -1, "<span>Oʻchiq</span>", !sOn)].concat(st.map(function (t, i) { return row("s", i, "<span>" + esc(t.name || t.lang || "#" + (i + 1)) + "</span>", sOn && hls.subtitleTrack === i); }))]);
}
if (rows.length) out.push(["q", "tv", "Sifat", val, rows]);
var noPass = meta && meta.pass === false;
out.push(["r", "speed", "Tezlik", speedName(video.playbackRate), SPEEDS.map(function (r) {
if (noPass && r !== 1) return row("lockspeed", r, "<span>" + r + "×</span><em class=\"kp-lock\">" + ic("lock") + "Pass</em>", false, " is-lock");
return row("r", r, "<span>" + speedName(r) + "</span>", video.playbackRate === r);
})]);
return { list: out, badge: badge };
};
var buildMenu = function () {
var x = sections(), list = x.list, badge = x.badge;
var sec = menuView && list.filter(function (g) { return g[0] === menuView; })[0];
if (menuView && !sec) menuView = null;
if (sec) {
menu.innerHTML = '<button class="kp-mh" type="button" data-mback>' + ic("chevron-left") + "<b>" + sec[2] + "</b></button>" +
'<div class="kp-mo">' + sec[4].join("") + "</div>";
} else {
// Telefonda menyu ekran o'rtasida — tepada sarlavha va yopish
menu.innerHTML = '<div class="kp-mtop"><button type="button" data-mclose aria-label="Yopish">' + ic("x") + "</button><b>Ijro sozlamalari</b></div>" + list.map(function (g) {
return '<button class="kp-mr" type="button" data-go="' + g[0] + '">' + ic(g[1]) + "<span>" + g[2] + '</span><em>' + esc(g[3]) + "</em>" + ic("chevron-right") + "</button>";
}).join("") +
'<button class="kp-mr kp-mr-sw" type="button" data-amb role="switch" aria-checked="' + (ambOn ? "true" : "false") + '">' + ic("sun") +
"<span>Kinematografik yorugʻlik</span><i class=\"kp-sw" + (ambOn ? " is-on" : "") + '"></i></button>';
}
qb.hidden = !badge;
qb.className = "kp-qb" + gold(badge);
qb.textContent = badge >= 1080 ? "1080p" : badge ? badge + "p" : "";
};
menu.addEventListener("click", function (e) {
var go = e.target.closest("[data-go]");
if (go) { menuView = go.dataset.go; return buildMenu(); }
if (e.target.closest("[data-mclose]")) return toggleMenu(false);
if (e.target.closest("[data-mback]")) { menuView = null; return buildMenu(); }
if (e.target.closest("[data-amb]")) {
ambOn = !ambOn;
ls.set("kv-amb", ambOn ? "1" : "0");
if (ambOn) { ambDraw(true); ambRun(); } else { ambStop(); root.classList.remove("has-amb"); }
return buildMenu();
}
var b = e.target.closest("[data-k]");
if (!b) return;
var k = b.dataset.k, v = parseFloat(b.dataset.v);
if (k === "lock") { toggleMenu(false); return passOffer("quality"); }
if (k === "lockspeed") { toggleMenu(false); return passOffer("speed"); }
if (k === "q" && hls) { hls.currentLevel = v; }
if (k === "s" && hls) {
hls.subtitleTrack = v; hls.subtitleDisplay = v >= 0;
subPref = v >= 0 ? "uz" : "off";
if (vKey) ls.set(vKey + "-sub", subPref);
renderVoice();
}
if (k === "r") video.playbackRate = v;
menuView = null;
buildMenu();
});
var toggleMenu = function (on) {
if (on == null) on = menu.hidden;
if (on) { menuView = null; buildMenu(); }
menu.hidden = !on;
btn("menu").setAttribute("aria-expanded", on ? "true" : "false");
root.classList.toggle("has-menu", on);
wake();
};
// Menyudan tashqarida bosilsa — yopiladi
document.addEventListener("pointerdown", function (e) {
if (!menu.hidden && !menu.contains(e.target) && !e.target.closest('[data-a="menu"]')) toggleMenu(false);
}, opt);

// ── Tugaganda: "Keyingi" kartasi, 5 soniyadan keyin o'tadi ───────────────────────────────────────────
var showUpnext = function () {
var n = nextIdx();
if (n < 0) return;
var it = items[n], left = 5;
upnext.innerHTML = '<span class="kp-un-l">Keyingi · <b>' + left + "</b></span>" +
'<div class="kp-un-c">' + (it.poster ? '<img src="' + esc(it.poster) + '" alt="" decoding="async">' : "") +
'<span><b>' + esc(it.title) + "</b>" + (it.sub ? "<span>" + esc(it.sub) + "</span>" : "") + "</span></div>" +
'<div class="kp-msg-row"><button class="btn-watch" type="button" data-a="go">' + ic("play") + "<span>Hozir</span></button>" +
'<button class="btn-ghost" type="button" data-a="cancel">Bekor</button></div>';
upnext.hidden = false;
var tick = function () {
left--;
var c = q(".kp-un-l b", upnext);
if (c) c.textContent = left;
if (left <= 0) return goTo(n);
nextT = setTimeout(tick, 1000);
};
nextT = setTimeout(tick, 1000);
};

// ── Tugmalar ─────────────────────────────────────────────────────────────────────────────────────────
var toggle = function () {
if (!root.classList.contains("is-on")) return start(cur);
if (video.paused || video.ended) { var p = video.play(); if (p && p.catch) p.catch(function () {}); } else video.pause();
};
var setMute = function (m) {
video.muted = m;
if (!m && video.volume === 0) video.volume = 0.5;
ls.set("kv-muted", m ? "1" : "0");
};
// Telefonda to'liq ekran — avtomatik yotiq (landscape); chiqqanda qulf olinadi
var coarse = window.matchMedia && matchMedia("(pointer: coarse)").matches;
var landscape = function () { try { if (coarse && screen.orientation && screen.orientation.lock) screen.orientation.lock("landscape").catch(function () {}); } catch (err) {} };
document.addEventListener("fullscreenchange", function () {
if (!document.fullscreenElement) { try { if (screen.orientation && screen.orientation.unlock) screen.orientation.unlock(); } catch (err) {} }
});
var fs = function () {
if (isFs()) return exitFs();
if (root.requestFullscreen) root.requestFullscreen().then(landscape).catch(function () {});
else if (root.webkitRequestFullscreen) root.webkitRequestFullscreen();
else if (video.webkitEnterFullscreen) video.webkitEnterFullscreen();
};
// Rasm ichida rasm: boshqa varaqqa o'tsa ham kichik oynada davom etadi
var pip = function () {
if (!canPip) return;
if (document.pictureInPictureElement) { document.exitPictureInPicture().catch(function () {}); return; }
if (video.hidden || root.classList.contains("is-yt")) return;
video.requestPictureInPicture().catch(function () {});
};
video.addEventListener("enterpictureinpicture", function () { root.classList.add("is-pip"); });
video.addEventListener("leavepictureinpicture", function () { root.classList.remove("is-pip"); });
var seekBy = function (s) { if (video.duration) video.currentTime = Math.max(0, Math.min(video.duration - 0.5, video.currentTime + s)); wake(); };
var act = function (a) {
if (a === "play") toggle();
else if (a === "next") goTo(nextIdx());
else if (a === "mute") setMute(!video.muted);
else if (a === "fs") fs();
else if (a === "menu") toggleMenu();
else if (a === "pip") pip();
else if (a === "retry") { say(""); start(cur); }
else if (a === "back10") seekBy(-10);
else if (a === "fwd10") seekBy(10);
else if (a === "close") { say(""); toggle(); }
else if (a === "go") { clearTimeout(nextT); goTo(nextIdx()); }
else if (a === "cancel") { clearTimeout(nextT); upnext.hidden = true; }
};
root.addEventListener("click", function (e) {
var b = e.target.closest("[data-a]");
if (b && root.contains(b)) { e.preventDefault(); act(b.dataset.a); }
});
big.addEventListener("click", function () { activeRoot = root; start(cur); });
vol.addEventListener("input", function () {
video.volume = +vol.value;
video.muted = +vol.value === 0;
ls.set("kv-vol", vol.value);
ls.set("kv-muted", video.muted ? "1" : "0");
});
stage.addEventListener("contextmenu", function (e) { e.preventDefault(); });
stage.addEventListener("pointerdown", function (e) { lastPointer = e.pointerType || "mouse"; activeRoot = root; });
root.addEventListener("focusin", function () { activeRoot = root; });
// Barmoq bilan: bitta bosish — boshqaruv/pauza (kichik kechikish bilan), chap yoki o'ng chetni ikki marta bosish —
// 10 soniya orqaga/oldinga (YouTube'dagidek)
var tapT = 0, tapX = 0, tapTimer = 0;
var seekFx = function (right) {
var fx = document.createElement("span");
fx.className = "kp-seekfx " + (right ? "is-r" : "is-l");
fx.textContent = right ? "+10 s" : "−10 s";
stage.append(fx);
setTimeout(function () { fx.remove(); }, 650);
};
video.addEventListener("click", function (e) {
if (!menu.hidden) { toggleMenu(false); return; }
if (lastPointer === "mouse") return toggle();
var r = stage.getBoundingClientRect(), x = (e.clientX - r.left) / (r.width || 1), now = Date.now();
if (now - tapT < 320 && Math.abs(x - tapX) < 0.2 && (x < 0.4 || x > 0.6)) {
clearTimeout(tapTimer);
tapT = 0;
seekBy(x > 0.5 ? 10 : -10);
return seekFx(x > 0.5);
}
tapT = now; tapX = x;
clearTimeout(tapTimer);
tapTimer = setTimeout(function () {
if (root.classList.contains("is-idle")) wake(); else toggle();
}, 260);
});
video.addEventListener("dblclick", function () { if (lastPointer === "mouse") fs(); });

// ── Vaqt chizig'i: bosib/sudrab o'tish, ustida vaqt va lavha ─────────────────────────────────────────
var dur = function () { return video.duration || items[cur].dur || 0; };
var ratio = function (e) { var r = rail.getBoundingClientRect(); return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)); };
var showTip = function (e) {
var t = ratio(e) * dur();
tip.hidden = false;
tipTime.textContent = clock(t);
var c = thumbs && thumbs.filter(function (x) { return t >= x.a && t < x.b; })[0];
if (c) {
tipThumb.hidden = false;
tipThumb.style.backgroundImage = 'url("' + c.u + '")';
if (c.r) { tipThumb.style.backgroundPosition = -c.r[0] + "px " + -c.r[1] + "px"; tipThumb.style.width = c.r[2] + "px"; tipThumb.style.height = c.r[3] + "px"; }
} else tipThumb.hidden = true;
var r = rail.getBoundingClientRect(), w = tip.offsetWidth / 2;
tip.style.left = Math.max(w, Math.min(r.width - w, e.clientX - r.left)) + "px";
};
seek.addEventListener("pointermove", function (e) { showTip(e); if (dragging) paint(ratio(e) * dur()); });
seek.addEventListener("pointerleave", function () { if (!dragging) tip.hidden = true; });
seek.addEventListener("pointerdown", function (e) {
if (!dur()) return;
dragging = true;
seek.setPointerCapture(e.pointerId);
root.classList.add("is-seeking");
showTip(e);
paint(ratio(e) * dur());
});
var endDrag = function (e) {
if (!dragging) return;
dragging = false;
root.classList.remove("is-seeking");
tip.hidden = true;
if (video.duration) video.currentTime = ratio(e) * video.duration;
};
seek.addEventListener("pointerup", endDrag);
seek.addEventListener("pointercancel", endDrag);
seek.addEventListener("keydown", function (e) {
if (e.key === "ArrowLeft") { seekBy(-5); e.preventDefault(); }
if (e.key === "ArrowRight") { seekBy(5); e.preventDefault(); }
});
var paint = function (at) {
var D = dur(), t = at != null ? at : video.currentTime || 0, p = D ? Math.min(100, t / D * 100) : 0;
done.style.width = p + "%";
knob.style.left = p + "%";
tNow.textContent = clock(t);
tDur.textContent = clock(D);
seek.setAttribute("aria-valuemax", Math.floor(D));
seek.setAttribute("aria-valuenow", Math.floor(t));
var b = video.buffered, end = 0;
for (var i = 0; i < b.length; i++) if (b.start(i) <= t + 0.5) end = Math.max(end, b.end(i));
buf.style.width = (D ? Math.min(100, end / D * 100) : 0) + "%";
};

// ── Video hodisalari ─────────────────────────────────────────────────────────────────────────────────
var syncPlay = function () { btn("play").innerHTML = ic(video.paused ? "play" : "pause"); root.classList.toggle("is-paused", video.paused); wake(); };
video.addEventListener("play", syncPlay);
video.addEventListener("pause", function () { syncPlay(); saveAll(); var it = items[cur]; if (it.kind === "episode" && video.currentTime > 5) { syncedAt = 0; sync(it, true); } });
video.addEventListener("playing", function () { busy(false); root.classList.remove("is-ended"); });
video.addEventListener("waiting", function () { busy(true); });
video.addEventListener("canplay", function () { busy(false); });
video.addEventListener("loadedmetadata", function () { paint(); if (!hls) buildMenu(); });
video.addEventListener("timeupdate", function () {
if (!dragging) paint();
// Haqiqiy ko'rilgan vaqt (sakrash va pauzasiz)
var t = video.currentTime;
if (lastT !== null && !video.paused && !video.seeking) { var dt = t - lastT; if (dt > 0 && dt < 2) watched += dt / (video.playbackRate || 1); }
lastT = t;
var now = Date.now();
if (now - saved > 5000) { saved = now; saveAll(); }
});
video.addEventListener("seeking", function () { lastT = null; });
video.addEventListener("progress", function () { if (!dragging) paint(); });
video.addEventListener("volumechange", function () {
btn("mute").innerHTML = ic(video.muted || video.volume === 0 ? "mute" : "volume");
paintVol();
});
video.addEventListener("ended", function () {
var k = posKey();
if (k) ls.del(k);
root.classList.add("is-ended");
showUpnext();
});
video.addEventListener("error", function () {
if (root.classList.contains("is-on") && !hls && video.getAttribute("src")) oops("Videoni ijro etib boʻlmadi", "Internet aloqasini tekshirib, qayta urinib koʻring.");
});
var syncFs = function () { btn("fs").innerHTML = ic(isFs() ? "fullscreen-exit" : "fullscreen"); root.classList.toggle("is-fs", isFs()); };
document.addEventListener("fullscreenchange", syncFs, opt);
document.addEventListener("webkitfullscreenchange", syncFs, opt);

// ── Fon nuri (YouTube'dagi "ambient"): videoning kichik nusxasi pleyer ortida xira yoyiladi — sahifada atrofida,
// to'liq ekranda yon chetlarda. Qo'shimcha video yuklanmaydi: joriy kadr 32×18 canvas'ga chiziladi.
// Silliqlik arzon yo'l bilan: kadr soniyasiga 4 marta olinadi (video'dan o'qish — yagona qimmat ish), ikki canvas
// orasidagi o'tish esa brauzer kompozitorida (opacity animatsiyasi) 60 fps'da — JS har kadrda ishlamaydi.
// Pleyer ko'rinmasa, tab yashirin bo'lsa yoki pauzada — umuman chizilmaydi.
var AMB_MS = 250;
// Standart o'chiq — sozlamalardagi "Kinematografik yorug'lik" bilan yoqiladi (shu qurilmada eslab qolinadi)
var ambOn = ls.get("kv-amb") === "1";
var amb = document.createElement("div");
amb.className = "kp-amb";
amb.setAttribute("aria-hidden", "true");
var ambLo = document.createElement("canvas"), ambHi = document.createElement("canvas");
[ambLo, ambHi].forEach(function (c) { c.width = 32; c.height = 18; amb.append(c); });
root.insertBefore(amb, stage);
var lo = null, hi = null, ambT = 0, ambSeen = true, ambAnim = null;
try { lo = ambLo.getContext("2d", { alpha: false }); hi = ambHi.getContext("2d", { alpha: false }); } catch (err) {}
var ambDraw = function (instant) {
if (!ambOn || !hi || video.hidden || video.readyState < 2) return;
try {
// Hozir ko'rinib turgani pastki canvas'ga o'tadi, yangi kadr ustkisiga chiziladi va u sekin paydo bo'ladi
lo.drawImage(ambHi, 0, 0);
hi.drawImage(video, 0, 0, 32, 18);
if (ambAnim) ambAnim.cancel();
if (!instant && ambHi.animate) ambAnim = ambHi.animate([{ opacity: 0 }, { opacity: 1 }], { duration: AMB_MS, easing: "linear" });
root.classList.add("has-amb");
} catch (err) {}
};
var ambStop = function () { clearInterval(ambT); ambT = 0; };
var ambRun = function () {
ambStop();
if (!ambOn || video.paused || video.ended || !ambSeen || document.hidden) return;
ambT = setInterval(function () { ambDraw(false); }, AMB_MS);
};
if (window.IntersectionObserver) {
var ambIo = new IntersectionObserver(function (es) { ambSeen = es[es.length - 1].isIntersecting; ambRun(); });
ambIo.observe(root);
if (sig) sig.addEventListener("abort", function () { ambIo.disconnect(); });
}
video.addEventListener("playing", function () { ambDraw(!root.classList.contains("has-amb")); ambRun(); }, opt);
video.addEventListener("pause", ambStop, opt);
video.addEventListener("ended", ambStop, opt);
video.addEventListener("seeked", function () { ambDraw(true); }, opt);
video.addEventListener("loadeddata", function () { ambDraw(true); }, opt);
document.addEventListener("visibilitychange", ambRun, opt);
if (sig) sig.addEventListener("abort", ambStop);

// ── Boshqaruv paneli harakatsizlikda yashirinadi ────────────────────────────────────────────────────
function wake() {
root.classList.remove("is-idle");
clearTimeout(idleT);
if (root.classList.contains("is-on") && !video.paused && menu.hidden && !dragging)
idleT = setTimeout(function () { root.classList.add("is-idle"); }, 2600);
}
stage.addEventListener("pointermove", wake);
stage.addEventListener("pointerdown", wake);

// ── Klaviatura (oxirgi ishlatilgan pleyer) ──────────────────────────────────────────────────────────
document.addEventListener("keydown", function (e) {
if (activeRoot !== root || !root.classList.contains("is-on") || root.classList.contains("is-yt") || e.ctrlKey || e.metaKey || e.altKey) return;
var t = e.target;
if (t && t.closest && t.closest("input, textarea, select, [contenteditable]")) return;
var k = e.key.toLowerCase();
if (k === " " || k === "k") toggle();
else if (k === "f") fs();
else if (k === "m") setMute(!video.muted);
else if (k === "arrowleft") seekBy(-5);
else if (k === "arrowright") seekBy(5);
else if (k === "j") seekBy(-10);
else if (k === "l") seekBy(10);
else if (k === "arrowup") { video.muted = false; video.volume = Math.min(1, video.volume + 0.05); }
else if (k === "arrowdown") video.volume = Math.max(0, video.volume - 0.05);
else if (k === "n" && e.shiftKey && many) goTo(nextIdx());
else if (k === "p" && canPip) pip();
else if (k === "escape" && !menu.hidden) toggleMenu(false);
else return;
e.preventDefault();
}, opt);

// ── Sahifadagi kartalar (treylerlar galereyasi) shu pleyerda ochiladi ───────────────────────────────
var scope = root.closest("section") || root.parentElement;
if (scope) scope.addEventListener("click", function (e) {
var b = e.target.closest("[data-kp-goto]");
if (!b || !scope.contains(b)) return;
e.preventDefault();
activeRoot = root;
goTo(+b.dataset.kpGoto);
root.scrollIntoView({ behavior: "smooth", block: "center" });
});

syncHead();
// Ovoz tanlash oynasidagi qulflar uchun — Kawaii Pass bormi (kirmagan bo'lsa noma'lum qoladi)
if (voices.length) whoami().then(function (m) { if (m) { passKnown = !!m.pass; markLocks(); } }, function () {});
// "Keyingi" bilan kelingan epizod — avtomatik boshlanadi
if (ss.get("kv-autoplay") === location.pathname) { ss.del("kv-autoplay"); activeRoot = root; start(cur); }
}

window.KawaiiPlayer = { mount: mount };
})();
