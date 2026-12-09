//! # Animatsiyalar: `@keyframes` va `transition`
//!
//! Brauzerdagidek ishlaydi, lekin faqat chizish uchun muhim xossalar uchun:
//! shaffoflik, siljish (`translate`), fon / matn / chegara rangi, kenglik va
//! balandlik. Har kadrda hisoblangan uslub [`Animator::apply`] orqali o'tadi:
//!
//! - **transition** — qiymat o'zgarsa, eski ko'rinayotgan qiymatdan yangisiga
//!   `duration` davomida silliq o'tadi (yarim yo'lda yana o'zgarsa — shu joydan);
//! - **animation** — element paydo bo'lganda (yoki `animation-name` o'zgarganda)
//!   kalit kadrlar bo'yicha bir marta o'ynaydi.
//!
//! `prefers-reduced-motion` so'rovi mos kelmaydi, ya'ni harakat yoqilgan.

use std::collections::{HashMap, HashSet};

use nur::backend::NodeId;

use crate::css::{Decl, Keyframes};
use crate::raster::Color;
use crate::style::{self, Env, Len, Style};

/// Vaqt funksiyasi: `cubic-bezier(x1, y1, x2, y2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Easing(pub f32, pub f32, pub f32, pub f32);

impl Easing {
    pub const EASE: Easing = Easing(0.25, 0.1, 0.25, 1.0);
    pub const LINEAR: Easing = Easing(0.0, 0.0, 1.0, 1.0);

    pub fn parse(v: &str) -> Option<Easing> {
        Some(match v {
            "ease" => Self::EASE,
            "linear" => Self::LINEAR,
            "ease-in" => Easing(0.42, 0.0, 1.0, 1.0),
            "ease-out" => Easing(0.0, 0.0, 0.58, 1.0),
            "ease-in-out" => Easing(0.42, 0.0, 0.58, 1.0),
            _ => {
                let args = v.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
                let n: Vec<f32> = args
                    .split(',')
                    .filter_map(|a| a.trim().parse().ok())
                    .collect();
                if n.len() != 4 {
                    return None;
                }
                Easing(n[0].clamp(0.0, 1.0), n[1], n[2].clamp(0.0, 1.0), n[3])
            }
        })
    }

    /// Vaqt ulushi `x` (0..1) → harakat ulushi.
    pub fn at(self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        if self == Self::LINEAR {
            return x;
        }
        let Easing(x1, y1, x2, y2) = self;
        let bez = |a: f32, b: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // x(t) = x ni Nyuton usuli bilan yechamiz, kerak bo'lsa — ikkiga bo'lish.
        let mut t = x;
        for _ in 0..8 {
            let err = bez(x1, x2, t) - x;
            if err.abs() < 1e-4 {
                return bez(y1, y2, t);
            }
            let u = 1.0 - t;
            let d = 3.0 * u * u * x1 + 6.0 * u * t * (x2 - x1) + 3.0 * t * t * (1.0 - x2);
            if d.abs() < 1e-6 {
                break;
            }
            t = (t - err / d).clamp(0.0, 1.0);
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..30 {
            t = (lo + hi) / 2.0;
            if bez(x1, x2, t) < x {
                lo = t;
            } else {
                hi = t;
            }
        }
        bez(y1, y2, t)
    }
}

/// `animation: <nom> <davomiylik> <vaqt funksiyasi> <kechikish>`.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimSpec {
    pub name: String,
    pub dur: f32,
    pub delay: f32,
    pub ease: Easing,
    /// `animation-iteration-count` (`infinite` — `f32::INFINITY`).
    pub iterations: f32,
    /// `animation-direction`: 0 normal, 1 reverse, 2 alternate, 3 alternate-reverse.
    pub direction: u8,
    /// `animation-fill-mode`: 1-bit — forwards, 2-bit — backwards.
    pub fill: u8,
    /// `animation-play-state: paused`.
    pub paused: bool,
    /// `animation-timeline`: 0 vaqt, 1 `scroll()` (eng yaqin), 2 `scroll(root)`,
    /// 3 `scroll(self)`, 4 `view()`.
    pub timeline: u8,
    /// `animation-range`: (bosqich, ulush) boshi va oxiri — bosqich: 0 cover,
    /// 1 contain, 2 entry, 3 exit, 4 entry-crossing, 5 exit-crossing.
    pub range: [(u8, f32); 2],
}

/// Standart `animation-range: normal` (cover 0% … cover 100%).
pub const RANGE_NORMAL: [(u8, f32); 2] = [(0, 0.0), (0, 1.0)];

fn range_phase(w: &str) -> Option<u8> {
    Some(match w {
        "cover" => 0,
        "contain" => 1,
        "entry" => 2,
        "exit" => 3,
        "entry-crossing" => 4,
        "exit-crossing" => 5,
        _ => return None,
    })
}

/// `entry 10%` yoki `entry` (`def` — foizsiz bo'lsa ulush).
fn range_point(t: &[&str], def: f32) -> Option<(u8, f32)> {
    let ph = range_phase(t.first()?)?;
    let pct = t
        .get(1)
        .and_then(|p| p.strip_suffix('%'))
        .and_then(|p| p.parse::<f32>().ok())
        .map_or(def, |p| p / 100.0);
    Some((ph, pct))
}

/// `animation-range: entry 10% exit 90%` / `contain` / `normal`.
pub fn parse_range(v: &str) -> [(u8, f32); 2] {
    let t: Vec<&str> = v.split_whitespace().collect();
    if t.is_empty() || t[0] == "normal" {
        return RANGE_NORMAL;
    }
    let has_pct = t.get(1).is_some_and(|x| x.ends_with('%'));
    let start = range_point(&t, 0.0).unwrap_or((0, 0.0));
    let rest = &t[if has_pct { 2 } else { 1 }..];
    let end = if rest.is_empty() {
        (start.0, 1.0)
    } else {
        range_point(rest, 1.0).unwrap_or((0, 1.0))
    };
    [start, end]
}

impl AnimSpec {
    /// Bitta kalit so'zni qo'llaydi (qisqa yozuv va alohida xossalar uchun umumiy).
    fn keyword(&mut self, w: &str) -> bool {
        match w {
            "infinite" => self.iterations = f32::INFINITY,
            "normal" => self.direction = 0,
            "reverse" => self.direction = 1,
            "alternate" => self.direction = 2,
            "alternate-reverse" => self.direction = 3,
            "forwards" => self.fill = 1,
            "backwards" => self.fill = 2,
            "both" => self.fill = 3,
            "running" => self.paused = false,
            "paused" => self.paused = true,
            "none" | "initial" => {}
            _ => {
                if let Ok(n) = w.parse::<f32>() {
                    self.iterations = n.max(0.0);
                } else {
                    return false;
                }
            }
        }
        true
    }

    /// `animation-*` alohida xossasi (`animation` qisqa yozuvidan keyin).
    pub fn longhand(spec: Option<AnimSpec>, k: &str, v: &str) -> Option<AnimSpec> {
        let first = crate::css::split_top(v, b',').into_iter().next()?.trim();
        let mut s = spec.unwrap_or(AnimSpec {
            name: String::new(),
            dur: 0.0,
            delay: 0.0,
            ease: Easing::EASE,
            iterations: 1.0,
            direction: 0,
            fill: 0,
            paused: false,
            timeline: 0,
            range: RANGE_NORMAL,
        });
        match k {
            "animation-name" => {
                s.name = if first == "none" {
                    String::new()
                } else {
                    first.to_owned()
                }
            }
            "animation-duration" => s.dur = time(first).unwrap_or(0.0),
            "animation-delay" => s.delay = time(first).unwrap_or(0.0),
            "animation-timing-function" => s.ease = Easing::parse(first).unwrap_or(Easing::EASE),
            "animation-range" => s.range = parse_range(first),
            "animation-range-start" => {
                let t: Vec<&str> = first.split_whitespace().collect();
                s.range[0] = range_point(&t, 0.0).unwrap_or((0, 0.0));
            }
            "animation-range-end" => {
                let t: Vec<&str> = first.split_whitespace().collect();
                s.range[1] = range_point(&t, 1.0).unwrap_or((0, 1.0));
            }
            "animation-timeline" => {
                let f = first.replace(' ', "");
                s.timeline = match f.as_str() {
                    "scroll()" | "scroll(nearest)" | "scroll(block)" | "scroll(y)" => 1,
                    "scroll(root)" => 2,
                    "scroll(self)" => 3,
                    v if v.starts_with("view(") => 4,
                    _ => 0,
                };
            }
            _ => {
                s.keyword(first);
            }
        }
        Some(s)
    }

    /// Vaqt bo'yicha holat: `el` — kechikishdan keyingi vaqt. Natija: kalit kadrlar
    /// bo'ylab ulush (0..1) yoki `None` (ta'sir yo'q), va tugadimi.
    fn progress(&self, el: f32) -> (Option<f32>, bool) {
        let total = self.dur * self.iterations;
        let dir = |iter: f32, frac: f32| {
            let odd = (iter as u64) % 2 == 1;
            let rev = match self.direction {
                1 => true,
                2 => odd,
                3 => !odd,
                _ => false,
            };
            if rev { 1.0 - frac } else { frac }
        };
        if el < 0.0 {
            return ((self.fill & 2 != 0).then(|| dir(0.0, 0.0)), false);
        }
        if el >= total {
            if self.fill & 1 == 0 {
                return (None, true);
            }
            // Oxirgi takror oxiri (kasr takrorda — shu nuqta).
            let frac = self.iterations.fract();
            let (iter, frac) = if frac == 0.0 {
                ((self.iterations - 1.0).max(0.0), 1.0)
            } else {
                (self.iterations.floor(), frac)
            };
            return (Some(dir(iter, frac)), true);
        }
        let iter = (el / self.dur).floor();
        let frac = (el - iter * self.dur) / self.dur;
        (Some(dir(iter, frac)), false)
    }
}

/// `transition` ro'yxatining bitta bandi.
#[derive(Clone, Debug, PartialEq)]
pub struct TransSpec {
    pub prop: String,
    pub dur: f32,
    pub delay: f32,
    pub ease: Easing,
    /// `transition-behavior: allow-discrete` (`display` ham o'tishda qatnashadi).
    pub discrete: bool,
}

/// `.2s`, `200ms` → millisekund.
fn time(v: &str) -> Option<f32> {
    if let Some(ms) = v.strip_suffix("ms") {
        ms.parse().ok()
    } else {
        v.strip_suffix('s')?.parse::<f32>().ok().map(|s| s * 1000.0)
    }
}

/// Bitta band: vaqtlar, vaqt funksiyasi va qolgan so'zlar.
fn parts(v: &str) -> (Vec<f32>, Easing, Vec<String>) {
    let (mut times, mut ease, mut words) = (Vec::new(), Easing::EASE, Vec::new());
    for t in style::tokens(v) {
        if let Some(ms) = time(&t) {
            times.push(ms);
        } else if let Some(e) = Easing::parse(&t) {
            ease = e;
        } else {
            words.push(t);
        }
    }
    (times, ease, words)
}

pub fn parse_animation(v: &str) -> Option<AnimSpec> {
    // Bir nechta animatsiyadan faqat birinchisi.
    let first = crate::css::split_top(v, b',').into_iter().next()?.trim();
    let (times, ease, words) = parts(first);
    const KEYWORDS: [&str; 12] = [
        "none",
        "infinite",
        "forwards",
        "backwards",
        "both",
        "normal",
        "reverse",
        "alternate",
        "alternate-reverse",
        "running",
        "paused",
        "initial",
    ];
    let name = words
        .iter()
        .find(|w| !KEYWORDS.contains(&w.as_str()) && w.parse::<f32>().is_err())?
        .clone();
    let dur = times.first().copied().unwrap_or(0.0);
    let mut spec = AnimSpec {
        name,
        dur,
        delay: times.get(1).copied().unwrap_or(0.0),
        ease,
        iterations: 1.0,
        direction: 0,
        fill: 0,
        paused: false,
        timeline: 0,
        range: RANGE_NORMAL,
    };
    for w in &words {
        if *w != spec.name {
            spec.keyword(w);
        }
    }
    // Davomiyliksiz ham saqlanadi: `animation-timeline: scroll()` bilan ishlatiladi.
    Some(spec)
}

pub fn parse_transition(v: &str) -> Vec<TransSpec> {
    crate::css::split_top(v, b',')
        .into_iter()
        .filter_map(|item| {
            let (times, ease, words) = parts(item.trim());
            let discrete = words.iter().any(|w| w == "allow-discrete");
            let prop = words
                .into_iter()
                .find(|w| w != "allow-discrete" && w != "normal")
                .unwrap_or_else(|| "all".into());
            let dur = times.first().copied().unwrap_or(0.0);
            (prop != "none" && dur > 0.0).then(|| TransSpec {
                prop,
                dur,
                delay: times.get(1).copied().unwrap_or(0.0),
                ease,
                discrete,
            })
        })
        .collect()
}

// ───────────────────────── Animatsiya qilinadigan qiymatlar ─────────────────────────

const PROPS: usize = 12;
const OPACITY: usize = 0;
const TRANSFORM: usize = 1;
const BG: usize = 2;
const COLOR: usize = 3;
const BORDER: usize = 4;
const WIDTH: usize = 5;
const HEIGHT: usize = 6;
const INSET: usize = 7;
const RADIUS: usize = 8;
const MAX_SIZE: usize = 9;
const MARGIN: usize = 10;
const PADDING: usize = 11;

/// CSS xossa nomi → bizning indekslarimiz.
fn covers(prop: &str, i: usize) -> bool {
    match prop {
        "all" => true,
        "opacity" => i == OPACITY,
        "transform" | "translate" | "scale" | "rotate" => i == TRANSFORM,
        "top" | "right" | "bottom" | "left" | "inset" => i == INSET,
        "border-radius" => i == RADIUS,
        "max-height" | "max-width" => i == MAX_SIZE,
        p if p.starts_with("margin") => i == MARGIN,
        p if p.starts_with("padding") => i == PADDING,
        "background" | "background-color" => i == BG,
        "color" => i == COLOR,
        "border" | "border-color" => i == BORDER,
        "width" => i == WIDTH,
        "height" => i == HEIGHT,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vals {
    opacity: f32,
    tx: Len,
    ty: Len,
    sx: f32,
    sy: f32,
    rot: f32,
    skew: (f32, f32),
    bg: Color,
    color: Color,
    border: Color,
    width: Len,
    height: Len,
    inset: [Len; 4],
    radius: [f32; 4],
    max: (Len, Len),
    margin: [Len; 4],
    padding: [Len; 4],
}

fn lerp4(a: [Len; 4], b: [Len; 4], t: f32) -> [Len; 4] {
    std::array::from_fn(|k| lerp_len(a[k], b[k], t))
}

fn lerp_len(a: Len, b: Len, t: f32) -> Len {
    match (a, b) {
        (Len::Val { px: p0, pct: q0 }, Len::Val { px: p1, pct: q1 }) => Len::Val {
            px: p0 + (p1 - p0) * t,
            pct: q0 + (q1 - q0) * t,
        },
        // `auto` bilan oraliq qiymat yo'q — darhol yangisi.
        _ => b,
    }
}

impl Vals {
    fn of(s: &Style) -> Self {
        Self {
            opacity: s.opacity,
            tx: s.translate.0,
            ty: s.translate.1,
            sx: s.scale.0,
            sy: s.scale.1,
            rot: s.rotate,
            skew: s.skew,
            bg: s.bg,
            color: s.color,
            border: s.border_color,
            width: s.width,
            height: s.height,
            inset: s.inset,
            radius: s.radius,
            max: (s.max_w, s.max_h),
            margin: s.margin,
            padding: s.padding,
        }
    }

    fn write(&self, s: &mut Style) {
        s.opacity = self.opacity;
        s.translate = (self.tx, self.ty);
        s.scale = (self.sx, self.sy);
        s.rotate = self.rot;
        s.skew = self.skew;
        s.bg = self.bg;
        s.color = self.color;
        s.border_color = self.border;
        s.width = self.width;
        s.height = self.height;
        s.inset = self.inset;
        s.radius = self.radius;
        (s.max_w, s.max_h) = self.max;
        s.margin = self.margin;
        s.padding = self.padding;
    }

    fn same(&self, o: &Vals, i: usize) -> bool {
        match i {
            OPACITY => self.opacity == o.opacity,
            TRANSFORM => {
                self.tx == o.tx
                    && self.ty == o.ty
                    && self.sx == o.sx
                    && self.sy == o.sy
                    && self.rot == o.rot
                    && self.skew == o.skew
            }
            BG => self.bg == o.bg,
            COLOR => self.color == o.color,
            BORDER => self.border == o.border,
            WIDTH => self.width == o.width,
            HEIGHT => self.height == o.height,
            INSET => self.inset == o.inset,
            RADIUS => self.radius == o.radius,
            MAX_SIZE => self.max == o.max,
            MARGIN => self.margin == o.margin,
            _ => self.padding == o.padding,
        }
    }

    /// `i`-xossani `a` → `b` orasida `t` ulushda.
    fn lerp(&mut self, a: &Vals, b: &Vals, i: usize, t: f32) {
        match i {
            OPACITY => self.opacity = a.opacity + (b.opacity - a.opacity) * t,
            TRANSFORM => {
                self.tx = lerp_len(a.tx, b.tx, t);
                self.ty = lerp_len(a.ty, b.ty, t);
                self.sx = a.sx + (b.sx - a.sx) * t;
                self.sy = a.sy + (b.sy - a.sy) * t;
                self.rot = a.rot + (b.rot - a.rot) * t;
                self.skew = (
                    a.skew.0 + (b.skew.0 - a.skew.0) * t,
                    a.skew.1 + (b.skew.1 - a.skew.1) * t,
                );
            }
            BG => self.bg = a.bg.mix(b.bg, t),
            COLOR => self.color = a.color.mix(b.color, t),
            BORDER => self.border = a.border.mix(b.border, t),
            WIDTH => self.width = lerp_len(a.width, b.width, t),
            HEIGHT => self.height = lerp_len(a.height, b.height, t),
            INSET => self.inset = lerp4(a.inset, b.inset, t),
            RADIUS => {
                self.radius =
                    std::array::from_fn(|k| a.radius[k] + (b.radius[k] - a.radius[k]) * t);
            }
            MAX_SIZE => self.max = (lerp_len(a.max.0, b.max.0, t), lerp_len(a.max.1, b.max.1, t)),
            MARGIN => self.margin = lerp4(a.margin, b.margin, t),
            _ => self.padding = lerp4(a.padding, b.padding, t),
        }
    }
}

#[derive(Clone, Copy)]
struct Tr {
    from: Vals,
    to: Vals,
    start: f32,
    dur: f32,
    delay: f32,
    ease: Easing,
}

impl Tr {
    /// Ulush (0..1) yoki `None` — tugagan.
    fn progress(&self, now: f32) -> Option<f32> {
        let el = now - self.start - self.delay;
        (el < self.dur).then(|| self.ease.at((el / self.dur).max(0.0)))
    }
}

struct NodeTrans {
    target: Vals,
    running: [Option<Tr>; PROPS],
}

impl NodeTrans {
    /// Hozir ko'rinayotgan qiymatlar.
    fn shown(&self, now: f32) -> Vals {
        let mut v = self.target;
        for (i, tr) in self.running.iter().enumerate() {
            if let Some(tr) = tr
                && let Some(t) = tr.progress(now)
            {
                v.lerp(&tr.from, &tr.to, i, t);
            }
        }
        v
    }
}

struct Running {
    name: String,
    start: f32,
    done: bool,
    /// To'xtatilgan (`paused`) paytdagi o'tgan vaqt.
    held: Option<f32>,
}

/// Barcha elementlarning animatsiya holati (kadrdan kadrga saqlanadi).
#[derive(Default)]
pub struct Animator {
    now: f32,
    trans: HashMap<NodeId, NodeTrans>,
    anims: HashMap<(NodeId, usize), Running>,
    seen: HashSet<NodeId>,
    active: bool,
    /// Aylanuvchi elementlar: tugun → (siljish, eng katta siljish) — `scroll()` uchun.
    pub scrollers: HashMap<NodeId, (f32, f32)>,
    /// Oldingi kadrdagi qutilar (ekran koordinatalari) — `view()` uchun.
    pub rects: HashMap<NodeId, crate::layout::Rect>,
    /// Hujjat ildizi va ko'rinish oynasi.
    pub root: Option<NodeId>,
    pub view: Option<crate::layout::Rect>,
    /// Joriy element uchun aylantirish vaqt chizig'i ulushi (0..1).
    pub timeline_p: Option<f32>,
    /// `display` o'tishi uchun: oxirgi ko'rinib turgan `display` qiymati.
    shown_display: HashMap<NodeId, style::Display>,
    /// Oldingi kadrdagi `height: auto` qiymatlari (`interpolate-size`).
    pub auto_h: HashMap<NodeId, f32>,
}

impl Animator {
    pub fn begin_frame(&mut self, now: u64) {
        self.now = now as f32;
        self.seen.clear();
        self.active = false;
    }

    /// Kadr tugadi: ko'rinmay qolgan elementlar unutiladi (qayta paydo bo'lsa —
    /// animatsiya boshidan, brauzerdagidek).
    pub fn end_frame(&mut self) {
        let seen = &self.seen;
        self.trans.retain(|id, _| seen.contains(id));
        self.anims.retain(|(id, _), _| seen.contains(id));
        self.shown_display.retain(|id, _| seen.contains(id));
    }

    /// `transition: display … allow-discrete`: element `display: none` bo'lsa ham
    /// o'tishlar tugaguncha oldingi `display` bilan ko'rinib turadi.
    pub fn discrete_display(&mut self, id: NodeId, s: &mut Style) -> bool {
        let discrete = s
            .transitions
            .iter()
            .any(|t| t.discrete && (t.prop == "display" || t.prop == "all"));
        if s.display != style::Display::None {
            if discrete {
                self.shown_display.insert(id, s.display);
            } else {
                self.shown_display.remove(&id);
            }
            return false;
        }
        match self.shown_display.get(&id) {
            Some(d) if discrete => {
                s.display = *d;
                true
            }
            _ => false,
        }
    }

    /// Chiqish o'tishi tugadimi (yashirish mumkin).
    pub fn exit_done(&mut self, id: NodeId) -> bool {
        let running = self
            .trans
            .get(&id)
            .is_some_and(|e| e.running.iter().any(Option::is_some));
        if !running {
            self.shown_display.remove(&id);
        }
        !running
    }

    /// Kamida bitta animatsiya davom etyaptimi (keyingi kadr kerak).
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Hisoblangan uslubga animatsiyalarning joriy holatini qo'llaydi.
    pub fn apply(&mut self, id: NodeId, s: &mut Style, keyframes: &Keyframes, env: Env) {
        self.apply_from(id, s, keyframes, env, None);
    }

    /// Element hali kuzatilmayaptimi (yangi paydo bo'lgan — `@starting-style` uchun).
    pub fn is_new(&self, id: NodeId) -> bool {
        !self.trans.contains_key(&id) && !self.seen.contains(&id)
    }

    /// [`Self::apply`]; `start` — yangi element uchun boshlang'ich uslub
    /// (`@starting-style`): o'tish undan joriy uslubga boshlanadi.
    pub fn apply_from(
        &mut self,
        id: NodeId,
        s: &mut Style,
        keyframes: &Keyframes,
        env: Env,
        start: Option<&Style>,
    ) {
        self.seen.insert(id);
        let now = self.now;
        let target = Vals::of(s);
        let mut shown = target;
        // ── transition ──
        if !s.transitions.is_empty() || self.trans.contains_key(&id) {
            let e = self.trans.entry(id).or_insert(NodeTrans {
                target: start.map_or(target, Vals::of),
                running: [None; PROPS],
            });
            if e.target != target {
                let current = e.shown(now);
                for i in 0..PROPS {
                    if e.target.same(&target, i) {
                        continue;
                    }
                    let spec = s.transitions.iter().rev().find(|t| covers(&t.prop, i));
                    // `interpolate-size: allow-keywords`: `auto` — o'lchangan qiymat.
                    let (mut from, mut to) = (current, target);
                    if i == HEIGHT
                        && s.interp_size
                        && let Some(h) = self.auto_h.get(&id)
                    {
                        if from.height == Len::Auto {
                            from.height = Len::px(*h);
                        }
                        if to.height == Len::Auto {
                            to.height = Len::px(*h);
                        }
                    }
                    e.running[i] = spec.map(|t| Tr {
                        from,
                        to,
                        start: now,
                        dur: t.dur,
                        delay: t.delay,
                        ease: t.ease,
                    });
                }
                e.target = target;
            }
            for (i, slot) in e.running.iter_mut().enumerate() {
                if let Some(tr) = slot {
                    match tr.progress(now) {
                        Some(t) => {
                            shown.lerp(&tr.from, &tr.to, i, t);
                            self.active = true;
                        }
                        None => *slot = None,
                    }
                }
            }
        }
        // ── @keyframes ──
        // Bir nechta animatsiya (`animation: a 1s, b 2s`): ketma-ket, keyingisi ustidan.
        let specs: Vec<AnimSpec> = s
            .animation
            .iter()
            .chain(s.more_anims.iter().flat_map(|m| m.iter()))
            .cloned()
            .collect();
        self.anims.retain(|(n, k), _| *n != id || *k < specs.len());
        for (k, spec) in specs.iter().enumerate() {
            let scrolled = spec.timeline != 0;
            if !keyframes.contains_key(&spec.name) || (spec.dur <= 0.0 && !scrolled) {
                self.anims.remove(&(id, k));
                continue;
            }
            // Aylantirish vaqt chizig'i: ulush to'g'ridan-to'g'ri siljishdan.
            if scrolled {
                let Some(p) = self.timeline_p else { continue };
                let mut sp = spec.clone();
                sp.dur = if spec.dur > 0.0 { spec.dur } else { 1.0 };
                if !sp.iterations.is_finite() {
                    sp.iterations = 1.0;
                }
                sp.delay = 0.0;
                let total = sp.dur * sp.iterations;
                let (p, _) = sp.progress((p.clamp(0.0, 1.0) * total).min(total * 0.99999));
                if let Some(p) = p {
                    self.sample(keyframes, &sp, p, s, &mut shown, env);
                }
                continue;
            }
            let fresh = || Running {
                name: spec.name.clone(),
                start: now,
                done: false,
                held: None,
            };
            let r = self.anims.entry((id, k)).or_insert_with(fresh);
            if r.name != spec.name {
                *r = fresh();
            }
            // `animation-play-state: paused` — vaqt to'xtaydi, davomida qaytadan.
            let el = match (spec.paused, r.held) {
                (true, Some(h)) => h,
                (true, None) => {
                    let h = now - r.start - spec.delay;
                    r.held = Some(h);
                    h
                }
                (false, Some(h)) => {
                    r.start = now - h - spec.delay;
                    r.held = None;
                    h
                }
                (false, None) => now - r.start - spec.delay,
            };
            let (p, done) = spec.progress(el);
            r.done = done;
            if let Some(p) = p {
                self.sample(keyframes, spec, p, s, &mut shown, env);
            }
            if !done && !spec.paused {
                self.active = true;
            }
        }
        shown.write(s);
    }
}

impl Animator {
    /// Kalit kadrlar bo'ylab `p` ulushdagi qiymatlar `shown` ga yoziladi.
    fn sample(
        &self,
        keyframes: &Keyframes,
        spec: &AnimSpec,
        p: f32,
        s: &Style,
        shown: &mut Vals,
        env: Env,
    ) {
        let frames = &keyframes[&spec.name];
        // Atrofdagi ikki kalit kadr.
        let next = frames
            .iter()
            .position(|(o, _)| *o >= p)
            .unwrap_or(frames.len() - 1);
        let prev = next.saturating_sub(1);
        let (o0, d0) = &frames[prev];
        let (o1, d1) = &frames[next];
        let local = if o1 > o0 { (p - o0) / (o1 - o0) } else { 1.0 };
        let t = spec.ease.at(local.clamp(0.0, 1.0));
        let mut base = s.clone();
        shown.write(&mut base);
        let a = frame_vals(&base, d0, env);
        let b = frame_vals(&base, d1, env);
        for i in 0..PROPS {
            // Kalit kadrlarda yo'q xossalar — oldingi animatsiya natijasi qoladi.
            if !a.same(shown, i) || !b.same(shown, i) {
                shown.lerp(&a, &b, i, t);
            }
        }
    }

    /// `animation-timeline` ulushi: `ancestors` — elementdan ildizgacha (o'zi birinchi).
    pub fn timeline_progress(
        &self,
        kind: u8,
        range: [(u8, f32); 2],
        ancestors: &[NodeId],
    ) -> Option<f32> {
        let frac = |n: NodeId| {
            let (off, max) = self.scrollers.get(&n).copied().unwrap_or((0.0, 0.0));
            if max > 0.0 { off / max } else { 0.0 }
        };
        let nearest = || {
            ancestors[1..]
                .iter()
                .copied()
                .find(|a| self.scrollers.contains_key(a))
        };
        match kind {
            2 => self.root.map(frac),
            3 => ancestors.first().copied().map(frac),
            4 => {
                let el = self.rects.get(ancestors.first()?)?;
                let port = nearest()
                    .filter(|n| Some(*n) != self.root)
                    .and_then(|n| self.rects.get(&n).copied())
                    .or(self.view)?;
                // `d` — element ko'rinish oynasiga kirgandan beri o'tgan masofa.
                let (p, e) = (port.h, el.h);
                let d = port.y + port.h - el.y;
                let span = |ph: u8| match ph {
                    1 => (e.min(p), e.max(p)),
                    2 => (0.0, e.min(p)),
                    3 => (e.max(p), p + e),
                    4 => (0.0, e),
                    5 => (p, p + e),
                    _ => (0.0, p + e),
                };
                let at = |(ph, f): (u8, f32)| {
                    let (a, b) = span(ph);
                    a + (b - a) * f
                };
                let (a, b) = (at(range[0]), at(range[1]));
                (b > a).then(|| ((d - a) / (b - a)).clamp(0.0, 1.0))
            }
            _ => Some(nearest().or(self.root).map_or(0.0, frac)),
        }
    }
}

/// Kalit kadr e'lonlari qo'llangan qiymatlar (yo'qlari — elementning o'zidan).
fn frame_vals(base: &Style, decls: &[Decl], env: Env) -> Vals {
    let mut s = base.clone();
    for d in decls {
        let v = style::substitute(&d.value, &s.vars);
        style::apply_decl(&mut s, &d.name, v.trim(), base, env);
    }
    Vals::of(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_endpoints_and_shape() {
        for e in [Easing::EASE, Easing::LINEAR, Easing(0.2, 0.8, 0.2, 1.0)] {
            assert!(e.at(0.0).abs() < 1e-3);
            assert!((e.at(1.0) - 1.0).abs() < 1e-3);
        }
        // ease-out: boshida tez.
        assert!(Easing::parse("ease-out").unwrap().at(0.25) > 0.35);
        assert!((Easing::LINEAR.at(0.3) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn parses_shorthands() {
        let a = parse_animation("nur-pop .24s cubic-bezier(.2,.9,.25,1.05)").unwrap();
        assert_eq!(a.name, "nur-pop");
        assert!((a.dur - 240.0).abs() < 1e-3);
        assert!(parse_animation("none").is_none());
        let t = parse_transition("background-color .2s,color 200ms ease-in,transform .08s");
        assert_eq!(t.len(), 3);
        assert_eq!(t[1].prop, "color");
        assert!((t[2].dur - 80.0).abs() < 1e-3);
        assert!(parse_transition("none").is_empty());
    }
}
