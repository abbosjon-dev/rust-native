//! # TrueType shriftlar: o'qish, o'lchash va harflarni chizish
//!
//! Faqat kerakli jadvallar: `head`, `hhea`, `maxp`, `hmtx`, `cmap` (4 va 12-format),
//! `loca`, `glyf` (oddiy va tarkibli harflar). Harf konturi kvadratik egri
//! chiziqlardan iborat — ularni [`crate::raster::Path`] ga aylantiramiz.
//! Tayyor harf niqoblari keshda saqlanadi.
//!
//! Asosiy shriftda yo'q belgilar (belgilar, xitoycha, emoji) zaxira shriftlardan
//! olinadi. Rangli emoji (`CBLC`/`CBDT` — Noto Color Emoji) — harf o'rnida PNG rasm:
//! uni ochib, kerakli o'lchamga kichraytiramiz.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use crate::bidi;
use crate::gpos::Gpos;
use crate::gsub::{Gsub, Slot};
use crate::raster::{Bitmap, Canvas, Clip, Color, Mask, Path, pt, rasterize};

pub struct Font {
    data: Vec<u8>,
    pub units_per_em: f32,
    pub ascender: f32,
    pub descender: f32,
    num_h_metrics: u16,
    /// Konturlar (`loca`, `glyf`, uzun loca) — rangli emoji shriftida yo'q.
    outlines: Option<(usize, usize, bool)>,
    hmtx: usize,
    cmap: Cmap,
    color: Option<ColorTables>,
    /// Ketma-ketliklarni birlashtirish (faqat rangli shriftda: emoji).
    gsub: Option<Gsub>,
    /// Kerning va belgilarni ulash (oddiy shriftlar).
    gpos: Option<Gpos>,
}

/// Rangli harflar: `CBLC` (indeks) va `CBDT` (PNG ma'lumotlar), tanlangan o'lcham.
struct ColorTables {
    cblc: usize,
    cbdt: usize,
    /// Tanlangan `BitmapSize` yozuvi (CBLC ichida).
    strike: usize,
    ppem: f32,
}

/// Rangli harf o'lchamlari (`ppem` pikselda): kenglik, balandlik, chap va yuqori chekka.
#[derive(Debug, Clone, Copy)]
pub struct BitmapMetrics {
    pub w: u8,
    pub h: u8,
    pub bearing_x: i8,
    pub bearing_y: i8,
}

enum Cmap {
    Format4(usize),
    Format12(usize),
}

pub(crate) fn u16_at(d: &[u8], o: usize) -> u16 {
    d.get(o..o + 2)
        .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

fn i16_at(d: &[u8], o: usize) -> i16 {
    u16_at(d, o) as i16
}

pub(crate) fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

impl Font {
    pub fn parse(data: Vec<u8>) -> Option<Font> {
        // Shriftlar to'plami (.ttc): birinchi shrift.
        let base = if data.get(..4)? == b"ttcf" {
            u32_at(&data, 12) as usize
        } else {
            0
        };
        let tables = u16_at(&data, base + 4) as usize;
        let mut find = HashMap::new();
        for i in 0..tables {
            let rec = base + 12 + 16 * i;
            let tag = data.get(rec..rec + 4)?;
            find.insert(
                [tag[0], tag[1], tag[2], tag[3]],
                u32_at(&data, rec + 8) as usize,
            );
        }
        let t = |name: &[u8; 4]| find.get(name).copied();
        let head = t(b"head")?;
        let hhea = t(b"hhea")?;
        let cmap_off = t(b"cmap")?;
        let units_per_em = f32::from(u16_at(&data, head + 18));
        let mut cmap = None;
        let n = u16_at(&data, cmap_off + 2) as usize;
        for i in 0..n {
            let rec = cmap_off + 4 + 8 * i;
            let (platform, encoding) = (u16_at(&data, rec), u16_at(&data, rec + 2));
            let sub = cmap_off + u32_at(&data, rec + 4) as usize;
            match (platform, encoding, u16_at(&data, sub)) {
                (3 | 0, 10 | 4 | 6, 12) => cmap = Some(Cmap::Format12(sub)),
                (3 | 0, 1 | 3, 4) if cmap.is_none() => cmap = Some(Cmap::Format4(sub)),
                _ => {}
            }
        }
        let outlines = match (t(b"loca"), t(b"glyf")) {
            (Some(loca), Some(glyf)) => Some((loca, glyf, i16_at(&data, head + 50) == 1)),
            _ => None,
        };
        // Rangli harflar: eng katta o'lchamdagi to'plamni tanlaymiz.
        let color = match (t(b"CBLC"), t(b"CBDT")) {
            (Some(cblc), Some(cbdt)) => (0..u32_at(&data, cblc + 4) as usize)
                .map(|i| cblc + 8 + 48 * i)
                .max_by_key(|&rec| data.get(rec + 45).copied().unwrap_or(0))
                .map(|strike| ColorTables {
                    cblc,
                    cbdt,
                    strike,
                    ppem: f32::from(data.get(strike + 45).copied().unwrap_or(1).max(1)),
                }),
            _ => None,
        };
        if outlines.is_none() && color.is_none() {
            return None;
        }
        let gsub = match (&color, t(b"GSUB")) {
            (Some(_), Some(g)) => Gsub::parse(&data, g),
            _ => None,
        };
        let gpos = match (&color, t(b"GPOS")) {
            (None, Some(g)) if std::env::var_os("NUR_NO_GPOS").is_none() => Gpos::parse(&data, g),
            _ => None,
        };
        Some(Font {
            units_per_em,
            ascender: f32::from(i16_at(&data, hhea + 4)) / units_per_em,
            descender: f32::from(i16_at(&data, hhea + 6)) / units_per_em,
            num_h_metrics: u16_at(&data, hhea + 34),
            outlines,
            hmtx: t(b"hmtx")?,
            cmap: cmap?,
            color,
            gsub,
            gpos,
            data,
        })
    }

    /// Rangli shriftmi (emoji).
    pub fn is_color(&self) -> bool {
        self.color.is_some()
    }

    /// Rangli harf: PNG ma'lumotlari, o'lchamlari va to'plam `ppem`i.
    pub fn color_glyph(&self, gid: u16) -> Option<(&[u8], BitmapMetrics, f32)> {
        let c = self.color.as_ref()?;
        let d = &self.data;
        let array = c.cblc + u32_at(d, c.strike) as usize;
        let count = u32_at(d, c.strike + 8) as usize;
        let big = |o: usize| BitmapMetrics {
            h: d.get(o).copied().unwrap_or(0),
            w: d.get(o + 1).copied().unwrap_or(0),
            bearing_x: d.get(o + 2).copied().unwrap_or(0) as i8,
            bearing_y: d.get(o + 3).copied().unwrap_or(0) as i8,
        };
        for i in 0..count {
            let e = array + 8 * i;
            let (first, last) = (u16_at(d, e), u16_at(d, e + 2));
            if !(first..=last).contains(&gid) {
                continue;
            }
            let sub = array + u32_at(d, e + 4) as usize;
            let (index_format, image_format) = (u16_at(d, sub), u16_at(d, sub + 2));
            let data_at = c.cbdt + u32_at(d, sub + 4) as usize;
            let k = usize::from(gid - first);
            // Rasm boshi va (format 2/5 da) indeksdagi o'lchamlar.
            let (start, shared) = match index_format {
                1 => (data_at + u32_at(d, sub + 8 + 4 * k) as usize, None),
                3 => (data_at + u16_at(d, sub + 8 + 2 * k) as usize, None),
                2 => {
                    let size = u32_at(d, sub + 8) as usize;
                    (data_at + k * size, Some(big(sub + 12)))
                }
                4 => {
                    let n = u32_at(d, sub + 8) as usize;
                    let pos = (0..n).find(|&j| u16_at(d, sub + 12 + 4 * j) == gid)?;
                    (data_at + u16_at(d, sub + 14 + 4 * pos) as usize, None)
                }
                5 => {
                    let size = u32_at(d, sub + 8) as usize;
                    let n = u32_at(d, sub + 20) as usize;
                    let pos = (0..n).find(|&j| u16_at(d, sub + 24 + 2 * j) == gid)?;
                    (data_at + pos * size, Some(big(sub + 12)))
                }
                _ => return None,
            };
            let (metrics, png_at) = match image_format {
                17 => (big(start), start + 5),
                18 => (big(start), start + 8),
                19 => (shared?, start),
                _ => return None,
            };
            let len = u32_at(d, png_at) as usize;
            let png = d.get(png_at + 4..png_at + 4 + len)?;
            return Some((png, metrics, c.ppem));
        }
        None
    }

    pub fn glyph_id(&self, c: char) -> u16 {
        let d = &self.data;
        let c = c as u32;
        match self.cmap {
            Cmap::Format4(s) => {
                if c > 0xFFFF {
                    return 0;
                }
                let segs = u16_at(d, s + 6) as usize / 2;
                let ends = s + 14;
                let starts = ends + 2 * segs + 2;
                let deltas = starts + 2 * segs;
                let ranges = deltas + 2 * segs;
                for i in 0..segs {
                    let end = u32::from(u16_at(d, ends + 2 * i));
                    if end < c {
                        continue;
                    }
                    let start = u32::from(u16_at(d, starts + 2 * i));
                    if start > c {
                        return 0;
                    }
                    let delta = u16_at(d, deltas + 2 * i);
                    let range = u16_at(d, ranges + 2 * i) as usize;
                    if range == 0 {
                        return (c as u16).wrapping_add(delta);
                    }
                    let at = ranges + 2 * i + range + 2 * (c - start) as usize;
                    let g = u16_at(d, at);
                    return if g == 0 { 0 } else { g.wrapping_add(delta) };
                }
                0
            }
            Cmap::Format12(s) => {
                let groups = u32_at(d, s + 12) as usize;
                for i in 0..groups {
                    let g = s + 16 + 12 * i;
                    let (start, end) = (u32_at(d, g), u32_at(d, g + 4));
                    if (start..=end).contains(&c) {
                        return (u32_at(d, g + 8) + c - start) as u16;
                    }
                }
                0
            }
        }
    }

    /// Harf kengligi (em ulushida).
    pub fn advance(&self, gid: u16) -> f32 {
        let i = gid.min(self.num_h_metrics.saturating_sub(1)) as usize;
        f32::from(u16_at(&self.data, self.hmtx + 4 * i)) / self.units_per_em
    }

    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        let (loca, glyf, long) = self.outlines?;
        let g = gid as usize;
        let (a, b) = if long {
            (
                u32_at(&self.data, loca + 4 * g) as usize,
                u32_at(&self.data, loca + 4 * g + 4) as usize,
            )
        } else {
            (
                u16_at(&self.data, loca + 2 * g) as usize * 2,
                u16_at(&self.data, loca + 2 * g + 2) as usize * 2,
            )
        };
        (b > a).then_some((glyf + a, glyf + b))
    }

    /// Harf konturi: `scale` — piksel/birlik, y pastga qaragan, (0,0) — tayanch chiziq.
    pub fn outline(&self, gid: u16, scale: f32) -> Path {
        let mut path = Path::new();
        self.outline_into(gid, &mut path, [scale, 0.0, 0.0, -scale, 0.0, 0.0], 0);
        path.finish()
    }

    /// `m` — [a, b, c, d, e, f]: x' = a·x + c·y + e, y' = b·x + d·y + f.
    fn outline_into(&self, gid: u16, path: &mut Path, m: [f32; 6], depth: u8) {
        let Some((start, _)) = self.glyph_range(gid) else {
            return;
        };
        let d = &self.data;
        let contours = i16_at(d, start);
        if contours < 0 {
            if depth < 4 {
                self.composite(start, path, m, depth);
            }
            return;
        }
        let contours = contours as usize;
        let ends: Vec<usize> = (0..contours)
            .map(|i| u16_at(d, start + 10 + 2 * i) as usize)
            .collect();
        let Some(&last) = ends.last() else { return };
        let n = last + 1;
        let ins_len = u16_at(d, start + 10 + 2 * contours) as usize;
        let mut o = start + 12 + 2 * contours + ins_len;
        let mut flags = Vec::with_capacity(n);
        while flags.len() < n {
            let f = d.get(o).copied().unwrap_or(0);
            o += 1;
            flags.push(f);
            if f & 8 != 0 {
                let rep = d.get(o).copied().unwrap_or(0);
                o += 1;
                for _ in 0..rep {
                    flags.push(f);
                }
            }
        }
        flags.truncate(n);
        let mut coords = |short: u8, same: u8| -> Vec<i32> {
            let mut v = 0i32;
            let mut out = Vec::with_capacity(n);
            for &f in &flags {
                if f & short != 0 {
                    let b = i32::from(d.get(o).copied().unwrap_or(0));
                    o += 1;
                    v += if f & same != 0 { b } else { -b };
                } else if f & same == 0 {
                    v += i32::from(i16_at(d, o));
                    o += 2;
                }
                out.push(v);
            }
            out
        };
        let xs = coords(2, 16);
        let ys = coords(4, 32);
        let tr = |i: usize| {
            let (x, y) = (xs[i] as f32, ys[i] as f32);
            pt(m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
        };
        let mut first = 0;
        for &end in &ends {
            if end < first || end >= n {
                break;
            }
            let idx: Vec<usize> = (first..=end).collect();
            first = end + 1;
            let on = |i: usize| flags[i] & 1 != 0;
            // Kontur boshlanadigan nuqta: birinchi "egri ustidagi" nuqta
            // yoki ikki boshqaruv nuqtasi o'rtasi.
            let len = idx.len();
            let start_k = (0..len).find(|&k| on(idx[k]));
            let (begin, rot) = match start_k {
                Some(k) => (tr(idx[k]), k),
                None => {
                    let (a, b) = (tr(idx[0]), tr(idx[1 % len]));
                    (pt((a.x + b.x) / 2.0, (a.y + b.y) / 2.0), 0)
                }
            };
            path.move_to(begin);
            let mut ctrl: Option<crate::raster::Point> = None;
            for step in 1..=len {
                let i = idx[(rot + step) % len];
                let p = tr(i);
                if on(i) {
                    match ctrl.take() {
                        Some(c) => path.quad_to(c, p),
                        None => path.line_to(p),
                    }
                } else {
                    if let Some(c) = ctrl {
                        let mid = pt((c.x + p.x) / 2.0, (c.y + p.y) / 2.0);
                        path.quad_to(c, mid);
                    }
                    ctrl = Some(p);
                }
            }
            if let Some(c) = ctrl {
                path.quad_to(c, begin);
            }
            path.close();
        }
    }

    fn composite(&self, start: usize, path: &mut Path, m: [f32; 6], depth: u8) {
        let d = &self.data;
        let mut o = start + 10;
        loop {
            let flags = u16_at(d, o);
            let gid = u16_at(d, o + 2);
            o += 4;
            let (dx, dy) = if flags & 1 != 0 {
                let r = (f32::from(i16_at(d, o)), f32::from(i16_at(d, o + 2)));
                o += 4;
                r
            } else {
                let r = (
                    f32::from(d.get(o).copied().unwrap_or(0) as i8),
                    f32::from(d.get(o + 1).copied().unwrap_or(0) as i8),
                );
                o += 2;
                r
            };
            let f2 = |o: usize| f32::from(i16_at(d, o)) / 16384.0;
            let (mut a, mut b, mut c, mut dd) = (1.0, 0.0, 0.0, 1.0);
            if flags & 8 != 0 {
                a = f2(o);
                dd = a;
                o += 2;
            } else if flags & 0x40 != 0 {
                a = f2(o);
                dd = f2(o + 2);
                o += 4;
            } else if flags & 0x80 != 0 {
                a = f2(o);
                b = f2(o + 2);
                c = f2(o + 4);
                dd = f2(o + 6);
                o += 8;
            }
            // Faqat "xy siljish" turini qo'llaymiz (nuqtalarni moslash juda kam uchraydi).
            let (dx, dy) = if flags & 2 != 0 { (dx, dy) } else { (0.0, 0.0) };
            // Tarkibiy qism matritsasi: avval o'z o'zgarishi, keyin otaniki.
            let inner = [a, b, c, dd, dx, dy];
            let combined = [
                m[0] * inner[0] + m[2] * inner[1],
                m[1] * inner[0] + m[3] * inner[1],
                m[0] * inner[2] + m[2] * inner[3],
                m[1] * inner[2] + m[3] * inner[3],
                m[0] * inner[4] + m[2] * inner[5] + m[4],
                m[1] * inner[4] + m[3] * inner[5] + m[5],
            ];
            self.outline_into(gid, path, combined, depth + 1);
            if flags & 0x20 == 0 {
                break;
            }
        }
    }
}

/// Shrift oilasi va qalinligi (`font-family` + `font-weight`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct FaceId {
    pub bold: bool,
    /// [`SANS`], [`MONO`] yoki [`SERIF`].
    pub family: u8,
    /// `font-variant-numeric: tabular-nums` — raqamlar bir xil enda.
    pub tabular: bool,
    /// `font-kerning: none`.
    pub no_kern: bool,
}

pub const SANS: u8 = 0;
pub const MONO: u8 = 1;
pub const SERIF: u8 = 2;

impl From<bool> for FaceId {
    fn from(bold: bool) -> Self {
        Self {
            bold,
            family: SANS,
            ..Self::default()
        }
    }
}

/// Qo'shimcha oilalar shriftlari indekslari: 250 — mono, 251 — mono qalin, 252 — serif, 253 — serif qalin.
const FAMILY_BASE: u8 = 250;
/// `@font-face` shriftlari: `CUSTOM_BASE + 2·k (+1 qalin)`.
const CUSTOM_BASE: u8 = 200;
/// `@font-face` oilalari [`FaceId::family`] da `CUSTOM_FAMILY + k`.
pub const CUSTOM_FAMILY: u8 = 3;

/// `@font-face` ro'yxati: (oila nomi — kichik harflarda, oddiy fayl, qalin fayl).
type FaceList = Vec<(String, Option<String>, Option<String>)>;

thread_local! {
    static FACES: RefCell<FaceList> = const { RefCell::new(Vec::new()) };
}

/// `@font-face { font-family; src: url(...); font-weight }` — oilani ro'yxatga oladi.
pub fn register_face(name: &str, path: &str, bold: bool) {
    let name = name.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
    FACES.with_borrow_mut(|f| {
        let i = match f.iter().position(|e| e.0 == name) {
            Some(i) => i,
            None if f.len() < 24 => {
                f.push((name, None, None));
                f.len() - 1
            }
            None => return,
        };
        let slot = if bold { &mut f[i].2 } else { &mut f[i].1 };
        *slot = Some(path.to_owned());
    });
}

/// `font-family` nomi `@font-face` orqali ro'yxatdan o'tganmi — oila raqami.
pub fn custom_family(name: &str) -> Option<u8> {
    FACES.with_borrow(|f| {
        f.iter()
            .position(|e| e.0 == name)
            .map(|i| CUSTOM_FAMILY + i as u8)
    })
}

const MONO_REGULAR: &[&str] = &[
    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    "/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf",
    "/usr/share/fonts/TTF/LiberationMono-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
];
const MONO_BOLD: &[&str] = &[
    "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
    "/usr/share/fonts/liberation-mono/LiberationMono-Bold.ttf",
    "/usr/share/fonts/TTF/LiberationMono-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSansMono-Bold.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMono-Bold.ttf",
];
const SERIF_REGULAR: &[&str] = &[
    "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
    "/usr/share/fonts/liberation-serif/LiberationSerif-Regular.ttf",
    "/usr/share/fonts/TTF/LiberationSerif-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
    "/usr/share/fonts/TTF/DejaVuSerif.ttf",
    "/usr/share/fonts/dejavu/DejaVuSerif.ttf",
    "/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf",
];
const SERIF_BOLD: &[&str] = &[
    "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
    "/usr/share/fonts/liberation-serif/LiberationSerif-Bold.ttf",
    "/usr/share/fonts/TTF/LiberationSerif-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSerif-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSerif-Bold.ttf",
    "/usr/share/fonts/truetype/noto/NotoSerif-Bold.ttf",
];

/// Oddiy va qalin shrift (ikkinchisi bo'lmasa — birinchisi) va zaxira shriftlar.
pub struct Fonts {
    regular: Font,
    bold: Option<Font>,
    /// Mono va serif oilalari (mono, mono qalin, serif, serif qalin) — kerak bo'lganda o'qiladi.
    families: [OnceCell<Option<Font>>; 4],
    /// Mavjud zaxira shriftlar ro'yxati; har biri birinchi kerak bo'lganda o'qiladi
    /// (emoji shrifti ~10 MB, xitoycha ~17 MB).
    fallback: OnceCell<Vec<(String, OnceCell<Option<Font>>)>>,
    /// (qalin, belgi, keyingi belgi) → (shrift, harf): har kadrda qayta qidirmaslik uchun.
    resolved: RefCell<HashMap<ResolveKey, (u8, u16)>>,
    /// (shrift, harf, o'lcham·8) → tayyor harf.
    cache: RefCell<HashMap<(u8, u16, u32), Glyph>>,
    /// `@font-face` shriftlari (indeks → o'qilgan shrift; dastur davomida yashaydi).
    custom: RefCell<HashMap<u8, Option<&'static Font>>>,
}

/// Tayyor harf: (shrift, harf, belgining matndagi o'rni).
type Shaped = (u8, u16, usize);

/// Joylangan harf (ko'rinish tartibida). O'lchamlar em ulushida: `adv` — kenglik
/// (kerning bilan), `dx`/`dy` — chizish siljishi (ulangan belgilar uchun, y yuqoriga).
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub idx: u8,
    pub gid: u16,
    pub ci: usize,
    pub adv: f32,
    pub dx: f32,
    pub dy: f32,
}

/// (qalin, belgi, keyingi ko'rinish tanlagichi).
type ResolveKey = (FaceId, char, Option<char>);

enum Glyph {
    Mask(Option<Mask>),
    Color(Option<Bitmap>),
}

/// Linux'dagi odatiy joylar. `NUR_FONT` / `NUR_FONT_BOLD` bilan almashtirish mumkin.
const REGULAR: &[&str] = &[
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Regular.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
];
const BOLD: &[&str] = &[
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/freefont/FreeSansBold.ttf",
];

fn load(env: &str, paths: &[&str]) -> Option<Font> {
    let custom = std::env::var(env).ok();
    custom
        .iter()
        .map(String::as_str)
        .chain(paths.iter().copied())
        .find_map(|p| Font::parse(std::fs::read(p).ok()?))
}

/// Zaxira shriftlar (tartib bilan): belgilar, emoji, xitoy-yapon-koreys.
/// `NUR_FONT_FALLBACK=/a.ttf:/b.ttf` bilan ro'yxat boshiga qo'shish mumkin.
const FALLBACK: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/TTF/NotoColorEmoji.ttf",
    "/usr/share/fonts/google-noto-emoji/NotoColorEmoji.ttf",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/wenquanyi/wqy-zenhei/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
];

/// Odatda rangli ko'rinadigan belgilar (Unicode `Emoji_Presentation`): bularda
/// rangli shrift afzal, hatto oddiy shriftda oq-qora nusxasi bo'lsa ham.
fn emoji_presentation(c: char) -> bool {
    matches!(c as u32,
        0x1F004 | 0x1F0CF | 0x1F18E | 0x1F191..=0x1F19A | 0x1F1E6..=0x1F1FF
        | 0x1F201 | 0x1F21A | 0x1F22F | 0x1F232..=0x1F236 | 0x1F238..=0x1F23A
        | 0x1F250 | 0x1F251 | 0x1F300..=0x1F320 | 0x1F32D..=0x1F335
        | 0x1F337..=0x1F37C | 0x1F37E..=0x1F393 | 0x1F3A0..=0x1F3CA
        | 0x1F3CF..=0x1F3D3 | 0x1F3E0..=0x1F3F0 | 0x1F3F4 | 0x1F3F8..=0x1F43E
        | 0x1F440 | 0x1F442..=0x1F4FC | 0x1F4FF..=0x1F53D | 0x1F54B..=0x1F54E
        | 0x1F550..=0x1F567 | 0x1F57A | 0x1F595 | 0x1F596 | 0x1F5A4
        | 0x1F5FB..=0x1F64F | 0x1F680..=0x1F6C5 | 0x1F6CC | 0x1F6D0..=0x1F6D2
        | 0x1F6D5..=0x1F6D7 | 0x1F6DC..=0x1F6DF | 0x1F6EB | 0x1F6EC
        | 0x1F6F4..=0x1F6FC | 0x1F7E0..=0x1F7EB | 0x1F7F0 | 0x1F90C..=0x1F93A
        | 0x1F93C..=0x1F945 | 0x1F947..=0x1F9FF | 0x1FA70..=0x1FAFF
        | 0x231A | 0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x25FD | 0x25FE
        | 0x2614 | 0x2615 | 0x2648..=0x2653 | 0x267F | 0x2693 | 0x26A1 | 0x26AA
        | 0x26AB | 0x26BD | 0x26BE | 0x26C4 | 0x26C5 | 0x26CE | 0x26D4 | 0x26EA
        | 0x26F2 | 0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A | 0x270B
        | 0x2728 | 0x274C | 0x274E | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797
        | 0x27B0 | 0x27BF | 0x2B1B | 0x2B1C | 0x2B50 | 0x2B55)
}

/// Ko'rinmas, kenglik bermaydigan belgilar: variant tanlagichlar, ZWJ va h.k.
fn invisible(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FE00}'..='\u{FE0F}')
}

impl Fonts {
    pub fn system() -> Option<Fonts> {
        Some(Fonts {
            regular: load("NUR_FONT", REGULAR)?,
            bold: load("NUR_FONT_BOLD", BOLD),
            families: Default::default(),
            fallback: OnceCell::new(),
            resolved: RefCell::new(HashMap::new()),
            cache: RefCell::new(HashMap::new()),
            custom: RefCell::new(HashMap::new()),
        })
    }

    /// `@font-face` shrifti (`idx` = `CUSTOM_BASE + 2·k + qalin`), birinchi marta o'qiladi.
    fn custom_font(&self, idx: u8) -> Option<&'static Font> {
        if let Some(f) = self.custom.borrow().get(&idx) {
            return *f;
        }
        let k = usize::from((idx - CUSTOM_BASE) / 2);
        let bold = (idx - CUSTOM_BASE) % 2 == 1;
        let path = FACES.with_borrow(|f| {
            f.get(k)
                .and_then(|e| if bold { e.2.clone() } else { e.1.clone() })
        });
        // Har bir fayl bir marta o'qiladi va dastur oxirigacha kerak.
        let font = path
            .and_then(|p| Font::parse(std::fs::read(p).ok()?))
            .map(|f| &*Box::leak(Box::new(f)));
        self.custom.borrow_mut().insert(idx, font);
        font
    }

    pub fn face(&self, face: impl Into<FaceId>) -> &Font {
        let face = face.into();
        self.font(self.primary(face))
    }

    /// Oila shrifti (yo'q bo'lsa — `None`): `i` — 0 mono, 1 mono qalin, 2 serif, 3 serif qalin.
    fn family_font(&self, i: usize) -> Option<&Font> {
        let cell = self.families.get(i)?;
        cell.get_or_init(|| {
            let (env, paths) = match i {
                0 => ("NUR_FONT_MONO", MONO_REGULAR),
                1 => ("NUR_FONT_MONO_BOLD", MONO_BOLD),
                2 => ("NUR_FONT_SERIF", SERIF_REGULAR),
                _ => ("NUR_FONT_SERIF_BOLD", SERIF_BOLD),
            };
            load(env, paths)
        })
        .as_ref()
    }

    /// Asosiy shrift indeksi: oila (bo'lsa) va qalinlik.
    fn primary(&self, face: FaceId) -> u8 {
        if face.family >= CUSTOM_FAMILY {
            let base = CUSTOM_BASE + 2 * (face.family - CUSTOM_FAMILY);
            if face.bold && self.custom_font(base + 1).is_some() {
                return base + 1;
            }
            if self.custom_font(base).is_some() {
                return base;
            }
            // Faqat qalin fayl berilgan bo'lsa ham — shu.
            if self.custom_font(base + 1).is_some() {
                return base + 1;
            }
        } else if face.family != SANS {
            let base = if face.family == MONO { 0 } else { 2 };
            if face.bold && self.family_font(base + 1).is_some() {
                return FAMILY_BASE + base as u8 + 1;
            }
            if self.family_font(base).is_some() {
                return FAMILY_BASE + base as u8;
            }
        }
        u8::from(face.bold && self.bold.is_some())
    }

    /// Zaxira shriftlar: yo'li bor fayllar (o'qilmagan).
    fn fallback_list(&self) -> &[(String, OnceCell<Option<Font>>)] {
        self.fallback.get_or_init(|| {
            let custom = std::env::var("NUR_FONT_FALLBACK").unwrap_or_default();
            let mut seen = std::collections::HashSet::new();
            custom
                .split(':')
                .filter(|p| !p.is_empty())
                .chain(FALLBACK.iter().copied())
                .filter(|p| {
                    // Bir xil fayl turli yo'llarda bo'lishi mumkin (havolalar).
                    std::fs::metadata(p).is_ok_and(|m| seen.insert(m.len()))
                })
                .map(|p| (p.to_owned(), OnceCell::new()))
                .collect()
        })
    }

    /// `i`-zaxira shrift (kerak bo'lganda o'qiladi).
    fn fallback_font(&self, i: usize) -> Option<&Font> {
        let (path, cell) = self.fallback_list().get(i)?;
        cell.get_or_init(|| Font::parse(std::fs::read(path).ok()?))
            .as_ref()
    }

    /// 0 — oddiy, 1 — qalin, 2.. — zaxira shriftlar.
    fn font(&self, idx: u8) -> &Font {
        match idx {
            0 => &self.regular,
            1 => self.bold.as_ref().unwrap_or(&self.regular),
            FAMILY_BASE.. => self
                .family_font(usize::from(idx - FAMILY_BASE))
                .unwrap_or(&self.regular),
            CUSTOM_BASE.. => self.custom_font(idx).unwrap_or(&self.regular),
            i => self
                .fallback_font(usize::from(i - 2))
                .unwrap_or(&self.regular),
        }
    }

    /// Belgi qaysi shriftda: asosiysida, bo'lmasa zaxiralarning birinchisida.
    /// `next` — keyingi belgi: U+FE0F (emoji ko'rinishi) bo'lsa yoki belgi odatda
    /// rangli bo'lsa (U+FE0E so'ralmagan holda), rangli shrift afzal.
    fn resolve(&self, bold: FaceId, c: char, next: Option<char>) -> (u8, u16) {
        // Faqat ko'rinish tanlagichlari natijaga ta'sir qiladi.
        let next = next.filter(|n| matches!(n, '\u{FE0E}' | '\u{FE0F}'));
        let key = (bold, c, next);
        if let Some(&r) = self.resolved.borrow().get(&key) {
            return r;
        }
        let r = self.resolve_uncached(bold, c, next);
        self.resolved.borrow_mut().insert(key, r);
        r
    }

    fn resolve_uncached(&self, face: FaceId, c: char, next: Option<char>) -> (u8, u16) {
        let emoji = next == Some('\u{FE0F}') || (emoji_presentation(c) && next != Some('\u{FE0E}'));
        let mut primary = self.primary(face);
        let mut gid = self.font(primary).glyph_id(c);
        // Oila shriftida harf yo'q — asosiy sans shriftidan.
        if gid == 0 && primary >= FAMILY_BASE {
            primary = u8::from(face.bold && self.bold.is_some());
            gid = self.font(primary).glyph_id(c);
        }
        let find = |color_only: bool| {
            (0..self.fallback_list().len()).find_map(|i| {
                let f = self.fallback_font(i)?;
                if color_only && !f.is_color() {
                    return None;
                }
                let g = f.glyph_id(c);
                (g != 0).then_some((i as u8 + 2, g))
            })
        };
        if emoji && let Some(found) = find(true) {
            return found;
        }
        if gid != 0 {
            return (primary, gid);
        }
        find(false).unwrap_or((primary, 0))
    }

    /// Matnni harflarga ajratadi: (shrift, harf, belgining matndagi o'rni).
    ///
    /// Rangli emoji ketma-ketligi (ZWJ, teri rangi, tugma halqasi, teglar)
    /// bitta shriftda qoladi va GSUB orqali bitta rasmga birlashtiriladi.
    fn shape(&self, text: &str, bold: FaceId) -> Vec<Placed> {
        self.shape_bidi(text, bold).0
    }

    /// [`Self::shape`] + har bir belgining bidi darajasi (o'ngdan chapga belgi
    /// bo'lsa). Harflar ko'rinish tartibida (chapdan o'ngga chiziladi).
    fn shape_bidi(&self, text: &str, bold: FaceId) -> (Vec<Placed>, Option<Vec<u8>>) {
        let mut out: Vec<(u8, u16, usize)> = Vec::with_capacity(text.len());
        let levels = if bidi::has_rtl(text) {
            bidi::levels(&text.chars().collect::<Vec<_>>())
        } else {
            None
        };
        // (ko'rinadigan belgi, asl belgi, o'rni): arab shakllari, qavslar aksi.
        let seq: Vec<(char, char, usize)> = match &levels {
            Some(lv) => {
                let chars: Vec<char> = text.chars().collect();
                let mut v = bidi::shape_arabic(&chars);
                for x in &mut v {
                    if lv[x.2] % 2 == 1 {
                        x.0 = bidi::mirror(x.0);
                    }
                }
                v
            }
            None => text.chars().enumerate().map(|(i, c)| (c, c, i)).collect(),
        };
        let mut chars = seq.iter().copied().peekable();
        while let Some((c, orig, ci)) = chars.next() {
            if matches!(c, '\u{FE0E}' | '\u{FE0F}') {
                continue;
            }
            // Oldingi harf rangli emoji bo'lsa, bog'lovchilar va ulardan keyingi
            // belgi ham o'sha shriftdan (bo'lsa).
            if let Some(&(idx, prev, _)) = out.last()
                && idx >= 2
                && self.font(idx).is_color()
            {
                let face = self.font(idx);
                let after_zwj = face.glyph_id('\u{200D}') == prev;
                let joiner = matches!(c as u32,
                    0x200D | 0x20E3 | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F);
                let g = face.glyph_id(c);
                if (joiner || after_zwj) && g != 0 {
                    out.push((idx, g, ci));
                    continue;
                }
            }
            if invisible(c) {
                continue;
            }
            let next = chars.peek().map(|p| p.0);
            let (mut idx, mut gid) = self.resolve(bold, c, next);
            if gid == 0 && c != orig {
                // Shriftda taqdimot shakli yo'q — asl harf.
                (idx, gid) = self.resolve(bold, orig, next);
            }
            out.push((idx, gid, ci));
        }
        if out.iter().any(|g| g.0 >= 2) {
            self.ligatures(&mut out);
        }
        let (mut placed, attach) = self.position(&out, levels.as_deref(), !bold.no_kern);
        if bold.tabular {
            // Raqamlar eng keng raqam enida, harf o'rtada.
            let chars: Vec<char> = text.chars().collect();
            for g in &mut placed {
                if chars.get(g.ci).is_some_and(char::is_ascii_digit) {
                    let f = self.font(g.idx);
                    let max = ('0'..='9')
                        .map(|d| f.advance(f.glyph_id(d)))
                        .fold(0.0, f32::max);
                    g.dx += (max - g.adv) / 2.0;
                    g.adv = max;
                }
            }
        }
        let mut attach = attach;
        if let Some(lv) = &levels {
            let glyph_levels: Vec<u8> = placed.iter().map(|g| lv[g.ci]).collect();
            let order = bidi::reorder(&glyph_levels);
            let mut new_pos = vec![0; order.len()];
            for (new, &old) in order.iter().enumerate() {
                new_pos[old] = new;
            }
            placed = order.iter().map(|&i| placed[i]).collect();
            attach = order
                .iter()
                .map(|&i| attach[i].map(|(b, x, y)| (new_pos[b], x, y)))
                .collect();
        }
        // Ulangan belgilar: asosiy harf boshidan langar siljishi bilan.
        if attach.iter().any(Option::is_some) {
            let mut pens = Vec::with_capacity(placed.len());
            let mut pen = 0.0;
            for g in &placed {
                pens.push(pen);
                pen += g.adv;
            }
            for (i, a) in attach.iter().enumerate() {
                if let Some((b, x, y)) = *a {
                    placed[i].dx = pens[b] - pens[i] + x;
                    placed[i].dy = y;
                }
            }
        }
        (placed, levels)
    }

    /// GPOS (mantiqiy tartibda): kerning va belgilarni ulash. Qaytaradi: harflar va
    /// har bir belgi uchun (asosiy harf o'rni, siljish x, y).
    #[allow(clippy::type_complexity)]
    fn position(
        &self,
        out: &[Shaped],
        levels: Option<&[u8]>,
        kern: bool,
    ) -> (Vec<Placed>, Vec<Option<(usize, f32, f32)>>) {
        let mut placed: Vec<Placed> = out
            .iter()
            .map(|&(idx, gid, ci)| Placed {
                idx,
                gid,
                ci,
                adv: self.font(idx).advance(gid),
                dx: 0.0,
                dy: 0.0,
            })
            .collect();
        let mut attach = vec![None; placed.len()];
        let rtl = |ci: usize| levels.is_some_and(|l| l[ci] % 2 == 1);
        let mut marks = vec![false; placed.len()];
        for i in 0..placed.len() {
            let face = self.font(placed[i].idx);
            let Some(gpos) = &face.gpos else { continue };
            let upm = face.units_per_em;
            let d = &face.data;
            if gpos.is_mark(d, placed[i].gid) {
                marks[i] = true;
                // Asosiy harf: oldingi belgi bo'lmagan harf (shu shriftda).
                let base = (0..i).rev().find(|&j| !marks[j]);
                if let Some(b) = base.filter(|&b| placed[b].idx == placed[i].idx)
                    && let Some((x, y)) = gpos.attach(d, placed[b].gid, placed[i].gid)
                {
                    attach[i] = Some((b, f32::from(x) / upm, f32::from(y) / upm));
                    placed[i].adv = 0.0;
                }
                continue;
            }
            if kern
                && i > 0
                && !marks[i - 1]
                && placed[i - 1].idx == placed[i].idx
                && !rtl(placed[i].ci)
                && !rtl(placed[i - 1].ci)
            {
                let k = gpos.kern(d, placed[i - 1].gid, placed[i].gid);
                if k != 0 {
                    placed[i - 1].adv += f32::from(k) / upm;
                }
            }
        }
        (placed, attach)
    }

    /// Bir xil rangli shriftdagi ketma-ket harflarga GSUB qo'llaydi.
    fn ligatures(&self, out: &mut Vec<(u8, u16, usize)>) {
        let mut i = 0;
        while i < out.len() {
            let idx = out[i].0;
            let mut j = i + 1;
            while j < out.len() && out[j].0 == idx {
                j += 1;
            }
            let face = self.font(idx);
            if let (true, Some(gsub)) = (j - i >= 2 && idx >= 2, &face.gsub) {
                let mut buf: Vec<Slot> = out[i..j].iter().map(|g| (g.1, g.2)).collect();
                gsub.apply(&face.data, &mut buf);
                let n = buf.len();
                out.splice(i..j, buf.into_iter().map(|(g, c)| (idx, g, c)));
                j = i + n;
            }
            i = j;
        }
    }

    /// Kursor to'xtash joylari: har bir belgi oldidagi x (px), oxirida — to'liq kenglik.
    /// Birlashgan emoji ichidagi belgilar uning oxiriga to'g'ri keladi.
    pub fn stops(&self, text: &str, size: f32, bold: impl Into<FaceId>, spacing: f32) -> Vec<f32> {
        let bold = bold.into();
        let n = text.chars().count();
        let (glyphs, levels) = self.shape_bidi(text, bold);
        let rtl = |i: usize| levels.as_ref().is_some_and(|l| l[i] % 2 == 1);
        // Har bir belgining birinchi harfi: chap cheti va kengligi.
        let mut span: Vec<Option<(f32, f32)>> = vec![None; n];
        let mut pen = 0.0;
        for Placed { adv, ci, .. } in glyphs {
            let w = adv * size + spacing;
            if let Some(s) = span.get_mut(ci) {
                s.get_or_insert((pen, w));
            }
            pen += w;
        }
        // Belgi oldidagi kursor: chapdan o'ngga matnda chap chetda, o'ngdan
        // chapgada — o'ng chetda.
        let mut stops = vec![pen; n + 1];
        if let Some(last) = (0..n).rev().find(|&i| span[i].is_some())
            && let Some((x, w)) = span[last]
        {
            stops[n] = if rtl(last) { x } else { x + w };
        }
        for i in (0..n).rev() {
            stops[i] = match span[i] {
                Some((x, w)) if rtl(i) => x + w,
                Some((x, _)) => x,
                None => stops[i + 1],
            };
        }
        stops
    }

    /// Matn kengligi (px). `spacing` — harflar orasidagi qo'shimcha masofa.
    pub fn measure(&self, text: &str, size: f32, bold: impl Into<FaceId>, spacing: f32) -> f32 {
        let bold = bold.into();
        self.shape(text, bold)
            .iter()
            .map(|g| g.adv * size + spacing)
            .sum()
    }

    /// Matnni chizadi: `x` — boshi, `baseline` — tayanch chiziq (piksellarda).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: f32,
        baseline: i32,
        size: f32,
        (bold, italic): (FaceId, bool),
        spacing: f32,
        color: Color,
        clip: Clip,
    ) {
        let mut pen = x;
        for p in self.shape(text, bold) {
            let gx = (pen + p.dx * size).round() as i32;
            let gy = baseline - (p.dy * size).round() as i32;
            self.with_glyph(p.idx, p.gid, size, italic, |g| match g {
                Glyph::Mask(Some(m)) => canvas.fill_mask_at(m, gx, gy, color, clip),
                // Rangli harf o'z ranglarida, faqat shaffoflik matnnikidek.
                Glyph::Color(Some(b)) => canvas.draw_bitmap(b, gx, gy, color.a, clip),
                _ => {}
            });
            pen += p.adv * size + spacing;
        }
    }

    /// Butun matnning bitta niqobi (soyani xiralashtirish uchun), kanvas koordinatalarida.
    pub fn text_mask(
        &self,
        text: &str,
        x: f32,
        baseline: i32,
        size: f32,
        (bold, italic): (FaceId, bool),
        spacing: f32,
    ) -> Option<Mask> {
        let mut parts: Vec<(i32, i32, Mask)> = Vec::new();
        let mut pen = x;
        for p in self.shape(text, bold) {
            let gx = (pen + p.dx * size).round() as i32;
            let gy = baseline - (p.dy * size).round() as i32;
            self.with_glyph(p.idx, p.gid, size, italic, |g| {
                if let Glyph::Mask(Some(m)) = g {
                    parts.push((
                        gx + m.x,
                        gy + m.y,
                        Mask {
                            x: 0,
                            y: 0,
                            w: m.w,
                            h: m.h,
                            data: m.data.clone(),
                        },
                    ));
                }
            });
            pen += p.adv * size + spacing;
        }
        let x0 = parts.iter().map(|p| p.0).min()?;
        let y0 = parts.iter().map(|p| p.1).min()?;
        let x1 = parts.iter().map(|p| p.0 + p.2.w as i32).max()?;
        let y1 = parts.iter().map(|p| p.1 + p.2.h as i32).max()?;
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let mut data = vec![0.0f32; w * h];
        for (px, py, m) in &parts {
            let (ox, oy) = ((px - x0) as usize, (py - y0) as usize);
            for row in 0..m.h {
                let dst = &mut data[(oy + row) * w + ox..][..m.w];
                for (d, v) in dst.iter_mut().zip(&m.data[row * m.w..][..m.w]) {
                    *d = (*d + v).min(1.0);
                }
            }
        }
        Some(Mask {
            x: x0,
            y: y0,
            w,
            h,
            data,
        })
    }

    /// Harf niqobi (keshdan, asosiy shriftdan). Niqob koordinatalari tayanch nuqtaga nisbatan.
    pub fn glyph_mask<R>(
        &self,
        bold: impl Into<FaceId>,
        gid: u16,
        size: f32,
        f: impl FnOnce(Option<&Mask>) -> R,
    ) -> R {
        let idx = self.primary(bold.into());
        self.with_glyph(idx, gid, size, false, |g| match g {
            Glyph::Mask(m) => f(m.as_ref()),
            Glyph::Color(_) => f(None),
        })
    }

    /// `italic` — qiya shrift yo'q, shuning uchun kontur egiladi (sintetik oblique).
    fn with_glyph<R>(
        &self,
        idx: u8,
        gid: u16,
        size: f32,
        italic: bool,
        f: impl FnOnce(&Glyph) -> R,
    ) -> R {
        let key = (
            idx,
            gid,
            (size * 8.0).round() as u32 | u32::from(italic) << 31,
        );
        let mut cache = self.cache.borrow_mut();
        let glyph = cache.entry(key).or_insert_with(|| {
            let face = self.font(idx);
            if let Some((png, m, ppem)) = face.color_glyph(gid) {
                return Glyph::Color(crate::png::decode(png).map(|img| {
                    let s = size / ppem;
                    let (w, h) = ((img.w as f32 * s).round(), (img.h as f32 * s).round());
                    let mut b = Bitmap::scaled(img.w, img.h, &img.rgba, w as usize, h as usize);
                    b.x = (f32::from(m.bearing_x) * s).round() as i32;
                    b.y = -(f32::from(m.bearing_y) * s).round() as i32;
                    b
                }));
            }
            let mut path = face.outline(gid, size / face.units_per_em);
            if italic {
                // ~11° qiyalik: tayanch chiziqdan yuqoridagi nuqtalar o'ngga suriladi.
                for pt in path.contours.iter_mut().flatten() {
                    pt.x -= pt.y * 0.2;
                }
            }
            Glyph::Mask(rasterize(
                &path,
                Clip {
                    x0: -4096,
                    y0: -4096,
                    x1: 4096,
                    y1: 4096,
                },
            ))
        });
        f(glyph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_font_maps_latin_and_cyrillic() {
        let Some(fonts) = Fonts::system() else {
            eprintln!("tizimda shrift yo'q — test o'tkazib yuborildi");
            return;
        };
        let f = fonts.face(false);
        for c in ['A', 'z', 'Ў', 'қ', 'ғ', 'ҳ', '’'] {
            assert_ne!(f.glyph_id(c), 0, "{c}");
        }
        let w_i = fonts.measure("i", 16.0, false, 0.0);
        let w_m = fonts.measure("m", 16.0, false, 0.0);
        assert!(w_m > w_i * 1.5);
        // 'O' harfi teshikli: markazi bo'sh bo'lishi kerak.
        let gid = f.glyph_id('O');
        fonts.glyph_mask(false, gid, 40.0, |m| {
            let m = m.expect("O niqobi");
            let center = m.data[(m.h / 2) * m.w + m.w / 2];
            assert!(center < 0.05, "{center}");
            assert!(m.data.iter().any(|v| *v > 0.99));
        });
    }

    #[test]
    fn fallback_fonts_and_color_emoji() {
        let Some(fonts) = Fonts::system() else {
            return;
        };
        // Ko'rinmas belgilar kenglik bermaydi.
        let a = fonts.measure("a", 16.0, false, 0.0);
        assert_eq!(fonts.measure("a\u{FE0F}\u{200D}", 16.0, false, 0.0), a);
        let n = fonts.fallback_list().len();
        let has = |idx: u8| n + 2 > usize::from(idx);
        // Asosiy shriftda yo'q belgi zaxiradan olinadi.
        let (idx, gid) = fonts.resolve(false.into(), '★', None);
        if fonts.regular.glyph_id('★') == 0 && n > 0 {
            assert!(idx >= 2 && gid != 0, "★ zaxiradan");
            assert!(has(idx));
        }
        // Rangli emoji: PNG ochiladi, rasm rangli (kulrang emas).
        let Some(emoji) = (0..n).find(|&i| fonts.fallback_font(i).is_some_and(Font::is_color))
        else {
            eprintln!("emoji shrifti yo'q — test qisqartirildi");
            return;
        };
        let (idx, gid) = fonts.resolve(false.into(), '😀', None);
        assert_eq!(usize::from(idx), emoji + 2);
        let mut canvas = Canvas::new(40, 40, Color::WHITE);
        let clip = canvas.full();
        fonts.draw(
            &mut canvas,
            "😀",
            4.0,
            30,
            24.0,
            (false.into(), false),
            0.0,
            Color::BLACK,
            clip,
        );
        let colored = canvas.px.iter().filter(|&&p| {
            let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            r > 180 && g > 120 && b < 90
        });
        assert!(colored.count() > 50, "sariq yuz chizilmadi");
        // Emoji kengligi o'lchamga mos (taxminan 1–1.3 em).
        let w = fonts.measure("😀", 24.0, false, 0.0);
        assert!((20.0..34.0).contains(&w), "{w}");
        // ❤ + U+FE0F: rangli shrift afzal.
        let (idx, _) = fonts.resolve(false.into(), '❤', Some('\u{FE0F}'));
        assert_eq!(usize::from(idx), emoji + 2);
        let _ = gid;
    }
}

#[cfg(test)]
mod shaping_tests {
    use super::*;

    #[test]
    fn emoji_sequences_join() {
        let Some(fonts) = Fonts::system() else {
            return;
        };
        if !(0..fonts.fallback_list().len()).any(|i| {
            fonts
                .fallback_font(i)
                .is_some_and(|f| f.is_color() && f.gsub.is_some())
        }) {
            eprintln!("GSUB'li emoji shrifti yo'q — test o'tkazib yuborildi");
            return;
        }
        for s in [
            "🇺🇿",
            "👨\u{200D}👩\u{200D}👧",
            "👍🏽",
            "1\u{FE0F}\u{20E3}",
            "🏳\u{FE0F}\u{200D}🌈",
            "🏴\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
        ] {
            let g = fonts.shape(s, false.into());
            eprintln!("{s:?} → {g:?}");
            assert_eq!(g.len(), 1, "{s:?} → {g:?}");
            assert!(
                fonts.font(g[0].idx).color_glyph(g[0].gid).is_some(),
                "{s:?}"
            );
        }
        let one = fonts.measure("😀", 20.0, false, 0.0);
        let fam = fonts.measure("a👨\u{200D}👩\u{200D}👧b", 20.0, false, 0.0);
        let ab = fonts.measure("ab", 20.0, false, 0.0);
        assert!((fam - ab - one).abs() < 0.5, "{fam} {ab} {one}");
        // Kursor: oila ichidagi belgilar uning oxiriga to'g'ri keladi.
        let st = fonts.stops("a👨\u{200D}👩\u{200D}👧b", 20.0, false, 0.0);
        assert_eq!(st.len(), 8);
        assert!(st[2..7].iter().all(|&x| x == st[2]));
        assert!((st[2] - st[1] - one).abs() < 0.5);
        // Oddiy matnga ta'sir qilmaydi.
        assert_eq!(fonts.shape("office", false.into()).len(), 6);
    }

    #[test]
    fn rtl_stops_and_arabic_forms() {
        let Some(fonts) = Fonts::system() else {
            return;
        };
        // Ibroniy: kursor o'ngdan chapga yuradi.
        let st = fonts.stops("אבג", 20.0, false, 0.0);
        assert!(st[0] > st[1] && st[1] > st[2] && st[2] > st[3], "{st:?}");
        assert!(st[3].abs() < 0.01);
        // Lotin + ibroniy: lotin qismi odatdagidek, keyin ibroniy so'z oxiridan.
        let st = fonts.stops("ab אב", 20.0, false, 0.0);
        assert!(st[0] < st[1] && st[1] < st[2] && st[2] < st[3]);
        assert!(st[3] > st[4], "{st:?}");
        // Arab: taqdimot shakllari (shriftda bo'lsa) — "بب" ikki xil harf bo'ladi.
        let g = fonts.shape("بب", false.into());
        if g.len() == 2 && fonts.font(g[0].idx).glyph_id('\u{FE91}') != 0 {
            assert_ne!(g[0].gid, g[1].gid, "bosh va oxirgi shakl farq qiladi");
        }
    }

    #[test]
    fn kerning_and_mark_attachment() {
        let Some(fonts) = Fonts::system() else {
            return;
        };
        if fonts.face(false).gpos.is_none() {
            eprintln!("asosiy shriftda GPOS yo'q — test o'tkazib yuborildi");
            return;
        }
        // Kerning: "AV" alohida harflar yig'indisidan torroq, "To" ham.
        for pair in ["AV", "To", "Ta"] {
            let both = fonts.measure(pair, 40.0, false, 0.0);
            let (a, b) = pair.split_at(1);
            let apart = fonts.measure(a, 40.0, false, 0.0) + fonts.measure(b, 40.0, false, 0.0);
            assert!(both < apart - 1.0, "{pair}: {both} vs {apart}");
        }
        // Kursor to'xtash joylari kerningni hisobga oladi.
        let st = fonts.stops("AVA", 40.0, false, 0.0);
        assert!((st[3] - fonts.measure("AVA", 40.0, false, 0.0)).abs() < 0.01);
        // Birikuvchi belgi (U+0301): kengligi yo'q, asosiy harfga ulangan.
        let g = fonts.shape("e\u{301}", false.into());
        if fonts
            .face(false)
            .gpos
            .as_ref()
            .is_some_and(|p| p.is_mark(&fonts.face(false).data, g[1].gid))
        {
            assert_eq!(g[1].adv, 0.0);
            assert!(g[1].dx < 0.0 && g[1].dx > -g[0].adv, "{g:?}");
        }
        // Arab harakati (fatha): ko'rinish tartibida belgi asosiy harfdan oldin
        // (o'ngdan chapga), kengligi yo'q, asosiy harf ustida chiziladi.
        let g = fonts.shape("\u{628}\u{64E}", false.into());
        if let [mark, base] = g.as_slice()
            && fonts.font(mark.idx).gpos.is_some()
            && mark.adv == 0.0
        {
            assert!(mark.dx > 0.0 && mark.dx < base.adv, "{g:?}");
        }
    }
}
