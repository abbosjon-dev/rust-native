//! # JPEG o'quvchi (baseline va progressive)
//!
//! Tashqi kutubxonasiz: markerlar (`DQT`, `DHT`, `SOF0/1/2`, `SOS`, `DRI`,
//! `APP14`), Huffman kodlari, restart markerlari, progressive skanlar (DC/AC,
//! birinchi va aniqlashtiruvchi), kvantlashni ochish, 8×8 IDCT, rang
//! komponentlarini kattalashtirish (4:2:0, 4:2:2, 4:4:4) va YCbCr → RGB.
//! Barcha skanlar avval koeffitsiyentlarga yig'iladi, keyin bir marta IDCT —
//! shu tufayli baseline va progressive bitta yo'ldan o'tadi.
//! Arifmetik kodlash va CMYK qo'llanmaydi.

use crate::png::Image;

/// Zigzag tartibdagi `k`-koeffitsiyentning 8×8 blokdagi o'rni.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Clone, Default)]
struct Huffman {
    /// Uzunlik bo'yicha: eng katta kod (yo'q bo'lsa −1), qiymatlar boshi, eng kichik kod.
    maxcode: [i32; 17],
    valptr: [usize; 17],
    mincode: [i32; 17],
    values: Vec<u8>,
}

impl Huffman {
    fn new(counts: &[u8], values: &[u8]) -> Huffman {
        let mut h = Huffman {
            maxcode: [-1; 17],
            values: values.to_vec(),
            ..Default::default()
        };
        let (mut code, mut k) = (0i32, 0usize);
        for len in 1..=16 {
            let n = counts[len - 1] as usize;
            if n > 0 {
                h.valptr[len] = k;
                h.mincode[len] = code;
                code += n as i32;
                k += n;
                h.maxcode[len] = code - 1;
            }
            code <<= 1;
        }
        h
    }
}

struct Component {
    id: u8,
    h: usize,
    v: usize,
    tq: usize,
    /// Bloklar soni (MCU'ga to'ldirilgan) va haqiqiy (rasm chegarasigacha).
    bw: usize,
    bh: usize,
    real_bw: usize,
    real_bh: usize,
    coefs: Vec<i32>,
    pred: i32,
    dc: usize,
    ac: usize,
}

/// Entropiya bilan kodlangan ma'lumotlardan bitlar (`FF 00` — oddiy `FF`).
struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
    acc: u32,
    n: u32,
}

impl Bits<'_> {
    fn fill(&mut self) {
        while self.n <= 24 {
            let mut byte = 0u32;
            if self.pos < self.d.len() {
                let b = self.d[self.pos];
                if b == 0xFF {
                    let next = self.d.get(self.pos + 1).copied().unwrap_or(0);
                    if next == 0 {
                        self.pos += 2;
                        byte = 0xFF;
                    }
                    // Aks holda — marker: nollar bilan to'ldiramiz.
                } else {
                    self.pos += 1;
                    byte = u32::from(b);
                }
            }
            self.acc |= byte << (24 - self.n);
            self.n += 8;
        }
    }

    fn bit(&mut self) -> u32 {
        self.fill();
        let v = self.acc >> 31;
        self.acc <<= 1;
        self.n -= 1;
        v
    }

    fn bits(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        self.fill();
        let v = self.acc >> (32 - k);
        self.acc <<= k;
        self.n -= k;
        v
    }

    /// `s` bitli qiymat, ishorasi bilan (JPEG `EXTEND`).
    fn receive_extend(&mut self, s: u32) -> i32 {
        if s == 0 {
            return 0;
        }
        let v = self.bits(s) as i32;
        if v < 1 << (s - 1) {
            v - (1 << s) + 1
        } else {
            v
        }
    }

    fn decode(&mut self, h: &Huffman) -> Option<u8> {
        let mut code = self.bit() as i32;
        for len in 1..=16 {
            if code <= h.maxcode[len] {
                return h
                    .values
                    .get(h.valptr[len] + (code - h.mincode[len]) as usize)
                    .copied();
            }
            code = (code << 1) | self.bit() as i32;
        }
        None
    }

    /// Restart: bitlar tashlanadi, `RSTn` marker o'tkaziladi.
    fn restart(&mut self) {
        self.acc = 0;
        self.n = 0;
        while self.pos + 1 < self.d.len() {
            if self.d[self.pos] == 0xFF && (0xD0..=0xD7).contains(&self.d[self.pos + 1]) {
                self.pos += 2;
                return;
            }
            self.pos += 1;
        }
    }
}

struct Scan {
    comps: Vec<usize>,
    ss: usize,
    se: usize,
    ah: u32,
    al: u32,
}

pub fn decode(data: &[u8]) -> Option<Image> {
    if data.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut qt = [[0u16; 64]; 4];
    let mut dc_tables: [Huffman; 4] = Default::default();
    let mut ac_tables: [Huffman; 4] = Default::default();
    let mut comps: Vec<Component> = Vec::new();
    let (mut width, mut height) = (0usize, 0usize);
    let (mut hmax, mut vmax) = (1usize, 1usize);
    let mut progressive = false;
    let mut restart_interval = 0usize;
    let mut adobe_transform: Option<u8> = None;
    let mut pos = 2;
    let u16_at = |p: usize| -> Option<usize> {
        Some(usize::from(u16::from_be_bytes([
            *data.get(p)?,
            *data.get(p + 1)?,
        ])))
    };
    loop {
        // Keyingi marker.
        while *data.get(pos)? != 0xFF {
            pos += 1;
        }
        while *data.get(pos)? == 0xFF {
            pos += 1;
        }
        let marker = *data.get(pos)?;
        pos += 1;
        if marker == 0xD9 {
            break;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            continue;
        }
        let len = u16_at(pos)?;
        let seg = data.get(pos + 2..pos + len)?;
        pos += len;
        match marker {
            0xDB => {
                let mut p = 0;
                while p < seg.len() {
                    let (pq, tq) = (seg[p] >> 4, usize::from(seg[p] & 15).min(3));
                    p += 1;
                    for k in 0..64 {
                        let v = if pq == 0 {
                            u16::from(*seg.get(p + k)?)
                        } else {
                            u16::from_be_bytes([*seg.get(p + 2 * k)?, *seg.get(p + 2 * k + 1)?])
                        };
                        qt[tq][ZIGZAG[k]] = v;
                    }
                    p += if pq == 0 { 64 } else { 128 };
                }
            }
            0xC4 => {
                let mut p = 0;
                while p + 17 <= seg.len() {
                    let (tc, th) = (seg[p] >> 4, usize::from(seg[p] & 15).min(3));
                    let counts = &seg[p + 1..p + 17];
                    let n: usize = counts.iter().map(|&c| c as usize).sum();
                    let values = seg.get(p + 17..p + 17 + n)?;
                    let table = Huffman::new(counts, values);
                    if tc == 0 {
                        dc_tables[th] = table;
                    } else {
                        ac_tables[th] = table;
                    }
                    p += 17 + n;
                }
            }
            0xDD => restart_interval = u16_at(pos - len + 2)?,
            0xEE if seg.starts_with(b"Adobe") => adobe_transform = seg.get(11).copied(),
            0xC0..=0xC2 => {
                progressive = marker == 0xC2;
                if *seg.first()? != 8 {
                    return None;
                }
                height = u16_at(pos - len + 3)?;
                width = u16_at(pos - len + 5)?;
                let n = usize::from(*seg.get(5)?);
                if width == 0 || height == 0 || width * height > 1 << 26 || !(1..=4).contains(&n) {
                    return None;
                }
                for i in 0..n {
                    let c = seg.get(6 + 3 * i..9 + 3 * i)?;
                    let (h, v) = (usize::from(c[1] >> 4), usize::from(c[1] & 15));
                    if !(1..=4).contains(&h) || !(1..=4).contains(&v) {
                        return None;
                    }
                    comps.push(Component {
                        id: c[0],
                        h,
                        v,
                        tq: usize::from(c[2] & 3),
                        bw: 0,
                        bh: 0,
                        real_bw: 0,
                        real_bh: 0,
                        coefs: Vec::new(),
                        pred: 0,
                        dc: 0,
                        ac: 0,
                    });
                }
                hmax = comps.iter().map(|c| c.h).max()?;
                vmax = comps.iter().map(|c| c.v).max()?;
                let (mcux, mcuy) = (width.div_ceil(8 * hmax), height.div_ceil(8 * vmax));
                for c in &mut comps {
                    c.bw = mcux * c.h;
                    c.bh = mcuy * c.v;
                    c.real_bw = (width * c.h).div_ceil(hmax).div_ceil(8);
                    c.real_bh = (height * c.v).div_ceil(vmax).div_ceil(8);
                    c.coefs = vec![0; c.bw * c.bh * 64];
                }
            }
            // Arifmetik yoki ierarxik kodlash.
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDA => {
                let ns = usize::from(*seg.first()?);
                let mut scan = Scan {
                    comps: Vec::new(),
                    ss: usize::from(*seg.get(1 + 2 * ns)?),
                    se: usize::from(*seg.get(2 + 2 * ns)?).min(63),
                    ah: u32::from(*seg.get(3 + 2 * ns)? >> 4),
                    al: u32::from(*seg.get(3 + 2 * ns)? & 15),
                };
                for i in 0..ns {
                    let (id, t) = (seg[1 + 2 * i], seg[2 + 2 * i]);
                    let ci = comps.iter().position(|c| c.id == id)?;
                    comps[ci].dc = usize::from(t >> 4).min(3);
                    comps[ci].ac = usize::from(t & 15).min(3);
                    scan.comps.push(ci);
                }
                // Entropiya ma'lumotlari — keyingi (RST bo'lmagan) markergacha.
                let start = pos;
                let mut end = pos;
                while end + 1 < data.len() {
                    if data[end] == 0xFF {
                        let m = data[end + 1];
                        if m != 0 && !(0xD0..=0xD7).contains(&m) {
                            break;
                        }
                    }
                    end += 1;
                }
                let mut bits = Bits {
                    d: &data[start..end],
                    pos: 0,
                    acc: 0,
                    n: 0,
                };
                decode_scan(
                    &mut bits,
                    &mut comps,
                    &scan,
                    (&dc_tables, &ac_tables),
                    (hmax, vmax),
                    restart_interval,
                    progressive,
                )?;
                pos = end;
            }
            _ => {}
        }
    }
    if comps.is_empty() {
        return None;
    }
    // Har bir komponent: kvantlashni ochish, IDCT → tekislik.
    let planes: Vec<(Vec<u8>, usize)> = comps
        .iter()
        .map(|c| {
            let pw = c.bw * 8;
            let mut plane = vec![0u8; pw * c.bh * 8];
            let q = &qt[c.tq];
            let mut block = [0f32; 64];
            for by in 0..c.bh {
                for bx in 0..c.bw {
                    let coefs = &c.coefs[(by * c.bw + bx) * 64..][..64];
                    if coefs[1..].iter().all(|&v| v == 0) {
                        // Faqat DC: blok bir tekis (ko'p uchraydi — tez yo'l).
                        block = [coefs[0] as f32 * f32::from(q[0]) / 8.0; 64];
                    } else {
                        for i in 0..64 {
                            block[i] = coefs[i] as f32 * f32::from(q[i]);
                        }
                        idct(&mut block);
                    }
                    for y in 0..8 {
                        for x in 0..8 {
                            plane[(by * 8 + y) * pw + bx * 8 + x] =
                                (block[y * 8 + x] + 128.0).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
            (plane, pw)
        })
        .collect();
    let sample = |ci: usize, x: usize, y: usize| -> f32 {
        let c = &comps[ci];
        let (plane, pw) = &planes[ci];
        if c.h == hmax && c.v == vmax {
            return f32::from(plane[y * pw + x]);
        }
        // Kattalashtirish: bilinear (piksel markazlari bo'yicha).
        let fx = ((x as f32 + 0.5) * c.h as f32 / hmax as f32 - 0.5).max(0.0);
        let fy = ((y as f32 + 0.5) * c.v as f32 / vmax as f32 - 0.5).max(0.0);
        let maxx = (c.real_bw * 8).min(*pw) - 1;
        let maxy = plane.len() / pw - 1;
        let (x0, y0) = ((fx as usize).min(maxx), (fy as usize).min(maxy));
        let (x1, y1) = ((x0 + 1).min(maxx), (y0 + 1).min(maxy));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: usize, y: usize| f32::from(plane[y * pw + x]);
        let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
        let bot = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
        top + (bot - top) * ty
    };
    let mut rgba = Vec::with_capacity(width * height * 4);
    let ycc = comps.len() == 3 && adobe_transform != Some(0);
    for y in 0..height {
        for x in 0..width {
            let px = match comps.len() {
                1 | 2 => {
                    let v = sample(0, x, y).round().clamp(0.0, 255.0) as u8;
                    [v, v, v, 255]
                }
                3 if ycc => {
                    let (l, cb, cr) = (
                        sample(0, x, y),
                        sample(1, x, y) - 128.0,
                        sample(2, x, y) - 128.0,
                    );
                    let c = |v: f32| v.round().clamp(0.0, 255.0) as u8;
                    [
                        c(l + 1.402 * cr),
                        c(l - 0.344_136 * cb - 0.714_136 * cr),
                        c(l + 1.772 * cb),
                        255,
                    ]
                }
                3 => {
                    let c = |i| sample(i, x, y).round().clamp(0.0, 255.0) as u8;
                    [c(0), c(1), c(2), 255]
                }
                _ => return None,
            };
            rgba.extend_from_slice(&px);
        }
    }
    Some(Image {
        w: width,
        h: height,
        rgba,
    })
}

#[allow(clippy::too_many_arguments)]
fn decode_scan(
    bits: &mut Bits,
    comps: &mut [Component],
    scan: &Scan,
    (dc, ac): (&[Huffman; 4], &[Huffman; 4]),
    (hmax, vmax): (usize, usize),
    restart_interval: usize,
    progressive: bool,
) -> Option<()> {
    for &ci in &scan.comps {
        comps[ci].pred = 0;
    }
    let mut eobrun = 0u32;
    // Bitta blokni o'qish (skan turiga qarab).
    let block = |bits: &mut Bits, c: &mut Component, at: usize, eobrun: &mut u32| -> Option<()> {
        let coefs = &mut c.coefs[at * 64..at * 64 + 64];
        if !progressive {
            let t = bits.decode(&dc[c.dc]).filter(|t| *t <= 16)?;
            c.pred = c.pred.wrapping_add(bits.receive_extend(u32::from(t)));
            coefs[0] = c.pred;
            let mut k = 1;
            while k < 64 {
                let rs = bits.decode(&ac[c.ac])?;
                let (r, s) = (usize::from(rs >> 4), u32::from(rs & 15));
                if s == 0 {
                    if r != 15 {
                        break;
                    }
                    k += 16;
                    continue;
                }
                k += r;
                if k > 63 {
                    break;
                }
                coefs[ZIGZAG[k]] = bits.receive_extend(s);
                k += 1;
            }
            return Some(());
        }
        if scan.ss == 0 {
            // DC: birinchi skan yoki aniqlashtirish.
            if scan.ah == 0 {
                let t = bits.decode(&dc[c.dc]).filter(|t| *t <= 16)?;
                c.pred = c.pred.wrapping_add(bits.receive_extend(u32::from(t)));
                coefs[0] = c.pred.wrapping_shl(scan.al);
            } else if bits.bit() == 1 {
                coefs[0] |= 1 << scan.al;
            }
            return Some(());
        }
        let (ss, se) = (scan.ss, scan.se);
        if scan.ah == 0 {
            // AC birinchi skan.
            if *eobrun > 0 {
                *eobrun -= 1;
                return Some(());
            }
            let mut k = ss;
            while k <= se {
                let rs = bits.decode(&ac[c.ac])?;
                let (r, s) = (u32::from(rs >> 4), u32::from(rs & 15));
                if s == 0 {
                    if r < 15 {
                        *eobrun = (1 << r) - 1 + bits.bits(r);
                        break;
                    }
                    k += 16;
                    continue;
                }
                k += r as usize;
                if k > 63 {
                    break;
                }
                coefs[ZIGZAG[k]] = bits.receive_extend(s) * (1 << scan.al);
                k += 1;
            }
            return Some(());
        }
        // AC aniqlashtirish.
        let bit = 1i32 << scan.al;
        let refine = |bits: &mut Bits, p: &mut i32| {
            if bits.bit() == 1 && *p & bit == 0 {
                *p += if *p > 0 { bit } else { -bit };
            }
        };
        let mut k = ss;
        if *eobrun > 0 {
            *eobrun -= 1;
            while k <= se {
                let p = &mut coefs[ZIGZAG[k]];
                if *p != 0 {
                    refine(bits, p);
                }
                k += 1;
            }
            return Some(());
        }
        while k <= se {
            let rs = bits.decode(&ac[c.ac])?;
            let (mut r, s) = (i32::from(rs >> 4), rs & 15);
            let mut value = 0;
            if s == 0 {
                if r < 15 {
                    *eobrun = (1 << r) - 1 + bits.bits(r as u32);
                    r = 64;
                }
            } else {
                value = if bits.bit() == 1 { bit } else { -bit };
            }
            while k <= se {
                let p = &mut coefs[ZIGZAG[k]];
                k += 1;
                if *p != 0 {
                    refine(bits, p);
                } else {
                    if r == 0 {
                        *p = value;
                        break;
                    }
                    r -= 1;
                }
            }
        }
        Some(())
    };
    let mut count = 0usize;
    let mut tick = |bits: &mut Bits, comps: &mut [Component], eobrun: &mut u32| {
        count += 1;
        if restart_interval > 0 && count % restart_interval == 0 {
            bits.restart();
            for &ci in &scan.comps {
                comps[ci].pred = 0;
            }
            *eobrun = 0;
        }
    };
    if scan.comps.len() == 1 {
        // Bitta komponent: o'z bloklari, rasm chegarasigacha.
        let ci = scan.comps[0];
        let (rw, rh, bw) = (comps[ci].real_bw, comps[ci].real_bh, comps[ci].bw);
        for by in 0..rh {
            for bx in 0..rw {
                block(bits, &mut comps[ci], by * bw + bx, &mut eobrun)?;
                tick(bits, comps, &mut eobrun);
            }
        }
    } else {
        let (mcux, mcuy) = (comps[0].bw / comps[0].h, comps[0].bh / comps[0].v);
        let _ = (hmax, vmax);
        for my in 0..mcuy {
            for mx in 0..mcux {
                for &ci in &scan.comps {
                    let (h, v, bw) = (comps[ci].h, comps[ci].v, comps[ci].bw);
                    for y in 0..v {
                        for x in 0..h {
                            let at = (my * v + y) * bw + mx * h + x;
                            block(bits, &mut comps[ci], at, &mut eobrun)?;
                        }
                    }
                }
                tick(bits, comps, &mut eobrun);
            }
        }
    }
    Some(())
}

/// 8×8 teskari diskret kosinus o'zgartirish (ajraladigan, oldindan hisoblangan jadval).
fn idct(block: &mut [f32; 64]) {
    use std::sync::OnceLock;
    static TABLE: OnceLock<[f32; 64]> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0f32; 64];
        for x in 0..8 {
            for u in 0..8 {
                let cu = if u == 0 {
                    std::f32::consts::FRAC_1_SQRT_2
                } else {
                    1.0
                };
                t[x * 8 + u] =
                    cu * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos() / 2.0;
            }
        }
        t
    });
    let mut tmp = [0f32; 64];
    // Qatorlar.
    for y in 0..8 {
        for x in 0..8 {
            let mut s = 0.0;
            for u in 0..8 {
                s += t[x * 8 + u] * block[y * 8 + u];
            }
            tmp[y * 8 + x] = s;
        }
    }
    // Ustunlar.
    for x in 0..8 {
        for y in 0..8 {
            let mut s = 0.0;
            for v in 0..8 {
                s += t[y * 8 + v] * tmp[v * 8 + x];
            }
            block[y * 8 + x] = s;
        }
    }
}

#[cfg(test)]
mod tests {
    /// ImageMagick yasagan fayllar; kutilgan piksellar — Pillow (libjpeg) dan.
    #[test]
    fn matches_libjpeg() {
        let cases: [(&[u8], &[u8]); 3] = [
            (
                include_bytes!("../tests/fixtures/j420.jpg"),
                include_bytes!("../tests/fixtures/j420.rgba"),
            ),
            (
                include_bytes!("../tests/fixtures/jprog.jpg"),
                include_bytes!("../tests/fixtures/jprog.rgba"),
            ),
            (
                include_bytes!("../tests/fixtures/jgray.jpg"),
                include_bytes!("../tests/fixtures/jgray.rgba"),
            ),
        ];
        for (jpg, want) in cases {
            let img = super::decode(jpg).expect("o'qildi");
            assert_eq!((img.w, img.h), (45, 29));
            assert_eq!(img.rgba.len(), want.len());
            let max = img.rgba.iter().zip(want).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(max <= Some(4), "{max:?}");
        }
        assert!(super::decode(b"\xFF\xD8\xFF\xD9").is_none());
        assert!(super::decode(&include_bytes!("../tests/fixtures/j420.jpg")[..300]).is_none());
    }

    /// Buzilgan fayllar: panika yo'q (natija `None` yoki qandaydir rasm).
    #[test]
    fn corrupted_input_never_panics() {
        let files: [&[u8]; 2] = [
            include_bytes!("../tests/fixtures/j420.jpg"),
            include_bytes!("../tests/fixtures/jprog.jpg"),
        ];
        let mut seed = 12345u32;
        for f in files {
            for _ in 0..400 {
                let mut d = f.to_vec();
                for _ in 0..3 {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    let i = (seed >> 8) as usize % d.len();
                    d[i] = (seed >> 3) as u8;
                }
                let _ = super::decode(&d);
            }
        }
    }
}
