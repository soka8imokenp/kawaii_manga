// Sahifa chizilishidan oldin: saqlangan yoki tizim mavzusi (oq "miltillash" bo'lmasin). <head> ga inline qo'yiladi.
(function () {
var t = null;
try { t = localStorage.getItem("theme"); } catch (e) {}
if (t !== "light" && t !== "dark") t = matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
document.documentElement.classList.toggle("dark", t === "dark");
// Telefon panellari (PWA'da status bar) — mavzu foniga teng
var m = document.querySelector('meta[name="theme-color"]');
if (m) m.setAttribute("content", t === "dark" ? "#000000" : "#ffffff");
})();
