//! # Hisoblangan uslub: CSS qiymatlari → tipli maydonlar
//!
//! Kaskaddan chiqqan matnli e'lonlar (`padding: 0 20px`, `var(--nur-primary)`,
//! `color-mix(...)`, `calc(...)`) shu yerda layout va chizish tushunadigan
//! sonlar va ranglarga aylanadi. Meros qilinadigan xossalar (rang, shrift,
//! o'zgaruvchilar…) otadan olinadi.

use std::collections::HashMap;
use std::rc::Rc;

use crate::css::{Decl, split_top};
use crate::raster::Color;

/// Rasmning qutiga joylashishi (`object-fit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Fit {
    #[default]
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

/// Sichqoncha kursori shakli (`cursor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Cursor {
    /// Element turiga qarab: matn maydonida — `Text`, aks holda — `Default`.
    #[default]
    Auto,
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    NotAllowed,
    Move,
    EwResize,
    NsResize,
    NwseResize,
    NeswResize,
}

impl Cursor {
    fn parse(v: &str) -> Cursor {
        // `url(...) pointer` — oxirgi so'z zaxira shakl.
        match v.rsplit([',', ' ']).next().unwrap_or("").trim() {
            "default" | "none" => Cursor::Default,
            "pointer" => Cursor::Pointer,
            "text" | "vertical-text" => Cursor::Text,
            "grab" => Cursor::Grab,
            "grabbing" => Cursor::Grabbing,
            "not-allowed" | "no-drop" => Cursor::NotAllowed,
            "move" | "all-scroll" => Cursor::Move,
            "ew-resize" | "col-resize" | "e-resize" | "w-resize" => Cursor::EwResize,
            "ns-resize" | "row-resize" | "n-resize" | "s-resize" => Cursor::NsResize,
            "nwse-resize" | "nw-resize" | "se-resize" => Cursor::NwseResize,
            "nesw-resize" | "ne-resize" | "sw-resize" => Cursor::NeswResize,
            _ => Cursor::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Display {
    None,
    Block,
    Flex,
    Inline,
    Contents,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Auto,
    Start,
    Center,
    End,
    Stretch,
    Between,
    Around,
    Evenly,
    /// `text-align: left/right` — yo'nalishga bog'liq emas.
    Left,
    Right,
}

/// Uzunlik: `px + pct% (ota o'lchamidan)` yoki `auto`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Auto,
    Val {
        px: f32,
        pct: f32,
    },
    /// `min()`/`max()`/`clamp()` foiz bilan: `max(lo, min(val, hi))` — har biri
    /// (px, foiz); asos ma'lum bo'lganda hisoblanadi.
    Clamp {
        lo: (f32, f32),
        val: (f32, f32),
        hi: (f32, f32),
    },
}

impl Len {
    pub const ZERO: Len = Len::Val { px: 0.0, pct: 0.0 };

    pub fn px(px: f32) -> Len {
        Len::Val { px, pct: 0.0 }
    }

    pub fn resolve(self, base: f32) -> Option<f32> {
        let at = |(px, pct): (f32, f32)| px + pct * base / 100.0;
        match self {
            Len::Auto => None,
            Len::Val { px, pct } => Some(at((px, pct))),
            Len::Clamp { lo, val, hi } => Some(at(val).min(at(hi)).max(at(lo))),
        }
    }

    /// Foiz asosi noma'lum bo'lsa — foizli qiymatlar `None`.
    pub fn resolve_opt(self, base: Option<f32>) -> Option<f32> {
        match (self, base) {
            (Len::Val { px, pct: 0.0 }, _) => Some(px),
            (Len::Clamp { lo, val, hi }, None) if lo.1 == 0.0 && val.1 == 0.0 && hi.1 == 0.0 => {
                self.resolve(0.0)
            }
            (Len::Val { .. } | Len::Clamp { .. }, Some(b)) => self.resolve(b),
            _ => None,
        }
    }

    pub fn or0(self, base: f32) -> f32 {
        self.resolve(base).unwrap_or(0.0)
    }

    pub fn is_auto(self) -> bool {
        self == Len::Auto
    }
}

/// Grid ustuni (trek): eng kichik va eng katta o'lcham.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// `None` — kontentdan (`auto`).
    pub min: Option<Len>,
    pub max: TrackMax,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackMax {
    Len(Len),
    Fr(f32),
    Auto,
}

fn track(v: &str, fs: f32, env: Env) -> Option<Track> {
    let one = |v: &str| -> Option<(Option<Len>, TrackMax)> {
        let v = v.trim();
        if let Some(fr) = v.strip_suffix("fr") {
            return Some((None, TrackMax::Fr(fr.trim().parse().ok()?)));
        }
        match v {
            "auto" | "min-content" | "max-content" => Some((None, TrackMax::Auto)),
            _ => match parse_len(v, fs, env) {
                Len::Auto => None,
                l => Some((Some(l), TrackMax::Len(l))),
            },
        }
    };
    if let Some(inner) = v.strip_prefix("minmax(").and_then(|r| r.strip_suffix(')')) {
        let parts = split_top(inner, b',');
        let (min, _) = one(parts.first()?)?;
        let (_, max) = one(parts.get(1)?)?;
        return Some(Track { min, max });
    }
    if let Some(inner) = v
        .strip_prefix("fit-content(")
        .and_then(|r| r.strip_suffix(')'))
    {
        let (_, max) = one(inner)?;
        return Some(Track { min: None, max });
    }
    let (min, max) = one(v)?;
    Some(Track { min, max })
}

/// `grid-template-columns`: treklar va `repeat(auto-fill|auto-fit, …)` turi (0 — yo'q).
fn grid_template(v: &str, fs: f32, env: Env) -> (Vec<Track>, u8) {
    let mut out = Vec::new();
    let mut fill = 0;
    for t in tokens(v) {
        if let Some(inner) = t.strip_prefix("repeat(").and_then(|r| r.strip_suffix(')')) {
            let parts = split_top(inner, b',');
            let (Some(n), Some(list)) = (parts.first(), parts.get(1)) else {
                continue;
            };
            let list: Vec<Track> = tokens(list)
                .iter()
                .filter_map(|x| track(x, fs, env))
                .collect();
            match n.trim() {
                "auto-fill" => {
                    fill = 1;
                    return (list, fill);
                }
                "auto-fit" => {
                    fill = 2;
                    return (list, fill);
                }
                n => {
                    for _ in 0..n.parse::<usize>().unwrap_or(1).min(1000) {
                        out.extend_from_slice(&list);
                    }
                }
            }
        } else if let Some(tr) = track(&t, fs, env) {
            out.push(tr);
        }
    }
    (out, fill)
}

/// `filter: grayscale() sepia() saturate() brightness() contrast() invert() opacity() hue-rotate()`
/// — bitta rang matritsasiga yig'iladi (`blur`/`drop-shadow` e'tiborsiz).
/// CSS `filter` yig'indisi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    /// Rang matritsasi (3×4, sRGB 0..1).
    pub matrix: [f32; 12],
    pub alpha: f32,
    /// `blur()` radiusi (CSS px).
    pub blur: f32,
    /// `drop-shadow()`: element shakli (alfa) bo'yicha soya.
    pub drop: Option<Shadow>,
}

#[rustfmt::skip]
fn filter(v: &str, fs: f32, env: Env, current: Color) -> Option<Filter> {
    const ID: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
    let mul = |a: [f32; 12], b: [f32; 12]| {
        // a ∘ b: avval b, keyin a.
        let mut o = [0.0; 12];
        for r in 0..3 {
            for c in 0..4 {
                o[r * 4 + c] = (0..3).map(|k| a[r * 4 + k] * b[k * 4 + c]).sum::<f32>()
                    + if c == 3 { a[r * 4 + 3] } else { 0.0 };
            }
        }
        o
    };
    let sat = |s: f32| {
        [
            0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.,
            0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.,
            0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s, 0.,
        ]
    };
    let (mut m, mut alpha, mut any) = (ID, 1.0, false);
    let (mut blur, mut drop) = (0.0, None);
    for t in tokens(v) {
        let Some((name, arg)) = t.strip_suffix(')').and_then(|t| t.split_once('(')) else {
            continue;
        };
        let arg = arg.trim();
        let amt = |d: f32| match arg.strip_suffix('%') {
            Some(p) => p.trim().parse::<f32>().map_or(d, |x| x / 100.0),
            None => arg.parse().unwrap_or(d),
        };
        let op = match name.trim() {
            "grayscale" => sat(1.0 - amt(1.0).clamp(0.0, 1.0)),
            "saturate" => sat(amt(1.0).max(0.0)),
            "sepia" => {
                let a = amt(1.0).clamp(0.0, 1.0);
                let l = |x: f32, y: f32| x + (y - x) * a;
                [
                    l(1., 0.393), l(0., 0.769), l(0., 0.189), 0.,
                    l(0., 0.349), l(1., 0.686), l(0., 0.168), 0.,
                    l(0., 0.272), l(0., 0.534), l(1., 0.131), 0.,
                ]
            }
            "brightness" => {
                let a = amt(1.0).max(0.0);
                [a, 0., 0., 0., 0., a, 0., 0., 0., 0., a, 0.]
            }
            "contrast" => {
                let a = amt(1.0).max(0.0);
                let o = 0.5 - 0.5 * a;
                [a, 0., 0., o, 0., a, 0., o, 0., 0., a, o]
            }
            "invert" => {
                let a = amt(1.0).clamp(0.0, 1.0);
                let d = 1.0 - 2.0 * a;
                [d, 0., 0., a, 0., d, 0., a, 0., 0., d, a]
            }
            "hue-rotate" => {
                let deg = arg.trim_end_matches("deg").trim().parse::<f32>().unwrap_or(0.0);
                let (sn, cs) = deg.to_radians().sin_cos();
                [
                    0.213 + cs * 0.787 - sn * 0.213, 0.715 - cs * 0.715 - sn * 0.715, 0.072 - cs * 0.072 + sn * 0.928, 0.,
                    0.213 - cs * 0.213 + sn * 0.143, 0.715 + cs * 0.285 + sn * 0.140, 0.072 - cs * 0.072 - sn * 0.283, 0.,
                    0.213 - cs * 0.213 - sn * 0.787, 0.715 - cs * 0.715 + sn * 0.715, 0.072 + cs * 0.928 + sn * 0.072, 0.,
                ]
            }
            "opacity" => {
                alpha *= amt(1.0).clamp(0.0, 1.0);
                any = true;
                continue;
            }
            "blur" => {
                blur = parse_len(arg, fs, env).or0(0.0).max(0.0);
                any = true;
                continue;
            }
            "drop-shadow" => {
                drop = shadows(arg, current, fs, env).into_iter().next();
                any = true;
                continue;
            }
            _ => continue,
        };
        m = mul(op, m);
        any = true;
    }
    any.then_some(Filter { matrix: m, alpha, blur, drop })
}

fn set_radius(s: &mut Style, i: usize, l: Len) {
    match l {
        Len::Val { px, pct } => {
            s.radius[i] = px;
            s.radius_px[i] = px;
            s.radius_pct[i] = pct;
        }
        // Radiusda `min()/max()` — px qismi (foiz asosi noma'lum).
        Len::Clamp { .. } => {
            let px = l.resolve(0.0).unwrap_or(0.0);
            s.radius[i] = px;
            s.radius_px[i] = px;
            s.radius_pct[i] = 0.0;
        }
        Len::Auto => {
            s.radius[i] = 0.0;
            s.radius_px[i] = 0.0;
            s.radius_pct[i] = 0.0;
        }
    }
}

/// `font-family` ro'yxatidan birinchi taniladigan oila (umumiy nom yoki ma'lum shrift).
fn font_family(v: &str) -> u8 {
    for name in v.split(',') {
        let n = name.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
        if let Some(f) = crate::font::custom_family(&n) {
            return f;
        }
        let fam = match n.as_str() {
            "monospace" | "ui-monospace" => crate::font::MONO,
            "serif" | "ui-serif" => crate::font::SERIF,
            "sans-serif" | "system-ui" | "ui-sans-serif" | "-apple-system" | "inherit" => {
                crate::font::SANS
            }
            _ if ["mono", "courier", "consol", "menlo", "code"]
                .iter()
                .any(|k| n.contains(k)) =>
            {
                crate::font::MONO
            }
            _ if ["times", "georgia", "garamond", "serif"]
                .iter()
                .any(|k| n.contains(k))
                && !n.contains("sans") =>
            {
                crate::font::SERIF
            }
            _ if n.contains("sans")
                || ["arial", "helvetica", "inter", "roboto", "segoe"]
                    .iter()
                    .any(|k| n.contains(k)) =>
            {
                crate::font::SANS
            }
            _ => continue,
        };
        return fam;
    }
    crate::font::SANS
}

fn border_style(v: &str) -> u8 {
    v.split_whitespace()
        .find_map(|t| match t {
            "dashed" => Some(1),
            "dotted" => Some(2),
            "solid" | "double" | "groove" | "ridge" | "inset" | "outset" => Some(0),
            _ => None,
        })
        .unwrap_or(0)
}

/// `grid-column` qiymati: (boshlanish chizig'i, tugash chizig'i, span); 0 — avtomatik.
fn grid_line(v: &str) -> (i16, i16, u16) {
    let side = |v: &str| -> (i16, u16) {
        let v = v.trim();
        if let Some(n) = v.strip_prefix("span") {
            (0, n.trim().parse().unwrap_or(1).max(1))
        } else {
            (v.parse().unwrap_or(0), 0)
        }
    };
    let mut it = v.splitn(2, '/');
    let (a, sa) = side(it.next().unwrap_or(""));
    let (b, sb) = it.next().map_or((0, 0), side);
    (a, b, sa.max(sb).max(1))
}

/// `clip-path` shakli (chegara-quti nisbatida).
#[derive(Clone, Debug, PartialEq)]
pub enum ClipShape {
    /// Radius: `None` — closest-side; foiz — `sqrt(w² + h²) / √2` dan.
    Circle {
        r: Option<Len>,
        pos: (Len, Len),
    },
    Ellipse {
        r: Option<(Len, Len)>,
        pos: (Len, Len),
    },
    /// Yuqori, o'ng, past, chap chekinishlar va `round` radiuslari.
    Inset {
        edges: [Len; 4],
        round: [f32; 4],
    },
    Polygon(Vec<(Len, Len)>),
}

fn clip_shape(v: &str, fs: f32, env: Env) -> Option<ClipShape> {
    let (name, rest) = v.trim().split_once('(')?;
    let inner = rest.trim_end().strip_suffix(')')?;
    let center = || {
        (
            Len::Val { px: 0.0, pct: 50.0 },
            Len::Val { px: 0.0, pct: 50.0 },
        )
    };
    let at_pos = |s: &str| -> (Len, Len) {
        let t = tokens(s);
        let w = |x: Option<&String>, d: Len| match x.map(String::as_str) {
            Some("left" | "top") => Len::ZERO,
            Some("right" | "bottom") => Len::Val {
                px: 0.0,
                pct: 100.0,
            },
            Some("center") | None => d,
            Some(x) => parse_len(x, fs, env),
        };
        let c = center();
        (w(t.first(), c.0), w(t.get(1), c.1))
    };
    let (shape, pos) = match inner.split_once("at ") {
        Some((a, b)) => (a.trim(), at_pos(b)),
        None => (inner.trim(), center()),
    };
    let radius = |x: &str| match x {
        "closest-side" | "" => None,
        x => Some(parse_len(x, fs, env)),
    };
    Some(match name.trim() {
        "circle" => ClipShape::Circle {
            r: radius(shape),
            pos,
        },
        "ellipse" => {
            let t = tokens(shape);
            ClipShape::Ellipse {
                r: match (t.first(), t.get(1)) {
                    (Some(a), Some(b)) => Some((parse_len(a, fs, env), parse_len(b, fs, env))),
                    _ => None,
                },
                pos,
            }
        }
        "inset" => {
            let (edges, round) = match inner.split_once("round") {
                Some((a, b)) => (a, Some(b)),
                None => (inner, None),
            };
            let t: Vec<Len> = tokens(edges)
                .iter()
                .map(|x| parse_len(x, fs, env))
                .collect();
            let e = |i: usize| t.get(i).copied();
            let top = e(0)?;
            let right = e(1).unwrap_or(top);
            let bottom = e(2).unwrap_or(top);
            let left = e(3).unwrap_or(right);
            let r: Vec<f32> = round
                .map(|r| {
                    tokens(r)
                        .iter()
                        .filter_map(|x| parse_len(x, fs, env).resolve(0.0))
                        .collect()
                })
                .unwrap_or_default();
            let g = |i: usize| r.get(i).or(r.first()).copied().unwrap_or(0.0);
            ClipShape::Inset {
                edges: [top, right, bottom, left],
                round: [g(0), g(1), g(2), g(3)],
            }
        }
        "polygon" => {
            let pts: Vec<(Len, Len)> = split_top(inner, b',')
                .into_iter()
                .filter_map(|p| {
                    let t = tokens(p);
                    if t.first().is_some_and(|x| x == "nonzero" || x == "evenodd") {
                        return None;
                    }
                    Some((
                        parse_len(t.first()?, fs, env),
                        parse_len(t.get(1)?, fs, env),
                    ))
                })
                .collect();
            (pts.len() >= 3).then_some(ClipShape::Polygon(pts))?
        }
        _ => return None,
    })
}

/// Gradient shakli.
#[derive(Clone, Debug, PartialEq)]
pub enum GradKind {
    /// Burchak (gradus; 0 — yuqoriga) yoki burchakka (`to top right`: x, y belgilari).
    Linear {
        angle: f32,
        corner: Option<(f32, f32)>,
    },
    /// `extent`: 0 farthest-corner, 1 closest-side, 2 closest-corner, 3 farthest-side;
    /// `size` — aniq radius(lar).
    Radial {
        circle: bool,
        extent: u8,
        size: Option<(Len, Len)>,
        pos: (Len, Len),
    },
    /// `from` — gradus.
    Conic { from: f32, pos: (Len, Len) },
}

/// CSS gradienti: to'xtashlar (rang, o'rin — gradient chizig'ida; konusda foiz = burilish).
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    pub kind: GradKind,
    pub stops: Vec<(Color, Option<Len>)>,
    pub repeat: bool,
}

impl Gradient {
    /// Birinchi va oxirgi rang.
    pub fn ends(&self) -> (Color, Color) {
        let first = self.stops.first().map_or(Color::TRANSPARENT, |s| s.0);
        let last = self.stops.last().map_or(first, |s| s.0);
        (first, last)
    }

    /// To'xtash o'rinlari (0..1, kamaymaydigan): `len` — gradient chizig'i uzunligi (px).
    pub fn positions(&self, len: f32) -> Vec<(f32, Color)> {
        let n = self.stops.len();
        let mut pos: Vec<Option<f32>> = self
            .stops
            .iter()
            .map(|(_, p)| p.and_then(|l| l.resolve(len)).map(|v| v / len.max(1e-6)))
            .collect();
        if n == 0 {
            return Vec::new();
        }
        if pos[0].is_none() {
            pos[0] = Some(0.0);
        }
        if pos[n - 1].is_none() {
            pos[n - 1] = Some(pos[..n - 1].iter().flatten().fold(1.0f32, |a, b| a.max(*b)));
        }
        // Kamaymaslik: har biri oldingisidan kichik bo'lmaydi.
        let mut max = f32::MIN;
        for p in pos.iter_mut().flatten() {
            max = max.max(*p);
            *p = max;
        }
        // Belgilanmaganlar — qo'shnilar orasida teng taqsimlanadi.
        let mut i = 0;
        while i < n {
            if pos[i].is_some() {
                i += 1;
                continue;
            }
            let a = i - 1;
            let mut z = i;
            while pos[z].is_none() {
                z += 1;
            }
            let (pa, pz) = (pos[a].unwrap_or(0.0), pos[z].unwrap_or(1.0));
            for (k, p) in pos.iter_mut().enumerate().take(z).skip(i) {
                *p = Some(pa + (pz - pa) * (k - a) as f32 / (z - a) as f32);
            }
            i = z;
        }
        pos.into_iter()
            .zip(&self.stops)
            .map(|(p, s)| (p.unwrap_or(0.0), s.0))
            .collect()
    }
}

/// `linear-gradient(...)` va boshqalar → `Gradient` (doiracha naqsh uchun `None`).
pub fn parse_any_gradient(v: &str, current: Color, fs: f32, env: Env) -> Option<Gradient> {
    let v = v.trim();
    let (name, rest) = v.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let repeat = name.starts_with("repeating-");
    let kind = name.trim_start_matches("repeating-");
    let parts = split_top(inner, b',');
    let mut stops = Vec::new();
    let pos_of = |t: &[String]| -> (Len, Len) {
        let word = |x: &str| match x {
            "left" | "top" => Some(Len::ZERO),
            "center" => Some(Len::Val { px: 0.0, pct: 50.0 }),
            "right" | "bottom" => Some(Len::Val {
                px: 0.0,
                pct: 100.0,
            }),
            _ => None,
        };
        let mut x = Len::Val { px: 0.0, pct: 50.0 };
        let mut y = x;
        for (i, w) in t.iter().enumerate() {
            match w.as_str() {
                "top" | "bottom" => y = word(w).unwrap_or(y),
                "left" | "right" => x = word(w).unwrap_or(x),
                "center" => {}
                _ => {
                    let l = parse_len(w, fs, env);
                    if i == 0 {
                        x = l;
                    } else {
                        y = l;
                    }
                }
            }
        }
        (x, y)
    };
    let mut first_is_config = false;
    let gkind = match kind {
        "linear-gradient" => {
            let head = parts.first()?.trim();
            let mut angle = 180.0;
            let mut corner = None;
            if let Some(dir) = head.strip_prefix("to ") {
                first_is_config = true;
                let words: Vec<&str> = dir.split_whitespace().collect();
                let sx = if words.contains(&"right") {
                    1.0
                } else if words.contains(&"left") {
                    -1.0
                } else {
                    0.0
                };
                let sy = if words.contains(&"top") {
                    1.0
                } else if words.contains(&"bottom") {
                    -1.0
                } else {
                    0.0
                };
                if sx != 0.0 && sy != 0.0 {
                    corner = Some((sx, sy));
                } else {
                    angle = match (sx as i32, sy as i32) {
                        (1, _) => 90.0,
                        (-1, _) => 270.0,
                        (_, 1) => 0.0,
                        _ => 180.0,
                    };
                }
            } else if let Some(a) = angle_deg(head) {
                first_is_config = true;
                angle = a;
            }
            GradKind::Linear { angle, corner }
        }
        "radial-gradient" => {
            let head = parts.first()?.trim();
            let looks_config = parse_color(tokens(head).first()?, current).is_none();
            let (shape, at) = match head.split_once("at ") {
                Some((a, b)) => (a.trim(), Some(b.trim())),
                None => (head, None),
            };
            let mut circle = false;
            let mut extent = 0;
            let mut size: Vec<Len> = Vec::new();
            if looks_config {
                first_is_config = true;
                for w in tokens(shape) {
                    match w.as_str() {
                        "circle" => circle = true,
                        "ellipse" => {}
                        "closest-side" => extent = 1,
                        "closest-corner" => extent = 2,
                        "farthest-side" => extent = 3,
                        "farthest-corner" => extent = 0,
                        _ => size.push(parse_len(&w, fs, env)),
                    }
                }
            }
            if size.len() == 1 {
                circle = true;
            }
            GradKind::Radial {
                circle,
                extent,
                size: size.first().map(|a| (*a, *size.get(1).unwrap_or(a))),
                pos: at.map_or(
                    (
                        Len::Val { px: 0.0, pct: 50.0 },
                        Len::Val { px: 0.0, pct: 50.0 },
                    ),
                    |a| pos_of(&tokens(a)),
                ),
            }
        }
        "conic-gradient" => {
            let head = parts.first()?.trim();
            let mut from = 0.0;
            let mut pos = (
                Len::Val { px: 0.0, pct: 50.0 },
                Len::Val { px: 0.0, pct: 50.0 },
            );
            if head.starts_with("from ") || head.starts_with("at ") {
                first_is_config = true;
                let (f, at) = match head.split_once("at ") {
                    Some((a, b)) => (a.trim(), Some(b.trim())),
                    None => (head, None),
                };
                if let Some(a) = f.strip_prefix("from ").and_then(|a| angle_deg(a.trim())) {
                    from = a;
                }
                if let Some(at) = at {
                    pos = pos_of(&tokens(at));
                }
            }
            GradKind::Conic { from, pos }
        }
        _ => return None,
    };
    let conic = matches!(gkind, GradKind::Conic { .. });
    for p in parts.iter().skip(usize::from(first_is_config)) {
        let t = tokens(p.trim());
        let Some(c) = t.first().and_then(|x| parse_color(x, current)) else {
            continue;
        };
        let at = |x: &String| -> Len {
            match angle_deg(x).filter(|_| conic) {
                Some(d) => Len::Val {
                    px: 0.0,
                    pct: d / 360.0 * 100.0,
                },
                None => parse_len(x, fs, env),
            }
        };
        match (t.get(1), t.get(2)) {
            (Some(a), Some(b)) => {
                stops.push((c, Some(at(a))));
                stops.push((c, Some(at(b))));
            }
            (Some(a), None) => stops.push((c, Some(at(a)))),
            _ => stops.push((c, None)),
        }
    }
    if stops.is_empty() {
        return None;
    }
    Some(Gradient {
        kind: gkind,
        stops,
        repeat,
    })
}

/// `45deg`, `0.25turn`, `1rad`, `100grad` → gradus.
fn angle_deg(v: &str) -> Option<f32> {
    let v = v.trim();
    let (n, k) = if let Some(x) = v.strip_suffix("deg") {
        (x, 1.0)
    } else if let Some(x) = v.strip_suffix("grad") {
        (x, 0.9)
    } else if let Some(x) = v.strip_suffix("rad") {
        (x, 180.0 / std::f32::consts::PI)
    } else {
        (v.strip_suffix("turn")?, 360.0)
    };
    n.trim().parse::<f32>().ok().map(|x| x * k)
}

/// `transform-origin: left top`, `30% 10px`, `center`, `right`…
fn origin(v: &str, fs: f32, env: Env) -> (Len, Len) {
    let half = Len::Val { px: 0.0, pct: 50.0 };
    let full = Len::Val {
        px: 0.0,
        pct: 100.0,
    };
    let (mut x, mut y) = (half, half);
    let mut lens = Vec::new();
    for t in tokens(v) {
        match t.as_str() {
            "left" => x = Len::ZERO,
            "right" => x = full,
            "top" => y = Len::ZERO,
            "bottom" => y = full,
            "center" => {}
            other => lens.push(parse_len(other, fs, env)),
        }
    }
    if let Some(a) = lens.first() {
        x = *a;
    }
    if let Some(b) = lens.get(1) {
        y = *b;
    }
    (x, y)
}

/// Eski oddiy naqsh: `radial-gradient(circle, #fff 9px, transparent 9.5px)` — doiracha.
fn is_dot(v: &str) -> bool {
    let Some(inner) = v.trim().strip_prefix("radial-gradient(") else {
        return false;
    };
    let parts = split_top(inner.trim_end_matches(')'), b',');
    parts.len() == 3
        && parts[0].trim() == "circle"
        && tokens(parts[1]).get(1).is_some_and(|x| x.ends_with("px"))
        && tokens(parts[2]).first().is_some_and(|x| x == "transparent")
}

/// Fon tasviri: SVG belgi (data-URL) yoki doiracha (`radial-gradient`).
#[derive(Clone, Debug, PartialEq)]
pub enum Image {
    Svg {
        path: String,
        view: f32,
        stroke: Option<(Color, f32)>,
        fill: Option<Color>,
    },
    Dot {
        color: Color,
        r: f32,
    },
    /// `url(rasm.png | .jpg | data:image/png;base64,…)`.
    Raster(RasterRef),
}

/// Ochilgan rasm (taqqoslash — ko'rsatkich bo'yicha).
#[derive(Clone)]
pub struct RasterRef(pub std::rc::Rc<crate::png::Image>);

impl PartialEq for RasterRef {
    fn eq(&self, o: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for RasterRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Raster({}x{})", self.0.w, self.0.h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
    pub inset: bool,
}

#[derive(Clone, Debug)]
pub struct Style {
    pub display: Display,
    pub position: Position,
    pub row: bool,
    pub reverse: bool,
    pub wrap: bool,
    pub align_items: Align,
    pub align_self: Align,
    pub justify: Align,
    /// `align-content`: ko'p qatorli flex qatorlari kesishma o'qda (`Stretch` — normal).
    pub align_content: Align,
    pub grow: f32,
    pub shrink: f32,
    pub basis: Len,
    pub row_gap: f32,
    pub col_gap: f32,
    /// `column-gap` berilmagan (`normal`): ko'p ustunda 1em.
    pub col_gap_normal: bool,
    /// Ko'p ustunli blok: `column-count` (0 — auto) va `column-width`.
    pub columns: (u16, Option<f32>),
    /// `column-span: all` — ko'p ustunli konteynerda barcha ustunlar bo'ylab.
    pub column_span: bool,
    /// `column-rule`: qalinlik va rang (ustunlar orasidagi chiziq).
    pub column_rule: Option<(f32, Color)>,
    pub width: Len,
    pub height: Len,
    pub min_w: Len,
    pub min_h: Len,
    pub max_w: Len,
    pub max_h: Len,
    pub margin: [Len; 4],
    pub padding: [Len; 4],
    pub border: [f32; 4],
    pub border_color: Color,
    /// Har tomon rangi (yuqori, o'ng, past, chap); hammasi bir xil bo'lsa — `border_color`.
    pub border_colors: [Color; 4],
    pub radius: [f32; 4],
    pub inset: [Len; 4],
    pub z: i32,
    pub bg: Color,
    pub bg_image: Option<Image>,
    pub bg_size: Option<(f32, f32)>,
    /// `background-size: cover` (1) / `contain` (2); 0 — o'lcham yoki tabiiy.
    pub bg_fit: u8,
    /// `background-repeat` (rastr rasmlar uchun): 1-bit — x, 2-bit — y.
    pub bg_repeat: u8,
    /// `background-clip: text`: fon faqat avlodlar matni ichida ko'rinadi.
    pub bg_clip_text: bool,
    /// `border-image` (gradient manba): chegara maydoni shu gradient bilan to'ldiriladi.
    pub border_image: Option<std::rc::Rc<Gradient>>,
    /// `background-clip`: 0 border-box, 1 padding-box, 2 content-box.
    pub bg_clip_box: u8,
    /// `background-origin`: 0 border-box (standart), 1 padding-box, 2 content-box.
    pub bg_origin: u8,
    /// Qo'shimcha gradient qatlamlari (`background-image: a, b, c`): `gradient` — eng
    /// ustidagisi, bular — uning ostida (yuqoridan pastga tartibda).
    pub bg_layers: Option<Rc<[Rc<Gradient>]>>,
    /// `background-blend-mode` (qatlamlar tartibida, yuqoridan): har qatlam pastdagilar bilan.
    pub bg_blend: Option<Rc<[u8]>>,
    /// Ko'p qatlamli `background`: rang gradientlar ostida chiziladi.
    pub bg_under: bool,
    /// `background-attachment: fixed` — fon ko'rinish oynasiga bog'langan.
    pub bg_fixed: bool,
    /// `-webkit-text-fill-color` (meros): harflar shu rang bilan to'ldiriladi.
    pub text_fill: Option<Color>,
    pub bg_pos: (Len, Len),
    pub mask: Option<Image>,
    /// `mask-size` (px) va `mask-position`; berilmasa — kvadrat, markazda.
    pub mask_size: Option<(f32, f32)>,
    pub mask_pos: Option<(Len, Len)>,
    /// `mask-repeat: repeat` (1-bit — x, 2-bit — y).
    pub mask_repeat: u8,
    pub shadows: Vec<Shadow>,
    pub outline: Option<(f32, Color, f32)>,
    /// `outline-style`: 0 solid, 1 dashed, 2 dotted, 3 double.
    pub outline_style: u8,
    pub opacity: f32,
    /// `backdrop-filter: blur(..)` — orqadagi tasvir xiraligi (px).
    pub backdrop_blur: f32,
    /// `backdrop-filter: saturate(..)` (1 — o'zgarishsiz).
    pub backdrop_saturate: f32,
    /// `resize: vertical | both` — balandligini sudrab o'zgartirish mumkin.
    pub resize_y: bool,
    pub overflow_clip: bool,
    /// `float`: 0 — yo'q, 1 — chap, 2 — o'ng.
    pub float: u8,
    /// `clear`: bit 1 — chap, bit 2 — o'ng.
    pub clear: u8,
    /// `display: flow-root` — floatlarni o'z ichiga oladigan blok (yangi BFC).
    pub flow_root: bool,
    pub scroll: bool,
    /// `overflow-x: auto | scroll` — gorizontal aylanadi.
    pub scroll_x: bool,
    /// `scrollbar-width: none`.
    pub no_scrollbar: bool,
    /// `scroll-snap-type`: 1-bit — x, 2-bit — y; 4-bit — `mandatory`.
    pub snap: u8,
    /// `scroll-snap-align`: 0 yo'q, 1 start, 2 center, 3 end.
    pub snap_align: u8,
    /// `position: sticky` (joylashuvi `relative` kabi, chizishda yopishadi).
    pub sticky: bool,
    pub hidden: bool,
    pub pointer_events: bool,
    /// Meros qilinadi.
    pub cursor: Cursor,
    pub object_fit: Fit,
    /// `object-position` (standart — markaz).
    pub object_pos: (Len, Len),
    pub box_sizing_border: bool,
    // ── Meros qilinadiganlar ──
    pub color: Color,
    pub font_size: f32,
    pub weight: u16,
    pub line_height: f32,
    /// `line-height: normal` yoki birliksiz son: meros qilinganda bolaning shrift
    /// o'lchamiga ko'paytiriladi (px qiymat esa o'zgarmay meros qilinadi).
    pub lh_factor: Option<f32>,
    pub letter_spacing: f32,
    /// `word-spacing`: bo'shliqlarga qo'shimcha kenglik (px, meros).
    pub word_spacing: f32,
    /// `text-indent`: blok birinchi qatorining chekinishi (meros).
    pub indent: Len,
    /// `text-align: justify` (oxirgi qatordan tashqari ikki chetga tekislash; meros).
    pub text_justify: bool,
    /// `text-wrap: balance` — qatorlar teng uzunlikda.
    pub wrap_balance: bool,
    /// `text-wrap: pretty` — oxirgi qatorda yolg'iz so'z qolmaydi (meros).
    pub wrap_pretty: bool,
    /// `hyphens`: 0 — none, 1 — manual (`&shy;`), 2 — auto (manual kabi).
    pub hyphens: u8,
    /// `word-break: break-all` / `line-break: anywhere`: istalgan harf orasida uziladi.
    pub break_all: bool,
    /// `tab-size` (bo'shliqlar soni).
    pub tab_size: u8,
    /// `text-align-last`: 0 auto, 1 start, 2 end, 3 left, 4 right, 5 center, 6 justify.
    pub align_last: u8,
    /// `vertical-align: super/sub/<uzunlik>` — elementning o'z siljishi (px, yuqoriga).
    pub raise: f32,
    /// Matn tayanch chizig'ining umumiy siljishi: inline ajdodlar `raise`lari yig'indisi.
    pub shift: f32,
    pub text_align: Align,
    /// `direction: rtl` (yoki `dir="rtl"`): matn o'ngdan, flex qatori teskari.
    pub rtl: bool,
    pub nowrap: bool,
    /// `white-space`: 0 — normal, 1 — pre-line, 2 — pre-wrap, 3 — pre (meros qilinadi).
    pub ws: u8,
    pub ellipsis: bool,
    /// `-webkit-line-clamp`: shuncha qatordan keyin `…` bilan kesiladi (0 — yo'q).
    pub line_clamp: u16,
    /// `initial-letter: N` (`::first-letter` da): harf N qatorga cho'kadi.
    pub initial_letter: f32,
    /// `content-visibility: hidden` — ichki tarkib chizilmaydi va joy olmaydi.
    pub content_hidden: bool,
    /// `contain-intrinsic-size`: tarkibi yashirin elementning (en, bo'y) o'rinbosari.
    pub intrinsic: Option<(Len, Len)>,
    /// `overscroll-behavior: contain | none` — aylantirish otaga o'tmaydi.
    pub overscroll_contain: bool,
    /// `text-box-trim`: 1 — tepa (cap), 2 — past (alphabetic), 3 — ikkalasi.
    pub text_trim: u8,
    /// `shape-outside: circle() | ellipse()` (float uchun).
    pub shape_round: bool,
    /// `corner-shape`: 0 round, 1 bevel, 2 notch, 3 scoop, 4 squircle, 5 square.
    pub corner_shape: u8,
    /// `box-decoration-break: clone` — qatorlarga bo'lingan inline quti har bo'lakda to'liq.
    pub deco_clone: bool,
    /// `counter-reset` (0) / `counter-set` (1) / `counter-increment` (2) amallari.
    pub counters: Option<Rc<[CounterOp]>>,
    /// `text-decoration-line` bitlari: [`UNDERLINE`], [`OVERLINE`], [`LINE_THROUGH`].
    pub deco: u8,
    /// `text-decoration-thickness` (0 — shrift o'lchamidan).
    pub deco_thick: f32,
    /// `-webkit-text-stroke`: qalinlik va rang (`None` — `currentColor`).
    pub text_stroke: (f32, Option<Color>),
    /// `text-emphasis`: belgi, rang (`None` — matn rangi), pastda (`under`).
    pub emphasis: Option<Rc<(String, Option<Color>, bool)>>,
    /// `break-inside: avoid` — ustunlar orasida bo'linmaydi.
    pub break_avoid: bool,
    /// `break-before: column` / `break-after: column` — majburiy ustun uzilishi.
    pub break_before: bool,
    pub break_after: bool,
    /// `field-sizing: content` — matn maydoni kontentiga qarab o'lchanadi.
    pub field_content: bool,
    /// `anchor-name: --nom` — shu element langar (anchor) sifatida.
    pub anchor_name: Option<Rc<str>>,
    /// `position-anchor: --nom` — `anchor()` / `position-area` uchun standart langar.
    pub position_anchor: Option<Rc<str>>,
    /// `top: anchor(bottom)` kabi chekinishlar (yuqori, o'ng, past, chap).
    pub anchor_insets: Option<Rc<[Option<AnchorRef>; 4]>>,
    /// `position-area`: (qator: 0 yo'q, 1 top, 2 center, 3 bottom;
    /// ustun: 0 yo'q, 1 left, 2 center, 3 right, 4 span-right, 5 span-left).
    pub position_area: (u8, u8),
    /// `position-try-fallbacks`: 1-bit — flip-block, 2-bit — flip-inline.
    pub position_try: u8,
    /// `width/height: anchor-size(--a width)`: (langar nomi, o'lchami — 0 eni, 1 bo'yi) har o'q uchun.
    pub anchor_size: Option<Rc<[AnchorSize; 2]>>,
    /// Samarali `zoom` (meros, ko'paytiriladi).
    pub zoom: f32,
    /// `image-rendering: pixelated | crisp-edges` — eng yaqin piksel (meros).
    pub pixelated: bool,
    /// `hanging-punctuation: first` — ochuvchi tinish belgisi chetdan tashqarida (meros).
    pub hang_first: bool,
    /// `interpolate-size: allow-keywords` — `height: auto` ga/dan o'tish (meros).
    pub interp_size: bool,
    /// `font-variant-numeric: tabular-nums` (meros).
    pub tabular_nums: bool,
    /// `font-kerning: none` (meros).
    pub no_kern: bool,
    /// `text-underline-position: under` — tagchiziq pastki osma harflardan pastda (meros).
    pub underline_under: bool,
    /// `list-style-image: url(...)` — marker o'rnida rasm (meros).
    pub list_image: Option<Image>,
    /// `quotes`: darajalar bo'yicha (ochuvchi, yopuvchi) juftlar; `None` — standart.
    pub quotes: Option<Rc<[(String, String)]>>,
    /// `font-variant-caps`: 1 — small-caps, 2 — all-small-caps.
    pub small_caps: u8,
    /// `text-underline-offset` (`None` — avtomatik).
    pub deco_offset: Option<f32>,
    /// `list-style-position: inside` — marker matn qatorining boshida.
    pub list_inside: bool,
    /// `scrollbar-color`: tutqich va trek ranglari (meros).
    pub bar_colors: Option<(Color, Color)>,
    /// `scrollbar-width: thin`.
    pub thin_scrollbar: bool,
    /// `text-decoration-style`: 0 solid, 1 double, 2 dotted, 3 dashed, 4 wavy.
    pub deco_style: u8,
    /// `text-decoration-color` (`None` — `currentColor`).
    pub deco_color: Option<Color>,
    /// `text-transform`: 0 — yo'q, 1 — uppercase, 2 — lowercase, 3 — capitalize.
    pub upper: u8,
    /// `font-style: italic/oblique` (sintetik qiyalik).
    pub italic: bool,
    /// `font-family`: [`crate::font::SANS`], `MONO` yoki `SERIF` (meros qilinadi).
    pub family: u8,
    /// `text-shadow` (birinchisi; meros qilinadi).
    pub text_shadow: Option<Shadow>,
    /// `accent-color` (checkbox, radio, slayder; meros qilinadi).
    pub accent: Option<Color>,
    /// `caret-color` (meros qilinadi).
    pub caret: Option<Color>,
    /// `appearance: none` — brauzer ko'rinishi o'chiq (o'zimiz bezaymiz).
    pub appearance_none: bool,
    /// `list-style-type`: 0 — none, 1 — disc, 2 — circle, 3 — square, 4 — decimal (meros qilinadi).
    pub list_style: u8,
    /// `border-style`: 0 — solid, 1 — dashed, 2 — dotted.
    pub border_style: u8,
    /// `border-radius` foizlarda (0..1, qutining kichik tomonidan) — layout'da px'ga aylanadi.
    pub radius_pct: [f32; 4],
    /// `radius_pct` bilan birga: CSS'dagi px qismi (`calc(50% + 2px)` kabi).
    pub radius_px: [f32; 4],
    /// `ul`/`ol` ichidamiz (ichma-ich ro'yxat markeri uchun; meros qilinadi).
    pub in_list: bool,
    /// `filter`: rang matritsasi (3×4, sRGB 0..1) va shaffoflik ko'paytuvchisi.
    pub filter: Option<Filter>,
    /// `mix-blend-mode` (0 — normal; raqamlar [`crate::raster::Canvas::blend_mode`] da).
    pub blend: u8,
    /// `clip-path`: element (bolalari bilan) shu shakl ichida chiziladi.
    pub clip_path: Option<std::rc::Rc<ClipShape>>,
    /// `user-select: none` — sahifa matnini belgilab bo'lmaydi (meros qilinadi).
    pub no_select: bool,
    pub visible: bool,
    pub vars: Rc<HashMap<String, String>>,
    /// `display: grid` — hozircha bitta ustunli flex sifatida.
    pub grid: bool,
    /// `grid-template-columns: subgrid` — ustunlar ota grid treklaridan.
    pub subgrid_cols: bool,
    /// `<ruby>` qutisi: tayanch chizig'i oxirgi (asosiy matn) qatoridan.
    pub ruby: bool,
    /// `grid-template-columns` (bo'sh — bitta ustun).
    pub grid_cols: Rc<Vec<Track>>,
    /// `repeat(auto-fill, …)` = 1, `repeat(auto-fit, …)` = 2.
    pub grid_fill: u8,
    /// `grid-auto-flow: dense` — avtomatik elementlar oldingi bo'sh kataklarni to'ldiradi.
    pub grid_dense: bool,
    /// `grid-auto-flow: column` — avtomatik elementlar ustun bo'yicha, yangi ustunlar qo'shiladi.
    pub grid_col_flow: bool,
    /// `grid-auto-columns` (yashirin ustunlar uchun).
    pub grid_auto_cols: Option<Track>,
    /// `grid-column`: boshlanish, tugash chizig'i (manfiy — oxiridan), span.
    pub grid_col: (i16, i16, u16),
    /// `grid-template-rows` va `grid-auto-rows` (yashirin qatorlar uchun; bo'sh — `auto`).
    pub grid_rows: Rc<Vec<Track>>,
    pub grid_auto_rows: Option<Track>,
    /// `grid-row`: boshlanish, tugash chizig'i, span.
    pub grid_row: (i16, i16, u16),
    /// `grid-template-areas`: qatorlar bo'yicha hudud nomlari (`.` — bo'sh).
    pub grid_areas: Rc<Vec<Vec<String>>>,
    /// `grid-area: nom`.
    pub grid_area: Option<Rc<str>>,
    pub justify_self: Align,
    /// Flex/grid elementi tartibi.
    pub order: i32,
    /// `aspect-ratio`: eni / bo'yi.
    pub aspect: Option<f32>,
    /// `inline-block` / `inline-flex` / `inline-grid`: kenglik kontentdan,
    /// blok ichida qo'shnilari bilan bir qatorga teriladi.
    pub inline_block: bool,
    /// Jadval roli: 0 — yo'q, 1 — table, 2 — qatorlar guruhi, 3 — qator, 4 — katak.
    pub table: u8,
    /// `table-layout: fixed` — ustunlar eni birinchi qatordan, kontent o'lchanmaydi.
    pub table_fixed: bool,
    /// `container-type`: 0 normal, 1 inline-size, 2 size.
    pub container_type: u8,
    /// `container-name` (bo'sh — nomsiz).
    pub container_names: Rc<Vec<String>>,
    /// `width: fit-content | max-content` (1, 2) yoki `min-content` (3).
    pub width_fit: u8,
    /// `scroll-margin-top` (`#id` va snap — element tepasidan shuncha oldin to'xtaydi).
    pub scroll_margin_top: f32,
    /// `scroll-padding-top` (aylanuvchi konteynerda: yopishqoq sarlavha balandligi kabi).
    pub scroll_padding_top: f32,
    /// `border-spacing` (jadval; `border-collapse: collapse` — 0).
    pub border_spacing: f32,
    /// `vertical-align` (matn ichidagi atomlar uchun): 0 — baseline, 1 — middle.
    pub valign: u8,
    pub place_items: Option<Align>,
    /// Fon gradienti (`linear-`, `radial-`, `conic-`, `repeating-…`).
    pub gradient: Option<std::rc::Rc<Gradient>>,
    /// `transform: translate(...)` — foizlar elementning o'z o'lchamidan.
    pub translate: (Len, Len),
    /// `transform: scale(...)` — element markaziga nisbatan (x, y).
    pub scale: (f32, f32),
    /// `transform: rotate(...)` — gradusda, soat yo'nalishida.
    pub rotate: f32,
    /// `transform: skew(...)` — gradusda (x, y).
    pub skew: (f32, f32),
    /// `transform-origin` (standart — markaz).
    pub origin: (Len, Len),
    pub animation: Option<crate::anim::AnimSpec>,
    /// Ro'yxatdagi keyingi animatsiyalar (`animation: a 1s, b 2s`).
    pub more_anims: Option<Rc<[crate::anim::AnimSpec]>>,
    pub transitions: Vec<crate::anim::TransSpec>,
}

impl Style {
    /// `rotate` va `skew` birgalikda: 2×2 matritsa `[a, b, c, d]` —
    /// `(x, y) → (a·x + b·y, c·x + d·y)`. O'zgarish bo'lmasa — `None`.
    pub fn linear(&self) -> Option<[f32; 4]> {
        let rot = self.rotate.rem_euclid(360.0);
        let (kx, ky) = self.skew;
        if (rot.abs() < 0.01 || (rot - 360.0).abs() < 0.01) && kx == 0.0 && ky == 0.0 {
            return None;
        }
        let (sin, cos) = self.rotate.to_radians().sin_cos();
        let (tx, ty) = (kx.to_radians().tan(), ky.to_radians().tan());
        // R · K, K = [1, tx; ty, 1].
        Some([
            cos - sin * ty,
            cos * tx - sin,
            sin + cos * ty,
            sin * tx + cos,
        ])
    }

    /// Hujjat ildizi uchun boshlang'ich qiymatlar.
    pub fn initial() -> Style {
        Style {
            display: Display::Inline,
            position: Position::Static,
            row: true,
            reverse: false,
            wrap: false,
            align_items: Align::Stretch,
            align_self: Align::Auto,
            justify: Align::Start,
            grow: 0.0,
            shrink: 1.0,
            basis: Len::Auto,
            row_gap: 0.0,
            col_gap: 0.0,
            col_gap_normal: true,
            columns: (0, None),
            column_span: false,
            column_rule: None,
            width: Len::Auto,
            height: Len::Auto,
            min_w: Len::Auto,
            min_h: Len::Auto,
            max_w: Len::Auto,
            max_h: Len::Auto,
            margin: [Len::ZERO; 4],
            padding: [Len::ZERO; 4],
            border: [0.0; 4],
            border_color: Color::TRANSPARENT,
            border_colors: [Color::TRANSPARENT; 4],
            radius: [0.0; 4],
            inset: [Len::Auto; 4],
            z: 0,
            bg: Color::TRANSPARENT,
            bg_image: None,
            bg_size: None,
            bg_fit: 0,
            bg_repeat: 3,
            bg_clip_text: false,
            bg_clip_box: 0,
            border_image: None,
            bg_origin: 0,
            bg_fixed: false,
            bg_layers: None,
            bg_under: false,
            bg_blend: None,
            text_fill: None,
            bg_pos: (
                Len::Val { px: 0.0, pct: 50.0 },
                Len::Val { px: 0.0, pct: 50.0 },
            ),
            mask: None,
            shadows: Vec::new(),
            outline: None,
            outline_style: 0,
            opacity: 1.0,
            backdrop_blur: 0.0,
            backdrop_saturate: 1.0,
            resize_y: false,
            overflow_clip: false,
            scroll: false,
            scroll_x: false,
            no_scrollbar: false,
            snap: 0,
            snap_align: 0,
            sticky: false,
            hidden: false,
            pointer_events: true,
            cursor: Cursor::Auto,
            object_fit: Fit::Fill,
            object_pos: (
                Len::Val { px: 0.0, pct: 50.0 },
                Len::Val { px: 0.0, pct: 50.0 },
            ),
            box_sizing_border: true,
            color: Color::BLACK,
            font_size: 16.0,
            weight: 400,
            line_height: 1.2 * 16.0,
            lh_factor: Some(1.2),
            letter_spacing: 0.0,
            word_spacing: 0.0,
            indent: Len::ZERO,
            text_justify: false,
            raise: 0.0,
            shift: 0.0,
            text_align: Align::Start,
            rtl: false,
            nowrap: false,
            ws: 0,
            ellipsis: false,
            float: 0,
            clear: 0,
            flow_root: false,
            wrap_balance: false,
            wrap_pretty: false,
            hyphens: 1,
            break_all: false,
            tab_size: 8,
            align_last: 0,
            blend: 0,
            table_fixed: false,
            scroll_margin_top: 0.0,
            scroll_padding_top: 0.0,
            width_fit: 0,
            align_content: Align::Stretch,
            grid_dense: false,
            grid_col_flow: false,
            grid_auto_cols: None,
            container_type: 0,
            container_names: Rc::default(),
            line_clamp: 0,
            initial_letter: 0.0,
            content_hidden: false,
            intrinsic: None,
            overscroll_contain: false,
            text_trim: 0,
            shape_round: false,
            corner_shape: 0,
            subgrid_cols: false,
            ruby: false,
            deco_clone: false,
            mask_size: None,
            mask_pos: None,
            mask_repeat: 0,
            counters: None,
            deco: 0,
            deco_thick: 0.0,
            deco_offset: None,
            small_caps: 0,
            quotes: None,
            list_image: None,
            pixelated: false,
            hang_first: false,
            interp_size: false,
            tabular_nums: false,
            no_kern: false,
            underline_under: false,
            field_content: false,
            break_avoid: false,
            break_before: false,
            break_after: false,
            anchor_name: None,
            position_anchor: None,
            anchor_insets: None,
            position_area: (0, 0),
            position_try: 0,
            anchor_size: None,
            zoom: 1.0,
            emphasis: None,
            text_stroke: (0.0, None),
            list_inside: false,
            bar_colors: None,
            thin_scrollbar: false,
            deco_style: 0,
            deco_color: None,
            upper: 0,
            italic: false,
            family: 0,
            text_shadow: None,
            accent: None,
            caret: None,
            appearance_none: false,
            list_style: 1,
            border_style: 0,
            radius_pct: [0.0; 4],
            radius_px: [0.0; 4],
            in_list: false,
            filter: None,
            clip_path: None,
            no_select: false,
            visible: true,
            vars: Rc::new(HashMap::new()),
            grid: false,
            grid_cols: Rc::new(Vec::new()),
            grid_fill: 0,
            grid_col: (0, 0, 1),
            grid_rows: Rc::new(Vec::new()),
            grid_auto_rows: None,
            grid_row: (0, 0, 1),
            grid_areas: Rc::new(Vec::new()),
            grid_area: None,
            justify_self: Align::Auto,
            order: 0,
            aspect: None,
            inline_block: false,
            table: 0,
            border_spacing: 0.0,
            valign: 0,
            place_items: None,
            gradient: None,
            translate: (Len::ZERO, Len::ZERO),
            scale: (1.0, 1.0),
            rotate: 0.0,
            skew: (0.0, 0.0),
            origin: (
                Len::Val { px: 0.0, pct: 50.0 },
                Len::Val { px: 0.0, pct: 50.0 },
            ),
            animation: None,
            more_anims: None,
            transitions: Vec::new(),
        }
    }

    /// Matnning jismoniy tekislanishi: `Start` (chap), `Center` yoki `End` (o'ng).
    pub fn text_align_x(&self) -> Align {
        match (self.text_align, self.rtl) {
            (Align::Center, _) => Align::Center,
            (Align::Left, _) | (Align::Start, false) | (Align::End, true) => Align::Start,
            _ => Align::End,
        }
    }

    /// Boshqaruv elementlari rangi (`accent-color`, bo'lmasa — brauzerdagi ko'k).
    pub fn accent_color(&self) -> Color {
        self.accent.unwrap_or(Color::rgb(0, 117, 255))
    }

    /// Shrift tanlovi: oila va qalinlik.
    /// Ko'rinadigan tomonlar turli rangdami: `Some(ranglar)` — tomonma-tomon chiziladi.
    pub fn side_colors(&self) -> Option<[Color; 4]> {
        let mut seen: Option<Color> = None;
        for i in 0..4 {
            if self.border[i] <= 0.0 {
                continue;
            }
            let c = self.border_colors[i];
            match seen {
                None => seen = Some(c),
                Some(p) if p != c => return Some(self.border_colors),
                _ => {}
            }
        }
        None
    }

    pub fn face(&self) -> crate::font::FaceId {
        crate::font::FaceId {
            bold: self.bold(),
            family: self.family,
            tabular: self.tabular_nums,
            no_kern: self.no_kern,
        }
    }

    pub fn bold(&self) -> bool {
        self.weight >= 600
    }

    pub fn is_flex(&self) -> bool {
        self.display == Display::Flex
    }

    pub fn out_of_flow(&self) -> bool {
        matches!(self.position, Position::Absolute | Position::Fixed)
    }
}

/// O'lchov muhiti: `rem`, `vh`, `vw` uchun.
#[derive(Clone, Copy)]
pub struct Env {
    pub root_font: f32,
    pub vw: f32,
    pub vh: f32,
    /// Eng yaqin konteynerning kontent o'lchami (`cqw`/`cqh`); yo'q bo'lsa — viewport.
    pub cq: (f32, f32),
    /// Joriy `zoom` (ota-bobolar ko'paytmasi): mutlaq uzunliklar shunga ko'paytiriladi.
    pub zoom: f32,
}

pub const UNDERLINE: u8 = 1;
pub const OVERLINE: u8 = 2;
pub const LINE_THROUGH: u8 = 4;

fn deco_lines(v: &str) -> u8 {
    v.split_whitespace().fold(0, |m, t| match t {
        "underline" => m | UNDERLINE,
        "overline" => m | OVERLINE,
        "line-through" => m | LINE_THROUGH,
        _ => m,
    })
}

fn deco_style(v: &str) -> Option<u8> {
    Some(match v {
        "solid" => 0,
        "double" => 1,
        "dotted" => 2,
        "dashed" => 3,
        "wavy" => 4,
        _ => return None,
    })
}

/// Tegdan kelib chiqadigan standart `display` (brauzerdagi UA uslublari o'rnida).
fn default_display(tag: &str) -> Display {
    match tag {
        "span" | "a" | "strong" | "em" | "b" | "i" | "u" | "s" | "ins" | "del" | "strike"
        | "cite" | "var" | "dfn" | "mark" | "abbr" | "kbd" | "samp" | "q" | "time" | "data"
        | "sub" | "sup" | "label" | "small" | "code" | "button" | "input" | "select"
        | "textarea" | "img" | "svg" | "progress" | "meter" | "ruby" | "rt" => Display::Inline,
        "nur-r" => Display::Contents,
        "head" | "style" | "script" | "title" | "meta" | "option" | "template" | "rp" => {
            Display::None
        }
        _ => Display::Block,
    }
}

/// Elementning hisoblangan uslubi.
pub fn compute(
    tag: &str,
    decls: &[Decl],
    inline: &[(String, String)],
    parent: &Style,
    env: Env,
) -> Style {
    let mut s = Style {
        display: default_display(tag),
        color: parent.color,
        font_size: parent.font_size,
        weight: parent.weight,
        line_height: parent.line_height,
        lh_factor: parent.lh_factor,
        letter_spacing: parent.letter_spacing,
        word_spacing: parent.word_spacing,
        indent: parent.indent,
        text_justify: parent.text_justify,
        text_align: parent.text_align,
        wrap_balance: parent.wrap_balance,
        wrap_pretty: parent.wrap_pretty,
        hyphens: parent.hyphens,
        break_all: parent.break_all,
        tab_size: parent.tab_size,
        align_last: parent.align_last,
        rtl: parent.rtl,
        nowrap: parent.nowrap,
        ws: parent.ws,
        deco: parent.deco,
        deco_thick: parent.deco_thick,
        deco_offset: parent.deco_offset,
        small_caps: parent.small_caps,
        quotes: parent.quotes.clone(),
        list_image: parent.list_image.clone(),
        pixelated: parent.pixelated,
        hang_first: parent.hang_first,
        interp_size: parent.interp_size,
        tabular_nums: parent.tabular_nums,
        no_kern: parent.no_kern,
        underline_under: parent.underline_under,
        zoom: parent.zoom,
        emphasis: parent.emphasis.clone(),
        text_stroke: parent.text_stroke,
        list_inside: parent.list_inside,
        bar_colors: parent.bar_colors,
        thin_scrollbar: parent.thin_scrollbar,
        deco_style: parent.deco_style,
        deco_color: parent.deco_color,
        upper: parent.upper,
        italic: parent.italic,
        family: parent.family,
        text_shadow: parent.text_shadow,
        accent: parent.accent,
        caret: parent.caret,
        list_style: parent.list_style,
        in_list: parent.in_list,
        no_select: parent.no_select,
        visible: parent.visible,
        vars: parent.vars.clone(),
        pointer_events: parent.pointer_events,
        cursor: parent.cursor,
        text_fill: parent.text_fill,
        ..Style::initial()
    };
    // UA uslublari: brauzer beradigan standart ko'rinishlar.
    match tag {
        "strong" | "b" => s.weight = 700,
        "table" => {
            s.table = 1;
            s.border_spacing = 2.0;
        }
        "thead" | "tbody" | "tfoot" => s.table = 2,
        "caption" => {
            s.table = 5;
            s.text_align = Align::Center;
        }
        "tr" => s.table = 3,
        "td" | "th" => {
            s.table = 4;
            s.padding = [Len::px(1.0); 4];
            s.valign = 1;
            if tag == "th" {
                s.weight = 700;
                s.text_align = Align::Center;
            }
        }
        "u" | "ins" => s.deco |= UNDERLINE,
        "em" | "i" | "cite" | "var" | "dfn" => s.italic = true,
        "code" | "kbd" | "samp" | "pre" | "tt" => {
            s.family = crate::font::MONO;
            // Brauzer: monospace matn biroz kichikroq (13/16).
            s.font_size = parent.font_size * 0.8125;
            if tag == "pre" {
                s.ws = 3;
                s.nowrap = true;
                s.margin[0] = Len::px(parent.font_size);
                s.margin[2] = Len::px(parent.font_size);
            }
        }
        "blockquote" => {
            s.margin = [
                Len::px(parent.font_size),
                Len::px(40.0),
                Len::px(parent.font_size),
                Len::px(40.0),
            ];
        }
        "hr" => {
            s.margin[0] = Len::px(parent.font_size / 2.0);
            s.margin[2] = Len::px(parent.font_size / 2.0);
            s.border = [1.0; 4];
            s.border_color = Color::rgb(192, 192, 192);
        }
        "sub" | "sup" => {
            s.font_size = parent.font_size / 1.2;
            s.raise = if tag == "sup" {
                parent.font_size / 3.0 + 1.0
            } else {
                -(parent.font_size / 5.0 + 1.0)
            };
        }
        "small" => s.font_size = parent.font_size / 1.2,
        "mark" => {
            s.bg = Color::rgb(255, 255, 0);
            s.color = Color::BLACK;
        }
        "s" | "del" | "strike" => s.deco |= LINE_THROUGH,
        "h1" => {
            s.font_size = parent.font_size * 2.0;
            s.weight = 700;
        }
        "h2" => {
            s.font_size = parent.font_size * 1.5;
            s.weight = 700;
        }
        "h3" | "h4" | "h5" | "h6" => {
            s.font_size = parent.font_size
                * match tag {
                    "h3" => 1.17,
                    "h4" => 1.0,
                    "h5" => 0.83,
                    _ => 0.67,
                };
            s.weight = 700;
        }
        "button" | "input" | "select" | "textarea" => {
            s.padding = [Len::px(2.0), Len::px(6.0), Len::px(2.0), Len::px(6.0)];
            s.border = [1.0; 4];
            s.border_color = Color::rgb(118, 118, 118);
            s.bg = Color::rgb(240, 240, 240);
            s.font_size = 13.333;
            s.color = Color::BLACK;
        }
        "ul" | "ol" | "menu" => {
            s.padding[3] = Len::px(40.0);
            s.list_style = match tag {
                "ol" => 4,
                // Ichma-ich `ul` — aylana.
                _ if parent.list_style == 1 && parent.in_list => 2,
                _ => 1,
            };
            if !parent.in_list {
                s.margin[0] = Len::px(parent.font_size);
                s.margin[2] = Len::px(parent.font_size);
            }
            s.in_list = true;
        }
        "p" => {
            s.margin[0] = Len::px(parent.font_size);
            s.margin[2] = Len::px(parent.font_size);
        }
        "dl" => {
            s.margin[0] = Len::px(parent.font_size);
            s.margin[2] = Len::px(parent.font_size);
        }
        "dd" => s.margin[3] = Len::px(40.0),
        "address" => s.italic = true,
        "center" => s.text_align = Align::Center,
        "fieldset" => {
            s.margin[1] = Len::px(2.0);
            s.margin[3] = Len::px(2.0);
            let em = parent.font_size;
            s.padding = [
                Len::px(0.35 * em),
                Len::px(0.75 * em),
                Len::px(0.625 * em),
                Len::px(0.75 * em),
            ];
            s.border = [2.0; 4];
            s.border_color = Color::rgb(192, 192, 192);
        }
        "legend" => {
            s.padding[1] = Len::px(2.0);
            s.padding[3] = Len::px(2.0);
        }
        "dialog" => {
            // Ochiq `<dialog>`: o'rtada, chegarali oq quti (brauzer UA uslubi).
            s.position = Position::Absolute;
            s.inset[1] = Len::px(0.0);
            s.inset[3] = Len::px(0.0);
            s.margin[1] = Len::Auto;
            s.margin[3] = Len::Auto;
            s.width_fit = 1;
            s.border = [3.0; 4];
            s.border_color = Color::BLACK;
            s.padding = [Len::px(parent.font_size); 4];
            s.bg = Color::WHITE;
            s.color = Color::BLACK;
        }
        "figure" => {
            s.margin = [Len::px(40.0); 4];
            s.margin[0] = Len::px(16.0);
            s.margin[2] = Len::px(16.0);
        }
        _ => {}
    }
    if tag == "input" || tag == "select" {
        s.display = Display::Inline;
    }
    // `@property`: meros qilinmaydiganlar — boshlang'ich qiymatga; berilmaganlar — boshlang'ich.
    PROPS.with_borrow(|regs| {
        if regs.is_empty() {
            return;
        }
        let mut vars: Option<HashMap<String, String>> = None;
        for (name, init, inherits) in regs.iter() {
            let cur = s.vars.get(name);
            if (!inherits && cur != Some(init)) || cur.is_none() {
                vars.get_or_insert_with(|| (*s.vars).clone())
                    .insert(name.clone(), init.clone());
            }
        }
        if let Some(v) = vars {
            s.vars = Rc::new(v);
        }
    });
    // Avval o'zgaruvchilar (ular boshqa qiymatlarga kiritiladi).
    let all: Vec<(&str, &str)> = decls
        .iter()
        .map(|d| (d.name.as_str(), d.value.as_str()))
        .chain(inline.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .collect();
    let custom: Vec<&(&str, &str)> = all.iter().filter(|(k, _)| k.starts_with("--")).collect();
    if !custom.is_empty() {
        let mut vars = (*s.vars).clone();
        for (k, v) in custom {
            let resolved = substitute(v, &vars);
            vars.insert((*k).to_owned(), resolved);
        }
        s.vars = Rc::new(vars);
    }
    // `zoom`: shu element va avlodlarining mutlaq uzunliklari kattalashadi.
    if let Some((_, v)) = all.iter().rev().find(|(k, _)| *k == "zoom") {
        let v = substitute(v, &s.vars);
        let v = v.trim();
        let z = match v {
            "normal" | "reset" => Some(1.0),
            _ => v
                .strip_suffix('%')
                .and_then(|p| p.parse::<f32>().ok().map(|p| p / 100.0))
                .or_else(|| v.parse::<f32>().ok()),
        }
        .filter(|z| *z > 0.0);
        if let Some(z) = z {
            s.zoom = parent.zoom * z;
            s.font_size = parent.font_size * z;
            s.line_height = parent.line_height * z;
        }
    }
    let env = Env {
        zoom: s.zoom,
        ..env
    };
    // Shrift o'lchami birinchi: `em` boshqa xossalarda unga bog'liq.
    for (k, v) in &all {
        let v = substitute(v, &s.vars);
        match *k {
            "font-size" => {
                if let Some(px) = font_size(&v, parent.font_size, env) {
                    s.font_size = px;
                }
            }
            "font" => font_shorthand(&v, &mut s, parent, env),
            // Yo'nalish ham oldin: mantiqiy xossalar (`*-inline-start`) unga bog'liq.
            "direction" => s.rtl = v.trim() == "rtl",
            _ => {}
        }
    }
    if let Some(k) = s.lh_factor {
        s.line_height = k * s.font_size;
    }
    for (k, v) in &all {
        if k.starts_with("--") || *k == "font-size" || *k == "font" {
            continue;
        }
        let v = substitute(v, &s.vars);
        apply(&mut s, k, v.trim(), parent, env);
    }
    if s.display == Display::Inline
        && matches!(
            tag,
            "input" | "select" | "textarea" | "button" | "img" | "progress" | "meter"
        )
    {
        // Bular "o'zgarmas" inline elementlar: o'lchami bor atom (inline-block) sifatida.
        s.display = Display::Block;
        s.inline_block = true;
    }
    // Tayanch siljishi faqat inline elementlarda: ota inline bo'lsa — uning siljishi ustiga.
    s.shift = if s.display == Display::Inline {
        let base = if parent.display == Display::Inline {
            parent.shift
        } else {
            0.0
        };
        base + s.raise
    } else {
        0.0
    };
    if s.out_of_flow() && s.display == Display::Inline {
        s.display = Display::Block;
    }
    // Absolyut element floatlanmaydi; float — blok (eni kontentga qarab).
    if s.out_of_flow() {
        s.float = 0;
    }
    if s.float != 0 {
        if s.display == Display::Inline {
            s.display = Display::Block;
        }
        s.inline_block = false;
    }
    // Bitta katakli grid: `place-items: center` ikkala o'qda ham markazlaydi.
    if s.grid
        && s.grid_cols.is_empty()
        && s.grid_areas.is_empty()
        && !s.grid_col_flow
        && let Some(a) = s.place_items
    {
        s.justify = a;
    }
    s
}

/// Bitta e'lonni uslubga qo'llaydi (kalit kadrlar uchun ham).
/// Qo'llab-quvvatlanadigan xossalar (`@supports` uchun; alifbo tartibida).
const PROPERTIES: [&str; 263] = [
    "-moz-tab-size",
    "-webkit-appearance",
    "-webkit-backdrop-filter",
    "-webkit-background-clip",
    "-webkit-clip-path",
    "-webkit-hyphens",
    "-webkit-line-clamp",
    "-webkit-mask",
    "-webkit-mask-image",
    "-webkit-text-fill-color",
    "-webkit-text-stroke",
    "-webkit-text-stroke-color",
    "-webkit-text-stroke-width",
    "-webkit-user-select",
    "accent-color",
    "align-content",
    "align-items",
    "align-self",
    "anchor-name",
    "animation",
    "animation-delay",
    "animation-direction",
    "animation-duration",
    "animation-fill-mode",
    "animation-iteration-count",
    "animation-name",
    "animation-play-state",
    "animation-range",
    "animation-range-end",
    "animation-range-start",
    "animation-timeline",
    "animation-timing-function",
    "appearance",
    "aspect-ratio",
    "backdrop-filter",
    "background",
    "background-attachment",
    "background-blend-mode",
    "background-clip",
    "background-color",
    "background-image",
    "background-origin",
    "background-position",
    "background-repeat",
    "background-size",
    "border",
    "border-bottom",
    "border-bottom-color",
    "border-bottom-left-radius",
    "border-bottom-right-radius",
    "border-bottom-width",
    "border-collapse",
    "border-color",
    "border-image",
    "border-image-source",
    "border-left",
    "border-left-color",
    "border-left-width",
    "border-radius",
    "border-right",
    "border-right-color",
    "border-right-width",
    "border-spacing",
    "border-style",
    "border-top",
    "border-top-color",
    "border-top-left-radius",
    "border-top-right-radius",
    "border-top-width",
    "border-width",
    "bottom",
    "box-decoration-break",
    "box-shadow",
    "box-sizing",
    "break-after",
    "break-before",
    "break-inside",
    "caption-side",
    "caret-color",
    "clear",
    "clip-path",
    "color",
    "column-count",
    "column-gap",
    "column-rule",
    "column-span",
    "column-width",
    "columns",
    "contain-intrinsic-size",
    "container",
    "container-name",
    "container-type",
    "content-visibility",
    "corner-shape",
    "cursor",
    "direction",
    "display",
    "field-sizing",
    "filter",
    "flex",
    "flex-basis",
    "flex-direction",
    "flex-flow",
    "flex-grow",
    "flex-shrink",
    "flex-wrap",
    "float",
    "font",
    "font-family",
    "font-kerning",
    "font-size",
    "font-style",
    "font-variant",
    "font-variant-caps",
    "font-variant-numeric",
    "font-weight",
    "gap",
    "grid-area",
    "grid-auto-columns",
    "grid-auto-flow",
    "grid-auto-rows",
    "grid-column",
    "grid-column-end",
    "grid-column-start",
    "grid-row",
    "grid-row-end",
    "grid-row-start",
    "grid-template",
    "grid-template-areas",
    "grid-template-columns",
    "grid-template-rows",
    "hanging-punctuation",
    "height",
    "hyphens",
    "image-rendering",
    "initial-letter",
    "inline-size",
    "inset",
    "inset-block",
    "inset-block-end",
    "inset-block-start",
    "inset-inline",
    "inset-inline-end",
    "inset-inline-start",
    "interpolate-size",
    "justify-content",
    "justify-items",
    "justify-self",
    "left",
    "letter-spacing",
    "line-break",
    "line-clamp",
    "line-height",
    "list-style",
    "list-style-image",
    "list-style-position",
    "list-style-type",
    "margin",
    "margin-block",
    "margin-bottom",
    "margin-inline",
    "margin-left",
    "margin-right",
    "margin-top",
    "mask",
    "mask-image",
    "mask-position",
    "mask-repeat",
    "mask-size",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "mix-blend-mode",
    "object-fit",
    "object-position",
    "opacity",
    "order",
    "outline",
    "outline-color",
    "outline-offset",
    "outline-style",
    "outline-width",
    "overflow",
    "overflow-x",
    "overflow-y",
    "overscroll-behavior",
    "overscroll-behavior-block",
    "overscroll-behavior-y",
    "padding",
    "padding-block",
    "padding-bottom",
    "padding-inline",
    "padding-left",
    "padding-right",
    "padding-top",
    "place-content",
    "place-items",
    "place-self",
    "pointer-events",
    "position",
    "position-anchor",
    "position-area",
    "position-try-fallbacks",
    "quotes",
    "resize",
    "right",
    "rotate",
    "row-gap",
    "scale",
    "scroll-margin",
    "scroll-margin-block",
    "scroll-margin-block-start",
    "scroll-margin-top",
    "scroll-padding",
    "scroll-padding-block",
    "scroll-padding-block-start",
    "scroll-padding-top",
    "scroll-snap-align",
    "scroll-snap-type",
    "scrollbar-color",
    "scrollbar-width",
    "shape-outside",
    "tab-size",
    "table-layout",
    "text-align",
    "text-align-last",
    "text-box",
    "text-box-trim",
    "text-decoration",
    "text-decoration-color",
    "text-decoration-line",
    "text-decoration-style",
    "text-decoration-thickness",
    "text-emphasis",
    "text-emphasis-color",
    "text-emphasis-position",
    "text-emphasis-style",
    "text-indent",
    "text-overflow",
    "text-shadow",
    "text-transform",
    "text-underline-offset",
    "text-underline-position",
    "text-wrap",
    "text-wrap-mode",
    "text-wrap-style",
    "top",
    "transform",
    "transform-origin",
    "transition",
    "transition-behavior",
    "translate",
    "user-select",
    "vertical-align",
    "visibility",
    "white-space",
    "white-space-collapse",
    "width",
    "word-break",
    "word-spacing",
    "z-index",
    "zoom",
];

/// `@supports (nom: qiymat)`: xossa taniladimi (maxsus `--x` — har doim).
pub fn is_supported(name: &str) -> bool {
    name.starts_with("--")
        || PROPERTIES.binary_search(&name).is_ok()
        || logical(name, false).is_some()
}

pub fn apply_decl(s: &mut Style, k: &str, v: &str, parent: &Style, env: Env) {
    apply(s, k, v, parent, env);
}

fn apply(s: &mut Style, k: &str, v: &str, parent: &Style, env: Env) {
    let fs = s.font_size;
    let len = |v: &str| parse_len(v, fs, env);
    if v == "inherit" {
        match k {
            "color" => s.color = parent.color,
            "font-weight" => s.weight = parent.weight,
            "font-style" => s.italic = parent.italic,
            "font-family" => s.family = parent.family,
            "line-height" => {
                s.line_height = parent.line_height;
                s.lh_factor = parent.lh_factor;
            }
            _ => {}
        }
        return;
    }
    if let Some(names) = logical(k, s.rtl) {
        // Mantiqiy xossa → jismoniy (bir yoki ikki tomon).
        let vals: Vec<&str> = split_top(v, b' ')
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect();
        let two = names.len() == 2 && !k.starts_with("border") && vals.len() == 2;
        for (i, n) in names.iter().enumerate() {
            let val = if two { vals[i] } else { v };
            apply(s, n, val, parent, env);
        }
        return;
    }
    match k {
        "display" => {
            s.display = match v {
                "none" => Display::None,
                "flex" | "inline-flex" => Display::Flex,
                "contents" => Display::Contents,
                "inline" => Display::Inline,
                // grid → oddiy blok (hozircha), qolganlari — blok.
                _ => Display::Block,
            };
            s.inline_block = v.starts_with("inline-");
            s.flow_root = v == "flow-root";
            s.table = match v {
                "table" | "inline-table" => 1,
                "table-row-group" | "table-header-group" | "table-footer-group" => 2,
                "table-row" => 3,
                "table-cell" => 4,
                "table-caption" => 5,
                _ => 0,
            };
            if v.contains("grid") {
                s.display = Display::Flex;
                s.row = false;
                s.grid = true;
            }
        }
        "float" => {
            s.float = match v {
                "left" => 1,
                "right" => 2,
                "inline-start" => 1 + u8::from(s.rtl),
                "inline-end" => 2 - u8::from(s.rtl),
                _ => 0,
            };
        }
        "clear" => {
            s.clear = match v {
                "left" => 1,
                "right" => 2,
                "both" => 3,
                "inline-start" => 1 + u8::from(s.rtl),
                "inline-end" => 2 - u8::from(s.rtl),
                _ => 0,
            };
        }
        "position" => {
            s.sticky = v == "sticky";
            s.position = match v {
                "absolute" => Position::Absolute,
                "fixed" => Position::Fixed,
                "relative" | "sticky" => Position::Relative,
                _ => Position::Static,
            }
        }
        "flex-direction" => {
            s.row = v.starts_with("row");
            s.reverse = v.ends_with("reverse");
        }
        "flex-wrap" => s.wrap = v == "wrap",
        "flex-flow" => {
            for t in v.split_whitespace() {
                apply(
                    s,
                    if t.contains("wrap") {
                        "flex-wrap"
                    } else {
                        "flex-direction"
                    },
                    t,
                    parent,
                    env,
                );
            }
        }
        "align-items" => s.align_items = align(v),
        "align-self" => s.align_self = align(v),
        "justify-content" => s.justify = align(v),
        "align-content" => s.align_content = align(v),
        "place-content" => {
            let mut it = split_top(v, b' ').into_iter().filter(|x| !x.is_empty());
            let first = it.next().unwrap_or("normal");
            s.align_content = align(first);
            s.justify = align(it.next().unwrap_or(first));
        }
        "grid-template-columns" => {
            s.subgrid_cols = v.trim() == "subgrid";
            let (cols, fill) = grid_template(v, fs, env);
            s.grid_cols = Rc::new(cols);
            s.grid_fill = fill;
        }
        "grid-column" => s.grid_col = grid_line(v),
        "grid-template-rows" => s.grid_rows = Rc::new(grid_template(v, fs, env).0),
        "grid-auto-rows" => s.grid_auto_rows = track(v, fs, env),
        "grid-row" => s.grid_row = grid_line(v),
        "grid-row-start" => s.grid_row.0 = grid_line(v).0,
        "grid-row-end" => {
            let (b, _, span) = grid_line(v);
            s.grid_row.1 = b;
            if b == 0 {
                s.grid_row.2 = span;
            }
        }
        "grid-auto-flow" => {
            s.grid_dense = v.split_whitespace().any(|t| t == "dense");
            s.grid_col_flow = v.split_whitespace().any(|t| t == "column");
        }
        "grid-auto-columns" => s.grid_auto_cols = track(v, fs, env),
        "grid-template" => {
            // `qatorlar / ustunlar` yoki `"a a" 40px "b c" 1fr / 100px 1fr`.
            let parts = split_top(v, b'/');
            let (rows, cols) = match parts.as_slice() {
                [r, c] => (r.trim(), Some(c.trim())),
                _ => (v, None),
            };
            if rows.contains(['"', '\'']) {
                apply(s, "grid-template-areas", rows, parent, env);
                // Satrlardan keyingi o'lchamlar — qator treklari.
                // Bo'laklar: "", satr, o'lcham, satr, o'lcham… (o'lcham bo'lmasa — auto).
                let pieces: Vec<&str> = rows.trim_start().split(['"', '\'']).collect();
                let tracks: Vec<&str> = (0..s.grid_areas.len())
                    .map(|k| {
                        pieces
                            .get(2 * k + 2)
                            .map(|t| t.trim())
                            .filter(|t| !t.is_empty())
                            .unwrap_or("auto")
                    })
                    .collect();
                s.grid_rows = Rc::new(grid_template(&tracks.join(" "), fs, env).0);
            } else if rows != "none" {
                s.grid_rows = Rc::new(grid_template(rows, fs, env).0);
            }
            if let Some(c) = cols {
                apply(s, "grid-template-columns", c, parent, env);
            }
        }
        "grid-template-areas" => {
            s.grid_areas = Rc::new(
                v.split(['"', '\''])
                    .skip(1)
                    .step_by(2)
                    .map(|row| {
                        row.split_whitespace()
                            .map(str::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .filter(|r| !r.is_empty())
                    .collect(),
            );
        }
        "grid-area" => {
            // `grid-area: r0 / c0 / r1 / c1` yoki nom (`grid-template-areas`dan).
            let p: Vec<&str> = v.split('/').map(str::trim).collect();
            s.grid_area = None;
            if p.len() == 1
                && p[0].starts_with(|c: char| c.is_alphabetic() || c == '_')
                && p[0] != "auto"
            {
                s.grid_area = Some(p[0].into());
            } else if p.len() >= 2 {
                s.grid_row = grid_line(&format!("{} / {}", p[0], p.get(2).unwrap_or(&"auto")));
                s.grid_col = grid_line(&format!("{} / {}", p[1], p.get(3).unwrap_or(&"auto")));
            }
        }
        "grid-column-start" => s.grid_col.0 = grid_line(v).0,
        "grid-column-end" => {
            let (b, _, span) = grid_line(v);
            s.grid_col.1 = b;
            if b == 0 {
                s.grid_col.2 = span;
            }
        }
        "vertical-align" => {
            s.valign = match v {
                "middle" => 1,
                "bottom" | "text-bottom" => 2,
                "top" | "text-top" => 3,
                _ => 0,
            };
            s.raise = match v {
                "super" => parent.font_size / 3.0 + 1.0,
                "sub" => -(parent.font_size / 5.0 + 1.0),
                _ if v.ends_with('%') => {
                    v[..v.len() - 1].trim().parse::<f32>().unwrap_or(0.0) / 100.0 * s.line_height
                }
                _ => match len(v) {
                    Len::Val { px, pct: 0.0 } => px,
                    _ => 0.0,
                },
            };
        }
        "word-spacing" => s.word_spacing = if v == "normal" { 0.0 } else { len(v).or0(0.0) },
        "text-indent" => s.indent = len(v),
        "border-spacing" => {
            s.border_spacing = len(v.split_whitespace().next().unwrap_or(v)).or0(0.0)
        }
        "border-collapse" => {
            if v == "collapse" {
                s.border_spacing = 0.0;
            }
        }
        "order" => s.order = v.parse().unwrap_or(0),
        "aspect-ratio" => {
            // `auto 16 / 9`, `16/9`, `1.5`.
            let v = v.trim_start_matches("auto").trim();
            let mut it = v.split('/').map(|x| x.trim().parse::<f32>().ok());
            s.aspect = match (it.next().flatten(), it.next()) {
                (Some(a), None) => Some(a),
                (Some(a), Some(Some(b))) if b > 0.0 => Some(a / b),
                _ => None,
            }
            .filter(|r| *r > 0.0);
        }
        "justify-self" => s.justify_self = align(v),
        "justify-items" => s.place_items = Some(align(v)),
        "place-self" => {
            let mut it = v.split_whitespace();
            s.align_self = align(it.next().unwrap_or(v));
            s.justify_self = align(it.next().unwrap_or(v));
        }
        "place-items" => {
            let mut it = v.split_whitespace();
            let a = align(it.next().unwrap_or(v));
            s.align_items = a;
            s.place_items = Some(it.next().map_or(a, align));
        }
        "flex" => flex(s, v, fs, env),
        "flex-grow" => s.grow = v.parse().unwrap_or(0.0),
        "flex-shrink" => s.shrink = v.parse().unwrap_or(1.0),
        "flex-basis" => s.basis = len(v),
        "gap" => {
            s.col_gap_normal = false;
            let mut it = v.split_whitespace();
            let r = it.next().map_or(0.0, |x| len(x).or0(0.0));
            s.row_gap = r;
            s.col_gap = it.next().map_or(r, |x| len(x).or0(0.0));
        }
        "row-gap" => s.row_gap = len(v).or0(0.0),
        "column-gap" => {
            s.col_gap_normal = v == "normal";
            s.col_gap = len(v).or0(0.0);
        }
        "column-count" => s.columns.0 = v.parse().unwrap_or(0),
        "column-span" => s.column_span = v == "all",
        "column-width" => s.columns.1 = len(v).resolve_opt(None),
        "columns" => {
            s.columns = (0, None);
            for w in v.split_whitespace() {
                if let Ok(n) = w.parse::<u16>() {
                    s.columns.0 = n;
                } else if w != "auto" {
                    s.columns.1 = len(w).resolve_opt(None);
                }
            }
        }
        "column-rule" => {
            let (w, c) = border(v, s.color, fs, env);
            s.column_rule = (w > 0.0
                && !v.split_whitespace().any(|t| t == "none" || t == "hidden"))
            .then_some((w, c));
        }
        "width" | "height" if v.contains("anchor-size(") => {
            let i = usize::from(k == "height");
            let inner = v
                .split_once("anchor-size(")
                .and_then(|(_, r)| r.split_once(')'))
                .map_or("", |(a, _)| a);
            let mut name = None;
            let mut dim = i as u8;
            for t in inner.split_whitespace() {
                match t {
                    n if n.starts_with("--") => name = Some(Rc::from(n)),
                    "width" | "inline" | "self-inline" => dim = 0,
                    "height" | "block" | "self-block" => dim = 1,
                    _ => {}
                }
            }
            let mut list = s.anchor_size.as_deref().cloned().unwrap_or_default();
            list[i] = Some((name, dim));
            s.anchor_size = Some(Rc::new(list));
            if i == 0 {
                s.width = Len::Auto;
            } else {
                s.height = Len::Auto;
            }
        }
        "width" | "inline-size" => {
            s.width_fit = match v {
                "fit-content" | "-moz-fit-content" | "-webkit-fit-content" => 1,
                "max-content" => 2,
                "min-content" => 3,
                _ => 0,
            };
            s.width = len(v);
        }
        "height" => s.height = len(v),
        "min-width" => s.min_w = len(v),
        "min-height" => s.min_h = len(v),
        "max-width" => s.max_w = if v == "none" { Len::Auto } else { len(v) },
        "max-height" => s.max_h = if v == "none" { Len::Auto } else { len(v) },
        "margin" => s.margin = sides(v, |x| len(x)),
        "margin-top" => s.margin[0] = len(v),
        "margin-right" => s.margin[1] = len(v),
        "margin-bottom" => s.margin[2] = len(v),
        "margin-left" => s.margin[3] = len(v),
        "margin-inline" => {
            let m = sides(v, |x| len(x));
            s.margin[3] = m[0];
            s.margin[1] = m[1];
        }
        "margin-block" => {
            let m = sides(v, |x| len(x));
            s.margin[0] = m[0];
            s.margin[2] = m[1];
        }
        "padding" => s.padding = sides(v, |x| len(x)),
        "padding-top" => s.padding[0] = len(v),
        "padding-right" => s.padding[1] = len(v),
        "padding-bottom" => s.padding[2] = len(v),
        "padding-left" => s.padding[3] = len(v),
        "padding-inline" => {
            let m = sides(v, |x| len(x));
            s.padding[3] = m[0];
            s.padding[1] = m[1];
        }
        "padding-block" => {
            let m = sides(v, |x| len(x));
            s.padding[0] = m[0];
            s.padding[2] = m[1];
        }
        "inset" => s.inset = sides(v, |x| len(x)),
        "top" | "right" | "bottom" | "left" if v.contains("anchor(") => {
            let i = ["top", "right", "bottom", "left"]
                .iter()
                .position(|n| *n == k)
                .unwrap_or(0);
            let mut list = s.anchor_insets.as_deref().cloned().unwrap_or_default();
            list[i] = anchor_ref(v, fs, env);
            s.anchor_insets = Some(Rc::new(list));
            s.inset[i] = Len::Auto;
        }
        "field-sizing" => s.field_content = v.trim() == "content",
        "text-underline-position" => s.underline_under = v.contains("under"),
        "font-variant-numeric" => s.tabular_nums = tokens(v).iter().any(|t| t == "tabular-nums"),
        "font-kerning" => s.no_kern = v == "none",
        "interpolate-size" => s.interp_size = v == "allow-keywords",
        "hanging-punctuation" => s.hang_first = tokens(v).iter().any(|t| t == "first"),
        "image-rendering" => s.pixelated = matches!(v, "pixelated" | "crisp-edges"),
        "list-style-image" => s.list_image = parse_image(v.trim()),
        "quotes" => {
            let strs: Vec<String> = tokens(v)
                .iter()
                .filter_map(|t| {
                    let t = t.trim();
                    let q = t.chars().next().filter(|c| *c == '"' || *c == '\'')?;
                    Some(t.trim_start_matches(q).trim_end_matches(q).to_owned())
                })
                .collect();
            s.quotes = match v.trim() {
                "auto" => None,
                "none" => Some(Rc::from(vec![(String::new(), String::new())])),
                _ => (strs.len() >= 2).then(|| {
                    strs.chunks(2)
                        .filter(|c| c.len() == 2)
                        .map(|c| (c[0].clone(), c[1].clone()))
                        .collect::<Vec<_>>()
                        .into()
                }),
            };
        }
        "break-inside" | "page-break-inside" | "-webkit-column-break-inside" => {
            s.break_avoid = v.trim().starts_with("avoid");
        }
        "break-before" | "page-break-before" | "-webkit-column-break-before" => {
            s.break_before = matches!(v.trim(), "column" | "page" | "always" | "all");
        }
        "break-after" | "page-break-after" | "-webkit-column-break-after" => {
            s.break_after = matches!(v.trim(), "column" | "page" | "always" | "all");
        }
        "anchor-name" => {
            s.anchor_name = v
                .split(',')
                .next()
                .map(str::trim)
                .filter(|n| n.starts_with("--"))
                .map(Rc::from);
        }
        "position-anchor" => {
            s.position_anchor = Some(v.trim()).filter(|n| n.starts_with("--")).map(Rc::from);
        }
        "position-area" | "inset-area" => s.position_area = position_area(v),
        "position-try-fallbacks" | "position-try" => {
            s.position_try = v.split([',', ' ']).fold(0, |m, t| match t.trim() {
                "flip-block" => m | 1,
                "flip-inline" => m | 2,
                _ => m,
            });
        }
        "top" => s.inset[0] = len(v),
        "right" => s.inset[1] = len(v),
        "bottom" => s.inset[2] = len(v),
        "left" => s.inset[3] = len(v),
        "z-index" => s.z = v.parse().unwrap_or(0),
        "border" => {
            let (w, c) = border(v, s.color, fs, env);
            s.border = [w; 4];
            s.border_color = c;
            s.border_colors = [c; 4];
            s.border_style = border_style(v);
        }
        "border-style" => s.border_style = border_style(v),
        "border-top" | "border-right" | "border-bottom" | "border-left" => {
            let (w, c) = border(v, s.color, fs, env);
            let i = ["border-top", "border-right", "border-bottom", "border-left"]
                .iter()
                .position(|x| *x == k)
                .unwrap_or(0);
            s.border[i] = w;
            s.border_colors[i] = c;
            if w > 0.0 {
                s.border_color = c;
            }
        }
        "border-top-color" | "border-right-color" | "border-bottom-color" | "border-left-color" => {
            if let Some(c) = parse_color(v, s.color) {
                let i = ["border-top", "border-right", "border-bottom", "border-left"]
                    .iter()
                    .position(|x| k.starts_with(x))
                    .unwrap_or(0);
                s.border_colors[i] = c;
            }
        }
        "border-top-width" | "border-right-width" | "border-bottom-width" | "border-left-width" => {
            let i = ["border-top", "border-right", "border-bottom", "border-left"]
                .iter()
                .position(|x| k.starts_with(x))
                .unwrap_or(0);
            s.border[i] = len(v).or0(0.0);
        }
        "border-width" => s.border = sides(v, |x| len(x)).map(|l| l.or0(0.0)),
        "border-color" => {
            if let Some(c) = parse_color(v, s.color) {
                s.border_color = c;
                s.border_colors = [c; 4];
            } else {
                let cs = sides(v, |x| parse_color(x, s.color));
                if cs.iter().all(Option::is_some) {
                    s.border_colors = cs.map(|c| c.unwrap_or(Color::TRANSPARENT));
                    s.border_color = s.border_colors[0];
                }
            }
        }
        "border-radius" => {
            let first = v.split('/').next().unwrap_or(v);
            let r = sides(first, |x| len(x));
            // CSS tartibi: chap-yuqori, o'ng-yuqori, o'ng-past, chap-past.
            for (i, l) in r.into_iter().enumerate() {
                set_radius(s, i, l);
            }
        }
        "border-top-left-radius" => set_radius(s, 0, len(v)),
        "border-top-right-radius" => set_radius(s, 1, len(v)),
        "border-bottom-right-radius" => set_radius(s, 2, len(v)),
        "border-bottom-left-radius" => set_radius(s, 3, len(v)),
        "background" => background(s, v, env),
        "background-clip" | "-webkit-background-clip" => {
            s.bg_clip_text = v.trim() == "text";
            s.bg_clip_box = box_code(v).unwrap_or(0);
        }
        "background-origin" => s.bg_origin = box_code(v).unwrap_or(0),
        "background-attachment" => s.bg_fixed = v.trim() == "fixed",
        "border-image" | "border-image-source" => {
            // `border-image: linear-gradient(...) 1` — kesish (slice) gradient uchun ahamiyatsiz.
            s.border_image = tokens(v)
                .iter()
                .find(|t| t.contains("gradient("))
                .and_then(|t| parse_any_gradient(t, s.color, fs, env))
                .map(std::rc::Rc::new);
        }
        "-webkit-text-stroke" | "text-stroke" => {
            s.text_stroke = (0.0, None);
            for t in tokens(v) {
                if let Some(c) = parse_color(&t, s.color) {
                    s.text_stroke.1 = Some(c);
                } else {
                    s.text_stroke.0 = match t.as_str() {
                        "thin" => 1.0,
                        "medium" => 3.0,
                        "thick" => 5.0,
                        _ => len(&t).or0(0.0),
                    };
                }
            }
        }
        "text-emphasis"
        | "-webkit-text-emphasis"
        | "text-emphasis-style"
        | "-webkit-text-emphasis-style" => {
            let under = s.emphasis.as_ref().is_some_and(|e| e.2);
            let mut color = s.emphasis.as_ref().and_then(|e| e.1);
            let (mut fill, mut shape, mut text) = (None, None, None);
            for t in tokens(v) {
                match t.as_str() {
                    "none" => {}
                    "filled" => fill = Some(true),
                    "open" => fill = Some(false),
                    "dot" | "circle" | "double-circle" | "triangle" | "sesame" => {
                        shape = Some(t.clone());
                    }
                    q if q.starts_with('"') || q.starts_with('\'') => {
                        text = Some(q.trim_matches(['"', '\'']).to_owned());
                    }
                    _ => {
                        if k.ends_with("emphasis") {
                            color = parse_color(&t, s.color).or(color);
                        }
                    }
                }
            }
            let mark = text.or_else(|| {
                if fill.is_none() && shape.is_none() {
                    return None;
                }
                let filled = fill.unwrap_or(true);
                Some(
                    match (shape.as_deref().unwrap_or("circle"), filled) {
                        ("dot", true) => "•",
                        ("dot", false) => "◦",
                        ("circle", true) => "●",
                        ("circle", false) => "○",
                        ("double-circle", true) => "◉",
                        ("double-circle", false) => "◎",
                        ("triangle", true) => "▲",
                        ("triangle", false) => "△",
                        (_, true) => "﹅",
                        (_, false) => "﹆",
                    }
                    .to_owned(),
                )
            });
            s.emphasis = mark.map(|m| Rc::new((m, color, under)));
        }
        "text-emphasis-color" | "-webkit-text-emphasis-color" => {
            if let Some(e) = &s.emphasis {
                let c = parse_color(v, s.color);
                s.emphasis = Some(Rc::new((e.0.clone(), c, e.2)));
            }
        }
        "text-emphasis-position" | "-webkit-text-emphasis-position" => {
            if let Some(e) = &s.emphasis {
                let under = v.split_whitespace().any(|t| t == "under");
                s.emphasis = Some(Rc::new((e.0.clone(), e.1, under)));
            }
        }
        "-webkit-text-stroke-width" => s.text_stroke.0 = len(v).or0(0.0),
        "-webkit-text-stroke-color" => s.text_stroke.1 = parse_color(v, s.color),
        "-webkit-text-fill-color" => {
            s.text_fill = if v == "currentcolor" || v == "currentColor" {
                None
            } else {
                parse_color(v, s.color)
            };
        }
        "background-color" => {
            if let Some(c) = parse_color(v, s.color) {
                s.bg = c;
                // Alohida berilgan rang gradient ostida ham ko'rinadi.
                s.bg_under = c.is_visible();
            }
        }
        "background-image" if crate::css::split_top(v, b',').len() > 1 => {
            let list: Vec<Rc<Gradient>> = crate::css::split_top(v, b',')
                .iter()
                .filter_map(|l| parse_any_gradient(l.trim(), s.color, fs, env))
                .map(Rc::new)
                .collect();
            s.gradient = list.first().cloned();
            s.bg_layers = (list.len() > 1).then(|| list[1..].into());
            if s.gradient.is_none() {
                s.bg_image = crate::css::split_top(v, b',')
                    .iter()
                    .find_map(|l| parse_image(l.trim()));
            }
        }
        "background-image" => {
            s.bg_layers = None;
            if v.contains("gradient(") && !is_dot(v) {
                s.gradient = parse_any_gradient(v, s.color, fs, env).map(std::rc::Rc::new);
            } else {
                s.bg_image = parse_image(v);
            }
        }
        "background-size" => {
            s.bg_fit = match v {
                "cover" => 1,
                "contain" => 2,
                _ => 0,
            };
            s.bg_size = bg_size(v, fs, env);
        }
        "background-repeat" => s.bg_repeat = bg_repeat(v),
        "background-position" => s.bg_pos = bg_pos(v, fs, env),
        "mask" | "-webkit-mask" | "mask-image" | "-webkit-mask-image" => {
            let t = tokens(v);
            if let Some(img) = t.iter().find_map(|t| parse_image(t)) {
                s.mask = Some(img);
            }
            if k.ends_with("mask") {
                // Qisqa yozuv: `url(...) center / 16px no-repeat`.
                let rest: Vec<&str> = t
                    .iter()
                    .filter(|x| parse_image(x).is_none())
                    .map(String::as_str)
                    .collect();
                let rest = rest.join(" ");
                let (pos, size) = match rest.split_once('/') {
                    Some((p, z)) => (p.trim().to_owned(), Some(z.trim().to_owned())),
                    None => (rest.clone(), None),
                };
                let words: Vec<&str> = pos.split_whitespace().collect();
                let rep: Vec<&str> = rest
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .filter(|w| w.contains("repeat") || *w == "space" || *w == "round")
                    .collect();
                let pos: Vec<&str> = words.iter().copied().filter(|w| !rep.contains(w)).collect();
                s.mask_repeat = if rep.is_empty() {
                    0
                } else {
                    bg_repeat(&rep.join(" "))
                };
                s.mask_pos = (!pos.is_empty()).then(|| bg_pos(&pos.join(" "), fs, env));
                s.mask_size = size.and_then(|z| {
                    let z: String = z
                        .split_whitespace()
                        .take_while(|w| !w.contains("repeat"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    bg_size(&z, fs, env)
                });
            }
        }
        "mask-size" | "-webkit-mask-size" => s.mask_size = bg_size(v, fs, env),
        "mask-position" | "-webkit-mask-position" => s.mask_pos = Some(bg_pos(v, fs, env)),
        "mask-repeat" | "-webkit-mask-repeat" => s.mask_repeat = bg_repeat(v),
        "box-shadow" => s.shadows = shadows(v, s.color, fs, env),
        "filter" => s.filter = filter(v, fs, env, s.color),
        "clip-path" | "-webkit-clip-path" => {
            s.clip_path = clip_shape(v, fs, env).map(std::rc::Rc::new);
        }
        "list-style" | "list-style-type" => {
            for t in tokens(v) {
                let t = t.as_str();
                if let Some(img) = parse_image(t) {
                    s.list_image = Some(img);
                    continue;
                }
                match t {
                    "inside" => s.list_inside = true,
                    "outside" => s.list_inside = false,
                    _ => {
                        if let Some(kind) = list_kind(t) {
                            s.list_style = kind;
                        }
                    }
                }
            }
        }
        "counter-reset" => s.counters = counter_ops(v, 0, 0, s.counters.take()),
        "counter-set" => s.counters = counter_ops(v, 1, 0, s.counters.take()),
        "counter-increment" => s.counters = counter_ops(v, 2, 1, s.counters.take()),
        "accent-color" => s.accent = parse_color(v, s.color).filter(|_| v != "auto"),
        "caret-color" => s.caret = parse_color(v, s.color).filter(|_| v != "auto"),
        "appearance" | "-webkit-appearance" => s.appearance_none = v == "none",
        "text-shadow" => s.text_shadow = shadows(v, s.color, fs, env).into_iter().next(),
        "outline" => {
            if v == "0" || v == "none" {
                s.outline = None;
            } else {
                let (w, c) = border(v, s.color, fs, env);
                s.outline = Some((w, c, s.outline.map_or(0.0, |o| o.2)));
                s.outline_style = if v.split_whitespace().any(|t| t == "double") {
                    3
                } else {
                    border_style(v)
                };
            }
        }
        "outline-style" => {
            s.outline_style = if v == "double" { 3 } else { border_style(v) };
            if v == "none" {
                s.outline = None;
            } else if s.outline.is_none() {
                s.outline = Some((3.0, s.color, 0.0));
            }
        }
        "outline-width" => {
            let w = len(v).or0(match v {
                "thin" => 1.0,
                "thick" => 5.0,
                _ => 3.0,
            });
            let o = s.outline.unwrap_or((w, s.color, 0.0));
            s.outline = Some((w, o.1, o.2));
        }
        "outline-color" => {
            if let Some(c) = parse_color(v, s.color) {
                let o = s.outline.unwrap_or((3.0, c, 0.0));
                s.outline = Some((o.0, c, o.2));
            }
        }
        "outline-offset" => {
            if let Some(o) = &mut s.outline {
                o.2 = len(v).or0(0.0);
            } else {
                s.outline = Some((0.0, Color::TRANSPARENT, len(v).or0(0.0)));
            }
        }
        "opacity" => s.opacity = number_or_pct(v).unwrap_or(1.0),
        "scrollbar-width" => {
            s.no_scrollbar = v == "none";
            s.thin_scrollbar = v == "thin";
        }
        "scroll-snap-type" => {
            s.snap = 0;
            for t in v.split_whitespace() {
                s.snap |= match t {
                    "x" | "inline" => 1,
                    "y" | "block" => 2,
                    "both" => 3,
                    "mandatory" => 4,
                    _ => 0,
                };
            }
        }
        "scroll-snap-align" => {
            s.snap_align = match v.split_whitespace().next() {
                Some("start") => 1,
                Some("center") => 2,
                Some("end") => 3,
                _ => 0,
            }
        }
        "resize" => s.resize_y = matches!(v, "vertical" | "both" | "block"),
        "backdrop-filter" | "-webkit-backdrop-filter" => {
            // Funksiyalar ro'yxati: `saturate(1.6) blur(16px)`.
            let arg = |name: &str| {
                let at = v.find(name)? + name.len();
                let end = v[at..].find(')')?;
                Some(v[at..at + end].trim())
            };
            s.backdrop_blur = arg("blur(").map_or(0.0, |r| len(r).or0(0.0));
            s.backdrop_saturate = arg("saturate(").and_then(number_or_pct).unwrap_or(1.0);
        }
        "overflow" | "overflow-y" | "overflow-x" => {
            let auto = v.contains("auto") || v.contains("scroll");
            if k != "overflow-x" {
                s.scroll = auto;
            }
            if k != "overflow-y" {
                s.scroll_x = auto;
            }
            s.overflow_clip = v != "visible" || s.scroll || s.scroll_x;
        }
        "visibility" => s.visible = v != "hidden",
        "pointer-events" => s.pointer_events = v != "none",
        "cursor" => s.cursor = Cursor::parse(v),
        "object-position" => s.object_pos = origin(v, fs, env),
        "object-fit" => {
            s.object_fit = match v {
                "contain" => Fit::Contain,
                "cover" => Fit::Cover,
                "none" => Fit::None,
                "scale-down" => Fit::ScaleDown,
                _ => Fit::Fill,
            }
        }
        "box-sizing" => s.box_sizing_border = v == "border-box",
        "color" => {
            if let Some(c) = parse_color(v, parent.color) {
                s.color = c;
            }
        }
        "font-style" => s.italic = v != "normal",
        "font-family" => s.family = font_family(v),
        "font-weight" => {
            s.weight = match v {
                "bold" | "bolder" => 700,
                "normal" | "lighter" => 400,
                _ => v.parse().unwrap_or(400),
            }
        }
        "line-height" => {
            s.line_height = line_height(v, fs, env);
            s.lh_factor = lh_factor(v);
        }
        "letter-spacing" => s.letter_spacing = if v == "normal" { 0.0 } else { len(v).or0(0.0) },
        "table-layout" => s.table_fixed = v == "fixed",
        "container-type" => {
            s.container_type = match v {
                "inline-size" => 1,
                "size" => 2,
                _ => 0,
            };
        }
        "container-name" => {
            s.container_names = Rc::new(
                v.split_whitespace()
                    .filter(|n| *n != "none")
                    .map(str::to_owned)
                    .collect(),
            );
        }
        "container" => {
            let (names, ty) = match v.split_once('/') {
                Some((n, t)) => (n.trim(), t.trim()),
                None => (v, "normal"),
            };
            apply(s, "container-name", names, parent, env);
            apply(s, "container-type", ty, parent, env);
        }
        "scroll-margin" | "scroll-margin-block" => {
            s.scroll_margin_top = v.split_whitespace().next().map_or(0.0, |x| len(x).or0(0.0));
        }
        "scroll-margin-top" | "scroll-margin-block-start" => s.scroll_margin_top = len(v).or0(0.0),
        "scroll-padding" | "scroll-padding-block" => {
            s.scroll_padding_top = v.split_whitespace().next().map_or(0.0, |x| len(x).or0(0.0));
        }
        "scroll-padding-top" | "scroll-padding-block-start" => {
            s.scroll_padding_top = len(v).or0(0.0);
        }
        "mix-blend-mode" => s.blend = blend_code(v.trim()),
        "background-blend-mode" => {
            let modes: Vec<u8> = v.split(',').map(|m| blend_code(m.trim())).collect();
            s.bg_blend = modes.iter().any(|m| *m != 0).then(|| modes.into());
        }
        "text-wrap" | "text-wrap-mode" | "text-wrap-style" => {
            for t in v.split_whitespace() {
                match t {
                    "nowrap" => s.nowrap = true,
                    "wrap" => s.nowrap = false,
                    "balance" => {
                        s.wrap_balance = true;
                        s.wrap_pretty = false;
                    }
                    "pretty" => {
                        s.wrap_pretty = true;
                        s.wrap_balance = false;
                    }
                    "stable" | "auto" => {
                        s.wrap_balance = false;
                        s.wrap_pretty = false;
                    }
                    _ => {}
                }
            }
        }
        "hyphens" | "-webkit-hyphens" => {
            s.hyphens = match v {
                "none" => 0,
                "auto" => 2,
                _ => 1,
            };
        }
        "word-break" => s.break_all = v == "break-all",
        "line-break" => s.break_all = v == "anywhere",
        "tab-size" | "-moz-tab-size" => {
            s.tab_size = v.parse::<f32>().map_or(8, |n| n.clamp(0.0, 64.0) as u8);
        }
        "text-align-last" => {
            s.align_last = match v {
                "start" => 1,
                "end" => 2,
                "left" => 3,
                "right" => 4,
                "center" => 5,
                "justify" => 6,
                _ => 0,
            };
        }
        "text-align" => {
            // Mantiqiy `start`/`end` yo'nalishga bog'liq, `left`/`right` — yo'q.
            s.text_justify = v == "justify";
            s.text_align = match v {
                "center" => Align::Center,
                "end" => Align::End,
                "left" => Align::Left,
                "right" => Align::Right,
                _ => Align::Start,
            }
        }
        "direction" => s.rtl = v == "rtl",
        "white-space-collapse" => {
            s.ws = match v {
                "preserve-breaks" => 1,
                "preserve" | "break-spaces" => {
                    if s.nowrap {
                        3
                    } else {
                        2
                    }
                }
                _ => 0,
            };
        }
        "white-space" => {
            s.nowrap = v == "nowrap" || v == "pre";
            s.ws = match v {
                "pre-line" => 1,
                "pre-wrap" | "break-spaces" => 2,
                "pre" => 3,
                _ => 0,
            };
        }
        "overscroll-behavior" | "overscroll-behavior-y" | "overscroll-behavior-block" => {
            s.overscroll_contain = tokens(v)
                .last()
                .is_some_and(|t| t == "contain" || t == "none")
        }
        "text-box-trim" | "text-box" => {
            let t = tokens(v);
            s.text_trim = if t.iter().any(|x| x == "trim-both") {
                3
            } else if t.iter().any(|x| x == "trim-start") {
                1
            } else if t.iter().any(|x| x == "trim-end") {
                2
            } else if k == "text-box" && !t.is_empty() && t[0] != "normal" && t[0] != "none" {
                3
            } else {
                0
            };
        }
        "box-decoration-break" | "-webkit-box-decoration-break" => s.deco_clone = v == "clone",
        "corner-shape" => {
            s.corner_shape = match tokens(v).first().map(String::as_str) {
                Some("bevel") => 1,
                Some("notch") => 2,
                Some("scoop") => 3,
                Some("squircle") => 4,
                Some("square") => 5,
                _ => 0,
            }
        }
        "shape-outside" => s.shape_round = v.starts_with("circle(") || v.starts_with("ellipse("),
        "contain-intrinsic-size" => {
            let t: Vec<Len> = tokens(v)
                .iter()
                .filter(|t| *t != "auto")
                .map(|t| parse_len(t, fs, env))
                .collect();
            s.intrinsic = match t.as_slice() {
                [a] => Some((*a, *a)),
                [a, b, ..] => Some((*a, *b)),
                _ => None,
            };
        }
        "content-visibility" => s.content_hidden = v == "hidden",
        "initial-letter" => {
            s.initial_letter = tokens(v)
                .first()
                .and_then(|t| t.parse().ok())
                .unwrap_or(0.0)
        }
        "-webkit-line-clamp" | "line-clamp" => s.line_clamp = v.parse().unwrap_or(0),
        "text-overflow" => s.ellipsis = v == "ellipsis",
        "text-decoration-line" => s.deco = deco_lines(v),
        "text-decoration" => {
            // Qisqa yozuv: chiziq turi, qalinlik va rang — istalgan tartibda.
            s.deco = deco_lines(v);
            s.deco_thick = 0.0;
            s.deco_color = None;
            s.deco_style = 0;
            for t in tokens(v) {
                let t = t.as_str();
                if let Some(k) = deco_style(t) {
                    s.deco_style = k;
                } else if let Some(c) = parse_color(t, s.color).filter(|_| t != "currentcolor") {
                    s.deco_color = Some(c);
                } else if t.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
                    s.deco_thick = len(t).or0(0.0);
                }
            }
        }
        "text-decoration-thickness" => s.deco_thick = len(v).or0(0.0),
        "text-underline-offset" => {
            s.deco_offset = (v != "auto").then(|| len(v).or0(0.0));
        }
        "list-style-position" => s.list_inside = v == "inside",
        "scrollbar-color" => {
            let mut it = tokens(v).into_iter();
            s.bar_colors = match (it.next(), it.next()) {
                (Some(a), Some(b)) => parse_color(&a, s.color).zip(parse_color(&b, s.color)),
                _ => None,
            };
        }
        "text-decoration-style" => s.deco_style = deco_style(v).unwrap_or(0),
        "text-decoration-color" => {
            s.deco_color = parse_color(v, s.color).filter(|_| v != "currentcolor");
        }
        "font-variant" | "font-variant-caps" => {
            for t in v.split_whitespace() {
                match t {
                    "normal" | "none" => s.small_caps = 0,
                    "small-caps" => s.small_caps = 1,
                    "all-small-caps" => s.small_caps = 2,
                    _ => {}
                }
            }
        }
        "text-transform" => {
            s.upper = match v {
                "uppercase" => 1,
                "lowercase" => 2,
                "capitalize" => 3,
                _ => 0,
            }
        }
        "user-select" | "-webkit-user-select" => s.no_select = v == "none",
        "transform" => (s.translate, s.scale, s.rotate, s.skew) = transform(v, fs, env),
        "transform-origin" => s.origin = origin(v, fs, env),
        // Alohida xossalar: `translate: x y`, `scale: x [y]`, `rotate: burchak`.
        "translate" => {
            let t = tokens(v);
            let l = |i: usize| t.get(i).map_or(Len::ZERO, |x| parse_len(x, fs, env));
            s.translate = if v == "none" {
                (Len::ZERO, Len::ZERO)
            } else {
                (l(0), l(1))
            };
        }
        "scale" => {
            let t = tokens(v);
            let x = t.first().and_then(|x| number_or_pct(x)).unwrap_or(1.0);
            s.scale = (x, t.get(1).and_then(|y| number_or_pct(y)).unwrap_or(x));
        }
        "rotate" => s.rotate = if v == "none" { 0.0 } else { angle(v) },
        "animation" => {
            let mut list = crate::css::split_top(v, b',')
                .into_iter()
                .filter_map(|a| crate::anim::parse_animation(a.trim()));
            s.animation = list.next();
            let rest: Vec<_> = list.collect();
            s.more_anims = (!rest.is_empty()).then(|| rest.into());
        }
        "animation-name"
        | "animation-duration"
        | "animation-delay"
        | "animation-timing-function"
        | "animation-iteration-count"
        | "animation-direction"
        | "animation-fill-mode"
        | "animation-play-state"
        | "animation-range"
        | "animation-range-start"
        | "animation-range-end"
        | "animation-timeline" => {
            s.animation = crate::anim::AnimSpec::longhand(s.animation.take(), k, v)
                .filter(|a| !a.name.is_empty() || k != "animation-name");
        }
        "transition" => s.transitions = crate::anim::parse_transition(v),
        "transition-behavior" => {
            let on = v
                .split(',')
                .next()
                .is_some_and(|x| x.trim() == "allow-discrete");
            for t in &mut s.transitions {
                t.discrete = on;
            }
        }
        _ => {}
    }
}

/// `translate(x, y)`, `translateX/Y()`, `scale(x[, y])`, `scaleX/Y()`, `rotate()`,
/// `skew(x[, y])`, `skewX/Y()`.
type Transform = ((Len, Len), (f32, f32), f32, (f32, f32));

fn transform(v: &str, fs: f32, env: Env) -> Transform {
    let mut out = (Len::ZERO, Len::ZERO);
    let mut scale = (1.0f32, 1.0f32);
    let mut rotate = 0.0f32;
    let mut skew = (0.0f32, 0.0f32);
    for t in tokens(v) {
        let Some((name, rest)) = t.split_once('(') else {
            continue;
        };
        let args: Vec<Len> = split_top(rest.trim_end_matches(')'), b',')
            .into_iter()
            .map(|a| parse_len(a.trim(), fs, env))
            .collect();
        let get = |i: usize| {
            args.get(i)
                .copied()
                .filter(|l| !l.is_auto())
                .unwrap_or(Len::ZERO)
        };
        let num = |i: usize| {
            split_top(rest.trim_end_matches(')'), b',')
                .get(i)
                .and_then(|a| number_or_pct(a.trim()))
        };
        match name {
            "translate" => out = (get(0), get(1)),
            "translateX" => out.0 = get(0),
            "translateY" => out.1 = get(0),
            "scale" => {
                let x = num(0).unwrap_or(1.0);
                scale = (x, num(1).unwrap_or(x));
            }
            "scaleX" => scale.0 = num(0).unwrap_or(1.0),
            "scaleY" => scale.1 = num(0).unwrap_or(1.0),
            "rotate" | "rotateZ" => rotate += angle(rest.trim_end_matches(')').trim()),
            "skew" | "skewX" | "skewY" => {
                let parts = split_top(rest.trim_end_matches(')'), b',');
                let a = |i: usize| parts.get(i).map_or(0.0, |p| angle(p.trim()));
                match name {
                    "skewX" => skew.0 += a(0),
                    "skewY" => skew.1 += a(0),
                    _ => skew = (skew.0 + a(0), skew.1 + a(1)),
                }
            }
            _ => {}
        }
    }
    (out, scale, rotate, skew)
}

/// Burchak → gradus: `deg`, `rad`, `turn`, `grad`.
pub fn angle(v: &str) -> f32 {
    let num = |s: &str| s.trim().parse::<f32>().unwrap_or(0.0);
    if let Some(d) = v.strip_suffix("deg") {
        num(d)
    } else if let Some(g) = v.strip_suffix("grad") {
        num(g) * 0.9
    } else if let Some(r) = v.strip_suffix("rad") {
        num(r).to_degrees()
    } else if let Some(t) = v.strip_suffix("turn") {
        num(t) * 360.0
    } else {
        num(v)
    }
}

fn number_or_pct(v: &str) -> Option<f32> {
    match v.strip_suffix('%') {
        Some(p) => p.parse::<f32>().ok().map(|x| x / 100.0),
        None => v.parse().ok(),
    }
}

fn align(v: &str) -> Align {
    match v.split_whitespace().last().unwrap_or(v) {
        "center" => Align::Center,
        "flex-start" | "start" | "left" | "baseline" | "first" => Align::Start,
        "flex-end" | "end" | "right" => Align::End,
        "stretch" | "normal" => Align::Stretch,
        "space-between" => Align::Between,
        "space-around" => Align::Around,
        "space-evenly" => Align::Evenly,
        _ => Align::Auto,
    }
}

fn flex(s: &mut Style, v: &str, fs: f32, env: Env) {
    match v {
        "none" => {
            s.grow = 0.0;
            s.shrink = 0.0;
            s.basis = Len::Auto;
        }
        "auto" => {
            s.grow = 1.0;
            s.shrink = 1.0;
            s.basis = Len::Auto;
        }
        _ => {
            let parts: Vec<&str> = v.split_whitespace().collect();
            s.grow = parts.first().and_then(|x| x.parse().ok()).unwrap_or(0.0);
            s.shrink = parts.get(1).and_then(|x| x.parse().ok()).unwrap_or(1.0);
            s.basis = match parts.len() {
                1 => Len::ZERO,
                _ => parse_len(parts[parts.len() - 1], fs, env),
            };
            if parts.len() == 2 && parts[1].parse::<f32>().is_err() {
                s.shrink = 1.0;
                s.basis = parse_len(parts[1], fs, env);
            }
        }
    }
}

/// `1 2 3 4` → [yuqori, o'ng, past, chap].
fn sides<T: Copy>(v: &str, f: impl Fn(&str) -> T) -> [T; 4] {
    let p: Vec<T> = tokens(v).iter().map(|t| f(t)).collect();
    match p.len() {
        0 => [f("0"); 4],
        1 => [p[0]; 4],
        2 => [p[0], p[1], p[0], p[1]],
        3 => [p[0], p[1], p[2], p[1]],
        _ => [p[0], p[1], p[2], p[3]],
    }
}

/// Bo'sh joy bo'yicha bo'ladi (qavs ichidagilarni buzmasdan).
pub fn tokens(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    let mut quote = None;
    for c in v.chars() {
        match (c, quote) {
            ('"' | '\'', None) => {
                quote = Some(c);
                cur.push(c);
            }
            (q, Some(open)) if q == open => {
                quote = None;
                cur.push(c);
            }
            (_, Some(_)) => cur.push(c),
            ('(', None) => {
                depth += 1;
                cur.push(c);
            }
            (')', None) => {
                depth -= 1;
                cur.push(c);
            }
            (c, None) if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

thread_local! {
    /// `@property` bilan ro'yxatdan o'tgan xossalar: (nom, boshlang'ich qiymat, meros).
    static PROPS: std::cell::RefCell<Vec<(String, String, bool)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// `@property --nom { inherits; initial-value }` ni ro'yxatga oladi.
pub fn register_property(name: &str, initial: &str, inherits: bool) {
    PROPS.with_borrow_mut(|p| {
        let e = (name.to_owned(), initial.trim().to_owned(), inherits);
        match p.iter_mut().find(|x| x.0 == name) {
            Some(x) => *x = e,
            None => p.push(e),
        }
    });
}

/// `var(--x, fallback)` larni almashtiradi (ichma-ich ham).
pub fn substitute(v: &str, vars: &HashMap<String, String>) -> String {
    let mut out = v.to_owned();
    for _ in 0..8 {
        let Some(start) = out.find("var(") else {
            break;
        };
        let inner_start = start + 4;
        let mut depth = 1;
        let mut end = inner_start;
        for (i, c) in out[inner_start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = inner_start + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        if depth != 0 {
            break;
        }
        let inner = &out[inner_start..end];
        let (name, fallback) = match inner.find(',') {
            Some(c) => (inner[..c].trim(), Some(inner[c + 1..].trim())),
            None => (inner.trim(), None),
        };
        let value = vars
            .get(name)
            .cloned()
            .or_else(|| fallback.map(str::to_owned))
            .unwrap_or_default();
        out.replace_range(start..=end, &value);
    }
    out
}

pub fn parse_len(v: &str, fs: f32, env: Env) -> Len {
    let v = v.trim();
    if v == "auto" || v.is_empty() || v == "none" || v == "fit-content" || v == "max-content" {
        return Len::Auto;
    }
    if let Some(inner) = v.strip_prefix("calc(").and_then(|x| x.strip_suffix(')')) {
        return calc(inner, fs, env);
    }
    if let Some(l) = math_len(v, fs, env) {
        return l;
    }
    for (f, pick_max) in [("min(", false), ("max(", true), ("clamp(", false)] {
        if let Some(inner) = v.strip_prefix(f).and_then(|x| x.strip_suffix(')')) {
            // Argument ichida `calc` siz ifoda ham bo'lishi mumkin: `2vw + 1rem`.
            let parts: Vec<Len> = split_top(inner, b',')
                .into_iter()
                .map(|p| {
                    let p = p.trim();
                    let expr = [" + ", " - ", "*", " / "].iter().any(|op| p.contains(op))
                        && !p.contains('(');
                    if expr {
                        calc(p, fs, env)
                    } else {
                        parse_len(p, fs, env)
                    }
                })
                .collect();
            let pair = |l: Len| match l {
                Len::Val { px, pct } => Some((px, pct)),
                _ => None,
            };
            const NONE_LO: (f32, f32) = (f32::MIN, 0.0);
            const NONE_HI: (f32, f32) = (f32::MAX, 0.0);
            if f == "clamp(" {
                return match parts.as_slice() {
                    [a, b, c] => match (pair(*a), pair(*b), pair(*c)) {
                        (Some(lo), Some(val), Some(hi)) => Len::Clamp { lo, val, hi },
                        _ => parts[1],
                    },
                    _ => Len::Auto,
                };
            }
            // Foizlar bo'lsa — kechiktirilgan hisob: px qismlari bittaga yig'iladi.
            if parts
                .iter()
                .any(|p| !matches!(p, Len::Val { pct, .. } if *pct == 0.0))
            {
                let mut fixed: Option<f32> = None;
                let mut rel: Vec<(f32, f32)> = Vec::new();
                for p in &parts {
                    match pair(*p) {
                        Some((px, 0.0)) => {
                            fixed = Some(
                                fixed.map_or(px, |f| if pick_max { f.max(px) } else { f.min(px) }),
                            );
                        }
                        Some(v) => rel.push(v),
                        None => return parts.first().copied().unwrap_or(Len::Auto),
                    }
                }
                let mut items: Vec<(f32, f32)> = rel;
                if let Some(f) = fixed {
                    items.push((f, 0.0));
                }
                return match items.as_slice() {
                    [a] => Len::Val { px: a.0, pct: a.1 },
                    [a, b] if pick_max => Len::Clamp {
                        lo: *a,
                        val: *b,
                        hi: NONE_HI,
                    },
                    [a, b] => Len::Clamp {
                        lo: NONE_LO,
                        val: *a,
                        hi: *b,
                    },
                    _ => parts.first().copied().unwrap_or(Len::Auto),
                };
            }
            let px = parts.iter().filter_map(|p| p.resolve(0.0));
            let r = if pick_max {
                px.fold(f32::MIN, f32::max)
            } else {
                px.fold(f32::MAX, f32::min)
            };
            return Len::px(r);
        }
    }
    let num_end = v
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(v.len());
    let Ok(n) = v[..num_end].parse::<f32>() else {
        return Len::Auto;
    };
    match &v[num_end..] {
        "" | "px" => Len::px(n * env.zoom),
        "rem" => Len::px(n * env.root_font * env.zoom),
        "em" => Len::px(n * fs),
        "%" => Len::Val { px: 0.0, pct: n },
        "vh" | "dvh" | "svh" | "lvh" => Len::px(n * env.vh / 100.0),
        "vw" | "dvw" | "svw" => Len::px(n * env.vw / 100.0),
        "vmin" => Len::px(n * env.vw.min(env.vh) / 100.0),
        "vmax" => Len::px(n * env.vw.max(env.vh) / 100.0),
        "cqw" | "cqi" => Len::px(n * env.cq.0 / 100.0),
        "cqh" | "cqb" => Len::px(n * env.cq.1 / 100.0),
        "cqmin" => Len::px(n * env.cq.0.min(env.cq.1) / 100.0),
        "cqmax" => Len::px(n * env.cq.0.max(env.cq.1) / 100.0),
        "ch" => Len::px(n * fs * 0.55),
        _ => Len::px(n),
    }
}

/// `calc()`: faqat `+`, `-` (va son bilan `*`, `/`) — UI uchun yetarli.
/// Argument: `calc` siz ifoda (`2px + 1rem`) yoki oddiy uzunlik.
fn len_arg(p: &str, fs: f32, env: Env) -> Len {
    let p = p.trim();
    let expr = [" + ", " - ", "*", " / "].iter().any(|op| p.contains(op)) && !p.contains('(');
    if expr {
        calc(p, fs, env)
    } else {
        parse_len(p, fs, env)
    }
}

/// CSS matematik funksiyalari (faqat px ga keltiriladigan argumentlar bilan):
/// `round([nearest|up|down|to-zero,] a, b)`, `mod(a, b)`, `rem(a, b)`, `abs(a)`,
/// `hypot(a, b…)`, `env(nom, zaxira)`.
fn math_len(v: &str, fs: f32, env: Env) -> Option<Len> {
    let (name, inner) = v.split_once('(')?;
    let inner = inner.strip_suffix(')')?;
    let args = split_top(inner, b',');
    let px = |p: &str| match len_arg(p, fs, env) {
        Len::Val { px, pct: 0.0 } => Some(px),
        _ => None,
    };
    Some(match name {
        // Xavfsiz hudud chekinishlari ish stolida 0; zaxira qiymat bo'lsa — u.
        "env" => args.get(1).map_or(Len::px(0.0), |f| len_arg(f, fs, env)),
        "abs" => Len::px(px(args.first()?)?.abs()),
        "hypot" => Len::px(
            args.iter()
                .map(|a| px(a).map(|x| x * x))
                .sum::<Option<f32>>()?
                .sqrt(),
        ),
        "mod" | "rem" => {
            let (a, b) = (px(args.first()?)?, px(args.get(1)?)?);
            if b == 0.0 {
                return None;
            }
            Len::px(if name == "mod" {
                a - b * (a / b).floor()
            } else {
                a % b
            })
        }
        "round" => {
            let (mode, rest) = match args.first().map(|s| s.trim()) {
                Some(m @ ("nearest" | "up" | "down" | "to-zero")) => (m, &args[1..]),
                _ => ("nearest", &args[..]),
            };
            let a = px(rest.first()?)?;
            let b = rest.get(1).and_then(|b| px(b)).unwrap_or(1.0);
            if b == 0.0 {
                return None;
            }
            let q = a / b;
            let r = match mode {
                "up" => q.ceil(),
                "down" => q.floor(),
                "to-zero" => q.trunc(),
                _ => (q + 0.5).floor(),
            };
            Len::px(r * b)
        }
        _ => return None,
    })
}

fn calc(expr: &str, fs: f32, env: Env) -> Len {
    let (mut px, mut pct) = (0.0, 0.0);
    let mut sign = 1.0;
    for t in tokens(expr) {
        match t.as_str() {
            "+" => sign = 1.0,
            "-" => sign = -1.0,
            _ => {
                let (term, factor) = match t.split_once('*') {
                    Some((a, b)) => (a.to_owned(), b.trim().parse::<f32>().unwrap_or(1.0)),
                    None => match t.split_once('/') {
                        Some((a, b)) => {
                            (a.to_owned(), 1.0 / b.trim().parse::<f32>().unwrap_or(1.0))
                        }
                        None => (t.clone(), 1.0),
                    },
                };
                let term = term
                    .strip_prefix("calc(")
                    .and_then(|x| x.strip_suffix(')'))
                    .map(str::to_owned)
                    .unwrap_or(term);
                if let Len::Val { px: a, pct: b } = parse_len(&term, fs, env) {
                    px += sign * a * factor;
                    pct += sign * b * factor;
                }
            }
        }
    }
    Len::Val { px, pct }
}

fn font_size(v: &str, parent: f32, env: Env) -> Option<f32> {
    let z = env.zoom;
    match v {
        "x-small" => Some(10.0 * z),
        "small" => Some(13.0 * z),
        "smaller" => Some(parent / 1.2),
        "larger" => Some(parent * 1.2),
        "x-large" => Some(24.0 * z),
        "medium" => Some(16.0 * z),
        "large" => Some(18.0 * z),
        "inherit" => Some(parent),
        _ => parse_len(v, parent, env).resolve(parent),
    }
}

fn lh_factor(v: &str) -> Option<f32> {
    if v == "normal" {
        return Some(1.2);
    }
    v.parse::<f32>().ok()
}

fn line_height(v: &str, fs: f32, env: Env) -> f32 {
    if v == "normal" {
        return fs * 1.2;
    }
    match v.parse::<f32>() {
        Ok(k) => k * fs,
        Err(_) => parse_len(v, fs, env).resolve(fs).unwrap_or(fs * 1.2),
    }
}

/// `font: 600 15px/1.5 family` yoki `font: inherit`.
fn font_shorthand(v: &str, s: &mut Style, parent: &Style, env: Env) {
    if v.trim() == "inherit" {
        s.font_size = parent.font_size;
        s.weight = parent.weight;
        s.line_height = parent.line_height;
        s.lh_factor = parent.lh_factor;
        s.italic = parent.italic;
        return;
    }
    s.italic = false;
    // Oila — o'lchamdan keyingi qism (vergul bilan ro'yxat).
    if let Some(i) = v.find(|c: char| c.is_ascii_digit()) {
        let rest = &v[i..];
        let fam = rest.split_once(char::is_whitespace).map_or("", |x| x.1);
        s.family = font_family(fam);
    }
    for t in tokens(v) {
        if t == "italic" || t == "oblique" {
            s.italic = true;
        } else if let Ok(w) = t.parse::<u16>() {
            s.weight = w;
        } else if t == "bold" {
            s.weight = 700;
        } else if t.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
            let (size, lh) = match t.split_once('/') {
                Some((a, b)) => (a.to_owned(), Some(b.to_owned())),
                None => (t.clone(), None),
            };
            if let Some(px) = font_size(&size, parent.font_size, env) {
                s.font_size = px;
            }
            s.line_height = lh
                .as_deref()
                .map_or(s.font_size * 1.2, |l| line_height(l, s.font_size, env));
            s.lh_factor = lh.as_deref().map_or(Some(1.2), lh_factor);
        }
    }
}

fn border(v: &str, current: Color, fs: f32, env: Env) -> (f32, Color) {
    if v == "0" || v == "none" {
        return (0.0, Color::TRANSPARENT);
    }
    let mut w = 3.0;
    let mut c = current;
    for t in tokens(v) {
        if let Some(col) = parse_color(&t, current) {
            c = col;
        } else if t == "none" || t == "hidden" {
            w = 0.0;
        } else if let Some(px) = parse_len(&t, fs, env).resolve(0.0) {
            w = px;
        } else if t == "thin" {
            w = 1.0;
        }
    }
    (w, c)
}

/// `anchor-size(--nom o'lcham)`: (langar nomi, 0 — eni, 1 — bo'yi).
pub type AnchorSize = Option<(Option<Rc<str>>, u8)>;

/// `anchor(--nom tomon)` havolasi: `frac` — langar qutisining ulushi (0 — chap/yuqori,
/// 1 — o'ng/past), `offset` — `calc(anchor(...) + 4px)` dagi qo'shimcha.
#[derive(Clone, Debug, PartialEq)]
pub struct AnchorRef {
    pub name: Option<Rc<str>>,
    pub frac: f32,
    pub offset: f32,
}

/// `anchor(bottom)`, `anchor(--a right)`, `anchor(50%)`, `calc(anchor(top) - 8px)`.
fn anchor_ref(v: &str, fs: f32, env: Env) -> Option<AnchorRef> {
    let start = v.find("anchor(")?;
    let inner_start = start + "anchor(".len();
    let end = inner_start + v[inner_start..].find(')')?;
    let inner = &v[inner_start..end];
    let mut name = None;
    let mut frac = 0.0;
    for t in inner.split(|c: char| c.is_whitespace() || c == ',') {
        match t {
            "" => {}
            n if n.starts_with("--") => name = Some(Rc::from(n)),
            "left" | "top" | "start" | "self-start" => frac = 0.0,
            "right" | "bottom" | "end" | "self-end" => frac = 1.0,
            "center" => frac = 0.5,
            p => {
                if let Some(p) = p.strip_suffix('%').and_then(|p| p.parse::<f32>().ok()) {
                    frac = p / 100.0;
                }
            }
        }
    }
    // `calc(anchor(...) ± N)`: qolgan qismdagi uzunlik.
    let rest = v[end + 1..].trim().trim_end_matches(')').trim();
    let offset = match rest.split_once(char::is_whitespace) {
        Some(("+", n)) => parse_len(n.trim(), fs, env).or0(0.0),
        Some(("-", n)) => -parse_len(n.trim(), fs, env).or0(0.0),
        _ => 0.0,
    };
    Some(AnchorRef { name, frac, offset })
}

/// `position-area: bottom`, `top center`, `right span-bottom`, `bottom span-right`…
fn position_area(v: &str) -> (u8, u8) {
    let (mut row, mut col) = (0, 0);
    for t in v.split_whitespace() {
        match t {
            "top" | "block-start" | "y-start" => row = 1,
            "bottom" | "block-end" | "y-end" => row = 3,
            "left" | "inline-start" | "x-start" => col = 1,
            "right" | "inline-end" | "x-end" => col = 3,
            "span-right" | "span-inline-end" | "span-x-end" => col = 4,
            "span-left" | "span-inline-start" | "span-x-start" => col = 5,
            "span-bottom" | "span-block-end" => row = 4,
            "span-top" | "span-block-start" => row = 5,
            "center" => {
                if row == 0 {
                    row = 2;
                } else {
                    col = 2;
                }
            }
            "span-all" => {}
            _ => {}
        }
    }
    if row == 0 && col != 0 {
        row = 2;
    }
    if col == 0 && row != 0 {
        col = 2;
    }
    (row, col)
}

/// Aralashtirish rejimi kodi (`Canvas::blend_mode` uchun); 0 — normal.
fn blend_code(v: &str) -> u8 {
    match v {
        "multiply" => 1,
        "screen" => 2,
        "overlay" => 3,
        "darken" => 4,
        "lighten" => 5,
        "color-dodge" => 6,
        "color-burn" => 7,
        "hard-light" => 8,
        "soft-light" => 9,
        "difference" => 10,
        "exclusion" => 11,
        _ => 0,
    }
}

/// `border-box` / `padding-box` / `content-box` kodi.
fn box_code(v: &str) -> Option<u8> {
    match v.trim() {
        "border-box" => Some(0),
        "padding-box" => Some(1),
        "content-box" => Some(2),
        _ => None,
    }
}

fn background(s: &mut Style, v: &str, env: Env) {
    // Bir nechta qatlam: oxirgisi to'liq (rang ham), oldingilaridan — gradientlar.
    let layers = crate::css::split_top(v, b',');
    if layers.len() > 1 {
        background(s, layers[layers.len() - 1].trim(), env);
        let mut list: Vec<Rc<Gradient>> = layers[..layers.len() - 1]
            .iter()
            .filter_map(|l| {
                tokens(l)
                    .into_iter()
                    .find(|t| t.contains("gradient("))
                    .and_then(|t| parse_any_gradient(&t, s.color, s.font_size, env))
            })
            .map(Rc::new)
            .collect();
        list.extend(s.gradient.take());
        s.gradient = list.first().cloned();
        s.bg_layers = (list.len() > 1).then(|| list[1..].into());
        s.bg_under = s.bg.is_visible();
        return;
    }
    s.bg_layers = None;
    s.bg_under = false;
    s.bg = Color::TRANSPARENT;
    s.bg_clip_box = 0;
    s.bg_origin = 0;
    s.bg_fixed = false;
    let mut boxes = 0;
    s.bg_image = None;
    s.gradient = None;
    s.bg_fit = 0;
    s.bg_repeat = 3;
    let fs = s.font_size;
    // `rang tasvir no-repeat pozitsiya/o'lcham`
    let toks = tokens(v);
    let mut pos: Vec<String> = Vec::new();
    let mut after_slash: Vec<String> = Vec::new();
    let mut slash = false;
    for t in &toks {
        if t.contains("gradient(")
            && !is_dot(t)
            && let Some(g) = parse_any_gradient(t, s.color, fs, env)
        {
            let (a, b) = g.ends();
            s.bg = a.mix(b, 0.5);
            s.gradient = Some(std::rc::Rc::new(g));
            continue;
        }
        if t == "fixed" {
            s.bg_fixed = true;
        } else if t == "scroll" || t == "local" {
        } else if let Some(b) = box_code(t) {
            // Birinchisi — origin va clip, ikkinchisi — faqat clip.
            if boxes == 0 {
                s.bg_origin = b;
            }
            s.bg_clip_box = b;
            boxes += 1;
        } else if let Some(img) = parse_image(t) {
            s.bg_image = Some(img);
        } else if let Some(c) = parse_color(t, s.color) {
            s.bg = c;
        } else if t.contains("repeat") {
            s.bg_repeat = bg_repeat(t);
        } else if slash && (t == "cover" || t == "contain") {
            s.bg_fit = if t == "cover" { 1 } else { 2 };
        } else if t == "/" {
            slash = true;
        } else if let Some((a, b)) = t.split_once('/') {
            if !a.is_empty() {
                pos.push(a.to_owned());
            }
            slash = true;
            if !b.is_empty() {
                after_slash.push(b.to_owned());
            }
        } else if slash {
            after_slash.push(t.clone());
        } else {
            pos.push(t.clone());
        }
    }
    if !pos.is_empty() {
        s.bg_pos = bg_pos(&pos.join(" "), fs, env);
    }
    if !after_slash.is_empty() {
        s.bg_size = bg_size(&after_slash.join(" "), fs, env);
    }
}

fn bg_repeat(v: &str) -> u8 {
    match v.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["no-repeat"] | ["no-repeat", "no-repeat"] => 0,
        ["repeat-x"] => 1,
        ["repeat-y"] => 2,
        [x, y] => u8::from(*x != "no-repeat") | (u8::from(*y != "no-repeat") << 1),
        _ => 3,
    }
}

fn bg_pos(v: &str, fs: f32, env: Env) -> (Len, Len) {
    let word = |t: &str| match t {
        "left" | "top" => Some(Len::ZERO),
        "center" => Some(Len::Val { px: 0.0, pct: 50.0 }),
        "right" | "bottom" => Some(Len::Val {
            px: 0.0,
            pct: 100.0,
        }),
        _ => None,
    };
    let t = tokens(v);
    let get = |i: usize| {
        t.get(i)
            .map(|x| word(x).unwrap_or_else(|| parse_len(x, fs, env)))
            .unwrap_or(Len::Val { px: 0.0, pct: 50.0 })
    };
    (get(0), get(1))
}

fn bg_size(v: &str, fs: f32, env: Env) -> Option<(f32, f32)> {
    let t = tokens(v);
    let w = parse_len(t.first()?, fs, env).resolve(0.0)?;
    let h = t
        .get(1)
        .and_then(|x| parse_len(x, fs, env).resolve(0.0))
        .unwrap_or(w);
    Some((w, h))
}

fn shadows(v: &str, current: Color, fs: f32, env: Env) -> Vec<Shadow> {
    if v == "none" {
        return Vec::new();
    }
    split_top(v, b',')
        .into_iter()
        .filter_map(|one| {
            let mut nums = Vec::new();
            let mut color = Color::rgba(0, 0, 0, 0.3);
            let mut inset = false;
            for t in tokens(one) {
                if t == "inset" {
                    inset = true;
                } else if let Some(c) = parse_color(&t, current) {
                    color = c;
                } else if let Some(n) = parse_len(&t, fs, env).resolve(0.0) {
                    nums.push(n);
                }
            }
            (nums.len() >= 2).then(|| Shadow {
                x: nums[0],
                y: nums[1],
                blur: nums.get(2).copied().unwrap_or(0.0),
                spread: nums.get(3).copied().unwrap_or(0.0),
                color,
                inset,
            })
        })
        .collect()
}

/// `url("data:image/svg+xml,...")` yoki `radial-gradient(circle, #fff 9px, ...)`.
fn parse_image(v: &str) -> Option<Image> {
    let v = v.trim();
    // `image-set(url(a.png) 1x, "b.png" 2x)`: eng yuqori zichlikdagi nomzod
    // (kichraytirish sifatni saqlaydi).
    if let Some(inner) = v
        .strip_prefix("image-set(")
        .or_else(|| v.strip_prefix("-webkit-image-set("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let best = split_top(inner, b',')
            .into_iter()
            .filter_map(|c| {
                let t = tokens(c.trim());
                let src = t.first()?.clone();
                let dpr = t
                    .iter()
                    .skip(1)
                    .find_map(|x| {
                        x.strip_suffix("dppx")
                            .or_else(|| x.strip_suffix('x'))
                            .and_then(|n| n.parse::<f32>().ok())
                    })
                    .unwrap_or(1.0);
                let src = if src.starts_with('"') || src.starts_with('\'') {
                    format!("url({src})")
                } else {
                    src
                };
                Some((dpr, src))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        return parse_image(&best.1);
    }
    if let Some(inner) = v.strip_prefix("radial-gradient(") {
        let parts = split_top(inner.strip_suffix(')')?, b',');
        let stop = parts.get(1)?;
        let t = tokens(stop);
        let color = parse_color(t.first()?, Color::BLACK)?;
        let r = t
            .get(1)
            .and_then(|x| x.strip_suffix("px"))
            .and_then(|x| x.parse().ok())
            .unwrap_or(8.0);
        return Some(Image::Dot { color, r });
    }
    let inner = v.strip_prefix("url(")?.strip_suffix(')')?;
    let inner = inner.trim().trim_matches(|c| c == '"' || c == '\'');
    let Some(svg) = inner.strip_prefix("data:image/svg+xml,") else {
        return crate::img::load(inner).map(|i| Image::Raster(RasterRef(i)));
    };
    let svg = percent_decode(svg);
    let attr = |name: &str| -> Option<String> {
        let at = svg.find(&format!("{name}="))? + name.len() + 1;
        let q = svg[at..].chars().next()?;
        let rest = &svg[at + 1..];
        Some(rest[..rest.find(q)?].to_owned())
    };
    let path = attr(" d")?;
    let view = attr("viewBox")
        .and_then(|vb| vb.split_whitespace().nth(2).and_then(|x| x.parse().ok()))
        .unwrap_or(24.0);
    let stroke = attr("stroke").filter(|s| s != "none").map(|c| {
        let w = attr("stroke-width")
            .and_then(|w| w.parse().ok())
            .unwrap_or(1.0);
        (parse_color(&c, Color::BLACK).unwrap_or(Color::BLACK), w)
    });
    let fill = match attr("fill").as_deref() {
        Some("none") => None,
        Some(c) => parse_color(c, Color::BLACK),
        None if stroke.is_none() => Some(Color::BLACK),
        None => None,
    };
    Some(Image::Svg {
        path,
        view,
        stroke,
        fill,
    })
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

thread_local! {
    /// Joriy mavzu qorong'imi — `light-dark()` uchun (har kadr boshida o'rnatiladi).
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `light-dark()` qaysi rangni tanlashini belgilaydi.
pub fn set_dark(dark: bool) {
    DARK.with(|d| d.set(dark));
}

/// Nisbiy rang: `rgb(from <rang> r g b / alfa)`, `hsl(from <rang> h s calc(l - 10))`.
fn relative_color(name: &str, inner: &str, current: Color) -> Option<Color> {
    let rest = inner.trim_start().strip_prefix("from ")?;
    let toks = tokens(rest);
    let origin = parse_color(toks.first()?, current)?;
    let chans: Vec<String> = toks[1..]
        .iter()
        .flat_map(|t| {
            // `b/50%` kabi yopishgan yozuv ham.
            let parts: Vec<String> = t.split('/').map(str::to_owned).collect();
            let n = parts.len();
            parts.into_iter().enumerate().flat_map(move |(i, p)| {
                let mut v = Vec::new();
                if !p.is_empty() {
                    v.push(p);
                }
                if i + 1 < n {
                    v.push("/".to_owned());
                }
                v
            })
        })
        .collect();
    let (r, g, b) = (
        f32::from(origin.r),
        f32::from(origin.g),
        f32::from(origin.b),
    );
    let hsl = matches!(name, "hsl" | "hsla");
    let vars: Vec<(&str, f32)> = if hsl {
        let (h, s, l) = rgb_hsl(r / 255.0, g / 255.0, b / 255.0);
        vec![
            ("h", h),
            ("s", s * 100.0),
            ("l", l * 100.0),
            ("alpha", origin.a),
        ]
    } else {
        vec![("r", r), ("g", g), ("b", b), ("alpha", origin.a)]
    };
    // Kanal ifodasi: kalit so'z, son, foiz yoki `calc()` (+ − × ÷, chapdan o'ngga).
    let eval = |e: &str, full: f32| -> Option<f32> {
        let e = e.trim();
        let e = e
            .strip_prefix("calc(")
            .and_then(|x| x.strip_suffix(')'))
            .unwrap_or(e);
        let term = |t: &str| -> Option<f32> {
            if let Some((_, v)) = vars.iter().find(|(k, _)| *k == t) {
                return Some(*v);
            }
            if let Some(p) = t.strip_suffix('%') {
                return p.parse::<f32>().ok().map(|x| x / 100.0 * full);
            }
            t.trim_end_matches("deg").parse::<f32>().ok()
        };
        let mut acc: Option<f32> = None;
        let mut op = '+';
        for t in e.split_whitespace() {
            match t {
                "+" | "-" | "*" | "/" => op = t.chars().next().unwrap_or('+'),
                _ => {
                    let x = term(t)?;
                    acc = Some(match (acc, op) {
                        (None, _) => x,
                        (Some(a), '+') => a + x,
                        (Some(a), '-') => a - x,
                        (Some(a), '*') => a * x,
                        (Some(a), _) => {
                            if x == 0.0 {
                                a
                            } else {
                                a / x
                            }
                        }
                    });
                }
            }
        }
        acc
    };
    let slash = chans.iter().position(|c| c == "/");
    let main: Vec<&String> = chans.iter().take(slash.unwrap_or(chans.len())).collect();
    if main.len() < 3 {
        return None;
    }
    let alpha = slash
        .and_then(|i| chans.get(i + 1))
        .and_then(|a| eval(a, 1.0))
        .unwrap_or(origin.a)
        .clamp(0.0, 1.0);
    let (r, g, b) = if hsl {
        let (h, s, l) = (
            eval(main[0], 360.0)?,
            eval(main[1], 100.0)?,
            eval(main[2], 100.0)?,
        );
        let (r, g, b) = hsl_rgb(
            h.rem_euclid(360.0),
            (s / 100.0).clamp(0.0, 1.0),
            (l / 100.0).clamp(0.0, 1.0),
        );
        (r * 255.0, g * 255.0, b * 255.0)
    } else {
        (
            eval(main[0], 255.0)?,
            eval(main[1], 255.0)?,
            eval(main[2], 255.0)?,
        )
    };
    let c = |x: f32| x.clamp(0.0, 255.0).round() as u8;
    Some(Color {
        r: c(r),
        g: c(g),
        b: c(b),
        a: alpha,
    })
}

/// sRGB (0..1) → HSL (daraja, 0..1, 0..1).
fn rgb_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, l)
}

/// CSS rangi: `#rgb`, `#rrggbb(aa)`, `rgb()/rgba()`, `color-mix()`, `light-dark()`,
/// nisbiy ranglar (`rgb(from …)`), nomlar.
pub fn parse_color(v: &str, current: Color) -> Option<Color> {
    let v = v.trim();
    if let Some(inner) = v
        .strip_prefix("light-dark(")
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts = split_top(inner, b',');
        let pick = usize::from(DARK.with(std::cell::Cell::get));
        return parse_color(parts.get(pick)?.trim(), current);
    }
    if let Some((name, rest)) = v.split_once('(')
        && rest.trim_start().starts_with("from ")
        && let Some(inner) = rest.strip_suffix(')')
    {
        return relative_color(&name.trim().to_ascii_lowercase(), inner, current);
    }
    if let Some(hex) = v.strip_prefix('#') {
        let n = |s: &str| u8::from_str_radix(s, 16).ok();
        return match hex.len() {
            3 | 4 => {
                let d = |i: usize| n(&hex[i..=i]).map(|x| x * 17);
                Some(Color {
                    r: d(0)?,
                    g: d(1)?,
                    b: d(2)?,
                    a: if hex.len() == 4 {
                        f32::from(d(3)?) / 255.0
                    } else {
                        1.0
                    },
                })
            }
            6 | 8 => Some(Color {
                r: n(&hex[0..2])?,
                g: n(&hex[2..4])?,
                b: n(&hex[4..6])?,
                a: if hex.len() == 8 {
                    f32::from(n(&hex[6..8])?) / 255.0
                } else {
                    1.0
                },
            }),
            _ => None,
        };
    }
    if let Some(inner) = v
        .strip_prefix("rgba(")
        .or_else(|| v.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let cleaned = inner.replace([',', '/'], " ");
        let p: Vec<&str> = cleaned.split_whitespace().collect();
        let ch = |s: &str| -> Option<u8> {
            match s.strip_suffix('%') {
                Some(pc) => pc.parse::<f32>().ok().map(|x| (x * 2.55).round() as u8),
                None => s
                    .parse::<f32>()
                    .ok()
                    .map(|x| x.clamp(0.0, 255.0).round() as u8),
            }
        };
        return Some(Color {
            r: ch(p.first()?)?,
            g: ch(p.get(1)?)?,
            b: ch(p.get(2)?)?,
            a: p.get(3).and_then(|a| number_or_pct(a)).unwrap_or(1.0),
        });
    }
    if let Some(inner) = v
        .strip_prefix("color-mix(")
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts = split_top(inner, b',');
        let side = |s: &str| -> Option<(Color, Option<f32>)> {
            let t = tokens(s);
            let c = parse_color(t.first()?, current)?;
            let p = t.get(1).and_then(|x| number_or_pct(x));
            Some((c, p))
        };
        let (a, pa) = side(parts.get(1)?)?;
        let (b, pb) = side(parts.get(2)?)?;
        let wa = match (pa, pb) {
            (Some(x), _) => x,
            (None, Some(y)) => 1.0 - y,
            _ => 0.5,
        };
        return Some(a.mix(b, 1.0 - wa));
    }
    if let Some((name, rest)) = v.split_once('(')
        && let Some(inner) = rest.strip_suffix(')')
        && let Some(c) = color_function(&name.trim().to_ascii_lowercase(), inner)
    {
        return Some(c);
    }
    let lower = v.to_ascii_lowercase();
    match lower.as_str() {
        "transparent" => Some(Color::TRANSPARENT),
        "currentcolor" => Some(current),
        name => NAMED.binary_search_by(|(n, _)| n.cmp(&name)).ok().map(|i| {
            let x = NAMED[i].1;
            Color::rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
        }),
    }
}

/// CSS nomli ranglari (alifbo tartibida — ikkilik qidiruv uchun).
const NAMED: [(&str, u32); 148] = [
    ("aliceblue", 0xf0f8ff),
    ("antiquewhite", 0xfaebd7),
    ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4),
    ("black", 0x000000),
    ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e),
    ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a),
    ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3),
    ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xadff2f),
    ("grey", 0x808080),
    ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a),
    ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd),
    ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5),
    ("navajowhite", 0xffdead),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500),
    ("orangered", 0xff4500),
    ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093),
    ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072),
    ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

/// `hsl() hwb() lab() lch() oklab() oklch()` (vergul yoki bo'shliq bilan, `/ alfa`).
fn color_function(name: &str, inner: &str) -> Option<Color> {
    let cleaned = inner.replace([',', '/'], " ");
    let p: Vec<&str> = cleaned.split_whitespace().collect();
    if p.len() < 3 {
        return None;
    }
    // Son yoki foiz (`full` — 100% qiymati); `none` — 0.
    let num = |s: &str, full: f32| -> Option<f32> {
        if s == "none" {
            return Some(0.0);
        }
        match s.strip_suffix('%') {
            Some(pc) => pc.parse::<f32>().ok().map(|x| x / 100.0 * full),
            None => s.parse::<f32>().ok(),
        }
    };
    let hue = |s: &str| -> Option<f32> {
        let (n, k) = if let Some(x) = s.strip_suffix("deg") {
            (x, 1.0)
        } else if let Some(x) = s.strip_suffix("grad") {
            (x, 0.9)
        } else if let Some(x) = s.strip_suffix("rad") {
            (x, 180.0 / std::f32::consts::PI)
        } else if let Some(x) = s.strip_suffix("turn") {
            (x, 360.0)
        } else {
            (s, 1.0)
        };
        if n == "none" {
            return Some(0.0);
        }
        n.parse::<f32>().ok().map(|x| (x * k).rem_euclid(360.0))
    };
    let alpha = p.get(3).and_then(|a| number_or_pct(a)).unwrap_or(1.0);
    let (r, g, b) = match name {
        "hsl" | "hsla" => {
            let (h, sat, l) = (
                hue(p[0])?,
                num(p[1], 100.0)? / 100.0,
                num(p[2], 100.0)? / 100.0,
            );
            hsl_rgb(h, sat.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
        }
        "hwb" => {
            let (h, w, bl) = (
                hue(p[0])?,
                num(p[1], 100.0)? / 100.0,
                num(p[2], 100.0)? / 100.0,
            );
            if w + bl >= 1.0 {
                let g = w / (w + bl);
                (g, g, g)
            } else {
                let (r, g, b) = hsl_rgb(h, 1.0, 0.5);
                let f = |c: f32| c * (1.0 - w - bl) + w;
                (f(r), f(g), f(b))
            }
        }
        "oklab" | "oklch" => {
            let l = num(p[0], 1.0)?;
            let (a, b) = if name == "oklab" {
                (num(p[1], 0.4)?, num(p[2], 0.4)?)
            } else {
                let (c, h) = (num(p[1], 0.4)?, hue(p[2])?.to_radians());
                (c * h.cos(), c * h.sin())
            };
            let l_ = (l + 0.396_337_8 * a + 0.215_803_76 * b).powi(3);
            let m_ = (l - 0.105_561_35 * a - 0.063_854_17 * b).powi(3);
            let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
            (
                4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
                -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
                -0.004_196_086 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
            )
                .map_gamma()
        }
        "lab" | "lch" => {
            let l = num(p[0], 100.0)?;
            let (a, b) = if name == "lab" {
                (num(p[1], 125.0)?, num(p[2], 125.0)?)
            } else {
                let (c, h) = (num(p[1], 150.0)?, hue(p[2])?.to_radians());
                (c * h.cos(), c * h.sin())
            };
            // CIE Lab (D50) → XYZ → chiziqli sRGB.
            let (eps, kappa) = (216.0 / 24389.0, 24389.0 / 27.0);
            let fy = (l + 16.0) / 116.0;
            let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
            let inv = |t: f32| {
                if t.powi(3) > eps {
                    t.powi(3)
                } else {
                    (116.0 * t - 16.0) / kappa
                }
            };
            let y = if l > kappa * eps {
                fy.powi(3)
            } else {
                l / kappa
            };
            let (x, z) = (inv(fx) * 0.964_22, inv(fz) * 0.825_21);
            (
                3.133_856 * x - 1.616_866_7 * y - 0.490_614_6 * z,
                -0.978_768_4 * x + 1.916_141_5 * y + 0.033_454 * z,
                0.071_945_3 * x - 0.228_991_4 * y + 1.405_242_7 * z,
            )
                .map_gamma()
        }
        _ => return None,
    };
    let ch = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Color {
        r: ch(r),
        g: ch(g),
        b: ch(b),
        a: alpha.clamp(0.0, 1.0),
    })
}

/// Chiziqli sRGB → gamma kodlangan.
trait Gamma {
    fn map_gamma(self) -> (f32, f32, f32);
}

impl Gamma for (f32, f32, f32) {
    fn map_gamma(self) -> (f32, f32, f32) {
        let g = |x: f32| {
            if x.abs() <= 0.003_130_8 {
                12.92 * x
            } else {
                x.signum() * (1.055 * x.abs().powf(1.0 / 2.4) - 0.055)
            }
        };
        (g(self.0), g(self.1), g(self.2))
    }
}

fn hsl_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        let a = s * l.min(1.0 - l);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    (f(0.0), f(8.0), f(4.0))
}

/// Mantiqiy xossa nomi (`margin-inline-start`, `block-size`, …) → jismoniy nomlar.
/// Gorizontal yozuvda: block — yuqori/past, inline — chap/o'ng (`rtl` da teskari).
fn logical(k: &str, rtl: bool) -> Option<Vec<String>> {
    let simple = match k {
        "block-size" => "height",
        "min-block-size" => "min-height",
        "max-block-size" => "max-height",
        "min-inline-size" => "min-width",
        "max-inline-size" => "max-width",
        _ => "",
    };
    if !simple.is_empty() {
        return Some(vec![simple.to_owned()]);
    }
    let (start, end) = if rtl {
        ("right", "left")
    } else {
        ("left", "right")
    };
    for prop in ["margin", "padding", "inset", "border"] {
        let Some(rest) = k.strip_prefix(prop).and_then(|r| r.strip_prefix('-')) else {
            continue;
        };
        let (axis, rest) = if let Some(r) = rest.strip_prefix("inline") {
            ((start, end), r)
        } else if let Some(r) = rest.strip_prefix("block") {
            (("top", "bottom"), r)
        } else {
            continue;
        };
        // `margin-inline`/`padding-block` — mavjud qisqa yozuvlar o'zida qoladi.
        if rest.is_empty() && prop != "inset" && prop != "border" {
            return None;
        }
        let (sides, suffix): (Vec<&str>, &str) = if let Some(r) = rest.strip_prefix("-start") {
            (vec![axis.0], r)
        } else if let Some(r) = rest.strip_prefix("-end") {
            (vec![axis.1], r)
        } else {
            (vec![axis.0, axis.1], rest)
        };
        if !matches!(suffix, "" | "-width" | "-color" | "-style")
            || (prop != "border" && !suffix.is_empty())
        {
            return None;
        }
        return Some(
            sides
                .into_iter()
                .map(|side| {
                    if prop == "inset" {
                        side.to_owned()
                    } else {
                        format!("{prop}-{side}{suffix}")
                    }
                })
                .collect(),
        );
    }
    None
}

/// Hisoblagich amali: (tur, nom, qiymat) — tur 0 reset, 1 set, 2 increment.
pub type CounterOp = (u8, Rc<str>, i64);

/// `list-style-type` kalit so'zi → ichki kod (0 — none, 1..3 belgi, 4.. raqam).
/// `@counter-style` yozuvi.
#[derive(Clone, Debug, Default)]
pub struct CounterStyle {
    pub name: String,
    /// `cyclic`, `numeric`, `alphabetic`, `symbolic`, `fixed` yoki `string`.
    pub system: String,
    pub symbols: Vec<String>,
    pub prefix: String,
    pub suffix: String,
    /// `fixed` uchun birinchi qiymat.
    pub first: i64,
}

thread_local! {
    /// `@counter-style` lar (kod = 100 + indeks).
    static COUNTER_STYLES: std::cell::RefCell<Vec<CounterStyle>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Qo'shtirnoqli yoki oddiy belgilar ro'yxati: `"a" "b" c` → [a, b, c].
fn symbol_list(v: &str) -> Vec<String> {
    tokens(v)
        .into_iter()
        .map(|t| unquote(&t))
        .filter(|t| !t.is_empty())
        .collect()
}

fn unquote(t: &str) -> String {
    let t = t.trim();
    if t.len() >= 2
        && (t.starts_with('"') && t.ends_with('"') || t.starts_with('\'') && t.ends_with('\''))
    {
        t[1..t.len() - 1].to_owned()
    } else {
        t.to_owned()
    }
}

/// `@counter-style nom { system; symbols; prefix; suffix }` ni ro'yxatga oladi.
pub fn register_counter_style(name: &str, get: &dyn Fn(&str) -> Option<String>) {
    let system = get("system").unwrap_or_else(|| "symbolic".into());
    let mut words = system.split_whitespace();
    let sys = words.next().unwrap_or("symbolic").to_owned();
    let first = words.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    let cs = CounterStyle {
        name: name.to_owned(),
        system: sys.clone(),
        symbols: get("symbols").map(|s| symbol_list(&s)).unwrap_or_default(),
        prefix: get("prefix").map(|s| unquote(&s)).unwrap_or_default(),
        suffix: get("suffix").map(|s| unquote(&s)).unwrap_or_else(|| {
            if sys == "cyclic" {
                " ".into()
            } else {
                ". ".into()
            }
        }),
        first,
    };
    if cs.symbols.is_empty() {
        return;
    }
    COUNTER_STYLES.with_borrow_mut(|v| match v.iter_mut().find(|c| c.name == name) {
        Some(c) => *c = cs,
        None => v.push(cs),
    });
}

/// Maxsus hisoblagich uslubi (kod ≥ 100).
pub fn counter_style(kind: u8) -> Option<CounterStyle> {
    let i = usize::from(kind.checked_sub(100)?);
    COUNTER_STYLES.with_borrow(|v| v.get(i).cloned())
}

/// Maxsus uslubdagi raqam matni (prefiks/suffikssiz).
pub fn custom_counter_text(n: i64, cs: &CounterStyle) -> String {
    let s = &cs.symbols;
    let k = s.len() as i64;
    match cs.system.as_str() {
        "string" => s[0].clone(),
        "cyclic" => s[(n - 1).rem_euclid(k) as usize].clone(),
        "fixed" => {
            let i = n - cs.first;
            if (0..k).contains(&i) {
                s[i as usize].clone()
            } else {
                n.to_string()
            }
        }
        "numeric" if k >= 2 => {
            let mut m = n.abs();
            let mut out = Vec::new();
            loop {
                out.push(s[(m % k) as usize].as_str());
                m /= k;
                if m == 0 {
                    break;
                }
            }
            out.reverse();
            format!("{}{}", if n < 0 { "-" } else { "" }, out.concat())
        }
        "alphabetic" if k >= 2 && n > 0 => {
            let mut m = n;
            let mut out = Vec::new();
            while m > 0 {
                m -= 1;
                out.push(s[(m % k) as usize].as_str());
                m /= k;
            }
            out.reverse();
            out.concat()
        }
        // symbolic: belgi har aylanishda takrorlanadi (*, **, ***).
        _ if n > 0 => s[((n - 1) % k) as usize].repeat(((n - 1) / k + 1) as usize),
        _ => n.to_string(),
    }
}

pub fn list_kind(t: &str) -> Option<u8> {
    // `list-style-type: "→ "` — satr belgi.
    if t.starts_with('"') || t.starts_with('\'') {
        let name = t.to_owned();
        let sym = unquote(t);
        return COUNTER_STYLES.with_borrow_mut(|v| {
            let i = match v.iter().position(|c| c.name == name) {
                Some(i) => i,
                None => {
                    v.push(CounterStyle {
                        name,
                        system: "string".into(),
                        symbols: vec![sym],
                        ..Default::default()
                    });
                    v.len() - 1
                }
            };
            u8::try_from(100 + i).ok()
        });
    }
    if let Some(i) = COUNTER_STYLES.with_borrow(|v| v.iter().position(|c| c.name == t)) {
        return u8::try_from(100 + i).ok();
    }
    Some(match t {
        "none" => 0,
        "disc" => 1,
        "circle" => 2,
        "square" => 3,
        "decimal" => 4,
        "decimal-leading-zero" => 5,
        "lower-alpha" | "lower-latin" => 6,
        "upper-alpha" | "upper-latin" => 7,
        "lower-roman" => 8,
        "upper-roman" => 9,
        "lower-greek" => 10,
        _ => return None,
    })
}

/// `counter-reset: a 2 b` → amallar; boshqa turdagi oldingi amallar saqlanadi.
fn counter_ops(
    v: &str,
    kind: u8,
    default: i64,
    prev: Option<Rc<[CounterOp]>>,
) -> Option<Rc<[CounterOp]>> {
    let mut out: Vec<CounterOp> = prev
        .map(|p| p.iter().filter(|o| o.0 != kind).cloned().collect())
        .unwrap_or_default();
    if v != "none" {
        let words: Vec<&str> = v.split_whitespace().collect();
        let mut i = 0;
        while i < words.len() {
            let name = words[i];
            i += 1;
            if name.parse::<i64>().is_ok() {
                continue;
            }
            let n = words.get(i).and_then(|w| w.parse::<i64>().ok());
            if n.is_some() {
                i += 1;
            }
            out.push((kind, name.into(), n.unwrap_or(default)));
        }
    }
    (!out.is_empty()).then(|| out.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENV: Env = Env {
        root_font: 15.0,
        vw: 400.0,
        vh: 800.0,
        cq: (400.0, 800.0),
        zoom: 1.0,
    };

    #[test]
    fn relative_and_light_dark_colors() {
        let red = Color::rgb(255, 0, 0);
        let c = parse_color("rgb(from #336699 r g b / 50%)", red).unwrap();
        assert_eq!((c.r, c.g, c.b), (0x33, 0x66, 0x99));
        assert!((c.a - 0.5).abs() < 1e-3);
        let c = parse_color("rgb(from #102030 calc(r * 2) g calc(b + 16))", red).unwrap();
        assert_eq!((c.r, c.g, c.b), (0x20, 0x20, 0x40));
        // hsl: 50% yorug'likdagi qizil → l − 25 = to'q qizil.
        let c = parse_color("hsl(from red h s calc(l - 25))", red).unwrap();
        assert_eq!((c.r, c.g, c.b), (128, 0, 0));
        set_dark(false);
        assert_eq!(parse_color("light-dark(white, black)", red).unwrap().r, 255);
        set_dark(true);
        assert_eq!(parse_color("light-dark(white, black)", red).unwrap().r, 0);
        set_dark(false);
    }

    #[test]
    fn colors() {
        let c = parse_color("#5b5bd6", Color::BLACK).unwrap();
        assert_eq!((c.r, c.g, c.b), (0x5b, 0x5b, 0xd6));
        let c = parse_color("rgb(0 0 0/.4)", Color::BLACK).unwrap();
        assert!((c.a - 0.4).abs() < 1e-4);
        let c = parse_color("color-mix(in srgb, #ffffff 50%, #000000)", Color::BLACK).unwrap();
        assert_eq!(c.r, 128);
        let rgb = |v: &str| parse_color(v, Color::BLACK).map(|c| (c.r, c.g, c.b));
        assert_eq!(rgb("RebeccaPurple"), Some((0x66, 0x33, 0x99)));
        assert_eq!(rgb("tomato"), Some((255, 99, 71)));
        assert_eq!(rgb("hsl(120, 100%, 25%)"), Some((0, 128, 0)));
        assert_eq!(rgb("hsl(0.5turn 100% 50%)"), Some((0, 255, 255)));
        assert_eq!(rgb("hwb(0 0% 0%)"), Some((255, 0, 0)));
        assert_eq!(rgb("hwb(90 50% 50%)"), Some((128, 128, 128)));
        assert_eq!(rgb("oklch(62.8% 0.2577 29.23)"), Some((255, 0, 0)));
        assert_eq!(rgb("oklab(1 0 0)"), Some((255, 255, 255)));
        let lab = rgb("lab(54.29 80.82 69.89)").unwrap();
        assert!(lab.0 > 250 && lab.1 < 10 && lab.2 < 10, "{lab:?}");
        let c = parse_color("hsl(240 100% 50% / 25%)", Color::BLACK).unwrap();
        assert!((c.a - 0.25).abs() < 1e-4 && c.b == 255);
        assert_eq!(parse_color("nocolor", Color::BLACK), None);
    }

    #[test]
    fn lengths_vars_and_shorthands() {
        assert_eq!(parse_len("2rem", 10.0, ENV).resolve(0.0), Some(30.0));
        assert_eq!(
            parse_len("calc(100% - 20px)", 10.0, ENV).resolve(200.0),
            Some(180.0)
        );
        let mut vars = HashMap::new();
        vars.insert("--a".to_owned(), "4px".to_owned());
        assert_eq!(substitute("var(--a) var(--b, 2px)", &vars), "4px 2px");
        let parent = Style::initial();
        let decls = vec![
            Decl {
                name: "padding".into(),
                value: "0 20px".into(),
                important: false,
            },
            Decl {
                name: "flex".into(),
                value: "1".into(),
                important: false,
            },
            Decl {
                name: "font".into(),
                value: "15px/1.5 sans".into(),
                important: false,
            },
            Decl {
                name: "background".into(),
                value: "transparent center/14px no-repeat".into(),
                important: false,
            },
        ];
        let s = compute("div", &decls, &[], &parent, ENV);
        assert_eq!(s.padding[1].resolve(0.0), Some(20.0));
        assert_eq!(s.grow, 1.0);
        assert_eq!(s.basis, Len::ZERO);
        assert_eq!(s.line_height, 22.5);
        assert_eq!(s.bg_size, Some((14.0, 14.0)));
    }

    #[test]
    fn svg_data_url_icon() {
        let img = parse_image("url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath d='M3.5 8.5l3 3 6-7' fill='none' stroke='white' stroke-width='2.4'/%3E%3C/svg%3E\")").unwrap();
        match img {
            Image::Svg {
                path,
                view,
                stroke,
                fill,
            } => {
                assert_eq!(path, "M3.5 8.5l3 3 6-7");
                assert_eq!(view, 16.0);
                assert_eq!(stroke.map(|s| s.1), Some(2.4));
                assert!(fill.is_none());
            }
            Image::Dot { .. } | Image::Raster(_) => panic!(),
        }
    }
}
