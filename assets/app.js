// Kawaii Manga — sahifadagi kichik bezaklar. Hammasi ixtiyoriy: JS bo'lmasa ham sahifa to'liq o'qiladi.
// Freymvork yo'q; holat faqat DOM klasslarida. Harakatni kamaytirish yoqilgan bo'lsa avtomatik almashishlar o'chadi.
(function () {
"use strict";
var root = document.documentElement;
var reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
// iOS Safari `:active` holatini faqat sahifada touchstart tinglovchisi bo'lsa ko'rsatadi (telefonda bosish effektlari)
document.addEventListener("touchstart", function () {}, { passive: true });
// Shu sessiyada ochilgan sahifalar (kirish animatsiyalari faqat birinchi marta)
var SEEN = "spa:seen";
var seenList = function () { try { return JSON.parse(sessionStorage.getItem(SEEN)) || []; } catch (e) { return []; } };
var seenHas = function (k) { return seenList().indexOf(k) >= 0; };
var seenAdd = function (k) { try { var l = seenList().filter(function (x) { return x !== k; }); l.push(k); sessionStorage.setItem(SEEN, JSON.stringify(l.slice(-80))); } catch (e) {} };
var desktop = matchMedia("(min-width: 1024px)");

// ── Kawaii ID: sarlavhadagi avatar va menyudagi profil ───────────────────────────────────────────────────────
// Sahifalar hamma uchun bir xil (keshlanadi) — kim kirganini JS bir marta so'raydi (`/play/me`, keshlanmaydi).
// Kirish havolasiga qaytish manzili bosilgan paytdagi sahifa qo'shiladi.
document.addEventListener("click", function (e) {
var a = e.target.closest && e.target.closest("a[data-login]");
if (a) a.href = a.getAttribute("href").split("?")[0] + "?return=" + encodeURIComponent(location.href);
}, true);
fetch("/play/me").then(function (r) { return r.ok ? r.json() : null; }).then(function (m) {
if (!m) return;
var esc = function (t) { return String(t || "").replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); };
var face = m.avatar ? '<img src="' + esc(m.avatar) + '" alt="" referrerpolicy="no-referrer">' : "<span>" + esc((m.name || "?").charAt(0).toUpperCase()) + "</span>";
document.querySelectorAll("[data-me], [data-me-menu]").forEach(function (a) {
a.removeAttribute("data-login");
a.href = "/profil";
a.setAttribute("data-no-spa", "");
a.classList.add("is-in");
a.classList.toggle("is-pass", !!m.pass);
a.setAttribute("aria-label", "Profil — " + (m.name || ""));
a.title = m.name || "Profil";
});
var av = document.querySelector("[data-me]");
if (av) av.innerHTML = face;
var mm = document.querySelector("[data-me-menu]");
if (mm) {
var mav = mm.querySelector(".menu-av"), mb = mm.querySelector(".menu-pt b"), ms = mm.querySelector(".menu-pt span");
if (mav) mav.innerHTML = face;
if (mb) mb.textContent = m.name || "Profil";
if (ms) ms.textContent = "@" + (m.usr || "") + (m.pass ? " · Kawaii Pass" : "");
}
}).catch(function () {});

// ── Umumiy UI: bildirishnoma (toast) va dialog — brauzerning alert/confirm/prompt o'rniga, sayt dizaynida ──────────
// kvToast(matn, "success" | "warning" | "error" | "info") — pastdan chiqib, bir necha soniyada yo'qoladi.
// kvDialog({ title, text, input: { value, placeholder, type }, ok, cancel, danger }) → Promise: kiritilgan matn, true yoki null.
var ICON = function (id) { return '<svg class="i i-5" aria-hidden="true"><use href="#i-' + id + '"></use></svg>'; };
var escHtml = function (t) { return String(t == null ? "" : t).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); };
var toastBox = null;
window.kvToast = function (text, type, ms) {
type = type || "info";
if (!toastBox) { toastBox = document.createElement("div"); toastBox.className = "toasts"; toastBox.setAttribute("role", "status"); toastBox.setAttribute("aria-live", "polite"); document.body.append(toastBox); }
var t = document.createElement("div");
t.className = "toast is-" + type;
t.innerHTML = '<span class="toast-ic">' + ICON({ success: "check", warning: "warning", error: "x", info: "bell" }[type] || "bell") + "</span><span class=\"toast-t\">" + escHtml(text) + '</span><button class="toast-x" type="button" aria-label="Yopish">' + ICON("x") + "</button>";
var gone = false;
var close = function () { if (gone) return; gone = true; t.classList.add("is-out"); setTimeout(function () { t.remove(); }, 320); };
t.querySelector(".toast-x").addEventListener("click", close);
toastBox.append(t);
// Ko'pi bilan 3 tasi birga
while (toastBox.children.length > 3) toastBox.firstElementChild.remove();
setTimeout(close, ms || (type === "error" ? 5000 : 3200));
return close;
};
window.kvDialog = function (o) {
o = o || {};
return new Promise(function (done) {
var back = document.createElement("div");
back.className = "dlg-back";
back.innerHTML = '<div class="dlg" role="dialog" aria-modal="true" aria-labelledby="dlg-t">' +
'<b class="dlg-t" id="dlg-t">' + escHtml(o.title || "") + "</b>" +
(o.text ? '<p class="dlg-p">' + escHtml(o.text) + "</p>" : "") +
(o.input ? '<input class="dlg-in" type="' + (o.input.type || "text") + '" value="' + escHtml(o.input.value || "") + '" placeholder="' + escHtml(o.input.placeholder || "") + '" spellcheck="false" autocomplete="off">' : "") +
'<span class="dlg-err" role="alert"></span>' +
'<div class="dlg-acts"><button class="dlg-btn" type="button" data-no>' + escHtml(o.cancel || "Bekor qilish") + '</button>' +
'<button class="dlg-btn is-ok' + (o.danger ? " is-danger" : "") + '" type="button" data-ok>' + escHtml(o.ok || "OK") + "</button></div></div>";
var input = back.querySelector(".dlg-in"), err = back.querySelector(".dlg-err");
var prev = document.activeElement;
var finish = function (v) {
back.classList.add("is-out");
document.removeEventListener("keydown", key, true);
setTimeout(function () { back.remove(); if (prev && prev.focus) try { prev.focus({ preventScroll: true }); } catch (e) {} }, 220);
done(v);
};
var ok = function () {
if (!input) return finish(true);
var v = input.value.trim();
var bad = o.validate && o.validate(v);
if (bad) { err.textContent = bad; input.focus(); return; }
finish(v);
};
var key = function (e) {
if (e.key === "Escape") { e.preventDefault(); finish(null); }
else if (e.key === "Enter" && (!input || document.activeElement === input)) { e.preventDefault(); ok(); }
};
back.addEventListener("mousedown", function (e) { if (e.target === back) finish(null); });
back.querySelector("[data-no]").addEventListener("click", function () { finish(null); });
back.querySelector("[data-ok]").addEventListener("click", ok);
document.addEventListener("keydown", key, true);
document.body.append(back);
setTimeout(function () {
if (input) { input.focus(); var n = input.value.length; try { input.setSelectionRange(n, n); } catch (e) {} }
else back.querySelector("[data-ok]").focus();
}, 30);
});
};

// ── Foydalanuvchi faoliyati (saytning o'z bazasi — `views::me`) ─────────────────────────────────────────────────
// Sahifa hamma uchun bir xil keshlanadi: har sahifada `/me/state` bir marta so'raladi va tugmalar holati (saqlangan,
// sevimli, obuna, qo'ng'iroqcha, yoqtirilgan), o'zinikilarda "O'chirish", yozish formalari va bildirishnomalar soni
// shu bilan belgilanadi. Yozish — `POST` (`X-Kawaii: 1`), kirmagan bo'lsa Kawaii ID'ga.
var me = null;
var post = function (url, data, method) {
var body = new URLSearchParams();
Object.keys(data || {}).forEach(function (k) { if (data[k] != null) body.append(k, data[k]); });
return fetch(url, { method: method || "POST", credentials: "same-origin", headers: { "x-kawaii": "1", "content-type": "application/x-www-form-urlencoded" }, body: method === "DELETE" ? undefined : body })
.then(function (r) {
if (r.status === 401) { location.href = "/login?return=" + encodeURIComponent(location.href); throw new Error("login"); }
var ct = r.headers.get("content-type") || "";
var out = ct.indexOf("json") >= 0 ? r.json() : r.text();
return out.then(function (v) { if (!r.ok) throw new Error((v && v.error && v.error.message) || "Xato"); return v; });
});
};
var needLogin = function () { if (me) return false; location.href = "/login?return=" + encodeURIComponent(location.href); return true; };
var pressed = function (el, on) {
el.setAttribute("aria-pressed", on ? "true" : "false"); el.classList.toggle("is-on", !!on);
// Obuna: "+" ↔ "✓"
if (el.hasAttribute("data-sub")) { var u = el.querySelector("use"); if (u) u.setAttribute("href", on ? "#i-check" : "#i-plus"); }
// Yurak, xatcho'p, qo'ng'iroqcha — bosilganda to'ldirilgan ikonka
var use = el.hasAttribute("data-mark") && el.querySelector("use");
if (use) {
var base = (use.getAttribute("href") || "").replace(/-fill$/, "");
if (/#i-(heart|bookmark|bell)$/.test(base)) use.setAttribute("href", on ? base + "-fill" : base);
}
// Izoh/sharhdagi "yoqtirish" — bosilganda to'ldirilgan
var lu = el.hasAttribute("data-like") && el.querySelector("use");
if (lu) {
var lb = (lu.getAttribute("href") || "").replace(/-fill$/, "");
if (lb === "#i-like") lu.setAttribute("href", on ? "#i-like-fill" : lb);
}
};
// Bosilganda effekt (yoqilganda — "fx-on", o'chirilganda — "fx-off"); turi CSS'da tugmaga qarab (yurak, xatcho'p, …)
var fx = function (el, on) {
if (reduce) return;
el.classList.remove("fx-on", "fx-off");
void el.offsetWidth;
el.classList.add(on ? "fx-on" : "fx-off");
clearTimeout(el.__fx);
el.__fx = setTimeout(function () { el.classList.remove("fx-on", "fx-off"); }, 900);
};
var setBadge = function (n) {
document.querySelectorAll("[data-ntf]").forEach(function (b) {
var s = b.querySelector(".ntf-badge");
if (!n) { if (s) s.remove(); return; }
if (!s) { s = document.createElement("span"); s.className = "ntf-badge"; b.append(s); }
s.textContent = n > 99 ? "99+" : n;
});
};
var collect = function (sel, attr, rx) {
var out = [];
document.querySelectorAll(sel).forEach(function (el) { var m = (el.getAttribute(attr) || "").match(rx); if (m && out.indexOf(m[1]) < 0) out.push(m[1]); });
return out;
};
// Anime ro'yxati tugmasi (`[data-list]`): bosilganda holatlar menyusi, tanlansa — `POST /me/list`
var listShow = function (p, st) {
p.dataset.st = st;
var item = st && p.querySelector('[data-st="' + st + '"]');
p.querySelector(".ls-t").textContent = item ? item.textContent : "Roʻyxatga";
p.querySelector(".ls-btn").classList.toggle("is-on", !!st);
p.querySelectorAll("[role=menuitemradio]").forEach(function (b) { b.setAttribute("aria-checked", b.dataset.st === st ? "true" : "false"); });
var rm = p.querySelector(".ls-rm"); if (rm) rm.hidden = !st;
var dot = p.querySelector(".ls-btn .ls-dot"); if (dot) dot.className = "ls-dot st-" + st;
};
var listOpen = function (p, on) {
document.querySelectorAll(".ls-pick.open").forEach(function (x) { if (x !== p) { x.classList.remove("open"); x.querySelector(".ls-btn").setAttribute("aria-expanded", "false"); } });
if (!p) return;
p.classList.toggle("open", on);
p.querySelector(".ls-btn").setAttribute("aria-expanded", on ? "true" : "false");
};
document.addEventListener("click", function (e) {
var p = e.target.closest && e.target.closest(".ls-pick");
if (!p) return listOpen(null);
if (e.target.closest(".ls-btn")) return listOpen(p, !p.classList.contains("open"));
var b = e.target.closest("[data-st]");
if (!b || p.getAttribute("aria-busy")) return;
var st = b.dataset.st, before = p.dataset.st || "";
listOpen(p, false);
if (needLogin()) return;
if (st === before) return;
listShow(p, st);
p.setAttribute("aria-busy", "true");
post("/me/list", { id: p.dataset.list, status: st }).then(function () {
// "Rejada" = saqlangan: shu sahifadagi xatcho'p tugmalari ham
document.querySelectorAll('[data-mark="saved:' + p.dataset.list + '"]').forEach(function (x) { pressed(x, st === "planned"); });
kvToast(st ? "Roʻyxat: " + b.textContent.trim() : "Roʻyxatdan olib tashlandi", "success");
document.dispatchEvent(new CustomEvent("kv:list", { detail: { id: p.dataset.list, status: st } }));
}).catch(function (err) { listShow(p, before); if (err.message !== "login") kvToast(err.message, "error"); })
.finally(function () { p.removeAttribute("aria-busy"); });
});
document.addEventListener("keydown", function (e) { if (e.key === "Escape") listOpen(null); });
window.kvSocial = function () {
var t = collect("[data-mark^='saved:'],[data-mark^='fav_title:'],[data-compose]", "data-mark", /:(\d+)$/)
.concat(collect("[data-title-id]", "data-title-id", /^(\d+)$/));
var c = collect("[data-mark^='fav_character:']", "data-mark", /:(\d+)$/);
var st = collect("[data-mark^='fav_studio:']", "data-mark", /:(\d+)$/);
var f = collect("[data-sub]", "data-sub-id", /^(\d+)$/);
var cm = collect("[data-cm]", "data-cm", /^(\d+)$/);
var rv = collect("[data-rv]", "data-rv", /^(\d+)$/);
var qs = "?t=" + t.join(",") + "&c=" + c.join(",") + "&s=" + st.join(",") + "&f=" + f.join(",") + "&cm=" + cm.join(",") + "&rv=" + rv.join(",");
return fetch("/me/state" + qs, { credentials: "same-origin" }).then(function (r) { return r.ok ? r.json() : { user: null }; }).then(function (s) {
me = s.user || null;
root.classList.toggle("is-in", !!me);
root.classList.toggle("is-out", !me);
// Muharrir kirmaganda ham ko'rinadi, lekin yozib bo'lmaydi
document.querySelectorAll(".composer .rte-area").forEach(function (a) {
a.contentEditable = me ? "true" : "false";
if (!a.dataset.ph) a.dataset.ph = a.dataset.placeholder;
a.dataset.placeholder = me ? a.dataset.ph : "Yozish uchun Kawaii ID bilan kiring";
});
setBadge(me ? s.unread || 0 : 0);
var m = s.marks || {};
var has = function (list, id) { return (list || []).indexOf(+id) >= 0; };
// Anime ro'yxati tugmasi: joriy holat nomi
var lst = {}; (s.lists || []).forEach(function (x) { lst[x[0]] = x[1]; });
// Profildagi qatorlar holati server tomonidan chizilgan (`data-st`) — tegilmaydi
document.querySelectorAll(".ls-pick:not([data-st])").forEach(function (p) { listShow(p, lst[p.dataset.list] || ""); });
// Epizod sahifasi / telefondagi ro'yxat menyusi (`[data-ep-acts]`) — bazadagi holat bilan
window.kvListsState = lst; // sahifa almashganda ham (franshiza sahifasi) — oxirgi holat
document.dispatchEvent(new CustomEvent("kv:lists-state", { detail: lst }));
document.querySelectorAll("[data-mark]").forEach(function (b) {
var p = b.dataset.mark.split(":");
pressed(b, has(m[p[0]], p[1]));
});
document.querySelectorAll("[data-sub]").forEach(function (b) {
var on = has(s.subscribed, b.dataset.subId);
pressed(b, on);
var bell = b.parentNode.querySelector("[data-mark^='bell:']");
if (bell) bell.hidden = !on;
var t = b.querySelector(".sub-t"); if (t) t.textContent = on ? "Obuna boʻlingan" : "Obuna boʻlish";
});
document.querySelectorAll("[data-like]").forEach(function (b) {
var p = b.dataset.like.split(":");
pressed(b, has(p[0] === "comment" ? m.liked_comments : m.liked_reviews, p[1]));
});
var hist = document.querySelector("[data-home-history]");
if (hist && me && !hist.dataset.loaded) {
hist.dataset.loaded = "1";
fetch("/me/history", { credentials: "same-origin" }).then(function (r) { return r.text(); }).then(function (html) {
if (!html.trim()) return;
var slot = hist.querySelector(".hist-slot");
slot.innerHTML = html;
hist.hidden = false;
slot.querySelectorAll("[data-scroller]").forEach(function (b) { if (window.kvScroller) window.kvScroller(b); });
}).catch(function () {});
}
document.querySelectorAll("[data-owner]").forEach(function (a) {
var d = a.querySelector(":scope > .cm-main > .cm-actions [data-del]");
if (d) d.hidden = !me || a.dataset.owner !== me.id;
});
}).catch(function () {});
};

document.addEventListener("click", function (e) {
var el = e.target.closest && e.target.closest("[data-mark],[data-sub],[data-like],[data-del],[data-ntf-read]");
if (!el) return;
e.preventDefault();
if (el.hasAttribute("data-ntf-read")) { post("/notifications/read").then(function () { setBadge(0); document.querySelectorAll(".ntf.is-new").forEach(function (n) { n.classList.remove("is-new"); }); if (window.kvNtfReload) window.kvNtfReload(true); }).catch(function () {}); return; }
if (needLogin() || el.getAttribute("aria-busy")) return;
el.setAttribute("aria-busy", "true");
var done = function () { el.removeAttribute("aria-busy"); };
var on = el.getAttribute("aria-pressed") !== "true";
if (el.hasAttribute("data-mark")) {
var p = el.dataset.mark.split(":");
pressed(el, on);
fx(el, on);
post("/me/mark", { mark: p[0], id: p[1], on: on ? 1 : 0 }).then(done, function () { pressed(el, !on); done(); });
} else if (el.hasAttribute("data-sub")) {
post("/fandub/" + el.dataset.sub + "/subscribe", { on: on ? 1 : 0 }).then(function (r) {
pressed(el, on);
fx(el, on);
var t = el.querySelector(".sub-t"); if (t) t.textContent = on ? "Obuna boʻlingan" : "Obuna boʻlish";
var bell = el.parentNode.querySelector("[data-mark^='bell:']");
if (bell) { bell.hidden = !on; if (!on) pressed(bell, false); else fx(bell, true); }
var n = document.querySelector("[data-subs-count]"); if (n && r && r.subscribers != null) n.textContent = r.subscribers;
done();
}, done);
} else if (el.hasAttribute("data-like")) {
var q = el.dataset.like.split(":");
post("/" + (q[0] === "comment" ? "comments" : "reviews") + "/" + q[1] + "/like", { on: on ? 1 : 0 }).then(function (r) {
pressed(el, r.on); fx(el, r.on); var n = el.querySelector("span"); if (n) n.textContent = r.count; done();
}, done);
} else if (el.hasAttribute("data-del")) {
kvDialog({ title: "Oʻchirilsinmi?", text: "Bu amalni qaytarib boʻlmaydi.", ok: "Oʻchirish", danger: true }).then(function (yes) {
if (!yes) return done();
post(el.dataset.del, null, "DELETE").then(function () {
kvToast("Oʻchirildi", "success");
var a = el.closest(".cm"); if (a) { a.style.transition = "opacity .25s"; a.style.opacity = "0"; setTimeout(function () { a.remove(); }, 260); }
if (window.kvForget) window.kvForget(location.pathname + location.search);
}, function (err) { done(); kvToast(err.message, "error"); });
});
}
});

// ── Matn muharriri (`ui::editor`, `[data-rich]`): izoh, javob, sharh va baho uchun bitta komponent ─────────────────
// Uslublar: qalin, kursiv, tagiga chizilgan, o'chirilgan, spoyler (faqat belgilangan so'zlar), iqtibos, havola.
// Matn yashirin maydonga HTML bo'lib yoziladi, server uni ruxsat etilgan teglargacha tozalaydi (`crate::rich`).
// Joylashtirilgan matn — faqat oddiy matn (boshqa saytning ranglari/shriftlari kirmaydi). Muharrir ichida brauzerning
// o'ng tugma menyusi chiqmaydi (uslub tugmalari pastda turadi).
var rteSync = function (box) {
var area = box.querySelector(".rte-area"), input = box.querySelector("input[type=hidden]");
if (!area || !input) return "";
var html = area.innerHTML.replace(/<div><br><\/div>/g, "<br>").trim();
var empty = !area.textContent.trim();
input.value = empty ? "" : html;
box.classList.toggle("is-empty", empty);
return input.value;
};
var rteSpoiler = function (area) {
var sel = getSelection();
if (!sel.rangeCount || sel.isCollapsed) return;
var range = sel.getRangeAt(0);
if (!area.contains(range.commonAncestorContainer)) return;
// Belgilangan joy spoyler ichida bo'lsa — spoyler olib tashlanadi
var node = range.commonAncestorContainer.nodeType === 1 ? range.commonAncestorContainer : range.commonAncestorContainer.parentNode;
var sp = node.closest && node.closest(".spoiler");
if (sp && area.contains(sp)) { while (sp.firstChild) sp.parentNode.insertBefore(sp.firstChild, sp); sp.remove(); return; }
var span = document.createElement("span");
span.className = "spoiler";
try { range.surroundContents(span); } catch (err) { span.append(range.extractContents()); range.insertNode(span); }
sel.removeAllRanges();
var r = document.createRange(); r.setStartAfter(span); r.collapse(true); sel.addRange(r);
};
// Forum muharriri (`[data-full]`): YouTube havolasidan video id
var ytId = function (u) {
var m = String(u || "").trim().match(/^https?:\/\/(?:www\.|m\.)?(?:youtu\.be\/|youtube\.com\/(?:watch\?(?:[^#]*&)?v=|shorts\/|embed\/|live\/))([A-Za-z0-9_-]{11})(?:[?&#\/].*)?$/i);
return m ? m[1] : "";
};
// Video va rasm — muharrirda bitta butun blok (ichiga yozilmaydi, Backspace bilan o'chadi); ortidan bo'sh qator
var rteYt = function (id) { return '<div class="yt" data-yt="' + id + '" contenteditable="false"><img src="https://i.ytimg.com/vi/' + id + '/hqdefault.jpg" alt=""></div><div><br></div>'; };
var rtePic = function (u) { return '<div class="pic" contenteditable="false"><img src="' + escHtml(u) + '" alt=""></div><div><br></div>'; };
// Ko'rinishdagi HTML → muharrir: pleyer (`.yt-embed`) yana video blokiga
var rteFromView = function (html) {
var t = document.createElement("template");
t.innerHTML = html;
t.content.querySelectorAll(".yt-embed").forEach(function (e) {
var f = e.querySelector("iframe"), m = f && f.src.match(/\/embed\/([A-Za-z0-9_-]{11})/);
if (!m) { e.remove(); return; }
var d = document.createElement("template"); d.innerHTML = rteYt(m[1]);
e.replaceWith(d.content.firstChild);
});
t.content.querySelectorAll(".pic").forEach(function (p) { p.setAttribute("contenteditable", "false"); });
var div = document.createElement("div"); div.append(t.content); return div.innerHTML;
};
// Yangi mavzu manbalari → matn oxiridagi ro'yxat (`div.srcs`; server tozalaydi, havolalar — faqat http/https)
var fwSourcesHtml = function (list) {
var items = Array.prototype.map.call(list.querySelectorAll("li"), function (li) {
var u = li.querySelector("[data-u]").value.trim(), t = li.querySelector("[data-t]").value.trim();
if (!/^https?:\/\/[^\s"<>]+\.[^\s"<>]+$/i.test(u)) return "";
var host = u.replace(/^https?:\/\/(www\.)?/i, "").split(/[\/?#]/)[0];
return '<li><a href="' + escHtml(u) + '">' + escHtml(t || host) + "</a>" + (t ? " · " + escHtml(host) : "") + "</li>";
}).filter(Boolean);
return items.length ? '<div class="srcs"><p>Manbalar</p><ol>' + items.join("") + "</ol></div>" : "";
};
// Kursor turgan yuqori darajadagi bloklar (maydonning bevosita bolalari); matn blokda bo'lmasa — avval blokka
var rteBlocks = function (area) {
var sel = getSelection();
if (!sel.rangeCount) return [];
var top = function (n) { while (n && n.parentNode !== area) n = n.parentNode; return n; };
var a = top(sel.anchorNode);
if (!a || a.nodeType !== 1 || /^(SPAN|B|I|U|S|A|STRONG|EM|STRIKE|BR)$/.test(a.tagName)) { document.execCommand("formatBlock", false, "div"); a = top(sel.anchorNode); }
var range = sel.getRangeAt(0), out = [];
Array.prototype.forEach.call(area.children, function (c) { if (range.intersectsNode(c)) out.push(c); });
if (!out.length && a && a.nodeType === 1) out.push(a);
return out;
};
var rteAlign = function (area, cls) {
var blocks = rteBlocks(area);
var all = blocks.length && blocks.every(function (b) { return b.classList.contains(cls); });
blocks.forEach(function (b) { b.classList.remove("al-c", "al-r"); if (cls !== "al-l" && !all) b.classList.add(cls); if (!b.className) b.removeAttribute("class"); });
};
// Dialog paytida belgilangan joy yo'qolmasin: saqlanadi va qaytariladi
var rteAsk = function (box, opts, done) {
var area = box.querySelector(".rte-area"), sel = getSelection(), saved = sel.rangeCount ? sel.getRangeAt(0).cloneRange() : null;
kvDialog(opts).then(function (v) {
if (!v) return;
area.focus();
if (saved) { var s2 = getSelection(); s2.removeAllRanges(); s2.addRange(saved); }
done(v.trim(), saved);
rteSync(box);
});
};
var rteCmd = function (box, cmd) {
var area = box.querySelector(".rte-area");
area.focus();
if (cmd === "h2" || cmd === "h3") document.execCommand("formatBlock", false, document.queryCommandValue("formatBlock") === cmd ? "div" : cmd);
else if (cmd === "al-l" || cmd === "al-c" || cmd === "al-r") rteAlign(area, cmd);
else if (cmd === "ul") document.execCommand("insertUnorderedList");
else if (cmd === "ol") document.execCommand("insertOrderedList");
else if (cmd === "hr") document.execCommand("insertHTML", false, "<hr><div><br></div>");
else if (cmd === "image") {
rteAsk(box, { title: "Rasm qoʻshish", text: "Rasm havolasi (https://… .jpg, .png, .webp yoki .gif). Rasm boshqa saytda turadi.", input: { value: "https://", placeholder: "https://…", type: "url" }, ok: "Qoʻshish",
validate: function (v) { return /^https:\/\/[^\s"<>]+\.[^\s"<>]+$/i.test(v.trim()) ? "" : "Toʻliq https:// manzil kiriting"; } }, function (u) { document.execCommand("insertHTML", false, rtePic(u)); });
return;
} else if (cmd === "youtube") {
rteAsk(box, { title: "YouTube video", text: "Video, treyler yoki Shorts havolasini qoʻying — maqolada pleyer boʻlib koʻrinadi.", input: { value: "", placeholder: "https://youtu.be/…", type: "url" }, ok: "Qoʻshish",
validate: function (v) { return ytId(v) ? "" : "YouTube havolasi emas"; } }, function (u) { document.execCommand("insertHTML", false, rteYt(ytId(u))); });
return;
}
else if (cmd === "spoiler") rteSpoiler(area);
else if (cmd === "quote") document.execCommand("formatBlock", false, document.queryCommandValue("formatBlock") === "blockquote" ? "div" : "blockquote");
else if (cmd === "link") {
// Belgilangan joy dialog paytida yo'qolmasin — saqlab, keyin tiklanadi
var sel = getSelection(), saved = sel.rangeCount ? sel.getRangeAt(0).cloneRange() : null;
kvDialog({ title: "Havola qoʻshish", text: "Belgilangan matn shu manzilga havola boʻladi.", input: { value: "https://", placeholder: "https://…", type: "url" }, ok: "Qoʻshish",
validate: function (v) { return /^https?:\/\/[^\s.]+\.\S+$/i.test(v) ? "" : "Toʻliq manzil kiriting: https://…"; } }).then(function (u) {
if (!u) return;
area.focus();
if (saved) { var s2 = getSelection(); s2.removeAllRanges(); s2.addRange(saved); }
if (saved && !saved.collapsed) document.execCommand("createLink", false, u);
else document.execCommand("insertHTML", false, '<a href="' + escHtml(u) + '">' + escHtml(u) + "</a>");
rteSync(box);
});
return;
} else if (cmd === "strike") document.execCommand("strikeThrough");
else document.execCommand(cmd);
rteState(box);
rteSync(box);
};
// Tugmalar holati: kursor qalin matnda bo'lsa "B" yonib turadi
var rteState = function (box) {
box.querySelectorAll("[data-cmd]").forEach(function (b) {
var c = b.dataset.cmd, on = false;
try {
if (c === "bold" || c === "italic" || c === "underline") on = document.queryCommandState(c);
else if (c === "strike") on = document.queryCommandState("strikeThrough");
else if (c === "quote") on = document.queryCommandValue("formatBlock") === "blockquote";
else if (c === "h2" || c === "h3") on = document.queryCommandValue("formatBlock") === c;
else if (c === "ul") on = document.queryCommandState("insertUnorderedList");
else if (c === "ol") on = document.queryCommandState("insertOrderedList");
else if (c === "al-c" || c === "al-r") { var sn = getSelection().anchorNode, el = sn && (sn.nodeType === 1 ? sn : sn.parentNode); on = !!(el && el.closest && el.closest("." + c)); }
else if (c === "spoiler") { var s = getSelection(); var n = s.anchorNode; on = !!(n && (n.nodeType === 1 ? n : n.parentNode).closest(".spoiler")); }
} catch (err) {}
b.classList.toggle("is-on", on);
});
};
document.addEventListener("mousedown", function (e) {
// Tugma bosilganda belgilangan matn yo'qolmasin
if (e.target.closest && e.target.closest(".rte-btn")) e.preventDefault();
});
document.addEventListener("click", function (e) {
// Kirmagan foydalanuvchi muharrirni bossa — Kawaii ID'ga
if (root.classList.contains("is-out") && e.target.closest && e.target.closest(".composer .rte") && !e.target.closest(".rte-login")) { e.preventDefault(); location.href = "/login?return=" + encodeURIComponent(location.href); return; }
var b = e.target.closest && e.target.closest(".rte-btn");
if (b) { e.preventDefault(); rteCmd(b.closest("[data-rich]"), b.dataset.cmd); return; }
var c = e.target.closest && e.target.closest("[data-rte-cancel]");
if (c) {
e.preventDefault();
var f = c.closest("form");
if (f && f.closest(".cm-thread")) { f.remove(); return; }
var box = c.closest("[data-rich]"); box.querySelector(".rte-area").innerHTML = ""; rteSync(box);
if (f) { var err = f.querySelector(".composer-err"); if (err) err.textContent = ""; f.querySelectorAll("input[name=score]").forEach(function (r) { r.checked = false; }); }
return;
}
// O'qishda: spoyler bosilganda ochiladi / yopiladi
var sp = e.target.closest && e.target.closest(".cm-body .spoiler");
if (sp) sp.classList.toggle("is-open");
});
document.addEventListener("input", function (e) { var box = e.target.closest && e.target.closest("[data-rich]"); if (box) rteSync(box); });
document.addEventListener("selectionchange", function () {
var a = document.activeElement;
if (a && a.classList && a.classList.contains("rte-area")) rteState(a.closest("[data-rich]"));
});
document.addEventListener("paste", function (e) {
var area = e.target.closest && e.target.closest(".rte-area");
if (!area) return;
e.preventDefault();
var t = (e.clipboardData || window.clipboardData).getData("text/plain");
// Forum muharririda faqat YouTube havolasi joylashtirilsa — video bo'lib qo'shiladi
var full = area.closest("[data-full]"), yid = full && ytId(t);
if (yid) { document.execCommand("insertHTML", false, rteYt(yid)); rteSync(full); return; }
document.execCommand("insertText", false, t);
});
document.addEventListener("contextmenu", function (e) { if (e.target.closest && e.target.closest(".rte-area")) e.preventDefault(); });
document.addEventListener("keydown", function (e) {
var area = e.target.closest && e.target.closest(".rte-area");
if (!area) return;
if ((e.ctrlKey || e.metaKey) && e.key === "Enter") { e.preventDefault(); var f = area.closest("form"); if (f) f.requestSubmit(); }
});

// Javoblar sahifasi (20 tadan): thread oxiriga (ochiq forma bo'lsa — undan oldin), yana bo'lsa "Yana javoblar"
var loadReplies = function (thread, url, page) {
var sk = document.createElement("div"); sk.className = "sk-cm"; sk.innerHTML = '<i class="sk sk-av"></i><span><i class="sk sk-l1"></i><i class="sk sk-l2"></i></span>';
var form = thread.querySelector(":scope > .composer");
thread.insertBefore(sk, form);
return fetch(url + (url.indexOf("?") < 0 ? "?" : "&") + "page=" + page, { credentials: "same-origin" }).then(function (x) {
var next = x.headers.get("x-next-page");
return x.text().then(function (html) {
var tpl = document.createElement("template"); tpl.innerHTML = html;
sk.remove();
thread.querySelectorAll(":scope > [data-more-replies]").forEach(function (b) { b.remove(); });
thread.insertBefore(tpl.content, form);
if (next) {
var b = document.createElement("button");
b.type = "button"; b.className = "cm-show cm-more-r"; b.dataset.moreReplies = url; b.dataset.page = next;
b.innerHTML = ICON("chevron-down") + "Yana javoblar";
thread.insertBefore(b, form);
}
if (window.kvSocial) window.kvSocial();
});
}).catch(function (err) { sk.remove(); throw err; });
};

// Yozish formasi: izoh, javob yoki sharh. Natija (server chizgan HTML) ro'yxat boshiga yoki javoblar ostiga qo'shiladi.
document.addEventListener("submit", function (e) {
var f = e.target;
if (!f.hasAttribute || !f.hasAttribute("data-compose")) return;
e.preventDefault();
if (needLogin()) return;
var btn = f.querySelector("[type=submit]"), errEl = f.querySelector(".composer-err");
var rich = f.querySelector("[data-rich]");
if (rich && !rteSync(rich)) { kvToast("Avval matn yozing", "warning"); rich.querySelector(".rte-area").focus(); return; }
if (f.querySelector("input[name=score]") && !f.querySelector("input[name=score]:checked")) { kvToast("Bahoni tanlang", "warning"); return; }
var data = {};
new FormData(f).forEach(function (v, k) { data[k] = v; });
if (btn) btn.disabled = true;
if (errEl) errEl.textContent = "";
post(f.getAttribute("action"), data).then(function (html) {
var tpl = document.createElement("template"); tpl.innerHTML = html;
var item = tpl.content.firstElementChild;
var thread = f.closest(".cm-thread");
if (thread) {
// Javoblar soni darhol oshadi; javoblar hali yuklanmagan bo'lsa — yuklanadi (yangisi ham ichida keladi)
var rootCm = thread.closest(".cm"), show = rootCm && rootCm.querySelector(":scope > .cm-main > .cm-show");
f.remove();
if (show) {
var n = (+show.dataset.count || 0) + 1;
show.dataset.count = n; show.hidden = false;
var cnt = show.querySelector("span"); if (cnt) cnt.textContent = n;
}
if (show && !show.dataset.loaded) { show.dataset.loaded = "1"; thread.hidden = false; loadReplies(thread, show.dataset.replies, 1).then(function () { show.classList.add("is-open"); }); item = null; }
else thread.insertBefore(item, thread.querySelector(":scope > [data-more-replies]"));
}
else {
var list = f.parentNode.querySelector(".cm-list");
// Ro'yxat hali yo'q (birinchi baho/izoh yoki tab yuklanmagan) — yaratiladi
if (!list) {
list = document.createElement("div"); list.className = "cm-list";
var lz = f.parentNode.querySelector("[data-lazy]");
if (lz) { lz.dataset.lazyDone = "1"; lz.innerHTML = ""; lz.append(list); } else f.after(list);
}
var mine = item && item.dataset.rv && list.querySelector('[data-rv="' + item.dataset.rv + '"]');
if (mine) mine.replaceWith(item); else list.prepend(item);
var first = list.querySelector(".cm-first, .empty-card"); if (first) first.remove();
f.reset();
if (rich) { rich.querySelector(".rte-area").innerHTML = ""; rteSync(rich); }
}
if (item) { item.classList.add("is-fresh"); var d = item.querySelector("[data-del]"); if (d) d.hidden = false; }
if (window.kvForget) window.kvForget(location.pathname + location.search);
var act = f.getAttribute("action") || "";
kvToast(/\/review$/.test(act) ? "Bahoingiz saqlandi" : /reviews$/.test(act) ? "Sharhingiz saqlandi" : thread ? "Javobingiz qoʻshildi" : "Izohingiz qoʻshildi", "success");
}).catch(function (err) { if (err.message !== "login") kvToast(err.message, "error"); })
.finally(function () { if (btn) btn.disabled = false; });
});

// Bildirishnomalar: kompyuterda yuqori paneldagi oyna (toifa tablari bilan), telefonda alohida sahifa (`/notifications`)
var ntfPanel = function (pop, cat) {
var body = pop.querySelector(".ntf-pop-b");
if (body) body.classList.add("is-loading");
fetch((window.kvNtfPanel || "/notifications/panel") + (cat ? "?cat=" + encodeURIComponent(cat) : ""), { credentials: "same-origin" }).then(function (r) { return r.text(); }).then(function (html) {
pop.innerHTML = html;
}).catch(function () { if (body) body.classList.remove("is-loading"); });
};
document.addEventListener("click", function (e) {
var b = e.target.closest && e.target.closest("[data-ntf]");
var pop = document.querySelector(".ntf-pop");
var tab = pop && e.target.closest("[data-ntf-cat]");
if (tab && pop.contains(tab)) {
pop.querySelectorAll("[data-ntf-cat]").forEach(function (t) { t.setAttribute("aria-pressed", t === tab ? "true" : "false"); });
ntfPanel(pop, tab.dataset.ntfCat);
return;
}
if (pop && !e.target.closest(".ntf-pop") && !b) { pop.remove(); return; }
if (!b || !desktop.matches) return;
e.preventDefault();
if (pop) { pop.remove(); return; }
pop = document.createElement("div");
pop.className = "ntf-pop";
pop.innerHTML = '<div class="ntf-pop-h"><b>Bildirishnomalar</b></div><div class="ntf-pop-b"><div class="sk sk-reply"></div><div class="sk sk-reply"></div></div>';
b.parentNode.append(pop);
ntfPanel(pop, "");
});
// O'qilmagan bildirishnoma ochilganda — o'qildi (sahifa almashsa ham so'rov yetib boradi)
document.addEventListener("click", function (e) {
var n = e.target.closest && e.target.closest(".ntf.is-new[data-ntf-id]");
if (!n || !me) return;
n.classList.remove("is-new");
fetch("/notifications/read", { method: "POST", keepalive: true, credentials: "same-origin", headers: { "x-kawaii": "1", "content-type": "application/x-www-form-urlencoded" }, body: "ids=" + encodeURIComponent(n.dataset.ntfId) })
.then(function (r) { return r.json(); }).then(function (j) { if (j && j.unread != null) setBadge(j.unread); }).catch(function () {});
});

// Kattalar uchun anime ogohlantirishi qabul qilingan bo'lsa — ro'yxatlardagi xira posterlar ochiladi
if (/(?:^|;\s*)kawaii_ok=1(?:;|$)/.test(document.cookie)) root.classList.add("age-ok");
// Ogohlantirishdagi "Ortga qaytish": saytimizdan kelgan bo'lsa — oldingi sahifaga
document.addEventListener("click", function (e) {
var g = e.target.closest("[data-gate-back]");
if (g && document.referrer.indexOf(location.origin + "/") === 0 && history.length > 1) { e.preventDefault(); history.back(); }
});

// Saytdagi o'tishlar soni (`history.state.d`): SPA har o'tishda +1. "Ortga" — 0 dan katta bo'lsa yoki oldingi sahifa
// shu saytdan bo'lsa (to'liq yuklash) — brauzer tarixi bilan orqaga, aks holda bosh sahifaga.
var depth = function () { return (history.state && history.state.d) || 0; };
var sameRef = function () { try { return !!document.referrer && new URL(document.referrer).origin === location.origin; } catch (err) { return false; } };
document.addEventListener("click", function (e) {
var b = e.target.closest && e.target.closest("[data-back]");
if (!b || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey) return;
if (depth() > 0 || (sameRef() && history.length > 1)) { e.preventDefault(); e.stopPropagation(); history.back(); }
// aks holda — oddiy havola "/" (SPA o'tishi)
}, true);

// Menyu: o'ngdan chiqadigan panel (pastki "Menyu" / yuqoridagi menyu tugmasi)
var menuEl = document.getElementById("menu");
// Menyudagi hisob (KC, KS, LEVEL/XP, reyting) — Kawaii ID'dan, menyu ochilganda (1 daqiqa eslab qolinadi)
var statsAt = 0;
var loadStats = function () {
var box = menuEl && menuEl.querySelector("[data-me-stats]");
if (!box || Date.now() - statsAt < 60000) return;
statsAt = Date.now();
fetch("/play/stats", { credentials: "same-origin" }).then(function (r) { return r.ok ? r.json() : null; }).then(function (s) {
if (!s) { statsAt = 0; return; }
var n = function (v) { return Number(v || 0).toLocaleString("ru-RU").replace(/,/g, " "); };
var set = function (k, v) { var el = box.querySelector('[data-st="' + k + '"]'); if (el) el.textContent = v; };
set("level", s.level);
set("kc", n(s.kc));
set("ks", n(s.ks));
set("xp", s.xp_need ? n(s.xp) + " / " + n(s.xp_need) + " XP" : n(s.xp_total) + " XP");
set("xp-left", s.xp_need ? "Keyingi darajagacha " + n(Math.max(0, s.xp_need - s.xp)) + " XP" : "");
set("pos", s.pos ? "#" + n(s.pos) + " oʻrin" : "");
set("rank", s.rank || "Reyting");
// Tanlangan rang mavsumnikidan boshqa bo'lsa (masalan PATROL) — ostida mavsum rangi va keyingisigacha
var toNext = s.next_rank && s.next_xp ? s.next_rank + " gacha " + n(Math.max(0, s.next_xp - s.season_xp)) + " XP" : (s.season_xp ? n(s.season_xp) + " XP" : "");
set("rank-left", s.season_rank && s.season_rank !== s.rank ? "Mavsum: " + s.season_rank + (toNext ? " · " + toNext : "") : toNext);
var rbar = box.querySelector("[data-st-rbar]");
if (rbar) rbar.style.width = (s.next_xp ? Math.min(100, s.season_xp / s.next_xp * 100) : 100).toFixed(1) + "%";
var bar = box.querySelector("[data-st-bar]");
if (bar) bar.style.width = (s.xp_need ? Math.min(100, s.xp / s.xp_need * 100) : 0).toFixed(1) + "%";
var img = box.querySelector("[data-st-rank]");
if (img && s.rank_img) { img.src = s.rank_img; img.hidden = false; box.querySelector(".mn-rank").classList.add("has-img"); }
box.hidden = false;
}).catch(function () { statsAt = 0; });
};
var setMenu = function (on) {
if (!menuEl) return;
if (on && root.classList.contains("is-in")) loadStats();
root.classList.toggle("menu-open", on);
menuEl.setAttribute("aria-hidden", !on);
document.querySelectorAll("[data-menu-open]").forEach(function (b) { b.setAttribute("aria-expanded", on); });
if (on) setTimeout(function () { var c = menuEl.querySelector("[data-menu-close]"); if (c) c.focus(); }, 60);
};
document.addEventListener("click", function (e) {
if (e.target.closest("[data-menu-open]")) { e.preventDefault(); return setMenu(!root.classList.contains("menu-open")); }
if (e.target.closest("[data-menu-close]")) return setMenu(false);
// Menyudagi "Qidiruv": menyu yopiladi, telefonning yuqoridagi qidiruv qatori (kompyuterda — qidiruv oynasi) ochiladi
if (e.target.closest("[data-menu-search]")) { setMenu(false); var ms = document.querySelector(".msearch input"); if (ms && ms.offsetParent) ms.focus(); else { var qb = document.querySelector("[data-qs-open]"); if (qb) qb.click(); } return; }
// Menyudagi havola bosilsa — panel yopiladi (yangi sahifa silliq ochiladi)
if (menuEl && e.target.closest("#menu a")) setMenu(false);
});
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && root.classList.contains("menu-open")) setMenu(false); });
// Menyu guruhlari (`<details>`): ochilish/yopilish — balandlik silliq o'zgaradi, ichidagi qatorlar yumshoq paydo bo'ladi.
// JS'siz — oddiy `<details>`
document.addEventListener("click", function (e) {
var s = e.target.closest && e.target.closest(".mn-grp > summary");
if (!s || reduce || !s.animate) return;
e.preventDefault();
var d = s.parentNode;
var opening = !d.open || d.__closing;
var from = d.getBoundingClientRect().height;
if (d.__anim) d.__anim.cancel();
d.__closing = false;
d.style.overflow = "hidden";
d.style.height = "";
if (opening) d.open = true;
var frame = d.offsetHeight - d.clientHeight;
var to = opening ? d.getBoundingClientRect().height : s.getBoundingClientRect().height + frame;
d.__closing = !opening;
d.classList.toggle("is-shut", !opening);
var a = d.__anim = d.animate([{ height: from + "px" }, { height: to + "px" }], { duration: 340, easing: "cubic-bezier(.22, 1, .36, 1)" });
var inner = d.querySelector(".mn-in");
if (inner && opening) inner.animate([{ opacity: 0, transform: "translateY(-6px)" }, { opacity: 1, transform: "none" }], { duration: 300, easing: "ease-out" });
a.onfinish = function () {
if (d.__closing) d.open = false;
d.__closing = false; d.__anim = null; d.classList.remove("is-shut");
d.style.overflow = ""; d.style.height = "";
};
});
// Kompyuter: yuqori paneldagi ro'yxatlar ("Katalog", menyu). Tugma bosilganda ochadi/yopadi; tashqarida bosish,
// havola, Escape — yopadi. "Katalog" tugmasi havola (JS'siz katalogga olib boradi), JS bilan faqat ro'yxatni ochadi.
var drops = Array.prototype.slice.call(document.querySelectorAll("[data-drop]"));
var setDrop = function (d, on) {
if (!d || d.classList.contains("is-open") === on) return;
d.classList.toggle("is-open", on);
d.querySelector("[data-drop-btn]").setAttribute("aria-expanded", on);
if (on) drops.forEach(function (o) { if (o !== d) setDrop(o, false); });
};
var closeDrops = function () { drops.forEach(function (d) { setDrop(d, false); }); };
document.addEventListener("click", function (e) {
var btn = e.target.closest("[data-drop-btn]");
var d = btn && btn.closest("[data-drop]");
if (d) {
e.preventDefault();
return setDrop(d, !d.classList.contains("is-open"));
}
drops.forEach(function (o) { if (!o.contains(e.target) || e.target.closest("a")) setDrop(o, false); });
});
document.addEventListener("keydown", function (e) {
if (e.key !== "Escape") return;
drops.forEach(function (d) { if (d.classList.contains("is-open")) { setDrop(d, false); d.querySelector("[data-drop-btn]").focus(); } });
});
addEventListener("pageshow", closeDrops);
// Kompyuter: "Radio" tugmasi ustiga kelinganda — kichik pleyer (`radio.js` hali yuklanmagan bo'lsa — shu paytda)
var rdNav = document.querySelector("[data-rd-nav]");
if (rdNav) rdNav.addEventListener("mouseenter", function () {
if (window.KawaiiRadio || rdNav.__ld) return;
rdNav.__ld = true;
var js = document.createElement("script");
js.src = rdNav.dataset.js;
js.onload = function () { if (window.KawaiiRadio) window.KawaiiRadio.peek(); };
document.head.append(js);
});

// Telefon: pastdagi Kawaii belgisini bosib turish — tepaga servislar paneli chiqadi (oddiy bosish — bosh sahifa).
// Bosib turilgandan keyingi "click" havolaga o'tkazilmaydi
// svcShut — panel tashqarisiga bosib yopilgan payt: shu bosishdan keyingi "click" faqat yopadi (ostidagi havola ochilmaydi)
var svcHeld = 0, svcTimer = 0, svcShut = 0;
// Yopilganda panel darhol `hidden` bo'ladi (animatsiyaga bog'liq emas — bosh sahifada fon animatsiyasi bilan kadrlar
// kechiksa ham ochiq qolib ketmaydi); ochilishi — silliq
var setSvc = function (on) {
var pop = document.getElementById("svc-pop"), scrim = document.querySelector(".svc-scrim");
if (!pop || !scrim) return;
if (on) {
pop.hidden = scrim.hidden = false;
void pop.offsetWidth;
root.classList.add("svc-on");
} else {
root.classList.remove("svc-on");
pop.hidden = scrim.hidden = true;
}
};
document.addEventListener("pointerdown", function (e) {
var h = e.target.closest && e.target.closest("[data-svc-hold]");
// Ochiq bo'lsa — paneldan tashqaridagi har qanday bosish (sahifa, pastki panel) uni yopadi
if (root.classList.contains("svc-on") && !e.target.closest("#svc-pop")) {
setSvc(false); svcHeld = svcShut = Date.now();
if (!h) { var sc = e.target.closest("[data-svc-close]"); if (sc) e.preventDefault(); }
return;
}
if (!h || e.button > 0) return;
clearTimeout(svcTimer);
svcTimer = setTimeout(function () {
svcHeld = Date.now();
if (navigator.vibrate) try { navigator.vibrate(12); } catch (_) {}
setSvc(true);
}, 420);
});
["pointerup", "pointercancel", "pointerleave"].forEach(function (t) {
document.addEventListener(t, function () { clearTimeout(svcTimer); }, true);
});
document.addEventListener("scroll", function () { clearTimeout(svcTimer); if (root.classList.contains("svc-on")) setSvc(false); }, { passive: true });
document.addEventListener("contextmenu", function (e) { if (e.target.closest && e.target.closest("[data-svc-hold]")) e.preventDefault(); });
document.addEventListener("click", function (e) {
if (svcShut && Date.now() - svcShut < 800) { svcShut = 0; e.preventDefault(); e.stopImmediatePropagation(); return; }
if (e.target.closest("[data-svc-hold]") && Date.now() - svcHeld < 800) { e.preventDefault(); e.stopPropagation(); return; }
if (e.target.closest("[data-svc-close]") || e.target.closest("#svc-pop a")) setSvc(false);
}, true);
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && root.classList.contains("svc-on")) setSvc(false); });
addEventListener("pageshow", function () { setSvc(false); });
// Orqaga qaytilganda (bfcache) menyu ochiq qolmasin
addEventListener("pageshow", function () { setMenu(false); });

// Telefon qidiruv qatori (sahifalar orasida o'zgarmaydi): katalog sahifasida — shu sahifaning qidiruvi bilan bir
// (yozilgan zahoti natija), boshqa sahifalarda — katalogga o'tadi (SPA)
var msearch = document.querySelector(".msearch input");
var catalogQ = function () { return document.querySelector('[data-catalog] input[name="q"]'); };
if (msearch) {
msearch.form.addEventListener("submit", function (e) {
var ctq = catalogQ();
if (!ctq) return;
e.preventDefault(); ctq.value = msearch.value; ctq.form.requestSubmit(); msearch.blur();
});
msearch.addEventListener("input", function () {
var ctq = catalogQ();
if (!ctq) return;
ctq.value = msearch.value; ctq.dispatchEvent(new Event("input", { bubbles: true }));
});
}

// Tezkor qidiruv: kompyuterda yuqori paneldagi qidiruv tugmasi (yoki "/") oynani ochadi, telefonda yuqoridagi qidiruv
// qatoriga yozilganda natijalar uning ostida chiqadi. Yozish to'xtagach (250 ms) API'dan animelar va fandublar;
// Enter — katalog (SPA). Katalog sahifasida telefon qidiruv qatori katalogning o'zini filtrlaydi.
var qs = document.getElementById("qs");
var qsScrim = document.querySelector(".qs-scrim");
var qsRes = qs && qs.querySelector("[data-qs-res]");
var qsInput = qs && qs.querySelector("[data-qs-input]");
var qsT = 0, qsCtl = null, qsLast = null, qsTab = "anime";
var qsTabs = qs && qs.querySelector("[data-qs-tabs]");
// Tanlangan tab ostidagi chiziq (o'lchami va joyi tabga moslanadi, silliq suriladi)
var qsInk = function () {
if (!qsTabs) return;
var on = qsTabs.querySelector(".qs-tab.is-on");
if (!on) return;
qsTabs.style.setProperty("--ink-x", on.offsetLeft + "px");
qsTabs.style.setProperty("--ink-w", on.offsetWidth + "px");
};
var qsShow = function (on, mobile) {
if (!qs) return;
qs.hidden = !on; qsScrim.hidden = !on;
qs.classList.toggle("qs-m", !!mobile);
root.classList.toggle("qs-open", on);
document.querySelectorAll("[data-qs-open]").forEach(function (b) { b.setAttribute("aria-expanded", on); });
if (on) qsInk();
if (!on) {
clearTimeout(qsT); if (qsCtl) qsCtl.abort(); qsRes.innerHTML = ""; qsLast = null;
// Yashirin oyna ichida fokus qolmasin ("/" tugmasi va klaviatura yana ishlasin)
if (qs.contains(document.activeElement)) document.activeElement.blur();
}
};
var qsQuery = function (v) {
v = v.trim();
clearTimeout(qsT);
qsT = setTimeout(function () {
var key = qsTab + "\n" + (v.length < 2 ? "" : v);
if (key === qsLast) return;
qsLast = key;
if (qsCtl) qsCtl.abort();
qsCtl = "AbortController" in window ? new AbortController() : null;
qsRes.classList.add("busy");
fetch("/search/quick?t=" + qsTab + "&q=" + encodeURIComponent(v), { signal: qsCtl ? qsCtl.signal : undefined })
.then(function (r) { return r.text(); })
.then(function (html) {
// Natijalar o'zgarganda oyna balandligi silliq o'zgaradi
var h0 = qsRes.offsetHeight;
qsRes.innerHTML = html;
qsRes.classList.remove("busy");
if (typeof shimmer === "function") shimmer(qsRes);
var h1 = qsRes.offsetHeight;
if (!reduce && h0 !== h1 && qsRes.animate) {
qsRes.animate([{ height: h0 + "px" }, { height: h1 + "px" }], { duration: 260, easing: "cubic-bezier(.22, 1, .36, 1)" });
}
})
.catch(function () {});
}, v.length < 2 ? 0 : 250);
};
var qsFocusItem = function (dir) {
var items = Array.prototype.slice.call(qsRes.querySelectorAll(".qs-item, .qs-all"));
if (!items.length) return;
var i = items.indexOf(document.activeElement);
var n = i < 0 ? (dir > 0 ? 0 : items.length - 1) : i + dir;
if (n < 0) return (qs.classList.contains("qs-m") ? msearch : qsInput).focus();
items[Math.min(n, items.length - 1)].focus();
};
if (qs) {
document.addEventListener("click", function (e) {
if (e.target.closest("[data-qs-open]")) {
e.preventDefault();
qsShow(true, false);
qsInput.focus();
qsInput.select();
qsQuery(qsInput.value);
return;
}
var tab = e.target.closest("[data-qs-tab]");
if (tab) {
qsTabs.querySelectorAll(".qs-tab").forEach(function (b) { var on = b === tab; b.classList.toggle("is-on", on); b.setAttribute("aria-selected", on); });
qsTab = tab.getAttribute("data-qs-tab");
qsInk();
if (tab.scrollIntoView) tab.scrollIntoView({ block: "nearest", inline: "nearest", behavior: reduce ? "auto" : "smooth" });
qsQuery(qs.classList.contains("qs-m") ? msearch.value : qsInput.value);
if (!qs.classList.contains("qs-m")) qsInput.focus();
return;
}
if (e.target.closest("[data-qs-close]")) return qsShow(false);
// Natija tanlandi — oyna yopiladi (sahifa SPA bilan ochiladi)
if (e.target.closest("#qs a")) setTimeout(function () { qsShow(false); }, 0);
});
qsInput.addEventListener("input", function () { qsQuery(qsInput.value); });
qsInput.form.addEventListener("submit", function () { setTimeout(function () { qsShow(false); }, 0); });
qs.addEventListener("keydown", function (e) {
if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); qsFocusItem(e.key === "ArrowDown" ? 1 : -1); }
});
document.addEventListener("keydown", function (e) {
if (e.key === "Escape" && root.classList.contains("qs-open")) { qsShow(false); return; }
// "/" — qidiruv (yozish maydonida bo'lmasa)
if (e.key === "/" && !e.target.closest("input, textarea, select, [contenteditable]") && desktop.matches) { e.preventDefault(); qsShow(true, false); qsInput.focus(); qsInput.select(); qsQuery(qsInput.value); }
});
if (msearch) {
var mq = function () {
if (catalogQ()) return qsShow(false);
var v = msearch.value.trim();
if (!v) return qsShow(false);
qsShow(true, true);
qsQuery(v);
};
msearch.addEventListener("input", mq);
msearch.addEventListener("focus", function () { if (msearch.value.trim()) mq(); });
msearch.addEventListener("keydown", function (e) { if (e.key === "ArrowDown" && !qs.hidden) { e.preventDefault(); qsFocusItem(1); } });
msearch.form.addEventListener("submit", function () { setTimeout(function () { qsShow(false); msearch.blur(); }, 0); });
}
}

// Mavzu almashtirish
document.addEventListener("click", function (e) {
var b = e.target.closest("[data-theme-toggle]");
if (!b) return;
var dark = !root.classList.contains("dark");
root.classList.toggle("dark", dark);
try { localStorage.setItem("theme", dark ? "dark" : "light"); } catch (err) {}
var tc = document.querySelector('meta[name="theme-color"]');
if (tc) tc.setAttribute("content", dark ? "#000000" : "#ffffff");
});

// Fon animatsiyasini vaqtincha to'xtatish (aylantirish): `bgPause(ms)`. Fon butun sayt uchun bitta va SPA o'tishida
// to'xtamaydi — sahifadan sahifaga uzluksiz davom etadi.
var bgPausedUntil = 0;
var bgPause = function (ms) { bgPausedUntil = Math.max(bgPausedUntil, performance.now() + ms); };
// Fon: piksel bulutlar (kompyuterda ham, telefonda ham; sichqoncha/barmoq atrofida to'lqin). Canvas har katakka bitta
// piksel (kompyuterda ≈20 ming, telefonda ≈5 ming), GPU kattalashtiradi; 30 kadr/s (telefonda 20), tab yashirin bo'lsa
// to'xtaydi. Harakat kamaytirilgan bo'lsa — bitta qotgan kadr.
(function () {
var spot = document.querySelector(".spot");
if (!spot) return;
var phone = matchMedia("(max-width: 1023px), (pointer: coarse)").matches;
// Kuchsiz telefon (≤3 GB xotira, ≤4 yadro) yoki trafik tejash — fon bitta qotgan kadr (animatsiyasiz)
var nav = navigator, weak = phone && ((nav.deviceMemory || 8) <= 3 || (nav.hardwareConcurrency || 8) <= 4 || !!(nav.connection && nav.connection.saveData));
var still = reduce || weak;
var STEP = phone ? 50 : 33;
var CELL = 9;
var cv = document.createElement("canvas");
cv.className = "px-bg";
cv.style.setProperty("--cell", CELL + "px");
spot.append(cv);
var ctx = cv.getContext("2d", { alpha: true });
var W, H, img, buf;
var P = new Uint8Array(512), R = new Float32Array(256);
// Doimiy urug' (mulberry32): har sahifa yuklanishida bir xil bulutlar — soat bilan birga to'liq qayta yuklashda ham
// fon o'sha holatidan davom etadi
var seed = 0x6b617761;
var rnd = function () { seed = (seed + 0x6d2b79f5) | 0; var z = Math.imul(seed ^ (seed >>> 15), 1 | seed); z = (z + Math.imul(z ^ (z >>> 7), 61 | z)) ^ z; return ((z ^ (z >>> 14)) >>> 0) / 4294967296; };
for (var i = 0; i < 256; i++) { P[i] = i; R[i] = rnd(); }
for (i = 255; i > 0; i--) { var j = (rnd() * (i + 1)) | 0, t = P[i]; P[i] = P[j]; P[j] = t; }
for (i = 0; i < 256; i++) P[i + 256] = P[i];
var noise = function (x, y) {
var xi = Math.floor(x), yi = Math.floor(y), u = x - xi, v = y - yi;
xi &= 255; yi &= 255;
var a = R[P[P[xi] + yi]], b = R[P[P[xi + 1] + yi]], c = R[P[P[xi] + yi + 1]], d = R[P[P[xi + 1] + yi + 1]];
u = u * u * (3 - 2 * u); v = v * v * (3 - 2 * v);
return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
};
// 4×4 Bayer matritsasi — bulut chetlari "dither" bo'lib sochiladi
var BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5].map(function (n) { return (n + 0.5) / 16; });
var size = function () {
// Oyna hali chizilmagan (yashirin tab, o'lcham 0) bo'lsa ham kamida 1×1 — aks holda xato butun skriptni to'xtatadi
W = Math.max(1, Math.ceil(innerWidth / CELL)); H = Math.max(1, Math.ceil(innerHeight / CELL));
cv.width = W; cv.height = H;
cv.style.width = W * CELL + "px"; cv.style.height = H * CELL + "px";
img = ctx.createImageData(W, H); buf = new Uint32Array(img.data.buffer);
// Markazdagi kontent ostida sustroq, chetlarda to'liqroq — matn o'qilishiga xalaqit bermasin
colW = new Float32Array(W);
for (var x = 0; x < W; x++) { var e = Math.abs(x / (W - 1) - 0.5) * 2; colW[x] = phone ? 0.75 + 0.25 * e : 0.4 + 0.6 * e * e; }
};
var colW;
size();
var mx = -999, my = -999, sx = -999, sy = -999, power = 0, target = 0;
addEventListener("pointermove", function (e) { mx = e.clientX / CELL; my = e.clientY / CELL; target = 1; }, { passive: true });
document.addEventListener("mouseleave", function () { target = 0; });
// Barmoq ko'tarilganda to'lqin so'nadi
addEventListener("pointerup", function (e) { if (e.pointerType !== "mouse") target = 0; }, { passive: true });
addEventListener("pointercancel", function () { target = 0; }, { passive: true });
// `t` — fonning o'z soati: faqat chizilgan kadrlarda oldinga yuradi (qadam ≤ 50 ms). Asosiy oqim band bo'lsa yoki
// aylantirishda to'xtasa, bulutlar to'xtagan joyidan davom etadi — boshqa joyga sakramaydi.
var last = 0, t = 0, raf = 0;
try { t = +sessionStorage.getItem("bg-t") || 0; } catch (err) {}
addEventListener("pagehide", function () { try { sessionStorage.setItem("bg-t", t.toFixed(2)); } catch (err) {} });
var frame = function (now) {
raf = requestAnimationFrame(frame);
// Sahifa almashayotganda va aylantirishda kadr chizilmaydi — asosiy oqim va GPU kontentga band
if (now - last < STEP) return;
var dt = last ? Math.min(now - last, 50) : 0;
last = now;
// Aylantirishda kadr chizilmaydi (asosiy oqim va GPU kontentga band), soat ham to'xtaydi
if (now < bgPausedUntil) return;
// Menyu yoki servislar paneli ochiq — fon ko'rinmaydi; kadr chizilmaydi (menyu guruhlari silliq ochilsin)
if (root.classList.contains("menu-open") || root.classList.contains("svc-on")) { last = 0; return; }
t += dt / 1000;
var dark = root.classList.contains("dark");
// To'q binafsha (#32106e / #341170) — qorong'i fonda biroz yorqinroq, oq fonda och va shaffof
var cr = dark ? 150 : 122, cg = dark ? 28 : 18, cb = dark ? 74 : 56, amax = dark ? 115 : 42;
sx += (mx - sx) * 0.12; sy += (my - sy) * 0.12; power += (target - power) * 0.06;
var RAD = 15, R2 = RAD * RAD;
for (var y = 0; y < H; y++) {
var row = y * W, by = (y & 3) * 4, dy = y - sy, dy2 = dy * dy;
for (var x = 0; x < W; x++) {
var n = noise(x * 0.035 + t * 0.06, y * 0.05 - t * 0.04) * 0.62 + noise(x * 0.09 - t * 0.1, y * 0.09 + t * 0.07) * 0.38;
var v = (n - 0.56) * 3.2;
var dx = x - sx, d2 = dx * dx + dy2;
if (power > 0.01 && d2 < R2) {
var k = 1 - Math.sqrt(d2) / RAD;
// sichqoncha atrofida yumshoq to'lqin: halqa vaqt bilan tarqaladi
v += power * k * (0.3 + 0.2 * Math.sin(Math.sqrt(d2) * 0.9 - t * 6));
}
if (v > BAYER[by + (x & 3)]) {
var a = (amax * colW[x] * Math.min(1, 0.35 + v * 0.65)) | 0;
buf[row + x] = (a << 24) | (cb << 16) | (cg << 8) | cr;
} else buf[row + x] = 0;
}
}
ctx.putImageData(img, 0, 0);
if (still) stop();
};
var start = function () { if (!raf && !document.hidden) { raf = requestAnimationFrame(frame); cv.classList.add("on"); } };
addEventListener("scroll", function () { bgPause(180); }, { passive: true });
var stop = function () { cancelAnimationFrame(raf); raf = 0; last = 0; };
document.addEventListener("visibilitychange", function () { document.hidden ? stop() : start(); });
var rt = 0;
// Telefonda manzil satri yashirilib-ochilganda balandlik o'zgaradi — canvas faqat kattalashadi (qayta yaratilmaydi)
var lastW = innerWidth, lastH = innerHeight;
addEventListener("resize", function () { clearTimeout(rt); rt = setTimeout(function () {
if (innerWidth === lastW && innerHeight <= lastH) return;
lastW = innerWidth; lastH = Math.max(lastH, innerHeight); size(); if (reduce) { stop(); start(); }
}, 150); }, { passive: true });
start();
})();

// Rasm yuklanguncha uning joyida shimmer (rasm kelgach yumshoq paydo bo'ladi). Faqat rasm qutilari; ekrandan
// tashqaridagi "lazy" rasmlar ko'ringanda yuklana boshlaydi — shimmer o'shanda ko'rinadi.
var IMG_BOX = ".an-poster a, .an-banner, .gal-p, .gal-w, .rel-poster, .av, .pb-thumb, .trend-poster, .rv-poster, .nw-img, .rc-poster, .feat-media, .clip-th, .ct-poster, .ar-nom-img, .ar-side-img, .ar-res-img, .fm-anime-img, .nw-lead-img, .nw-row-img, .nw-also-img, .nwa-img, .nwa-nav-img, .nw-card-img, .chr-pic";
// Hamma rasmlar: yuklanguncha yashirin, kelgach konteyner ichida yumshoq (opacity) paydo bo'ladi; rasm qutilarida
// kutish paytida shimmer. Xato bo'lsa rasm yashirin qoladi (singan rasm belgisi o'rniga konteyner foni).
// Tezlik: rasm avval fonda decode qilinadi (asosiy oqim to'xtamaydi), ko'p rasm bir vaqtda kelsa — hammasi bitta kadrda
// ochiladi (katalogda 20 ta rasm ketma-ket alohida chizilib qotmasin). Quti pozitsiyasi klass bo'yicha bir marta o'qiladi.
var revealQ = [], revealRaf = 0, posOf = {};
var flushReveal = function () { revealRaf = 0; var q = revealQ; revealQ = []; for (var i = 0; i < q.length; i++) q[i](); };
var queueReveal = function (f) { revealQ.push(f); if (!revealRaf) revealRaf = requestAnimationFrame(flushReveal); };
var shimmer = function (scope) {
scope.querySelectorAll("img").forEach(function (im) {
if ((im.complete && im.naturalWidth) || im.classList.contains("lb-img") || im.closest(".lb")) return;
im.classList.add("img-wait");
im.decoding = "async";
var box = im.parentElement;
var boxed = !!box && box.matches(IMG_BOX);
if (boxed) {
box.classList.add("ldg");
var k = box.tagName + "." + (box.classList[0] || "");
if (posOf[k] === undefined) posOf[k] = getComputedStyle(box).position === "static";
if (posOf[k]) box.classList.add("ldg-rel");
}
var show = function () { if (boxed) box.classList.remove("ldg"); im.classList.remove("img-wait"); };
var done = function (e) {
im.removeEventListener("load", done); im.removeEventListener("error", done);
if (e.type !== "load") { if (boxed) queueReveal(function () { box.classList.remove("ldg"); }); return; }
(im.decode ? im.decode().catch(function () {}) : Promise.resolve()).then(function () { queueReveal(show); });
};
im.addEventListener("load", done);
im.addEventListener("error", done);
});
};
shimmer(document);
window.kvShimmer = shimmer;
// Bo'lak yuklanayotganda ro'yxat oxirida shu ro'yxat elementlari o'lchamidagi shimmer qatorlar
var skeleton = function (list, n) {
var last = list.lastElementChild, out = [];
var h = last ? last.offsetHeight : 64;
for (var i = 0; i < n; i++) {
var sk = document.createElement(last ? last.tagName : "div");
sk.className = "sk"; sk.setAttribute("aria-hidden", "true"); sk.style.height = h + "px";
list.append(sk); out.push(sk);
}
return function () { out.forEach(function (x) { x.remove(); }); };
};

// ── Rasm ko'rish oynasi (umumiy komponent) ─────────────────────────────────
// Ishlatish: <a href="katta-rasm" data-lb="guruh" data-lb-caption="izoh"><img src="kichik"></a>. Bir guruhdagi rasmlar
// orasida ← → (tugma, klaviatura, barmoq bilan surish), Esc / fon — yopish, pastda kichik rasmlar qatori.
var Lightbox = (function () {
var el, img, cap, count, thumbs, items = [], at = 0, lastFocus = null;
var build = function () {
el = document.createElement("div");
el.className = "lb"; el.setAttribute("role", "dialog"); el.setAttribute("aria-modal", "true"); el.setAttribute("aria-label", "Rasm");
el.innerHTML = '<div class="lb-bar"><span class="lb-count"></span><span class="lb-cap"></span><a class="lb-btn lb-open" target="_blank" rel="noopener" aria-label="Asl faylni ochish" title="Asl faylni ochish"><svg class="i i-5"><use href="#i-external"/></svg></a><button class="lb-btn lb-close" type="button" aria-label="Yopish" title="Yopish (Esc)"><svg class="i i-6" style="transform:rotate(45deg)"><use href="#i-plus"/></svg></button></div>' +
'<div class="lb-stage"><button class="lb-btn lb-prev" type="button" aria-label="Oldingi"><svg class="i i-6"><use href="#i-chevron-left"/></svg></button><img class="lb-img" alt=""><button class="lb-btn lb-next" type="button" aria-label="Keyingi"><svg class="i i-6"><use href="#i-chevron-right"/></svg></button></div><div class="lb-thumbs"></div>';
document.body.append(el);
img = el.querySelector(".lb-img"); cap = el.querySelector(".lb-cap"); count = el.querySelector(".lb-count"); thumbs = el.querySelector(".lb-thumbs");
el.querySelector(".lb-close").addEventListener("click", close);
el.querySelector(".lb-prev").addEventListener("click", function () { show(at - 1); });
el.querySelector(".lb-next").addEventListener("click", function () { show(at + 1); });
el.querySelector(".lb-stage").addEventListener("click", function (e) { if (e.target === e.currentTarget) close(); });
img.addEventListener("load", function () { img.classList.remove("loading"); });
var sx = null;
el.addEventListener("touchstart", function (e) { sx = e.touches[0].clientX; }, { passive: true });
el.addEventListener("touchend", function (e) { if (sx === null) return; var dx = e.changedTouches[0].clientX - sx; if (Math.abs(dx) > 50) show(at + (dx < 0 ? 1 : -1)); sx = null; });
};
var key = function (e) {
if (e.key === "Escape") close();
else if (e.key === "ArrowRight") show(at + 1);
else if (e.key === "ArrowLeft") show(at - 1);
};
var show = function (i) {
at = (i + items.length) % items.length;
var a = items[at];
img.classList.add("loading");
img.src = a.href;
cap.textContent = a.dataset.lbCaption || "";
count.textContent = (at + 1) + " / " + items.length;
el.querySelector(".lb-open").href = a.href;
thumbs.querySelectorAll("button").forEach(function (b, j) { b.classList.toggle("on", j === at); });
var cur = thumbs.children[at]; if (cur) cur.scrollIntoView({ block: "nearest", inline: "center" });
[at + 1, at - 1].forEach(function (j) { var n = items[(j + items.length) % items.length]; if (n) new Image().src = n.href; });
};
var open = function (group, start) {
if (!el) build();
items = Array.prototype.slice.call(document.querySelectorAll('[data-lb="' + group + '"]'));
at = Math.max(0, items.indexOf(start));
thumbs.innerHTML = "";
items.forEach(function (a, j) {
var b = document.createElement("button"); b.type = "button"; b.setAttribute("aria-label", "Rasm " + (j + 1));
if (a.classList.contains("adult-img")) b.className = "adult";
var t = a.querySelector("img"); if (t) { var ti = document.createElement("img"); ti.src = t.currentSrc || t.src; ti.alt = ""; ti.loading = "lazy"; b.append(ti); }
b.addEventListener("click", function () { show(j); });
thumbs.append(b);
});
thumbs.hidden = items.length < 2;
el.querySelector(".lb-prev").hidden = el.querySelector(".lb-next").hidden = items.length < 2;
lastFocus = document.activeElement;
document.body.classList.add("lb-open");
el.hidden = false;
requestAnimationFrame(function () { el.classList.add("on"); });
show(at);
document.addEventListener("keydown", key);
el.querySelector(".lb-close").focus();
};
var close = function () {
el.classList.remove("on");
document.body.classList.remove("lb-open");
document.removeEventListener("keydown", key);
setTimeout(function () { el.hidden = true; img.removeAttribute("src"); }, 250);
if (lastFocus) lastFocus.focus();
};
document.addEventListener("click", function (e) {
var a = e.target.closest("a[data-lb]");
if (!a || e.ctrlKey || e.metaKey || e.shiftKey) return;
e.preventDefault();
open(a.dataset.lb, a);
});
return { open: open, close: close };
})();
window.KawaiiLightbox = Lightbox;

// ── Ro'yxat tanlash (umumiy komponent) ─────────────────────────────────────
// Oddiy <select> o'rniga sayt dizaynidagi ro'yxat; <select> formada yashirin qoladi (qiymat o'sha yerda). Klaviatura:
// ↑ ↓ Enter Esc, raqam/harf yozilsa — shu bilan boshlanuvchi bandga o'tadi (yil tanlashda qulay). Bo'sh qiymatli
// birinchi band (masalan "Yil") — faqat tugmadagi taklif matni.
var Dropdown = function (sel, prefix) {
var box = document.createElement("div");
box.className = "dd";
var btn = document.createElement("button");
btn.type = "button"; btn.className = "dd-btn"; btn.setAttribute("aria-haspopup", "listbox"); btn.setAttribute("aria-expanded", "false");
var lbl = sel.getAttribute("aria-label") || sel.dataset.dd || "";
if (lbl) btn.setAttribute("aria-label", lbl);
btn.innerHTML = '<span class="dd-l">' + (prefix ? '<span class="dd-k"></span>' : "") + '<span class="dd-v"></span></span><svg class="i i-4" aria-hidden="true"><use href="#i-chevron-down"/></svg>';
if (prefix) btn.querySelector(".dd-k").textContent = prefix;
var list = document.createElement("div");
list.className = "dd-list"; list.setAttribute("role", "listbox"); list.tabIndex = -1;
var map = [];
Array.prototype.forEach.call(sel.options, function (o, i) {
if (o.value === "" && i === 0 && sel.required) return;
var it = document.createElement("button");
it.type = "button"; it.className = "dd-opt"; it.setAttribute("role", "option"); it.tabIndex = -1; it.dataset.i = i;
it.innerHTML = '<span class="dd-tick"><svg class="i i-4" aria-hidden="true"><use href="#i-check"/></svg></span><span></span>';
it.lastChild.textContent = o.text;
list.append(it); map.push(it);
});
box.append(btn, list);
sel.classList.add("dd-native"); sel.tabIndex = -1;
sel.after(box);
var act = -1, typed = "", typedAt = 0;
var sync = function () {
var o = sel.options[sel.selectedIndex];
var empty = !o || o.value === "";
btn.querySelector(".dd-v").textContent = o ? o.text : "";
btn.classList.toggle("is-empty", empty && sel.required);
map.forEach(function (it) { it.setAttribute("aria-selected", Number(it.dataset.i) === sel.selectedIndex && !(empty && sel.required)); });
};
var setAct = function (k) {
map.forEach(function (it, j) { it.classList.toggle("is-act", j === k); });
act = k;
if (map[k]) { map[k].focus({ preventScroll: true }); map[k].scrollIntoView({ block: "nearest" }); }
};
var open = function (on) {
box.classList.toggle("open", on); btn.setAttribute("aria-expanded", on);
if (on) {
box.classList.remove("invalid");
var k = map.findIndex(function (it) { return Number(it.dataset.i) === sel.selectedIndex; });
setAct(k < 0 ? 0 : k);
if (k >= 0) map[k].scrollIntoView({ block: "center" });
} else if (box.contains(document.activeElement)) btn.focus();
};
var choose = function (k) {
var i = Number(map[k].dataset.i);
if (sel.selectedIndex !== i) { sel.selectedIndex = i; sync(); sel.dispatchEvent(new Event("change", { bubbles: true })); }
open(false);
};
btn.addEventListener("click", function () { open(!box.classList.contains("open")); });
list.addEventListener("click", function (e) { var o = e.target.closest(".dd-opt"); if (o) choose(map.indexOf(o)); });
box.addEventListener("keydown", function (e) {
var isOpen = box.classList.contains("open");
if (e.key === "Escape" && isOpen) { e.preventDefault(); e.stopPropagation(); open(false); }
else if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); if (!isOpen) return open(true); setAct((act + (e.key === "ArrowDown" ? 1 : -1) + map.length) % map.length); }
else if ((e.key === "Enter" || e.key === " ") && isOpen && act >= 0 && e.target.closest(".dd-list")) { e.preventDefault(); choose(act); }
else if (e.key === "Tab" && isOpen) open(false);
else if (e.key.length === 1 && /\S/.test(e.key)) {
var now = Date.now();
typed = (now - typedAt < 800 ? typed : "") + e.key.toLowerCase(); typedAt = now;
var k = map.findIndex(function (it) { return it.textContent.trim().toLowerCase().indexOf(typed) === 0; });
if (k >= 0) { if (!isOpen) open(true); setAct(k); }
}
});
document.addEventListener("click", function (e) { if (!box.contains(e.target) && box.classList.contains("open")) open(false); });
sel.addEventListener("change", sync);
sync();
return { sync: sync, box: box, open: open };
};

// ── Sahifaga xos skriptlar (har SPA almashishda qayta ishga tushadi) ──────────────
// Forum va Arena: tablar (panel joyida almashadi, belgi suriladi, manzil yangilanadi), bo'limlar va tartib (ro'yxat
// sahifa qayta yuklanmasdan filtrlanadi), hisoblagich, nominatsiya tanlovi (keyingi nominatsiya o'zi ochiladi) va turnir
// juftliklari, mavzu sahifasidagi amallar. `initPage` dan chaqiriladi — tinglovchilar sahifa bilan tozalanadi.
function initForum() {
// Harakat faqat kompyuterda (sichqoncha) va "harakatni kamaytirish" o'chiq bo'lsa; Web Animations — kadrlar silliq,
// tez-tez bosilganda oldingisi bekor qilinadi
var motion = !reduce && matchMedia("(hover: hover) and (min-width: 1024px)").matches;
var EASE = "cubic-bezier(.22, 1, .36, 1)";
// Panel ichidagi elementlar ketma-ket kirib keladi (ko'rinadigan dastlabki 18 tasi)
var cascade = function (root) {
if (!motion || !root) return;
var els = Array.prototype.slice.call(root.querySelectorAll(".fm-row, .ar-nom, .ar-duel, .ar-ev, .ar-res li"))
.filter(function (el) { return !el.hidden && el.offsetParent; }).slice(0, 18);
els.forEach(function (el, i) {
el.getAnimations().forEach(function (x) { x.cancel(); });
el.animate([{ opacity: 0, transform: "translate3d(0, 10px, 0)" }, { opacity: 1, transform: "none" }], { duration: 420, delay: 30 + i * 26, easing: EASE, fill: "backwards" });
});
};
var placeInd = function (tabs) {
var ind = tabs.querySelector(":scope > .tabs-ind"), on = tabs.querySelector(':scope > [aria-selected="true"]');
if (!ind || !on || !tabs.offsetParent) return;
ind.style.transform = "translateX(" + on.offsetLeft + "px) scaleX(" + on.offsetWidth / 100 + ")";
if (tabs.scrollWidth > tabs.clientWidth) tabs.scrollTo({ left: on.offsetLeft - 24, behavior: reduce ? "auto" : "smooth" });
};
var allTabs = Array.prototype.slice.call(document.querySelectorAll("[data-tabs]"));
// Almashish: eskisi tez so'nadi, yangisi kirib keladi; o'tish paytida balandlik ushlab turiladi (sahifa sakramaydi)
var select = function (tabs, tab, push) {
var list = Array.prototype.slice.call(tabs.querySelectorAll(':scope > [role="tab"]'));
var fromTab = list.find(function (t) { return t.getAttribute("aria-selected") === "true"; });
if (fromTab === tab) return;
var dir = list.indexOf(tab) > list.indexOf(fromTab) ? 1 : -1;
var from = fromTab && document.getElementById(fromTab.getAttribute("aria-controls"));
var to = document.getElementById(tab.getAttribute("aria-controls"));
list.forEach(function (t) { t.setAttribute("aria-selected", t === tab ? "true" : "false"); });
placeInd(tabs);
if (push && tab.getAttribute("data-url")) history.replaceState(history.state, "", tab.getAttribute("data-url"));
var seq = tabs.kvSeq = (tabs.kvSeq || 0) + 1;
var show = function (h) {
if (seq !== tabs.kvSeq) return;
list.forEach(function (t) { var p = document.getElementById(t.getAttribute("aria-controls")); if (p) { p.hidden = t !== tab; p.getAnimations().forEach(function (x) { x.cancel(); }); } });
if (!to) return;
to.querySelectorAll("[data-tabs]").forEach(placeInd);
if (!motion) return;
if (h) { to.style.minHeight = h + "px"; setTimeout(function () { to.style.minHeight = ""; }, 520); }
to.animate([{ opacity: 0, transform: "translate3d(" + dir * 14 + "px, 0, 0)" }, { opacity: 1, transform: "none" }], { duration: 380, easing: EASE });
cascade(to);
};
if (!motion || !from || from.hidden) return show(0);
var h = from.offsetHeight;
from.getAnimations().forEach(function (x) { x.cancel(); });
from.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translate3d(" + -dir * 10 + "px, 0, 0)" }], { duration: 150, easing: "cubic-bezier(.4, 0, 1, 1)", fill: "forwards" })
.finished.then(function () { show(h); }, function () {});
};
allTabs.forEach(function (tabs) {
tabs.addEventListener("click", function (e) {
var t = e.target.closest('[role="tab"]');
if (!t || t.parentNode !== tabs || e.metaKey || e.ctrlKey || e.shiftKey) return;
e.preventDefault();
select(tabs, t, true);
});
tabs.addEventListener("keydown", function (e) {
if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
var list = Array.prototype.slice.call(tabs.querySelectorAll(':scope > [role="tab"]'));
var i = list.indexOf(document.activeElement);
if (i < 0) return;
var n = list[(i + (e.key === "ArrowRight" ? 1 : list.length - 1)) % list.length];
n.focus();
select(tabs, n, true);
});
placeInd(tabs);
requestAnimationFrame(function () { tabs.classList.add("is-ready"); });
});
window.addEventListener("resize", function () { allTabs.forEach(placeInd); });
cascade(document.querySelector(".fm-panel:not([hidden])"));

// Kursor ortidan yumshoq yorug'lik (qatorlar, juftliklar) — koordinata o'sha elementning o'zida
if (motion) document.addEventListener("pointermove", function (e) {
var el = e.target.closest && e.target.closest(".fm-row, .ar-ev, .ar-duel, .ar-res li");
if (!el) return;
var r = el.getBoundingClientRect();
el.style.setProperty("--mx", (e.clientX - r.left) + "px");
el.style.setProperty("--my", (e.clientY - r.top) + "px");
}, { passive: true });

// Mavzular: bo'lim va tartib — ro'yxat joyida. Kompyuterda bo'limlar ro'yxatida sichqoncha ortidan suriladigan fon
var feed = document.querySelector("[data-topics]");
var boards = document.querySelector("[data-boards]");
if (feed && boards) {
var rows = Array.prototype.slice.call(feed.children);
var empty = document.querySelector("[data-empty]");
var nameEl = document.querySelector("[data-board-name]"), descEl = document.querySelector("[data-board-desc]");
var hl = boards.querySelector(".fm-nav-hl");
var activeLink = function () { return boards.querySelector("a.is-on"); };
var moveHl = function (a) {
if (!hl || !a || getComputedStyle(hl).display === "none") return;
hl.style.transform = "translateY(" + a.offsetTop + "px)";
hl.style.height = a.offsetHeight + "px";
};
moveHl(activeLink());
requestAnimationFrame(function () { boards.classList.add("is-ready"); });
boards.addEventListener("pointerover", function (e) { var a = e.target.closest("a"); if (a) moveHl(a); });
boards.addEventListener("pointerleave", function () { moveHl(activeLink()); });
var state = { board: activeLink() ? activeLink().getAttribute("data-board") || "" : "", sort: "active" };
var apply = function () {
var key = state.sort === "new" ? "data-new" : "data-last";
rows.sort(function (a, b) {
return (b.getAttribute("data-pin") - a.getAttribute("data-pin")) || (b.getAttribute(key) - a.getAttribute(key));
});
var n = 0;
rows.forEach(function (r) {
var show = (!state.board || r.getAttribute("data-board") === state.board) && (state.sort !== "unanswered" || r.getAttribute("data-replies") === "0");
r.hidden = !show;
feed.appendChild(r);
if (show) n++;
});
if (empty) empty.hidden = n > 0;
cascade(feed.parentNode);
};
boards.addEventListener("click", function (e) {
var a = e.target.closest("a[data-board]");
if (!a || e.metaKey || e.ctrlKey || e.shiftKey) return;
e.preventDefault();
boards.querySelectorAll("a[data-board]").forEach(function (x) { x.classList.toggle("is-on", x === a); });
moveHl(a);
state.board = a.getAttribute("data-board");
if (nameEl) nameEl.textContent = a.getAttribute("data-name");
if (descEl) descEl.textContent = a.getAttribute("data-desc");
history.replaceState(history.state, "", a.getAttribute("href"));
if (a.scrollIntoView && boards.scrollWidth > boards.clientWidth) boards.scrollTo({ left: a.offsetLeft - 16, behavior: reduce ? "auto" : "smooth" });
apply();
});
document.querySelectorAll("[data-sort-by]").forEach(function (b) {
b.addEventListener("click", function () {
document.querySelectorAll("[data-sort-by]").forEach(function (x) { x.classList.toggle("is-on", x === b); x.setAttribute("aria-pressed", x === b); });
state.sort = b.getAttribute("data-sort-by");
apply();
});
});
}

document.querySelectorAll("[data-countdown]").forEach(function (box) {
var end = Date.parse(box.getAttribute("data-countdown"));
var parts = box.querySelectorAll(".ar-cd");
var render = function () {
var s = Math.max(0, Math.floor((end - Date.now()) / 1000));
[Math.floor(s / 86400), Math.floor(s / 3600) % 24, Math.floor(s / 60) % 60, s % 60].forEach(function (n, i) {
var str = (n < 10 ? "0" : "") + n, dg = parts[i].querySelectorAll(".ar-dg");
if (dg.length !== str.length) return;
str.split("").forEach(function (c, k) {
var it = dg[k].firstChild;
if (it.textContent === c) return;
it.textContent = c;
if (reduce) return;
dg[k].classList.remove("is-roll");
void dg[k].offsetWidth;
dg[k].classList.add("is-roll");
});
});
};
render();
setInterval(render, 1000);
});

// Arena: ovozlar serverda (`/forum/arena/vote`; kirish va akkaunt yoshi — serverda). Sahifa ochilganda o'z ovozlari
// `/forum/arena/state` dan belgilanadi.
var arena = document.querySelector("[data-arena]");
var duelShow = function (d, choice, counts, anim) {
var sides = d.querySelectorAll("button.ar-side");
if (counts) {
var a = counts[sides[0] && sides[0].getAttribute("data-choice")] || 0, b = counts[sides[1] && sides[1].getAttribute("data-choice")] || 0;
var pa = a + b > 0 ? a / (a + b) * 100 : 50;
d.style.setProperty("--pa", pa.toFixed(1));
if (sides[0]) sides[0].querySelector("[data-pc]").setAttribute("data-pc", Math.round(pa));
if (sides[1]) sides[1].querySelector("[data-pc]").setAttribute("data-pc", Math.round(100 - pa));
}
d.classList.add("is-voted");
sides.forEach(function (b) { var on = b.getAttribute("data-choice") === choice; b.classList.toggle("is-picked", on); b.setAttribute("aria-pressed", on); });
d.querySelectorAll("[data-pc]").forEach(function (el) {
var to = +el.getAttribute("data-pc");
if (!anim || reduce) { el.textContent = to + "%"; return; }
var t0 = performance.now();
var step = function (t) { var k = Math.min(1, (t - t0) / 800); el.textContent = Math.round(to * (1 - Math.pow(1 - k, 3))) + "%"; if (k < 1) requestAnimationFrame(step); };
requestAnimationFrame(step);
});
};
var ballotUpd = function (ballot) {
var tabs = ballot.querySelector("[data-tabs]"), n = 0;
if (!tabs) return;
tabs.querySelectorAll('[role="tab"]').forEach(function (t) {
var done = !!document.querySelector("#" + t.getAttribute("aria-controls") + " input:checked");
t.classList.toggle("is-done", done);
if (done) n++;
});
var bN = ballot.querySelector("[data-ballot-n]");
if (bN) bN.textContent = n;
var bBar = ballot.querySelector("[data-ballot-bar]"), all = tabs.querySelectorAll('[role="tab"]').length;
if (bBar) bBar.style.transform = "scaleX(" + (all ? n / all : 0) + ")";
};
if (arena) {
fetch("/forum/arena/state", { credentials: "same-origin" }).then(function (r) { return r.ok ? r.json() : { votes: [] }; }).then(function (s) {
(s.votes || []).forEach(function (v) {
var f = arena.querySelector('[data-ballot][data-contest="' + v[0] + '"]');
if (f) { var i = f.querySelector('input[name="' + v[1] + '"][value="' + v[2] + '"]'); if (i) i.checked = true; ballotUpd(f); }
var d = arena.querySelector('[data-duel][data-contest="' + v[0] + '"][data-slot="' + v[1] + '"]');
if (d) duelShow(d, v[2], null, false);
});
}).catch(function () {});
}
document.querySelectorAll("[data-ballot]").forEach(function (ballot) {
var tabs = ballot.querySelector("[data-tabs]");
var prev = {};
ballot.addEventListener("pointerdown", function (e) {
var l = e.target.closest("label.ar-nom");
if (l) { var i = l.querySelector("input"); var cur = ballot.querySelector('input[name="' + i.name + '"]:checked'); prev[i.name] = cur ? cur.value : null; }
});
ballot.addEventListener("change", function (e) {
var inp = e.target;
if (!me) { inp.checked = false; ballotUpd(ballot); needLogin(); return; }
ballotUpd(ballot);
post("/forum/arena/vote", { contest: ballot.getAttribute("data-contest"), slot: inp.name, choice: inp.value }).then(function () {
kvToast("Ovozingiz saqlandi", "success");
// Keyingi tanlanmagan nominatsiya o'zi ochiladi
var list = Array.prototype.slice.call(tabs.querySelectorAll('[role="tab"]'));
var cur = list.findIndex(function (t) { return t.getAttribute("aria-selected") === "true"; });
var next = list.slice(cur + 1).concat(list.slice(0, cur)).find(function (t) { return !t.classList.contains("is-done"); });
if (next) setTimeout(function () { select(tabs, next, false); }, 650);
}, function (err) {
inp.checked = false;
var p = prev[inp.name] && ballot.querySelector('input[name="' + inp.name + '"][value="' + prev[inp.name] + '"]');
if (p) p.checked = true;
ballotUpd(ballot);
if (err.message !== "login") kvToast(err.message, "error");
});
});
ballot.addEventListener("submit", function (e) { e.preventDefault(); });
ballotUpd(ballot);
});
document.querySelectorAll("[data-duel]").forEach(function (d) {
d.addEventListener("click", function (e) {
var b = e.target.closest("button.ar-side");
if (!b || needLogin() || d.getAttribute("aria-busy")) return;
d.setAttribute("aria-busy", "true");
var choice = b.getAttribute("data-choice");
post("/forum/arena/vote", { contest: d.getAttribute("data-contest"), slot: d.getAttribute("data-slot"), choice: choice }).then(function (r) {
duelShow(d, choice, r.counts || {}, true);
d.removeAttribute("aria-busy");
}, function (err) { d.removeAttribute("aria-busy"); if (err.message !== "login") kvToast(err.message, "error"); });
});
});

// Mavzu sahifasi: shaxsiy holat (`/forum/{id}/state`), layk, javob, iqtibos, tahrirlash, o'chirish, shikoyat,
// eng yaxshi javob, so'rovnoma, kuzatish, moderator amallari. Yozish — `post()` (kirmagan bo'lsa Kawaii ID'ga).
var thead = document.querySelector("[data-ftopic]");
var REASONS = [["insult", "Haqorat"], ["spoiler", "Yashirilmagan spoyler"], ["spam", "Reklama yoki spam"], ["offtopic", "Mavzuga aloqasiz"], ["other", "Boshqa qoidabuzarlik"]];
var likeState = function (b, on) {
b.setAttribute("aria-pressed", on ? "true" : "false");
b.classList.toggle("is-on", on);
var u = b.querySelector("use"); if (u) u.setAttribute("href", on ? "#i-like-fill" : "#i-like");
};
var pollShow = function (counts, mine) {
var box = document.querySelector("[data-fpoll]");
if (!box) return;
var total = 0, top = 0;
counts.forEach(function (c) { total += c[1]; top = Math.max(top, c[1]); });
counts.forEach(function (c) {
var b = box.querySelector('[data-fvote="' + c[0] + '"]');
if (!b) return;
var pc = total ? c[1] / total * 100 : 0, li = b.parentNode;
li.style.setProperty("--w", pc.toFixed(1) + "%");
li.classList.toggle("is-lead", c[1] === top && top > 0);
b.querySelector(".mono").textContent = Math.round(pc) + "%";
});
var t = box.querySelector("[data-poll-total]"); if (t) t.textContent = total;
if (mine != null) box.querySelectorAll("[data-fvote]").forEach(function (b) { var on = b.getAttribute("data-fvote") === String(mine); b.setAttribute("aria-pressed", on); b.parentNode.classList.toggle("is-mine", on); });
};
var ownerUi = function (s) {
if (!s || !s.me) return;
var topicOwner = thead && thead.getAttribute("data-owner") === s.me.id;
document.querySelectorAll(".fm-post[data-owner]").forEach(function (p) {
var mine = p.getAttribute("data-owner") === s.me.id;
var x = p.querySelector("[data-fedit]"); if (x) x.hidden = !mine;
x = p.querySelector("[data-fdel]"); if (x) x.hidden = !(mine || s.me.adm);
x = p.querySelector("[data-fsolve]"); if (x) x.hidden = !(topicOwner || s.me.adm);
x = p.querySelector("[data-freport]"); if (x) x.hidden = mine;
});
var mod = document.querySelector("[data-fmod-box]"); if (mod) mod.hidden = !s.me.adm;
};
var fstate = null;
if (thead) {
fetch("/forum/" + thead.getAttribute("data-ftopic") + "/state", { credentials: "same-origin" }).then(function (r) { return r.ok ? r.json() : {}; }).then(function (s) {
fstate = s;
(s.liked || []).forEach(function (id) { var b = document.querySelector('[data-flike="' + id + '"]'); if (b) likeState(b, true); });
var f = document.querySelector("[data-ffollow]"); if (f) { f.setAttribute("aria-pressed", s.follow ? "true" : "false"); f.classList.toggle("is-on", !!s.follow); }
if (s.vote) document.querySelectorAll("[data-fvote]").forEach(function (b) { var on = b.getAttribute("data-fvote") === String(s.vote); b.setAttribute("aria-pressed", on); b.parentNode.classList.toggle("is-mine", on); });
ownerUi(s);
}).catch(function () {});
}
var replyTo = function (id, name) {
var f = document.querySelector("[data-fcompose]");
if (!f) return null;
f.querySelector("[name=reply_to]").value = id || "";
var chip = f.querySelector("[data-replying]");
chip.hidden = !id;
if (id) chip.querySelector("[data-replying-name]").textContent = name;
return f;
};
document.addEventListener("click", function (e) {
var b = e.target.closest && e.target.closest("[data-flike],[data-freply],[data-fquote],[data-fedit],[data-fdel],[data-freport],[data-freason],[data-fsolve],[data-fvote],[data-ffollow],[data-fmod],[data-replying-x],[data-fresolve]");
if (!b) return;
e.preventDefault();
if (b.hasAttribute("data-replying-x")) { replyTo(null); return; }
if (needLogin() || b.getAttribute("aria-busy")) return;
var busy = function (on) { if (on) b.setAttribute("aria-busy", "true"); else b.removeAttribute("aria-busy"); };
var fail = function (err) { busy(false); if (err.message !== "login") kvToast(err.message, "error"); };
var postEl = b.closest(".fm-post");
if (b.hasAttribute("data-flike")) {
var on = b.getAttribute("aria-pressed") !== "true";
busy(true); likeState(b, on); fx(b, on);
post("/forum/posts/" + b.getAttribute("data-flike") + "/like", { on: on ? 1 : 0 }).then(function (r) {
likeState(b, r.on); b.querySelector(".mono").textContent = r.count; busy(false);
}, function (err) { likeState(b, !on); fail(err); });
} else if (b.hasAttribute("data-freply") || b.hasAttribute("data-fquote")) {
var id = b.getAttribute("data-freply") || b.getAttribute("data-fquote");
var f = replyTo(id, b.getAttribute("data-name"));
if (!f) return;
var area = f.querySelector(".rte-area");
if (b.hasAttribute("data-fquote")) {
var src = postEl.querySelector("[data-body]");
var text = (src ? src.textContent : "").replace(/\s+/g, " ").trim().slice(0, 400);
var q = document.createElement("blockquote"); q.textContent = text;
area.append(q); area.append(document.createElement("br"));
rteSync(f.querySelector("[data-rich]"));
}
f.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "center" });
setTimeout(function () { area.focus(); var r = document.createRange(); r.selectNodeContents(area); r.collapse(false); var s = getSelection(); s.removeAllRanges(); s.addRange(r); }, 300);
} else if (b.hasAttribute("data-fedit")) {
var body = postEl.querySelector("[data-body]");
if (!body || postEl.querySelector(".fm-editbox")) return;
var box = document.createElement("div");
box.className = "rte rte-full fm-editbox"; box.setAttribute("data-rich", ""); box.setAttribute("data-full", ""); box.setAttribute("data-max", "10000");
var tools = document.getElementById("rte-tools");
box.innerHTML = (tools ? tools.innerHTML : "") + '<div class="rte-area" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Xabarni tahrirlash"></div><input type="hidden" name="body"><div class="rte-bar"><span></span><div class="rte-actions"><button type="button" class="btn-ghost" data-edit-x>Bekor qilish</button><button type="button" class="btn-watch" data-edit-ok>Saqlash</button></div></div>';
box.querySelector(".rte-area").innerHTML = rteFromView(body.innerHTML);
body.hidden = true; body.after(box); rteSync(box);
box.querySelector(".rte-area").focus();
box.addEventListener("click", function (ev) {
if (ev.target.closest("[data-edit-x]")) { box.remove(); body.hidden = false; return; }
var ok = ev.target.closest("[data-edit-ok]");
if (!ok || ok.disabled) return;
if (!rteSync(box)) { kvToast("Avval matn yozing", "warning"); return; }
ok.disabled = true;
post("/forum/posts/" + b.getAttribute("data-fedit") + "/edit", { body: box.querySelector("input").value }).then(function (html) {
body.innerHTML = html; box.remove(); body.hidden = false;
var head = postEl.querySelector(".fm-post-head");
if (head && !head.querySelector(".fm-edited")) { var t = document.createElement("span"); t.className = "fm-edited"; t.textContent = "tahrirlangan"; head.querySelector(".fm-num").before(t); }
kvToast("Saqlandi", "success");
if (window.kvForget) window.kvForget(location.pathname + location.search);
}, function (err) { ok.disabled = false; kvToast(err.message, "error"); });
});
} else if (b.hasAttribute("data-fdel")) {
var op = postEl && postEl.classList.contains("is-op");
kvDialog({ title: op ? "Mavzu oʻchirilsinmi?" : "Xabar oʻchirilsinmi?", text: op ? "Mavzu va undagi hamma javoblar yopiladi. Qaytarib boʻlmaydi." : "Bu amalni qaytarib boʻlmaydi.", ok: "Oʻchirish", danger: true }).then(function (yes) {
if (!yes) return;
busy(true);
post("/forum/posts/" + b.getAttribute("data-fdel"), null, "DELETE").then(function () {
kvToast("Oʻchirildi", "success");
if (window.kvForget) { window.kvForget(location.pathname + location.search); window.kvForget("/forum"); }
if (op) { location.href = "/forum"; return; }
var item = b.closest(".fm-report-i") || postEl;
if (b.closest(".fm-report-i")) { item.remove(); return; }
var main = postEl.querySelector(".fm-post-main");
main.querySelectorAll("[data-body], .fm-post-act").forEach(function (x) { x.remove(); });
var g = document.createElement("p"); g.className = "fm-gone"; g.textContent = "Xabar oʻchirilgan"; main.append(g);
postEl.classList.add("is-del");
}, fail);
});
} else if (b.hasAttribute("data-freport")) {
var open = postEl.querySelector(".fm-repmenu");
if (open) { open.remove(); return; }
var m = document.createElement("div");
m.className = "fm-repmenu"; m.setAttribute("role", "group"); m.setAttribute("aria-label", "Shikoyat sababi");
m.innerHTML = "<b>Sababi:</b>" + REASONS.map(function (r) { return '<button type="button" class="seg-btn" data-freason="' + r[0] + '" data-post="' + b.getAttribute("data-freport") + '">' + r[1] + "</button>"; }).join("");
postEl.querySelector(".fm-post-act").after(m);
} else if (b.hasAttribute("data-freason")) {
busy(true);
post("/forum/posts/" + b.getAttribute("data-post") + "/report", { reason: b.getAttribute("data-freason") }).then(function () {
var m = b.closest(".fm-repmenu"); if (m) m.remove();
kvToast("Shikoyat yuborildi — moderator koʻrib chiqadi", "success");
}, fail);
} else if (b.hasAttribute("data-fsolve")) {
busy(true);
post("/forum/" + thead.getAttribute("data-ftopic") + "/solve", { post: b.getAttribute("data-fsolve") }).then(function (r) {
kvToast(r.solved ? "Eng yaxshi javob belgilandi" : "Belgi olindi", "success");
if (window.kvForget) window.kvForget(location.pathname + location.search);
setTimeout(function () { location.reload(); }, 500);
}, fail);
} else if (b.hasAttribute("data-fvote")) {
busy(true);
post("/forum/" + thead.getAttribute("data-ftopic") + "/vote", { option: b.getAttribute("data-fvote") }).then(function (r) {
pollShow(r.counts || [], r.mine); fx(b, true); busy(false);
}, fail);
} else if (b.hasAttribute("data-ffollow")) {
var fon = b.getAttribute("aria-pressed") !== "true";
busy(true);
post("/forum/" + thead.getAttribute("data-ftopic") + "/follow", { on: fon ? 1 : 0 }).then(function (r) {
b.setAttribute("aria-pressed", r.on ? "true" : "false"); b.classList.toggle("is-on", r.on); fx(b, r.on); busy(false);
kvToast(r.on ? "Yangi javoblar bildirishnomada keladi" : "Kuzatish oʻchirildi", "success");
}, fail);
} else if (b.hasAttribute("data-fmod")) {
var act = b.getAttribute("data-fmod");
var go = function () {
busy(true);
post("/forum/" + thead.getAttribute("data-ftopic") + "/mod", { action: act }).then(function () {
if (window.kvForget) { window.kvForget(location.pathname + location.search); window.kvForget("/forum"); }
if (act === "delete") location.href = "/forum"; else location.reload();
}, fail);
};
if (act === "delete") kvDialog({ title: "Mavzu oʻchirilsinmi?", text: "Mavzu forumdan yoʻqoladi.", ok: "Oʻchirish", danger: true }).then(function (y) { if (y) go(); });
else go();
} else if (b.hasAttribute("data-fresolve")) {
busy(true);
post("/forum/posts/" + b.getAttribute("data-fresolve") + "/resolve").then(function () {
var it = b.closest(".fm-report-i"); if (it) it.remove();
kvToast("Shikoyat yopildi", "success");
}, fail);
}
});

// Yangi mavzu: "Nima haqida" — anime, manga, personaj, studiya, fandub kawaii-api'dan qidiriladi (`/forum/pick`),
// tanlanganlar chip bo'lib qo'shiladi (5 tagacha), yashirin `refs` maydoniga "tur:id" bo'lib yoziladi.
// Yangi mavzu (`[data-fw]`): varaq — mavzu sahifasidagidek ko'rinadi. Bo'sh qatorda chapda "+" (yoki "/") — blok
// menyusi; belgilangan matn ustida — uslublar; rasm / video / karta bosilsa — o'lcham, joyi, o'chirish.
// Manbalar yuborishda matn oxiriga ro'yxat bo'lib qo'shiladi (`fwSourcesHtml`).
var fw = document.querySelector("[data-fw]");
if (fw) {
var fwForm = fw.closest("form"), fwArea = fw.querySelector(".rte-area");
var fwPlus = fw.querySelector("[data-fw-plus]"), fwMenu = fw.querySelector("[data-fw-menu]");
var fwBub = fw.querySelector("[data-fw-bubble]"), fwTool = fw.querySelector("[data-fw-mtool]");
var fwTitle = fwForm.querySelector(".fw-title"), fwCount = fwForm.querySelector("[data-fw-count]");
var fwSig = window.kvPageSignal ? { signal: window.kvPageSignal } : false;
var fwSel = null, fwAt = -1;
// Sarlavha o'zi o'sadi; Enter — matnga o'tadi
var fwGrow = function () { fwTitle.style.height = "auto"; fwTitle.style.height = fwTitle.scrollHeight + "px"; };
fwTitle.addEventListener("input", fwGrow);
fwTitle.addEventListener("keydown", function (e) { if (e.key === "Enter") { e.preventDefault(); fwArea.focus(); } });
fwGrow();
// Bo'lim va shakl — varaqdagi belgilar ham o'zgaradi
var fwTags = function () {
var b = fwForm.querySelector("input[name=board]:checked"), f = fwForm.querySelector("input[name=format]:checked");
var bt = fwForm.querySelector("[data-fw-btag]"), ft = fwForm.querySelector("[data-fw-ftag]");
if (b && bt) { bt.className = "fm-btag " + b.closest("label").className.replace("fw-opt", "").trim(); bt.querySelector("span").textContent = b.getAttribute("data-name"); }
if (f && ft) { ft.hidden = f.value === "talk"; ft.textContent = f.getAttribute("data-name"); }
};
fwForm.addEventListener("change", function (e) { if (e.target.name === "board" || e.target.name === "format") fwTags(); });
fwTags();
// "Biriktirish" tugmasi qidiruvni ochadi
var fwRefs = fwForm.querySelector("[data-fw-refs]"), fwPick = fwForm.querySelector(".fw-refs");
fwRefs.addEventListener("click", function () { fwPick.classList.add("is-open"); fwRefs.hidden = true; var q = fwPick.querySelector("[data-pick-q]"); if (q) q.focus(); });

var fwTop = function (n) { while (n && n.parentNode !== fwArea) n = n.parentNode; return n && n.nodeType === 1 ? n : null; };
var fwIsEmpty = function (b) { return !b.textContent.trim() && !b.querySelector("img, hr") && !/^(HR|UL|OL)$/.test(b.tagName) && !b.classList.contains("pic") && !b.classList.contains("yt") && !b.classList.contains("lnk"); };
var fwBox = function (el) { var a = fw.getBoundingClientRect(), r = el.getBoundingClientRect(); return { x: r.left - a.left, y: r.top - a.top, w: r.width, h: r.height }; };
// Kursor holati: bo'sh qatorda "+", belgilangan matn ustida uslublar
var fwCaret = function () {
var s = getSelection();
if (!s.rangeCount || !fwArea.contains(s.anchorNode)) { fwPlus.hidden = true; fwBub.hidden = true; return; }
var blk = s.anchorNode === fwArea ? null : fwTop(s.anchorNode);
var empty = blk ? fwIsEmpty(blk) : !fwArea.textContent.trim() && !fwArea.querySelector("img, hr");
if (empty && s.isCollapsed) {
var lh = parseFloat(getComputedStyle(fwArea).lineHeight) || 26;
var y = blk ? fwBox(blk).y + (fwBox(blk).h - 28) / 2 : fwBox(fwArea).y + parseFloat(getComputedStyle(fwArea).paddingTop) + (lh - 28) / 2;
fwPlus.style.top = y + "px";
fwPlus.hidden = false;
} else { fwPlus.hidden = true; }
if (!s.isCollapsed) {
var rr = s.getRangeAt(0).getBoundingClientRect(), a = fw.getBoundingClientRect();
fwBub.hidden = false;
var w = fwBub.offsetWidth, x = rr.left - a.left + rr.width / 2 - w / 2;
fwBub.style.left = Math.max(0, Math.min(a.width - w, x)) + "px";
fwBub.style.top = (rr.top - a.top - fwBub.offsetHeight - 8) + "px";
} else { fwBub.hidden = true; }
};
document.addEventListener("selectionchange", fwCaret, fwSig);
window.addEventListener("resize", function () { fwGrow(); fwCaret(); }, fwSig);

// Blok menyusi
var fwItems = function () { return Array.prototype.slice.call(fwMenu.querySelectorAll("[data-blk]")); };
var fwMark = function (i) { var it = fwItems(); fwAt = (i + it.length) % it.length; it.forEach(function (b, k) { b.classList.toggle("is-at", k === fwAt); }); it[fwAt].scrollIntoView({ block: "nearest" }); };
var fwOpen = function () {
fwMenu.hidden = false;
var top = parseFloat(fwPlus.style.top) || 0;
fwMenu.style.top = (top + 34) + "px";
fwMark(0);
};
var fwShut = function () { fwMenu.hidden = true; fwAt = -1; };
fwPlus.addEventListener("mousedown", function (e) { e.preventDefault(); });
fwMenu.addEventListener("mousedown", function (e) { e.preventDefault(); });
fwPlus.addEventListener("click", function () { if (fwMenu.hidden) fwOpen(); else fwShut(); });
// Boshqa saytlar: karta nomi platformadan
var PLATFORMS = [[/(^|\.)t\.me$|telegram\./, "Telegram"], [/instagram\.com$/, "Instagram"], [/tiktok\.com$/, "TikTok"], [/(^|\.)(x|twitter)\.com$/, "X"], [/myanimelist\.net$/, "MyAnimeList"],
[/anilist\.co$/, "AniList"], [/shikimori\./, "Shikimori"], [/reddit\.com$/, "Reddit"], [/vk\.com$/, "VK"], [/wikipedia\.org$/, "Vikipediya"], [/kawaii\.uz$/, "Kawaii"]];
var fwCard = function () {
rteAsk(fw, { title: "Havola kartasi", text: "Istalgan sayt: Telegram post, Instagram, MyAnimeList, maqola… Mavzuda karta boʻlib chiqadi.", input: { value: "https://", placeholder: "https://…", type: "url" }, ok: "Qoʻshish",
validate: function (v) { try { var u = new URL(v); return /^https?:$/.test(u.protocol) && u.hostname.indexOf(".") > 0 ? "" : "Toʻliq manzil kiriting"; } catch (err) { return "Toʻliq manzil kiriting: https://…"; } } }, function (v) {
if (ytId(v)) { document.execCommand("insertHTML", false, rteYt(ytId(v))); return; }
var u = new URL(v), host = u.hostname.replace(/^www\./, ""), name = host;
PLATFORMS.forEach(function (p) { if (p[0].test(host)) name = p[1]; });
var path = (u.pathname + u.search).replace(/\/$/, "");
fwInsert('<div class="lnk" contenteditable="false"><a href="' + escHtml(u.href) + '"><b>' + escHtml(name) + "</b><span>" + escHtml(host + path) + "</span></a></div><div><br></div>");
});
};
// Blokni alohida qatorga qo'yish (bo'sh qator o'rniga yoki joriy qatordan keyin), kursor — ortidagi bo'sh qatorga
var fwInsert = function (html) {
var s = getSelection(), n = s.rangeCount ? s.anchorNode : null;
while (n && n.parentNode !== fwArea) n = n.parentNode;
var t = document.createElement("template"); t.innerHTML = html;
var nodes = Array.prototype.slice.call(t.content.childNodes), last = nodes[nodes.length - 1];
if (n && n.nodeType === 1 && fwIsEmpty(n)) n.replaceWith.apply(n, nodes);
else if (n) n.after.apply(n, nodes);
else fwArea.append.apply(fwArea, nodes);
var r = document.createRange(); r.setStart(last, 0); r.collapse(true); s.removeAllRanges(); s.addRange(r);
rteSync(fw);
fwCount.textContent = fwArea.textContent.trim().length;
};
var fwMedia = function (cmd) {
if (cmd === "image") rteAsk(fw, { title: "Rasm qoʻshish", text: "Rasm havolasi (https://… .jpg, .png, .webp yoki .gif). Qoʻshilgach bosing — oʻlchamini tanlaysiz.", input: { value: "https://", placeholder: "https://…", type: "url" }, ok: "Qoʻshish",
validate: function (v) { return /^https:\/\/[^\s"<>]+\.[^\s"<>]+$/i.test(v.trim()) ? "" : "Toʻliq https:// manzil kiriting"; } }, function (u) { fwInsert(rtePic(u)); });
else if (cmd === "youtube") rteAsk(fw, { title: "YouTube video", text: "Video, treyler yoki Shorts havolasi — mavzuda pleyer boʻlib koʻrinadi.", input: { value: "", placeholder: "https://youtu.be/…", type: "url" }, ok: "Qoʻshish",
validate: function (v) { return ytId(v) ? "" : "YouTube havolasi emas"; } }, function (u) { fwInsert(rteYt(ytId(u))); });
else if (cmd === "hr") fwInsert("<hr><div><br></div>");
};
var fwRun = function (cmd) {
fwShut();
fwPlus.hidden = true;
fwArea.focus();
if (cmd === "p") { document.execCommand("formatBlock", false, "div"); rteSync(fw); return; }
if (cmd === "card") { fwCard(); return; }
if (cmd === "image" || cmd === "youtube" || cmd === "hr") { fwMedia(cmd); return; }
rteCmd(fw, cmd);
};
fwMenu.addEventListener("click", function (e) { var b = e.target.closest("[data-blk]"); if (b) fwRun(b.getAttribute("data-blk")); });
fwArea.addEventListener("keydown", function (e) {
if (!fwMenu.hidden) {
if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); fwMark(fwAt + (e.key === "ArrowDown" ? 1 : -1)); return; }
if (e.key === "Enter") { e.preventDefault(); fwRun(fwItems()[fwAt].getAttribute("data-blk")); return; }
if (e.key === "Escape") { e.preventDefault(); fwShut(); return; }
fwShut();
}
// "/" bo'sh qatorda — blok menyusi
if (e.key === "/" && !fwPlus.hidden) { e.preventDefault(); fwOpen(); return; }
// Tanlangan blok — Delete / Backspace bilan o'chadi
if (fwSel && (e.key === "Delete" || e.key === "Backspace")) { e.preventDefault(); fwDo("del"); }
});

// Rasm / video / karta: bosilganda tanlanadi, ustida — o'lcham, joyi, o'chirish
var fwPick2 = function (el) {
if (fwSel) fwSel.classList.remove("is-sel");
fwSel = el;
if (!el) { fwTool.hidden = true; return; }
el.classList.add("is-sel");
fwTool.querySelector(".fw-sizes").hidden = !el.classList.contains("pic");
fwTool.querySelectorAll("[data-m=s],[data-m=m],[data-m=l]").forEach(function (b) {
var m = b.getAttribute("data-m");
b.classList.toggle("is-on", m === "s" ? el.classList.contains("is-s") : m === "m" ? el.classList.contains("is-m") : !el.classList.contains("is-s") && !el.classList.contains("is-m"));
});
fwTool.hidden = false;
var bx = fwBox(el), w = fwTool.offsetWidth;
fwTool.style.left = Math.max(0, bx.x + bx.w / 2 - w / 2) + "px";
fwTool.style.top = Math.max(0, bx.y - fwTool.offsetHeight - 8) + "px";
};
var fwDo = function (m) {
var el = fwSel;
if (!el) return;
var top = fwTop(el) || el;
if (m === "s" || m === "m" || m === "l") { el.classList.remove("is-s", "is-m"); if (m !== "l") el.classList.add("is-" + m); }
else if (m === "up" && top.previousElementSibling) fwArea.insertBefore(top, top.previousElementSibling);
else if (m === "down" && top.nextElementSibling) fwArea.insertBefore(top.nextElementSibling, top);
else if (m === "del") { top.remove(); fwPick2(null); rteSync(fw); return; }
rteSync(fw);
fwPick2(el);
if (!reduce) el.animate([{ transform: "scale(.98)" }, { transform: "none" }], { duration: 220, easing: "cubic-bezier(.22, 1, .36, 1)" });
};
fwTool.addEventListener("mousedown", function (e) { e.preventDefault(); });
fwTool.addEventListener("click", function (e) { var b = e.target.closest("[data-m]"); if (b) fwDo(b.getAttribute("data-m")); });
fwArea.addEventListener("click", function (e) {
var m = e.target.closest(".pic, .yt, .lnk");
if (e.target.closest(".lnk a")) e.preventDefault();
fwPick2(m && fwArea.contains(m) ? m : null);
});
document.addEventListener("mousedown", function (e) { if (fwSel && !fw.contains(e.target)) fwPick2(null); }, fwSig);
document.addEventListener("click", function (e) { if (!fwMenu.hidden && !fwMenu.contains(e.target) && e.target !== fwPlus && !fwPlus.contains(e.target)) fwShut(); }, fwSig);
fwArea.addEventListener("input", function () { fwCount.textContent = fwArea.textContent.trim().length; if (fwSel && !fwArea.contains(fwSel)) fwPick2(null); });

// Manbalar
var fwSrcL = fwForm.querySelector("[data-fw-src-l]");
fwForm.querySelector("[data-fw-src-add]").addEventListener("click", function () {
if (fwSrcL.children.length >= 10) { kvToast("Koʻpi bilan 10 ta manba", "warning"); return; }
var li = document.createElement("li");
li.innerHTML = '<span class="mono">' + (fwSrcL.children.length + 1) + '</span><input type="url" placeholder="https://…" aria-label="Manba havolasi" data-u><input type="text" maxlength="80" placeholder="Nomi · ixtiyoriy" aria-label="Manba nomi" data-t><button type="button" data-src-del aria-label="Olib tashlash"><svg class="i i-4" aria-hidden="true"><use href="#i-x"></use></svg></button>';
fwSrcL.append(li);
li.querySelector("[data-u]").focus();
});
fwSrcL.addEventListener("click", function (e) {
var d = e.target.closest("[data-src-del]");
if (!d) return;
d.closest("li").remove();
fwSrcL.querySelectorAll("li > .mono").forEach(function (n, i) { n.textContent = i + 1; });
});
}
var picker = document.querySelector("[data-picker]");
if (picker) {
var pkInput = picker.querySelector("[data-pick-q]"), pkList = picker.querySelector("[data-pick-list]");
var pkPicked = picker.querySelector("[data-picked]"), pkHidden = picker.querySelector("input[name=refs]");
var pkKind = "anime", pkTimer = 0, pkSeq = 0, pkAt = -1;
var esc = function (s) { return String(s || "").replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); };
var LABEL = { anime: "Anime", manga: "Manga", character: "Personaj", studio: "Studiya", fandub: "Fandub" };
var ICON = { anime: "tv", manga: "book", character: "user", studio: "building", fandub: "t-dubbing" };
var ico = function (n) { return '<svg class="i i-4"><use href="#i-' + n + '"/></svg>'; };
var pkSync = function () {
var keys = Array.prototype.map.call(pkPicked.querySelectorAll("[data-ref]"), function (c) { return c.getAttribute("data-ref"); });
pkHidden.value = keys.join(",");
picker.classList.toggle("is-full", keys.length >= 5);
return keys;
};
var pkClose = function () { pkList.hidden = true; pkInput.setAttribute("aria-expanded", "false"); pkAt = -1; };
var pkMark = function (i) {
var items = pkList.querySelectorAll(".fm-pick-i");
pkAt = Math.max(-1, Math.min(items.length - 1, i));
items.forEach(function (x, k) { x.classList.toggle("is-at", k === pkAt); x.setAttribute("aria-selected", k === pkAt); });
if (pkAt >= 0) items[pkAt].scrollIntoView({ block: "nearest" });
};
var pkSearch = function () {
var q = pkInput.value.trim(), seq = ++pkSeq;
if (q.length < 2) { pkClose(); return; }
pkList.hidden = false; pkInput.setAttribute("aria-expanded", "true");
pkList.innerHTML = '<p class="fm-pick-note">Qidirilmoqda…</p>';
fetch("/forum/pick?k=" + pkKind + "&q=" + encodeURIComponent(q), { credentials: "same-origin" }).then(function (r) { return r.json(); }).then(function (r) {
if (seq !== pkSeq) return;
var picked = pkSync();
var data = r.data || [];
if (!data.length) { pkList.innerHTML = '<p class="fm-pick-note">Hech narsa topilmadi</p>'; return; }
pkList.innerHTML = data.map(function (x) {
var key = x.kind + ":" + x.id, on = picked.indexOf(key) >= 0;
return '<button type="button" role="option" class="fm-pick-i' + (on ? " is-on" : "") + '" data-key="' + key + '" data-name="' + esc(x.name) + '" data-img="' + esc(x.image || "") + '" data-kind="' + x.kind + '">' +
'<span class="fm-pick-img">' + (x.image ? '<img src="' + esc(x.image) + '" alt="" loading="lazy">' : ico(ICON[x.kind])) + "</span>" +
'<span class="fm-pick-t"><b>' + esc(x.name) + "</b>" + (x.sub ? "<small>" + esc(x.sub) + "</small>" : "") + "</span>" +
'<span class="fm-pick-add">' + ico(on ? "check" : "plus") + "</span></button>";
}).join("");
pkAt = -1;
}).catch(function () { if (seq === pkSeq) pkList.innerHTML = '<p class="fm-pick-note">Qidiruv ishlamadi — qayta urinib koʻring</p>'; });
};
var pkAdd = function (b) {
var key = b.getAttribute("data-key");
var have = pkPicked.querySelector('[data-ref="' + key + '"]');
if (have) { have.remove(); b.classList.remove("is-on"); b.querySelector(".fm-pick-add").innerHTML = ico("plus"); pkSync(); return; }
if (pkSync().length >= 5) { kvToast("Koʻpi bilan 5 ta biriktiriladi", "warning"); return; }
var k = b.getAttribute("data-kind"), img = b.getAttribute("data-img"), name = b.getAttribute("data-name");
var c = document.createElement("span");
c.className = "fm-chip"; c.setAttribute("data-ref", key);
c.innerHTML = '<span class="fm-chip-img">' + (img ? '<img src="' + esc(img) + '" alt="">' : ico(ICON[k])) + '</span><span class="fm-chip-t"><b>' + esc(name) + "</b><small>" + LABEL[k] + '</small></span><button type="button" data-unpick aria-label="' + esc(name) + ' — olib tashlash">' + ico("x") + "</button>";
pkPicked.append(c);
if (!reduce) c.animate([{ opacity: 0, transform: "scale(.92)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: "cubic-bezier(.22, 1, .36, 1)" });
b.classList.add("is-on"); b.querySelector(".fm-pick-add").innerHTML = ico("check");
pkSync();
};
picker.addEventListener("click", function (e) {
var k = e.target.closest("[data-kind]:not(.fm-pick-i)");
if (k) {
picker.querySelectorAll(".fm-pick-kinds [data-kind]").forEach(function (x) { x.classList.toggle("is-on", x === k); x.setAttribute("aria-pressed", x === k); });
pkKind = k.getAttribute("data-kind");
pkInput.placeholder = k.getAttribute("data-ph");
pkInput.focus();
pkSearch();
return;
}
var it = e.target.closest(".fm-pick-i");
if (it) { pkAdd(it); return; }
var x = e.target.closest("[data-unpick]");
if (x) {
var c = x.closest(".fm-chip"), key = c.getAttribute("data-ref");
c.remove(); pkSync();
var b = pkList.querySelector('[data-key="' + key + '"]');
if (b) { b.classList.remove("is-on"); b.querySelector(".fm-pick-add").innerHTML = ico("plus"); }
}
});
pkInput.addEventListener("input", function () { clearTimeout(pkTimer); pkTimer = setTimeout(pkSearch, 250); });
pkInput.addEventListener("focus", function () { if (pkInput.value.trim().length >= 2 && pkList.innerHTML) { pkList.hidden = false; pkInput.setAttribute("aria-expanded", "true"); } });
pkInput.addEventListener("keydown", function (e) {
var items = pkList.querySelectorAll(".fm-pick-i");
if (e.key === "ArrowDown") { e.preventDefault(); if (pkList.hidden) pkSearch(); else pkMark(pkAt + 1); }
else if (e.key === "ArrowUp") { e.preventDefault(); pkMark(pkAt - 1); }
else if (e.key === "Enter") { e.preventDefault(); if (pkAt >= 0 && items[pkAt]) pkAdd(items[pkAt]); }
else if (e.key === "Escape") pkClose();
});
document.addEventListener("pointerdown", function (e) { if (!e.target.closest || !e.target.closest(".fm-picker")) pkClose(); });
pkSync();
}

// Cheksiz ro'yxat (`[data-infinite]`, masalan fandub animelari): sahifalash ko'ringanda (800px oldin) keyingi sahifa
// bo'lak (`X-Fragment: 1`) bo'lib olinadi va ro'yxatga qo'shiladi. JS'siz — oddiy sahifalash.
var infinite = window.kvInfinite = function (box) {
var list = box.querySelector("[data-infinite-list]"), busy = false;
if (!list || box.kvInf || !("IntersectionObserver" in window)) return;
box.kvInf = true;
var io = new IntersectionObserver(function (en) { if (en.some(function (x) { return x.isIntersecting; })) next(); }, { rootMargin: "800px 0px" });
var watch = function () { io.disconnect(); var pg = list.querySelector("[data-infinite-pager]"); if (pg) io.observe(pg); };
var next = function () {
var pg = list.querySelector("[data-infinite-pager]"), a = pg && pg.querySelector('a[rel="next"]');
if (busy || !pg) return;
if (!a) { pg.remove(); io.disconnect(); return; }
busy = true;
pg.classList.add("is-loading");
fetch(a.href, { headers: { "x-fragment": "1" }, credentials: "same-origin" }).then(function (r) { if (!r.ok) throw new Error(r.status); return r.text(); }).then(function (html) {
var tpl = document.createElement("template"); tpl.innerHTML = html;
pg.remove();
var items = Array.prototype.slice.call(tpl.content.children);
items.forEach(function (el) { list.append(el); });
if (window.kvShimmer) window.kvShimmer(list);
if (!reduce) items.filter(function (el) { return !el.hasAttribute("data-infinite-pager"); }).forEach(function (el, i) {
el.animate([{ opacity: 0, transform: "translate3d(0, 10px, 0)" }, { opacity: 1, transform: "none" }], { duration: 380, delay: Math.min(i, 12) * 25, easing: "cubic-bezier(.22, 1, .36, 1)", fill: "backwards" });
});
busy = false; watch();
}).catch(function () { busy = false; pg.classList.remove("is-loading"); });
};
watch();
};
document.querySelectorAll("[data-infinite]").forEach(infinite);

// "Yuqoriga" (katalogdan tashqari sahifalar, masalan fandub animelari): ~1.5 ekran pastga tushilganda chiqadi,
// tugma turgan tab ko'rinib tursa; ro'yxat o'rtasida turadi; bosilsa sahifa boshiga silliq qaytadi
document.querySelectorAll("[data-top]").forEach(function (btn) {
var raf = 0, box = btn.parentNode;
var sync = function () {
raf = 0;
var on = scrollY > innerHeight * 1.5 && !btn.closest("[hidden]");
btn.classList.toggle("is-on", on);
if (on) { var r = box.getBoundingClientRect(); btn.style.setProperty("--cx", Math.round(r.left + r.width / 2) + "px"); }
};
var queue = function () { if (!raf) raf = requestAnimationFrame(sync); };
addEventListener("scroll", queue, { passive: true });
addEventListener("resize", queue, { passive: true });
document.addEventListener("click", function (e) { if (e.target.closest && e.target.closest("[data-view-go]")) setTimeout(sync, 50); });
sync();
btn.addEventListener("click", function () { scrollTo({ top: 0, behavior: reduce ? "auto" : "smooth" }); });
});

// Yangilik maqolasi: o'qish chizig'i — maqola matni qancha o'qilgani (boshidan oxirigacha 0..1)
var progress = document.querySelector("[data-read-progress]"), story = document.querySelector(".nwa-text");
if (progress && story) {
var praf = 0;
var paint = function () {
praf = 0;
var r = story.getBoundingClientRect(), span = r.height - innerHeight * 0.6;
var k = span > 0 ? (innerHeight * 0.4 - r.top) / span : 1;
progress.style.setProperty("--k", Math.max(0, Math.min(1, k)).toFixed(4));
};
var pqueue = function () { if (!praf) praf = requestAnimationFrame(paint); };
addEventListener("scroll", pqueue, { passive: true });
addEventListener("resize", pqueue, { passive: true });
paint();
}

// Bosh sahifa: kirgan va fandublarga obuna bo'lgan bo'lsa — "Fandublardan" qatori shaxsiy (`/me/feed`)
var homePosts = document.querySelector("[data-home-posts]");
if (homePosts) {
fetch("/me/feed", { credentials: "same-origin" }).then(function (r) { return r.ok ? r.text() : ""; }).then(function (html) {
if (!html.trim()) return;
var track = homePosts.querySelector(".hs-track");
if (!track) return;
track.innerHTML = html;
track.scrollLeft = 0;
var sub = homePosts.querySelector("[data-home-posts-sub]");
if (sub) sub.textContent = "Obuna boʻlgan fandublaringizdan";
if (window.kvShimmer) window.kvShimmer(track);
}).catch(function () {});
}

// Fandub postlari: holat (`/fandub/{id}/posts/state` — yozish huquqi, yoqtirilganlar, ovozlar), layk, so'rovnoma,
// qadash, tahrirlash, o'chirish, izohlar, yangi post, eskilarini yuklash
var pwrap = document.querySelector("[data-posts]");
var pstate = null;
var heart = function (b, on) {
b.setAttribute("aria-pressed", on ? "true" : "false");
b.classList.toggle("is-on", on);
var u = b.querySelector("use"); if (u) u.setAttribute("href", on ? "#i-heart-fill" : "#i-heart");
};
var ppoll = function (pel, counts, mine) {
var box = pel.querySelector("[data-ppoll]");
if (!box) return;
if (counts) {
var total = 0, top = 0;
counts.forEach(function (c) { total += c[1]; top = Math.max(top, c[1]); });
counts.forEach(function (c) {
var b = box.querySelector('[data-pvote="' + c[0] + '"]'); if (!b) return;
var pc = total ? c[1] / total * 100 : 0;
b.parentNode.style.setProperty("--w", pc.toFixed(1) + "%");
b.parentNode.classList.toggle("is-lead", c[1] === top && top > 0);
b.querySelector(".mono").textContent = Math.round(pc) + "%";
});
var t = box.querySelector("[data-poll-total]"); if (t) t.textContent = total;
}
if (mine != null) box.querySelectorAll("[data-pvote]").forEach(function (b) { var on = b.getAttribute("data-pvote") === String(mine); b.setAttribute("aria-pressed", on); b.parentNode.classList.toggle("is-mine", on); });
};
var papply = function (root) {
if (!pstate || !pstate.me) return;
var form = document.querySelector("[data-pcompose]"); if (form) form.hidden = !pstate.manage;
root.querySelectorAll("[data-post]").forEach(function (a) {
var m = a.querySelector("[data-pmenu]"); if (m) m.hidden = !pstate.manage;
var e = a.querySelector("[data-pedit]"); if (e) e.hidden = a.getAttribute("data-owner") !== pstate.me.id;
var l = a.querySelector("[data-plike]"); if (l && (pstate.liked || []).indexOf(+a.getAttribute("data-post")) >= 0) heart(l, true);
(pstate.votes || []).forEach(function (v) { if (String(v[0]) === a.getAttribute("data-post")) ppoll(a, null, v[1]); });
});
root.querySelectorAll("[data-pc]").forEach(function (c) { var d = c.querySelector("[data-pcdel]"); if (d) d.hidden = !(pstate.manage || c.getAttribute("data-owner") === pstate.me.id); });
};
var pload = function () {
if (!pwrap) return;
var ids = Array.prototype.map.call(document.querySelectorAll("[data-post]"), function (a) { return a.getAttribute("data-post"); });
fetch("/fandub/" + pwrap.getAttribute("data-posts") + "/posts/state?ids=" + ids.join(","), { credentials: "same-origin" })
.then(function (r) { return r.ok ? r.json() : {}; }).then(function (s) { pstate = s; papply(document); }).catch(function () {});
};
if (pwrap) {
pload();
// Eskilari: belgi ko'ringanda keyingi 10 tasi
var pio = "IntersectionObserver" in window ? new IntersectionObserver(function (en) {
en.forEach(function (x) {
if (!x.isIntersecting || x.target.getAttribute("aria-busy")) return;
var s = x.target; s.setAttribute("aria-busy", "true");
fetch(s.getAttribute("data-pmore"), { credentials: "same-origin" }).then(function (r) { return r.text(); }).then(function (html) {
var tpl = document.createElement("template"); tpl.innerHTML = html;
var list = s.parentNode; pio.unobserve(s); s.remove();
list.append(tpl.content);
if (window.kvShimmer) window.kvShimmer(list);
list.querySelectorAll("[data-pmore]").forEach(function (m) { pio.observe(m); });
pload();
}).catch(function () { s.removeAttribute("aria-busy"); });
});
}, { rootMargin: "600px 0px" }) : null;
if (pio) document.querySelectorAll("[data-pmore]").forEach(function (m) { pio.observe(m); });
}
document.addEventListener("click", function (e) {
var b = e.target.closest && e.target.closest("[data-plike],[data-pvote],[data-ppin],[data-pdel],[data-pedit],[data-pcomments],[data-pcdel]");
if (!b) return;
var pel = b.closest("[data-post]"), id = pel && pel.getAttribute("data-post");
if (b.hasAttribute("data-pcomments")) {
var cm = pel.querySelector("[data-pcm]"), open = cm.hidden;
b.setAttribute("aria-expanded", open);
if (!open) { cm.hidden = true; return; }
cm.hidden = false;
if (cm.dataset.loaded) return;
cm.dataset.loaded = "1";
cm.innerHTML = '<p class="ps-note">Yuklanmoqda…</p>';
fetch("/posts/" + id + "/comments", { credentials: "same-origin" }).then(function (r) { return r.text(); }).then(function (html) {
cm.innerHTML = html;
papply(cm);
if (!reduce) cm.animate([{ opacity: 0, transform: "translate3d(0, -4px, 0)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: "cubic-bezier(.22, 1, .36, 1)" });
}).catch(function () { cm.innerHTML = ""; delete cm.dataset.loaded; });
return;
}
e.preventDefault();
if (needLogin() || b.getAttribute("aria-busy")) return;
var busy = function (on) { if (on) b.setAttribute("aria-busy", "true"); else b.removeAttribute("aria-busy"); };
var fail = function (err) { busy(false); if (err.message !== "login") kvToast(err.message, "error"); };
if (b.hasAttribute("data-plike")) {
var on = b.getAttribute("aria-pressed") !== "true";
busy(true); heart(b, on); fx(b, on);
post("/posts/" + id + "/like", { on: on ? 1 : 0 }).then(function (r) { heart(b, r.on); b.querySelector(".mono").textContent = r.count; busy(false); }, function (err) { heart(b, !on); fail(err); });
} else if (b.hasAttribute("data-pvote")) {
busy(true);
post("/posts/" + id + "/vote", { option: b.getAttribute("data-pvote") }).then(function (r) { ppoll(pel, r.counts || [], r.mine); fx(b, true); busy(false); }, fail);
} else if (b.hasAttribute("data-ppin")) {
busy(true);
post("/posts/" + id + "/pin").then(function (r) {
kvToast(r.pinned ? "Post qadaldi" : "Qadash olindi", "success");
if (window.kvForget) window.kvForget(location.pathname + location.search);
setTimeout(function () { location.reload(); }, 400);
}, fail);
} else if (b.hasAttribute("data-pdel")) {
kvDialog({ title: "Post oʻchirilsinmi?", text: "Post va undagi izohlar yoʻqoladi. Qaytarib boʻlmaydi.", ok: "Oʻchirish", danger: true }).then(function (yes) {
if (!yes) return;
busy(true);
post("/posts/" + id, null, "DELETE").then(function () {
kvToast("Oʻchirildi", "success");
if (window.kvForget) window.kvForget(location.pathname + location.search);
var go = function () { pel.remove(); };
if (reduce) go(); else pel.animate([{ opacity: 1 }, { opacity: 0, transform: "translate3d(0, -6px, 0)" }], { duration: 220, easing: "ease-in" }).finished.then(go, go);
}, fail);
});
} else if (b.hasAttribute("data-pedit")) {
var body = pel.querySelector("[data-pbody]");
if (!body || pel.querySelector(".fm-editbox")) return;
var box = document.createElement("div");
box.className = "rte fm-editbox"; box.setAttribute("data-rich", ""); box.setAttribute("data-max", "5000");
box.innerHTML = '<div class="rte-area" contenteditable="true" role="textbox" aria-multiline="true" aria-label="Postni tahrirlash"></div><input type="hidden" name="body"><div class="rte-bar"><span></span><div class="rte-actions"><button type="button" class="btn-ghost" data-edit-x>Bekor qilish</button><button type="button" class="btn-watch" data-edit-ok>Saqlash</button></div></div>';
box.querySelector(".rte-area").innerHTML = body.innerHTML;
body.hidden = true; body.after(box); rteSync(box); box.querySelector(".rte-area").focus();
box.addEventListener("click", function (ev) {
if (ev.target.closest("[data-edit-x]")) { box.remove(); body.hidden = false; return; }
var ok = ev.target.closest("[data-edit-ok]");
if (!ok || ok.disabled) return;
if (!rteSync(box)) { kvToast("Avval matn yozing", "warning"); return; }
ok.disabled = true;
post("/posts/" + id + "/edit", { body: box.querySelector("input").value }).then(function (html) {
body.innerHTML = html; box.remove(); body.hidden = false; kvToast("Saqlandi", "success");
if (window.kvForget) window.kvForget(location.pathname + location.search);
}, function (err) { ok.disabled = false; kvToast(err.message, "error"); });
});
} else if (b.hasAttribute("data-pcdel")) {
busy(true);
post("/posts/comments/" + b.getAttribute("data-pcdel"), null, "DELETE").then(function () {
var c = b.closest("[data-pc]"); if (c) c.remove();
var n = pel.querySelector("[data-pcomments] .mono"); if (n) n.textContent = Math.max(0, (+n.textContent || 0) - 1);
}, fail);
}
});
document.addEventListener("submit", function (e) {
var f = e.target;
if (!f.hasAttribute || !(f.hasAttribute("data-pcompose") || f.hasAttribute("data-pcform"))) return;
e.preventDefault();
if (needLogin()) return;
var rich = f.querySelector("[data-rich]");
if (rich && !rteSync(rich)) { kvToast("Avval matn yozing", "warning"); rich.querySelector(".rte-area").focus(); return; }
var data = {};
new FormData(f).forEach(function (v, k) { data[k] = v; });
var btn = f.querySelector("[type=submit]");
if (btn) btn.disabled = true;
post(f.getAttribute("action"), data).then(function (html) {
var tpl = document.createElement("template"); tpl.innerHTML = html;
var el = tpl.content.firstElementChild;
rich.querySelector(".rte-area").innerHTML = ""; rteSync(rich);
if (window.kvForget) window.kvForget(location.pathname + location.search);
if (f.hasAttribute("data-pcompose")) {
var list = document.querySelector("[data-plist]"), pinned = list.querySelector(".ps[data-post]") && list.querySelector('.ps [data-ppin][aria-pressed="true"]');
var first = pinned ? pinned.closest(".ps").nextElementSibling : list.firstElementChild;
list.insertBefore(el, first);
f.querySelectorAll("input[name^=option]").forEach(function (i) { i.value = ""; });
var chips = f.querySelector("[data-picked]"); if (chips) chips.innerHTML = "";
var refs = f.querySelector("input[name=refs]"); if (refs) refs.value = "";
f.querySelectorAll("details").forEach(function (d) { d.open = false; });
var empty = pwrap && pwrap.querySelector(".empty-card"); if (empty) empty.remove();
papply(list);
kvToast("Post eʼlon qilindi", "success");
} else {
var pel = f.closest("[data-post]");
f.parentNode.querySelector("[data-pclist]").append(el);
var none = f.parentNode.querySelector("[data-pcnone]"); if (none) none.remove();
var n = pel.querySelector("[data-pcomments] .mono"); if (n) n.textContent = (+n.textContent || 0) + 1;
papply(pel);
}
if (!reduce) el.animate([{ opacity: 0, transform: "translate3d(0, 8px, 0)" }, { opacity: 1, transform: "none" }], { duration: 320, easing: "cubic-bezier(.22, 1, .36, 1)" });
}).catch(function (err) { if (err.message !== "login") kvToast(err.message, "error"); })
.finally(function () { if (btn) btn.disabled = false; });
});

// Javob yozish va yangi mavzu
document.addEventListener("submit", function (e) {
var f = e.target;
if (!f.hasAttribute || !(f.hasAttribute("data-fcompose") || f.hasAttribute("data-fnew"))) return;
e.preventDefault();
if (needLogin()) return;
var rich = f.querySelector("[data-rich]");
if (rich && !rteSync(rich)) { kvToast("Avval matn yozing", "warning"); rich.querySelector(".rte-area").focus(); return; }
var data = {};
new FormData(f).forEach(function (v, k) { data[k] = v; });
var srcs = f.querySelector("[data-fw-src-l]");
if (srcs) data.body = (data.body || "") + fwSourcesHtml(srcs);
var btn = f.querySelector("[type=submit]");
if (btn) btn.disabled = true;
post(f.getAttribute("action"), data).then(function (r) {
if (window.kvForget) window.kvForget("/forum");
if (f.hasAttribute("data-fnew")) { location.href = r.url; return; }
var tpl = document.createElement("template"); tpl.innerHTML = r;
var li = tpl.content.firstElementChild;
document.querySelector("[data-fposts]").append(li);
ownerUi(fstate);
li.classList.add("is-fresh");
rich.querySelector(".rte-area").innerHTML = ""; rteSync(rich);
replyTo(null);
if (window.kvForget) window.kvForget(location.pathname + location.search);
kvToast("Javobingiz qoʻshildi", "success");
li.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "nearest" });
}).catch(function (err) { if (err.message !== "login") kvToast(err.message, "error"); })
.finally(function () { if (btn) btn.disabled = false; });
});
}


// ── O'quvchi (`views::reader`) ───────────────────────────────────────────────
// Sozlamalar (rejim, mavzu, zona, sig'dirish, kattalashtirish, kenglik, yorqinlik, tezkor tugmalar…) — `kr-reader`
// (hamma asar uchun bitta); qayerda qolgani — `kr-pos:{asar}:{bob}`, o'qilgan boblar — `kr-read:{asar}`, oxirgi
// o'qilgan bob — `kr-last:{asar}`. Rahmat, baho, eslatmalar, shikoyat — `/reader/*` (Kawaii ID bilan).
var RD_KEYS = { prev: "ArrowLeft", next: "ArrowRight", prevCh: "[", nextCh: "]", toc: "m", full: "f" };
var keyName = function (k) { return ({ ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", " ": "Space" })[k] || (k.length === 1 ? k.toUpperCase() : k); };
// Vercel'dagi sinov nusxasi: Kawaii ID'ga kirish u yerda ishlamaydi — "Kirish" havolalari namuna profilga
if (/\.vercel\.app$/.test(location.hostname)) document.querySelectorAll("[data-login]").forEach(function (a) { a.href = "/profil"; a.removeAttribute("data-login"); });
function initReader() {
var rd = document.querySelector("[data-reader]");
var lsGet = function (k, d) { try { var v = JSON.parse(localStorage.getItem(k)); return v == null ? d : v; } catch (e) { return d; } };
var lsSet = function (k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) {} };
// Asar sahifasi: o'qilgan boblar belgisi va "Davom ettirish"
document.querySelectorAll("[data-chl]").forEach(function (box) {
var read = lsGet("kr-read:" + box.dataset.chl, []);
box.querySelectorAll("[data-ch]").forEach(function (a) { a.classList.toggle("is-read", read.indexOf(a.dataset.ch) >= 0); });
});
document.querySelectorAll("[data-read-start]").forEach(function (a) {
var last = lsGet("kr-last:" + a.dataset.readStart, null);
if (last) { a.href = a.href.replace(/\/read\/[^/?#]+$/, "/read/" + last); var t = a.querySelector("span"); if (t) t.textContent = "Davom ettirish · " + last + "-bob"; }
});
if (!rd) return;
var title = rd.dataset.title, ch = rd.dataset.ch, chId = rd.dataset.chid, text = rd.hasAttribute("data-text");
var pages = [].slice.call(rd.querySelectorAll(".rdr-pg")), n = pages.length;
var saved = lsGet("kr-reader", {});
var st = Object.assign({ mode: rd.dataset.mode, theme: "dark", paper: "", font: "serif", fs: 19, lh: 18, tw: 700, zone: "image", fit: "width", upscale: "0", pw: 100, br: 100, hidepg: false }, saved);
st.keys = Object.assign({}, RD_KEYS, saved.keys || {});
// Turi bo'yicha standart rejim (manhwa — lenta, manga — gorizontal) foydalanuvchi o'zi tanlamaguncha
if (!saved.mode) st.mode = rd.dataset.mode;
var setPanel = rd.querySelector(".rdr-set");
var dark = matchMedia("(prefers-color-scheme: dark)");
var apply = function () {
rd.dataset.mode = text ? "vertical" : st.mode;
rd.dataset.theme = st.theme === "system" ? (dark.matches ? "dark" : "light") : st.theme;
["paper", "font", "fit", "upscale"].forEach(function (k) { if (st[k]) rd.dataset[k] = st[k]; else delete rd.dataset[k]; });
rd.dataset.hidepg = st.hidepg ? "1" : "0";
rd.style.setProperty("--pw", st.pw); rd.style.setProperty("--br", st.br / 100);
rd.style.setProperty("--fs", st.fs + "px"); rd.style.setProperty("--lh", st.lh / 10); rd.style.setProperty("--tw", st.tw + "px");
if (setPanel) setPanel.dataset.mode = st.mode;
rd.querySelectorAll("[data-rdr-set]").forEach(function (g) {
g.querySelectorAll("[data-v]").forEach(function (b) { b.setAttribute("aria-checked", String(b.dataset.v === String(st[g.dataset.rdrSet]))); });
});
rd.querySelectorAll("[data-rdr-range]").forEach(function (r) {
r.value = st[r.dataset.rdrRange];
var v = rd.querySelector('[data-rdr-val="' + r.dataset.rdrRange + '"]');
if (v) v.textContent = /^(pw|br)$/.test(r.dataset.rdrRange) ? st[r.dataset.rdrRange] + "%" : r.dataset.rdrRange === "lh" ? (st.lh / 10).toFixed(1) : st[r.dataset.rdrRange] + (r.dataset.rdrRange === "fs" ? "px" : "");
});
rd.querySelectorAll("[data-rdr-check]").forEach(function (c) { c.checked = !!st[c.dataset.rdrCheck]; });
rd.querySelectorAll("[data-rdr-key]").forEach(function (b) { if (!b.classList.contains("is-wait")) b.textContent = keyName(st.keys[b.dataset.rdrKey]); });
};
var save = function () { lsSet("kr-reader", st); };
apply();
dark.addEventListener("change", apply);
// Sahifa ko'rsatkichi
var cur = 0;
var pgEls = rd.querySelectorAll("[data-rdr-pg]"), bar = rd.querySelector("[data-rdr-bar]"), pct = rd.querySelector("[data-rdr-pct]");
var posKey = "kr-pos:" + title + ":" + ch;
var markRead = function () {
if (n) progress(n, n);
var read = lsGet("kr-read:" + title, []);
if (read.indexOf(ch) < 0) { read.push(ch); lsSet("kr-read:" + title, read.slice(-2000)); }
rd.querySelectorAll('.rdr-ch[data-ch="' + ch + '"]').forEach(function (a) { a.classList.add("is-read"); });
};
// O'qish tarixi (Kawaii ID bilan, `POST /me/progress`): bob — `episode`, yetib kelgan sahifa — `pos`, jami — `dur`;
// profildagi "Bob" va "Sahifa" hisoblari va bosh sahifadagi "O'qish tarixi" shundan. Kirmagan bo'lsa — jim
var progT = 0, progMax = 0;
var progress = function (pos, dur) {
if (pos <= progMax) return;
progMax = pos; clearTimeout(progT);
progT = setTimeout(function () {
var body = new URLSearchParams({ episode: chId, title: title, pos: pos, dur: dur, anime: rd.dataset.tname || "", name: rd.dataset.cname || "", img: rd.dataset.poster || "", href: location.pathname });
fetch("/me/progress", { method: "POST", credentials: "same-origin", headers: { "x-kawaii": "1", "content-type": "application/x-www-form-urlencoded" }, body: body }).catch(function () {});
}, 1500);
};
var show = function (i) {
cur = Math.max(0, Math.min(n - 1, i));
pgEls.forEach(function (e) { e.textContent = cur + 1; });
if (bar && n) bar.style.width = ((cur + 1) / n * 100) + "%";
lsSet(posKey, cur);
if (n) progress(cur + 1, n);
};
lsSet("kr-last:" + title, ch);
var paged = function () { return !text && st.mode === "paged"; };
// Vertikal/lenta: qaysi sahifa ko'rinib turgani (ekran o'rtasidagi) va aylantirish ulushi
var onScroll = function () {
var h = document.documentElement, max = h.scrollHeight - innerHeight, p = max > 0 ? scrollY / max : 1;
if (text || !n) { if (bar) bar.style.width = (p * 100) + "%"; if (pct) pct.textContent = Math.round(p * 100); progress(Math.round(p * 100), 100); }
if (p > 0.97) markRead();
if (!paged() && n) {
var mid = innerHeight / 2, i = cur;
for (var k = 0; k < n; k++) { var r = pages[k].getBoundingClientRect(); if (r.top <= mid && r.bottom >= mid) { i = k; break; } }
if (i !== cur) show(i);
}
};
// Panel: pastga aylantirilsa yashirinadi, tepaga — chiqadi
var lastY = scrollY;
addEventListener("scroll", function () {
var y = scrollY;
if (Math.abs(y - lastY) > 8 && !openKey) { rd.classList.toggle("ui-off", y > lastY && y > 120); lastY = y; }
onScroll();
}, { passive: true });
var chapLink = function (dir) { return rd.querySelector('.rdr-c [data-rdr-chap="' + dir + '"]'); };
// Gorizontal: oldinga/orqaga; boshida orqaga — oldingi bob, oxirgisidan keyin — bob oxiri (keyin — keyingi bob)
var go = function (d) {
if (!paged() || !n) return;
if (rd.classList.contains("at-end")) {
if (d < 0) { rd.classList.remove("at-end"); scrollTo(0, 0); }
else { var nx = chapLink("next"); if (nx) nx.click(); }
return;
}
if (cur + d < 0) { var pv = chapLink("prev"); if (pv) pv.click(); return; }
if (cur + d >= n) { rd.classList.add("at-end"); markRead(); rd.querySelector(".rdr-end").scrollIntoView(); return; }
pages[cur].classList.remove("is-on"); show(cur + d); pages[cur].classList.add("is-on"); scrollTo(0, 0);
[1, 2].forEach(function (k) { var im = pages[cur + k] && pages[cur + k].querySelector("img"); if (im) im.loading = "eager"; });
};
// Bosish: gorizontalda chap yarmi — orqaga, o'ng yarmi — oldinga (zona: rasm yoki butun ekran); boshqa joy — panel
rd.querySelector("[data-rdr-stage]").addEventListener("click", function (e) {
if (e.target.closest("a, button, input, textarea")) return;
if (paged()) {
var img = pages[cur] && pages[cur].querySelector("img");
var box = st.zone === "screen" || !img ? { left: 0, right: innerWidth, top: 0, bottom: innerHeight } : img.getBoundingClientRect();
if (e.clientX >= box.left && e.clientX <= box.right && e.clientY >= box.top && e.clientY <= box.bottom) {
var mid = (box.left + box.right) / 2;
go(e.clientX < mid ? -1 : 1); rd.classList.add("ui-off"); return;
}
}
rd.classList.toggle("ui-off");
});
var setMode = function () {
pages.forEach(function (p, i) { p.classList.toggle("is-on", i === cur); });
rd.classList.remove("at-end");
if (!paged() && pages[cur]) pages[cur].scrollIntoView(); else scrollTo(0, 0);
};
// Oynalar
var scrim = rd.querySelector(".rdr-scrim"), openKey = null;
var openSheet = function (key) {
openKey = key;
rd.querySelectorAll("[data-rdr-sheet]").forEach(function (s) { s.hidden = s.dataset.rdrSheet !== key; });
scrim.hidden = !key; rd.classList.remove("ui-off");
if (key === "toc") here();
if (key === "notes") fillNotes();
};
var here = function () { var on = rd.querySelector(".rdr-ch.is-on"); if (on && !on.hidden) on.scrollIntoView({ block: "center" }); };
var waitKey = null;
rd.addEventListener("click", function (e) {
var o = e.target.closest("[data-rdr-open]"); if (o) { e.preventDefault(); return openSheet(o.dataset.rdrOpen); }
if (e.target.closest("[data-rdr-close]")) return openSheet(null);
var b = e.target.closest("[data-rdr-set] [data-v]");
if (b) {
var key = b.closest("[data-rdr-set]").dataset.rdrSet; st[key] = b.dataset.v; save(); apply();
if (key === "mode") setMode();
return;
}
var tm = e.target.closest("[data-rdr-team]");
if (tm) {
rd.querySelectorAll("[data-rdr-team]").forEach(function (x) { x.setAttribute("aria-selected", String(x === tm)); });
rd.querySelectorAll(".rdr-ch").forEach(function (a) { a.hidden = a.dataset.team !== tm.dataset.rdrTeam; });
return;
}
if (e.target.closest("[data-rdr-sort]")) { var l = rd.querySelector("[data-rdr-toc]"); [].slice.call(l.children).reverse().forEach(function (c) { l.append(c); }); return; }
if (e.target.closest("[data-rdr-here]")) return here();
var kb = e.target.closest("[data-rdr-key]");
if (kb) { if (waitKey) waitKey.classList.remove("is-wait"); waitKey = kb; kb.classList.add("is-wait"); kb.textContent = "Tugmani bosing…"; return; }
if (e.target.closest("[data-rdr-keys-reset]")) { st.keys = Object.assign({}, RD_KEYS); save(); apply(); return; }
});
rd.querySelectorAll("[data-rdr-range]").forEach(function (r) { r.addEventListener("input", function () { st[r.dataset.rdrRange] = +r.value; save(); apply(); }); });
rd.querySelectorAll("[data-rdr-check]").forEach(function (c) { c.addEventListener("change", function () { st[c.dataset.rdrCheck] = c.checked; save(); apply(); }); });
// Mundarija: qidiruv
var find = rd.querySelector("[data-rdr-find]");
var team = rd.querySelector('[data-rdr-team][aria-selected="true"]');
if (find) find.addEventListener("input", function () {
var v = find.value.trim().toLowerCase(), t = rd.querySelector('[data-rdr-team][aria-selected="true"]');
rd.querySelectorAll(".rdr-ch").forEach(function (a) { a.hidden = (t && a.dataset.team !== t.dataset.rdrTeam) || (!!v && a.textContent.toLowerCase().indexOf(v) < 0); });
});
var readList = lsGet("kr-read:" + title, []);
rd.querySelectorAll(".rdr-ch").forEach(function (a) { a.classList.toggle("is-read", readList.indexOf(a.dataset.ch) >= 0); });
// Klaviatura (tugmalar sozlamalarda o'zgartiriladi)
document.addEventListener("keydown", function (e) {
if (waitKey) {
e.preventDefault();
if (e.key !== "Escape") { st.keys[waitKey.dataset.rdrKey] = e.key; save(); }
waitKey.classList.remove("is-wait"); waitKey = null; apply(); return;
}
if (e.target.closest && e.target.closest("input, textarea, [contenteditable]")) return;
var k = e.key.length === 1 ? e.key.toLowerCase() : e.key, K = st.keys;
var is = function (name) { var v = K[name]; return v && (v.length === 1 ? v.toLowerCase() : v) === k; };
if (e.key === "Escape") return openSheet(null);
if (is("toc")) return openSheet(openKey === "toc" ? null : "toc");
if (is("full")) { if (document.fullscreenElement) document.exitFullscreen(); else if (rd.requestFullscreen) rd.requestFullscreen().catch(function () {}); return; }
if (is("prevCh") || is("nextCh")) { var l = chapLink(is("prevCh") ? "prev" : "next"); if (l) l.click(); return; }
var d = is("next") ? 1 : is("prev") ? -1 : 0;
if (!d || openKey) return;
e.preventDefault();
if (paged()) go(d); else scrollBy({ top: d * innerHeight * 0.8, behavior: "smooth" });
});
// Qayerda qolgani (shu bob)
var savedPos = lsGet(posKey, 0);
if (n && savedPos > 0 && savedPos < n) {
if (paged()) show(savedPos);
else { var im = pages[savedPos].querySelector("img"); var jump = function () { pages[savedPos].scrollIntoView(); show(savedPos); }; if (im.complete) jump(); else setTimeout(jump, 300); }
} else show(0);
if (paged()) pages.forEach(function (p, i) { p.classList.toggle("is-on", i === cur); });
onScroll();

// ── Bob oxiri: rahmat va baho; eslatmalar; shikoyat (Kawaii ID bilan) ──
var ex = null;
var thx = rd.querySelector("[data-rdr-thanks]"), thxN = rd.querySelector("[data-rdr-thanks-n]");
var rateSum = rd.querySelector("[data-rdr-rate-sum]");
var showEx = function (r) {
if (!r || !r.extras) return;
ex = r.extras;
thx.setAttribute("aria-pressed", String(!!ex.thanked)); thxN.textContent = ex.thanks;
rateSum.textContent = ex.votes ? ex.rating.toFixed(1) + " · " + ex.votes + " ta baho" : "Hali baho yoʻq";
rd.querySelectorAll("[data-rdr-rate]").forEach(function (b) { var on = ex.mine && +b.dataset.rdrRate <= ex.mine; b.classList.toggle("on", !!on); b.setAttribute("aria-checked", String(ex.mine === +b.dataset.rdrRate)); });
};
fetch("/reader/state?ch=" + chId, { credentials: "same-origin" }).then(function (r) { return r.ok ? r.json() : null; }).then(showEx).catch(function () {});
thx.addEventListener("click", function () { post("/reader/thanks", { ch: chId, on: thx.getAttribute("aria-pressed") === "true" ? 0 : 1 }).then(showEx).catch(function () {}); });
rd.querySelectorAll("[data-rdr-rate]").forEach(function (b) { b.addEventListener("click", function () { post("/reader/rate", { ch: chId, score: b.dataset.rdrRate }).then(showEx).catch(function () {}); }); });
// Eslatmalar: oynada ro'yxat (sahifa raqami + matn), "Yana eslatma", saqlash — hammasi birga
var nf = rd.querySelector("[data-rdr-notes]"), nl = nf.querySelector("[data-rdr-notes-list]"), tpl = nf.querySelector("[data-rdr-note-tpl]");
var addNote = function (page, body) {
var el = tpl.content.firstElementChild.cloneNode(true);
el.querySelector('[name="page"]').value = page; var ta = el.querySelector("textarea"); ta.value = body || "";
var cnt = el.querySelector(".rdr-note-n"); var upd = function () { cnt.textContent = ta.value.length + " / 200"; }; ta.addEventListener("input", upd); upd();
nl.append(el); return el;
};
var fillNotes = function () {
nl.innerHTML = "";
var list = ex && ex.notes || [];
if (list.length) list.forEach(function (x) { addNote(x.page, x.body); }); else addNote(cur + 1, "");
};
var msg = function (form, t, bad) { var m = form.querySelector("[data-rdr-msg]"); m.textContent = t; m.classList.toggle("is-err", !!bad); };
nf.addEventListener("click", function (e) {
if (e.target.closest("[data-rdr-note-add]")) { addNote(cur + 1, "").querySelector("textarea").focus(); }
var rm = e.target.closest("[data-rdr-note-rm]"); if (rm) rm.closest(".rdr-note").remove();
});
nf.addEventListener("submit", function (e) {
e.preventDefault();
var notes = [].map.call(nl.querySelectorAll(".rdr-note"), function (x) { return { page: +x.querySelector('[name="page"]').value, body: x.querySelector("textarea").value.trim() }; }).filter(function (x) { return x.body; });
post("/reader/notes", { ch: chId, notes: JSON.stringify(notes) }).then(function (r) { showEx(r); msg(nf, "Saqlandi"); }).catch(function (er) { msg(nf, er.message, true); });
});
var rf = rd.querySelector("[data-rdr-report]");
rf.addEventListener("submit", function (e) {
e.preventDefault();
var fd = new FormData(rf);
post("/reader/report", { ch: chId, reason: fd.get("reason"), body: fd.get("body") }).then(function () { msg(rf, "Rahmat — shikoyat moderatorlarga yuborildi"); rf.reset(); }).catch(function (er) { msg(rf, er.message, true); });
});
}

function initPage() {
// Kirish animatsiyalari: bo'lim ekranga kirganda `.in` (bir marta)
// `.js` shu yerda qo'yiladi: app.js yuklanmasa kontent yashirin qolmaydi
root.classList.add("js");
var reveals = document.querySelectorAll(".reveal");
// Shu sessiyada oldin ochilgan sahifa (qayta yuklash, orqaga) — bo'limlar kirish animatsiyasisiz darhol
if (seenHas(location.pathname + location.search)) {
reveals.forEach(function (el) { el.classList.add("in", "no-rise"); });
} else if ("IntersectionObserver" in window && !reduce) {
var rio = new IntersectionObserver(function (es) {
es.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add("in"); rio.unobserve(e.target); } });
}, { rootMargin: "0px 0px -8% 0px", threshold: 0.08 });
reveals.forEach(function (el) { rio.observe(el); });
} else {
reveals.forEach(function (el) { el.classList.add("in"); });
}

initForum();
initReader();

// Tavsiya etilganlar: kompyuterda akkordeon, telefonda suriladigan kartalar. Indikator (pastdagi 1–5) to'lib bo'lganda
// keyingisi ochiladi; sichqoncha/fokus — tanlaydi va vaqtni to'xtatadi; indikator bosilsa — o'sha anime.
var feat = document.querySelector("[data-feat]");
var dotsBox = document.querySelector("[data-feat-dots]");
if (feat && dotsBox) {
var items = feat.querySelectorAll(".feat-item");
var dots = dotsBox.querySelectorAll(".feat-dot");
var current = function () {
for (var i = 0; i < items.length; i++) if (items[i].classList.contains("is-active")) return i;
return 0;
};
var activate = function (i, scroll) {
items.forEach(function (el, j) { el.classList.toggle("is-active", i === j); el.classList.toggle("after", j > i); });
dots.forEach(function (el, j) { el.classList.toggle("is-active", i === j); });
if (scroll && !desktop.matches) feat.scrollTo({ left: items[i].offsetLeft - feat.offsetLeft - 16, behavior: "smooth" });
};
var hold = function (on) { feat.classList.toggle("hold", on); dotsBox.classList.toggle("hold", on); };
dotsBox.addEventListener("animationend", function () {
if (!dotsBox.classList.contains("hold")) activate((current() + 1) % items.length, true);
});
dots.forEach(function (d, i) { d.addEventListener("click", function () { activate(i, true); }); });
items.forEach(function (el, i) {
var pick = function () { if (desktop.matches) { hold(true); activate(i); } };
el.addEventListener("mouseenter", pick);
el.addEventListener("focusin", pick);
});
feat.addEventListener("mouseleave", function () { hold(false); });
feat.addEventListener("touchstart", function () { hold(true); }, { passive: true });
feat.addEventListener("focusout", function (e) { if (!feat.contains(e.relatedTarget)) hold(false); });
// Telefon: qo'lda surilganda indikator ko'rinib turgan kartaga o'tadi
if ("IntersectionObserver" in window) {
var io = new IntersectionObserver(function (es) {
if (desktop.matches) return;
es.forEach(function (e) { if (e.isIntersecting) activate(Number(e.target.dataset.i)); });
}, { root: feat, threshold: 0.6 });
items.forEach(function (el) { io.observe(el); });
}
if (reduce) hold(true);
}

// Top animelar: telefonda ustunlar yonma-yon (CSS scroll-snap) — barmoq bilan suriladi, tab bosilsa o'sha ustunga
// o'tadi. Tablar ostidagi belgi surish bilan birga uzluksiz harakatlanadi (`--tp`: 0…2)
var trend = document.querySelector("[data-trend]");
if (trend) {
var tabs = Array.prototype.slice.call(document.querySelectorAll(".trend-tab"));
var tabBar = document.querySelector(".trend-tabs");
var cols = Array.prototype.slice.call(trend.querySelectorAll(".trend-col"));
var tabOn = -1;
var setTab = function (i) {
if (i === tabOn) return;
tabOn = i;
tabs.forEach(function (x, j) { x.classList.toggle("is-on", j === i); x.setAttribute("aria-selected", j === i); });
};
var colStep = function () { return cols.length > 1 ? cols[1].offsetLeft - cols[0].offsetLeft : trend.clientWidth; };
tabs.forEach(function (t, i) {
t.addEventListener("click", function () {
setTab(i);
trend.scrollTo({ left: colStep() * i, behavior: reduce ? "auto" : "smooth" });
});
});
var trendRaf = 0;
trend.addEventListener("scroll", function () {
if (trendRaf) return;
trendRaf = requestAnimationFrame(function () {
trendRaf = 0;
var s = colStep();
if (!s) return;
var p = Math.max(0, Math.min(cols.length - 1, trend.scrollLeft / s));
if (tabBar) tabBar.style.setProperty("--tp", p.toFixed(4));
setTab(Math.round(p));
});
}, { passive: true });
setTab(0);
}

// Gorizontal/vertikal ro'yxatlar: tugmalar bilan surish, chetlarda yumshoq soya (oxiriga yetganda yo'qoladi)
var initScroller = window.kvScroller = function (box) {
if (box.__hs) return;
box.__hs = true;
var track = box.querySelector(".hs-track");
var y = box.dataset.axis === "y";
var update = function () {
var pos = y ? track.scrollTop : track.scrollLeft;
var max = (y ? track.scrollHeight - track.clientHeight : track.scrollWidth - track.clientWidth) - 2;
box.classList.toggle("at-start", pos <= 2);
box.classList.toggle("at-end", pos >= max);
// Hammasi sig'sa — tugmalar kerak emas
box.classList.toggle("fits", max <= 0);
};
box.querySelectorAll(".hs-btn").forEach(function (b) {
b.addEventListener("click", function () {
var step = (y ? track.clientHeight : track.clientWidth) * 0.8 * Number(b.dataset.dir);
track.scrollBy(y ? { top: step, behavior: "smooth" } : { left: step, behavior: "smooth" });
});
});
track.addEventListener("scroll", update, { passive: true });
addEventListener("resize", update, { passive: true });
// `data-drag`: sichqoncha bilan tortib surish (lenta). Qo'yib yuborilganda tezlik bo'yicha inersiya bilan davom
// etadi va eng yaqin kartaga yumshoq to'xtaydi — hammasi bitta rAF animatsiyasi (scroll-snap va `scrollTo smooth`
// bilan talashmaydi). Tortish kadrlarga bog'langan (rAF), har sichqoncha hodisasida emas. Tortilgan bo'lsa —
// qo'yib yuborilgandagi bosish havolani ochmaydi. G'ildirak/barmoq tegsa — animatsiya darhol to'xtaydi
if (track.hasAttribute("data-drag")) {
var sx = 0, sl = 0, moved = false, down = false, lastX = 0, lastT = 0, vel = 0, raf = 0, want = 0;
var stop = function () { if (raf) cancelAnimationFrame(raf); raf = 0; };
var pitch = function () {
var c = track.firstElementChild;
return c ? c.getBoundingClientRect().width + (parseFloat(getComputedStyle(track).columnGap) || 0) : track.clientWidth;
};
var glide = function (to) {
stop();
var max = track.scrollWidth - track.clientWidth;
to = Math.max(0, Math.min(max, to));
var from = track.scrollLeft, d = to - from;
if (reduce || Math.abs(d) < 1) { track.scrollLeft = to; return; }
var t0 = performance.now(), dur = Math.min(900, 380 + Math.abs(d) * 0.5);
var f = function (now) {
var p = Math.min(1, (now - t0) / dur);
// easeOutQuint — boshida tez (qo'yib yuborilgan tezlikka yaqin), oxirida juda yumshoq
track.scrollLeft = from + d * (1 - Math.pow(1 - p, 5));
raf = p < 1 ? requestAnimationFrame(f) : 0;
};
raf = requestAnimationFrame(f);
};
track.addEventListener("pointerdown", function (e) {
if (e.pointerType !== "mouse" || e.button !== 0) return;
stop();
down = true; moved = false; sx = lastX = e.clientX; sl = track.scrollLeft; lastT = e.timeStamp; vel = 0;
});
track.addEventListener("pointermove", function (e) {
if (!down) return;
var dx = e.clientX - sx;
if (!moved && Math.abs(dx) > 5) { moved = true; track.classList.add("dragging"); track.setPointerCapture(e.pointerId); }
if (!moved) return;
var dt = e.timeStamp - lastT;
if (dt > 0) vel = 0.7 * ((lastX - e.clientX) / dt) + 0.3 * vel;
lastX = e.clientX; lastT = e.timeStamp;
want = sl - dx;
if (!raf) raf = requestAnimationFrame(function () { raf = 0; track.scrollLeft = want; });
});
var end = function (e) {
if (!down) return;
down = false;
if (!moved) return;
track.classList.remove("dragging");
stop(); track.scrollLeft = want;
// Oxirgi harakatdan beri to'xtab turgan bo'lsa — inersiya yo'q
if (e.timeStamp - lastT > 90) vel = 0;
var s = pitch();
glide(Math.round((track.scrollLeft + vel * 320) / s) * s);
};
track.addEventListener("pointerup", end);
track.addEventListener("pointercancel", end);
track.addEventListener("wheel", stop, { passive: true });
track.addEventListener("touchstart", stop, { passive: true });
// Havola va rasmni brauzer o'zi "ko'tarib" olib ketmasin (aks holda tortish o'rniga drag-and-drop boshlanadi)
track.addEventListener("dragstart", function (e) { e.preventDefault(); });
track.addEventListener("click", function (e) { if (moved) { e.preventDefault(); e.stopPropagation(); moved = false; } }, true);
}
if (window.ResizeObserver) { var ro = new ResizeObserver(update); ro.observe(track); if (track.firstElementChild) ro.observe(track.firstElementChild); if (window.kvPageSignal) window.kvPageSignal.addEventListener("abort", function () { ro.disconnect(); }); }
update();
};
document.querySelectorAll("[data-scroller]").forEach(initScroller);

// ── Anime sahifasi ──────────────────────────────────────────────────────────
// Yopishda ekran sakramasin: `anchor` (tugma) bosilgandagi joyida qoladi — yuqoridagi kontent qisqargani qadar sahifa
// bir zumda suriladi
var keep = function (anchor, change) {
var before = anchor.getBoundingClientRect().top;
change();
var after = anchor.getBoundingClientRect().top;
if (after !== before && anchor.offsetParent) scrollBy({ top: after - before, behavior: "instant" });
};

// Tavsif (umumiy komponent `ui::description`): uzun matn "To'liq o'qish" ↔ "Yopish" — ochilishi ham, yopilishi ham
// animatsiya bilan; anime sahifasida til tugmalari (UZ / EN / RU) shu bo'limdagi tavsifni almashtiradi.
document.querySelectorAll("[data-descs]").forEach(function (descs) {
var moreBtn = descs.querySelector(".desc-more");
if (!moreBtn) return;
var COLLAPSED = +descs.dataset.collapsed || 210;
var setLabel = function (open) {
moreBtn.setAttribute("aria-expanded", open);
moreBtn.querySelector(".tgl-t").textContent = open ? moreBtn.dataset.on : moreBtn.dataset.off;
};
var check = function () {
var on = descs.querySelector(".desc-text.is-on");
if (!on) return;
on.style.maxHeight = "";
var long = on.scrollHeight > COLLAPSED + 50;
descs.classList.toggle("clamp", long);
moreBtn.hidden = !long;
if (long) on.style.maxHeight = (descs.classList.contains("open") ? on.scrollHeight : COLLAPSED) + "px";
};
moreBtn.addEventListener("click", function () {
var on = descs.querySelector(".desc-text.is-on");
var open = !descs.classList.contains("open");
var apply = function () { descs.classList.toggle("open", open); on.style.maxHeight = (open ? on.scrollHeight : COLLAPSED) + "px"; setLabel(open); };
if (open) return apply();
// Yopish ham animatsiya bilan: balandlik yumshoq qisqaradi, tugma ekrandagi joyida qoladi (`animHeight`)
var h0 = on.offsetHeight;
on.style.transition = "none";
on.style.maxHeight = "none";
descs.classList.remove("open");
setLabel(false);
animHeight(on, h0, COLLAPSED, moreBtn, function () { on.style.maxHeight = COLLAPSED + "px"; on.offsetHeight; on.style.transition = ""; });
});
var scope = descs.closest("section") || document;
scope.querySelectorAll("[data-desc]").forEach(function (b) {
b.addEventListener("click", function () {
scope.querySelectorAll("[data-desc]").forEach(function (x) { var on = x === b; x.classList.toggle("is-on", on); x.setAttribute("aria-selected", on); });
descs.querySelectorAll(".desc-text").forEach(function (t) { t.classList.toggle("is-on", t.dataset.lang === b.dataset.desc); });
check();
});
});
addEventListener("resize", check, { passive: true });
// Rasm/shrift kech yuklansa balandlik o'zgaradi
if (document.fonts && document.fonts.ready) document.fonts.ready.then(check);
check();
});

// Ochish/yopish (umumiy): tugma eng yaqin [data-clp] ga klass qo'yadi. `[data-clp-body]` (ro'yxat) balandligi ochilishda
// ham, yopilishda ham silliq o'zgaradi; yopilishda tugma ekrandagi joyida qoladi (sahifa har kadrda shunga moslanadi).
var EASE = function (x) { return 1 - Math.pow(1 - x, 4); };
var animHeight = function (el, h0, h1, anchor, done) {
var dur = Math.min(560, 260 + Math.abs(h1 - h0) / 4), t0 = performance.now();
el.style.overflow = "clip";
el.style.height = h0 + "px";
var step = function (now) {
var k = Math.min(1, (now - t0) / dur);
var before = anchor ? anchor.getBoundingClientRect().top : 0;
el.style.height = (k < 1 ? h0 + (h1 - h0) * EASE(k) : h1) + "px";
if (anchor) { var d = anchor.getBoundingClientRect().top - before; if (d) scrollBy({ top: d, behavior: "instant" }); }
if (k < 1) return requestAnimationFrame(step);
el.style.height = ""; el.style.overflow = "";
if (done) done();
};
requestAnimationFrame(step);
};
document.addEventListener("click", function (e) {
var b = e.target.closest("[data-tgl]");
if (!b) return;
var box = b.closest("[data-clp]");
if (box.classList.contains("closing")) return;
var cls = b.dataset.tgl;
var open = !box.classList.contains(cls);
var apply = function () {
box.classList.toggle(cls, open);
box.querySelectorAll('[data-tgl="' + cls + '"]').forEach(function (x) {
x.setAttribute("aria-expanded", open);
var t = x.querySelector(".tgl-t");
if (t) t.textContent = open ? x.dataset.on : x.dataset.off;
});
};
// "Yopish" o'zi yashirinadigan bo'lsa (faqat ochiqda ko'rinadi) — yonidagi tugmalar qatori joyida qoladi
var anchor = b.closest(".list-actions") || b;
var body = box.querySelector("[data-clp-body]");
if (!body || reduce) return open ? apply() : keep(anchor, apply);
var h0 = body.offsetHeight;
if (open) {
apply();
var h1 = body.offsetHeight;
if (h1 !== h0) animHeight(body, h0, h1, null);
return;
}
// Yopish: yakuniy balandlikni o'lchab, elementlarni animatsiya tugaguncha ko'rsatib turamiz
keep(anchor, function () { apply(); });
var h2 = body.offsetHeight;
if (h2 === h0) return;
keep(anchor, function () { box.classList.add("closing"); body.style.height = h0 + "px"; body.style.overflow = "clip"; });
animHeight(body, h0, h2, anchor, function () { box.classList.remove("closing"); });
});

// "Ko'proq": avval yuklangan, lekin yopilgan qism bo'lsa — faqat ochiladi; aks holda keyingi sahifa HTML bo'lak
// sifatida (server chizadi) qo'shiladi. Oxirgi sahifadan keyin tugma yo'qoladi.
document.querySelectorAll("[data-more]").forEach(function (b) {
b.addEventListener("click", function () {
var scope = b.closest("[data-more-scope]") || b.closest("section") || b.parentNode;
var list = scope.querySelector("[data-more-list]");
if (scope.hasAttribute("data-clp") && !scope.classList.contains("open") && list.querySelector(".x")) { scope.classList.add("open"); return; }
if (scope.hasAttribute("data-clp")) scope.classList.add("open");
if (b.getAttribute("aria-busy")) return;
b.setAttribute("aria-busy", "true");
var unsk = skeleton(list, list.matches(".chars, .staff") ? 4 : 3);
fetch(b.dataset.more).then(function (r) {
var next = r.headers.get("x-next-page");
return r.text().then(function (html) {
unsk();
var tpl = document.createElement("template");
tpl.innerHTML = html;
var frag = tpl.content;
shimmer(frag);
list.append(frag);
if (next) { b.dataset.more = b.dataset.more.replace(/page=\d+/, "page=" + next); b.removeAttribute("aria-busy"); } else { b.remove(); }
});
}).catch(function () { unsk(); b.removeAttribute("aria-busy"); });
});
});

// Kechiktirib yuklash (`[data-lazy]`): ochilmagan tab ma'lumoti sahifa bilan kelmaydi — tab birinchi ochilganda
// shu ro'yxat shaklidagi shimmer ko'rsatiladi va ma'lumot fonda olinadi (sahifa tezroq ochiladi).
var lazyLoad = function (view) {
if (!view) return;
view.querySelectorAll("[data-lazy]").forEach(function (box) {
if (box.dataset.lazyDone) return;
box.dataset.lazyDone = "1";
var sk = "";
for (var i = 0; i < 4; i++) sk += '<div class="sk-cm" aria-hidden="true"><i class="sk sk-av"></i><span><i class="sk sk-l1"></i><i class="sk sk-l2"></i><i class="sk sk-l3"></i></span></div>';
box.innerHTML = sk;
fetch(box.dataset.lazy, { credentials: "same-origin" }).then(function (r) { return r.ok ? r.text() : Promise.reject(); }).then(function (html) {
box.innerHTML = html.trim() ? html : '<p class="cm-first muted">' + (box.dataset.lazyEmpty || "") + "</p>";
shimmer(box);
if (window.kvSocial) window.kvSocial();
}).catch(function () {
delete box.dataset.lazyDone;
box.innerHTML = '<p class="cm-first muted">' + (box.dataset.lazyError || "Yuklab boʻlmadi — tabni qayta oching.") + "</p>";
});
});
};

// Sahifa ko'rinishlari: Asosiy / Izohlar / Sharhlar / Taqrizlar / Forum. Manzil (#comments) bilan ochiladi; bo'limlar
// navigatsiyasi faqat "Asosiy" da ko'rinadi. Yangi ko'rinish tanlangan tab tomonidan suriladi.
var bar = document.querySelector("[data-tabbar]");
var views = Array.prototype.slice.call(document.querySelectorAll("[data-view]"));
var viewTabs = bar ? Array.prototype.slice.call(bar.querySelectorAll(".an-tab")) : [];
var viewIdx = function (key) { for (var i = 0; i < views.length; i++) if (views[i].dataset.view === key) return i; return -1; };
var curView = 0;
var showView = function (key, scroll) {
var to = viewIdx(key);
if (to < 0 || !bar) return false;
if (to !== curView) {
views.forEach(function (v, i) { v.hidden = i !== to; v.classList.toggle("is-on", i === to); v.classList.remove("from-r", "from-l"); });
// Ichidagi bo'limlar o'z "ko'tarilish" animatsiyasini qilmasin — tab bilan birga faqat bitta yonlama siljish
// (aks holda ikkisi qo'shilib, kontent burchakdan chiqayotgandek ko'rinardi)
views[to].querySelectorAll(".reveal").forEach(function (r) { r.classList.add("in", "no-rise"); });
if (!reduce) {
var vt = views[to];
vt.classList.add(to > curView ? "from-r" : "from-l");
// Surilish tugagach klass olinadi — konteyner endi kesilmaydi (pleyer nuri, telefonda chetma-chet pleyer)
vt.addEventListener("animationend", function done(e) { if (e.target !== vt) return; vt.classList.remove("from-r", "from-l"); vt.removeEventListener("animationend", done); });
}
viewTabs.forEach(function (t) { var on = t.dataset.viewGo === key; t.classList.toggle("is-on", on); t.setAttribute("aria-selected", on); });
var sub = bar.querySelector("[data-subnav]");
if (sub) sub.hidden = to !== 0;
curView = to;
// Yashirin bo'lganda o'lchab bo'lmagan narsalar (tavsif balandligi va h.k.) qayta hisoblansin
dispatchEvent(new Event("resize"));
}
lazyLoad(views[to]);
// Tab paneli yopishib turgan joydan pastda bo'lsak — ko'rinish boshiga
if (scroll) {
var top = views[to].getBoundingClientRect().top - bar.getBoundingClientRect().bottom - 16;
if (top < 0) scrollBy({ top: top, behavior: "instant" });
}
return true;
};
document.addEventListener("click", function (e) {
var g = e.target.closest("[data-view-go]");
if (!g || e.ctrlKey || e.metaKey || e.shiftKey) return;
if (!showView(g.dataset.viewGo, true)) return;
e.preventDefault();
var h = g.dataset.viewGo === "overview" ? location.pathname + location.search : "#" + g.dataset.viewGo;
history.replaceState(null, "", h);
});
var fromHash = function () {
var k = location.hash.slice(1);
if (viewIdx(k) >= 0) showView(k, true);
else if (k && document.getElementById(k)) {
// Ichidagi element (masalan `#post-12` — Postlar tabida): o'sha element turgan tab ochiladi
var el = document.getElementById(k);
for (var vi = 0; vi < views.length; vi++) if (views[vi].contains(el)) { showView(views[vi].dataset.view, false); if (vi > 0) setTimeout(function () { el.scrollIntoView({ block: "center" }); }, 60); break; }
}
};
addEventListener("hashchange", fromHash);
fromHash();

// Pastdan chiqadigan oynalar (telefon): pastga surib yopiladi — ilovalardagidek. Ichidagi ro'yxat tepada bo'lsagina
// (aks holda oddiy aylantirish); 90 px dan ko'p tortilsa — yopiladi, kamroq bo'lsa — joyiga qaytadi.
var swipeClose = function (el, isOpen, close) {
if (!el) return;
var y0 = null, dy = 0;
el.addEventListener("touchstart", function (e) {
if (!isOpen() || !matchMedia("(max-width: 1023px)").matches || e.touches.length > 1) return;
var sc = e.target.closest(".vp-list, .ep-lm, .ep-dlg-body, .rules-dlg-body, .ep-dr-list, .ep-notes-list");
if (sc && sc.scrollTop > 0) return;
y0 = e.touches[0].clientY; dy = 0;
}, { passive: true });
el.addEventListener("touchmove", function (e) {
if (y0 == null) return;
dy = Math.max(0, e.touches[0].clientY - y0);
if (!dy) return;
if (e.cancelable) e.preventDefault();
el.style.transition = "none";
el.style.transform = "translate3d(0, " + dy + "px, 0)";
}, { passive: false });
var end = function () {
if (y0 == null) return;
y0 = null;
el.style.transition = "";
el.style.transform = "";
if (dy > 90) close();
dy = 0;
};
el.addEventListener("touchend", end);
el.addEventListener("touchcancel", end);
};
// Pastdan chiqadigan oynalar ochiq qolgan bo'lsa — boshqa sahifaga o'tganda sahifa "qotib" qolmasin
if (window.kvPageSignal) window.kvPageSignal.addEventListener("abort", function () { document.documentElement.classList.remove("vp-open", "lm-on", "ep-dr-on", "ep-notes-on"); });
// ── Epizod sahifasi ────────────────────────────────────────────────────────────────────────────────────
// Epizodlar lentasi: joriy epizod o'rtada; sichqoncha g'ildiragi bilan yonga suriladi
var epStrip = document.querySelector("[data-ep-strip]");
if (epStrip) {
var epCur = epStrip.querySelector(".is-on");
if (epCur) epStrip.scrollLeft = epCur.offsetLeft - epStrip.clientWidth / 2 + epCur.offsetWidth / 2;
epStrip.addEventListener("wheel", function (e) {
if (Math.abs(e.deltaY) <= Math.abs(e.deltaX) || epStrip.scrollWidth <= epStrip.clientWidth) return;
e.preventDefault();
epStrip.scrollBy({ left: e.deltaY, behavior: "auto" });
}, { passive: false });
// Sichqoncha bilan ushlab surish (bosh sahifadagi lentalar kabi): qo'yib yuborilganda tezlik bo'yicha inersiya
// bilan sekinlashib to'xtaydi. Tortilgan bo'lsa — bosish epizodni ochmaydi. Barmoq bilan — oddiy surish
var sdDown = false, sdMoved = false, sdX = 0, sdL = 0, sdLastX = 0, sdLastT = 0, sdVel = 0, sdRaf = 0;
var sdStop = function () { if (sdRaf) cancelAnimationFrame(sdRaf); sdRaf = 0; };
epStrip.addEventListener("pointerdown", function (e) {
if (e.pointerType !== "mouse" || e.button !== 0) return;
sdStop();
sdDown = true; sdMoved = false; sdX = sdLastX = e.clientX; sdL = epStrip.scrollLeft; sdLastT = e.timeStamp; sdVel = 0;
});
epStrip.addEventListener("pointermove", function (e) {
if (!sdDown) return;
var dx = e.clientX - sdX;
if (!sdMoved && Math.abs(dx) > 5) { sdMoved = true; epStrip.classList.add("dragging"); epStrip.setPointerCapture(e.pointerId); }
if (!sdMoved) return;
var dt = e.timeStamp - sdLastT;
if (dt > 0) sdVel = 0.7 * ((sdLastX - e.clientX) / dt) + 0.3 * sdVel;
sdLastX = e.clientX; sdLastT = e.timeStamp;
epStrip.scrollLeft = sdL - dx;
});
var sdEnd = function (e) {
if (!sdDown) return;
sdDown = false;
if (!sdMoved) return;
epStrip.classList.remove("dragging");
if (e.timeStamp - sdLastT > 90 || reduce) return;
var v = sdVel * 16, last = performance.now();
var f = function (now) {
var k = Math.min(3, (now - last) / 16); last = now;
epStrip.scrollLeft += v * k;
v *= Math.pow(0.94, k);
sdRaf = Math.abs(v) > 0.4 ? requestAnimationFrame(f) : 0;
};
sdRaf = requestAnimationFrame(f);
};
epStrip.addEventListener("pointerup", sdEnd);
epStrip.addEventListener("pointercancel", sdEnd);
epStrip.addEventListener("wheel", sdStop, { passive: true });
epStrip.addEventListener("touchstart", sdStop, { passive: true });
epStrip.addEventListener("click", function (e) { if (sdMoved) { e.preventDefault(); e.stopPropagation(); sdMoved = false; } }, true);
epStrip.addEventListener("dragstart", function (e) { e.preventDefault(); });
}
// Barcha epizodlar — o'ngdan chiqadigan panel: qidiruv (raqam yoki nom) va tartib (boshidan / oxiridan)
var epDr = document.querySelector("[data-ep-drawer]");
if (epDr) {
var epList = epDr.querySelector("[data-ep-list]"), epQ = epDr.querySelector("[data-ep-q]"), epSort = epDr.querySelector("[data-ep-sort]");
var epEmpty = epDr.querySelector(".ep-dr-empty");
var epItems = Array.prototype.slice.call(epList.children);
var epOpen = function (on) {
document.documentElement.classList.toggle("ep-dr-on", on);
epDr.setAttribute("aria-hidden", on ? "false" : "true");
if (!on) return;
var c = epList.querySelector(".is-on");
if (c) epList.scrollTop = c.parentNode.offsetTop - epList.clientHeight / 2;
setTimeout(function () { epQ.focus({ preventScroll: true }); }, 200);
};
document.addEventListener("click", function (e) {
if (e.target.closest("[data-ep-open]")) return epOpen(true);
if (e.target.closest("[data-ep-close]")) return epOpen(false);
});
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && document.documentElement.classList.contains("ep-dr-on")) epOpen(false); });
epQ.addEventListener("input", function () {
var v = epQ.value.trim().toLowerCase(), n = 0;
epItems.forEach(function (li) {
var hit = !v || li.dataset.n === v || li.dataset.n.indexOf(v) === 0 || li.dataset.t.indexOf(v) >= 0;
li.hidden = !hit;
if (hit) n++;
});
epEmpty.hidden = n > 0;
});
epSort.addEventListener("click", function () {
var rev = epSort.getAttribute("aria-pressed") !== "true";
epSort.setAttribute("aria-pressed", rev ? "true" : "false");
epSort.querySelector("span").textContent = rev ? "Oxiridan" : "Boshidan";
epItems.slice().reverse().forEach(function (li) { epList.append(li); });
epItems.reverse();
epList.scrollTop = 0;
});
}
// Epizod izohlari — bo'limga yaqinlashganda yuklanadi
var epCm = document.querySelector(".ep-cm");
if (epCm) {
if (window.IntersectionObserver) {
var cmIo = new IntersectionObserver(function (es) { if (es[0].isIntersecting) { cmIo.disconnect(); lazyLoad(epCm); } }, { rootMargin: "600px 0px" });
cmIo.observe(epCm);
} else lazyLoad(epCm);
}
// Profil — sevimlilar: bitta qator; sig'magan bo'lsa "Barchasi" ko'rinadi va qolganini ochadi / yig'adi
var moreFit = function () {
document.querySelectorAll("[data-more-box]").forEach(function (box) {
var sec = box.closest(".prf-sec"), btn = sec && sec.querySelector("[data-more]");
if (!btn || !box.offsetWidth || sec.classList.contains("is-all")) return;
var first = box.firstElementChild, last = box.lastElementChild;
btn.hidden = !first || last.offsetTop === first.offsetTop && last.offsetHeight > 0;
});
};
document.querySelectorAll("[data-more]").forEach(function (btn) {
btn.addEventListener("click", function () {
var sec = btn.closest(".prf-sec"), on = sec.classList.toggle("is-all");
btn.firstElementChild.textContent = on ? "Yigʻish" : "Barchasi";
btn.setAttribute("aria-expanded", on ? "true" : "false");
});
});
if (document.querySelector("[data-more-box]")) {
moreFit();
addEventListener("resize", moreFit, { passive: true });
// Tab ochilganda (yashirin panelda o'lchab bo'lmaydi)
document.querySelectorAll(".prf-view").forEach(function (v) {
if ("MutationObserver" in window) new MutationObserver(function () { if (!v.hidden) setTimeout(moreFit, 50); }).observe(v, { attributes: true, attributeFilter: ["hidden"] });
});
}
// Franshiza sahifasi (`[data-fr]`): tur bo'yicha filtr, tavsifni ochish, foydalanuvchi ro'yxatidagi holatlar
var fr = document.querySelector("[data-fr]");
if (fr) {
var frItems = Array.prototype.slice.call(fr.querySelectorAll("[data-fr-id]"));
var frNames = {};
try { frNames = JSON.parse(fr.dataset.frNames || "{}"); } catch (e) {}
fr.querySelectorAll("[data-fr-f]").forEach(function (b) {
b.addEventListener("click", function () {
var k = b.dataset.frF, shown = 0;
fr.querySelectorAll("[data-fr-f]").forEach(function (x) { x.setAttribute("aria-pressed", x === b ? "true" : "false"); });
frItems.forEach(function (it) {
var on = !k || (k === "main" ? it.hasAttribute("data-fr-main") : it.dataset.frG === k);
it.hidden = !on;
if (on) { shown++; if (!reduce) it.animate([{ opacity: 0, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: "cubic-bezier(.22, 1, .36, 1)" }); }
});
var none = fr.querySelector("[data-fr-none]"); if (none) none.hidden = shown > 0;
});
});
var frDesc = fr.querySelector("[data-fr-desc]"), frMore = fr.querySelector("[data-fr-more]");
if (frDesc && frMore) {
frMore.hidden = frDesc.scrollHeight <= frDesc.clientHeight + 2;
frMore.addEventListener("click", function () { var open = frDesc.parentNode.classList.toggle("is-open"); frMore.textContent = open ? "Yigʻish" : "Toʻliq oʻqish"; });
}
// Ro'yxatdagi holat: kartada nomi, ko'rilganlari — yashil nuqta va "Siz ko'rgansiz N / jami"
var frPaint = function (lst) {
var done = 0, any = false;
frItems.forEach(function (it) {
var st = lst[it.dataset.frId] || "", el = it.querySelector("[data-fr-st]");
if (st) any = true;
if (st === "completed") done++;
it.classList.toggle("is-done", st === "completed");
if (el) { el.hidden = !st; el.innerHTML = st ? '<i class="ls-dot st-' + st + '"></i>' + (frNames[st] || "") : ""; }
});
var mine = fr.querySelector("[data-fr-mine]");
if (mine) { mine.hidden = !any; mine.querySelector("[data-fr-done]").textContent = done; }
};
if (window.kvListsState) frPaint(window.kvListsState);
document.addEventListener("kv:lists-state", function (e) { frPaint(e.detail || {}); });
}
// Franshizalar ro'yxati (`[data-frl]`): yozish bilan natijalar joyida yangilanadi
var frl = document.querySelector("[data-frl]");
if (frl) {
var frlIn = frl.querySelector("input[name=q]"), frlT = 0, frlSeq = 0;
var frlLoad = function () {
var q = frlIn.value.trim(), url = "/franchises" + (q ? "?q=" + encodeURIComponent(q) : ""), seq = ++frlSeq;
var res = document.getElementById("frl-res");
history.replaceState(history.state, "", url);
if (res) res.classList.add("is-loading");
fetch(url, { credentials: "same-origin", headers: { "x-fragment": "1" } }).then(function (r) { return r.text(); }).then(function (html) {
if (seq !== frlSeq) return;
var r = document.getElementById("frl-res"); if (!r) return;
r.innerHTML = html; r.classList.remove("is-loading");
}).catch(function () { var r = document.getElementById("frl-res"); if (r) r.classList.remove("is-loading"); });
};
frl.addEventListener("submit", function (e) { e.preventDefault(); clearTimeout(frlT); frlLoad(); });
frlIn.addEventListener("input", function () {
clearTimeout(frlT);
var n = frlIn.value.trim().length;
if (n === 1) return; // 2 harfdan qidiriladi
frlT = setTimeout(frlLoad, 300);
});
}
// Bildirishnomalar sahifasi (`[data-ntf-form]`): toifa, holat, tartib, qidiruv va sahifa — natijalar joyida
// almashadi (`X-Fragment`), manzil yangilanadi; "…" menyusi, hammasini o'chirish va sozlamalar oynasi
var nf = document.querySelector("[data-ntf-form]");
if (nf) {
var nfEl = nf.elements;
var nfSet = function (name, v) { if (nfEl[name]) nfEl[name].value = v; };
var nfSeq = 0;
var nfLoad = function (keepPage) {
if (!keepPage) nfSet("page", "1");
var p = new URLSearchParams(new FormData(nf));
[["cat", ""], ["q", ""], ["state", "all"], ["sort", "new"], ["page", "1"]].forEach(function (d) { if ((p.get(d[0]) || "") === d[1]) p.delete(d[0]); });
var url = (nf.getAttribute("action") || "/notifications") + (p.toString() ? "?" + p : "");
history.replaceState(history.state, "", url);
var res = nf.querySelector("#ntf-res"), seq = ++nfSeq;
if (res) res.classList.add("is-loading");
return fetch(url, { credentials: "same-origin", headers: { "x-fragment": "1" } }).then(function (r) { return r.text(); }).then(function (html) {
if (seq !== nfSeq) return;
var t = document.createElement("template");
t.innerHTML = html;
["#ntf-tabs", "#ntf-res"].forEach(function (id) { var n = t.content.querySelector(id), o = nf.querySelector(id); if (n && o) o.replaceWith(n); });
}).catch(function () { var r = nf.querySelector("#ntf-res"); if (r) r.classList.remove("is-loading"); });
};
window.kvNtfReload = nfLoad;
if (window.kvPageSignal) window.kvPageSignal.addEventListener("abort", function () { if (window.kvNtfReload === nfLoad) window.kvNtfReload = null; });
var nfMore = nf.querySelector(".ntf-more");
var nfState = nf.querySelector("[data-ntf-state]");
if (nfState && typeof Dropdown === "function") Dropdown(nfState);
nf.addEventListener("submit", function (e) { e.preventDefault(); nfLoad(); });
nf.addEventListener("change", function (e) {
var t = e.target;
if (t.matches("[data-ntf-state]")) { nfSet("state", t.value); nfLoad(); }
else if (t.name === "state" || t.name === "sort") { if (t.name === "state" && nfState) { nfState.value = t.value; nfState.dispatchEvent(new Event("change")); } nfLoad(); }
else if (t.matches("[data-ntf-pages]")) { nfSet("page", t.value); nfLoad(true); nf.scrollIntoView({ block: "start" }); }
});
var nfT = 0;
if (nfEl.q) nfEl.q.addEventListener("input", function () { clearTimeout(nfT); nfT = setTimeout(function () { nfLoad(); }, 280); });
var nfDlg = nf.querySelector("[data-ntf-dlg-set]");
var nfOpenSet = function () { if (nfDlg && !nfDlg.open) nfDlg.showModal(); };
nf.addEventListener("click", function (e) {
var a = e.target.closest("[data-ntf-cat]");
if (a) { e.preventDefault(); nfSet("cat", a.dataset.ntfCat); nfLoad(); return; }
var pg = e.target.closest("[data-ntf-page]");
if (pg) { e.preventDefault(); nfSet("page", pg.dataset.ntfPage); nfLoad(true); nf.scrollIntoView({ block: "start" }); return; }
var b = e.target.closest("button");
if (!b) return;
if (nfMore && nfMore.contains(b)) nfMore.open = false;
if (b.hasAttribute("data-ntf-sort-toggle")) {
var old = !(nfEl.sort && nfEl.sort.value === "old");
nfSet("sort", old ? "old" : "new");
b.lastChild.textContent = old ? "Avval yangilari" : "Avval eskilari";
nfLoad();
} else if (b.hasAttribute("data-ntf-clear")) {
if (!confirm("Barcha bildirishnomalar oʻchirilsinmi? Buni qaytarib boʻlmaydi.")) return;
post("/notifications/clear").then(function () { setBadge(0); nfLoad(); }).catch(function (er) { alert(er.message); });
} else if (b.hasAttribute("data-ntf-settings")) {
nfOpenSet();
} else if (b.hasAttribute("data-ntf-set-close")) {
nfDlg.close();
} else if (b.hasAttribute("data-ntf-set-save")) {
var muted = [];
nfDlg.querySelectorAll("[data-ntf-cat-on]").forEach(function (c) { if (!c.checked) muted.push(c.value); });
b.disabled = true;
post("/notifications/prefs", { muted: muted.join(",") }).then(function (j) { setBadge(j.unread); nfDlg.close(); nfLoad(); })
.catch(function (er) { alert(er.message); }).then(function () { b.disabled = false; });
}
});
if (nfDlg) nfDlg.addEventListener("click", function (e) { if (e.target === nfDlg) nfDlg.close(); });
document.addEventListener("click", function (e) { if (nfMore && nfMore.open && !nfMore.contains(e.target)) nfMore.open = false; });
if (location.hash === "#settings") nfOpenSet();
}

// Profil — anime ro'yxatlari (`[data-plist]`): ro'yxat, tur, janr, nom bo'yicha filtr va tartib — brauzerda;
// ko'rinish (ro'yxat / plitka) eslab qolinadi; tahrirlash rejimi: bir nechtasini tanlab holatini o'zgartirish
var pl = document.querySelector("[data-plist]");
if (pl) {
var plItems = pl.querySelector("[data-pl-items]"), plNone = pl.querySelector("[data-pl-none]");
var plState = { list: "all", format: "", genre: "", q: "", sort: "upd", order: "desc" };
// Telefon: filtr va tartib varag'i — pastdan chiqadi, fon yoki Esc bilan yopiladi
var plSheetBtn = pl.querySelector("[data-pl-sheet]");
var plSheet = function (on) {
pl.classList.toggle("sheet-open", on);
document.documentElement.classList.toggle("no-scroll", on);
if (plSheetBtn) plSheetBtn.setAttribute("aria-expanded", on ? "true" : "false");
};
if (plSheetBtn) plSheetBtn.addEventListener("click", function () { plSheet(!pl.classList.contains("sheet-open")); });
pl.querySelectorAll("[data-pl-sheet-close]").forEach(function (b) { b.addEventListener("click", function () { plSheet(false); }); });
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && pl.classList.contains("sheet-open")) plSheet(false); });
var plRows = function () { return Array.prototype.slice.call(plItems.children); };
var plMatch = function (r, list) {
var d = r.dataset;
if (list === "fav") return d.fav === "1";
return list === "all" ? !!d.status || d.fav === "1" : d.status === list;
};
var plCount = function () {
var rows = plRows();
pl.querySelectorAll("[data-pl-n]").forEach(function (b) { b.textContent = rows.filter(function (r) { return plMatch(r, b.dataset.plN); }).length; });
};
var plApply = function (animate) {
var rows = plRows(), q = plState.q, shown = [];
rows.forEach(function (r) {
var d = r.dataset;
var on = plMatch(r, plState.list) && (!plState.format || d.format === plState.format) && (!plState.genre || d.genres.indexOf("," + plState.genre + ",") >= 0) && (!q || d.title.indexOf(q) >= 0);
r.hidden = !on;
if (on) shown.push(r);
});
var k = plState.sort, dir = plState.order === "asc" ? 1 : -1;
shown.sort(function (a, b) {
if (k === "title") return a.dataset.title.localeCompare(b.dataset.title) * dir;
return ((+a.dataset[k] || 0) - (+b.dataset[k] || 0)) * dir;
});
shown.forEach(function (r) { plItems.append(r); });
if (plNone) plNone.hidden = shown.length > 0 || rows.length === 0;
if (animate && !reduce) shown.slice(0, 16).forEach(function (r, i) {
r.animate([{ opacity: 0, transform: "translate3d(0, 6px, 0)" }, { opacity: 1, transform: "none" }], { duration: 300, delay: i * 18, easing: "cubic-bezier(.22, 1, .36, 1)", fill: "backwards" });
});
};
// Tur va janr — saytning o'z ochiluvchi ro'yxati (katalogdagi kabi)
if (typeof Dropdown === "function") pl.querySelectorAll("select[data-pl-format], select[data-pl-genre]").forEach(function (sel) { Dropdown(sel); });
// Almashish: ro'yxat tez so'nadi, yangi tartibda kirib keladi (balandlik ushlab turiladi — sahifa sakramaydi)
var plSwap = function () {
if (reduce) return plApply();
var h = plItems.offsetHeight;
plItems.style.minHeight = h + "px";
plItems.getAnimations().forEach(function (x) { x.cancel(); });
var done = false, go = function () { if (done) return; done = true; plItems.getAnimations().forEach(function (x) { x.cancel(); }); plApply(true); setTimeout(function () { plItems.style.minHeight = ""; }, 380); };
plItems.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 110, easing: "ease-in", fill: "forwards" }).finished.then(go, go);
setTimeout(go, 160);
};
var plSeg = function (sel, btn) { pl.querySelectorAll(sel).forEach(function (b) { b.classList.toggle("is-on", b === btn); }); };
var plView = function (v) {
plItems.classList.toggle("is-grid", v === "grid"); plItems.classList.toggle("is-list", v !== "grid");
plSeg("[data-pl-view]", pl.querySelector('[data-pl-view="' + v + '"]'));
try { localStorage.setItem("kv-pl-view", v); } catch (e) {}
};
try { if (localStorage.getItem("kv-pl-view") === "grid") plView("grid"); } catch (e) {}
pl.addEventListener("click", function (e) {
var b = e.target.closest("[data-pl-list],[data-pl-view],[data-pl-order],[data-pl-edit],[data-pl-bulk-st]");
if (!b) return;
if (b.hasAttribute("data-pl-list")) { plState.list = b.dataset.plList; plSeg("[data-pl-list]", b); return plSwap(); }
if (b.hasAttribute("data-pl-view")) {
if (reduce) return plView(b.dataset.plView);
var v = b.dataset.plView;
plSeg("[data-pl-view]", b);
plItems.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 110, fill: "forwards" }).finished.then(function () {
plItems.getAnimations().forEach(function (x) { x.cancel(); }); plView(v); plApply(true);
}, function () { plView(v); });
return;
}
if (b.hasAttribute("data-pl-order")) { plState.order = b.dataset.plOrder; plSeg("[data-pl-order]", b); return plSwap(); }
if (b.hasAttribute("data-pl-edit")) {
var on = !pl.classList.contains("is-edit");
pl.classList.toggle("is-edit", on); b.setAttribute("aria-pressed", on ? "true" : "false");
b.querySelector("use").setAttribute("href", on ? "#i-x" : "#i-check");
if (!on) pl.querySelectorAll("[data-pl-pick]:checked").forEach(function (c) { c.checked = false; });
return plPicked();
}
// Tanlanganlarning holati bir yo'la
var st = b.dataset.plBulkSt, picked = Array.prototype.slice.call(pl.querySelectorAll("[data-pl-pick]:checked")).map(function (c) { return c.closest(".lst-row"); });
if (!picked.length) return;
b.disabled = true;
Promise.all(picked.map(function (r) { return post("/me/list", { id: r.dataset.id, status: st }).then(function () { plSet(r, st); }); }))
.then(function () { kvToast(st ? picked.length + " ta asar: " + b.textContent.trim() : picked.length + " ta asar olib tashlandi", "success"); })
.catch(function (err) { if (err.message !== "login") kvToast(err.message, "error"); })
.finally(function () { b.disabled = false; pl.querySelectorAll("[data-pl-pick]:checked").forEach(function (c) { c.checked = false; }); plPicked(); plCount(); plApply(); });
});
var plPicked = function () {
var n = pl.querySelectorAll("[data-pl-pick]:checked").length, bulk = pl.querySelector("[data-pl-bulk]");
if (!bulk) return;
bulk.hidden = !pl.classList.contains("is-edit");
bulk.classList.toggle("has-sel", n > 0);
bulk.querySelector("[data-pl-sel-n]").textContent = n;
};
pl.addEventListener("change", function (e) {
var t = e.target;
if (t.matches("[data-pl-format]")) plState.format = t.value;
else if (t.matches("[data-pl-genre]")) plState.genre = t.value;
else if (t.matches("[data-pl-sort]")) {
plState.sort = t.value;
// Nomi — alifbo tartibida (A–Z), qolganlari — yangisi/kattasi birinchi
plState.order = t.value === "title" ? "asc" : "desc";
plSeg("[data-pl-order]", pl.querySelector('[data-pl-order="' + plState.order + '"]'));
}
else if (t.matches("[data-pl-pick]")) return plPicked();
else return;
plSwap();
});
var plT = 0;
pl.addEventListener("input", function (e) {
if (!e.target.matches("[data-pl-q]")) return;
clearTimeout(plT);
plT = setTimeout(function () { plState.q = e.target.value.trim().toLowerCase(); plApply(); }, 120);
});
// Qatordagi holat o'zgarsa (menyu yoki tahrirlash) — qator va sonlar yangilanadi; ro'yxatdan chiqib, sevimli ham
// bo'lmasa — qator olib tashlanadi
var plSet = function (r, st) {
r.dataset.status = st || "";
var p = r.querySelector(".ls-pick"); if (p) { p.dataset.st = st || ""; listShow(p, st || ""); }
if (!st && r.dataset.fav !== "1") r.remove();
};
document.addEventListener("kv:list", function (e) {
var r = plItems.querySelector('.lst-row[data-id="' + e.detail.id + '"]');
if (!r) return;
plSet(r, e.detail.status); plCount(); plApply();
});
plApply();
}
// Profil tablari: manzildagi #kalit bilan ochiladi (`[data-tabs]` — belgi suriladi, panel joyida almashadi)
var prfTabs = document.querySelector(".prf-tabs");
if (prfTabs && location.hash) {
var ht = prfTabs.querySelector('[href="' + location.hash.replace(/"/g, "") + '"]');
if (ht && ht.getAttribute("aria-selected") !== "true") ht.click();
}
// Faollik grafigi (uPlot, `vendor/uplot.min.js` — faqat tab ochilganda yuklanadi): kunlik daqiqalar — silliq chiziq va
// urg'u rangidagi gradient, epizodlar — ingichka uzuq chiziq; ustiga kelinganda sana va qiymatlar; davr 7 / 30 / 90 kun
var chartBox = document.querySelector("[data-chart]");
if (chartBox) {
var chPf = chartBox.closest("[data-pf]") || document.documentElement;
var chRaw = [], chRange = 30, chPlot = null, chTip = chartBox.querySelector("[data-chart-tip]");
try { chRaw = JSON.parse(chartBox.dataset.chart) || []; } catch (e) {}
var chAcc = function (a) {
var cs = getComputedStyle(chPf), h = cs.getPropertyValue("--pf-h").trim() || "266", sat = cs.getPropertyValue("--pf-s").trim() || "45%";
return "hsla(" + h + ", " + sat + ", 62%, " + a + ")";
};
// Telefonda grafik pastroq, o'q yozuvlari siyrakroq
var chH = function () { return chartBox.clientWidth < 560 ? 200 : 260; };
var chDraw = function () {
if (!window.uPlot || !chartBox.offsetWidth) return;
var d = chRaw.slice(-chRange);
var data = [d.map(function (x) { return x[0]; }), d.map(function (x) { return x[1]; }), d.map(function (x) { return x[2]; })];
var muted = getComputedStyle(chartBox).getPropertyValue("--ch-ink").trim() || "rgba(150,150,150,.8)";
var grid = getComputedStyle(chartBox).getPropertyValue("--ch-grid").trim() || "rgba(150,150,150,.12)";
var axis = function (extra) {
var a = { stroke: muted, grid: { stroke: grid, width: 1 }, ticks: { show: false }, font: "11px 'DM Mono', monospace", gap: 8 };
for (var k in extra) a[k] = extra[k];
return a;
};
var spline = uPlot.paths && uPlot.paths.spline ? uPlot.paths.spline() : null;
var opts = {
width: chartBox.clientWidth, height: chH(), padding: [18, 6, 0, 0],
legend: { show: false },
cursor: { x: true, y: false, drag: { x: false, y: false }, points: { size: 9, width: 2, stroke: chAcc(1), fill: getComputedStyle(document.body).backgroundColor } },
scales: { x: { time: true }, y: { range: function (u, mn, mx) { return [0, Math.max(30, Math.ceil(mx * 1.2))]; } }, e: { range: function (u, mn, mx) { return [0, Math.max(4, mx * 1.6)]; } } },
axes: [
axis({ space: 64, values: function (u, vals) { return vals.map(function (v) { var t = new Date(v * 1000); return t.getDate() + "." + (t.getMonth() + 1 < 10 ? "0" : "") + (t.getMonth() + 1); }); } }),
axis({ size: chartBox.clientWidth < 560 ? 36 : 46, values: function (u, vals) { var narrow = chartBox.clientWidth < 560; return vals.map(function (v) { return v ? v + (narrow ? "" : " daq") : "0"; }); } })
],
series: [
{},
{ stroke: chAcc(1), width: 2.5, paths: spline, points: { show: false },
fill: function (u) { var g = u.ctx.createLinearGradient(0, u.bbox.top, 0, u.bbox.top + u.bbox.height); g.addColorStop(0, chAcc(.38)); g.addColorStop(1, chAcc(0)); return g; } },
{ scale: "e", stroke: muted, width: 1.5, dash: [4, 5], paths: spline, points: { show: false } }
],
hooks: { setCursor: [function (u) {
var i = u.cursor.idx;
if (i == null || data[0][i] == null) { chTip.classList.remove("on"); return; }
var t = new Date(data[0][i] * 1000);
chTip.innerHTML = "<b>" + data[1][i] + " sahifa</b><span>" + data[2][i] + " bob · " + t.toLocaleDateString("uz-UZ", { day: "numeric", month: "long" }) + "</span>";
var x = u.valToPos(data[0][i], "x") + u.bbox.left / devicePixelRatio;
chTip.style.setProperty("--x", Math.round(Math.min(Math.max(x, 70), chartBox.clientWidth - 70)) + "px");
chTip.classList.add("on");
}] }
};
if (chPlot) chPlot.destroy();
chPlot = new uPlot(opts, data, chartBox);
if (!reduce) chPlot.root.animate([{ opacity: 0, clipPath: "inset(0 100% 0 0)" }, { opacity: 1, clipPath: "inset(0 0 0 0)" }], { duration: 700, easing: "cubic-bezier(.22, 1, .36, 1)" });
};
var chReady = function () {
if (window.uPlot) return chDraw();
if (chartBox.dataset.loading) return;
chartBox.dataset.loading = "1";
var js = document.createElement("script");
js.src = chartBox.dataset.js; js.onload = chDraw;
document.head.append(js);
};
var chPanel = chartBox.closest("[role=tabpanel]");
if (chPanel && chPanel.hidden && "MutationObserver" in window) {
var chMo = new MutationObserver(function () { if (!chPanel.hidden) { chMo.disconnect(); setTimeout(chReady, 80); } });
chMo.observe(chPanel, { attributes: true, attributeFilter: ["hidden"] });
} else chReady();
var chRs = 0;
addEventListener("resize", function () { clearTimeout(chRs); chRs = setTimeout(function () { if (chPlot && chartBox.offsetWidth) chPlot.setSize({ width: chartBox.clientWidth, height: chH() }); }, 120); }, { passive: true });
document.querySelectorAll("[data-range]").forEach(function (b) {
b.addEventListener("click", function () {
document.querySelectorAll("[data-range]").forEach(function (x) { x.classList.toggle("is-on", x === b); });
chRange = +b.dataset.range;
chDraw();
});
});
}
// Muhokama (yangilik, studiya) — bo'limga yaqinlashganda yuklanadi; "Yangi / Mashhur" — ro'yxat joyida qayta olinadi
var nwCm = document.querySelector(".cm-disc");
if (nwCm) {
var nwList = nwCm.querySelector("[data-lazy]");
if (window.IntersectionObserver) {
var nwIo = new IntersectionObserver(function (es) { if (es[0].isIntersecting) { nwIo.disconnect(); lazyLoad(nwCm); } }, { rootMargin: "600px 0px" });
nwIo.observe(nwCm);
} else lazyLoad(nwCm);
nwCm.querySelectorAll("[data-cm-sort]").forEach(function (b) {
b.addEventListener("click", function () {
if (b.getAttribute("aria-pressed") === "true") return;
var sort = b.dataset.cmSort;
nwCm.querySelectorAll("[data-cm-sort]").forEach(function (x) { x.setAttribute("aria-pressed", x === b ? "true" : "false"); });
var u = new URL(nwList.dataset.lazy, location.href);
if (sort === "top") u.searchParams.set("sort", "top"); else u.searchParams.delete("sort");
nwList.dataset.lazy = u.pathname + u.search;
var more = nwCm.querySelector("[data-more]");
if (more) { var mu = new URL(more.dataset.more, location.href); mu.searchParams.set("page", "2"); if (sort === "top") mu.searchParams.set("sort", "top"); else mu.searchParams.delete("sort"); more.dataset.more = mu.pathname + mu.search; }
// Eski ro'yxat so'nadi, yangisi o'rnida (balandlik ushlab turiladi — sahifa sakramaydi)
nwList.style.minHeight = nwList.offsetHeight + "px";
var swap = function () { delete nwList.dataset.lazyDone; lazyLoad(nwCm); setTimeout(function () { nwList.style.minHeight = ""; }, 600); };
if (reduce) return swap();
nwList.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 140, easing: "ease-in", fill: "forwards" }).finished.then(function () {
nwList.getAnimations().forEach(function (x) { x.cancel(); });
swap();
nwList.animate([{ opacity: 0, transform: "translate3d(0, 6px, 0)" }, { opacity: 1, transform: "none" }], { duration: 320, easing: "cubic-bezier(.22, 1, .36, 1)" });
});
});
});
}
// Joyida almashadigan ro'yxat: `a[data-swap="#id"]` (filtr, tartib) sahifani qayta yuklamaydi — manzil parametri
// (`data-swap-key` = `data-swap-val`, standart qiymat — parametrsiz) almashadi, ro'yxat `X-Swap: 1` bilan olinadi:
// eskisi so'nadi, yangisi kirib keladi (balandlik ushlab turiladi). Guruhdagi tanlov va boshqa havolalar yangilanadi.
var swapUrl = function (a, from) {
var u = new URL(from || location.href);
var k = a.dataset.swapKey, v = a.dataset.swapVal;
if (a.hasAttribute("data-swap-default")) u.searchParams.delete(k); else u.searchParams.set(k, v);
u.searchParams.delete("page");
return u.pathname + u.search + u.hash;
};
var swapLinks = Array.prototype.slice.call(document.querySelectorAll("a[data-swap]"));
var swapSeq = 0;
swapLinks.forEach(function (a) {
a.addEventListener("click", function (e) {
if (e.metaKey || e.ctrlKey || e.shiftKey) return;
var box = document.querySelector(a.dataset.swap);
if (!box) return;
e.preventDefault();
var url = swapUrl(a);
var group = Array.prototype.slice.call(a.parentNode.querySelectorAll(":scope > a[data-swap]"));
group.forEach(function (x) {
var on = x === a;
x.classList.toggle("is-on", on);
if (x.hasAttribute("aria-selected")) x.setAttribute("aria-selected", on ? "true" : "false");
if (x.hasAttribute("aria-current") || on) { if (on) x.setAttribute("aria-current", "true"); else x.removeAttribute("aria-current"); }
});
if (url === location.pathname + location.search + location.hash) return;
history.replaceState(history.state, "", url);
swapLinks.forEach(function (x) { x.setAttribute("href", swapUrl(x)); });
var seq = ++swapSeq;
box.style.minHeight = box.offsetHeight + "px";
box.setAttribute("aria-busy", "true");
// So'nish tugashini kutadi, lekin ko'pi bilan 220 ms (fon tabida animatsiya to'xtab qolsa ham ro'yxat almashadi)
var out = reduce ? Promise.resolve() : Promise.race([
box.animate([{ opacity: 1 }, { opacity: .25 }], { duration: 160, easing: "ease-in", fill: "forwards" }).finished,
new Promise(function (r) { setTimeout(r, 220); })
]);
var got = fetch(url, { headers: { "x-swap": "1" }, credentials: "same-origin" }).then(function (r) { if (!r.ok) throw new Error(r.status); return r.text(); });
Promise.all([got, out]).then(function (res) {
if (seq !== swapSeq) return;
box.getAnimations().forEach(function (x) { x.cancel(); });
box.innerHTML = res[0];
box.removeAttribute("aria-busy");
if (window.kvShimmer) window.kvShimmer(box);
box.querySelectorAll("[data-infinite]").forEach(window.kvInfinite);
if (box.matches("[data-infinite]")) { box.kvInf = false; window.kvInfinite(box); }
if (!reduce) box.animate([{ opacity: 0, transform: "translate3d(0, 8px, 0)" }, { opacity: 1, transform: "none" }], { duration: 340, easing: "cubic-bezier(.22, 1, .36, 1)" });
setTimeout(function () { box.style.minHeight = ""; }, 400);
var top = box.getBoundingClientRect().top;
if (top < 0) scrollBy({ top: top - 120, behavior: reduce ? "auto" : "smooth" });
}).catch(function () { location.href = url; });
});
});
// Yangiliklar: toifa paneli birinchi ochilganda (yoki tab ustiga kelganda oldindan) olinadi; qidiruv formasi toifani biladi
var nwTabs = document.querySelector(".nw-tabs");
if (nwTabs) {
var nwLoad = function (panel) {
if (!panel || !panel.dataset.nwSrc || panel.kvLoading) return;
panel.kvLoading = true;
fetch(panel.dataset.nwSrc, { headers: { "x-news-panel": "1" }, credentials: "same-origin" }).then(function (r) { if (!r.ok) throw new Error(r.status); return r.text(); }).then(function (html) {
delete panel.dataset.nwSrc;
panel.innerHTML = html;
if (window.kvShimmer) window.kvShimmer(panel);
panel.querySelectorAll("[data-infinite]").forEach(window.kvInfinite);
}).catch(function () { panel.kvLoading = false; });
};
var nwPanel = function (t) { return t && document.getElementById(t.getAttribute("aria-controls")); };
nwTabs.addEventListener("pointerenter", function (e) { var t = e.target.closest && e.target.closest('[role="tab"]'); if (t) nwLoad(nwPanel(t)); }, true);
nwTabs.addEventListener("click", function (e) {
var t = e.target.closest('[role="tab"]');
if (!t) return;
nwLoad(nwPanel(t));
var form = document.querySelector(".nw-search"), hid = form && form.querySelector('input[name="category"]');
var cat = new URL(t.href, location.href).searchParams.get("category");
if (!form) return;
if (cat) { if (!hid) { hid = document.createElement("input"); hid.type = "hidden"; hid.name = "category"; form.append(hid); } hid.value = cat; } else if (hid) hid.remove();
});
}
// "Qoidalar" oynasi (fon bosilsa ham yopiladi)
var rulesDlg = document.querySelector("dialog[data-rules]");
if (rulesDlg) {
swipeClose(rulesDlg, function () { return rulesDlg.open; }, function () { dlgClose(rulesDlg); });
document.addEventListener("click", function (e) {
if (e.target.closest("[data-rules-open]")) { rulesDlg.showModal(); rulesDlg.querySelector(".rules-dlg-body").scrollTop = 0; return; }
if (e.target.closest("[data-rules-close]") || e.target === rulesDlg) dlgClose(rulesDlg);
});
}

// Ovoz paneli: saralash (odatiy / mashhurlik — obunachilar / nomi); yaponcha original doim oxirida
var vpSort = document.querySelector("[data-vp-sort]");
if (vpSort) {
var vpMenu = document.querySelector("[data-vp-sortm]"), vpList = document.querySelector('[data-vp="voice"]');
var vpOpen = function (on) { vpMenu.hidden = !on; vpSort.setAttribute("aria-expanded", on ? "true" : "false"); };
vpSort.addEventListener("click", function () { vpOpen(vpMenu.hidden); });
document.addEventListener("pointerdown", function (e) { if (!vpMenu.hidden && !e.target.closest(".vp-sort")) vpOpen(false); });
vpMenu.addEventListener("click", function (e) {
var b = e.target.closest("[data-vp-order]");
if (!b) return;
var k = b.dataset.vpOrder;
[].forEach.call(vpMenu.querySelectorAll("[data-vp-order]"), function (x) { x.classList.toggle("is-on", x === b); });
var items = [].slice.call(vpList.children);
items.sort(function (a, c) {
if (a.classList.contains("is-ja") !== c.classList.contains("is-ja")) return a.classList.contains("is-ja") ? 1 : -1;
if (k === "popular") return (+c.dataset.subs || 0) - (+a.dataset.subs || 0);
if (k === "name") return (a.dataset.name || "").localeCompare(c.dataset.name || "", "uz");
return +a.dataset.i - +c.dataset.i;
});
items.forEach(function (x) { vpList.append(x); });
vpOpen(false);
});
}
// "Ulashish": telefonda tizim oynasi, bo'lmasa — havola nusxalanadi
document.addEventListener("click", function (e) {
var sh = e.target.closest && e.target.closest("[data-share]");
if (!sh) return;
// `data-share-url` — boshqa manzil (masalan bitta post), bo'lmasa — shu sahifa
var url = sh.dataset.shareUrl ? new URL(sh.dataset.shareUrl, location.origin).href : location.origin + location.pathname;
if (navigator.share) { navigator.share({ title: document.title, url: url }).catch(function () {}); return; }
if (navigator.clipboard) navigator.clipboard.writeText(url).then(function () { if (window.kvToast) kvToast("Havola nusxalandi"); }, function () {});
});
// Telefon: ovoz paneli — pastdan chiqadigan oyna; pleyer ostidagi tugmada tanlangan ovoz nomi
var vpBox = document.querySelector("[data-kp-voices]"), vpCur = document.querySelector("[data-vp-current]");
if (vpBox && vpCur) {
var vpPaint = function () {
var on = vpBox.querySelector("[data-voice].is-on"), id = null;
if (!on) { try { id = localStorage.getItem(vpBox.dataset.key); } catch (e) {} on = id && vpBox.querySelector('[data-voice="' + id.replace(/"/g, "") + '"]'); }
vpCur.textContent = on ? on.dataset.name : "Ovozni tanlang";
};
var vpSheet = function (on) { document.documentElement.classList.toggle("vp-open", on); };
swipeClose(vpBox, function () { return document.documentElement.classList.contains("vp-open"); }, function () { vpSheet(false); });
vpPaint();
document.addEventListener("click", function (e) {
if (e.target.closest("[data-vp-open]")) return vpSheet(true);
if (e.target.closest("[data-ep-close]")) return vpSheet(false);
if (e.target.closest("[data-voice],[data-sub]") && vpBox.contains(e.target)) setTimeout(function () { vpPaint(); vpSheet(false); }, 0);
});
}
// "Ko'rildi" — shu qurilmada (`kv-seen`: epizod id'lari)
var vpSeen = document.querySelector("[data-vp-seen]");
if (vpSeen) {
var seenList = function () { try { var x = JSON.parse(localStorage.getItem("kv-seen") || "[]"); return Array.isArray(x) ? x : []; } catch (e) { return []; } };
var seenPaint = function (on) {
vpSeen.setAttribute("aria-pressed", on ? "true" : "false");
vpSeen.classList.toggle("is-on", on);
vpSeen.querySelector("span").textContent = on ? "Koʻrildi" : "Koʻrildi deb belgilash";
};
var seenId = +vpSeen.dataset.vpSeen;
seenPaint(seenList().indexOf(seenId) >= 0);
vpSeen.addEventListener("click", function () {
var l = seenList(), i = l.indexOf(seenId), on = i < 0;
if (on) l.unshift(seenId); else l.splice(i, 1);
try { localStorage.setItem("kv-seen", JSON.stringify(l.slice(0, 5000))); } catch (e) {}
seenPaint(on);
});
}
// Yon panellar (barcha epizodlar, eslatmalar) uchun umumiy fon
var sideOpen = function (cls, on) { document.documentElement.classList.toggle(cls, on); };
// Eslatmalar: vaqt (pleyerdagi joriy joy) va matn, shu qurilmada (`kv-notes-<epizod>`)
var notes = document.querySelector("[data-notes]");
if (notes) {
var nList = notes.querySelector("[data-notes-list]"), nKey = notes.dataset.notes;
var vid = function () { return document.querySelector(".kp-video"); };
var mmss = function (t) { t = Math.max(0, Math.floor(t || 0)); var m = Math.floor(t / 60), s2 = t % 60; return (m < 10 ? "0" : "") + m + ":" + (s2 < 10 ? "0" : "") + s2; };
var secs = function (v) { var p = String(v).split(":").map(Number); return p.length === 2 && !isNaN(p[0]) && !isNaN(p[1]) ? p[0] * 60 + p[1] : 0; };
var card = function (n) {
var el = document.createElement("div");
el.className = "ep-note";
el.innerHTML = '<div class="ep-note-h"><button type="button" class="ep-note-t" data-note-go title="Shu joyga oʻtish">' +
'<svg class="i i-4" aria-hidden="true"><use href="#i-play"></use></svg><b>Vaqt:</b></button><input class="ep-note-tc" value="' + mmss(n.t) + '" aria-label="Vaqt (mm:ss)" maxlength="8">' +
'<button type="button" class="ep-note-del" data-note-del aria-label="Oʻchirish"><svg class="i i-4" aria-hidden="true"><use href="#i-x"></use></svg></button></div>' +
'<textarea maxlength="200" rows="3" placeholder="Eslatma matni"></textarea><span class="ep-note-c">0 / 200</span>';
var ta = el.querySelector("textarea"), c = el.querySelector(".ep-note-c");
ta.value = n.text || "";
c.textContent = ta.value.length + " / 200";
ta.addEventListener("input", function () { c.textContent = ta.value.length + " / 200"; });
return el;
};
var load = function () { try { var x = JSON.parse(localStorage.getItem(nKey) || "[]"); return Array.isArray(x) ? x : []; } catch (e) { return []; } };
var render = function () {
nList.innerHTML = "";
var l = load();
if (!l.length) l = [{ t: vid() ? vid().currentTime : 0, text: "" }];
l.forEach(function (n) { nList.append(card(n)); });
};
var nOpen = function (on) {
if (on) render();
sideOpen("ep-notes-on", on);
notes.setAttribute("aria-hidden", on ? "false" : "true");
};
document.addEventListener("click", function (e) {
if (e.target.closest("[data-notes-open]")) return nOpen(true);
if (e.target.closest("[data-notes-close]") || (e.target.closest("[data-ep-close]") && document.documentElement.classList.contains("ep-notes-on"))) return nOpen(false);
});
notes.addEventListener("click", function (e) {
if (e.target.closest("[data-notes-add]")) { var c = card({ t: vid() ? vid().currentTime : 0, text: "" }); nList.append(c); c.querySelector("textarea").focus(); return; }
var del = e.target.closest("[data-note-del]");
if (del) { del.closest(".ep-note").remove(); return; }
var go = e.target.closest("[data-note-go]");
if (go) { var v = vid(); if (v && !v.hidden) { v.currentTime = secs(go.parentNode.querySelector(".ep-note-tc").value); } return; }
if (e.target.closest("[data-notes-save]")) {
var out = [].map.call(nList.querySelectorAll(".ep-note"), function (x) { return { t: secs(x.querySelector(".ep-note-tc").value), text: x.querySelector("textarea").value.trim() }; })
.filter(function (n) { return n.text; }).sort(function (a, b) { return a.t - b.t; });
try { localStorage.setItem(nKey, JSON.stringify(out)); } catch (err) {}
if (window.kvToast) kvToast(out.length ? "Eslatmalar saqlandi" : "Eslatmalar oʻchirildi");
nOpen(false);
}
});
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && document.documentElement.classList.contains("ep-notes-on")) nOpen(false); });
}
// Oynani yumshoq yopish (telefonda pastga tushib ketadi)
var dlgClose = function (d) {
if (!d.open || d.classList.contains("is-closing")) return;
d.classList.add("is-closing");
setTimeout(function () { d.classList.remove("is-closing"); d.close(); }, reduce ? 0 : 260);
};
// Bildirishnomalar oynasi: qaysi ovoz/subtitr bilan chiqqanda xabar berilsin (shu qurilmada)
var nDlg = document.querySelector("dialog[data-ntf-dlg]");
if (nDlg) {
var nk = nDlg.dataset.key, ntfBtn = document.querySelector("[data-ntf-open]");
var nGet = function () { try { var x = JSON.parse(localStorage.getItem(nk) || "[]"); return Array.isArray(x) ? x : []; } catch (e) { return []; } };
var nPaint = function () { if (ntfBtn) ntfBtn.classList.toggle("is-on", nGet().length > 0); };
nPaint();
document.addEventListener("click", function (e) {
if (e.target.closest("[data-ntf-open]")) {
var on = nGet();
[].forEach.call(nDlg.querySelectorAll("input[type=checkbox]"), function (i) { i.checked = on.indexOf(i.value) >= 0; });
nDlg.showModal();
return;
}
if (nDlg.open && (e.target.closest("[data-dlg-close]") || e.target === nDlg)) return dlgClose(nDlg);
if (e.target.closest("[data-ntf-save]")) {
var v = [].filter.call(nDlg.querySelectorAll("input[type=checkbox]"), function (i) { return i.checked; }).map(function (i) { return i.value; });
try { localStorage.setItem(nk, JSON.stringify(v)); } catch (err) {}
nPaint();
dlgClose(nDlg);
if (window.kvToast) kvToast(v.length ? "Bildirishnomalar yoqildi" : "Bildirishnomalar oʻchirildi");
}
});
swipeClose(nDlg, function () { return nDlg.open; }, function () { dlgClose(nDlg); });
// "Istalgan" belgilansa — qolganlari olinadi (va aksincha)
nDlg.addEventListener("change", function (e) {
var i = e.target, g = i.value.split(":")[0];
if (!i.checked) return;
[].forEach.call(nDlg.querySelectorAll('input[value^="' + g + ':"]'), function (x) {
if (x !== i && (i.value === g + ":any" || x.value === g + ":any")) x.checked = false;
});
});
}
// Ro'yxatlar: holat (ko'ryapman, rejada, …), o'z papkalari, kalendar va xabar sozlamalari. Kirgan bo'lsa —
// "saqlanganlar" bilan sinxron (sayt bazasi), holat va papkalar hozircha shu qurilmada.
var acts = document.querySelector("[data-ep-acts]");
if (acts) {
var tid = acts.dataset.epActs, lm = acts.querySelector("[data-lists-menu]"), lItems = acts.querySelector("[data-lists-items]");
var lLabel = acts.querySelector("[data-lists-label]"), lMark = acts.querySelector('[data-mark^="saved:"]');
var LK = "kv-list-" + tid, FK = "kv-folders", OK = "kv-list-opt-" + tid;
var lsGet = function (k, d) { try { var x = JSON.parse(localStorage.getItem(k)); return x == null ? d : x; } catch (e) { return d; } };
var lsSet = function (k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch (e) {} };
var folders = function () { var f = lsGet(FK, []); return Array.isArray(f) ? f : []; };
var paintFolders = function () {
[].forEach.call(lItems.querySelectorAll(".is-folder"), function (x) { x.remove(); });
folders().forEach(function (f) {
var b = document.createElement("button");
b.type = "button"; b.className = "ep-lm-i is-folder"; b.dataset.list = "f:" + f;
b.innerHTML = "<span></span>" + '<svg class="i i-4" aria-hidden="true"><use href="#i-check"></use></svg>';
b.querySelector("span").textContent = f;
lItems.append(b);
});
};
var paint = function () {
var cur = lsGet(LK, null);
[].forEach.call(lItems.querySelectorAll("[data-list]"), function (b) { b.classList.toggle("is-on", b.dataset.list === cur); });
var on = cur && lItems.querySelector('[data-list="' + cur.replace(/"/g, "") + '"]');
lLabel.textContent = on ? on.querySelector("span").textContent : "Roʻyxatga qoʻshish";
acts.querySelector(".ep-lists").classList.toggle("is-on", !!on);
var o = lsGet(OK, {});
[].forEach.call(lm.querySelectorAll("[data-lists-opt]"), function (i) { i.checked = !!o[i.dataset.listsOpt]; });
};
var lOpen = function (on) {
lm.classList.toggle("is-open", on);
document.documentElement.classList.toggle("lm-on", on);
[].forEach.call(acts.querySelectorAll("[data-lists-toggle]"), function (b) { b.setAttribute("aria-expanded", on ? "true" : "false"); });
};
paintFolders();
paint();
// Telefonda menyu pastdan chiqadi — sahifa darajasiga ko'chiriladi (bosh qism o'z qatlamida, yopishqoq tablar
// ostida qolib ketmasin)
if (matchMedia("(max-width: 1023px)").matches) {
document.body.append(lm);
// Sahifadan chiqilganda (SPA) — olib tashlanadi, ochiq holat ham
if (window.kvPageSignal) window.kvPageSignal.addEventListener("abort", function () { lm.remove(); document.documentElement.classList.remove("lm-on"); });
}
swipeClose(lm, function () { return lm.classList.contains("is-open"); }, function () { lOpen(false); });
var lClick = function (e) {
if (e.target.closest("[data-lists-toggle]")) return lOpen(!lm.classList.contains("is-open"));
var b = e.target.closest("[data-list]");
if (!b) return;
var cur = lsGet(LK, null), next = cur === b.dataset.list ? null : b.dataset.list;
lsSet(LK, next);
var signedIn = document.documentElement.classList.contains("is-in");
// Kirgan bo'lsa holat (ko'ryapman, rejada…) bazaga yoziladi — profildagi "Animelar" shu; papkalar va "Sevimli" —
// hozircha shu qurilmada (saqlanganlar bilan sinxron)
var isStatus = function (k) { return !!k && LIST_ST.indexOf(k) >= 0; };
if (signedIn && (isStatus(next) || isStatus(cur))) {
var st = isStatus(next) ? next : "";
post("/me/list", { id: tid, status: st }).then(function () {
if (lMark) pressed(lMark, st === "planned");
document.querySelectorAll('.ls-pick[data-list="' + tid + '"]').forEach(function (x) { listShow(x, st); });
}).catch(function (err) { lsSet(LK, cur); paint(); if (err.message !== "login") kvToast(err.message, "error"); });
} else if (signedIn && lMark && (lMark.getAttribute("aria-pressed") === "true") !== !!next) lMark.click();
paint();
lOpen(false);
};
// Holatlar (sayt bazasida saqlanadiganlari)
var LIST_ST = ["watching", "planned", "completed", "rewatching", "on_hold", "dropped"];
// Bazadagi holat (kirgan bo'lsa) — menyuda ham; boshqa tugmada (kompyuterdagi "Ro'yxatga") o'zgarsa — shu yerda ham
document.addEventListener("kv:lists-state", function (e) {
var st = e.detail[tid], cur = lsGet(LK, null);
if (st && st !== cur) { lsSet(LK, st); paint(); }
else if (!st && LIST_ST.indexOf(cur) >= 0) { lsSet(LK, null); paint(); }
});
document.addEventListener("kv:list", function (e) { if (String(e.detail.id) === String(tid)) { lsSet(LK, e.detail.status || null); paint(); } });
acts.addEventListener("click", lClick);
lm.addEventListener("click", lClick);
lm.addEventListener("change", function (e) {
var i = e.target.closest("[data-lists-opt]");
if (!i) return;
var o = lsGet(OK, {});
o[i.dataset.listsOpt] = i.checked;
lsSet(OK, o);
});
lm.querySelector("[data-lists-new]").addEventListener("submit", function (e) {
e.preventDefault();
var inp = e.target.querySelector("input"), name = inp.value.trim();
if (!name) return inp.focus();
var f = folders();
if (f.indexOf(name) < 0) { f.push(name); lsSet(FK, f.slice(0, 30)); }
inp.value = "";
paintFolders();
paint();
});
document.addEventListener("pointerdown", function (e) { if (lm.classList.contains("is-open") && !e.target.closest(".ep-lists, .ep-lm")) lOpen(false); });
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && lm.classList.contains("is-open")) lOpen(false); });
}
document.addEventListener("click", function (e) {
// Javoblarni yuklash (20 tadan, "Yana javoblar" bilan), keyin ko'rsatish/yashirish
var r = e.target.closest("[data-replies]");
if (r) {
var thread = r.closest(".cm").querySelector(".cm-thread");
if (r.dataset.loaded) { thread.hidden = !thread.hidden; r.classList.toggle("is-open", !thread.hidden); return; }
r.dataset.loaded = "1";
thread.hidden = false;
loadReplies(thread, r.dataset.replies, 1).then(function () { r.classList.add("is-open"); }, function () { delete r.dataset.loaded; });
return;
}
var mr = e.target.closest("[data-more-replies]");
if (mr) { var th0 = mr.closest(".cm-thread"); var u0 = mr.dataset.moreReplies; var p0 = +mr.dataset.page; mr.remove(); loadReplies(th0, u0, p0); return; }
// Javob yozish: izoh ostida forma (javobga javob ham — o'sha izoh ostida, matn boshida @username)
var rp = e.target.closest("[data-reply]");
if (rp) {
var inThread = rp.closest(".cm-thread");
var rootCm = inThread ? inThread.closest(".cm") : rp.closest(".cm");
var th = rootCm.querySelector(".cm-thread");
var old = th.querySelector(":scope > .composer");
if (old && !rp.dataset.replyTo) { old.remove(); return; }
if (old) old.remove();
var c = document.querySelector('[data-view="comments"] form[data-compose]') || document.querySelector("form[data-compose]");
if (!c) return;
var f = c.cloneNode(true);
var sp = f.querySelector(".score-pick"); if (sp) sp.remove();
var u = new URL(rp.dataset.reply, location.href);
f.setAttribute("action", u.pathname);
var hid = document.createElement("input"); hid.type = "hidden"; hid.name = "parent"; hid.value = u.searchParams.get("parent");
f.append(hid);
var ra = f.querySelector(".rte-area");
ra.innerHTML = rp.dataset.replyTo ? "<b>@" + escHtml(rp.dataset.replyTo) + "</b>&nbsp;" : "";
ra.dataset.placeholder = "Javobingiz…";
f.classList.add("composer-reply");
th.hidden = false; th.append(f);
var box = f.querySelector("[data-rich]"); if (box) rteSync(box);
ra.focus();
// Kursor matn oxiriga
var rg = document.createRange(); rg.selectNodeContents(ra); rg.collapse(false); var sl = getSelection(); sl.removeAllRanges(); sl.addRange(rg);
}
});

// Treylerlar va epizodlar — umumiy pleyerda (`player.js`, pastda): AV1 bo'lmasa YouTube nusxasi, kirish talabi o'sha yerda

// Bo'limlar navigatsiyasi: yuqori chegaradan o'tgan oxirgi bo'lim belgilanadi (tepada — birinchisi), kadrda bir marta
var subnav = document.querySelector("[data-subnav]");
if (subnav) {
var navLinks = Array.prototype.slice.call(subnav.querySelectorAll("a"));
var targets = navLinks.map(function (a) { return document.getElementById(a.getAttribute("href").slice(1)); });
var current = null, ticking = false;
var mark = function () {
ticking = false;
var idx = 0;
// Yashirin bo'lim (telefonda ko'rsatilmaydiganlar) hisobga olinmaydi: aks holda uning `top`i 0 bo'lib belgi sakraydi
for (var i = 0; i < targets.length; i++) if (targets[i] && targets[i].offsetParent && targets[i].getBoundingClientRect().top < 170) idx = i;
if (navLinks[idx] === current) return;
if (current) current.classList.remove("is-on");
current = navLinks[idx];
current.classList.add("is-on");
subnav.scrollTo({ left: current.offsetLeft - 16, behavior: "smooth" });
};
addEventListener("scroll", function () { if (!ticking) { ticking = true; requestAnimationFrame(mark); } }, { passive: true });
mark();
}

// Promo: 5 s da keyingi bo'lim (sahifa ko'rinmasa yoki sichqoncha ustida bo'lsa — kutadi)
var promo = document.querySelector("[data-promo]");
if (promo && !reduce) {
var slides = promo.querySelectorAll(".promo-slide");
var pdots = promo.querySelectorAll(".promo-dots i");
var at = 0, over = false;
promo.addEventListener("mouseenter", function () { over = true; });
promo.addEventListener("mouseleave", function () { over = false; });
setInterval(function () {
if (document.hidden || over) return;
slides[at].classList.remove("is-active");
slides[at].querySelector(".promo-cta").setAttribute("tabindex", "-1");
pdots[at].classList.remove("is-on");
at = (at + 1) % slides.length;
slides[at].classList.add("is-active");
slides[at].querySelector(".promo-cta").removeAttribute("tabindex");
pdots[at].classList.add("is-on");
}, 5000);
}

// Yosh tasdiqlash formasi: kun/oy/yil — sayt ro'yxati; yuborishda bo'sh maydon va rozilik belgisi ko'rsatiladi
var gateForm = document.querySelector(".gate-form");
if (gateForm) {
var dds = Array.prototype.map.call(gateForm.querySelectorAll("select[data-dd]"), function (s) { return { sel: s, dd: Dropdown(s) }; });
gateForm.noValidate = true;
gateForm.addEventListener("submit", function (e) {
var bad = dds.filter(function (x) { return !x.sel.value; });
dds.forEach(function (x) { x.dd.box.classList.toggle("invalid", !x.sel.value); });
var agree = gateForm.querySelector('input[name="rozilik"]');
agree.closest(".gate-check").classList.toggle("invalid", !agree.checked);
if (bad.length || !agree.checked) {
e.preventDefault();
if (bad.length) bad[0].dd.open(true); else agree.focus();
}
});
gateForm.addEventListener("change", function (e) { var c = e.target.closest(".gate-check"); if (c) c.classList.remove("invalid"); });
}

// ── Katalog ────────────────────────────────────────────────────────────────
// Forma oddiy GET (JS'siz ham ishlaydi). Bu yerda: o'zgarish darhol qo'llanadi (natijalar bo'lak bo'lib almashadi,
// manzil yangilanadi), janr/teg uch holatli, teg qidiruvi, telefonda pastdan chiqadigan panel, sahifalash.
var ct = document.querySelector("[data-catalog]");
if (ct) {
// Bir xil "pult" — katalog va fandublar ro'yxati (`action` — qaysi sahifa); fandublarda filtrlar ustuni yo'q
var ctBase = ct.getAttribute("action") || "/catalog";
var res = ct.querySelector("[data-ct-results]");
var totalEl = ct.querySelector("[data-ct-total]");
var badge = ct.querySelector("[data-ct-badge]");
var applyN = ct.querySelector(".ct-apply-n");
var openBtn = ct.querySelector("[data-ct-open]");
var timer = 0, ctrl = null;
var fmtNum = function (n) { return Number(n).toLocaleString("uz-UZ").replace(/,/g, " "); };
var query = function (page) {
var p = new URLSearchParams();
new FormData(ct).forEach(function (v, k) {
v = String(v).trim();
// Standart tartib (ro'yxatdagi birinchisi) manzilga yozilmaydi
if (!v || (k === "score" && v === "0") || (k === "sort" && ct.elements.sort && v === ct.elements.sort.options[0].value)) return;
p.append(k, v);
});
if (page > 1) p.set("page", page);
return p.toString();
};
var load = function (page, push, toTop) {
clearTimeout(timer);
var q = query(page || 1);
var url = ctBase + (q ? "?" + q : "");
history[push ? "pushState" : "replaceState"](push ? Object.assign({}, history.state, { d: depth() + 1 }) : history.state, "", url);
spaCurrent = location.pathname + location.search;
if (ctrl) ctrl.abort();
ctrl = "AbortController" in window ? new AbortController() : null;
var slow = setTimeout(function () { res.classList.add("busy"); }, 120);
fetch(url, { headers: { "x-fragment": "1" }, signal: ctrl ? ctrl.signal : undefined }).then(function (r) {
var total = r.headers.get("x-total"), active = r.headers.get("x-active");
return r.text().then(function (html) {
clearTimeout(slow);
var tpl = document.createElement("template"); tpl.innerHTML = html;
shimmer(tpl.content);
res.replaceChildren(tpl.content);
moreGen++; moreBusy = false; watchMore();
res.classList.remove("busy");
if (total !== null) { if (totalEl) totalEl.textContent = fmtNum(total); if (applyN) applyN.textContent = " (" + fmtNum(total) + ")"; }
sums();
if (active !== null && badge) { badge.textContent = active; badge.hidden = active === "0"; }
if (toTop) { var top = res.getBoundingClientRect().top - 90; if (top < 0) scrollBy({ top: top, behavior: reduce ? "instant" : "smooth" }); }
});
}).catch(function (e) { clearTimeout(slow); if (!e || e.name !== "AbortError") res.classList.remove("busy"); });
};
var later = function (ms) { clearTimeout(timer); timer = setTimeout(function () { load(1); }, ms); };
// Ochiladigan ro'yxat qatorlaridagi son ("Har qanday" / "3 ta")
var sums = function () {
ct.querySelectorAll("[data-ct-sum]").forEach(function (s) {
var box = ct.querySelector('[data-ct-sub="' + s.dataset.ctSum + '"]');
var n = box ? box.querySelectorAll("input[type=checkbox]:checked").length : 0;
s.textContent = n ? n + " ta" : "Har qanday";
s.classList.toggle("is-on", n > 0);
});
};
sums();
ct.addEventListener("change", sums);
// Filtrlar ustunidagi ro'yxatlar: o'ngdan suriladi, "Orqaga" — qaytadi
var side = ct.querySelector(".ct-side");
var openSub = function (key) {
ct.querySelectorAll("[data-ct-sub]").forEach(function (p) { p.classList.toggle("is-on", p.dataset.ctSub === key); });
side.classList.toggle("sub-open", !!key);
var p = key && ct.querySelector('[data-ct-sub="' + key + '"]');
if (p) { var b = p.querySelector(".ct-sub-body"); if (b) b.scrollTop = 0; var q = p.querySelector("[data-ct-filter], [data-ct-tag-q]"); if (q && desktop.matches) setTimeout(function () { q.focus({ preventScroll: true }); }, 280); }
};
ct.addEventListener("click", function (e) {
var o = e.target.closest("[data-ct-sub-open]");
if (o) return openSub(o.dataset.ctSubOpen);
if (e.target.closest("[data-ct-back]")) return openSub(null);
var c = e.target.closest("[data-ct-sub-clear]");
if (c) {
var box = ct.querySelector('[data-ct-sub="' + c.dataset.ctSubClear + '"]');
box.querySelectorAll("input[type=checkbox]:checked").forEach(function (el) {
el.checked = false; var t = el.closest(".chip-f.tri"); if (t) { el.name = t.dataset.tri; if (t.querySelector("[data-tag-rm]")) t.remove(); }
});
sums(); return later(0);
}
});
// Ro'yxat ichida qidirish (janrlar) — mos kelmaganlari yashiriladi
ct.addEventListener("input", function (e) {
if (!e.target.matches("[data-ct-filter]")) return;
var v = e.target.value.trim().toLowerCase();
e.target.closest(".ct-sub").querySelectorAll(".ct-list > .chip-f").forEach(function (l) { l.hidden = !!v && l.textContent.toLowerCase().indexOf(v) < 0; });
});
var sortSel = ct.querySelector(".ct-sort select");
var sortDd = sortSel && Dropdown(sortSel, "Tartib:");
if (sortDd) {
sortSel.closest(".ct-sort").classList.add("has-dd");
// Kompyuterda tartib tugmasi — faqat ikonka (tanlangani ro'yxatda belgilangan, sarlavhada ham)
var sortBtn = sortSel.closest(".ct-sort").querySelector(".dd-btn");
if (sortBtn) {
sortBtn.insertAdjacentHTML("afterbegin", '<svg class="i i-5 dd-ic" aria-hidden="true"><use href="#i-sort"/></svg>');
var sortTitle = function () { sortBtn.title = "Tartib: " + sortSel.options[sortSel.selectedIndex].text; };
sortTitle(); sortSel.addEventListener("change", sortTitle);
}
}
var scoreOut = ct.querySelector("[data-ct-score-v]");
var showScore = function (inp) {
var v = Number(inp.value);
inp.style.setProperty("--v", v * 10 + "%");
scoreOut.innerHTML = v > 0 ? '<svg class="i i-4" aria-hidden="true"><use href="#i-star"/></svg>' + v + "+" : "Farqi yoʻq";
};
var scoreIn = ct.querySelector("[data-ct-score]");
if (scoreIn) scoreIn.style.setProperty("--v", Number(scoreIn.value) * 10 + "%");

// Cheksiz ro'yxat: pastdagi sahifalash ko'ringanda (800px oldin) keyingi sahifa bo'lak sifatida olinadi va kartalar
// shu ro'yxatga qo'shiladi; sahifalar tugaguncha. JS'siz — oddiy sahifalash. Filtr o'zgarsa (yangi ro'yxat) —
// kutilayotgan javob tashlab yuboriladi
var moreGen = 0, moreBusy = false;
var moreIO = "IntersectionObserver" in window ? new IntersectionObserver(function (en) {
if (en.some(function (x) { return x.isIntersecting; })) loadMore();
}, { rootMargin: "800px 0px" }) : null;
var watchMore = function () {
if (!moreIO) return;
moreIO.disconnect();
var pg = res.querySelector(".pager");
if (pg) moreIO.observe(pg);
};
var loadMore = function () {
if (moreBusy) return;
var next = res.querySelector('.pager a[rel="next"]');
if (!next) { var last = res.querySelector(".pager"); if (last) last.remove(); return; }
moreBusy = true;
var gen = moreGen;
res.querySelector(".pager").classList.add("loading");
fetch(ctBase + "?" + query(Number(next.dataset.page)), { headers: { "x-fragment": "1" } })
.then(function (r) { return r.text(); })
.then(function (html) {
if (gen !== moreGen) return;
var tpl = document.createElement("template"); tpl.innerHTML = html;
shimmer(tpl.content);
var grid = res.querySelector(".ct-grid"), ng = tpl.content.querySelector(".ct-grid");
// Bir xil karta ikki sahifada kelsa (masalan, personaj bir nechta animeda) — bir marta
if (grid && ng) Array.prototype.slice.call(ng.children).forEach(function (c, i) {
if (c.dataset.key && grid.querySelector(':scope > [data-key="' + c.dataset.key + '"]')) return;
c.style.setProperty("--n", i % 12); grid.append(c);
});
var op = res.querySelector(".pager"), np = tpl.content.querySelector(".pager");
if (op) { if (np) op.replaceWith(np); else op.remove(); }
})
.catch(function () {})
.then(function () { if (gen === moreGen) { moreBusy = false; watchMore(); } });
};
watchMore();

// "Yuqoriga": ~1.5 ekran pastga tushilganda chiqadi, bosilsa sahifa boshiga silliq qaytadi
var topBtn = ct.querySelector("[data-ct-top]");
if (topBtn) {
var topRaf = 0;
// Tugma katalog ro'yxatining (sahifaning emas) o'rtasida turadi
var topMain = ct.querySelector(".ct-main");
var topSync = function () {
topRaf = 0;
var on = scrollY > innerHeight * 1.5;
topBtn.classList.toggle("is-on", on);
if (on && topMain) { var r = topMain.getBoundingClientRect(); topBtn.style.setProperty("--cx", Math.round(r.left + r.width / 2) + "px"); }
};
var topQueue = function () { if (!topRaf) topRaf = requestAnimationFrame(topSync); };
addEventListener("scroll", topQueue, { passive: true });
addEventListener("resize", topQueue, { passive: true });
topSync();
topBtn.addEventListener("click", function () { scrollTo({ top: 0, behavior: reduce ? "auto" : "smooth" }); });
}
ct.addEventListener("input", function (e) {
var t = e.target;
if (t.matches("[data-ct-tag-q], [data-ct-filter]")) return;
if (t.matches("[data-ct-score]")) { showScore(t); return later(350); }
if (t.matches('input[type="search"], input[type="number"]')) later(450);
});
ct.addEventListener("change", function (e) {
var t = e.target;
if (t.matches("[data-ct-tag-q], [data-ct-filter]") || t.matches('input[type="search"], input[type="number"]')) return;
later(t.matches("[data-ct-score]") ? 0 : 60);
});
ct.addEventListener("submit", function (e) {
e.preventDefault();
load(1, true, true);
if (ct.classList.contains("drawer")) setDrawer(false);
});
// Uch holatli chip: bo'sh → bor bo'lsin → bo'lmasin → bo'sh
ct.addEventListener("click", function (e) {
var x = e.target.closest("[data-tag-rm]");
if (x) { e.preventDefault(); x.closest(".chip-f").remove(); return later(0); }
var chip = e.target.closest(".chip-f.tri");
if (chip) {
e.preventDefault();
var inp = chip.querySelector("input"), base = chip.dataset.tri;
if (!inp.checked) { inp.name = base; inp.checked = true; }
else if (inp.name === base) { inp.name = base + "_not"; }
else { inp.checked = false; inp.name = base; }
// Tanlovdan chiqarilgan teg — ro'yxatdan ham olib tashlanadi
if (!inp.checked && chip.querySelector("[data-tag-rm]")) chip.remove();
return later(60);
}
var rm = e.target.closest("[data-ct-rm]");
if (rm) {
e.preventDefault();
var kv = rm.dataset.ctRm, i = kv.indexOf(":"), k = kv.slice(0, i), v = kv.slice(i + 1);
ct.querySelectorAll('[name="' + k + '"]').forEach(function (el) {
if (el.type === "checkbox") { if (el.value === v) { el.checked = false; var c = el.closest(".chip-f.tri"); if (c) { el.name = c.dataset.tri; if (c.querySelector("[data-tag-rm]")) c.remove(); } } }
else if (el.type === "range") { el.value = 0; showScore(el); }
else el.value = "";
});
return load(1, true);
}
if (e.target.closest("[data-ct-reset]")) {
e.preventDefault();
ct.querySelectorAll("input, select").forEach(function (el) {
if (el.type === "checkbox") { el.checked = false; var c = el.closest(".chip-f.tri"); if (c) { el.name = c.dataset.tri; if (c.querySelector("[data-tag-rm]")) c.remove(); } }
else if (el.type === "range") { el.value = 0; showScore(el); }
else if (el.tagName === "SELECT") { el.selectedIndex = 0; if (el === sortSel && sortDd) sortDd.sync(); }
else if (el.type !== "hidden") el.value = "";
else el.remove();
});
return load(1, true);
}
var pg = e.target.closest("a[data-page]");
if (pg && !e.ctrlKey && !e.metaKey) { e.preventDefault(); load(Number(pg.dataset.page), true, true); }
});
// Orqaga/oldinga — SPA router (pastda) sahifani qayta oladi

// Teg qidiruvi: serverdan taklif ro'yxati (o'zbekcha/inglizcha nom), tanlangani chip bo'lib qo'shiladi
var tq = ct.querySelector("[data-ct-tag-q]"), sug = ct.querySelector("[data-ct-sug]"), tagsBox = ct.querySelector("[data-ct-tags]");
if (tq) {
var st = 0, sctrl = null;
var closeSug = function () { sug.hidden = true; sug.replaceChildren(); };
var addTag = function (id, name) {
if (!tagsBox.querySelector('input[value="' + id + '"]')) {
var l = document.createElement("label");
l.className = "chip-f tri"; l.dataset.tri = "tag"; l.title = "Bosing: bor boʻlsin / boʻlmasin";
l.innerHTML = '<input class="sr-only" type="checkbox" name="tag" checked><span class="tri-mark" aria-hidden="true"></span><span></span><button class="chip-x" type="button" data-tag-rm aria-label="Olib tashlash"><svg class="i i-3_5" aria-hidden="true"><use href="#i-x"/></svg></button>';
l.querySelector("input").value = id;
l.querySelector("span:not(.tri-mark)").textContent = name;
tagsBox.append(l);
later(0);
}
tq.value = ""; closeSug(); tq.focus();
};
tq.addEventListener("input", function () {
clearTimeout(st);
var v = tq.value.trim();
if (!v) return closeSug();
st = setTimeout(function () {
if (sctrl) sctrl.abort();
sctrl = "AbortController" in window ? new AbortController() : null;
fetch("/catalog/tags?q=" + encodeURIComponent(v), { signal: sctrl ? sctrl.signal : undefined })
.then(function (r) { return r.text(); })
.then(function (html) { sug.innerHTML = html; sug.hidden = false; var f = sug.querySelector(".ct-sug-item"); if (f) f.classList.add("is-on"); })
.catch(function () {});
}, 160);
});
tq.addEventListener("keydown", function (e) {
var items = Array.prototype.slice.call(sug.querySelectorAll(".ct-sug-item"));
var at = items.findIndex(function (x) { return x.classList.contains("is-on"); });
if (e.key === "ArrowDown" || e.key === "ArrowUp") {
e.preventDefault();
if (!items.length) return;
if (at >= 0) items[at].classList.remove("is-on");
at = (at + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
items[at].classList.add("is-on"); items[at].scrollIntoView({ block: "nearest" });
} else if (e.key === "Enter") {
e.preventDefault();
if (at >= 0) addTag(items[at].dataset.tagId, items[at].dataset.tagName);
} else if (e.key === "Escape") closeSug();
});
sug.addEventListener("click", function (e) {
var it = e.target.closest(".ct-sug-item");
if (it) addTag(it.dataset.tagId, it.dataset.tagName);
});
document.addEventListener("click", function (e) { if (!sug.hidden && !e.target.closest(".ct-tag-search, [data-ct-sug]")) closeSug(); });
}

// Telefon: filtrlar pastdan chiqadigan oynada
var setDrawer = function (on) {
ct.classList.toggle("drawer", on);
openBtn.setAttribute("aria-expanded", on);
if (on) { var first = ct.querySelector(".ct-side-body input, .ct-side-body label"); if (first) setTimeout(function () { ct.querySelector(".ct-side-head .icon-btn").focus(); }, 50); }
else openBtn.focus();
};
if (openBtn) openBtn.addEventListener("click", function () { setDrawer(true); });
ct.querySelectorAll("[data-ct-close]").forEach(function (b) { b.addEventListener("click", function () { setDrawer(false); }); });
document.addEventListener("keydown", function (e) { if (e.key === "Escape" && ct.classList.contains("drawer")) setDrawer(false); });

// Kartaga sichqoncha ~0.9 s tursa — yonida qisqa ma'lumot oynasi (`/catalog/peek/{id}`, bo'lak keshlanadi).
// Faqat sichqonchali qurilmada; karta yoki sahifa aylantirilsa — yopiladi. Oyna bitta (sahifalar orasida qayta ishlatiladi)
if (matchMedia("(hover: hover) and (pointer: fine)").matches) {
var pk = document.querySelector("body > .pk");
if (!pk) { pk = document.createElement("div"); pk.className = "pk"; pk.hidden = true; pk.setAttribute("role", "tooltip"); document.body.append(pk); }
var pkT = 0, pkFor = null, pkCache = window.__pkCache || (window.__pkCache = {});
var pkPlace = function (card) {
var r = card.getBoundingClientRect(), w = pk.offsetWidth, h = pk.offsetHeight, gap = 12;
var left = r.right + gap, side = "r";
if (left + w > innerWidth - 12) { left = r.left - gap - w; side = "l"; }
left = Math.max(12, left);
pk.style.left = left + "px";
pk.style.top = Math.max(76, Math.min(r.top, innerHeight - h - 12)) + "px";
pk.dataset.side = side;
};
var pkShow = function (card, html) {
if (pkFor !== card) return;
pk.innerHTML = html; pk.hidden = false; pk.classList.remove("on");
pkPlace(card);
requestAnimationFrame(function () { requestAnimationFrame(function () { if (pkFor === card) pk.classList.add("on"); }); });
};
var pkHide = function () {
clearTimeout(pkT); pkFor = null;
if (pk.hidden) return;
pk.classList.remove("on");
setTimeout(function () { if (!pkFor) pk.hidden = true; }, 180);
};
res.addEventListener("pointerover", function (e) {
// Faqat kompyuter kengligida (telefon/planshetda — hech qachon)
if (e.pointerType !== "mouse" || !desktop.matches) return;
var card = e.target.closest(".ct-card");
if (!card || card === pkFor) return;
var m = (card.getAttribute("href") || "").match(/^\/manga\/(\d+)/);
if (!m) return;
pkHide(); pkFor = card;
pkT = setTimeout(function () {
var id = m[1];
if (pkCache[id]) return pkShow(card, pkCache[id]);
fetch("/catalog/peek/" + id).then(function (r) { return r.ok ? r.text() : null; }).then(function (h) { if (h) { pkCache[id] = h; pkShow(card, h); } }).catch(function () {});
}, 900);
});
res.addEventListener("pointerout", function (e) {
var card = e.target.closest(".ct-card");
if (card && !card.contains(e.relatedTarget)) pkHide();
});
res.addEventListener("pointerdown", pkHide);
addEventListener("scroll", pkHide, { passive: true });
if (window.kvPageSignal) window.kvPageSignal.addEventListener("abort", pkHide);
}
}

// ── Pleyer (`[data-kp]`, src/views/player.rs) ─────────────────────────────────────────────────────────────
// Kodi alohida (`player.js`) — faqat pleyer bor sahifada yuklanadi. Video esa "Tomosha" bosilgandagina.
var kps = document.querySelectorAll("[data-kp]");
if (kps.length) {
var kpSig = window.kvPageSignal;
var kpMount = function () { if (!kpSig || !kpSig.aborted) kps.forEach(function (el) { window.KawaiiPlayer.mount(el, kpSig); }); };
if (window.KawaiiPlayer) kpMount();
else {
var kpJs = document.createElement("script");
kpJs.src = kps[0].dataset.js;
kpJs.onload = kpMount;
document.head.append(kpJs);
}
}
// ── Radio (`[data-radio]`, src/views/radio.rs) ─────────────────────────────────────────────────────────────────
// Kodi alohida (`radio.js`) — bir marta yuklanadi va sahifalar orasida yashaydi: boshqa sahifada chalishda davom etadi
// (pastda kichik pleyer). Har sahifada kichik pleyer ko'rinishi yangilanadi
var rdEl = document.querySelector("[data-radio]");
// Radio xatosi sahifa o'tishini buzmasin (aks holda SPA sahifani qayta yuklaydi va radio to'xtaydi)
if (window.KawaiiRadio) try { window.KawaiiRadio.refresh(); } catch (err) {}
if (rdEl) {
var rdSig = window.kvPageSignal;
var rdMount = function () { if (!rdSig || !rdSig.aborted) window.KawaiiRadio.mount(rdEl, rdSig); };
if (window.KawaiiRadio) rdMount();
else {
var rdJs = document.createElement("script");
rdJs.src = rdEl.dataset.js;
rdJs.onload = rdMount;
document.head.append(rdJs);
}
}
// ── Profil (`/profil`): bannerdan urg'u rangi, tomosha statistikasi va tarixi (shu qurilma: pleyer yozadi) ─────────
var pf = document.querySelector("[data-pf]");
if (pf) {
var pesc = function (t) { return String(t == null ? "" : t).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); };
var pclock = function (s) { s = Math.max(0, Math.floor(s || 0)); var m = Math.floor(s / 60), x = s % 60; return m + ":" + (x < 10 ? "0" : "") + x; };
var pago = function (t) {
var s = Math.max(0, (Date.now() - t) / 1000);
if (s < 60) return "hozirgina";
if (s < 3600) return Math.floor(s / 60) + " daqiqa oldin";
if (s < 86400) return Math.floor(s / 3600) + " soat oldin";
return Math.floor(s / 86400) + " kun oldin";
};
var pread = function (k, def) { try { var v = JSON.parse(localStorage.getItem(k)); return v || def; } catch (e) { return def; } };
// Urg'u rangi: banner (bo'lmasa avatar)ning yorqin piksellari o'rtachasi → rang toni (hue) va to'yinganlik.
// CDN CORS bermaydi — rasm sayt orqali (`/play/img`, faqat Kawaii CDN/ID); bo'lmasa saytning binafsha rangi qoladi
var src = pf.querySelector("[data-pf-banner]") || pf.querySelector("[data-pf-avatar]");
if (src) {
var im = new Image();
im.onload = function () {
try {
var c = document.createElement("canvas"); c.width = c.height = 32;
var x = c.getContext("2d"); x.drawImage(im, 0, 0, 32, 32);
var px = x.getImageData(0, 0, 32, 32).data, r = 0, g = 0, b = 0, n = 0;
for (var i = 0; i < px.length; i += 4) {
var R = px[i], G = px[i + 1], B = px[i + 2], mx = Math.max(R, G, B), mn = Math.min(R, G, B);
if (mx < 50 || (mx - mn) / mx < .3) continue;
r += R; g += G; b += B; n++;
}
if (!n) return;
r /= n * 255; g /= n * 255; b /= n * 255;
var M = Math.max(r, g, b), m = Math.min(r, g, b), dl = M - m, h = 0;
if (dl) h = M === r ? ((g - b) / dl) % 6 : M === g ? (b - r) / dl + 2 : (r - g) / dl + 4;
h = Math.round((h * 60 + 360) % 360);
var sat = Math.round(Math.min(85, Math.max(45, dl / (1 - Math.abs(M + m - 1) || 1) * 100)));
pf.style.setProperty("--pf-h", h);
pf.style.setProperty("--pf-s", sat + "%");
pf.classList.add("has-accent");
} catch (e) {}
};
im.src = "/play/img?u=" + encodeURIComponent(src.currentSrc || src.src);
}
// Statistika: so'nggi 30 kun (daqiqa), epizodlar va faol kunlar
var watch = pread("kv-watch", {}), hist = pread("kv-history", []);
if (!Array.isArray(hist)) hist = [];
var chart = pf.querySelector("[data-pf-chart]");
if (chart) {
var days = [], total = 0, active = 0, max = 1, pad2 = function (n) { return (n < 10 ? "0" : "") + n; };
for (var k = 29; k >= 0; k--) {
var dt = new Date(Date.now() - k * 86400000), key = dt.getFullYear() + "-" + pad2(dt.getMonth() + 1) + "-" + pad2(dt.getDate());
var mins = Math.round((watch[key] || 0) / 60);
days.push([dt, mins]); total += mins; if (mins > 0) active++; if (mins > max) max = mins;
}
chart.innerHTML = days.map(function (dm) {
return '<i style="--v:' + (dm[1] / max).toFixed(3) + '" title="' + dm[0].getDate() + "." + pad2(dm[0].getMonth() + 1) + " — " + dm[1] + ' daqiqa"' + (dm[1] ? "" : ' class="is-0"') + "></i>";
}).join("");
var since = Date.now() - 30 * 86400000;
var set = function (sel, v) { var e = pf.querySelector(sel); if (e) e.textContent = v; };
set("[data-pf-total]", total);
set("[data-pf-eps]", hist.filter(function (h) { return h && h.at > since; }).length);
set("[data-pf-days]", active);
}
// Tarix: qolgan joyidan davom ettirish
var hb = pf.querySelector("[data-pf-history]");
if (hb && hist.length) {
hb.innerHTML = hist.slice(0, 12).map(function (h) {
var p = h.dur ? Math.min(100, Math.round(h.pos / h.dur * 100)) : 0;
return '<a class="pfx-ep" href="' + pesc(h.href) + '"><span class="pfx-ep-th">' + (h.img ? '<img src="' + pesc(h.img) + '" alt="" loading="lazy" decoding="async">' : "") +
"<em>" + pclock(h.pos) + " / " + pclock(h.dur) + '</em><i style="width:' + p + '%"></i></span>' +
'<span class="pfx-ep-t"><b>' + pesc(h.anime) + "</b><span>" + pesc(h.sub) + " · " + pesc(h.title) + "</span><small>" + pago(h.at) + "</small></span></a>";
}).join("");
}
}
// Epizodlar ro'yxati: joriy epizod ko'rinadigan joyga (faqat ro'yxat ichida, sahifa siljimaydi)
var wtList = document.querySelector("[data-wt-list]");
// Kompyuterda ro'yxat chap ustundagi pleyer + sarlavha blokining pastigacha: `--wt-h` (o'lcham o'zgarsa qayta)
var wtEnd = document.querySelector("[data-wt-end]");
if (wtList && wtEnd && "ResizeObserver" in window) {
// Kartaning pasti (chegara, "Barcha epizodlar") ro'yxatdan pastda — uni ayirib, karta pasti = tavsif pasti
var wtCard = wtList.closest(".wt-eps");
var wtFit = function () {
var below = wtCard ? wtCard.getBoundingClientRect().bottom - wtList.getBoundingClientRect().bottom : 0;
var h = wtEnd.getBoundingClientRect().bottom - wtList.getBoundingClientRect().top - below;
wtList.style.setProperty("--wt-h", Math.max(240, Math.round(h)) + "px");
};
var wtRo = new ResizeObserver(wtFit);
wtRo.observe(wtEnd.parentElement);
if (window.kvPageSignal) window.kvPageSignal.addEventListener("abort", function () { wtRo.disconnect(); });
wtFit();
}
if (wtList) {
var wtCur = wtList.querySelector(".is-on");
if (wtCur && wtList.scrollHeight > wtList.clientHeight) wtList.scrollTop = wtCur.offsetTop - wtList.offsetTop - wtList.clientHeight / 3;
}
}

// ── SPA: sahifalar orasida faqat kontent (`<main>`) almashadi ─────────────────────────────────────────────────
// Panellar, fon va menyu joyida qoladi; havola ustiga kelganda (yoki barmoq tekkanda) sahifa oldindan olinadi.
// Sahifaga xos skriptlar `initPage` da: har almashishda oldingisining tinglovchilari, taymerlari va kuzatuvchilari
// tozalanadi. Biror xato bo'lsa — oddiy o'tish (JS'siz ham hamma narsa ishlaydi).
var spaCurrent = location.pathname + location.search;
var pageCtl = null;
var runPage = function () {
// Bosh sahifada yuqori paneldagi "Ortga" yo'qoladi (qidiruv joyni egallaydi — animatsiya CSS'da)
document.documentElement.classList.toggle("at-home", location.pathname === "/");
if (pageCtl) pageCtl.abort();
pageCtl = new AbortController();
var sig = pageCtl.signal;
var w = window, dAdd = document.addEventListener, wAdd = w.addEventListener, sInt = w.setInterval, IO = w.IntersectionObserver;
var withSig = function (orig, target) {
return function (type, fn, opt) {
var o = typeof opt === "object" && opt ? Object.assign({}, opt) : { capture: !!opt };
o.signal = sig;
return orig.call(target, type, fn, o);
};
};
document.addEventListener = withSig(dAdd, document);
w.addEventListener = withSig(wAdd, w);
w.setInterval = function (fn, ms) { var id = sInt.call(w, fn, ms); sig.addEventListener("abort", function () { clearInterval(id); }); return id; };
if (IO) w.IntersectionObserver = function (cb, o) { var x = new IO(cb, o); sig.addEventListener("abort", function () { x.disconnect(); }); return x; };
window.kvPageSignal = sig; // sahifaga xos skriptlar o'z resurslarini (masalan pleyer) shu bilan bo'shatadi
try { initPage(); } finally {
document.addEventListener = dAdd; w.addEventListener = wAdd; w.setInterval = sInt; if (IO) w.IntersectionObserver = IO;
}
if (window.kvSocial) window.kvSocial();
if (msearch) { var q = catalogQ(); msearch.value = q ? q.value : ""; }
};

// Sahifalar keshi: xotirada (30 s, oldindan olinganlar) va localStorage'da (30 daqiqa, ko'pi bilan 24 ta) — qayta
// ochilgan sahifa darhol ko'rsatiladi, yangisi fonda olinadi (keyingi safar uchun). Yangi versiya chiqsa (app.js
// xeshi o'zgaradi) kesh tozalanadi. Shaxsiy (`no-store`) javoblar saqlanmaydi.
var LS = "spa:", LS_FRESH = 30 * 60000, LS_MAX = 24;
var appVer = (document.querySelector('script[src*="/a/app"]') || {}).src || "";
var lsIndex = function () { try { return JSON.parse(localStorage.getItem(LS + "index")) || []; } catch (e) { return []; } };
try {
if (localStorage.getItem(LS + "ver") !== appVer) {
lsIndex().forEach(function (k) { localStorage.removeItem(LS + k); });
localStorage.setItem(LS + "index", "[]");
localStorage.setItem(LS + "ver", appVer);
}
} catch (e) {}
var lsGet = function (url) {
try { var v = JSON.parse(localStorage.getItem(LS + url)); return v && Date.now() - v.at < LS_FRESH ? v : null; } catch (e) { return null; }
};
var lsSet = function (url, rec) {
try {
var idx = lsIndex().filter(function (k) { return k !== url; });
idx.push(url);
while (idx.length > LS_MAX) localStorage.removeItem(LS + idx.shift());
for (var tries = 0; tries < 6; tries++) {
try { localStorage.setItem(LS + url, JSON.stringify(rec)); break; } catch (e) {
// Joy tugadi — eng eskisini o'chirib qayta urinamiz
var old = idx.shift(); if (!old || old === url) break; localStorage.removeItem(LS + old);
}
}
localStorage.setItem(LS + "index", JSON.stringify(idx));
} catch (e) {}
};
var prefetched = new Map();
// Yozgandan keyin shu sahifaning keshi eskiradi (keyingi ochilishda yangisi olinadi)
window.kvForget = function (url) { try { localStorage.removeItem(LS + url); } catch (e) {} prefetched.delete(url); };
// `soft` — oldindan yuklash / fondagi yangilash: server tezlik cheklovida bunday so'rovni blokka hisoblamaydi
var load = function (url, soft) {
var hit = prefetched.get(url);
if (hit && Date.now() - hit.at < 30000) return hit.p;
var p = fetch(url, { headers: { "x-spa": soft ? "prefetch" : "1" }, credentials: "same-origin" }).then(function (r) {
var ct = r.headers.get("content-type") || "";
if (ct.indexOf("text/html") < 0 || (!r.ok && r.status !== 404)) throw new Error("not-html");
var store = r.ok && !/no-store|private/.test(r.headers.get("cache-control") || "");
return r.text().then(function (html) {
var rec = { html: html, url: r.url, at: Date.now() };
if (store) lsSet(url, rec);
return rec;
});
});
prefetched.set(url, { at: Date.now(), p: p });
p.catch(function () { prefetched.delete(url); });
if (prefetched.size > 30) prefetched.delete(prefetched.keys().next().value);
return p;
};
var spaUrl = function (a) {
if (!a || !a.href || (a.target && a.target !== "_self") || a.hasAttribute("download") || a.hasAttribute("data-lb") || a.hasAttribute("data-no-spa")) return null;
var u = new URL(a.href, location.href);
if (u.origin !== location.origin || u.pathname.indexOf("/a/") === 0) return null;
// Shu sahifa ichidagi bo'limga havola — brauzer o'zi aylantiradi
if (u.pathname === location.pathname && u.search === location.search && u.hash) return null;
return u;
};
var progress = document.createElement("div");
progress.className = "nav-progress";
document.body.append(progress);

// Sahifa kelguncha kontent o'rnida o'sha sahifa shaklidagi shimmer skelet
var pageSkeleton = function (path) {
var n = function (k, cls) { return new Array(k + 1).join('<div class="sk ' + cls + '"></div>'); };
if (path === "/") {
return '<div class="skp skp-home"><div class="skp-feat">' + n(5, "skp-fc") + '</div>' +
'<div class="skp-row">' + n(1, "skp-t w30") + '</div><div class="skp-strip">' + n(5, "skp-pb") + '</div>' +
'<div class="skp-row">' + n(1, "skp-t w30") + '</div><div class="skp-cols">' + n(3, "skp-col") + '</div></div>';
}
if (/^\/manga\/[^/]+\/episode\//.test(path)) {
// Epizod: anime qatori, pleyer (16:9) va ovoz paneli, epizodlar lentasi — haqiqiy klasslar bilan
return '<div class="skp ep"><div class="ep-top">' + n(1, "skp-t w30") + '</div><div class="ep-stage has-vp"><div class="pl sk"></div><div class="vp">' + n(6, "skp-l") +
'</div></div><div class="skp-row">' + n(8, "skp-tab") + '</div><div class="skp-lines">' + n(1, "skp-l w30") + n(1, "skp-t") + n(1, "skp-l w50") + '</div></div>';
}
if (path.indexOf("/manga/") === 0) {
// Haqiqiy sahifa klasslari (an-hero / an-banner / an-head / an-poster) — banner va poster har ekranda aynan
// haqiqiysi o'lchamida (butun eni, 360/480/540 px), almashganda hech narsa sakramaydi
// Telefonda banner — kontent ichidagi yumaloq karta (odatiy 4:1 nisbat bilan, haqiqiysiga yaqin)
return '<div class="skp skp-anime"><div class="an-hero" style="--bw:4;--bh:1"><div class="an-banner sk skp-bn"></div><div class="an-head"><div class="an-poster sk"></div><div class="skp-lines">' +
n(1, "skp-l w30") + n(1, "skp-t") + n(1, "skp-l w50") + '<div class="skp-row">' + n(4, "skp-chip") + '</div></div></div></div>' +
'<div class="skp-row skp-tabs">' + n(5, "skp-tab") + '</div>' + n(4, "skp-l") + '</div>';
}
if (path.indexOf("/fandub/") === 0) {
// Fandub sahifasi: haqiqiy klasslar (muqova 4:1 / 5:2, dumaloq logotip) — almashganda sakramaydi
return '<div class="skp skp-fd"><div class="fd-cover sk"></div><div class="fd-profile"><div class="fd-avatar"><div class="sk"></div></div><div class="skp-lines">' +
n(1, "skp-t w30") + n(1, "skp-l w50") + '</div></div>' + n(1, "skp-l") + '<div class="skp-row">' + n(1, "skp-t w30") + '</div><div class="skp-grid">' + n(6, "skp-card") + '</div></div>';
}
if (path === "/news") {
// Bosh xabar (rasm + matn) va lenta qatorlari
var row = '<div class="nw-row"><div class="nw-row-img sk"></div><div class="skp-lines">' + n(1, "skp-t w30") + n(2, "skp-l") + "</div></div>";
return '<div class="skp"><div class="skp-row">' + n(1, "skp-t w30") + '</div><div class="skp-row skp-tabs">' + n(6, "skp-tab") + '</div><div class="nw-lead"><div class="nw-lead-img sk"></div><div class="skp-lines">' +
n(1, "skp-t") + n(3, "skp-l") + '</div></div><div class="nw-list">' + row + row + row + "</div></div>";
}
if (path === "/fandubs") {
return '<div class="skp"><div class="skp-row">' + n(1, "skp-t w30") + '</div>' + n(1, "skp-l") + '<div class="skp-grid">' + n(6, "skp-card") + "</div></div>";
}
if (path.indexOf("/catalog") === 0) {
return '<div class="skp"><div class="skp-row">' + n(1, "skp-t w30") + '</div><div class="skp-grid">' + n(10, "skp-card") + "</div></div>";
}
return '<div class="skp">' + n(1, "skp-hero") + '<div class="skp-grid">' + n(5, "skp-card") + "</div></div>";
};
// Pastki menyuda tanlangan bo'limni darhol (kontent kelishini kutmay) belgilash — server bilan bir xil qoida
var markNav = function (path) {
var bb = document.querySelector(".bbar");
if (!bb) return;
var dot = bb.querySelector(".bbar-dot") || document.createElement("i");
dot.className = "bbar-dot";
var hit = null;
bb.querySelectorAll("a[href^='/']").forEach(function (a) {
var p = a.getAttribute("href");
var on = p === "/" ? path === "/" : path === p || path.indexOf(p + "/") === 0;
a.classList.toggle("is-on", on);
if (on) { a.setAttribute("aria-current", "page"); hit = a; } else a.removeAttribute("aria-current");
});
if (hit) hit.append(dot); else dot.remove();
};
var navSeq = 0;
var go = function (url, push, y) {
var seq = ++navSeq;
var clean = url.split("#")[0];
var target = new URL(url, location.href);
var cached = lsGet(clean);
// Manzil va menyu darhol (dastur kabi), eski sahifaning aylantirish joyi saqlanadi
if (push) {
history.replaceState(Object.assign({}, history.state, { y: scrollY }), "");
history.pushState({ y: 0, d: depth() + 1 }, "", target.pathname + target.search + target.hash);
spaCurrent = location.pathname + location.search;
}
var progressT = setTimeout(function () { if (seq === navSeq) progress.classList.add("on"); }, 300);
var render = function (res, fromCache) {
if (seq !== navSeq) return;
var doc = new DOMParser().parseFromString(res.html, "text/html");
var next = doc.getElementById("main");
if (!next) throw new Error("no-main");
clearTimeout(progressT);
progress.classList.remove("on");
var cur = document.getElementById("main");
var sk = cur.querySelector(":scope > .skp");
cur.replaceWith(next);
// Skelet → kontent: skelet ustma-ust qatlam bo'lib xiralashadi, kontent bir vaqtda paydo bo'ladi (bo'sh kadr yo'q)
if (sk && !reduce) {
var ov = document.createElement("div");
ov.className = "skp-ov";
ov.setAttribute("aria-hidden", "true");
ov.append(sk);
next.classList.add("xfade");
next.prepend(ov);
var end = function () { ov.remove(); next.classList.remove("xfade"); };
ov.addEventListener("animationend", end, { once: true });
setTimeout(end, 600);
}
document.title = doc.title;
["meta[name=description]", "link[rel=canonical]", "meta[property='og:title']", "meta[property='og:description']", "meta[property='og:url']"].forEach(function (sel) {
var a = document.head.querySelector(sel), b = doc.head.querySelector(sel);
if (a && b) a.replaceWith(b);
});
var bb = document.querySelector(".bbar"), nb = doc.querySelector(".bbar");
if (bb && nb) bb.innerHTML = nb.innerHTML;
// Server boshqa manzilga yo'naltirgan bo'lsa (masalan /anime/5 → /anime/5-nomi)
var finalUrl = new URL(res.url, location.href);
if (seq === navSeq && finalUrl.pathname + finalUrl.search !== location.pathname + location.search) {
history.replaceState(history.state, "", finalUrl.pathname + finalUrl.search + location.hash);
spaCurrent = location.pathname + location.search;
}
var hash = location.hash && document.getElementById(decodeURIComponent(location.hash.slice(1)));
if (hash) hash.scrollIntoView(); else if (!push) scrollTo({ top: y || 0, behavior: "instant" });
// Kontent skelet o'rniga yumshoq (opacity) paydo bo'ladi; ekrandagi bo'limlar darhol ko'rinadi (pastdan chiqish
// animatsiyasisiz), pastdagilar — aylantirilganda odatdagidek. Oldin ochilgan sahifada hech qanday kirish
// animatsiyasi yo'q.
// SPA'da bo'limlar pastdan chiqmaydi (o'lcham o'qilmaydi — majburiy layout yo'q, kontent bir zumda joylashadi)
var key = location.pathname + location.search;
next.querySelectorAll(".reveal").forEach(function (r) { r.classList.add("in", "no-rise"); });
next.classList.add("seen");
shimmer(next);
runPage();
seenAdd(key);
};
var fail = function () {
clearTimeout(progressT);
if (seq === navSeq) location.href = url;
};
var showSkeleton = function () {
var m = document.getElementById("main");
m.className = m.className.replace(/\b(page-fade|xfade|seen)\b/g, "").trim();
m.innerHTML = pageSkeleton(target.pathname);
// Yuqori paneldagi "Ortga" o'tish boshlanishi bilan (kontent kelishini kutmay) — bosh sahifada yo'qoladi.
// Animatsiya paytida og'ir kontent chizilmasin (aks holda u qotib qoladi) — `painted` uni kutadi.
homeFlip = document.documentElement.classList.contains("at-home") !== (target.pathname === "/");
document.documentElement.classList.toggle("at-home", target.pathname === "/");
markNav(target.pathname);
if (push) scrollTo({ top: 0, behavior: "instant" });
};
// Har o'tishda darhol shu sahifa shaklidagi skelet (keshdagi sahifada ham). Kontent skelet kamida bir marta
// chizilgandan keyin qo'yiladi va skelet bilan yumshoq almashadi.
var homeFlip = false;
showSkeleton();
var painted = new Promise(function (ok) {
if (homeFlip) setTimeout(ok, 360);
else requestAnimationFrame(function () { requestAnimationFrame(ok); });
});
if (cached) {
painted.then(function () { render(cached, true); }).catch(fail);
// Keshdagi ko'rsatiladi — yangisini fonda olib keshni yangilaymiz (keyingi safar uchun)
prefetched.delete(clean);
load(clean, true).catch(function () {});
return;
}
Promise.all([load(clean), painted]).then(function (r) { render(r[0]); }).catch(fail);
};
history.scrollRestoration = "manual";
// Havolalar: sahifa tinglovchilaridan keyin (window'da) — ular `preventDefault` qilgan bosishlar o'tkazib yuboriladi
window.addEventListener("click", function (e) {
if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
var u = spaUrl(e.target.closest && e.target.closest("a[href]"));
if (!u) return;
e.preventDefault();
if (root.classList.contains("menu-open")) setMenu(false);
go(u.href, true);
});
// GET formalar (masalan qidiruv qatori boshqa sahifadan katalogga)
window.addEventListener("submit", function (e) {
var f = e.target;
if (e.defaultPrevented || (f.method || "get").toLowerCase() !== "get" || f.hasAttribute("data-no-spa")) return;
var u = new URL(f.action || location.href, location.href);
if (u.origin !== location.origin) return;
var q = new URLSearchParams();
new FormData(f).forEach(function (v, k) { v = String(v).trim(); if (v) q.append(k, v); });
u.search = q.toString();
e.preventDefault();
go(u.href, true);
});
addEventListener("popstate", function (e) {
// Faqat #bo'lim o'zgargan bo'lsa — sahifa qayta olinmaydi
if (location.pathname + location.search === spaCurrent) return;
go(location.href, false, e.state && e.state.y);
});
// Oldindan olish: sichqoncha havolada 70 ms tursa yoki barmoq tekkanda
var hoverT = 0;
document.addEventListener("pointerover", function (e) {
var a = e.target.closest && e.target.closest("a[href]");
var u = spaUrl(a);
if (!u || e.pointerType !== "mouse") return;
clearTimeout(hoverT);
hoverT = setTimeout(function () { var c = u.href.split("#")[0], v = lsGet(c); if (!v || Date.now() - v.at > 120000) load(c, true); }, 70);
}, { passive: true });
document.addEventListener("pointerdown", function (e) {
var u = spaUrl(e.target.closest && e.target.closest("a[href]"));
if (!u) return;
var c = u.href.split("#")[0], v = lsGet(c);
if (!v || Date.now() - v.at > 120000) load(c, true);
}, { passive: true });

runPage();
seenAdd(location.pathname + location.search);
})();
