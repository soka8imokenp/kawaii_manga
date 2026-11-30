//! Statik fayllar (CSS, JS, shriftlar, rasmlar) build paytida tayyorlanadi va binarga joylanadi:
//! - nomiga mazmun xeshi qo'shiladi (`app.3f9c1a2b7e.css`) — fayl o'zgarmaydi, shuning uchun 1 yil keshlanadi
//!   (KAWAII_STANDARD §14), yangi versiyada nomi o'zgaradi;
//! - CSS/JS/SVG kichraytiriladi va oldindan brotli (11) va gzip (9) bilan siqiladi — server so'rov paytida siqmaydi;
//! - CSS ichidagi `@fonts/x.woff2`, `@img/...` havolalari xeshli manzillarga almashtiriladi;
//! - `<head>` dagi kichik mavzu skriptining SHA-256 si CSP uchun hisoblanadi.
//!
//! Natija: `$OUT_DIR/assets.rs` (`src/assets.rs` uni `include!` qiladi).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets");
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();

    // 1) CSS/JS'dan boshqa fayllar avval — ularning xeshli nomi CSS ichiga yoziladi
    let mut map: BTreeMap<String, String> = BTreeMap::new(); // mantiqiy nom → URL
    let mut entries = Vec::new();
    let (text, binary): (Vec<_>, Vec<_>) =
        files.iter().partition(|p| matches!(ext(p), "css" | "js"));
    for p in binary.into_iter().chain(text) {
        let logical = p
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if logical == "theme.js" {
            continue; // `<head>` ga inline qo'yiladi (pastda)
        }
        let mut bytes = std::fs::read(p).unwrap();
        match ext(p) {
            "css" => {
                bytes =
                    minify_css(&substitute(&String::from_utf8(bytes).unwrap(), &map)).into_bytes()
            }
            // Tayyor kichraytirilgan kutubxonalar (`vendor/*.min.js`) o'zgartirilmaydi
            "js" if !logical.ends_with(".min.js") => {
                bytes = minify_js(&String::from_utf8(bytes).unwrap()).into_bytes()
            }
            _ => {}
        }
        let hash = format!("{:016x}", fnv1a(&bytes));
        let (stem, e) = logical.rsplit_once('.').unwrap();
        let url = format!("/a/{stem}.{}.{e}", &hash[..10]);
        map.insert(logical.clone(), url.clone());
        entries.push((logical, url, bytes));
    }

    let mut code = String::from(
        "// build.rs yaratgan fayl — tahrirlamang.\n\npub static ASSETS: &[Asset] = &[\n",
    );
    for (i, (logical, url, bytes)) in entries.iter().enumerate() {
        let raw = out.join(format!("asset{i}"));
        std::fs::write(&raw, bytes).unwrap();
        let compressible = matches!(logical.rsplit('.').next(), Some("css" | "js" | "svg"));
        let (br, gz) = if compressible {
            let br = brotli_bytes(bytes);
            let gz = gzip_bytes(bytes);
            std::fs::write(out.join(format!("asset{i}.br")), &br).unwrap();
            std::fs::write(out.join(format!("asset{i}.gz")), &gz).unwrap();
            (
                format!("Some(include_bytes!(concat!(env!(\"OUT_DIR\"), \"/asset{i}.br\")))"),
                format!("Some(include_bytes!(concat!(env!(\"OUT_DIR\"), \"/asset{i}.gz\")))"),
            )
        } else {
            ("None".into(), "None".into())
        };
        writeln!(
            code,
            "    Asset {{ name: {logical:?}, url: {url:?}, mime: {:?}, raw: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/asset{i}\")), br: {br}, gz: {gz} }},",
            mime(logical)
        )
        .unwrap();
    }
    code.push_str("];\n\n/// Mantiqiy nom (`app.css`, `img/rank/gold.webp`) → xeshli URL.\npub const fn url(name: &str) -> &'static str {\n    match name.as_bytes() {\n");
    for (logical, url) in &map {
        writeln!(code, "        b{logical:?} => {url:?},").unwrap();
    }
    code.push_str("        _ => panic!(\"noma'lum statik fayl\"),\n    }\n}\n");

    // Mavzu skripti: sahifa chizilishidan oldin `dark` klassini qo'yadi (oq "miltillash" bo'lmasin)
    let theme = minify_js(&std::fs::read_to_string(root.join("theme.js")).unwrap());
    let sha = {
        use base64::Engine;
        use sha2::Digest;
        base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(theme.as_bytes()))
    };
    writeln!(code, "\npub const THEME_SCRIPT: &str = {theme:?};\npub const THEME_SCRIPT_SHA256: &str = {sha:?};").unwrap();
    std::fs::write(out.join("assets.rs"), code).unwrap();
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if !p.file_name().unwrap().to_string_lossy().starts_with('.') {
            out.push(p);
        }
    }
}

fn ext(p: &Path) -> &str {
    p.extension().and_then(|e| e.to_str()).unwrap_or("")
}

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

fn fnv1a(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325u64, |h, &x| {
        (h ^ x as u64).wrapping_mul(0x100000001b3)
    })
}

/// `@fonts/x.woff2` → `/a/fonts/x.<xesh>.woff2` (faqat ma'lum fayllar; noma'lum bo'lsa build yiqiladi).
fn substitute(css: &str, map: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("\"@") {
        out.push_str(&rest[..i + 1]);
        let tail = &rest[i + 2..];
        let end = tail.find('"').expect("yopilmagan qo'shtirnoq");
        let name = &tail[..end];
        let url = map
            .get(name)
            .unwrap_or_else(|| panic!("CSS: noma'lum fayl @{name}"));
        out.push_str(url);
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// Oddiy, xavfsiz CSS kichraytirish: izohlar, ortiqcha bo'shliqlar va `;}` dagi nuqta-vergul.
fn minify_css(src: &str) -> String {
    let mut s = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut in_str: Option<char> = None;
    while let Some(c) = chars.next() {
        if let Some(q) = in_str {
            s.push(c);
            if c == q {
                in_str = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                in_str = Some(c);
                s.push(c);
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
            }
            c if c.is_whitespace() => {
                if !s.ends_with(|p: char| p.is_whitespace() || "{}:;,>(".contains(p))
                    && !s.is_empty()
                {
                    s.push(' ');
                }
            }
            '{' | '}' | ';' | ',' | '>' | ')' => {
                while s.ends_with(' ') {
                    s.pop();
                }
                if c == '}' && s.ends_with(';') {
                    s.pop();
                }
                s.push(c);
            }
            ':' => {
                // selektordagi `a :hover` ma'nosi boshqa — faqat oldingi bo'shliq qoldiriladi
                s.push(c);
            }
            _ => s.push(c),
        }
    }
    s.trim().to_string()
}

/// JS: faqat bo'sh qatorlar, qator boshidagi bo'shliq va `//` bilan boshlanadigan izoh qatorlari olib tashlanadi
/// (kod ma'nosiga tegmaydi).
fn minify_js(src: &str) -> String {
    src.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn brotli_bytes(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut w = brotli::CompressorWriter::new(&mut out, 4096, 11, 22);
        w.write_all(b).unwrap();
    }
    out
}

fn gzip_bytes(b: &[u8]) -> Vec<u8> {
    let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    w.write_all(b).unwrap();
    w.finish().unwrap()
}
