//! # Rasmlar: `<img src>` manbalari
//!
//! Manba — fayl yo'li (`/abs/a.png`, `rasm.png`, `file:///…`) yoki
//! `data:image/png;base64,…`. PNG va JPEG o'zimizning o'quvchilarimiz bilan ochiladi va
//! keshlanadi: har bir manba bir marta o'qiladi, har bir o'lchamdagi nusxasi ham
//! bir marta tayyorlanadi.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::png::Image;
use crate::raster::Bitmap;

/// Kesh kaliti: (rasm manzili, kenglik, balandlik, eng yaqin piksel).
type ScaleKey = (usize, usize, usize, bool);

thread_local! {
    static SOURCES: RefCell<HashMap<String, Option<Rc<Image>>>> = RefCell::new(HashMap::new());
    static SCALED: RefCell<HashMap<ScaleKey, Rc<Bitmap>>> = RefCell::new(HashMap::new());
}

/// Manbani o'qiydi (keshdan). O'qib bo'lmasa — `None` (alt matn yo'q, bo'sh joy).
pub fn load(src: &str) -> Option<Rc<Image>> {
    if let Some(found) = SOURCES.with(|s| s.borrow().get(src).cloned()) {
        return found;
    }
    let img = read(src)
        .and_then(|bytes| {
            if bytes.starts_with(&[0xFF, 0xD8]) {
                crate::jpeg::decode(&bytes)
            } else {
                crate::png::decode(&bytes)
            }
        })
        .map(Rc::new);
    SOURCES.with(|s| s.borrow_mut().insert(src.to_owned(), img.clone()));
    img
}

fn read(src: &str) -> Option<Vec<u8>> {
    if let Some(rest) = src.strip_prefix("data:") {
        let (meta, data) = rest.split_once(',')?;
        return if meta.ends_with(";base64") {
            base64(data)
        } else {
            Some(crate::style::percent_decode(data).into_bytes())
        };
    }
    let path = src.strip_prefix("file://").unwrap_or(src);
    std::fs::read(path).ok()
}

/// Base64 (bo'shliqlar va `=` e'tiborsiz).
pub fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// `w × h` piksellik nusxa (keshdan). Kesh juda kattalashsa tozalanadi.
pub fn scaled(img: &Rc<Image>, w: usize, h: usize, nearest: bool) -> Rc<Bitmap> {
    let key = (Rc::as_ptr(img) as usize, w, h, nearest);
    SCALED.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(b) = c.get(&key) {
            return b.clone();
        }
        if c.len() > 64 {
            c.clear();
        }
        let b = Rc::new(if nearest {
            Bitmap::nearest(img.w, img.h, &img.rgba, w, h)
        } else {
            Bitmap::scaled(img.w, img.h, &img.rgba, w, h)
        });
        c.insert(key, b.clone());
        b
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes() {
        assert_eq!(base64("TnVy").unwrap(), b"Nur");
        assert_eq!(base64("TnVyIQ==").unwrap(), b"Nur!");
        assert!(base64("a*b").is_none());
    }

    #[test]
    fn data_url_png_loads() {
        // 2×1: qizil va yarim shaffof ko'k.
        let rgba = [255, 0, 0, 255, 0, 0, 255, 128];
        let png = crate::png::encode_rgba(2, 1, &rgba);
        let url = format!("data:image/png;base64,{}", encode64(&png));
        let img = load(&url).expect("ochildi");
        assert_eq!((img.w, img.h), (2, 1));
        assert_eq!(img.rgba, rgba);
        assert!(load("/yoq/fayl.png").is_none());
    }

    fn encode64(b: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for ch in b.chunks(3) {
            let n = (u32::from(ch[0]) << 16)
                | (u32::from(*ch.get(1).unwrap_or(&0)) << 8)
                | u32::from(*ch.get(2).unwrap_or(&0));
            for i in 0..4 {
                if i <= ch.len() {
                    s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }
}
