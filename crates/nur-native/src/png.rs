//! PNG: yozish va o'qish.
//!
//! Yozuvchi eng sodda: RGB, siqish — deflate (LZ77 + belgilangan Huffman). UI
//! rasmlarida bir xil rangli joylar ko'p, shuning uchun hatto shu oddiy siqish ham
//! faylni o'nlab marta kichraytiradi.
//!
//! O'quvchi ([`decode`]) — rangli emoji uchun (Noto Color Emoji harflari PNG
//! rasmlar): zlib (inflate: saqlangan, belgilangan va dinamik Huffman bloklari),
//! barcha filtrlar, RGBA/RGB/kulrang/palitra (`tRNS` shaffofligi bilan).

pub fn encode(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    encode_with(w, h, rgb, 3)
}

/// Shaffoflik bilan (RGBA).
pub fn encode_rgba(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    encode_with(w, h, rgba, 4)
}

fn encode_with(w: usize, h: usize, data: &[u8], n: usize) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * n + 1) * h);
    for row in data.chunks(w * n) {
        // "Sub" filtri: har bir bayt — chapdagi piksel bilan farqi. Tekis joylar nolga aylanadi.
        raw.push(1);
        for (i, &b) in row.iter().enumerate() {
            raw.push(if i >= n {
                b.wrapping_sub(row[i - n])
            } else {
                b
            });
        }
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, if n == 4 { 6 } else { 2 }, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &zlib(&raw));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u32, bits: u32) {
        self.acc |= u64::from(value) << self.n;
        self.n += bits;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// Huffman kodlari teskari tartibda (eng katta bit birinchi) yoziladi.
    fn code(&mut self, code: u32, len: u32) {
        let mut rev = 0;
        for i in 0..len {
            rev |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.put(rev, len);
    }

    fn literal(&mut self, v: u32) {
        match v {
            0..=143 => self.code(0x30 + v, 8),
            144..=255 => self.code(0x190 + v - 144, 9),
            256..=279 => self.code(v - 256, 7),
            _ => self.code(0xC0 + v - 280, 8),
        }
    }
}

const LEN_BASE: [u32; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u32; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut b = Bits {
        out: vec![0x78, 0x01],
        acc: 0,
        n: 0,
    };
    b.put(1, 1); // oxirgi blok
    b.put(1, 2); // belgilangan Huffman
    const WINDOW: usize = 32768;
    let mut head = vec![usize::MAX; 1 << 15];
    let mut prev = vec![usize::MAX; data.len()];
    let hash = |i: usize| {
        ((usize::from(data[i]) << 10) ^ (usize::from(data[i + 1]) << 5) ^ usize::from(data[i + 2]))
            & 0x7FFF
    };
    let mut i = 0;
    while i < data.len() {
        let mut best = (0, 0);
        if i + 3 <= data.len() {
            let h = hash(i);
            let mut cand = head[h];
            let mut tries = 32;
            while cand != usize::MAX && i - cand <= WINDOW && tries > 0 {
                let max = (data.len() - i).min(258);
                let mut l = 0;
                while l < max && data[cand + l] == data[i + l] {
                    l += 1;
                }
                if l > best.0 {
                    best = (l, i - cand);
                    if l == max {
                        break;
                    }
                }
                cand = prev[cand];
                tries -= 1;
            }
            prev[i] = head[h];
            head[h] = i;
        }
        if best.0 >= 3 {
            let (len, dist) = (best.0 as u32, best.1 as u32);
            let li = LEN_BASE.iter().rposition(|&base| base <= len).unwrap_or(0);
            b.literal(257 + li as u32);
            b.put(len - LEN_BASE[li], LEN_EXTRA[li]);
            let di = DIST_BASE
                .iter()
                .rposition(|&base| base <= dist)
                .unwrap_or(0);
            b.code(di as u32, 5);
            b.put(dist - DIST_BASE[di], DIST_EXTRA[di]);
            // Moslik ichidagi pozitsiyalarni ham xeshga qo'shamiz.
            let end = (i + best.0).min(data.len().saturating_sub(2));
            for (j, slot) in prev.iter_mut().enumerate().take(end).skip(i + 1) {
                let h = hash(j);
                *slot = head[h];
                head[h] = j;
            }
            i += best.0;
        } else {
            b.literal(u32::from(data[i]));
            i += 1;
        }
    }
    b.literal(256);
    if b.n > 0 {
        b.out.push(b.acc as u8);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &x in data {
        s1 = (s1 + u32::from(x)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    b.out.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    b.out
}

// --- O'qish ------------------------------------------------------------------

/// Bitlarni kichik biti birinchi tartibda o'qish (deflate).
struct BitReader<'a> {
    d: &'a [u8],
    pos: usize,
    acc: u64,
    n: u32,
}

impl BitReader<'_> {
    fn need(&mut self, k: u32) -> Option<()> {
        while self.n < k {
            let b = *self.d.get(self.pos)?;
            self.pos += 1;
            self.acc |= u64::from(b) << self.n;
            self.n += 8;
        }
        Some(())
    }

    fn bits(&mut self, k: u32) -> Option<u32> {
        if k == 0 {
            return Some(0);
        }
        self.need(k)?;
        let v = (self.acc & ((1u64 << k) - 1)) as u32;
        self.acc >>= k;
        self.n -= k;
        Some(v)
    }

    fn align(&mut self) {
        let r = self.n % 8;
        self.acc >>= r;
        self.n -= r;
    }
}

/// Kanonik Huffman jadvali: har bir uzunlikdagi kodlar soni va belgilar tartibi.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, r: &mut BitReader) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= r.bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - first < count {
                return self.symbols.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

/// zlib oqimini ochadi (sarlavha va deflate bloklari; nazorat yig'indisi tekshirilmaydi).
pub fn inflate_zlib(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 2
        || data[0] & 0x0f != 8
        || (u16::from(data[0]) << 8 | u16::from(data[1])) % 31 != 0
    {
        return None;
    }
    let mut r = BitReader {
        d: &data[2..],
        pos: 0,
        acc: 0,
        n: 0,
    };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = r.bits(1)?;
        match r.bits(2)? {
            0 => {
                r.align();
                let len = r.bits(16)? as usize;
                let _nlen = r.bits(16)?;
                for _ in 0..len {
                    out.push(r.bits(8)? as u8);
                }
            }
            1 => {
                let mut l = [0u8; 288];
                l[..144].fill(8);
                l[144..256].fill(9);
                l[256..280].fill(7);
                l[280..].fill(8);
                let lit = Huffman::new(&l);
                let dist = Huffman::new(&[5u8; 30]);
                inflate_block(&mut r, &mut out, &lit, &dist)?;
            }
            2 => {
                let hlit = r.bits(5)? as usize + 257;
                let hdist = r.bits(5)? as usize + 1;
                let hclen = r.bits(4)? as usize + 4;
                const ORDER: [usize; 19] = [
                    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                ];
                let mut cl = [0u8; 19];
                for &i in ORDER.iter().take(hclen) {
                    cl[i] = r.bits(3)? as u8;
                }
                let clh = Huffman::new(&cl);
                let mut lengths = Vec::with_capacity(hlit + hdist);
                while lengths.len() < hlit + hdist {
                    match clh.decode(&mut r)? {
                        s @ 0..=15 => lengths.push(s as u8),
                        16 => {
                            let prev = *lengths.last()?;
                            for _ in 0..3 + r.bits(2)? {
                                lengths.push(prev);
                            }
                        }
                        17 => lengths.extend(std::iter::repeat_n(0, 3 + r.bits(3)? as usize)),
                        _ => lengths.extend(std::iter::repeat_n(0, 11 + r.bits(7)? as usize)),
                    }
                }
                if lengths.len() > hlit + hdist {
                    return None;
                }
                let lit = Huffman::new(&lengths[..hlit]);
                let dist = Huffman::new(&lengths[hlit..]);
                inflate_block(&mut r, &mut out, &lit, &dist)?;
            }
            _ => return None,
        }
        if last == 1 {
            return Some(out);
        }
    }
}

fn inflate_block(
    r: &mut BitReader,
    out: &mut Vec<u8>,
    lit: &Huffman,
    dist: &Huffman,
) -> Option<()> {
    loop {
        let s = lit.decode(r)? as usize;
        if s < 256 {
            out.push(s as u8);
        } else if s == 256 {
            return Some(());
        } else {
            let i = s - 257;
            let len = *LEN_BASE.get(i)? + r.bits(*LEN_EXTRA.get(i)?)?;
            let d = dist.decode(r)? as usize;
            let dist = (*DIST_BASE.get(d)? + r.bits(*DIST_EXTRA.get(d)?)?) as usize;
            if dist == 0 || dist > out.len() {
                return None;
            }
            let start = out.len() - dist;
            for k in 0..len as usize {
                out.push(out[start + k]);
            }
        }
    }
}

/// O'qilgan rasm: RGBA, har piksel 4 bayt (alfa oldindan ko'paytirilmagan).
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

/// PNG faylni o'qiydi (8 bitli yoki palitrali 1/2/4/8 bit; interlace'siz).
pub fn decode(png: &[u8]) -> Option<Image> {
    if png.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut at = 8;
    let (mut w, mut h, mut depth, mut color, mut interlace) = (0usize, 0usize, 0u8, 0u8, 0u8);
    let mut palette: Vec<[u8; 4]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat = Vec::new();
    while at + 8 <= png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().ok()?) as usize;
        let kind = &png[at + 4..at + 8];
        let body = png.get(at + 8..at + 8 + len)?;
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes(body.get(0..4)?.try_into().ok()?) as usize;
                h = u32::from_be_bytes(body.get(4..8)?.try_into().ok()?) as usize;
                depth = *body.get(8)?;
                color = *body.get(9)?;
                interlace = *body.get(12)?;
            }
            b"PLTE" => {
                palette = body
                    .chunks_exact(3)
                    .map(|c| [c[0], c[1], c[2], 255])
                    .collect();
            }
            b"tRNS" => trns = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    if w == 0 || h == 0 || w * h > 1 << 26 || interlace > 1 {
        return None;
    }
    for (p, &a) in palette.iter_mut().zip(&trns) {
        p[3] = a;
    }
    let channels = match color {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let ok_depth = match color {
        3 => matches!(depth, 1 | 2 | 4 | 8),
        0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
        _ => matches!(depth, 8 | 16),
    };
    if !ok_depth {
        return None;
    }
    let bits_pp = channels * depth as usize;
    let bpp = bits_pp.div_ceil(8);
    let raw = inflate_zlib(&idat)?;
    // Adam7: 7 ta o'tish (x0, y0, dx, dy); interlace'siz — bitta o'tish.
    let passes: &[(usize, usize, usize, usize)] = if interlace == 1 {
        &[
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ]
    } else {
        &[(0, 0, 1, 1)]
    };
    let mut rgba = vec![0u8; w * h * 4];
    let mut pos = 0;
    for &(x0, y0, dx, dy) in passes {
        let pw = (w + dx - 1 - x0) / dx;
        let ph = (h + dy - 1 - y0) / dy;
        if x0 >= w || y0 >= h || pw == 0 || ph == 0 {
            continue;
        }
        let stride = (pw * bits_pp).div_ceil(8);
        let len = (stride + 1) * ph;
        let rows = unfilter(raw.get(pos..pos + len)?, stride, ph, bpp)?;
        pos += len;
        for py in 0..ph {
            let row = &rows[py * stride..(py + 1) * stride];
            for px in 0..pw {
                let p = pixel(row, px, color, depth, channels, &palette, &trns);
                let at = ((y0 + py * dy) * w + x0 + px * dx) * 4;
                rgba[at..at + 4].copy_from_slice(&p);
            }
        }
    }
    Some(Image { w, h, rgba })
}

/// Qator filtrlarini ochadi: `raw` — har qator oldida filtr bayti.
fn unfilter(raw: &[u8], stride: usize, h: usize, bpp: usize) -> Option<Vec<u8>> {
    let mut rows = vec![0u8; stride * h];
    for y in 0..h {
        let filter = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        let (done, cur) = rows.split_at_mut(y * stride);
        let prev = if y > 0 {
            &done[(y - 1) * stride..]
        } else {
            &[][..]
        };
        let cur = &mut cur[..stride];
        for i in 0..stride {
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let b = prev.get(i).copied().unwrap_or(0);
            let c = if i >= bpp {
                prev.get(i - bpp).copied().unwrap_or(0)
            } else {
                0
            };
            let pred = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => {
                    let p = i16::from(a) + i16::from(b) - i16::from(c);
                    let (pa, pb, pc) = (
                        (p - i16::from(a)).abs(),
                        (p - i16::from(b)).abs(),
                        (p - i16::from(c)).abs(),
                    );
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => return None,
            };
            cur[i] = src[i].wrapping_add(pred);
        }
    }
    Some(rows)
}

/// `x`-pikselning RGBA qiymati (16 bit — yuqori bayt, 1/2/4 bit kulrang — 0..255 ga).
fn pixel(
    row: &[u8],
    x: usize,
    color: u8,
    depth: u8,
    channels: usize,
    palette: &[[u8; 4]],
    trns: &[u8],
) -> [u8; 4] {
    let d = depth as usize;
    // `k`-kanal: xom qiymat (16 bitda — to'liq) va 8 bitli ko'rinishi.
    let sample = |k: usize| -> (u16, u8) {
        let i = x * channels + k;
        match d {
            16 => {
                let v = u16::from_be_bytes([row[i * 2], row[i * 2 + 1]]);
                (v, (v >> 8) as u8)
            }
            8 => (u16::from(row[i]), row[i]),
            _ => {
                let per = 8 / d;
                let shift = 8 - d * (i % per + 1);
                let v = (row[i / per] >> shift) & ((1u16 << d) - 1) as u8;
                (u16::from(v), (u16::from(v) * 255 / ((1u16 << d) - 1)) as u8)
            }
        }
    };
    let key = |k: usize| u16::from_be_bytes([trns[2 * k], trns[2 * k + 1]]);
    match color {
        6 => [sample(0).1, sample(1).1, sample(2).1, sample(3).1],
        4 => {
            let v = sample(0).1;
            [v, v, v, sample(1).1]
        }
        2 => {
            let (r, g, b) = (sample(0), sample(1), sample(2));
            let transparent = trns.len() >= 6 && [key(0), key(1), key(2)] == [r.0, g.0, b.0];
            [r.1, g.1, b.1, if transparent { 0 } else { 255 }]
        }
        0 => {
            let v = sample(0);
            let transparent = trns.len() >= 2 && key(0) == v.0;
            [v.1, v.1, v.1, if transparent { 0 } else { 255 }]
        }
        _ => palette
            .get(sample(0).0 as usize)
            .copied()
            .unwrap_or([0, 0, 0, 0]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_reference() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn decode_reads_back_what_encode_wrote() {
        let (w, h) = (37, 23);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
        let img = decode(&encode(w, h, &rgb)).expect("o'qildi");
        assert_eq!((img.w, img.h), (w, h));
        for i in 0..w * h {
            assert_eq!(&img.rgba[i * 4..i * 4 + 3], &rgb[i * 3..i * 3 + 3]);
            assert_eq!(img.rgba[i * 4 + 3], 255);
        }
    }

    #[test]
    fn inflate_stored_and_dynamic_blocks() {
        // Saqlangan blok: "abc".
        let stored = [0x78, 0x01, 0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
        assert_eq!(inflate_zlib(&stored).as_deref(), Some(&b"abc"[..]));
        // Dinamik Huffman: Python'da `zlib.compress(matn, 9)` natijasi.
        let dynamic = [
            0x78, 0xda, 0x6d, 0xd2, 0x4b, 0x0e, 0xc2, 0x40, 0x0c, 0x03, 0xd0, 0xab, 0xcc, 0x05,
            0x90, 0xe8, 0x74, 0x3e, 0x19, 0x71, 0x1a, 0x16, 0x5d, 0x14, 0x89, 0xa9, 0x54, 0x01,
            0xe7, 0x67, 0x07, 0x9b, 0xb7, 0xb5, 0xe2, 0xd8, 0xb1, 0x33, 0xdf, 0xe7, 0x65, 0xde,
            0x5f, 0xfb, 0x67, 0x4b, 0xd7, 0xb4, 0x3d, 0x8f, 0xc7, 0x7e, 0x4b, 0xf3, 0x8f, 0x2d,
            0xc0, 0x0a, 0xb0, 0x21, 0x6e, 0x03, 0x98, 0x2b, 0xc0, 0x55, 0x93, 0x45, 0x3b, 0x9b,
            0xc4, 0x43, 0x2e, 0x57, 0x89, 0x8b, 0x5d, 0x3a, 0xc0, 0x9e, 0x45, 0x97, 0x8c, 0xb4,
            0x9b, 0x26, 0x07, 0x2f, 0x97, 0xcd, 0xce, 0x26, 0xb4, 0xb3, 0x8a, 0x3e, 0x98, 0x26,
            0x5b, 0x63, 0xbd, 0xdc, 0x29, 0x7a, 0x95, 0xcf, 0x50, 0x1e, 0x3a, 0x3d, 0x2b, 0xf7,
            0x10, 0xbd, 0x4a, 0x3c, 0x2b, 0x8f, 0xe0, 0xcf, 0xf0, 0x3d, 0x64, 0x69, 0xd1, 0x64,
            0x28, 0xce, 0xf6, 0x03, 0xbf, 0xd3, 0x5f, 0x1b, 0xc5,
        ];
        assert_eq!((dynamic[2] >> 1) & 3, 2, "dinamik blok");
        let expected: String = (0..40)
            .map(|i| format!("nur-native {} emoji; ", i * i % 97))
            .collect();
        let out = inflate_zlib(&dynamic).expect("ochildi");
        assert_eq!(out, expected.as_bytes());
    }

    #[test]
    fn flat_image_compresses_well() {
        let rgb = vec![200u8; 300 * 200 * 3];
        let png = encode(300, 200, &rgb);
        assert!(png.len() < 3000, "{}", png.len());
    }
}

#[cfg(test)]
mod fixture_tests {
    /// ImageMagick yasagan fayllar; kutilgan piksellar — Pillow'dan (8 bitli RGBA).
    #[test]
    fn interlaced_16bit_palette_and_gray() {
        let cases: [(&[u8], &[u8], usize); 3] = [
            (
                include_bytes!("../tests/fixtures/i16.png"),
                include_bytes!("../tests/fixtures/i16.rgba"),
                1,
            ),
            (
                include_bytes!("../tests/fixtures/ipal.png"),
                include_bytes!("../tests/fixtures/ipal.rgba"),
                0,
            ),
            (
                include_bytes!("../tests/fixtures/g2.png"),
                include_bytes!("../tests/fixtures/g2.rgba"),
                0,
            ),
        ];
        for (png, want, tolerance) in cases {
            let img = super::decode(png).expect("o'qildi");
            assert_eq!(img.rgba.len(), want.len());
            for (i, (a, b)) in img.rgba.iter().zip(want).enumerate() {
                assert!(a.abs_diff(*b) as usize <= tolerance, "bayt {i}: {a} ≠ {b}");
            }
        }
    }

    /// Buzilgan fayllar: panika yo'q (CRC tekshirilmaydi — xato ichkariga yetib boradi).
    #[test]
    fn corrupted_input_never_panics() {
        let files: [&[u8]; 3] = [
            include_bytes!("../tests/fixtures/i16.png"),
            include_bytes!("../tests/fixtures/ipal.png"),
            include_bytes!("../tests/fixtures/g2.png"),
        ];
        let mut seed = 777u32;
        for f in files {
            for _ in 0..500 {
                let mut d = f.to_vec();
                for _ in 0..2 {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                    let i = 8 + (seed >> 8) as usize % (d.len() - 8);
                    d[i] = (seed >> 3) as u8;
                }
                let _ = super::decode(&d);
            }
        }
    }
}
