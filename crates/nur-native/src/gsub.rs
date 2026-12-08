//! # GSUB: harflarni almashtirish (OpenType)
//!
//! Rangli emoji shrifti ketma-ketliklarni bitta rasmga birlashtiradi: bayroqlar
//! (🇺🇿 = ikki mintaqa harfi), oilalar (👨‍👩‍👧 = ZWJ bilan bog'langan odamlar),
//! teri rangi (👍🏽), klaviatura tugmalari (1️⃣). Bularning hammasi `ccmp`
//! xususiyati orqali GSUB jadvalida yozilgan.
//!
//! Qo'llab-quvvatlanadigan qidiruvlar: 1 (bitta), 2 (ko'p), 4 (ligatura),
//! 5 va 6 (kontekst, 1–3 formatlar), 7 (kengaytma). Qidiruv bayroqlari
//! (belgilarni o'tkazib yuborish) hisobga olinmaydi — emoji uchun kerak emas.

use crate::font::{u16_at, u32_at};

/// Harf va u kelib chiqqan belgining matndagi o'rni.
pub type Slot = (u16, usize);

pub struct Gsub {
    lookup_list: usize,
    /// `ccmp` qidiruvlari (qo'llash tartibida).
    lookups: Vec<u16>,
}

/// Kontekst qoidasidagi ketma-ketlik: harflar, sinflar yoki qamrovlar ro'yxati.
#[derive(Clone, Copy)]
enum Seq {
    Glyphs(usize),
    Classes(usize, usize),
    Coverages(usize, usize),
}

impl Seq {
    fn test(self, d: &[u8], k: usize, g: u16) -> bool {
        match self {
            Seq::Glyphs(at) => u16_at(d, at + 2 * k) == g,
            Seq::Classes(cd, at) => u16_at(d, at + 2 * k) == class(d, cd, g),
            Seq::Coverages(base, at) => {
                coverage(d, base + u16_at(d, at + 2 * k) as usize, g).is_some()
            }
        }
    }
}

/// Qamrov jadvalidagi o'rin.
pub(crate) fn coverage(d: &[u8], cov: usize, g: u16) -> Option<usize> {
    let n = u16_at(d, cov + 2) as usize;
    match u16_at(d, cov) {
        1 => {
            let (mut lo, mut hi) = (0, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let v = u16_at(d, cov + 4 + 2 * mid);
                match v.cmp(&g) {
                    std::cmp::Ordering::Equal => return Some(mid),
                    std::cmp::Ordering::Less => lo = mid + 1,
                    std::cmp::Ordering::Greater => hi = mid,
                }
            }
            None
        }
        2 => {
            let (mut lo, mut hi) = (0, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let r = cov + 4 + 6 * mid;
                let (start, end) = (u16_at(d, r), u16_at(d, r + 2));
                if g < start {
                    hi = mid;
                } else if g > end {
                    lo = mid + 1;
                } else {
                    return Some(u16_at(d, r + 4) as usize + usize::from(g - start));
                }
            }
            None
        }
        _ => None,
    }
}

/// Sinf jadvali (`0` — jadval yo'q: hamma harf 0-sinfda).
pub(crate) fn class(d: &[u8], cd: usize, g: u16) -> u16 {
    if cd == 0 {
        return 0;
    }
    match u16_at(d, cd) {
        1 => {
            let start = u16_at(d, cd + 2);
            let n = u16_at(d, cd + 4);
            if g >= start && g - start < n {
                u16_at(d, cd + 6 + 2 * usize::from(g - start))
            } else {
                0
            }
        }
        2 => {
            let n = u16_at(d, cd + 2) as usize;
            let (mut lo, mut hi) = (0, n);
            while lo < hi {
                let mid = (lo + hi) / 2;
                let r = cd + 4 + 6 * mid;
                if g < u16_at(d, r) {
                    hi = mid;
                } else if g > u16_at(d, r + 2) {
                    lo = mid + 1;
                } else {
                    return u16_at(d, r + 4);
                }
            }
            0
        }
        _ => 0,
    }
}

/// Jadval ichidagi nisbiy siljish (`0` — yo'q).
fn sub_off(d: &[u8], base: usize, at: usize) -> usize {
    match u16_at(d, at) {
        0 => 0,
        o => base + o as usize,
    }
}

impl Gsub {
    /// `gsub` — jadval boshi. `ccmp` bo'lmasa — `None`.
    pub fn parse(d: &[u8], gsub: usize) -> Option<Gsub> {
        let features = gsub + u16_at(d, gsub + 6) as usize;
        let lookup_list = gsub + u16_at(d, gsub + 8) as usize;
        let mut lookups = Vec::new();
        for i in 0..u16_at(d, features) as usize {
            let rec = features + 2 + 6 * i;
            if d.get(rec..rec + 4)? != b"ccmp" {
                continue;
            }
            let f = features + u16_at(d, rec + 4) as usize;
            for j in 0..u16_at(d, f + 2) as usize {
                lookups.push(u16_at(d, f + 4 + 2 * j));
            }
        }
        lookups.sort_unstable();
        lookups.dedup();
        (!lookups.is_empty()).then_some(Gsub {
            lookup_list,
            lookups,
        })
    }

    /// `ccmp` qidiruvlarini harflar ketma-ketligiga qo'llaydi.
    pub fn apply(&self, d: &[u8], buf: &mut Vec<Slot>) {
        for &l in &self.lookups {
            let mut i = 0;
            while i < buf.len() {
                i = self.apply_at(d, l, buf, i, 0).unwrap_or(i + 1);
            }
        }
    }

    /// `l`-qidiruvni `i`-o'rinda sinaydi. Qo'llansa — keyingi o'rin.
    fn apply_at(
        &self,
        d: &[u8],
        l: u16,
        buf: &mut Vec<Slot>,
        i: usize,
        depth: u8,
    ) -> Option<usize> {
        if depth > 6 || l >= u16_at(d, self.lookup_list) {
            return None;
        }
        let lookup = self.lookup_list + u16_at(d, self.lookup_list + 2 + 2 * l as usize) as usize;
        let kind = u16_at(d, lookup);
        for s in 0..u16_at(d, lookup + 4) as usize {
            let mut st = lookup + u16_at(d, lookup + 6 + 2 * s) as usize;
            let mut kind = kind;
            if kind == 7 {
                kind = u16_at(d, st + 2);
                st += u32_at(d, st + 4) as usize;
            }
            if let Some(next) = self.subtable(d, kind, st, buf, i, depth) {
                return Some(next);
            }
        }
        None
    }

    fn subtable(
        &self,
        d: &[u8],
        kind: u16,
        st: usize,
        buf: &mut Vec<Slot>,
        i: usize,
        depth: u8,
    ) -> Option<usize> {
        let g = buf.get(i)?.0;
        let format = u16_at(d, st);
        // 5/6-turlar 3-formatida qamrov boshqa joyda.
        let first_cov = || coverage(d, st + u16_at(d, st + 2) as usize, g);
        match (kind, format) {
            (1, 1) => {
                first_cov()?;
                buf[i].0 = g.wrapping_add(u16_at(d, st + 4));
                Some(i + 1)
            }
            (1, 2) => {
                let ci = first_cov()?;
                buf[i].0 = u16_at(d, st + 6 + 2 * ci);
                Some(i + 1)
            }
            (2, 1) => {
                let ci = first_cov()?;
                let seq = st + u16_at(d, st + 6 + 2 * ci) as usize;
                let n = u16_at(d, seq) as usize;
                let cluster = buf[i].1;
                let glyphs = (0..n).map(|k| (u16_at(d, seq + 2 + 2 * k), cluster));
                buf.splice(i..=i, glyphs);
                Some(i + n)
            }
            (4, 1) => {
                let ci = first_cov()?;
                let set = st + u16_at(d, st + 6 + 2 * ci) as usize;
                for k in 0..u16_at(d, set) as usize {
                    let lig = set + u16_at(d, set + 2 + 2 * k) as usize;
                    let n = u16_at(d, lig + 2) as usize;
                    if n == 0 || i + n > buf.len() {
                        continue;
                    }
                    if (1..n).all(|c| buf[i + c].0 == u16_at(d, lig + 4 + 2 * (c - 1))) {
                        let cluster = buf[i].1;
                        buf.splice(i..i + n, [(u16_at(d, lig), cluster)]);
                        return Some(i + 1);
                    }
                }
                None
            }
            (5, 1) => {
                let ci = first_cov()?;
                let set = sub_off(d, st, st + 6 + 2 * ci);
                self.rules(d, set, buf, i, depth, |r| {
                    let n = u16_at(d, r) as usize;
                    let input = Seq::Glyphs(r + 4);
                    (
                        Seq::Glyphs(0),
                        0,
                        input,
                        n,
                        Seq::Glyphs(0),
                        0,
                        u16_at(d, r + 2),
                        r + 4 + 2 * (n.max(1) - 1),
                    )
                })
            }
            (5, 2) => {
                first_cov()?;
                let cd = sub_off(d, st, st + 4);
                let c = class(d, cd, g) as usize;
                if c >= u16_at(d, st + 6) as usize {
                    return None;
                }
                let set = sub_off(d, st, st + 8 + 2 * c);
                self.rules(d, set, buf, i, depth, |r| {
                    let n = u16_at(d, r) as usize;
                    let input = Seq::Classes(cd, r + 4);
                    (
                        Seq::Glyphs(0),
                        0,
                        input,
                        n,
                        Seq::Glyphs(0),
                        0,
                        u16_at(d, r + 2),
                        r + 4 + 2 * (n.max(1) - 1),
                    )
                })
            }
            (5, 3) => {
                let n = u16_at(d, st + 2) as usize;
                coverage(d, st + u16_at(d, st + 6) as usize, g)?;
                let input = Seq::Coverages(st, st + 8);
                let records = st + 6 + 2 * n;
                self.context(
                    d,
                    buf,
                    i,
                    depth,
                    (
                        Seq::Glyphs(0),
                        0,
                        input,
                        n,
                        Seq::Glyphs(0),
                        0,
                        u16_at(d, st + 4),
                        records,
                    ),
                )
            }
            (6, 1) => {
                let ci = first_cov()?;
                let set = sub_off(d, st, st + 6 + 2 * ci);
                self.rules(d, set, buf, i, depth, |r| {
                    chain_rule(d, r, Seq::Glyphs, Seq::Glyphs, Seq::Glyphs)
                })
            }
            (6, 2) => {
                first_cov()?;
                let (bcd, icd, acd) = (
                    sub_off(d, st, st + 4),
                    sub_off(d, st, st + 6),
                    sub_off(d, st, st + 8),
                );
                let c = class(d, icd, g) as usize;
                if c >= u16_at(d, st + 10) as usize {
                    return None;
                }
                let set = sub_off(d, st, st + 12 + 2 * c);
                self.rules(d, set, buf, i, depth, |r| {
                    chain_rule(
                        d,
                        r,
                        |at| Seq::Classes(bcd, at),
                        |at| Seq::Classes(icd, at),
                        |at| Seq::Classes(acd, at),
                    )
                })
            }
            (6, 3) => {
                let mut p = st + 2;
                let nb = u16_at(d, p) as usize;
                let back = Seq::Coverages(st, p + 2);
                p += 2 + 2 * nb;
                let ni = u16_at(d, p) as usize;
                if ni == 0 {
                    return None;
                }
                coverage(d, st + u16_at(d, p + 2) as usize, g)?;
                let input = Seq::Coverages(st, p + 4);
                p += 2 + 2 * ni;
                let na = u16_at(d, p) as usize;
                let ahead = Seq::Coverages(st, p + 2);
                p += 2 + 2 * na;
                let rule = (back, nb, input, ni, ahead, na, u16_at(d, p), p + 2);
                self.context(d, buf, i, depth, rule)
            }
            _ => None,
        }
    }

    /// Qoidalar to'plami: birinchi mos kelgani qo'llanadi.
    fn rules(
        &self,
        d: &[u8],
        set: usize,
        buf: &mut Vec<Slot>,
        i: usize,
        depth: u8,
        rule: impl Fn(usize) -> Rule,
    ) -> Option<usize> {
        if set == 0 {
            return None;
        }
        (0..u16_at(d, set) as usize).find_map(|k| {
            let r = set + u16_at(d, set + 2 + 2 * k) as usize;
            self.context(d, buf, i, depth, rule(r))
        })
    }

    /// Kontekst mos kelsa, ichki qidiruvlarni qo'llaydi.
    fn context(
        &self,
        d: &[u8],
        buf: &mut Vec<Slot>,
        i: usize,
        depth: u8,
        rule: Rule,
    ) -> Option<usize> {
        let (back, nb, input, ni, ahead, na, subst, records) = rule;
        if ni == 0 || i + ni > buf.len() || i < nb || i + ni + na > buf.len() {
            return None;
        }
        let ok = (1..ni).all(|k| input.test(d, k - 1, buf[i + k].0))
            && (0..nb).all(|k| back.test(d, k, buf[i - 1 - k].0))
            && (0..na).all(|k| ahead.test(d, k, buf[i + ni + k].0));
        if !ok {
            return None;
        }
        let len = buf.len();
        for r in 0..subst as usize {
            let at = records + 4 * r;
            let pos = i + u16_at(d, at) as usize;
            if pos < buf.len() {
                self.apply_at(d, u16_at(d, at + 2), buf, pos, depth + 1);
            }
        }
        let end = (i + ni + buf.len()).saturating_sub(len);
        Some(end.max(i + 1))
    }
}

/// (orqa, soni, kirish, soni, oldinga, soni, almashtirishlar, yozuvlar boshi).
type Rule = (Seq, usize, Seq, usize, Seq, usize, u16, usize);

/// Zanjirli kontekst qoidasi (6-tur, 1/2-format).
fn chain_rule(
    d: &[u8],
    r: usize,
    back: impl Fn(usize) -> Seq,
    input: impl Fn(usize) -> Seq,
    ahead: impl Fn(usize) -> Seq,
) -> Rule {
    let mut p = r;
    let nb = u16_at(d, p) as usize;
    let b = back(p + 2);
    p += 2 + 2 * nb;
    let ni = u16_at(d, p) as usize;
    let inp = input(p + 2);
    p += 2 + 2 * ni.saturating_sub(1);
    let na = u16_at(d, p) as usize;
    let a = ahead(p + 2);
    p += 2 + 2 * na;
    (b, nb, inp, ni, a, na, u16_at(d, p), p + 2)
}
