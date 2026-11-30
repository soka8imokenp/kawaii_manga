//! Izoh, sharh va boshqa foydalanuvchi matnlari: umumiy muharrir (`app.js` `[data-rich]`) cheklangan HTML yozadi —
//! qalin, kursiv, tagiga chizilgan, o'chirilgan, spoyler (faqat belgilangan so'zlar), iqtibos, havola, yangi qator.
//! Server yozishda ham, ko'rsatishda ham shu ro'yxat bo'yicha tozalaydi (`ammonia`): skript, uslub, rasm va boshqa
//! teglar o'tmaydi. Eski oddiy matn (tegsiz) — qatorlari saqlanib ko'rsatiladi.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use maud::PreEscaped;

static CLEANER: LazyLock<ammonia::Builder<'static>> = LazyLock::new(|| {
    let mut b = ammonia::Builder::empty();
    b.tags(HashSet::from(["b", "strong", "i", "em", "u", "s", "strike", "del", "br", "p", "div", "blockquote", "a", "span"]))
        .tag_attributes(HashMap::from([("a", HashSet::from(["href"]))]))
        .allowed_classes(HashMap::from([("span", HashSet::from(["spoiler"]))]))
        .url_schemes(HashSet::from(["https", "http"]))
        .link_rel(Some("nofollow noopener ugc"))
        .set_tag_attribute_value("a", "target", "_blank");
    b
});

/// bo'sh qatorlar olib tashlanadi — blokning o'z oralig'i bor, aks holda ikki baravar bo'shliq qoladi.
pub fn clean(html: &str) -> String {
    tidy_blocks(&CLEANER.clean(html).to_string())
}

fn tidy_blocks(s: &str) -> String {
    let mut out = s.to_string();
    for tag in ["blockquote", "p", "div"] {
        let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
        loop {
            let before = out.len();
            for br in ["<br>", "<br/>", "<br />"] {
                out = out.replace(&format!("{br}{open}"), &open).replace(&format!("{close}{br}"), &close);
                out = out.replace(&format!("{br} {open}"), &open).replace(&format!("{close} {br}"), &close);
            }
            if out.len() == before {
                break;
            }
        }
    }
    out.trim().trim_start_matches("<br>").trim_end_matches("<br>").to_string()
}

/// Ko'rsatish: teg bo'lsa — tozalangan HTML, bo'lmasa — oddiy matn (qatorlar `<br>` bilan).
pub fn render(body: &str) -> PreEscaped<String> {
    if body.contains('<') {
        PreEscaped(clean(body))
    } else {
        let esc = body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
        PreEscaped(esc.trim().replace('\n', "<br>"))
    }
}

/// Qisqa ko'rinish (bosh sahifa kartalari): formatlashsiz oddiy matn, faqat spoylerlar saqlanadi (yashirin ko'rinadi).
/// Ko'pi bilan `max` ko'rinadigan belgi, oxirida "…". Natija xavfsiz HTML.
pub fn excerpt(body: &str, max: usize) -> PreEscaped<String> {
    let html = if body.contains('<') { clean(body) } else { body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") };
    let mut out = String::new();
    let (mut n, mut in_spoiler, mut i) = (0usize, false, 0usize);
    let mut last_space = false;
    let b = html.as_bytes();
    while i < html.len() {
        if b[i] == b'<' {
            let end = html[i..].find('>').map_or(html.len(), |e| i + e + 1);
            let tag = &html[i..end];
            if tag.starts_with("<span class=\"spoiler\"") {
                out.push_str("<span class=\"spoiler\">");
                in_spoiler = true;
            } else if tag == "</span>" && in_spoiler {
                out.push_str("</span>");
                in_spoiler = false;
            } else if matches!(tag, "<br>" | "<br/>" | "<br />") || tag.starts_with("</p") || tag.starts_with("</div") || tag.starts_with("</blockquote") {
                if !last_space && n > 0 { out.push(' '); last_space = true; }
            }
            i = end;
            continue;
        }
        // HTML belgisi (&amp; …) — bitta ko'rinadigan belgi
        let (piece, len) = if b[i] == b'&' {
            let e = html[i..].find(';').map_or(1, |e| e + 1);
            (&html[i..i + e], e)
        } else {
            let c = html[i..].chars().next().unwrap_or(' ');
            (&html[i..i + c.len_utf8()], c.len_utf8())
        };
        let space = piece.trim().is_empty() || piece == "&nbsp;";
        if space {
            if !last_space && n > 0 { out.push(' '); last_space = true; }
        } else {
            if n >= max {
                if in_spoiler { out.push_str("</span>"); }
                out.push('…');
                return PreEscaped(out.trim_end().to_string());
            }
            out.push_str(piece);
            n += 1;
            last_space = false;
        }
        i += len;
    }
    if in_spoiler { out.push_str("</span>"); }
    PreEscaped(out.trim().to_string())
}

/// Ko'rinadigan matn uzunligi (teglarsiz) — bo'sh yoki juda uzun yozuvni rad etish uchun.
pub fn text_len(html: &str) -> usize {
    let mut n = 0;
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag && !c.is_whitespace() => n += 1,
            _ => {}
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_formatting_drops_the_rest() {
        let html = r#"<b>Qalin</b> <span class="spoiler">sir</span> <span class="x" style="color:red">oddiy</span><script>alert(1)</script><img src=x onerror=alert(1)><a href="javascript:alert(1)">yomon</a><a href="https://kawaii.uz">yaxshi</a>"#;
        let out = clean(html);
        assert!(out.contains("<b>Qalin</b>"));
        assert!(out.contains(r#"<span class="spoiler">sir</span>"#));
        assert!(!out.contains("style") && !out.contains("class=\"x\"") && !out.contains("script") && !out.contains("img"));
        assert!(!out.contains("javascript"));
        assert!(out.contains(r#"href="https://kawaii.uz""#) && out.contains("nofollow"));
    }

    #[test]
    fn excerpt_is_plain_text_with_spoilers() {
        let e = excerpt("<div><b>naruto eng</b> zori shu chunki menga <strike>yoqadi</strike>&nbsp;<span class=\"spoiler\">sir</span></div>", 200).0;
        assert_eq!(e, "naruto eng zori shu chunki menga yoqadi <span class=\"spoiler\">sir</span>");
        assert_eq!(excerpt("abcdef", 3).0, "abc…");
        assert_eq!(excerpt("a<b>&lt;</b>", 10).0, "a&lt;");
    }

    #[test]
    fn no_double_gap_around_quotes() {
        assert_eq!(clean("a<br><br><blockquote>q</blockquote><br>b"), "a<blockquote>q</blockquote>b");
    }

    #[test]
    fn plain_text_keeps_lines() {
        assert_eq!(render("bir\nikki").0, "bir<br>ikki");
        assert_eq!(text_len("<b> a </b><br>b"), 2);
    }
}
