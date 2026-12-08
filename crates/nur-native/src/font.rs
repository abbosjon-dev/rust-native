//! # TrueType shriftlar: o'qish, o'lchash va harflarni chizish
//!
//! Faqat kerakli jadvallar: `head`, `hhea`, `maxp`, `hmtx`, `cmap` (4 va 12-format),
//! `loca`, `glyf` (oddiy va tarkibli harflar). Harf konturi kvadratik egri
//! chiziqlardan iborat — ularni [`crate::raster::Path`] ga aylantiramiz.
//! Tayyor harf niqoblari keshda saqlanadi.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::raster::{Clip, Mask, Path, pt, rasterize};

pub struct Font {
    data: Vec<u8>,
    units_per_em: f32,
    pub ascender: f32,
    pub descender: f32,
    num_h_metrics: u16,
    long_loca: bool,
    loca: usize,
    glyf: usize,
    hmtx: usize,
    cmap: Cmap,
}

enum Cmap {
    Format4(usize),
    Format12(usize),
}

fn u16_at(d: &[u8], o: usize) -> u16 {
    d.get(o..o + 2)
        .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
}

fn i16_at(d: &[u8], o: usize) -> i16 {
    u16_at(d, o) as i16
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    d.get(o..o + 4)
        .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

impl Font {
    pub fn parse(data: Vec<u8>) -> Option<Font> {
        let tables = u16_at(&data, 4) as usize;
        let mut find = HashMap::new();
        for i in 0..tables {
            let rec = 12 + 16 * i;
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
        Some(Font {
            units_per_em,
            ascender: f32::from(i16_at(&data, hhea + 4)) / units_per_em,
            descender: f32::from(i16_at(&data, hhea + 6)) / units_per_em,
            num_h_metrics: u16_at(&data, hhea + 34),
            long_loca: i16_at(&data, head + 50) == 1,
            loca: t(b"loca")?,
            glyf: t(b"glyf")?,
            hmtx: t(b"hmtx")?,
            cmap: cmap?,
            data,
        })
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
        let g = gid as usize;
        let (a, b) = if self.long_loca {
            (
                u32_at(&self.data, self.loca + 4 * g) as usize,
                u32_at(&self.data, self.loca + 4 * g + 4) as usize,
            )
        } else {
            (
                u16_at(&self.data, self.loca + 2 * g) as usize * 2,
                u16_at(&self.data, self.loca + 2 * g + 2) as usize * 2,
            )
        };
        (b > a).then_some((self.glyf + a, self.glyf + b))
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

/// Oddiy va qalin shrift (ikkinchisi bo'lmasa — birinchisi).
pub struct Fonts {
    regular: Font,
    bold: Option<Font>,
    cache: RefCell<HashMap<(bool, u16, u32), Option<Mask>>>,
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

impl Fonts {
    pub fn system() -> Option<Fonts> {
        Some(Fonts {
            regular: load("NUR_FONT", REGULAR)?,
            bold: load("NUR_FONT_BOLD", BOLD),
            cache: RefCell::new(HashMap::new()),
        })
    }

    pub fn face(&self, bold: bool) -> &Font {
        match (&self.bold, bold) {
            (Some(b), true) => b,
            _ => &self.regular,
        }
    }

    /// Matn kengligi (px). `spacing` — harflar orasidagi qo'shimcha masofa.
    pub fn measure(&self, text: &str, size: f32, bold: bool, spacing: f32) -> f32 {
        let f = self.face(bold);
        text.chars()
            .map(|c| f.advance(f.glyph_id(c)) * size + spacing)
            .sum()
    }

    /// Harf niqobi (keshdan). Niqob koordinatalari tayanch nuqtaga nisbatan.
    pub fn glyph_mask<R>(
        &self,
        bold: bool,
        gid: u16,
        size: f32,
        f: impl FnOnce(Option<&Mask>) -> R,
    ) -> R {
        let key = (bold, gid, (size * 8.0).round() as u32);
        let mut cache = self.cache.borrow_mut();
        let mask = cache.entry(key).or_insert_with(|| {
            let face = self.face(bold);
            let path = face.outline(gid, size / face.units_per_em);
            rasterize(
                &path,
                Clip {
                    x0: -4096,
                    y0: -4096,
                    x1: 4096,
                    y1: 4096,
                },
            )
        });
        f(mask.as_ref())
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
}
