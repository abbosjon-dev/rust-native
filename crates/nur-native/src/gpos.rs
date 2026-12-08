//! # GPOS: harflarni joylash (OpenType)
//!
//! Ikki xususiyat:
//! - `kern` — juftlik bo'yicha masofa (`AV`, `To`, `Ta`): 2-qidiruv, 1 va 2 formatlar;
//! - `mark` — diakritik belgini asosiy harfga ulash (arab harakatlari, `é` kabi
//!   birikuvchi belgilar): 4-qidiruv, langarlar (anchor) bo'yicha.
//!
//! 9-qidiruv (kengaytma) orqali kelganlari ham o'qiladi. Qidiruv bayroqlari va
//! skript/til tanlovi hisobga olinmaydi: barcha skriptlardagi qidiruvlar birlashadi.

use crate::font::{u16_at, u32_at};
use crate::gsub::{class, coverage};

pub struct Gpos {
    /// `kern` ostjadvallari (jadval boshidan mutlaq o'rin).
    kern: Vec<usize>,
    /// `mark` ostjadvallari.
    mark: Vec<usize>,
}

fn i16_at(d: &[u8], o: usize) -> i16 {
    u16_at(d, o) as i16
}

/// Qiymat yozuvining baytlardagi o'lchami.
fn value_size(format: u16) -> usize {
    2 * (format & 0xFF).count_ones() as usize
}

/// Qiymat yozuvidagi `XAdvance` (bo'lmasa 0).
fn x_advance(d: &[u8], format: u16, at: usize) -> i16 {
    if format & 4 == 0 {
        return 0;
    }
    i16_at(d, at + 2 * (format & 3).count_ones() as usize)
}

impl Gpos {
    /// `gpos` — jadval boshi. `kern` ham, `mark` ham bo'lmasa — `None`.
    pub fn parse(d: &[u8], gpos: usize) -> Option<Gpos> {
        let features = gpos + u16_at(d, gpos + 6) as usize;
        let lookup_list = gpos + u16_at(d, gpos + 8) as usize;
        let (mut kern_l, mut mark_l) = (Vec::new(), Vec::new());
        for i in 0..u16_at(d, features) as usize {
            let rec = features + 2 + 6 * i;
            let list = match d.get(rec..rec + 4)? {
                b"kern" => &mut kern_l,
                b"mark" => &mut mark_l,
                _ => continue,
            };
            let f = features + u16_at(d, rec + 4) as usize;
            for j in 0..u16_at(d, f + 2) as usize {
                list.push(u16_at(d, f + 4 + 2 * j));
            }
        }
        let subtables = |mut ls: Vec<u16>, want: u16| -> Vec<usize> {
            ls.sort_unstable();
            ls.dedup();
            let mut out = Vec::new();
            for l in ls {
                if l >= u16_at(d, lookup_list) {
                    continue;
                }
                let lookup = lookup_list + u16_at(d, lookup_list + 2 + 2 * l as usize) as usize;
                let kind = u16_at(d, lookup);
                for s in 0..u16_at(d, lookup + 4) as usize {
                    let st = lookup + u16_at(d, lookup + 6 + 2 * s) as usize;
                    if kind == 9 && u16_at(d, st + 2) == want {
                        out.push(st + u32_at(d, st + 4) as usize);
                    } else if kind == want {
                        out.push(st);
                    }
                }
            }
            out
        };
        let g = Gpos {
            kern: subtables(kern_l, 2),
            mark: subtables(mark_l, 4),
        };
        (!g.kern.is_empty() || !g.mark.is_empty()).then_some(g)
    }

    /// `a` dan keyin `b` kelganda `a` ning kengligiga qo'shimcha (shrift birligida).
    pub fn kern(&self, d: &[u8], a: u16, b: u16) -> i16 {
        for &st in &self.kern {
            let Some(ci) = coverage(d, st + u16_at(d, st + 2) as usize, a) else {
                continue;
            };
            let (vf1, vf2) = (u16_at(d, st + 4), u16_at(d, st + 6));
            let size = value_size(vf1) + value_size(vf2);
            match u16_at(d, st) {
                1 => {
                    if ci >= u16_at(d, st + 8) as usize {
                        continue;
                    }
                    let set = st + u16_at(d, st + 10 + 2 * ci) as usize;
                    let rec = 2 + size;
                    let (mut lo, mut hi) = (0, u16_at(d, set) as usize);
                    while lo < hi {
                        let mid = (lo + hi) / 2;
                        let at = set + 2 + mid * rec;
                        match u16_at(d, at).cmp(&b) {
                            std::cmp::Ordering::Equal => return x_advance(d, vf1, at + 2),
                            std::cmp::Ordering::Less => lo = mid + 1,
                            std::cmp::Ordering::Greater => hi = mid,
                        }
                    }
                }
                2 => {
                    let c1 = class(d, st + u16_at(d, st + 8) as usize, a) as usize;
                    let c2 = class(d, st + u16_at(d, st + 10) as usize, b) as usize;
                    let (n1, n2) = (u16_at(d, st + 12) as usize, u16_at(d, st + 14) as usize);
                    if c1 < n1 && c2 < n2 {
                        return x_advance(d, vf1, st + 16 + (c1 * n2 + c2) * size);
                    }
                }
                _ => {}
            }
        }
        0
    }

    /// Belgi (mark) harfmi.
    pub fn is_mark(&self, d: &[u8], g: u16) -> bool {
        self.mark
            .iter()
            .any(|&st| coverage(d, st + u16_at(d, st + 2) as usize, g).is_some())
    }

    /// Belgini `base` harfiga ulash: belgi boshining asosiy harf boshiga
    /// nisbatan siljishi (shrift birligida, y — yuqoriga).
    pub fn attach(&self, d: &[u8], base: u16, mark: u16) -> Option<(i16, i16)> {
        for &st in &self.mark {
            let Some(mi) = coverage(d, st + u16_at(d, st + 2) as usize, mark) else {
                continue;
            };
            let Some(bi) = coverage(d, st + u16_at(d, st + 4) as usize, base) else {
                continue;
            };
            let classes = u16_at(d, st + 6) as usize;
            let marks = st + u16_at(d, st + 8) as usize;
            let bases = st + u16_at(d, st + 10) as usize;
            let rec = marks + 2 + 4 * mi;
            let cls = u16_at(d, rec) as usize;
            let mark_anchor = marks + u16_at(d, rec + 2) as usize;
            let off = u16_at(d, bases + 2 + 2 * (bi * classes + cls)) as usize;
            if cls >= classes || off == 0 {
                continue;
            }
            let base_anchor = bases + off;
            return Some((
                i16_at(d, base_anchor + 2).saturating_sub(i16_at(d, mark_anchor + 2)),
                i16_at(d, base_anchor + 4).saturating_sub(i16_at(d, mark_anchor + 4)),
            ));
        }
        None
    }
}
