//! # O'ngdan chapga yoziladigan matn: bidi tartib va arab harf shakllari
//!
//! **Bidi** — Unicode ikki yo'nalishli algoritmining (UBA, TR9) soddalashtirilgan
//! qismi: belgilar turi, W1–W7, N1–N2, I1–I2 qoidalari va L2 (qatorni teskari
//! aylantirish). Ichma-ich yo'nalish belgilari (LRE, RLI, …) qo'llanmaydi.
//! Asosiy yo'nalish — birinchi "kuchli" belgidan (P2/P3).
//!
//! **Arab yozuvi** — harf qo'shnilariga qarab to'rt shakldan biri: alohida, oxirgi,
//! bosh, o'rta. Shakllar Unicode "taqdimot shakllari"dan (U+FB50–U+FEFF) olinadi —
//! shriftning GSUB jadvalisiz ham ishlaydi. Lam-alif — bitta ligatura.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum T {
    L,
    R,
    Al,
    En,
    An,
    Es,
    Et,
    Cs,
    Nsm,
    /// Neytral: bo'shliq, tinish belgilari, emoji.
    N,
}

/// Matnda o'ngdan chapga yoziladigan belgi bormi (tez tekshiruv).
pub fn has_rtl(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(class(c), T::R | T::Al | T::An))
}

fn class(c: char) -> T {
    let u = c as u32;
    match u {
        0x30..=0x39 | 0x06F0..=0x06F9 => T::En,
        0x0660..=0x0669 | 0x066B | 0x066C => T::An,
        0x2B | 0x2D | 0x2212 => T::Es,
        0x23..=0x25 | 0xA2..=0xA5 | 0xB0 | 0xB1 | 0x066A | 0x20A0..=0x20CF | 0x2030 => T::Et,
        0x2C | 0x2E | 0x2F | 0x3A | 0xA0 => T::Cs,
        0x0300..=0x036F
        | 0x0591..=0x05BD
        | 0x05BF
        | 0x05C1
        | 0x05C2
        | 0x05C4
        | 0x05C5
        | 0x05C7
        | 0x0610..=0x061A
        | 0x064B..=0x065F
        | 0x0670
        | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4
        | 0x06E7
        | 0x06E8
        | 0x06EA..=0x06ED
        | 0xFE00..=0xFE0F
        | 0x200D
        | 0x20E3 => T::Nsm,
        0x0590..=0x05FF | 0x07C0..=0x085F | 0xFB1D..=0xFB4F | 0x10800..=0x10FFF => T::R,
        0x0600..=0x07BF | 0x0860..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => T::Al,
        _ if c.is_alphanumeric() => T::L,
        _ => T::N,
    }
}

/// Har bir belgining yo'nalish darajasi (juft — chapdan o'ngga, toq — o'ngdan
/// chapga). O'ngdan chapga belgi bo'lmasa — `None`.
pub fn levels(chars: &[char]) -> Option<Vec<u8>> {
    let mut t: Vec<T> = chars.iter().map(|&c| class(c)).collect();
    if !t.iter().any(|x| matches!(x, T::R | T::Al | T::An)) {
        return None;
    }
    // P2/P3: asosiy yo'nalish.
    let base_rtl = t
        .iter()
        .find(|x| matches!(x, T::L | T::R | T::Al))
        .is_some_and(|x| *x != T::L);
    let base = u8::from(base_rtl);
    let sos = if base_rtl { T::R } else { T::L };
    let n = t.len();
    // W1: belgi qo'shimchasi oldingi belgi turini oladi.
    for i in 0..n {
        if t[i] == T::Nsm {
            t[i] = if i == 0 { sos } else { t[i - 1] };
        }
    }
    // W2, W3: arab matnidagi raqamlar — arab raqamlari; AL → R.
    let mut last_strong = sos;
    for x in &mut t {
        match *x {
            T::L | T::R | T::Al => last_strong = *x,
            T::En if last_strong == T::Al => *x = T::An,
            _ => {}
        }
    }
    for x in &mut t {
        if *x == T::Al {
            *x = T::R;
        }
    }
    // W4: raqamlar orasidagi bitta ajratkich.
    for i in 1..n.saturating_sub(1) {
        let (a, b) = (t[i - 1], t[i + 1]);
        if (t[i] == T::Es && a == T::En && b == T::En)
            || (t[i] == T::Cs && a == b && matches!(a, T::En | T::An))
        {
            t[i] = a;
        }
    }
    // W5: raqamga yondosh valyuta/foiz belgilari.
    let mut i = 0;
    while i < n {
        if t[i] == T::Et {
            let start = i;
            while i < n && t[i] == T::Et {
                i += 1;
            }
            let near = (start > 0 && t[start - 1] == T::En) || (i < n && t[i] == T::En);
            if near {
                t[start..i].fill(T::En);
            }
        } else {
            i += 1;
        }
    }
    // W6: qolgan ajratkichlar — neytral.
    for x in &mut t {
        if matches!(x, T::Es | T::Et | T::Cs) {
            *x = T::N;
        }
    }
    // W7: lotin matnidagi raqamlar — lotin.
    let mut last_strong = sos;
    for x in &mut t {
        match *x {
            T::L | T::R => last_strong = *x,
            T::En if last_strong == T::L => *x = T::L,
            _ => {}
        }
    }
    let strong = |x: T| match x {
        T::L => Some(T::L),
        T::R | T::En | T::An => Some(T::R),
        _ => None,
    };
    // N0: qavs juftlari — ichidagi matn yo'nalishini oladi, ikkala qavs bir xil.
    let mut stack: Vec<(usize, char)> = Vec::new();
    let mut pairs = Vec::new();
    for (i, &c) in chars.iter().enumerate() {
        if t[i] != T::N {
            continue;
        }
        match c {
            '(' | '[' | '{' if stack.len() < 63 => stack.push((i, mirror(c))),
            ')' | ']' | '}' => {
                if let Some(k) = stack.iter().rposition(|&(_, close)| close == c) {
                    pairs.push((stack[k].0, i));
                    stack.truncate(k);
                }
            }
            _ => {}
        }
    }
    pairs.sort_unstable();
    for (open, close) in pairs {
        let inside: Vec<T> = t[open + 1..close]
            .iter()
            .filter_map(|&x| strong(x))
            .collect();
        let dir = if inside.contains(&sos) {
            Some(sos)
        } else if let Some(&other) = inside.first() {
            // Faqat teskari yo'nalish ichida: qavs oldidagi kontekstga qaraymiz.
            let before = t[..open]
                .iter()
                .rev()
                .find_map(|&x| strong(x))
                .unwrap_or(sos);
            Some(if before == other { other } else { sos })
        } else {
            None
        };
        if let Some(d) = dir {
            t[open] = d;
            t[close] = d;
        }
    }
    // N1/N2: neytrallar ikki yonidagi yo'nalish bir xil bo'lsa — o'sha, aks holda asosiy.
    let mut i = 0;
    while i < n {
        if t[i] != T::N {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && t[i] == T::N {
            i += 1;
        }
        let before = if start == 0 {
            Some(sos)
        } else {
            strong(t[start - 1])
        };
        let after = if i == n { Some(sos) } else { strong(t[i]) };
        let dir = match (before, after) {
            (Some(a), Some(b)) if a == b => a,
            _ => sos,
        };
        t[start..i].fill(dir);
    }
    // I1/I2: darajalar.
    Some(
        t.iter()
            .map(|x| match (base % 2, x) {
                (0, T::R) => base + 1,
                (0, T::An | T::En) => base + 2,
                (1, T::L | T::En | T::An) => base + 1,
                _ => base,
            })
            .collect(),
    )
}

/// L2: ko'rinish tartibi — eng yuqori darajadan eng past toq darajagacha
/// ketma-ket bo'laklarni teskari aylantirish.
pub fn reorder(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let Some(&max) = levels.iter().max() else {
        return order;
    };
    let min_odd = levels
        .iter()
        .copied()
        .filter(|l| l % 2 == 1)
        .min()
        .unwrap_or(max + 1);
    let mut lvl = max;
    while lvl >= min_odd && lvl > 0 {
        let mut i = 0;
        while i < order.len() {
            if levels[order[i]] >= lvl {
                let start = i;
                while i < order.len() && levels[order[i]] >= lvl {
                    i += 1;
                }
                order[start..i].reverse();
            } else {
                i += 1;
            }
        }
        lvl -= 1;
    }
    order
}

/// O'ngdan chapga matnda qavslar ko'zgu aksida.
pub fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        c => c,
    }
}

/// Arab harfi: taqdimot shakllarining boshi va soni (2 — faqat o'ngga ulanadi,
/// 4 — ikki tomonga). Tartib: alohida, oxirgi, bosh, o'rta.
fn forms(c: char) -> Option<(u32, u8)> {
    let u = c as u32;
    Some(match u {
        0x0621 => (0xFE80, 1),
        0x0622 => (0xFE81, 2),
        0x0623 => (0xFE83, 2),
        0x0624 => (0xFE85, 2),
        0x0625 => (0xFE87, 2),
        0x0626 => (0xFE89, 4),
        0x0627 => (0xFE8D, 2),
        0x0628 => (0xFE8F, 4),
        0x0629 => (0xFE93, 2),
        0x062A => (0xFE95, 4),
        0x062B => (0xFE99, 4),
        0x062C => (0xFE9D, 4),
        0x062D => (0xFEA1, 4),
        0x062E => (0xFEA5, 4),
        0x062F => (0xFEA9, 2),
        0x0630 => (0xFEAB, 2),
        0x0631 => (0xFEAD, 2),
        0x0632 => (0xFEAF, 2),
        0x0633 => (0xFEB1, 4),
        0x0634 => (0xFEB5, 4),
        0x0635 => (0xFEB9, 4),
        0x0636 => (0xFEBD, 4),
        0x0637 => (0xFEC1, 4),
        0x0638 => (0xFEC5, 4),
        0x0639 => (0xFEC9, 4),
        0x063A => (0xFECD, 4),
        0x0641 => (0xFED1, 4),
        0x0642 => (0xFED5, 4),
        0x0643 => (0xFED9, 4),
        0x0644 => (0xFEDD, 4),
        0x0645 => (0xFEE1, 4),
        0x0646 => (0xFEE5, 4),
        0x0647 => (0xFEE9, 4),
        0x0648 => (0xFEED, 2),
        0x0649 => (0xFEEF, 2),
        0x064A => (0xFEF1, 4),
        // Fors/o'zbek arab yozuvi harflari (Presentation Forms-A).
        0x067E => (0xFB56, 4),
        0x0686 => (0xFB7A, 4),
        0x0698 => (0xFB8A, 2),
        0x06A9 => (0xFB8E, 4),
        0x06AF => (0xFB92, 4),
        0x06CC => (0xFBFC, 4),
        _ => return None,
    })
}

/// Ulanishga ta'sir qilmaydigan belgi (harakatlar).
fn transparent(c: char) -> bool {
    matches!(c as u32,
        0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC
        | 0x06DF..=0x06E4 | 0x06E7 | 0x06E8 | 0x06EA..=0x06ED)
}

/// Ikki tomonga ulanuvchi (yoki tatvil/ZWJ).
fn joins_left(c: char) -> bool {
    matches!(c, '\u{0640}' | '\u{200D}') || forms(c).is_some_and(|f| f.1 == 4)
}

/// O'ngdagi (oldingi) harfga ulana oladi.
fn joins_right(c: char) -> bool {
    matches!(c, '\u{0640}' | '\u{200D}') || forms(c).is_some_and(|f| f.1 >= 2)
}

/// Arab harflarini kontekst shakllariga almashtiradi: (shakl, asl belgi, o'rni).
/// Lam-alifda alif tushib qoladi (ligatura lam o'rnida).
pub fn shape_arabic(chars: &[char]) -> Vec<(char, char, usize)> {
    let mut out = Vec::with_capacity(chars.len());
    let neighbor = |from: usize, step: isize| {
        let mut i = from as isize + step;
        while i >= 0 && (i as usize) < chars.len() {
            let c = chars[i as usize];
            if !transparent(c) {
                return Some((i as usize, c));
            }
            i += step;
        }
        None
    };
    let mut skip = None;
    for (i, &c) in chars.iter().enumerate() {
        if skip == Some(i) {
            continue;
        }
        let Some((base, n)) = forms(c) else {
            out.push((c, c, i));
            continue;
        };
        let prev = neighbor(i, -1).map(|p| p.1);
        let next = neighbor(i, 1);
        let joins_prev = n >= 2 && prev.is_some_and(joins_left);
        // Lam + alif → bitta belgi.
        if c == '\u{0644}'
            && let Some((j, a)) = next
        {
            let lig = match a {
                '\u{0622}' => Some(0xFEF5),
                '\u{0623}' => Some(0xFEF7),
                '\u{0625}' => Some(0xFEF9),
                '\u{0627}' => Some(0xFEFB),
                _ => None,
            };
            if let Some(l) = lig {
                let form = char::from_u32(l + u32::from(joins_prev)).unwrap_or(c);
                out.push((form, c, i));
                skip = Some(j);
                continue;
            }
        }
        let joins_next = n == 4 && next.is_some_and(|(_, c)| joins_right(c));
        let k = match (joins_prev, joins_next) {
            (true, true) => 3,
            (false, true) => 2,
            (true, false) => 1,
            (false, false) => 0,
        };
        let form = char::from_u32(base + k).unwrap_or(c);
        out.push((form, c, i));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visual(s: &str) -> String {
        let chars: Vec<char> = s.chars().collect();
        match levels(&chars) {
            None => s.to_owned(),
            Some(l) => reorder(&l)
                .into_iter()
                .map(|i| {
                    if l[i] % 2 == 1 {
                        mirror(chars[i])
                    } else {
                        chars[i]
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn latin_untouched() {
        assert!(levels(&"Salom 123".chars().collect::<Vec<_>>()).is_none());
    }

    #[test]
    fn hebrew_reversed_numbers_stay() {
        // שלום = ש ל ו ם → ko'rinishda teskari.
        assert_eq!(visual("שלום"), "םולש");
        // Lotin ichida ibroniy so'z: faqat so'z teskari.
        assert_eq!(visual("abc שלום def"), "abc םולש def");
        // Ibroniy ichida raqam o'z tartibida qoladi.
        assert_eq!(visual("שלום 123"), "123 םולש");
        // Ibroniy ichida lotin so'z o'z tartibida.
        assert_eq!(visual("אב abc גד"), "דג abc בא");
        // Qavs juftlari: ichidagi raqam bilan birga o'ngdan chapga bo'lakda.
        assert_eq!(visual("ab אב (12)"), "ab (12) בא");
        assert_eq!(visual("ab (אב) cd"), "ab (בא) cd");
    }

    #[test]
    fn arabic_forms_and_lam_alef() {
        // بيت: be (bosh) + ye (o'rta) + te (oxirgi).
        let s: Vec<char> = "بيت".chars().collect();
        let f: Vec<u32> = shape_arabic(&s).iter().map(|x| x.0 as u32).collect();
        assert_eq!(f, [0xFE91, 0xFEF4, 0xFE96]);
        // دار: dal (alohida — chapga ulanmaydi), alif (alohida), re (alohida).
        let s: Vec<char> = "دار".chars().collect();
        let f: Vec<u32> = shape_arabic(&s).iter().map(|x| x.0 as u32).collect();
        assert_eq!(f, [0xFEA9, 0xFE8D, 0xFEAD]);
        // سلام: sin (bosh), lam-alif (oxirgi), mim (alohida).
        let s: Vec<char> = "سلام".chars().collect();
        let f: Vec<(u32, usize)> = shape_arabic(&s).iter().map(|x| (x.0 as u32, x.2)).collect();
        assert_eq!(f, [(0xFEB3, 0), (0xFEFC, 1), (0xFEE1, 3)]);
    }
}
