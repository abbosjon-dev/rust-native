//! # Layout: element daraxti → joylashgan qutilar
//!
//! - **Block**: bolalar ustma-ust, kengligi to'liq.
//! - **Flex**: qator/ustun, `gap`, `flex-grow/shrink/basis`, `wrap`,
//!   `align-items/self`, `justify-content`, avtomatik chekkalar.
//! - **Paragraf**: ketma-ket matn (va inline elementlar) so'zlar bo'yicha qatorlarga
//!   bo'linadi; `nowrap`, `ellipsis`, `text-align`, `line-through`.
//! - **absolute / fixed**: oqimdan tashqarida, keyingi bosqichda joylashadi.
//!
//! Koordinatalar ota qutining chegara-qutisiga (border-box) nisbatan saqlanadi:
//! shuning uchun qutini boshqa joyga ko'chirish uni qayta hisoblashni talab qilmaydi.

use std::rc::Rc;

use nur::backend::NodeId;

use crate::font::Fonts;
use crate::style::{Align, Display, Len, Position, Style, Track, TrackMax};

pub struct Run {
    pub text: String,
    pub style: Rc<Style>,
    /// Fonli inline element (`<mark>`, `code{background…}`): uning uslubi.
    pub boxed: Option<Rc<Style>>,
    /// Matnsiz bo'sh joy (inline elementning padding/margin'i), px.
    pub spacer: f32,
    /// Matn ichidagi atom (inline-block, rasm, tugma): paragraf bolasi indeksi.
    pub atom: Option<usize>,
    /// Atomning tashqi balandligi (layout'da to'ladi).
    pub atom_h: f32,
    /// Atomning `vertical-align`i.
    pub valign: u8,
    /// Atom ichidagi birinchi matn qatorining tayanch chizig'i (tashqi yuqoridan);
    /// yo'q bo'lsa (rasm) — pastki chet.
    pub atom_base: Option<f32>,
    /// Matnni o'rab turgan eng ichki inline element (`<a>`, `<span onclick>`):
    /// uning bo'laklari bosish maydoni bo'ladi.
    pub node: Option<NodeId>,
    /// `::first-line`: birinchi qatorda shu run o'rniga ishlatiladigan nusxa indeksi.
    pub first_line: Option<usize>,
    /// Bu run — `::first-line` nusxasi (asl run indeksi); atomlarga kirmaydi.
    pub alt_of: Option<usize>,
}

impl Run {
    pub fn new(text: String, style: Rc<Style>) -> Self {
        Self {
            text,
            style,
            boxed: None,
            spacer: 0.0,
            atom: None,
            atom_h: 0.0,
            valign: 0,
            atom_base: None,
            node: None,
            first_line: None,
            alt_of: None,
        }
    }

    /// Atom: kenglik va balandlik layout'da bolasidan olinadi; `style` — ota matni uslubi.
    pub fn atom(index: usize, style: Rc<Style>, valign: u8) -> Self {
        Self {
            atom: Some(index),
            valign,
            ..Self::new(String::new(), style)
        }
    }

    pub fn spacer(w: f32, style: Rc<Style>, boxed: Option<Rc<Style>>) -> Self {
        Self {
            boxed,
            spacer: w,
            ..Self::new(String::new(), style)
        }
    }
}

pub struct Frag {
    pub x: f32,
    pub text: String,
    pub run: usize,
    pub w: f32,
}

pub struct Line {
    pub y: f32,
    pub h: f32,
    pub baseline: f32,
    pub w: f32,
    pub frags: Vec<Frag>,
}

pub enum Control {
    /// Brauzer ko'rinishidagi checkbox/radio (`appearance: none` bo'lmasa).
    Check { radio: bool, checked: bool },
    /// Matn maydoni: qiymat (yoki bo'sh bo'lsa — placeholder).
    Text {
        value: String,
        placeholder: String,
        placeholder_color: crate::raster::Color,
        /// Fokusda bo'lsa — kursor o'rni (belgilar soni).
        caret: Option<usize>,
        /// Belgilangan oraliq (belgilar, `from < to`) va uning foni.
        selection: Option<(usize, usize, crate::raster::Color)>,
        /// `<textarea rows>`: ko'p qatorli maydon (0 — bir qatorli `input`).
        rows: u32,
        /// Kursor miltillashining "o'chiq" yarmi: kursor chizilmaydi.
        blink_off: bool,
    },
    /// `<select>`: tanlangan variant matni.
    Select(String),
    /// `<input type=range>`: to'lgan ulush (0..1), trek va tutqich uslublari.
    Range {
        fill: f32,
        track: std::rc::Rc<crate::style::Style>,
        thumb: std::rc::Rc<crate::style::Style>,
    },
    /// `<progress>` / `<meter>`: to'lgan ulush (`None` — noaniq jarayon) va to'ldirish rangi
    /// (`None` — `accent-color`).
    Meter {
        fill: Option<f32>,
        color: Option<crate::raster::Color>,
    },
    /// Checkbox, slider… — faqat CSS bilan chiziladi.
    Plain,
    /// `<img>`: ochilgan rasm (o'qib bo'lmasa — `None`, bo'sh joy).
    Img(Option<std::rc::Rc<crate::png::Image>>),
}

impl Control {
    /// Rasmning tabiiy o'lchami (CSS px).
    pub fn natural(&self) -> Option<(f32, f32)> {
        match self {
            Control::Img(Some(i)) => Some((i.w as f32, i.h as f32)),
            _ => None,
        }
    }
}

pub enum Kind {
    Block,
    Flex,
    Para { runs: Vec<Run>, lines: Vec<Line> },
    Control(Control),
}

pub struct LBox {
    pub node: Option<NodeId>,
    pub style: Rc<Style>,
    pub kind: Kind,
    pub children: Vec<LBox>,
    /// Ota chegara-qutisiga nisbatan (fixed uchun — oyna koordinatasi).
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Ichidagi kontentning pastki cheti (aylantirish uchun).
    pub content_bottom: f32,
    /// `height: auto` bo'lganda bo'ladigan `height` qiymati (box-sizing bo'yicha) —
    /// `interpolate-size` o'tishlari uchun.
    pub auto_h: f32,
    /// `<li>` markeri: `•`, `◦`, `▪` yoki raqam (`"3."`).
    pub marker: Option<String>,
    /// `li::marker` uslubi (rang, shrift o'lchami/qalinligi).
    pub marker_style: Option<Rc<Style>>,
    /// Ko'p ustunli konteyner: ustunli bo'laklar (kontent tepasidan y, balandlik) —
    /// `column-span: all` elementlari orasida (ajratuvchi chiziqlar shu bo'laklarda).
    pub col_bands: Vec<(f32, f32)>,
}

impl LBox {
    pub fn new(node: Option<NodeId>, style: Rc<Style>, kind: Kind) -> Self {
        Self {
            node,
            style,
            kind,
            children: Vec::new(),
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            content_bottom: 0.0,
            auto_h: 0.0,
            marker: None,
            marker_style: None,
            col_bands: Vec::new(),
        }
    }

    fn pad(&self, base: f32) -> [f32; 4] {
        self.style.padding.map(|p| p.or0(base))
    }

    /// Ichki chegaralar yig'indisi: (chap+o'ng, yuqori+past).
    pub fn insets(&self, base: f32) -> (f32, f32) {
        let p = self.pad(base);
        let b = self.style.border;
        (p[1] + p[3] + b[1] + b[3], p[0] + p[2] + b[0] + b[2])
    }

    /// Kontent qutisining chap-yuqori nuqtasi (chegara-qutiga nisbatan).
    fn content_origin(&self, base: f32) -> (f32, f32) {
        let p = self.pad(base);
        let b = self.style.border;
        (p[3] + b[3], p[0] + b[0])
    }

    fn margins(&self, base: f32) -> [f32; 4] {
        self.style.margin.map(|m| m.or0(base))
    }
}

pub struct Ctx<'a> {
    pub fonts: &'a Fonts,
    /// Joriy blok formatlash kontekstidagi floatlar (joriy qutining border-box
    /// koordinatalarida; bolaga o'tishda suriladi).
    pub floats: std::cell::RefCell<Vec<Float>>,
    /// Ota blok shu bolaga floatlarini uzatyapti (`layout` boshida o'qiladi).
    pub share: std::cell::Cell<bool>,
    /// `anchor-name` langarlari: nom → hujjat koordinatalaridagi chegara qutisi.
    pub anchors: std::cell::RefCell<std::collections::HashMap<Rc<str>, Rect>>,
}

impl<'a> Ctx<'a> {
    pub fn new(fonts: &'a Fonts) -> Self {
        Self {
            fonts,
            floats: Default::default(),
            share: Default::default(),
            anchors: Default::default(),
        }
    }

    fn shift_floats(&self, dx: f32, dy: f32) {
        for f in self.floats.borrow_mut().iter_mut() {
            f.x += dx;
            f.y += dy;
        }
    }
}

/// Float qutisining tashqi (margin) to'rtburchagi.
#[derive(Clone, Copy, Debug)]
pub struct Float {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub left: bool,
    /// `shape-outside: circle()/ellipse()` — matn ellips bo'ylab oqadi.
    pub round: bool,
}

/// `[y, y+h)` oralig'ida floatlardan qolgan joy: (chap chet, o'ng chet).
fn float_edges(floats: &[Float], y: f32, h: f32, l0: f32, r0: f32) -> (f32, f32) {
    let (mut l, mut r) = (l0, r0);
    for f in floats {
        if f.y < y + h - 0.01 && f.y + f.h > y + 0.01 {
            if f.round {
                // Ellips: qator oralig'iga eng yaqin nuqtadagi yarim kenglik.
                let (rx, ry) = (f.w / 2.0, f.h / 2.0);
                let cy = f.y + ry;
                let d = (cy.clamp(y, y + h) - cy) / ry.max(0.01);
                let e = rx * (1.0 - d * d).max(0.0).sqrt();
                if e > 0.01 {
                    if f.left {
                        l = l.max(f.x + rx + e);
                    } else {
                        r = r.min(f.x + rx - e);
                    }
                }
                continue;
            }
            if f.left {
                l = l.max(f.x + f.w);
            } else {
                r = r.min(f.x);
            }
        }
    }
    (l, r)
}

// ───────────────────────────── Matn ─────────────────────────────

fn measure(ctx: &Ctx, text: &str, s: &Style) -> f32 {
    ctx.fonts
        .measure(text, s.font_size, s.face(), s.letter_spacing)
}

/// Yumshoq defis (`&shy;`): uzilish joyi, qator oxirida `-` ko'rinadi.
const SHY: &str = "\u{ad}";
/// Nol enli uzilish joyi (`<wbr>`, U+200B, `word-break: break-all`).
const ZWSP: &str = "\u{200b}";

fn is_break_mark(t: &str) -> bool {
    t == SHY || t == ZWSP
}

/// Bo'shliqlarni yig'ib, so'z/bo'shliq bo'laklariga ajratadi: (matn, run, bo'shliqmi).
fn atoms(runs: &[Run]) -> Vec<(String, usize, bool)> {
    let mut out: Vec<(String, usize, bool)> = Vec::new();
    for (ri, run) in runs.iter().enumerate() {
        if run.alt_of.is_some() {
            continue;
        }
        if run.spacer > 0.0 || run.atom.is_some() {
            out.push((String::new(), ri, false));
            continue;
        }
        // white-space: 1 — pre-line, 2 — pre-wrap, 3 — pre.
        let ws = run.style.ws;
        let mut word = String::new();
        for c in run.text.chars() {
            if c == '\n' && ws >= 1 {
                if !word.is_empty() {
                    out.push((std::mem::take(&mut word), ri, false));
                }
                // Qattiq uzilish.
                out.push(("\n".to_owned(), ri, false));
            } else if c.is_whitespace() && c != '\u{a0}' {
                if !word.is_empty() {
                    out.push((std::mem::take(&mut word), ri, false));
                }
                if ws >= 2 {
                    // Bo'shliqlar saqlanadi (tab — `tab-size` ta).
                    let n = if c == '\t' {
                        usize::from(run.style.tab_size)
                    } else {
                        1
                    };
                    out.push((" ".repeat(n), ri, true));
                } else if !out.last().is_some_and(|a| a.2) {
                    out.push((" ".to_owned(), ri, true));
                }
            } else if c == '\u{ad}' || c == '\u{200b}' {
                // Uzilish belgisi: `hyphens: none` da yumshoq defis e'tiborsiz.
                if c == '\u{ad}' && run.style.hyphens == 0 {
                    continue;
                }
                if !word.is_empty() {
                    out.push((std::mem::take(&mut word), ri, false));
                }
                out.push((c.to_string(), ri, false));
            } else {
                if run.style.break_all && !word.is_empty() && !c.is_ascii_punctuation() {
                    out.push((std::mem::take(&mut word), ri, false));
                    out.push((ZWSP.to_owned(), ri, false));
                }
                word.push(c);
            }
        }
        if !word.is_empty() {
            out.push((word, ri, false));
        }
    }
    out
}

fn para_intrinsic(ctx: &Ctx, runs: &[Run], kids: &[LBox], min: bool) -> f32 {
    let atoms = atoms(runs);
    let nowrap = runs.iter().all(|r| r.style.nowrap);
    let width = |a: &(String, usize, bool)| match runs[a.1].atom.and_then(|i| kids.get(i)) {
        Some(k) => intrinsic(ctx, k, min) + outer_x(k),
        None if is_break_mark(&a.0) => 0.0,
        None => measure(ctx, &a.0, &runs[a.1].style) + runs[a.1].spacer,
    };
    if min && !nowrap {
        atoms.iter().filter(|a| !a.2).map(width).fold(0.0, f32::max)
    } else {
        let trimmed: Vec<_> = atoms
            .iter()
            .skip_while(|a| a.2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .skip_while(|a| a.2)
            .collect();
        // Qattiq uzilishlar: eng uzun qator.
        let (mut best, mut cur) = (0.0f32, 0.0);
        for a in trimmed {
            if a.0 == "\n" {
                best = best.max(cur);
                cur = 0.0;
            } else {
                cur += width(a);
            }
        }
        best.max(cur)
    }
}

fn line_metrics(ctx: &Ctx, s: &Style) -> (f32, f32) {
    let f = ctx.fonts.face(s.face());
    let asc = f.ascender * s.font_size;
    let desc = -f.descender * s.font_size;
    let lh = s.line_height.max(1.0);
    (lh, (lh - (asc + desc)) / 2.0 + asc)
}

/// Atomning tayanch chiziqqa nisbatan yuqori/pastki qismi (`h`, `b` — ota satr o'lchamlari).
fn atom_extent(run: &Run, h: f32, b: f32) -> (f32, f32) {
    let ah = run.atom_h;
    let below = h - b;
    if run.valign == 1 {
        // middle: markazi kichik harflar o'rtasida (~0.25em tayanchdan yuqorida).
        let mid = run.style.font_size * 0.25;
        (ah / 2.0 + mid, (ah / 2.0 - mid).max(below))
    } else if run.valign == 2 {
        // bottom: pastki cheti qator pastida.
        ((ah - below).max(b), below)
    } else if run.valign == 3 {
        // top: yuqori cheti qator tepasida.
        (b, (ah - b).max(below))
    } else if let Some(base) = run.atom_base {
        (base, (ah - base).max(below))
    } else {
        (ah, below)
    }
}

/// Qutining birinchi matn qatori tayanch chizig'i (chegara-qutining yuqorisidan).
fn box_baseline(ctx: &Ctx, b: &LBox) -> Option<f32> {
    match &b.kind {
        Kind::Para { lines, .. } => lines.first().map(|l| l.y + l.baseline),
        Kind::Control(
            Control::Img(_) | Control::Check { .. } | Control::Range { .. } | Control::Meter { .. },
        ) => None,
        Kind::Control(Control::Text { rows: 1.., .. }) => {
            let (_, top) = b.content_origin(b.w);
            let (_, base) = line_metrics(ctx, &b.style);
            Some(top + base)
        }
        Kind::Control(_) => {
            // Bir qatorli maydon: matn vertikal markazda.
            let s = &b.style;
            let (_, iv) = b.insets(b.w);
            let (_, top) = b.content_origin(b.w);
            let f = ctx.fonts.face(s.face());
            let (asc, desc) = (f.ascender * s.font_size, -f.descender * s.font_size);
            Some(top + (b.h - iv - (asc + desc)) / 2.0 + asc)
        }
        Kind::Block if b.style.ruby => flow(b)
            .last()
            .and_then(|c| box_baseline(ctx, c).map(|y| c.y + y)),
        Kind::Block | Kind::Flex => flow(b).find_map(|c| box_baseline(ctx, c).map(|y| c.y + y)),
    }
}

/// Paragraf qatorlari; `text-wrap: balance` — qatorlar soni o'zgarmaydigan eng
/// tor en topiladi (qatorlar teng uzunlikka yaqin).
#[allow(clippy::too_many_arguments)]
fn layout_para(
    ctx: &Ctx,
    runs: &[Run],
    max_w: f32,
    align: Align,
    rtl: bool,
    indent: f32,
    justify: bool,
    bands: &[Float],
) -> (Vec<Line>, f32) {
    let lay = |w: f32| layout_para_lines(ctx, runs, w, align, rtl, indent, justify, bands);
    let (lines, h) = lay(max_w);
    let balance = runs.iter().any(|r| r.style.wrap_balance);
    let n = lines.len();
    // `text-wrap: pretty`: oxirgi qatorda bitta so'z — biroz torroq en bilan
    // qayta teriladi (qatorlar soni o'zgarmasa).
    let lonely = |ls: &[Line]| {
        ls.last().is_some_and(|l| {
            l.frags
                .iter()
                .map(|f| f.text.split_whitespace().count())
                .sum::<usize>()
                == 1
        })
    };
    if !balance
        && n >= 2
        && bands.is_empty()
        && max_w > 0.0
        && runs.iter().any(|r| r.style.wrap_pretty)
        && lonely(&lines)
    {
        for k in 1..=8 {
            let w = max_w * (1.0 - 0.03 * k as f32);
            let (mut ls, h2) = lay(w);
            if ls.len() != n {
                break;
            }
            if !lonely(&ls) {
                let extra = match align {
                    Align::Center => (max_w - w) / 2.0,
                    Align::End => max_w - w,
                    _ => 0.0,
                };
                if extra > 0.0 {
                    for f in ls.iter_mut().flat_map(|l| l.frags.iter_mut()) {
                        f.x += extra;
                    }
                }
                return (ls, h2);
            }
        }
    }
    if !balance || !bands.is_empty() || !(2..=10).contains(&n) || max_w <= 0.0 {
        return (lines, h);
    }
    let (mut lo, mut hi) = (max_w / n as f32, max_w);
    while hi - lo > 1.0 {
        let mid = (lo + hi) / 2.0;
        if lay(mid).0.len() <= n {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let (mut lines, h) = lay(hi);
    if lines.len() != n {
        return lay(max_w);
    }
    // Tor en bo'yicha tekislangan — asl en bo'yicha qayta siljitamiz.
    let extra = match align {
        Align::Center => (max_w - hi) / 2.0,
        Align::End => max_w - hi,
        _ => 0.0,
    };
    if extra > 0.0 {
        for f in lines.iter_mut().flat_map(|l| l.frags.iter_mut()) {
            f.x += extra;
        }
    }
    (lines, h)
}

#[allow(clippy::too_many_arguments)]
fn layout_para_lines(
    ctx: &Ctx,
    runs: &[Run],
    max_w: f32,
    align: Align,
    rtl: bool,
    indent: f32,
    justify: bool,
    bands: &[Float],
) -> (Vec<Line>, f32) {
    let atoms = atoms(runs);
    // Floatlar yonida qator qisqaradi: (siljish, eni) — qator yuqorisi `y` da.
    let strut = runs.first().map_or(0.0, |r| line_metrics(ctx, &r.style).0);
    let width_at = |y: f32| -> (f32, f32) {
        if bands.is_empty() {
            return (0.0, max_w);
        }
        let (l, r) = float_edges(bands, y, strut, 0.0, max_w);
        (l, (r - l).max(0.0))
    };
    let line_top = |lines: &[Line]| -> f32 {
        if bands.is_empty() {
            0.0
        } else {
            lines.iter().map(|l| l.h).sum()
        }
    };
    let nowrap = runs.iter().all(|r| r.style.nowrap);
    let ellipsis = runs.iter().any(|r| r.style.ellipsis);
    let mut lines: Vec<Line> = Vec::new();
    let mut cur: Vec<(String, usize, f32)> = Vec::new();
    // `text-indent`: birinchi qator shuncha o'ngdan boshlanadi.
    let mut cur_w = indent;
    let flush = |cur: &mut Vec<(String, usize, f32)>, lines: &mut Vec<Line>| {
        let lead = if lines.is_empty() { indent } else { 0.0 };
        while cur.last().is_some_and(|a| a.0 == " " || a.0 == ZWSP) {
            cur.pop();
        }
        // Yumshoq defisda uzildi — `-` ko'rinadi.
        if let Some(last) = cur.last_mut()
            && last.0 == SHY
        {
            last.2 = measure(ctx, "-", &runs[last.1].style);
            last.0 = "-".to_owned();
        }
        cur.retain(|a| !is_break_mark(&a.0));
        // `box-decoration-break: clone`: bo'lingan inline quti qator chetlarida
        // ham padding oladi.
        let clone_pad = |ri: usize, start: bool| -> f32 {
            let ri = runs[ri].alt_of.unwrap_or(ri);
            let Some(bs) = runs[ri].boxed.as_ref().filter(|b| b.deco_clone) else {
                return 0.0;
            };
            let same = |r: &Run| r.boxed.as_ref().is_some_and(|o| Rc::ptr_eq(o, bs));
            let edge = if start {
                runs.iter().position(same)
            } else {
                runs.iter().rposition(same)
            };
            if edge == Some(ri) {
                0.0
            } else {
                bs.padding[if start { 3 } else { 1 }].or0(0.0)
            }
        };
        let head = cur.first().map_or(0.0, |a| clone_pad(a.1, true));
        let tail = cur.last().map_or(0.0, |a| clone_pad(a.1, false));
        let mut frags: Vec<Frag> = Vec::new();
        let mut x = lead + head;
        for (text, run, w) in cur.drain(..) {
            match frags.last_mut() {
                Some(f) if f.run == run => {
                    f.text.push_str(&text);
                    f.w += w;
                }
                _ => frags.push(Frag { x, text, run, w }),
            }
            x += w;
        }
        x += tail;
        // Har bo'lak: tayanch chiziqdan yuqori va pastki qismi.
        let (mut above, mut below) = (0.0f32, 0.0f32);
        for f in &frags {
            let run = &runs[f.run];
            let (h, b) = line_metrics(ctx, &run.style);
            let (up, down) = match run.atom {
                Some(_) => atom_extent(run, h, b),
                None => (b + run.style.shift, h - b - run.style.shift),
            };
            above = above.max(up);
            below = below.max(down);
        }
        let (lh, base) = (above + below, above);
        if frags.is_empty() {
            return;
        }
        lines.push(Line {
            y: 0.0,
            h: lh,
            baseline: base,
            w: x,
            frags,
        });
    };
    for (text, run, space) in atoms {
        // `::first-line`: birinchi qator hali to'lmagan — nusxa uslubi.
        let run = match runs[run].first_line {
            Some(alt) if lines.is_empty() => alt,
            _ => run,
        };
        let s = &runs[run].style;
        if text == "\n" && !space {
            // Qattiq uzilish: bo'sh qator ham strut balandligida qoladi.
            if cur.is_empty() {
                let (h, b) = line_metrics(ctx, s);
                lines.push(Line {
                    y: 0.0,
                    h,
                    baseline: b,
                    w: 0.0,
                    frags: Vec::new(),
                });
            } else {
                flush(&mut cur, &mut lines);
            }
            cur_w = 0.0;
            continue;
        }
        if space && cur.is_empty() && s.ws < 2 {
            continue;
        }
        let mut w = if is_break_mark(&text) {
            0.0
        } else {
            measure(ctx, &text, s) + runs[run].spacer
        };
        if space {
            w += s.word_spacing;
        }
        let line_w = width_at(line_top(&lines)).1;
        if !nowrap && !space && cur_w + w > line_w + 0.01 && !cur.is_empty() {
            // Faqat bo'sh joyda uziladi: oxirgi bo'shliqdan keyingi "yopishgan"
            // bo'laklar (`foo<b>bar</b>`, inline padding) yangi qatorga ko'chadi.
            let carry = match cur.iter().rposition(|a| a.0 == " " || is_break_mark(&a.0)) {
                Some(k)
                    if cur
                        .last()
                        .is_some_and(|a| a.0 != " " && !is_break_mark(&a.0)) =>
                {
                    cur.split_off(k + 1)
                }
                _ => Vec::new(),
            };
            flush(&mut cur, &mut lines);
            // Birinchi qatordan ko'chgan bo'laklar asl uslubiga qaytadi.
            let carry: Vec<(String, usize, f32)> = carry
                .into_iter()
                .map(|(t, r, w)| match runs[r].alt_of {
                    Some(o) => {
                        let w = if runs[o].spacer > 0.0 {
                            runs[o].spacer
                        } else {
                            measure(ctx, &t, &runs[o].style)
                                + if t == " " {
                                    runs[o].style.word_spacing
                                } else {
                                    0.0
                                }
                        };
                        (t, o, w)
                    }
                    None => (t, r, w),
                })
                .collect();
            cur_w = carry.iter().map(|a| a.2).sum();
            cur = carry;
        }
        let (run, s) = match runs[run].alt_of {
            Some(o) if !lines.is_empty() => {
                let s = &runs[o].style;
                w = if runs[o].spacer > 0.0 {
                    runs[o].spacer
                } else if is_break_mark(&text) {
                    0.0
                } else {
                    measure(ctx, &text, s) + if space { s.word_spacing } else { 0.0 }
                };
                (o, s)
            }
            _ => (run, s),
        };
        if !nowrap && !space && w > max_w + 0.01 && max_w > 0.0 {
            // Juda uzun so'z — harflar bo'yicha bo'lamiz (overflow-wrap: anywhere).
            let mut piece = String::new();
            let mut pw = 0.0;
            for c in text.chars() {
                let cw = measure(ctx, c.encode_utf8(&mut [0; 4]), s);
                if pw + cw > max_w && !piece.is_empty() {
                    cur.push((std::mem::take(&mut piece), run, pw));
                    flush(&mut cur, &mut lines);
                    pw = 0.0;
                }
                piece.push(c);
                pw += cw;
            }
            cur.push((piece, run, pw));
            cur_w = pw;
            continue;
        }
        cur.push((text, run, w));
        cur_w += w;
    }
    flush(&mut cur, &mut lines);

    if ellipsis
        && let Some(line) = lines.first_mut()
        && line.w > max_w + 0.5
    {
        truncate(ctx, runs, line, max_w, false);
    }
    let clamp = runs
        .iter()
        .map(|r| usize::from(r.style.line_clamp))
        .max()
        .unwrap_or(0);
    if clamp > 0 && lines.len() > clamp {
        lines.truncate(clamp);
        if let Some(line) = lines.last_mut() {
            truncate(ctx, runs, line, max_w, true);
        }
    }
    let mut y = 0.0;
    for line in &mut lines {
        line.y = y;
        y += line.h;
    }
    // Ikki chetga tekislash: oxirgi qatordan tashqari, bo'shliqlar kengayadi.
    let hard = runs.iter().any(|r| r.style.ws >= 1);
    if justify && !hard && !nowrap {
        let n = lines.len();
        for line in lines.iter_mut().take(n.saturating_sub(1)) {
            let lw = width_at(line.y).1;
            justify_line(ctx, runs, line, lw);
        }
    }
    // `text-align-last`: oxirgi qator tekislanishi.
    let last_align = runs.first().map_or(0, |r| r.style.align_last);
    let n_lines = lines.len();
    if last_align == 6
        && !nowrap
        && let Some(line) = lines.last_mut()
    {
        let lw = width_at(line.y).1;
        justify_line(ctx, runs, line, lw);
    }
    for (li, line) in lines.iter_mut().enumerate() {
        let align = match last_align {
            1..=5 if li + 1 == n_lines => match (last_align, rtl) {
                (5, _) => Align::Center,
                (3, _) | (1, false) | (2, true) => Align::Start,
                _ => Align::End,
            },
            _ => align,
        };
        let (off, lw) = width_at(line.y);
        // O'ngdan chapga paragraf: qatordagi bo'laklar o'ngdan chapga tiziladi.
        if rtl {
            for f in &mut line.frags {
                f.x = line.w - f.x - f.w;
            }
        }
        let shift = match align {
            Align::Center => (lw - line.w) / 2.0,
            Align::End => lw - line.w,
            _ => 0.0,
        }
        .max(0.0)
            + off;
        if shift > 0.0 {
            for f in &mut line.frags {
                f.x += shift;
            }
        }
    }
    (lines, y)
}

/// Qatordagi bo'laklarni so'zlarga bo'lib, bo'sh joyni so'z oralariga taqsimlaydi.
fn justify_line(ctx: &Ctx, runs: &[Run], line: &mut Line, max_w: f32) {
    let extra = max_w - line.w;
    if extra <= 0.5 {
        return;
    }
    let mut pieces: Vec<Frag> = Vec::new();
    for f in line.frags.drain(..) {
        if f.text.is_empty() || !f.text.contains(' ') {
            pieces.push(f);
            continue;
        }
        let s = &runs[f.run].style;
        let mut x = f.x;
        for word in f.text.split_inclusive(' ') {
            let w = measure(ctx, word, s)
                + if word.ends_with(' ') {
                    s.word_spacing
                } else {
                    0.0
                };
            pieces.push(Frag {
                x,
                text: word.to_owned(),
                run: f.run,
                w,
            });
            x += w;
        }
    }
    let gaps = pieces
        .iter()
        .take(pieces.len().saturating_sub(1))
        .filter(|p| p.text.ends_with(' '))
        .count();
    if gaps == 0 {
        line.frags = pieces;
        return;
    }
    let per = extra / gaps as f32;
    let mut add = 0.0;
    for p in &mut pieces {
        p.x += add;
        if p.text.ends_with(' ') {
            add += per;
        }
    }
    line.w = max_w;
    line.frags = pieces;
}

/// Qatorni `…` bilan kesadi; `force` — sig'sa ham (davomi bor) `…` qo'yiladi.
fn truncate(ctx: &Ctx, runs: &[Run], line: &mut Line, max_w: f32, force: bool) {
    let n = line.frags.len();
    let mut x = 0.0;
    let mut kept: Vec<Frag> = Vec::new();
    for (i, f) in line.frags.drain(..).enumerate() {
        let s = &runs[f.run].style;
        let dots = measure(ctx, "…", s);
        if x + f.w + dots <= max_w && !(force && i + 1 == n) {
            x += f.w;
            kept.push(f);
            continue;
        }
        let mut text = String::new();
        let mut w = 0.0;
        for c in f.text.chars() {
            let cw = measure(ctx, c.encode_utf8(&mut [0; 4]), s);
            if x + w + cw + dots > max_w {
                break;
            }
            text.push(c);
            w += cw;
        }
        let text = text.trim_end().to_owned() + "…";
        let w = measure(ctx, &text, s);
        kept.push(Frag {
            x: f.x,
            text,
            run: f.run,
            w,
        });
        x += w;
        break;
    }
    line.frags = kept;
    line.w = x;
}

// ───────────────────────────── O'lchamlar ─────────────────────────────

/// Ichki (intrinsic) kenglik: `min` — eng tor (min-content), aks holda max-content.
pub fn intrinsic(ctx: &Ctx, b: &LBox, min: bool) -> f32 {
    let s = &b.style;
    let (ih, _) = b.insets(0.0);
    if let Some(w) = s.width.resolve_opt(None) {
        return if s.box_sizing_border { w } else { w + ih };
    }
    let content = match &b.kind {
        Kind::Para { runs, .. } => para_intrinsic(ctx, runs, &b.children, min),
        Kind::Control(Control::Text {
            value, placeholder, ..
        }) => {
            let t = if value.is_empty() { placeholder } else { value };
            if s.field_content {
                // `field-sizing: content`: eng uzun qator + kursor joyi.
                t.split('\n')
                    .map(|l| measure(ctx, l, s))
                    .fold(0.0, f32::max)
                    + 2.0
            } else if min {
                0.0
            } else {
                measure(ctx, t, s).max(150.0)
            }
        }
        Kind::Control(Control::Select(label)) => measure(ctx, label, s) + 24.0,
        // Brauzerdagi standart kenglik.
        Kind::Control(Control::Range { .. }) => 129.0,
        Kind::Control(Control::Plain | Control::Check { .. } | Control::Meter { .. }) => 0.0,
        Kind::Control(c @ Control::Img(_)) => match (c.natural(), s.height.resolve_opt(None)) {
            // Balandlik berilgan — kenglik nisbatdan.
            (Some((w, h)), Some(sh)) if h > 0.0 => {
                let (_, iv) = b.insets(0.0);
                let ch = if s.box_sizing_border { sh - iv } else { sh };
                ch.max(0.0) * w / h
            }
            (Some((w, _)), _) => w,
            (None, _) => 0.0,
        },
        Kind::Block if s.table == 1 => {
            let (mins, maxs) = table_columns(ctx, b);
            let n = mins.len();
            let cols: f32 = if min {
                mins.iter().sum()
            } else {
                maxs.iter().sum()
            };
            cols + s.border_spacing * (n + 1) as f32
        }
        Kind::Block if !min => {
            // Ketma-ket inline-block'lar bir qatorda — eni yig'iladi.
            let (mut best, mut run) = (0.0_f32, 0.0);
            for c in flow(b) {
                let w = intrinsic(ctx, c, min) + outer_x(c);
                if c.style.inline_block || c.style.float != 0 {
                    run += w;
                } else {
                    run = 0.0;
                    best = best.max(w);
                }
                best = best.max(run);
            }
            best
        }
        Kind::Block => flow(b)
            .map(|c| intrinsic(ctx, c, min) + outer_x(c))
            .fold(0.0, f32::max),
        Kind::Flex if s.row && !(min && s.wrap) => {
            let items: Vec<f32> = flow(b)
                .map(|c| {
                    let base = if min
                        && c.style.min_w.resolve_opt(None) == Some(0.0)
                        && c.style.shrink > 0.0
                    {
                        0.0
                    } else {
                        intrinsic(ctx, c, min)
                    };
                    base + outer_x(c)
                })
                .collect();
            let gaps = s.col_gap * items.len().saturating_sub(1) as f32;
            items.iter().sum::<f32>() + gaps
        }
        Kind::Flex if s.grid && !s.grid_cols.is_empty() => {
            // Har trek: qat'iy eni yoki eng keng element.
            let widest = flow(b)
                .map(|c| intrinsic(ctx, c, min) + outer_x(c))
                .fold(0.0, f32::max);
            let tracks: &[Track] = if s.grid_fill != 0 {
                &s.grid_cols[..1]
            } else {
                &s.grid_cols
            };
            let sum: f32 = tracks
                .iter()
                .map(|t| match (t.min, t.max) {
                    (_, TrackMax::Len(l)) => l.or0(0.0),
                    (Some(l), _) if min => l.or0(0.0),
                    _ => widest,
                })
                .sum();
            sum + s.col_gap * tracks.len().saturating_sub(1) as f32
        }
        Kind::Flex => flow(b)
            .map(|c| intrinsic(ctx, c, min) + outer_x(c))
            .fold(0.0, f32::max),
    };
    let mut w = content + ih;
    if let Some(mx) = s.max_w.resolve_opt(None) {
        w = w.min(mx);
    }
    if let Some(mn) = s.min_w.resolve_opt(None) {
        w = w.max(mn);
    }
    w
}

fn outer_x(b: &LBox) -> f32 {
    let m = b.margins(0.0);
    m[1] + m[3]
}

/// Oqimdagi (absolute/fixed bo'lmagan) bolalar.
fn flow(b: &LBox) -> impl Iterator<Item = &LBox> {
    b.children.iter().filter(|c| !c.style.out_of_flow())
}

fn clamp(v: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    let v = max.map_or(v, |m| v.min(m));
    min.map_or(v, |m| v.max(m))
}

// ───────────────────────────── Joylash ─────────────────────────────

/// Qutini joylashtiradi. `avail_w` — mavjud kenglik (foizlar asosi),
/// `fixed_w/fixed_h` — ota belgilagan o'lcham (flex), `cb_h` — aniq bo'lsa ota balandligi.
pub fn layout(
    ctx: &Ctx,
    b: &mut LBox,
    avail_w: f32,
    fixed_w: Option<f32>,
    fixed_h: Option<f32>,
    cb_h: Option<f32>,
) {
    // Ota blok floatlarini uzatdimi (faqat shu chaqiruv uchun).
    let shared = ctx.share.replace(false);
    let s = b.style.clone();
    let (ih, iv) = b.insets(avail_w);
    let border_box = |v: f32, inset: f32| if s.box_sizing_border { v } else { v + inset };
    let min_w = s
        .min_w
        .resolve_opt(Some(avail_w))
        .map(|v| border_box(v, ih));
    let max_w = s
        .max_w
        .resolve_opt(Some(avail_w))
        .map(|v| border_box(v, ih));
    // Rasm: kenglik berilmasa — tabiiy (yoki balandlikdan nisbat bilan), sig'guncha.
    let natural_w = match &b.kind {
        Kind::Control(c @ Control::Img(_)) => c.natural().map(|(nw, nh)| {
            let by_h = s.height.resolve_opt(cb_h).map(|v| {
                let ch = if s.box_sizing_border { v - iv } else { v };
                ch.max(0.0) * nw / nh.max(1.0)
            });
            (by_h.unwrap_or(nw) + ih).min(avail_w)
        }),
        _ => None,
    };
    let w = match fixed_w {
        Some(w) => w,
        None => {
            let w = s.width.resolve_opt(Some(avail_w)).map_or_else(
                || {
                    natural_w.unwrap_or_else(|| {
                        if s.width_fit == 2 {
                            intrinsic(ctx, b, false)
                        } else if s.width_fit == 3 {
                            intrinsic(ctx, b, true)
                        } else if s.inline_block || s.table == 1 || s.float != 0 || s.width_fit == 1
                        {
                            // Shrink-to-fit: max-content, lekin joydan oshmaydi.
                            intrinsic(ctx, b, false).min(avail_w)
                        } else {
                            avail_w
                        }
                    })
                },
                |v| border_box(v, ih),
            );
            clamp(w, min_w, max_w)
        }
    }
    .max(ih);
    b.w = w;
    let content_w = (w - ih).max(0.0);

    let explicit_h = fixed_h
        .or_else(|| s.height.resolve_opt(cb_h).map(|v| border_box(v, iv)))
        .or_else(|| {
            // `aspect-ratio`: balandlik kenglikdan (box-sizing qutisi bo'yicha).
            s.aspect.map(|r| {
                if s.box_sizing_border {
                    w / r
                } else {
                    (w - ih) / r + iv
                }
            })
        });
    let min_h = s.min_h.resolve_opt(cb_h).map(|v| border_box(v, iv));
    let max_h = s.max_h.resolve_opt(cb_h).map(|v| border_box(v, iv));
    let content_h_def = explicit_h.map(|h| clamp(h, min_h, max_h) - iv);
    let (ox, oy) = b.content_origin(avail_w);

    let natural = match &mut b.kind {
        Kind::Para { runs, lines } => {
            // Atomlar (inline-block, rasm): avval o'zi joylanadi — eni va bo'yi kerak.
            for r in runs.iter_mut() {
                if let Some(c) = r.atom.and_then(|i| b.children.get_mut(i)) {
                    layout(ctx, c, content_w, None, None, None);
                    let m = c.margins(content_w);
                    r.spacer = c.w + m[1] + m[3];
                    r.atom_h = c.h + m[0] + m[2];
                    r.atom_base = box_baseline(ctx, c).map(|y| y + m[0]);
                }
            }
            let bands: Vec<Float> = if shared {
                ctx.floats
                    .borrow()
                    .iter()
                    .map(|f| Float {
                        x: f.x - ox,
                        y: f.y - oy,
                        ..*f
                    })
                    .collect()
            } else {
                Vec::new()
            };
            let (l, h) = layout_para(
                ctx,
                runs,
                content_w,
                s.text_align_x(),
                s.rtl,
                s.indent.or0(content_w),
                s.text_justify,
                &bands,
            );
            *lines = l;
            let mut h = h;
            // `text-box-trim`: birinchi qator tepasi bosh harf balandligiga,
            // oxirgisi pasti tayanch chiziqqa qisqaradi.
            if s.text_trim & 1 != 0
                && let Some(first) = lines.first()
            {
                let fs = first
                    .frags
                    .first()
                    .map_or(s.font_size, |f| runs[f.run].style.font_size);
                let t = (first.baseline - fs * 0.7).max(0.0);
                for line in lines.iter_mut() {
                    line.y -= t;
                }
                h -= t;
            }
            if s.text_trim & 2 != 0
                && let Some(last) = lines.last()
            {
                h -= (last.h - last.baseline).max(0.0);
            }
            let h = h.max(0.0);
            // `hanging-punctuation: first`: ochuvchi qo'shtirnoq/qavs chetdan chiqadi.
            if s.hang_first
                && let Some(first) = lines.first_mut()
                && let Some(f0) = first.frags.first()
                && let Some(ch) = f0.text.chars().next()
                && "\"'«“‘„([{".contains(ch)
            {
                let st = &runs[f0.run].style;
                let w = measure(ctx, &ch.to_string(), st) + st.letter_spacing;
                for f in &mut first.frags {
                    f.x -= w;
                }
            }
            for line in lines.iter_mut() {
                line.y += oy;
                for f in &mut line.frags {
                    f.x += ox;
                    let run = &runs[f.run];
                    if let Some(c) = run.atom.and_then(|i| b.children.get_mut(i)) {
                        let (lh, lb) = line_metrics(ctx, &run.style);
                        let (up, _) = atom_extent(run, lh, lb);
                        let m = c.margins(content_w);
                        c.x = f.x + m[3];
                        c.y = line.y + line.baseline - up + m[0];
                    }
                }
            }
            h
        }
        // Rasm balandligi — kenglikdan nisbat bilan.
        Kind::Control(c @ Control::Img(_)) => c
            .natural()
            .map_or(0.0, |(nw, nh)| content_w * nh / nw.max(1.0)),
        Kind::Control(Control::Text {
            rows,
            value,
            placeholder,
            ..
        }) if *rows > 0 => {
            if s.field_content {
                let t = if value.is_empty() { placeholder } else { value };
                t.split('\n').count().max(1) as f32 * s.line_height
            } else {
                *rows as f32 * s.line_height
            }
        }
        Kind::Control(_) => s.line_height,
        Kind::Block if s.table == 1 => layout_table(ctx, b, content_w, ox, oy),
        Kind::Block if s.columns.0 > 1 || s.columns.1.is_some() => {
            layout_columns(ctx, b, content_w, content_h_def, (ox, oy))
        }
        Kind::Block => layout_block(ctx, b, content_w, content_h_def, (ox, oy), shared),
        Kind::Flex => {
            let main_min = min_h.map(|h| h - iv);
            let main_max = max_h.map(|h| h - iv);
            layout_flex(ctx, b, content_w, content_h_def, main_min, main_max, ox, oy)
        }
    };
    b.content_bottom = oy + natural;
    b.auto_h = if s.box_sizing_border {
        natural + iv
    } else {
        natural
    };
    let h = explicit_h.unwrap_or(natural + iv);
    b.h = clamp(h, min_h, max_h).max(iv);
    // `border-radius: 50%` — endi o'lcham ma'lum.
    if s.radius_pct.iter().any(|p| *p != 0.0) {
        let side = b.w.min(b.h);
        let st = Rc::make_mut(&mut b.style);
        for i in 0..4 {
            st.radius[i] = s.radius_px[i] + s.radius_pct[i] * side;
        }
    }
}

/// Ustunlar soni va eni: `column-count` / `column-width` dan (CSS algoritmi).
pub fn column_geometry(s: &Style, content_w: f32) -> (usize, f32, f32) {
    let gap = if s.col_gap_normal {
        s.font_size
    } else {
        s.col_gap
    };
    let n = match s.columns {
        (n, None) => usize::from(n.max(1)),
        (n, Some(cw)) => {
            let fit = (((content_w + gap) / (cw.max(1.0) + gap)).floor() as usize).max(1);
            if n > 0 { fit.min(usize::from(n)) } else { fit }
        }
    };
    let w = ((content_w - gap * (n as f32 - 1.0)) / n as f32).max(0.0);
    (n, w, gap)
}

/// Ustunlarga taqsimlash holati.
struct ColFill {
    hc: f32,
    /// Kontent yuqorisi (ustunlar shu yerdan boshlanadi).
    origin: f32,
    col: usize,
    start: f32,
    used: f32,
    step: f32,
    /// `break-before/after: column` — keyingi bo'lak yangi ustundan.
    force: bool,
}

impl ColFill {
    /// `[top, top+h)` bo'lagini joylaydi: sig'masa — keyingi ustun. (dx, dy) qaytaradi.
    fn place(&mut self, top: f32, h: f32) -> (f32, f32) {
        let forced = std::mem::take(&mut self.force);
        if (forced || top + h - self.start > self.hc + 0.01) && top > self.start + 0.01 {
            self.col += 1;
            self.start = top;
        }
        self.used = self.used.max(top + h - self.start);
        (self.col as f32 * self.step, self.origin - self.start)
    }
}

/// Bo'linadigan quti (oddiy blok, kesilmaydigan): uning bolalari/qatorlari
/// ustunlar orasida taqsimlanishi mumkin.
fn splittable(b: &LBox) -> bool {
    !b.style.overflow_clip
        && b.style.float == 0
        && !b.style.inline_block
        && b.style.table == 0
        && !b.style.break_avoid
        && match b.kind {
            Kind::Para { .. } => true,
            // Bolasiz blok bo'linmaydi — butunligicha joylanadi.
            Kind::Block => b.children.iter().any(|c| !c.style.out_of_flow()),
            _ => false,
        }
}

/// `b` (yuqorisi `top` da) ni ustunlarga joylaydi; `apply` — koordinatalarni suradi.
fn fill_columns(b: &mut LBox, top: f32, st: &mut ColFill, apply: bool, outer: bool) {
    if !outer && (!splittable(b) || top + b.h - st.start <= st.hc + 0.01) {
        let (dx, dy) = st.place(top, b.h);
        if apply {
            b.x += dx;
            b.y += dy;
        }
        return;
    }
    if let Kind::Para { lines, runs } = &mut b.kind {
        for line in lines.iter_mut() {
            let (dx, dy) = st.place(top + line.y, line.h);
            if apply {
                line.y += dy;
                for f in &mut line.frags {
                    f.x += dx;
                    if let Some(c) = runs[f.run].atom.and_then(|i| b.children.get_mut(i)) {
                        c.x += dx;
                        c.y += dy;
                    }
                }
            }
        }
        return;
    }
    for c in b.children.iter_mut() {
        if c.style.out_of_flow() {
            continue;
        }
        let t = top + c.y;
        if c.style.break_before {
            st.force = true;
        }
        fill_columns(c, t, st, apply, false);
        if c.style.break_after {
            st.force = true;
        }
    }
}

/// Ko'p ustunli blok: kontent bitta ustun enida joylanadi, so'ng ustunlarga
/// teng balandlikda (eng kichik sig'adigan balandlik) bo'linadi.
fn layout_columns(
    ctx: &Ctx,
    b: &mut LBox,
    content_w: f32,
    content_h: Option<f32>,
    (ox, oy): (f32, f32),
) -> f32 {
    b.col_bands.clear();
    let spans = |c: &LBox| c.style.column_span && !c.style.out_of_flow();
    if !b.children.iter().any(spans) {
        return layout_columns_seg(ctx, b, content_w, content_h, (ox, oy));
    }
    // `column-span: all`: ustunli bo'laklar va to'liq enli elementlar navbatma-navbat.
    let kids = std::mem::take(&mut b.children);
    let mut out = Vec::with_capacity(kids.len());
    let mut seg = Vec::new();
    let mut y = oy;
    let mut bands = Vec::new();
    let flush = |b: &mut LBox,
                 seg: &mut Vec<LBox>,
                 y: &mut f32,
                 out: &mut Vec<LBox>,
                 bands: &mut Vec<(f32, f32)>| {
        if seg.is_empty() {
            return;
        }
        b.children = std::mem::take(seg);
        let h = layout_columns_seg(ctx, b, content_w, None, (ox, *y));
        bands.push((*y - oy, h));
        *y += h;
        out.append(&mut b.children);
    };
    for c in kids {
        if spans(&c) {
            flush(b, &mut seg, &mut y, &mut out, &mut bands);
            b.children = vec![c];
            y += layout_block(ctx, b, content_w, None, (ox, y), false);
            out.append(&mut b.children);
        } else {
            seg.push(c);
        }
    }
    flush(b, &mut seg, &mut y, &mut out, &mut bands);
    b.children = out;
    b.col_bands = bands;
    y - oy
}

fn layout_columns_seg(
    ctx: &Ctx,
    b: &mut LBox,
    content_w: f32,
    content_h: Option<f32>,
    (ox, oy): (f32, f32),
) -> f32 {
    let (n, cw, gap) = column_geometry(&b.style, content_w);
    let total = layout_block(ctx, b, cw, content_h, (ox, oy), false);
    if n <= 1 {
        return total;
    }
    let fits = |b: &mut LBox, hc: f32| {
        let mut st = ColFill {
            hc,
            origin: oy,
            col: 0,
            start: oy,
            used: 0.0,
            step: cw + gap,
            force: false,
        };
        fill_columns(b, oy, &mut st, false, true);
        st.col < n
    };
    // Muvozanat: eng past balandlik (ikkilik qidiruv).
    let (mut lo, mut hi) = (total / n as f32, total.max(1.0));
    if fits(b, lo) {
        hi = lo;
    }
    for _ in 0..24 {
        if hi - lo < 0.5 {
            break;
        }
        let mid = (lo + hi) / 2.0;
        if fits(b, mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let hc = content_h.map_or(hi, |h| h.max(hi));
    let mut st = ColFill {
        hc,
        origin: oy,
        col: 0,
        start: oy,
        used: 0.0,
        step: cw + gap,
        force: false,
    };
    fill_columns(b, oy, &mut st, true, true);
    st.used.max(0.0)
}

fn layout_block(
    ctx: &Ctx,
    b: &mut LBox,
    content_w: f32,
    content_h: Option<f32>,
    (ox, oy): (f32, f32),
    shared: bool,
) -> f32 {
    // Yangi blok formatlash konteksti: floatlar ichkarida qoladi, balandlikka kiradi.
    let own = !shared || b.style.overflow_clip || b.style.flow_root || b.style.float != 0;
    let saved = own.then(|| ctx.floats.take());
    let y = layout_block_flow(ctx, b, content_w, content_h, ox, oy);
    if let Some(saved) = saved {
        let bottom = ctx
            .floats
            .borrow()
            .iter()
            .map(|f| f.y + f.h - oy)
            .fold(y, f32::max);
        *ctx.floats.borrow_mut() = saved;
        return bottom;
    }
    y
}

fn layout_block_flow(
    ctx: &Ctx,
    b: &mut LBox,
    content_w: f32,
    content_h: Option<f32>,
    ox: f32,
    oy: f32,
) -> f32 {
    let align = b.style.text_align_x();
    let rtl = b.style.rtl;
    let mut y = 0.0;
    // Inline-block'lar qatori: (bolalar indekslari, eng baland).
    let mut line: Vec<usize> = Vec::new();
    let mut line_w = 0.0;
    let mut line_h: f32 = 0.0;
    let flush = |kids: &mut [LBox],
                 line: &mut Vec<usize>,
                 line_w: &mut f32,
                 line_h: &mut f32,
                 y: &mut f32| {
        if line.is_empty() {
            return;
        }
        let free = (content_w - *line_w).max(0.0);
        let mut x = match align {
            Align::Center => free / 2.0,
            Align::End => free,
            _ => 0.0,
        };
        // RTL: qator o'ngdan chapga teriladi (tekislash allaqachon fizik).
        let order: Vec<usize> = if rtl {
            line.iter().rev().copied().collect()
        } else {
            line.clone()
        };
        for i in order {
            let c = &mut kids[i];
            let m = c.margins(content_w);
            let outer = c.w + m[1] + m[3];
            c.x = ox + x + m[3];
            c.y = oy + *y + m[0];
            x += outer;
        }
        *y += *line_h;
        line.clear();
        *line_w = 0.0;
        *line_h = 0.0;
    };
    for i in 0..b.children.len() {
        if b.children[i].style.out_of_flow() {
            continue;
        }
        let c = &mut b.children[i];
        let m = c.margins(content_w);
        let avail = (content_w - m[1] - m[3]).max(0.0);
        // `clear`: chap/o'ng floatlar ostidan boshlanadi.
        if c.style.clear != 0 {
            let clear = c.style.clear;
            let fb = ctx
                .floats
                .borrow()
                .iter()
                .filter(|f| clear & if f.left { 1 } else { 2 } != 0)
                .map(|f| f.y + f.h)
                .fold(f32::MIN, f32::max);
            if fb > f32::MIN {
                flush(&mut b.children, &mut line, &mut line_w, &mut line_h, &mut y);
                y = y.max(fb - oy - m[0]);
            }
        }
        let c = &mut b.children[i];
        if c.style.float != 0 {
            flush(&mut b.children, &mut line, &mut line_w, &mut line_h, &mut y);
            let c = &mut b.children[i];
            layout(ctx, c, avail, None, None, content_h);
            let (ow, oh) = (c.w + m[1] + m[3], c.h + m[0] + m[2]);
            let left = c.style.float == 1;
            let mut fy = oy + y;
            let floats = ctx.floats.borrow().clone();
            // Avvalgi floatdan yuqoriga chiqmaydi.
            if let Some(last) = floats.last() {
                fy = fy.max(last.y);
            }
            let (l, r) = loop {
                let (l, r) = float_edges(&floats, fy, oh.max(0.01), ox, ox + content_w);
                if r - l >= ow - 0.01 || (l <= ox && r >= ox + content_w) {
                    break (l, r);
                }
                // Joy yo'q — eng yaqin float tugaydigan joyga tushamiz.
                let next = floats
                    .iter()
                    .map(|f| f.y + f.h)
                    .filter(|b| *b > fy + 0.01)
                    .fold(f32::MAX, f32::min);
                if next == f32::MAX {
                    break (ox, ox + content_w);
                }
                fy = next;
            };
            let fx = if left { l } else { r - ow };
            c.x = fx + m[3];
            c.y = fy + m[0];
            ctx.floats.borrow_mut().push(Float {
                x: fx,
                y: fy,
                w: ow,
                h: oh,
                left,
                round: c.style.shape_round,
            });
            continue;
        }
        // Oddiy blok bola: floatlar uning koordinatalariga o'tadi (qatorlari qisqaradi).
        let (cx, cy) = (ox + m[3], oy + y + m[0]);
        let share = !ctx.floats.borrow().is_empty() && !c.style.inline_block;
        if share {
            ctx.shift_floats(-cx, -cy);
            ctx.share.set(true);
        }
        layout(ctx, c, avail, None, None, content_h);
        if share {
            ctx.share.set(false);
            ctx.shift_floats(cx, cy);
        }
        if c.style.inline_block {
            let outer = c.w + m[1] + m[3];
            let tall = c.h + m[0] + m[2];
            if !line.is_empty() && line_w + outer > content_w + 0.01 {
                flush(&mut b.children, &mut line, &mut line_w, &mut line_h, &mut y);
            }
            line.push(i);
            line_w += outer;
            line_h = line_h.max(tall);
            continue;
        }
        flush(&mut b.children, &mut line, &mut line_w, &mut line_h, &mut y);
        let c = &mut b.children[i];
        let auto_l = c.style.margin[3].is_auto();
        let auto_r = c.style.margin[1].is_auto();
        let free = avail - c.w;
        let shift = match (auto_l, auto_r) {
            (true, true) => free / 2.0,
            (true, false) => free,
            (false, false) if rtl => free,
            _ => 0.0,
        };
        y += m[0];
        c.x = ox + m[3] + shift.max(0.0);
        c.y = oy + y;
        y += c.h + m[2];
    }
    flush(&mut b.children, &mut line, &mut line_w, &mut line_h, &mut y);
    y
}

#[allow(clippy::too_many_arguments)]
fn layout_flex(
    ctx: &Ctx,
    b: &mut LBox,
    content_w: f32,
    content_h: Option<f32>,
    main_min: Option<f32>,
    main_max: Option<f32>,
    ox: f32,
    oy: f32,
) -> f32 {
    let s = b.style.clone();
    if s.grid && (!s.grid_cols.is_empty() || !s.grid_areas.is_empty() || s.grid_col_flow) {
        return layout_grid(ctx, b, &s, content_w, content_h, ox, oy);
    }
    if s.row {
        flex_row(
            ctx,
            b,
            &s,
            content_w,
            content_h,
            (main_min, main_max),
            ox,
            oy,
        )
    } else {
        flex_column(ctx, b, &s, content_w, content_h, main_min, main_max, ox, oy)
    }
}

// ───────────────────────────── Grid ─────────────────────────────

/// Ustunlar soni (`auto-fill`/`auto-fit` — sig'ganicha) va treklar ro'yxati.
fn grid_tracks(s: &Style, w: f32, items: usize) -> Vec<Track> {
    if s.grid_fill == 0 {
        let mut cols = s.grid_cols.to_vec();
        // Hududlar ustunlari ko'proq bo'lsa — qolgani `auto`.
        let area_cols = s.grid_areas.iter().map(Vec::len).max().unwrap_or(0);
        while cols.len() < area_cols {
            cols.push(Track {
                min: None,
                max: TrackMax::Auto,
            });
        }
        return cols;
    }
    let pat = &s.grid_cols;
    let size = |t: &Track| match (t.min, t.max) {
        (Some(l), _) => l.or0(w),
        (None, TrackMax::Len(l)) => l.or0(w),
        _ => 0.0,
    };
    let unit: f32 = pat.iter().map(size).sum::<f32>() + s.col_gap * pat.len() as f32;
    let mut reps = if unit > 0.0 {
        ((w + s.col_gap) / unit).floor() as usize
    } else {
        1
    };
    reps = reps.clamp(1, 1000);
    // auto-fit: bo'sh treklar yo'qoladi — elementlar kengayadi.
    if s.grid_fill == 2 {
        reps = reps.min(items.div_ceil(pat.len()).max(1));
    }
    pat.iter().copied().cycle().take(reps * pat.len()).collect()
}

/// Grid katagi: bola indeksi, qator/ustun va ularning span'i.
#[derive(Clone, Copy)]
struct Cell {
    i: usize,
    row: usize,
    col: usize,
    rspan: usize,
    cspan: usize,
}

/// Chiziq raqami (1 dan, manfiy — oxiridan) → trek indeksi; `n` — treklar soni.
fn grid_index(l: i16, n: usize, implicit: bool) -> usize {
    if l > 0 {
        let i = l as usize - 1;
        // Qatorlar yashirincha qo'shilishi mumkin — ustunlar esa yo'q.
        if implicit { i } else { i.min(n) }
    } else {
        (n as i32 + 1 + i32::from(l)).clamp(0, n as i32) as usize
    }
}

/// (boshlanish, span) — `(start, end, span)` dan; boshlanish berilmasa `None`.
fn grid_span(line: (i16, i16, u16), n: usize, implicit: bool) -> (Option<usize>, usize) {
    let (start, end, span) = line;
    let s0 = (start != 0).then(|| grid_index(start, n, implicit));
    let span = match (s0, end) {
        (Some(a), e) if e != 0 => grid_index(e, n, implicit).saturating_sub(a).max(1),
        (None, e) if e < 0 => n.max(1),
        _ => span as usize,
    };
    (s0, span.max(1))
}

/// Avtomatik joylash (qator bo'yicha, "sparse"): band kataklar matritsasi bilan.
/// Nomli hudud chegaralari: (qator, ustun, qatorlar soni, ustunlar soni).
fn grid_area_rect(areas: &[Vec<String>], name: &str) -> Option<(usize, usize, usize, usize)> {
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for (r, row) in areas.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if cell == name {
                let (r0, c0, r1, c1) = found.unwrap_or((r, c, r, c));
                found = Some((r0.min(r), c0.min(c), r1.max(r), c1.max(c)));
            }
        }
    }
    found.map(|(r0, c0, r1, c1)| (r0, c0, r1 - r0 + 1, c1 - c0 + 1))
}

/// `grid-auto-flow: column`: ustun bo'yicha joylash (`rows` ta qator, ustunlar kerakcha).
/// Natija: kataklar va ustunlar soni.
fn grid_place_cols(b: &LBox, explicit_cols: usize, rows: usize) -> (Vec<Cell>, usize) {
    let mut taken = std::collections::HashSet::new();
    let free = |taken: &std::collections::HashSet<(usize, usize)>, r, c, rs, cs| {
        (r..r + rs).all(|r| (c..c + cs).all(|c| !taken.contains(&(r, c))))
    };
    let (mut cr, mut cc) = (0usize, 0usize);
    let mut out = Vec::new();
    let mut ncols = explicit_cols;
    for (i, c) in b.children.iter().enumerate() {
        if c.style.out_of_flow() {
            continue;
        }
        let (col0, cspan) = grid_span(c.style.grid_col, explicit_cols.max(1), true);
        let (row0, rspan) = grid_span(c.style.grid_row, rows, false);
        let rspan = rspan.min(rows);
        let (row, col) = match (row0, col0) {
            (Some(r), Some(cl)) => (r.min(rows - rspan), cl),
            (None, Some(cl)) => {
                let r = (0..=rows - rspan)
                    .find(|&r| free(&taken, r, cl, rspan, cspan))
                    .unwrap_or(0);
                (r, cl)
            }
            (fixed, None) => {
                let (mut r, mut cl) = if b.style.grid_dense { (0, 0) } else { (cr, cc) };
                loop {
                    let r_try = fixed.map_or(r, |f| f.min(rows - rspan));
                    if fixed.is_some_and(|f| f < r) {
                        cl += 1;
                        r = 0;
                        continue;
                    }
                    if r_try + rspan <= rows && free(&taken, r_try, cl, rspan, cspan) {
                        r = r_try;
                        break;
                    }
                    r += 1;
                    if r + rspan > rows || fixed.is_some() {
                        cl += 1;
                        r = 0;
                    }
                }
                cr = r + rspan;
                cc = cl;
                (r, cl)
            }
        };
        for rr in row..row + rspan {
            for cc in col..col + cspan {
                taken.insert((rr, cc));
            }
        }
        ncols = ncols.max(col + cspan);
        out.push(Cell {
            i,
            row,
            col,
            rspan,
            cspan,
        });
    }
    (out, ncols)
}

fn grid_place(b: &LBox, n: usize, explicit_rows: usize) -> Vec<Cell> {
    let areas = b.style.grid_areas.clone();
    let mut out = Vec::new();
    let mut taken: Vec<Vec<bool>> = Vec::new();
    let free = |taken: &mut Vec<Vec<bool>>, r: usize, c: usize, rs: usize, cs: usize| {
        (r..r + rs).all(|r| taken.get(r).is_none_or(|row| (c..c + cs).all(|c| !row[c])))
    };
    let mark = |taken: &mut Vec<Vec<bool>>, r: usize, c: usize, rs: usize, cs: usize| {
        while taken.len() < r + rs {
            taken.push(vec![false; n]);
        }
        for row in &mut taken[r..r + rs] {
            for v in &mut row[c..c + cs] {
                *v = true;
            }
        }
    };
    let (mut cr, mut cc) = (0, 0);
    for (i, c) in b.children.iter().enumerate() {
        if c.style.out_of_flow() {
            continue;
        }
        let named = c
            .style
            .grid_area
            .as_deref()
            .and_then(|a| grid_area_rect(&areas, a));
        let (col0, cspan) = match named {
            Some((_, c0, _, cs)) => (Some(c0.min(n.saturating_sub(1))), cs),
            None => grid_span(c.style.grid_col, n, false),
        };
        let cspan = cspan.min(n);
        let (row0, rspan) = match named {
            Some((r0, _, rs, _)) => (Some(r0), rs),
            None => grid_span(
                c.style.grid_row,
                explicit_rows.max(areas.len()).max(1),
                true,
            ),
        };
        let (row, col) = match (row0, col0) {
            (Some(r), Some(cl)) => (r, cl.min(n - cspan)),
            (Some(r), None) => {
                let cl = (0..=n - cspan)
                    .find(|&cl| free(&mut taken, r, cl, rspan, cspan))
                    .unwrap_or(0);
                (r, cl)
            }
            (None, fixed) => {
                // Kursordan (dense — boshidan) birinchi bo'sh joy.
                let (mut r, mut cl) = if b.style.grid_dense { (0, 0) } else { (cr, cc) };
                loop {
                    let cl_try = fixed.map_or(cl, |f| f.min(n - cspan));
                    if fixed.is_some_and(|f| f < cl) {
                        r += 1;
                        cl = 0;
                        continue;
                    }
                    if cl_try + cspan <= n && free(&mut taken, r, cl_try, rspan, cspan) {
                        cl = cl_try;
                        break;
                    }
                    cl += 1;
                    if cl + cspan > n || fixed.is_some() {
                        r += 1;
                        cl = 0;
                    }
                }
                cr = r;
                cc = cl + cspan;
                (r, cl)
            }
        };
        mark(&mut taken, row, col, rspan, cspan);
        out.push(Cell {
            i,
            row,
            col,
            rspan,
            cspan,
        });
    }
    out
}

/// Ustunlar eni: qat'iy, kontentdan (`auto`) va `fr` — qolgan joy bo'linadi.
fn grid_widths(
    ctx: &Ctx,
    b: &LBox,
    tracks: &[Track],
    w: f32,
    gap: f32,
    cells: &[Cell],
) -> Vec<f32> {
    let n = tracks.len();
    let content = |col: usize| {
        let own = cells
            .iter()
            .filter(|c| c.col == col && c.cspan == 1)
            .map(|c| intrinsic(ctx, &b.children[c.i], false) + outer_x(&b.children[c.i]))
            .fold(0.0, f32::max);
        // `subgrid` elementlarining bolalari ham ota treklarini o'lchaydi
        // (avtomatik joylashuv: ketma-ket ustunlar bo'ylab).
        let sub = cells
            .iter()
            .filter(|c| {
                let it = &b.children[c.i];
                it.style.grid && it.style.subgrid_cols && (c.col..c.col + c.cspan).contains(&col)
            })
            .flat_map(|c| {
                let it = &b.children[c.i];
                flow(it)
                    .enumerate()
                    .filter(move |(k, _)| c.col + k % c.cspan == col)
                    .map(|(_, g)| intrinsic(ctx, g, false) + outer_x(g))
            })
            .fold(0.0, f32::max);
        own.max(sub)
    };
    let mut ws: Vec<f32> = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| match (t.min, t.max) {
            (_, TrackMax::Len(l)) => l.or0(w).max(t.min.map_or(0.0, |m| m.or0(w))),
            (min, TrackMax::Auto) => min.map_or_else(|| content(i), |m| m.or0(w)),
            (min, TrackMax::Fr(_)) => min.map_or(0.0, |m| m.or0(w)),
        })
        .collect();
    distribute(tracks, &mut ws, w - gap * n.saturating_sub(1) as f32, true);
    ws
}

/// `fr` treklar bo'sh joyni bo'lishadi; `fr` bo'lmasa (va `grow_auto`) — `auto` treklar.
fn distribute(tracks: &[Track], sizes: &mut [f32], avail: f32, grow_auto: bool) {
    let used: f32 = sizes.iter().sum();
    let frs: f32 = tracks
        .iter()
        .map(|t| if let TrackMax::Fr(f) = t.max { f } else { 0.0 })
        .sum();
    if frs > 0.0 {
        let flex_base: f32 = tracks
            .iter()
            .zip(sizes.iter())
            .filter(|(t, _)| matches!(t.max, TrackMax::Fr(_)))
            .map(|(_, w)| w)
            .sum();
        let free = (avail - used + flex_base).max(0.0);
        let unit = free / frs.max(1.0);
        for (t, x) in tracks.iter().zip(sizes.iter_mut()) {
            if let TrackMax::Fr(f) = t.max {
                *x = x.max(unit * f);
            }
        }
    } else if grow_auto && used < avail {
        let autos = tracks.iter().filter(|t| t.max == TrackMax::Auto).count();
        if autos > 0 {
            let add = (avail - used) / autos as f32;
            for (t, x) in tracks.iter().zip(sizes.iter_mut()) {
                if t.max == TrackMax::Auto {
                    *x += add;
                }
            }
        }
    }
}

fn layout_grid(
    ctx: &Ctx,
    b: &mut LBox,
    s: &Style,
    content_w: f32,
    content_h: Option<f32>,
    ox: f32,
    oy: f32,
) -> f32 {
    let items = flow(b).count();
    let mut tracks = grid_tracks(s, content_w, items);
    let explicit_rows = s.grid_rows.len().max(s.grid_areas.len());
    let cells = if s.grid_col_flow {
        let (cells, ncols) = grid_place_cols(b, tracks.len(), explicit_rows.max(1));
        let auto = s.grid_auto_cols.unwrap_or(Track {
            min: None,
            max: TrackMax::Auto,
        });
        tracks.resize(ncols.max(tracks.len()), auto);
        cells
    } else {
        if tracks.is_empty() && s.grid_auto_cols.is_some() {
            tracks.extend(s.grid_auto_cols);
        }
        grid_place(b, tracks.len().max(1), explicit_rows)
    };
    let n = tracks.len().max(1);
    let ws = grid_widths(ctx, b, &tracks, content_w, s.col_gap, &cells);
    let mut xs = Vec::with_capacity(n + 1);
    let mut x = 0.0;
    // `justify-content`: treklar ortiqcha joyda tekislanadi.
    let used_w = ws.iter().sum::<f32>() + s.col_gap * ws.len().saturating_sub(1) as f32;
    let (x0, x_between) = match s.justify {
        Align::Center | Align::End | Align::Between | Align::Around | Align::Evenly => {
            justify(s.justify, content_w - used_w, ws.len())
        }
        _ => (0.0, 0.0),
    };
    x += x0;
    for w in &ws {
        xs.push(x);
        x += w + s.col_gap + x_between;
    }
    let rows = cells
        .iter()
        .map(|c| c.row + c.rspan)
        .max()
        .unwrap_or(0)
        .max(s.grid_rows.len());
    let auto = s.grid_auto_rows.unwrap_or(Track {
        min: None,
        max: TrackMax::Auto,
    });
    let row_tracks: Vec<Track> = (0..rows)
        .map(|r| s.grid_rows.get(r).copied().unwrap_or(auto))
        .collect();
    let cell_w = |c: &Cell| {
        ws[c.col..c.col + c.cspan].iter().sum::<f32>() + s.col_gap * (c.cspan - 1) as f32
    };
    // `subgrid`: ichki grid ustunlari otaning egallangan treklari (px) va oralig'i.
    for c in &cells {
        let it = &mut b.children[c.i];
        if it.style.grid && it.style.subgrid_cols {
            let st = Rc::make_mut(&mut it.style);
            st.grid_cols = Rc::new(
                ws[c.col..c.col + c.cspan]
                    .iter()
                    .map(|w| Track {
                        min: Some(Len::px(*w)),
                        max: TrackMax::Len(Len::px(*w)),
                    })
                    .collect(),
            );
            st.grid_fill = 0;
            st.col_gap = s.col_gap;
        }
    }
    let jx_of = |st: &Style| match st.justify_self {
        Align::Auto => s.place_items.unwrap_or(Align::Stretch),
        a => a,
    };
    // 1-o'tish: tabiiy balandliklar.
    let mut natural = vec![0.0_f32; cells.len()];
    for (k, c) in cells.iter().enumerate() {
        let cw = cell_w(c);
        let it = &mut b.children[c.i];
        let m = it.margins(content_w);
        let avail = (cw - m[1] - m[3]).max(0.0);
        let stretch_x =
            matches!(jx_of(&it.style), Align::Stretch | Align::Auto) && it.style.width.is_auto();
        if stretch_x {
            layout(ctx, it, avail, Some(avail), None, None);
        } else {
            let fixed = it
                .style
                .width
                .is_auto()
                .then(|| intrinsic(ctx, it, false).min(avail));
            layout(ctx, it, avail, fixed, None, None);
        }
        natural[k] = it.h + m[0] + m[2];
    }
    // Qator balandliklari: qat'iy, kontentdan, `fr` (balandlik ma'lum bo'lsa).
    let mut hs: Vec<f32> = row_tracks
        .iter()
        .enumerate()
        .map(|(r, t)| {
            let content = || {
                cells
                    .iter()
                    .zip(&natural)
                    .filter(|(c, _)| c.row == r && c.rspan == 1)
                    .map(|(_, h)| *h)
                    .fold(0.0, f32::max)
            };
            match (t.min, t.max) {
                (_, TrackMax::Len(l)) => l.or0(content_h.unwrap_or(0.0)),
                (Some(m), _) => m.or0(content_h.unwrap_or(0.0)).max(content()),
                (None, _) => content(),
            }
        })
        .collect();
    // Bir necha qatorni egallagan element sig'masa — oxirgi `auto` qatori o'sadi.
    for (c, h) in cells.iter().zip(&natural) {
        if c.rspan > 1 {
            let have =
                hs[c.row..c.row + c.rspan].iter().sum::<f32>() + s.row_gap * (c.rspan - 1) as f32;
            if *h > have {
                let last = (c.row..c.row + c.rspan)
                    .rev()
                    .find(|r| !matches!(row_tracks[*r].max, TrackMax::Len(_)))
                    .unwrap_or(c.row + c.rspan - 1);
                hs[last] += h - have;
            }
        }
    }
    if let Some(ch) = content_h {
        distribute(
            &row_tracks,
            &mut hs,
            ch - s.row_gap * rows.saturating_sub(1) as f32,
            false,
        );
    }
    // `align-content`: aniq balandlikda qatorlar treklari tekislanadi.
    let used_h = hs.iter().sum::<f32>() + s.row_gap * rows.saturating_sub(1) as f32;
    let (y0, y_between) = match (content_h, s.align_content) {
        (
            Some(ch),
            a @ (Align::Center | Align::End | Align::Between | Align::Around | Align::Evenly),
        ) => justify(a, ch - used_h, rows),
        _ => (0.0, 0.0),
    };
    let mut ys = Vec::with_capacity(rows);
    let mut y = y0;
    for h in &hs {
        ys.push(y);
        y += h + s.row_gap + y_between;
    }
    let total = if rows > 0 {
        y - s.row_gap - y_between
    } else {
        0.0
    };
    // 2-o'tish: cho'zish va tekislash.
    for c in &cells {
        let cw = cell_w(c);
        let row_h =
            hs[c.row..c.row + c.rspan].iter().sum::<f32>() + s.row_gap * (c.rspan - 1) as f32;
        let it = &mut b.children[c.i];
        let m = it.margins(content_w);
        let ay = self_align(s, &it.style);
        if matches!(ay, Align::Stretch | Align::Auto) && it.style.height.is_auto() {
            let target = (row_h - m[0] - m[2]).max(0.0);
            if (target - it.h).abs() > 0.01 {
                let w = it.w;
                layout(ctx, it, w, Some(w), Some(target), Some(target));
            }
        }
        let free_x = (cw - it.w - m[1] - m[3]).max(0.0);
        let dx = match jx_of(&it.style) {
            Align::Center => free_x / 2.0,
            Align::End => free_x,
            _ => 0.0,
        };
        let free_y = (row_h - it.h - m[0] - m[2]).max(0.0);
        let dy = match ay {
            Align::Center => free_y / 2.0,
            Align::End => free_y,
            _ => 0.0,
        };
        let cx = if s.rtl {
            content_w - xs[c.col] - cw
        } else {
            xs[c.col]
        };
        it.x = ox + cx + m[3] + dx;
        it.y = oy + ys[c.row] + m[0] + dy;
    }
    total
}

// ───────────────────────────── Jadval ─────────────────────────────

/// Jadval qatorlari: (guruh indeksi, qator indeksi) — guruh bo'lmasa `None`.
fn table_rows(b: &LBox) -> Vec<(Option<usize>, usize)> {
    let mut out = Vec::new();
    for (i, c) in b.children.iter().enumerate() {
        match c.style.table {
            2 => out.extend((0..c.children.len()).map(|j| (Some(i), j))),
            5 => {}
            _ if !c.style.out_of_flow() => out.push((None, i)),
            _ => {}
        }
    }
    out
}

fn row_of(b: &LBox, at: (Option<usize>, usize)) -> &LBox {
    match at.0 {
        Some(g) => &b.children[g].children[at.1],
        None => &b.children[at.1],
    }
}

/// Har ustunning eng kichik va eng katta (kontentdan) eni.
fn table_columns(ctx: &Ctx, b: &LBox) -> (Vec<f32>, Vec<f32>) {
    let (mut mins, mut maxs): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    let mut spanned = Vec::new();
    // `rowspan` bilan band ustunlar: qolgan qatorlar soni.
    let mut busy: Vec<usize> = Vec::new();
    for at in table_rows(b) {
        let row = row_of(b, at);
        let mut col = 0;
        for cell in row.children.iter().filter(|c| !c.style.out_of_flow()) {
            while busy.get(col).is_some_and(|r| *r > 0) {
                col += 1;
            }
            let span = usize::from(cell.style.grid_col.2.max(1));
            let rows = usize::from(cell.style.grid_row.2.max(1));
            if busy.len() < col + span {
                busy.resize(col + span, 0);
            }
            for b in &mut busy[col..col + span] {
                *b = rows;
            }
            let (mn, mx) = (
                intrinsic(ctx, cell, true) + outer_x(cell),
                intrinsic(ctx, cell, false) + outer_x(cell),
            );
            while mins.len() < col + span {
                mins.push(0.0);
                maxs.push(0.0);
            }
            if span == 1 {
                mins[col] = mins[col].max(mn);
                maxs[col] = maxs[col].max(mx);
            } else {
                spanned.push((col, span, mn, mx));
            }
            col += span;
        }
        for b in &mut busy {
            *b = b.saturating_sub(1);
        }
    }
    // Bir necha ustunli kataklar sig'masa — ustunlarga teng qo'shiladi.
    for (col, span, mn, mx) in spanned {
        let have_min: f32 = mins[col..col + span].iter().sum();
        let have_max: f32 = maxs[col..col + span].iter().sum();
        for i in col..col + span {
            mins[i] += (mn - have_min).max(0.0) / span as f32;
            maxs[i] += (mx - have_max).max(0.0) / span as f32;
        }
    }
    (mins, maxs)
}

/// Avtomatik jadval: ustunlar eni kontentdan (min..max oralig'ida bo'linadi),
/// kataklar qator balandligiga cho'ziladi, kontenti `vertical-align` bo'yicha.
/// `rowspan` — bir necha qator balandligida; `<caption>` — jadval ustida;
/// `table-layout: fixed` — eni birinchi qatordagi kataklardan.
fn layout_table(ctx: &Ctx, b: &mut LBox, content_w: f32, ox: f32, oy: f32) -> f32 {
    let sp = b.style.border_spacing;
    let (mins, maxs) = if b.style.table_fixed {
        fixed_columns(b, content_w)
    } else {
        table_columns(ctx, b)
    };
    let n = mins.len();
    let avail = (content_w - sp * (n + 1) as f32).max(0.0);
    let (smin, smax): (f32, f32) = (mins.iter().sum(), maxs.iter().sum());
    let widths: Vec<f32> = if smax <= avail {
        // Ortiqcha joy (aniq enli jadval) — max'ga mutanosib.
        let extra = avail - smax;
        maxs.iter()
            .map(|m| {
                m + if smax > 0.0 {
                    extra * m / smax
                } else {
                    extra / n.max(1) as f32
                }
            })
            .collect()
    } else if smin >= avail {
        mins.clone()
    } else {
        let k = (avail - smin) / (smax - smin).max(0.001);
        mins.iter()
            .zip(&maxs)
            .map(|(a, b)| a + (b - a) * k)
            .collect()
    };
    let mut xs = Vec::with_capacity(n);
    let mut x = sp;
    for w in &widths {
        xs.push(x);
        x += w + sp;
    }
    // `<caption>`: jadval eni bo'yicha, tepada.
    let mut cap_h = 0.0;
    for c in b.children.iter_mut().filter(|c| c.style.table == 5) {
        let m = c.margins(content_w);
        let w = (x - m[1] - m[3]).max(0.0);
        layout(ctx, c, w, Some(w), None, None);
        c.x = ox + m[3];
        c.y = oy + cap_h + m[0];
        cap_h += c.h + m[0] + m[2];
    }
    let rows = table_rows(b);
    let nr = rows.len();
    // 1-o'tish: kataklar eni va balandligi; qator balandligi — rowspan'siz kataklardan.
    let mut row_h = vec![0.0f32; nr];
    // (qator, katak indeksi, ustun, qatorlar soni)
    let mut cells: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut busy: Vec<usize> = vec![0; n];
    for (ri, &at) in rows.iter().enumerate() {
        let row = match at.0 {
            Some(g) => &mut b.children[g].children[at.1],
            None => &mut b.children[at.1],
        };
        let mut col = 0;
        for (ci, cell) in row.children.iter_mut().enumerate() {
            if cell.style.out_of_flow() {
                continue;
            }
            while col < n && busy[col] > 0 {
                col += 1;
            }
            if col >= n {
                break;
            }
            let span = usize::from(cell.style.grid_col.2.max(1))
                .min(n - col)
                .max(1);
            let rspan = usize::from(cell.style.grid_row.2.max(1)).min(nr - ri);
            let w = widths[col..col + span].iter().sum::<f32>() + sp * (span - 1) as f32;
            let m = cell.margins(content_w);
            layout(ctx, cell, w, Some((w - m[1] - m[3]).max(0.0)), None, None);
            if rspan == 1 {
                row_h[ri] = row_h[ri].max(cell.h + m[0] + m[2]);
            }
            for b in &mut busy[col..col + span] {
                *b = rspan;
            }
            cells.push((ri, ci, col, rspan));
            col += span;
        }
        if let Some(rh) = row.style.height.resolve_opt(None) {
            row_h[ri] = row_h[ri].max(rh);
        }
        for b in &mut busy {
            *b = b.saturating_sub(1);
        }
    }
    // Bir necha qatorli kataklar sig'masa — oxirgi qator cho'ziladi.
    for &(ri, ci, _, rspan) in &cells {
        if rspan < 2 {
            continue;
        }
        let at = rows[ri];
        let cell = &row_of(b, at).children[ci];
        let m = cell.margins(content_w);
        let need = cell.h + m[0] + m[2];
        let have: f32 = row_h[ri..ri + rspan].iter().sum::<f32>() + sp * (rspan - 1) as f32;
        if need > have {
            row_h[ri + rspan - 1] += need - have;
        }
    }
    let mut ys = Vec::with_capacity(nr);
    let mut y = sp + cap_h;
    for h in &row_h {
        ys.push(y);
        y += h + sp;
    }
    // 2-o'tish: kataklar qator(lar) balandligiga cho'ziladi va joylanadi.
    for &(ri, ci, col, rspan) in &cells {
        let at = rows[ri];
        let row = match at.0 {
            Some(g) => &mut b.children[g].children[at.1],
            None => &mut b.children[at.1],
        };
        let cell = &mut row.children[ci];
        let m = cell.margins(content_w);
        let natural = cell.content_bottom + cell.style.padding[2].or0(0.0) + cell.style.border[2];
        let span_h = row_h[ri..ri + rspan].iter().sum::<f32>() + sp * (rspan - 1) as f32;
        let target = (span_h - m[0] - m[2]).max(0.0);
        if (target - cell.h).abs() > 0.01 {
            let w = cell.w;
            layout(ctx, cell, w, Some(w), Some(target), Some(target));
        }
        // Kontent `vertical-align` bo'yicha: middle (standart) yoki bottom.
        let dy = match cell.style.valign {
            1 => ((target - natural) / 2.0).max(0.0),
            2 => (target - natural).max(0.0),
            _ => 0.0,
        };
        if dy > 0.0 {
            for k in &mut cell.children {
                k.y += dy;
            }
            if let Kind::Para { lines, .. } = &mut cell.kind {
                for l in lines {
                    l.y += dy;
                }
            }
        }
        cell.x = xs[col] - sp + m[3];
        cell.y = m[0];
    }
    let mut group_span: Vec<(usize, f32, f32)> = Vec::new();
    for (ri, &at) in rows.iter().enumerate() {
        let row = match at.0 {
            Some(g) => &mut b.children[g].children[at.1],
            None => &mut b.children[at.1],
        };
        row.x = sp;
        row.w = (x - sp - sp).max(0.0);
        row.h = row_h[ri];
        row.y = ys[ri];
        if let Some(g) = at.0 {
            match group_span.last_mut() {
                Some(last) if last.0 == g => last.2 = ys[ri] + row_h[ri],
                _ => group_span.push((g, ys[ri], ys[ri] + row_h[ri])),
            }
        }
    }
    // Guruhlar (thead/tbody): o'z qatorlarini o'rab oladi; qatorlar guruhga nisbatan.
    for (g, top, bottom) in group_span {
        let grp = &mut b.children[g];
        grp.x = ox;
        grp.y = oy + top;
        grp.w = x;
        grp.h = bottom - top;
        for r in &mut grp.children {
            r.y -= top;
        }
    }
    for &at in &rows {
        if at.0.is_none() {
            let r = &mut b.children[at.1];
            r.x += ox;
            r.y += oy;
        }
    }
    y
}

/// `table-layout: fixed`: birinchi qator kataklari eni (berilgan bo'lsa), qolgan
/// ustunlar qolgan joyni teng bo'lishadi. (min, max) bir xil qaytadi.
fn fixed_columns(b: &LBox, content_w: f32) -> (Vec<f32>, Vec<f32>) {
    let Some(&first) = table_rows(b).first() else {
        return (Vec::new(), Vec::new());
    };
    let sp = b.style.border_spacing;
    let mut cols: Vec<Option<f32>> = Vec::new();
    for cell in row_of(b, first)
        .children
        .iter()
        .filter(|c| !c.style.out_of_flow())
    {
        let span = usize::from(cell.style.grid_col.2.max(1));
        let w = cell.style.width.resolve_opt(Some(content_w)).map(|w| {
            let (ih, _) = cell.insets(content_w);
            if cell.style.box_sizing_border {
                w
            } else {
                w + ih
            }
        });
        for _ in 0..span {
            cols.push(w.map(|w| w / span as f32));
        }
    }
    let n = cols.len();
    let fixed: f32 = cols.iter().flatten().sum();
    let autos = cols.iter().filter(|c| c.is_none()).count();
    let rest = (content_w - sp * (n + 1) as f32 - fixed).max(0.0);
    let w: Vec<f32> = cols
        .into_iter()
        .map(|c| c.unwrap_or(rest / autos.max(1) as f32))
        .collect();
    (w.clone(), w)
}

fn self_align(container: &Style, item: &Style) -> Align {
    match item.align_self {
        Align::Auto => container.align_items,
        a => a,
    }
}

/// `justify-content` uchun: (boshlang'ich siljish, elementlar orasidagi qo'shimcha).
fn justify(j: Align, free: f32, n: usize) -> (f32, f32) {
    if free <= 0.0 || n == 0 {
        return (0.0, 0.0);
    }
    match j {
        Align::Center => (free / 2.0, 0.0),
        Align::End => (free, 0.0),
        Align::Between if n > 1 => (0.0, free / (n - 1) as f32),
        Align::Around => (free / n as f32 / 2.0, free / n as f32),
        Align::Evenly => (free / (n + 1) as f32, free / (n + 1) as f32),
        _ => (0.0, 0.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn flex_row(
    ctx: &Ctx,
    b: &mut LBox,
    s: &Style,
    content_w: f32,
    content_h: Option<f32>,
    cross_limits: (Option<f32>, Option<f32>),
    ox: f32,
    oy: f32,
) -> f32 {
    let idx: Vec<usize> = (0..b.children.len())
        .filter(|&i| !b.children[i].style.out_of_flow())
        .collect();
    // 1. Asosiy o'lchamlar.
    let mut base = Vec::with_capacity(idx.len());
    let mut mins = Vec::with_capacity(idx.len());
    for &i in &idx {
        let c = &b.children[i];
        let cs = &c.style;
        let (ih, _) = c.insets(content_w);
        let bb = |v: f32| if cs.box_sizing_border { v } else { v + ih };
        let size = cs
            .basis
            .resolve_opt(Some(content_w))
            .filter(|_| !cs.basis.is_auto())
            .map(|v| bb(v).max(ih))
            .or_else(|| cs.width.resolve_opt(Some(content_w)).map(bb))
            .unwrap_or_else(|| intrinsic(ctx, c, false));
        let min = match cs.min_w {
            Len::Auto if !cs.overflow_clip => {
                let content_min = intrinsic(ctx, c, true);
                cs.width
                    .resolve_opt(Some(content_w))
                    .map_or(content_min, |w| content_min.min(bb(w)))
            }
            Len::Auto => 0.0,
            l => l.resolve(content_w).map_or(0.0, bb),
        };
        let max = cs.max_w.resolve_opt(Some(content_w)).map(bb);
        base.push(clamp(size, None, max).max(min));
        mins.push(min);
    }
    // 2. Qatorlarga bo'lish (wrap).
    let mut lines: Vec<Vec<usize>> = vec![Vec::new()];
    let mut used = 0.0;
    for (k, &i) in idx.iter().enumerate() {
        let outer = base[k] + outer_x(&b.children[i]);
        let line = lines.last_mut().expect("kamida bitta qator");
        let need = if line.is_empty() {
            outer
        } else {
            used + s.col_gap + outer
        };
        if s.wrap && !line.is_empty() && need > content_w + 0.01 {
            lines.push(vec![k]);
            used = outer;
        } else {
            line.push(k);
            used = need;
        }
    }
    let single = lines.len() == 1;
    let mut y = 0.0;
    // Qatorlar: (boshlanishi, kesishma o'lchami) — `align-content` uchun.
    let mut placed: Vec<(f32, f32)> = Vec::new();
    for (li, line) in lines.iter().enumerate() {
        let n = line.len();
        let gaps = s.col_gap * n.saturating_sub(1) as f32;
        let sum: f32 = line
            .iter()
            .map(|&k| base[k] + outer_x(&b.children[idx[k]]))
            .sum();
        let mut free = content_w - sum - gaps;
        let mut sizes: Vec<f32> = line.iter().map(|&k| base[k]).collect();
        let grow: f32 = line.iter().map(|&k| b.children[idx[k]].style.grow).sum();
        if free > 0.0 && grow > 0.0 {
            for (j, &k) in line.iter().enumerate() {
                let c = &b.children[idx[k]];
                let max = c.style.max_w.resolve_opt(Some(content_w));
                sizes[j] = clamp(sizes[j] + free * c.style.grow / grow, None, max);
            }
            free = content_w
                - gaps
                - sizes.iter().sum::<f32>()
                - line
                    .iter()
                    .map(|&k| outer_x(&b.children[idx[k]]))
                    .sum::<f32>();
        } else if free < 0.0 {
            // Bir necha bosqich: minimumga yetganlar "muzlaydi".
            let mut frozen = vec![false; n];
            for _ in 0..4 {
                let weight: f32 = (0..n)
                    .filter(|&j| !frozen[j])
                    .map(|j| b.children[idx[line[j]]].style.shrink * base[line[j]])
                    .sum();
                if free >= -0.01 || weight <= 0.0 {
                    break;
                }
                let mut next_free = free;
                for j in 0..n {
                    if frozen[j] {
                        continue;
                    }
                    let k = line[j];
                    let c = &b.children[idx[k]];
                    let delta = free * c.style.shrink * base[k] / weight;
                    let target = sizes[j] + delta;
                    let clamped = target.max(mins[k]);
                    if clamped > target {
                        frozen[j] = true;
                    }
                    next_free -= clamped - sizes[j];
                    sizes[j] = clamped;
                }
                free = next_free;
            }
        }
        // Avtomatik chekkalar bo'sh joyni oladi.
        let autos: usize = line
            .iter()
            .map(|&k| {
                let m = &b.children[idx[k]].style.margin;
                usize::from(m[1].is_auto()) + usize::from(m[3].is_auto())
            })
            .sum();
        let auto_each = if autos > 0 && free > 0.0 {
            free / autos as f32
        } else {
            0.0
        };
        let (mut x, between) = if autos > 0 {
            (0.0, 0.0)
        } else {
            justify(s.justify, free, n)
        };
        // 3. Har birini joylab, qator balandligini topamiz.
        let line_h_def = if single { content_h } else { None };
        let mut cross = 0.0f32;
        for (j, &k) in line.iter().enumerate() {
            let c = &mut b.children[idx[k]];
            let m = c.margins(content_w);
            layout(ctx, c, content_w, Some(sizes[j]), None, line_h_def);
            cross = cross.max(c.h + m[0] + m[2]);
        }
        // Bitta qatorli konteyner: qator balandligi = konteynerniki (min/max-height bilan).
        let line_cross = match line_h_def {
            Some(h) => h,
            None if single => clamp(cross, cross_limits.0, cross_limits.1),
            None => cross,
        };
        for (j, &k) in line.iter().enumerate() {
            let c = &mut b.children[idx[k]];
            let m = c.margins(content_w);
            let al = self_align(s, &c.style);
            if al == Align::Stretch && c.style.height.is_auto() {
                let target = (line_cross - m[0] - m[2]).max(0.0);
                let max = c.style.max_h.resolve_opt(line_h_def);
                let target = clamp(target, None, max).max(c.h);
                if (target - c.h).abs() > 0.01 {
                    layout(ctx, c, content_w, Some(sizes[j]), Some(target), line_h_def);
                }
            }
            let free_cross = line_cross - c.h - m[0] - m[2];
            let dy = match al {
                Align::Center => free_cross / 2.0,
                Align::End => free_cross,
                _ => 0.0,
            };
            let ml = if c.style.margin[3].is_auto() {
                auto_each
            } else {
                m[3]
            };
            let mr = if c.style.margin[1].is_auto() {
                auto_each
            } else {
                m[1]
            };
            c.x = ox + x + ml;
            c.y = oy + y + m[0] + dy;
            x += ml + c.w + mr + s.col_gap + between;
        }
        if s.reverse != s.rtl {
            for &k in line {
                let c = &mut b.children[idx[k]];
                c.x = ox + content_w - (c.x - ox) - c.w;
            }
        }
        placed.push((y, line_cross));
        y += line_cross;
        if li + 1 < lines.len() {
            y += s.row_gap;
        }
    }
    // `align-content`: aniq balandlikli ko'p qatorli konteynerda bo'sh joy qatorlarga.
    if let Some(h) = content_h
        && !single
        && h - y > 0.01
    {
        let free = h - y;
        let nl = lines.len();
        let (start, between, stretch) = match s.align_content {
            Align::Stretch | Align::Auto => (0.0, 0.0, free / nl as f32),
            other => {
                let (a, b) = justify(other, free, nl);
                (a, b, 0.0)
            }
        };
        for (li, line) in lines.iter().enumerate() {
            let shift = start + li as f32 * (between + stretch);
            for &k in line {
                let c = &mut b.children[idx[k]];
                c.y += shift;
                if stretch > 0.0 {
                    let m = c.margins(content_w);
                    match self_align(s, &c.style) {
                        Align::Stretch if c.style.height.is_auto() => {
                            let target = placed[li].1 + stretch - m[0] - m[2];
                            let w = c.w;
                            layout(ctx, c, content_w, Some(w), Some(target.max(0.0)), None);
                        }
                        Align::Center => c.y += stretch / 2.0,
                        Align::End => c.y += stretch,
                        _ => {}
                    }
                }
            }
        }
        y = h;
    }
    y
}

#[allow(clippy::too_many_arguments)]
fn flex_column(
    ctx: &Ctx,
    b: &mut LBox,
    s: &Style,
    content_w: f32,
    content_h: Option<f32>,
    main_min: Option<f32>,
    main_max: Option<f32>,
    ox: f32,
    oy: f32,
) -> f32 {
    let idx: Vec<usize> = (0..b.children.len())
        .filter(|&i| !b.children[i].style.out_of_flow())
        .collect();
    let n = idx.len();
    let gaps = s.row_gap * n.saturating_sub(1) as f32;
    // 1. Kesishma o'q (kenglik) va tabiiy balandliklar.
    let mut widths = Vec::with_capacity(n);
    let mut sizes = Vec::with_capacity(n);
    let mut mins = Vec::with_capacity(n);
    for &i in &idx {
        let c = &mut b.children[i];
        let m = c.margins(content_w);
        let avail = (content_w - m[1] - m[3]).max(0.0);
        let al = self_align(s, &c.style);
        let w = if c.style.width.is_auto()
            && !(c.style.margin[1].is_auto() || c.style.margin[3].is_auto())
            && al == Align::Stretch
        {
            None
        } else if c.style.width.is_auto() {
            Some(intrinsic(ctx, c, false).min(avail))
        } else {
            None
        };
        // `flex-basis: 0` faqat balandlik aniq bo'lsa ma'noli; aks holda kontent o'lchami.
        let basis = match c.style.basis {
            Len::Auto => None,
            l if l == Len::ZERO && content_h.is_none() => None,
            l => l.resolve_opt(content_h),
        };
        layout(ctx, c, avail, w, None, content_h);
        let natural = c.h;
        let size = basis.map_or(natural, |bs| bs.max(0.0));
        let min = match c.style.min_h {
            Len::Auto if !c.style.overflow_clip => natural.min(size.max(natural)),
            Len::Auto => 0.0,
            l => l.resolve_opt(content_h).unwrap_or(0.0),
        };
        widths.push(w.unwrap_or(c.w));
        sizes.push(size);
        mins.push(
            if basis.is_some() && c.style.min_h.is_auto() && !c.style.overflow_clip {
                natural
            } else {
                min
            },
        );
    }
    let natural_sum: f32 = sizes.iter().sum::<f32>()
        + idx
            .iter()
            .map(|&i| {
                let m = b.children[i].margins(content_w);
                m[0] + m[2]
            })
            .sum::<f32>()
        + gaps;
    let main = content_h.unwrap_or_else(|| clamp(natural_sum, main_min, main_max));
    let mut free = main - natural_sum;
    let grow: f32 = idx.iter().map(|&i| b.children[i].style.grow).sum();
    let mut final_sizes = sizes.clone();
    if free > 0.0 && grow > 0.0 {
        for (j, &i) in idx.iter().enumerate() {
            final_sizes[j] += free * b.children[i].style.grow / grow;
        }
        free = 0.0;
    } else if free < 0.0 && content_h.is_some() {
        let weight: f32 = idx
            .iter()
            .enumerate()
            .map(|(j, &i)| b.children[i].style.shrink * sizes[j])
            .sum();
        if weight > 0.0 {
            for (j, &i) in idx.iter().enumerate() {
                let d = free * b.children[i].style.shrink * sizes[j] / weight;
                final_sizes[j] = (sizes[j] + d).max(mins[j]);
            }
        }
        free = 0.0;
    }
    let (mut y, between) = justify(s.justify, free, n);
    for (j, &i) in idx.iter().enumerate() {
        let c = &mut b.children[i];
        let m = c.margins(content_w);
        let avail = (content_w - m[1] - m[3]).max(0.0);
        if (final_sizes[j] - c.h).abs() > 0.01 {
            layout(
                ctx,
                c,
                avail,
                Some(widths[j]),
                Some(final_sizes[j]),
                content_h,
            );
        }
        let al = self_align(s, &c.style);
        let free_cross = avail - c.w;
        let dx = match (c.style.margin[3].is_auto(), c.style.margin[1].is_auto(), al) {
            (true, true, _) => free_cross / 2.0,
            (true, false, _) => free_cross,
            (false, true, _) => 0.0,
            (_, _, Align::Center) => free_cross / 2.0,
            (_, _, Align::End) if !s.rtl => free_cross,
            (_, _, Align::End) => 0.0,
            _ if s.rtl => free_cross,
            _ => 0.0,
        };
        y += m[0];
        c.x = ox + m[3] + dx.max(0.0);
        c.y = oy + y;
        y += c.h + m[2] + s.row_gap + between;
    }
    if s.reverse {
        for &i in &idx {
            let c = &mut b.children[i];
            c.y = oy + main - (c.y - oy) - c.h;
        }
    }
    let used = (y - s.row_gap - between).max(0.0);
    if content_h.is_some() {
        used
    } else {
        used.max(main)
    }
}

// ───────────────────────────── absolute / fixed ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Oqimdan tashqaridagi qutilarni joylaydi. `(ax, ay)` — `b` ning oynadagi
/// joyi, `cb` — eng yaqin joylashgan (positioned) ajdod ichki qutisi.
pub fn place_out_of_flow(ctx: &Ctx, b: &mut LBox, ax: f32, ay: f32, cb: Rect, viewport: Rect) {
    let own_cb = if b.style.position == Position::Static {
        cb
    } else {
        let bw = b.style.border;
        Rect {
            x: ax + bw[3],
            y: ay + bw[0],
            w: b.w - bw[1] - bw[3],
            h: b.h - bw[0] - bw[2],
        }
    };
    let (cox, coy) = b.content_origin(b.w);
    let (ih, iv) = b.insets(b.w);
    let (content_w, content_h) = (b.w - ih, b.h - iv);
    let parent = b.style.clone();
    for c in &mut b.children {
        if c.style.out_of_flow() {
            let fixed = c.style.position == Position::Fixed;
            let area = if fixed { viewport } else { own_cb };
            let inset = c.style.inset;
            let (l, r) = (inset[3].resolve(area.w), inset[1].resolve(area.w));
            let (t, bt) = (inset[0].resolve(area.h), inset[2].resolve(area.h));
            let m = c.margins(area.w);
            let (ih, iv) = c.insets(area.w);
            let bb = |v: f32, i: f32| if c.style.box_sizing_border { v } else { v + i };
            let width = match (c.style.width.resolve_opt(Some(area.w)), l, r) {
                (Some(w), ..) => bb(w, ih),
                (None, Some(l), Some(r)) if c.style.width_fit == 0 => {
                    (area.w - l - r - m[1] - m[3]).max(0.0)
                }
                _ => intrinsic(ctx, c, false)
                    .min((area.w - l.unwrap_or(0.0) - r.unwrap_or(0.0)).max(0.0)),
            };
            let max_w = c.style.max_w.resolve_opt(Some(area.w)).map(|v| bb(v, ih));
            let min_w = c.style.min_w.resolve_opt(Some(area.w)).map(|v| bb(v, ih));
            let width = clamp(width, min_w, max_w);
            let height = match (c.style.height.resolve_opt(Some(area.h)), t, bt) {
                (Some(h), ..) => Some(bb(h, iv)),
                (None, Some(t), Some(bt)) => Some((area.h - t - bt - m[0] - m[2]).max(0.0)),
                _ => None,
            };
            // CSS anchor positioning: `top: anchor(bottom)` va h.k. — langar qutisidan.
            let default_anchor = c.style.position_anchor.clone();
            let anchor_of = |name: Option<&Rc<str>>| {
                let name = name.or(default_anchor.as_ref())?;
                ctx.anchors.borrow().get(name).copied()
            };
            let (mut l, mut r, mut t, mut bt) = (l, r, t, bt);
            if let Some(ai) = c.style.anchor_insets.clone() {
                for (i, a) in ai.iter().enumerate() {
                    let Some(a) = a else { continue };
                    let Some(ar) = anchor_of(a.name.as_ref()) else {
                        continue;
                    };
                    let px = ar.x + ar.w * a.frac + a.offset;
                    let py = ar.y + ar.h * a.frac + a.offset;
                    match i {
                        0 => t = Some(py - area.y),
                        1 => r = Some(area.x + area.w - px),
                        2 => bt = Some(area.y + area.h - py),
                        _ => l = Some(px - area.x),
                    }
                }
            }
            // `anchor-size()`: langar o'lchami.
            let sized = |i: usize| {
                let (name, dim) = c.style.anchor_size.as_ref()?[i].clone()?;
                let ar = anchor_of(name.as_ref())?;
                Some(if dim == 0 { ar.w } else { ar.h })
            };
            let (aw, ah) = (sized(0), sized(1));
            let width = aw.unwrap_or(width);
            let height = ah.or(height);
            let height = match (height, t, bt) {
                (Some(h), ..) => Some(h),
                (None, Some(t), Some(bt)) if c.style.anchor_insets.is_some() => {
                    Some((area.h - t - bt - m[0] - m[2]).max(0.0))
                }
                (h, ..) => h,
            };
            let width = match (l, r) {
                (Some(l), Some(r))
                    if c.style.anchor_insets.is_some() && c.style.width.is_auto() =>
                {
                    (area.w - l - r - m[1] - m[3]).max(0.0)
                }
                _ => width,
            };
            layout(ctx, c, area.w, Some(width), height, Some(area.h));
            // `position-area`: langar atrofidagi 3×3 to'rning katagi.
            let area_pos = (c.style.position_area != (0, 0))
                .then(|| anchor_of(None))
                .flatten()
                .map(|ar| {
                    let (row, col) = c.style.position_area;
                    let place_x = |col: u8| match col {
                        1 => ar.x - c.w - m[1],
                        3 => ar.x + ar.w + m[3],
                        4 => ar.x + m[3],
                        5 => ar.x + ar.w - c.w - m[1],
                        _ => ar.x + (ar.w - c.w) / 2.0,
                    };
                    let place_y = |row: u8| match row {
                        1 => ar.y - c.h - m[2],
                        3 => ar.y + ar.h + m[0],
                        4 => ar.y + m[0],
                        5 => ar.y + ar.h - c.h - m[2],
                        _ => ar.y + (ar.h - c.h) / 2.0,
                    };
                    // `position-try-fallbacks: flip-*` — oynadan chiqsa, qarama-qarshi tomonga.
                    let flip = |v: u8| match v {
                        1 => 3,
                        3 => 1,
                        4 => 5,
                        5 => 4,
                        o => o,
                    };
                    let over_y = |y: f32| {
                        (viewport.y - y).max(0.0) + (y + c.h - viewport.y - viewport.h).max(0.0)
                    };
                    let over_x = |x: f32| {
                        (viewport.x - x).max(0.0) + (x + c.w - viewport.x - viewport.w).max(0.0)
                    };
                    let mut y = place_y(row);
                    if c.style.position_try & 1 != 0
                        && over_y(y) > 0.0
                        && over_y(place_y(flip(row))) < over_y(y)
                    {
                        y = place_y(flip(row));
                    }
                    let mut x = place_x(col);
                    let col_flip = match col {
                        1 => 3,
                        3 => 1,
                        4 => 5,
                        5 => 4,
                        o => o,
                    };
                    if c.style.position_try & 2 != 0
                        && over_x(x) > 0.0
                        && over_x(place_x(col_flip)) < over_x(x)
                    {
                        x = place_x(col_flip);
                    }
                    (x, y)
                });
            if let Some((x, y)) = area_pos {
                c.x = x - ax;
                c.y = y - ay;
                let (cx, cy) = (ax + c.x, ay + c.y);
                place_out_of_flow(ctx, c, cx, cy, own_cb, viewport);
                continue;
            }
            let x = match (l, r) {
                (Some(l), Some(r))
                    if c.style.margin[1].is_auto() && c.style.margin[3].is_auto() =>
                {
                    area.x + l + (area.w - l - r - c.w) / 2.0
                }
                (Some(l), _) => area.x + l + m[3],
                (None, Some(r)) => area.x + area.w - r - m[1] - c.w,
                // Statik joy: flex ota ichida — o'zi yagona element bo'lgandagidek tekislanadi.
                (None, None) => {
                    let free = content_w - c.w - m[1] - m[3];
                    let off = if parent.is_flex() {
                        let al = if parent.row {
                            parent.justify
                        } else {
                            self_align(&parent, &c.style)
                        };
                        match al {
                            Align::Center => free / 2.0,
                            Align::End => free,
                            _ => 0.0,
                        }
                    } else {
                        0.0
                    };
                    ax + cox + m[3] + off
                }
            };
            let y = match (t, bt) {
                (Some(t), Some(bt))
                    if c.style.margin[0].is_auto() && c.style.margin[2].is_auto() =>
                {
                    area.y + t + (area.h - t - bt - c.h) / 2.0
                }
                (Some(t), _) => area.y + t + m[0],
                (None, Some(bt)) => area.y + area.h - bt - m[2] - c.h,
                (None, None) => {
                    let free = content_h - c.h - m[0] - m[2];
                    let off = if parent.is_flex() {
                        let al = if parent.row {
                            self_align(&parent, &c.style)
                        } else {
                            parent.justify
                        };
                        match al {
                            Align::Center => free / 2.0,
                            Align::End => free,
                            _ => 0.0,
                        }
                    } else {
                        0.0
                    };
                    ay + coy + m[0] + off
                }
            };
            c.x = x - ax;
            c.y = y - ay;
        }
        let (cx, cy) = (ax + c.x, ay + c.y);
        place_out_of_flow(ctx, c, cx, cy, own_cb, viewport);
    }
}

/// `anchor-name` berilgan qutilarning hujjatdagi o'rni (`ax`, `ay` — ota boshi).
pub fn collect_anchors(
    b: &LBox,
    ax: f32,
    ay: f32,
    out: &mut std::collections::HashMap<Rc<str>, Rect>,
) {
    let (x, y) = (ax + b.x, ay + b.y);
    if let Some(n) = &b.style.anchor_name {
        out.insert(
            n.clone(),
            Rect {
                x,
                y,
                w: b.w,
                h: b.h,
            },
        );
    }
    for c in &b.children {
        collect_anchors(c, x, y, out);
    }
}

/// `display` ni hisobga olgan holda quti turi.
pub fn kind_for(style: &Style) -> Kind {
    match style.display {
        Display::Flex => Kind::Flex,
        _ => Kind::Block,
    }
}
