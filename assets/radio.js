// Kawaii Radio — jonli efir pleyeri (`/radio`, src/views/radio.rs).
//
// Radio oqim emas, jadval: server har stansiyada qaysi qo'shiq qachon chalinishini belgilaydi. Pleyer hozirgi qo'shiqni
// topadi, mp3'ni kerakli soniyadan boshlaydi va keyingi qo'shiqqa aynan o'z vaqtida o'tadi — hamma (telefon, kompyuter,
// sayt) bir soniyada bir xil narsani eshitadi. To'xtatib qayta yoqilsa — yana jonli efirga qaytadi.
//
// Bir marta yuklanadi va sahifalar orasida yashaydi (`window.KawaiiRadio`): boshqa sahifaga o'tganda radio to'xtamaydi,
// pastda kichik pleyer chiqadi. Sahifa qismi — `mount(el, signal)` (SPA o'tishida `signal` bilan bo'shatiladi).
(function () {
"use strict";
if (window.KawaiiRadio) return;

var ls = {
get: function (k) { try { return localStorage.getItem(k); } catch (e) { return null; } },
set: function (k, v) { try { localStorage.setItem(k, v); } catch (e) {} }
};
var reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
var esc = function (t) { return String(t == null ? "" : t).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); };
var clock = function (s) { s = Math.max(0, Math.floor(s || 0)); var m = Math.floor(s / 60), x = s % 60; return m + ":" + (x < 10 ? "0" : "") + x; };
var hhmm = function (t) { var d = new Date(t); return (d.getHours() < 10 ? "0" : "") + d.getHours() + ":" + (d.getMinutes() < 10 ? "0" : "") + d.getMinutes(); };

var STATIONS = ["jpop", "ost", "riot"];
var vol0 = parseFloat(ls.get("kr-vol"));
var st = {
station: STATIONS.indexOf(ls.get("kr-station")) >= 0 ? ls.get("kr-station") : "jpop",
slots: [], skew: 0, slot: null,
playing: false, waiting: false, error: false,
vol: isNaN(vol0) ? 0.8 : Math.min(1, Math.max(0, vol0)), muted: false
};
var audio = new Audio();
audio.preload = "auto";
// Keyingi qo'shiqni oldindan isitish (sekin internetda ham o'tish darhol)
var warm = new Audio();
warm.preload = "auto";
warm.muted = true;
var subs = [];
var emit = function () { subs.forEach(function (f) { try { f(st); } catch (e) {} }); };
var now = function () { return Date.now() + st.skew; };
var timer = 0, warmT = 0, seq = 0, loadP = null;
// O'zimiz to'xtatganda (stansiya almashishi) `pause` hodisasi tugmani o'chirmasin
var own = false;
var quiet = function (f) { own = true; try { f(); } finally { setTimeout(function () { own = false; }, 150); } };

var applyVol = function () { audio.volume = st.vol; audio.muted = st.muted || st.vol === 0; };
applyVol();

// Jadval (sayt serveri orqali — nom, ijrochi, muqova bilan). Brauzer soati farqi shu yerda to'g'rilanadi
var load = function () {
var station = st.station;
if (loadP && loadP.station === station) return loadP;
var t0 = Date.now();
var p = fetch("/radio/now?station=" + station).then(function (r) { if (!r.ok) throw new Error("radio"); return r.json(); }).then(function (d) {
if (station !== st.station) return;
st.skew = d.serverTime - (t0 + Date.now()) / 2;
st.slots = d.slots || [];
st.error = false;
}).catch(function () { st.error = true; emit(); }).finally(function () { if (loadP === p) loadP = null; });
p.station = station;
loadP = p;
return p;
};
var current = function () {
var n = now();
for (var i = 0; i < st.slots.length; i++) { var s = st.slots[i]; if (s.start <= n && n < s.start + s.duration) return s; }
return null;
};
var upcoming = function () {
var n = now();
return st.slots.filter(function (s) { return s.start + s.duration > n; });
};

// Qo'shiq matni va tavsifi (keshda)
var details = {};
var track = function (id) {
if (!details[id]) details[id] = fetch("/radio/track/" + encodeURIComponent(id)).then(function (r) { return r.ok ? r.json() : null; }).catch(function () { delete details[id]; return null; });
return details[id];
};

var seekLive = function (slot) {
var t = Math.max(0, (now() - slot.start) / 1000);
if (isFinite(audio.duration) && t > audio.duration - 0.5) return;
try { audio.currentTime = t; } catch (e) {}
};
var startAudio = function (slot) {
if (!slot || !slot.audio) return;
st.waiting = true; emit();
if (audio.src !== slot.audio) audio.src = slot.audio;
var go = function () {
if (!st.playing || st.slot !== slot) return;
seekLive(slot);
audio.play().catch(function (err) {
// Qo'shiq almashganda oldingi `play` bekor bo'ladi — bu xato emas
if (err && err.name === "AbortError") return;
st.playing = false; st.waiting = false; emit();
});
};
// Soniya fayl tayyor bo'lgandagina qo'yiladi (tarmoq kechiktirgan bo'lishi mumkin)
if (audio.readyState >= 1) go(); else audio.addEventListener("loadedmetadata", go, { once: true });
};

// Hozirgi qo'shiqni topadi va (yoqilgan bo'lsa) chaladi; keyingisiga o'tish va jadvalni yangilashni rejalaydi
var sync = function () {
var my = ++seq;
clearTimeout(timer); clearTimeout(warmT);
var slot = current();
var ready = slot ? Promise.resolve() : load();
return ready.then(function () {
if (my !== seq) return;
slot = current();
if (!slot) { timer = setTimeout(sync, 3000); return; }
var changed = st.slot !== slot && (!st.slot || st.slot.id !== slot.id || st.slot.start !== slot.start);
st.slot = slot;
if (changed) { track(slot.id); session(slot); }
if (st.playing) startAudio(slot);
emit();
var end = slot.start + slot.duration;
timer = setTimeout(sync, Math.max(50, end - now() + 30));
// Keyingi qo'shiq — tugashidan ~15 s oldin isitiladi
var i = st.slots.indexOf(slot), nx = st.slots[i + 1];
if (nx && nx.audio) warmT = setTimeout(function () { if (st.playing) { warm.src = nx.audio; warm.load(); } }, Math.max(0, end - now() - 15000));
// Jadval tugab qolmasin: oxirgi ma'lum qo'shiqqacha 1 daqiqadan kam qolsa — yangisi
var last = st.slots[st.slots.length - 1];
if (!last || last.start + last.duration - end < 60000) load().then(emit);
});
};

// Jonli efirdan uzoqlashib ketsa (bufer, uxlagan vkladka) — qaytadi
setInterval(function () {
if (!st.playing || !st.slot || audio.paused || audio.readyState < 2) return;
var want = (now() - st.slot.start) / 1000;
if (Math.abs(audio.currentTime - want) > 2) seekLive(st.slot);
}, 8000);
document.addEventListener("visibilitychange", function () { if (!document.hidden && st.playing) load().then(sync); });

audio.addEventListener("playing", function () { st.waiting = false; emit(); });
audio.addEventListener("waiting", function () { if (st.playing) { st.waiting = true; emit(); } });
// Tizim to'xtatgan bo'lsa (qo'ng'iroq, boshqa ilova, quloqchin chiqarildi) — tugma ham "to'xtatilgan" bo'ladi
audio.addEventListener("pause", function () { if (st.playing && !own && !audio.ended) { st.playing = false; st.waiting = false; emit(); } });
audio.addEventListener("error", function () { if (st.playing) { st.waiting = false; emit(); setTimeout(function () { if (st.playing) sync(); }, 2000); } });

// Telefonning qulf ekrani va tizim panelidagi nom, muqova, tugmalar
var session = function (slot) {
if (!("mediaSession" in navigator) || !window.MediaMetadata) return;
try {
navigator.mediaSession.metadata = new MediaMetadata({
title: slot.title || "Kawaii Radio", artist: slot.artist || "", album: "Kawaii Radio",
artwork: slot.cover ? [{ src: slot.cover, sizes: "512x512" }] : []
});
} catch (e) {}
};
if ("mediaSession" in navigator) {
try {
navigator.mediaSession.setActionHandler("play", function () { R.play(); });
navigator.mediaSession.setActionHandler("pause", function () { R.stop(); });
navigator.mediaSession.setActionHandler("stop", function () { R.stop(); });
} catch (e) {}
}

// ── Tinglovchilar soni ─────────────────────────────────────────────────────────────────────────────────
// Chalayotganda har 30 s "shu yerdaman" (anonim tasodifiy id, faqat shu brauzerda); javobda — hozirgi soni.
// To'xtatganda yoki sahifa yopilganda — darhol hisobdan chiqadi. Chalmayotganlar faqat sonni ko'radi (radio sahifasida)
var lid = ls.get("kr-lid");
if (!/^[a-z0-9]{8,40}$/i.test(lid || "")) { lid = Math.random().toString(36).slice(2, 12) + Date.now().toString(36); ls.set("kr-lid", lid); }
st.listeners = null;
var setCounts = function (c) { if (c && c.stations) { st.listeners = c; emit(); } };
var ping = function (on, keep) {
return fetch("/radio/ping", { method: "POST", keepalive: !!keep, credentials: "same-origin", headers: { "x-kawaii": "1", "content-type": "application/x-www-form-urlencoded" },
body: "id=" + lid + "&station=" + st.station + "&on=" + (on ? 1 : 0) }).then(function (r) { return r.ok ? r.json() : null; }).then(setCounts).catch(function () {});
};
var pollCounts = function () { return fetch("/radio/listeners", { credentials: "same-origin" }).then(function (r) { return r.ok ? r.json() : null; }).then(setCounts).catch(function () {}); };
var lastOn = false, lastSt = "";
setInterval(function () {
if (st.playing) ping(true);
else if (document.querySelector("[data-rd-on]") && !document.hidden) pollCounts();
}, 30000);
addEventListener("pagehide", function () { if (lastOn) ping(false, true); });
subs.push(function () {
if (st.playing === lastOn && st.station === lastSt) return;
var wasOn = lastOn;
lastOn = st.playing; lastSt = st.station;
if (st.playing || wasOn) ping(st.playing);
});

var R = window.KawaiiRadio = {
state: st, now: now, upcoming: upcoming, track: track, counts: pollCounts,
on: function (f) { subs.push(f); f(st); return function () { subs = subs.filter(function (x) { return x !== f; }); }; },
// Brauzer ovozni faqat foydalanuvchi bosganda chalishga ruxsat beradi — shuning uchun `play` tugmadan chaqiriladi
play: function () {
st.playing = true; st.error = false;
if (st.slot && current() === st.slot) { startAudio(st.slot); emit(); }
// Uzoq to'xtab turgan bo'lsa — avval yangi jadval
load().then(sync);
},
stop: function () {
st.playing = false; st.waiting = false;
audio.pause();
emit();
},
toggle: function () { st.playing ? R.stop() : R.play(); },
tune: function (station) {
if (STATIONS.indexOf(station) < 0 || station === st.station) return;
st.station = station; ls.set("kr-station", station);
st.slots = []; st.slot = null; seq++;
clearTimeout(timer);
if (st.playing) { quiet(function () { audio.pause(); audio.removeAttribute("src"); audio.load(); }); st.waiting = true; }
emit();
load().then(sync);
},
volume: function (v) { st.vol = Math.min(1, Math.max(0, v)); st.muted = false; ls.set("kr-vol", st.vol); applyVol(); emit(); },
mute: function () { st.muted = !st.muted; applyVol(); emit(); },
// Hozirgi qo'shiqdagi joy (soniya): chalayotganda — audio, aks holda efir bo'yicha
position: function () {
if (!st.slot) return 0;
if (st.playing && !audio.paused && audio.readyState >= 2) return audio.currentTime;
return Math.max(0, (now() - st.slot.start) / 1000);
}
};

// Telefonda pastdagi kichik pleyer yo'q (radio — faqat o'z sahifasida va pastki paneldagi "Radio" tugmasida)
var onPage = function () { return !!document.querySelector("[data-radio]"); };

// ── Kompyuter: yuqori paneldagi "Radio" tugmasi ostidagi kichik pleyer ───────────────────────────────────────
// Radio sahifasidan chiqilganda (chalayotgan bo'lsa) o'zi silliq ochiladi va bir necha soniyadan keyin yopiladi;
// tugma ustiga kelinganda yana ochiladi. Tugmaning o'zi — radio sahifasiga havola
var nav = document.querySelector("[data-rd-nav]");
var desk = matchMedia("(min-width: 1024px)");
var NAMES = { jpop: "J-POP", ost: "OST", riot: "RIOT" };
var pop = null, popT = 0, popTick = 0, wasOn = onPage();
var popOpen = function (auto) {
if (!nav || !pop || !desk.matches) return;
clearTimeout(popT);
nav.classList.add("is-pop");
if (!st.slots.length || !current()) load().then(sync);
if (!popTick) popTick = setInterval(popTime, 500);
popTime();
if (auto) popT = setTimeout(function () { if (!nav.matches(":hover")) popClose(); }, 4000);
};
var popClose = function () {
if (!nav) return;
nav.classList.remove("is-pop");
clearInterval(popTick); popTick = 0;
};
var popTime = function () {
if (!pop || !st.slot) return;
var pos = R.position(), dur = st.slot.duration / 1000;
pop.querySelector(".rp-bar i").style.width = Math.min(100, pos / dur * 100) + "%";
pop.querySelector("[data-rp-pos]").textContent = clock(pos);
pop.querySelector("[data-rp-dur]").textContent = clock(dur);
};
var popDraw = function () {
if (!pop) return;
nav.classList.toggle("is-live", st.playing);
pop.classList.toggle("is-play", st.playing);
pop.classList.toggle("is-wait", st.playing && st.waiting);
var s = st.slot || {};
var img = pop.querySelector(".rp-c img");
if (s.cover && img.getAttribute("src") !== s.cover) { img.src = s.cover; img.hidden = false; }
pop.querySelector(".rp-t b").textContent = s.title || (st.error ? "Radio bilan aloqa yoʻq" : "Yuklanmoqda…");
pop.querySelector(".rp-t small").textContent = s.artist || "";
pop.querySelector("[data-rp-play]").setAttribute("aria-label", st.playing ? "Toʻxtatish" : "Tinglash");
pop.querySelectorAll("[data-rp-st]").forEach(function (b) { b.classList.toggle("is-on", b.dataset.rpSt === st.station); });
pop.querySelector("[data-rp-mute]").classList.toggle("is-muted", st.muted || st.vol === 0);
popTime();
};
if (nav) {
var ic = function (d) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + d + '"/></svg>'; };
pop = document.createElement("div");
pop.className = "rp";
pop.innerHTML = '<a class="rp-top" href="/radio">'
+ '<span class="rp-c"><img alt="" hidden></span>'
+ '<span class="rp-t"><b></b><span class="rp-sub"><small></small><span class="mono rp-time"><span data-rp-pos>0:00</span> / <span data-rp-dur>0:00</span></span></span></span></a>'
+ '<button type="button" class="rp-play" data-rp-play aria-label="Tinglash">'
+ ic("m19.875 10.915-12-6.925a1.242 1.242 0 0 0-1.25 0A1.24 1.24 0 0 0 6 5.075V18.93a1.251 1.251 0 0 0 1.875 1.085l12-6.93c.39-.225.625-.63.625-1.085 0-.455-.235-.855-.625-1.085Z").replace("<svg", '<svg class="rp-i-play"')
+ ic("M7 4.5h3.5v15H7zm6.5 0H17v15h-3.5z").replace("<svg", '<svg class="rp-i-stop"') + '<i class="rp-spin"></i></button>'
+ '<span class="rp-bar"><i></i></span>'
+ '<div class="rp-foot"><div class="rp-st" role="group" aria-label="Stansiya">'
+ STATIONS.map(function (k) { return '<button type="button" data-rp-st="' + k + '">' + NAMES[k] + "</button>"; }).join("")
+ '</div><button type="button" class="rp-mute" data-rp-mute aria-label="Ovozni oʻchirish">'
+ ic("M11 5 6.5 8.5H3v7h3.5L11 19V5Zm4.5 3.5a5 5 0 0 1 0 7l-1-1a3.6 3.6 0 0 0 0-5l1-1Zm2.5-2.5a8.5 8.5 0 0 1 0 12l-1-1a7.1 7.1 0 0 0 0-10l1-1Z").replace("<svg", '<svg class="rp-i-vol"')
+ ic("M11 5 6.5 8.5H3v7h3.5L11 19V5Zm4.3 4.2 1-1 2.2 2.3 2.2-2.3 1 1-2.2 2.3 2.2 2.2-1 1-2.2-2.2-2.2 2.2-1-1 2.2-2.2-2.2-2.3Z").replace("<svg", '<svg class="rp-i-mute"')
+ "</button></div>";
nav.append(pop);
pop.addEventListener("click", function (e) {
var b;
if (e.target.closest("[data-rp-play]")) return R.toggle();
if ((b = e.target.closest("[data-rp-st]"))) { if (b.dataset.rpSt !== st.station) R.tune(b.dataset.rpSt); return; }
if (e.target.closest("[data-rp-mute]")) return R.mute();
if (e.target.closest(".rp-top")) popClose();
});
nav.addEventListener("mouseenter", function () { popOpen(false); });
nav.addEventListener("mouseleave", function () { clearTimeout(popT); popT = setTimeout(popClose, 260); });
nav.querySelector(".nav-btn").addEventListener("click", popClose);
R.on(popDraw);
}
R.peek = function () { if (nav && nav.matches(":hover")) popOpen(false); };

// Har sahifa almashganda (`app.js`): radio sahifasidan chiqilgan bo'lsa va chalayotgan bo'lsa — kompyuterda tugma
// ostida pleyer o'zi ochilib-yopiladi
R.refresh = function () {
var on = onPage();
if (on) popClose();
else if (wasOn && st.playing) popOpen(true);
wasOn = on;
};

// ── Radio sahifasi ─────────────────────────────────────────────────────────────────────────────────────────
// Matn: yaponcha lotincha (romaji) va ieroglifda (kanji). "uzbek" maydoni ko'rsatilmaydi (ko'pincha romaji nusxasi)
var LANGS = ["romaji", "kanji"];
var parseLrc = function (text) {
var out = [], plain = [];
(text || "").split("\n").forEach(function (line) {
var m = line.match(/^\s*\[(\d+):(\d+(?:\.\d+)?)\]\s*(.*)$/);
if (m) { if (m[3].trim()) out.push({ t: +m[1] * 60 + +m[2], text: m[3].trim() }); }
else if (line.trim() && !/^\[[a-z]+:/i.test(line.trim())) plain.push({ t: -1, text: line.trim() });
});
return out.length ? out.sort(function (a, b) { return a.t - b.t; }) : plain;
};

R.mount = function (el, signal) {
var q = function (s) { return el.querySelector(s); };
var card = q(".rd-card");
var cover = q("[data-rd-cover]"), ring = q("[data-rd-ring]"), bar = q("[data-rd-bar]");
var lines = q("[data-rd-lines]"), langs = q("[data-rd-langs]"), info = q("[data-rd-info]");
var vol = q("[data-rd-vol]");
var lang = LANGS.indexOf(ls.get("kr-lang")) >= 0 ? ls.get("kr-lang") : "romaji";
var shownId = null, lyr = [], active = -1, raf = 0;
if (matchMedia("(max-width: 1023px)").matches) setTab("q");

function setTab(t) {
card.dataset.tab = t;
el.querySelectorAll("[data-rd-tab]").forEach(function (b) { var on = b.dataset.rdTab === t; b.classList.toggle("is-on", on); b.setAttribute("aria-selected", on); });
}
var drawLyrics = function (d) {
var l = (d && d.lyrics) || {};
var have = LANGS.filter(function (k) { return l[k]; });
langs.hidden = have.length < 2;
langs.querySelectorAll("[data-rd-lang]").forEach(function (b) { b.hidden = have.indexOf(b.dataset.rdLang) < 0; });
var use = have.indexOf(lang) >= 0 ? lang : have[0];
langs.querySelectorAll("[data-rd-lang]").forEach(function (b) { b.classList.toggle("is-on", b.dataset.rdLang === use); });
lyr = use ? parseLrc(l[use]) : [];
active = -1;
lines.classList.toggle("is-plain", lyr.length > 0 && lyr[0].t < 0);
lines.innerHTML = lyr.length
? lyr.map(function (x, i) { return '<p data-i="' + i + '">' + esc(x.text) + "</p>"; }).join("")
: '<p class="rd-empty">' + (d ? "Bu qoʻshiq uchun matn yoʻq" : "Matn yuklanmoqda…") + "</p>";
lines.scrollTop = 0;
};
var drawInfo = function (d) {
var i = (d && d.info) || {};
var chips = [d && d.category, d && d.bpm ? Math.round(d.bpm) + " BPM" : "", d && d.energy ? "Energiya " + Math.round(d.energy) + "%" : ""].filter(Boolean);
var html = chips.length ? '<div class="rd-chips">' + chips.map(function (c) { return "<span>" + esc(c) + "</span>"; }).join("") + "</div>" : "";
if (i.description) html += '<p class="rd-desc">' + esc(i.description) + "</p>";
(i.details || []).forEach(function (x) { html += '<div class="rd-det"><b>' + esc(x.title) + "</b><p>" + esc(x.text) + "</p></div>"; });
if (!i.description && !(i.details || []).length) html += '<p class="rd-empty">' + (d ? "Bu qoʻshiq haqida maʼlumot hali yoʻq" : "Tavsif yuklanmoqda…") + "</p>";
info.innerHTML = html;
};
var drawQueue = function () {
var list = upcoming().slice(0, 14);
var ol = q("[data-rd-queue]");
if (!list.length) { if (st.error) ol.innerHTML = '<li class="rd-empty">Radio bilan aloqa yoʻq</li>'; return; }
ol.innerHTML = list.map(function (s, i) {
return '<li class="rd-qi' + (i === 0 ? " is-on" : "") + '">'
+ '<span class="rd-qc">' + (s.cover ? '<img src="' + esc(s.cover) + '" alt="" loading="lazy" decoding="async">' : "") + (i === 0 ? '<i class="rd-eq" aria-hidden="true"><i></i><i></i><i></i></i>' : "") + "</span>"
+ '<span class="rd-qt"><b>' + esc(s.title || s.id) + "</b><small>" + esc(s.artist || "") + "</small></span>"
+ '<span class="mono rd-qh">' + (i === 0 ? "Hozir" : hhmm(s.start)) + "</span></li>";
}).join("");
};
// Tinglovchilar: shu stansiyadagi son (o'zgarsa — raqam silliq sanaladi) va stansiya tablaridagi kichik sonlar
var onEl = q("[data-rd-on]"), onN = q("[data-rd-on-n]"), onT = q("[data-rd-on-t]"), shownN = -1, countRaf = 0;
var drawCounts = function () {
var c = st.listeners;
if (!c || !onEl) return;
el.querySelectorAll("[data-rd-stc]").forEach(function (x) { var n = c.stations[x.dataset.rdStc] || 0; x.hidden = !n; x.textContent = n; });
var n = c.stations[st.station] || 0;
onEl.hidden = false;
onEl.classList.toggle("is-empty", !n);
onT.textContent = n ? "kishi hozir tinglayapti" : "Hozircha hech kim — birinchi boʻling";
onN.hidden = !n;
if (n === shownN) return;
var from = shownN < 0 ? n : shownN, t0 = performance.now();
shownN = n;
cancelAnimationFrame(countRaf);
if (reduce || from === n) { onN.textContent = n; return; }
onEl.classList.remove("is-bump"); void onEl.offsetWidth; onEl.classList.add("is-bump");
(function tick(t) {
var k = Math.min(1, (t - t0) / 600);
onN.textContent = Math.round(from + (n - from) * (1 - Math.pow(1 - k, 3)));
if (k < 1) countRaf = requestAnimationFrame(tick);
})(t0);
};
var draw = function () {
drawCounts();
el.classList.toggle("is-play", st.playing);
el.classList.toggle("is-wait", st.playing && st.waiting);
el.querySelectorAll("[data-rd-station]").forEach(function (b) { var on = b.dataset.rdStation === st.station; b.classList.toggle("is-on", on); b.setAttribute("aria-selected", on); });
el.querySelectorAll("[data-rd-play]").forEach(function (b) { b.setAttribute("aria-label", st.playing ? "Toʻxtatish" : "Tinglash"); });
q("[data-rd-mute]").classList.toggle("is-muted", st.muted || st.vol === 0);
if (document.activeElement !== vol) { vol.value = st.muted ? 0 : st.vol; }
vol.style.setProperty("--v", (st.muted ? 0 : st.vol) * 100 + "%");
var s = st.slot;
if (!s) {
if (st.error) { q("[data-rd-title]").textContent = "Radio bilan aloqa yoʻq"; q("[data-rd-artist]").textContent = "Birozdan keyin qayta urinib koʻring"; }
drawQueue();
return;
}
q("[data-rd-title]").textContent = s.title || s.id;
q("[data-rd-artist]").textContent = s.artist || "";
q("[data-rd-cat]").textContent = s.category || " ";
q("[data-rd-dur]").textContent = clock(s.duration / 1000);
if (s.cover && cover.getAttribute("src") !== s.cover) {
cover.hidden = false;
cover.classList.remove("is-in");
cover.onload = function () { cover.classList.add("is-in"); };
cover.src = s.cover;
}
drawQueue();
var key = s.id + ":" + s.start;
if (shownId !== key) {
shownId = key;
drawLyrics(null); drawInfo(null);
track(s.id).then(function (d) { if (shownId === key && !(signal && signal.aborted)) { drawLyrics(d); drawInfo(d); el._rd = d; } });
}
};
// Har kadrda: chiziq, vaqt, matndagi joriy satr
var tick = function () {
raf = requestAnimationFrame(tick);
var s = st.slot;
if (!s) return;
var pos = R.position(), dur = s.duration / 1000;
var pct = Math.min(100, pos / dur * 100);
ring.style.strokeDashoffset = 100 - pct;
bar.style.width = pct + "%";
var t = clock(pos);
var pe = q("[data-rd-pos]");
if (pe.textContent !== t) pe.textContent = t;
if (!lyr.length || lyr[0].t < 0) return;
var a = -1;
for (var i = 0; i < lyr.length; i++) { if (lyr[i].t <= pos + 0.15) a = i; else break; }
if (a === active) return;
var prev = lines.querySelector(".is-on");
if (prev) prev.classList.remove("is-on");
active = a;
var cur = a >= 0 && lines.children[a];
if (!cur) return;
cur.classList.add("is-on");
if (lines.offsetParent) lines.scrollTo({ top: cur.offsetTop - lines.clientHeight / 2 + cur.offsetHeight / 2, behavior: reduce ? "auto" : "smooth" });
};
raf = requestAnimationFrame(tick);

el.addEventListener("click", function (e) {
var b;
// Muqovaga bosilganda ham (telefonda tugma muqova ustida emas)
if (e.target.closest("[data-rd-play], .rd-cover")) return R.toggle();
if ((b = e.target.closest("[data-rd-station]"))) return R.tune(b.dataset.rdStation);
if ((b = e.target.closest("[data-rd-tab]"))) return setTab(b.dataset.rdTab);
if ((b = e.target.closest("[data-rd-lang]"))) { lang = b.dataset.rdLang; ls.set("kr-lang", lang); return drawLyrics(el._rd); }
if (e.target.closest("[data-rd-mute]")) return R.mute();
});
vol.addEventListener("input", function () { R.volume(parseFloat(vol.value)); });

var off = R.on(draw);
if (!st.listeners) pollCounts();
if (!st.slots.length || !current()) load().then(sync); else sync();
if (signal) signal.addEventListener("abort", function () { off(); cancelAnimationFrame(raf); cancelAnimationFrame(countRaf); });
};
})();
