//! Hamma uchun bir xil sahifalar keshi: HTML bir marta chiziladi va brotli/gzip bilan siqiladi, `TTL` davomida
//! tayyor baytlar beriladi (har so'rovda chizish va siqish yo'q). Kirgan foydalanuvchiga xos sahifalar bu yerdan
//! o'tmaydi.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};

use crate::views::layout::html_headers;

/// Nisbiy vaqtlar ("5 daqiqa oldin") eskirmasligi uchun qisqa.
const TTL: Duration = Duration::from_secs(30);

struct Entry {
    at: Instant,
    raw: Bytes,
    br: Bytes,
    gz: Bytes,
}

pub struct PageCache {
    entry: Mutex<Option<Arc<Entry>>>,
}

impl PageCache {
    pub const fn new() -> Self {
        Self {
            entry: Mutex::new(None),
        }
    }

    /// Keshdagi (yoki yangi chizilgan) sahifa — mijoz qabul qiladigan siqishda.
    pub fn serve(&self, req: &HeaderMap, render: impl FnOnce() -> String) -> Response {
        let entry = {
            let mut slot = self.entry.lock().unwrap_or_else(|e| e.into_inner());
            match slot.as_ref() {
                Some(e) if e.at.elapsed() < TTL => e.clone(),
                _ => {
                    let raw = render().into_bytes();
                    let e = Arc::new(Entry {
                        at: Instant::now(),
                        br: brotli(&raw).into(),
                        gz: gzip(&raw).into(),
                        raw: raw.into(),
                    });
                    *slot = Some(e.clone());
                    e
                }
            }
        };
        let (body, enc) = match negotiate(req) {
            Some("br") => (entry.br.clone(), Some("br")),
            Some("gzip") => (entry.gz.clone(), Some("gzip")),
            _ => (entry.raw.clone(), None),
        };
        (html_headers(enc), body).into_response()
    }
}

/// `Accept-Encoding` dan eng yaxshisi: brotli, keyin gzip.
pub fn negotiate(req: &HeaderMap) -> Option<&'static str> {
    let accept = req
        .get(header::ACCEPT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let has = |enc: &str| {
        accept.split(',').any(|p| {
            let mut it = p.split(';');
            it.next().is_some_and(|t| t.trim() == enc)
                && !it.any(|q| matches!(q.trim(), "q=0" | "q=0.0" | "q=0.00" | "q=0.000"))
        })
    };
    if has("br") {
        Some("br")
    } else if has("gzip") {
        Some("gzip")
    } else {
        None
    }
}

fn brotli(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::with_capacity(b.len() / 4);
    {
        let mut w = brotli::CompressorWriter::new(&mut out, 4096, 9, 22);
        w.write_all(b).expect("brotli");
    }
    out
}

fn gzip(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut w =
        flate2::write::GzEncoder::new(Vec::with_capacity(b.len() / 3), flate2::Compression::best());
    w.write_all(b).expect("gzip");
    w.finish().expect("gzip")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(v: &str) -> HeaderMap {
        let mut m = HeaderMap::new();
        m.insert(header::ACCEPT_ENCODING, v.parse().unwrap());
        m
    }

    #[test]
    fn picks_best_encoding() {
        assert_eq!(negotiate(&h("gzip, deflate, br")), Some("br"));
        assert_eq!(negotiate(&h("gzip")), Some("gzip"));
        assert_eq!(negotiate(&h("br;q=0, gzip")), Some("gzip"));
        assert_eq!(negotiate(&h("identity")), None);
        assert_eq!(negotiate(&HeaderMap::new()), None);
    }

    #[test]
    fn renders_once_within_ttl() {
        let c = PageCache::new();
        let n = std::cell::Cell::new(0);
        for _ in 0..3 {
            c.serve(&h("br"), || {
                n.set(n.get() + 1);
                "<p>salom</p>".into()
            });
        }
        assert_eq!(n.get(), 1);
    }
}
