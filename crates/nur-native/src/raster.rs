//! # Rasterizer: yo'l (path) → qoplama niqobi → piksellar
//!
//! Hamma narsa — harflar, ikonkalar, yumaloq to'rtburchaklar — bitta yo'l bilan
//! chiziladi: shakl chiziqlarga bo'linadi, har bir piksel qancha qoplanganini
//! hisoblaymiz (aniq maydon, anti-aliasing bilan) va rangni shu ulushda qo'shamiz.
//!
//! Qoplama hisoblash usuli — "signed area accumulation": har bir qirra o'zi
//! kesib o'tgan piksellarga maydon ulushini yozadi, keyin qator bo'ylab
//! yig'indi olinadi. Bir xil yo'nalishdagi ustma-ust shakllar birlashadi
//! (qiymat 1 da qisiladi), teskari yo'nalishdagisi esa teshik ochadi.

/// Nuqta (piksel koordinatalarida).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// Rang: sRGB, alfa 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0.0);
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, k: f32) -> Self {
        Self {
            a: (self.a * k).clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn is_visible(self) -> bool {
        self.a > 0.003
    }

    /// Ikki rangni `t` ulushda aralashtiradi (`color-mix`, premultiplied alfa bilan:
    /// shaffof rang bilan aralashtirish faqat alfani kamaytiradi).
    pub fn mix(self, other: Color, t: f32) -> Color {
        let (wa, wb) = (self.a * (1.0 - t), other.a * t);
        let a = wa + wb;
        if a <= 0.0 {
            return Color::TRANSPARENT;
        }
        let l = |x: u8, y: u8| ((f32::from(x) * wa + f32::from(y) * wb) / a).round() as u8;
        Color {
            r: l(self.r, other.r),
            g: l(self.g, other.g),
            b: l(self.b, other.b),
            a,
        }
    }
}

/// Chiziqlarga bo'lingan shakl: bir yoki bir nechta yopiq kontur.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pub contours: Vec<Vec<Point>>,
    cur: Vec<Point>,
    /// `rounded_rect` bilan qo'shilgan shakllar (va yo'nalishi): yo'l faqat
    /// shulardan iborat bo'lsa, rasterlashsiz tez to'ldiriladi.
    shapes: Vec<(RRect, bool)>,
}

/// Yumaloq burchakli to'rtburchak (piksellarda, radiuslar cheklangan).
#[derive(Clone, Copy, Debug)]
pub struct RRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: [f32; 4],
}

/// Bir piksel qatoridagi gorizontal bo'laklar: (chap, o'ng, og'irlik).
type Spans = ([(f32, f32, f32); 8], usize);

impl RRect {
    /// `sy` balandlikdagi gorizontal kesim.
    fn span(&self, sy: f32) -> Option<(f32, f32)> {
        if sy < self.y || sy >= self.y + self.h {
            return None;
        }
        let [tl, tr, br, bl] = self.r;
        let inset = |rad: f32, d: f32| rad - (rad * rad - d * d).max(0.0).sqrt();
        let (top, bot) = (sy - self.y, self.y + self.h - sy);
        let side = |a: f32, b: f32| {
            if top < a {
                inset(a, a - top)
            } else if bot < b {
                inset(b, b - bot)
            } else {
                0.0
            }
        };
        Some((self.x + side(tl, bl), self.x + self.w - side(tr, br)))
    }

    /// `py` piksel qatorini qoplaydigan bo'laklar. Burchaksiz qatorda — bitta aniq
    /// bo'lak (og'irligi — vertikal qoplama), burchakda — 8 ta kesim.
    fn row(&self, py: f32) -> Spans {
        let mut out = ([(0.0, 0.0, 0.0); 8], 0);
        let (t, b) = (py.max(self.y), (py + 1.0).min(self.y + self.h));
        if t >= b {
            return out;
        }
        let [tl, tr, br, bl] = self.r;
        let corner = py < self.y + tl.max(tr) || py + 1.0 > self.y + self.h - bl.max(br);
        if !corner {
            out.0[0] = (self.x, self.x + self.w, b - t);
            out.1 = 1;
            return out;
        }
        for i in 0..8 {
            if let Some((l, r)) = self.span(py + (i as f32 + 0.5) / 8.0) {
                out.0[out.1] = (l, r, 0.125);
                out.1 += 1;
            }
        }
        out
    }
}

/// Piksel ustunining `spans` bilan qoplanishi.
fn span_cover(s: &Spans, px: f32) -> f32 {
    s.0[..s.1]
        .iter()
        .map(|&(l, r, w)| w * (r.min(px + 1.0) - l.max(px)).max(0.0))
        .sum()
}

/// Bo'laklar chegaralari: (eng chap, to'liq qoplangan oraliq boshi va oxiri, eng o'ng).
fn span_bounds(s: &Spans) -> (i32, i32, i32, i32) {
    let it = || s.0[..s.1].iter();
    let min_l = it().map(|v| v.0).fold(f32::MAX, f32::min);
    let max_l = it().map(|v| v.0).fold(f32::MIN, f32::max);
    let min_r = it().map(|v| v.1).fold(f32::MAX, f32::min);
    let max_r = it().map(|v| v.1).fold(f32::MIN, f32::max);
    let full = it().map(|v| v.2).sum::<f32>() >= 0.999;
    let (fa, fb) = if full {
        (max_l.ceil() as i32, min_r.floor() as i32)
    } else {
        (0, 0)
    };
    (min_l.floor() as i32, fa, fb.max(fa), max_r.ceil() as i32)
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, p: Point) {
        self.flush();
        self.cur.push(p);
    }

    pub fn line_to(&mut self, p: Point) {
        self.cur.push(p);
    }

    pub fn last(&self) -> Option<Point> {
        self.cur.last().copied()
    }

    pub fn quad_to(&mut self, c: Point, p: Point) {
        let Some(p0) = self.last() else {
            return self.move_to(p);
        };
        let n = segments(dist(p0, c) + dist(c, p));
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let mt = 1.0 - t;
            self.cur.push(pt(
                mt * mt * p0.x + 2.0 * mt * t * c.x + t * t * p.x,
                mt * mt * p0.y + 2.0 * mt * t * c.y + t * t * p.y,
            ));
        }
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) {
        let Some(p0) = self.last() else {
            return self.move_to(p);
        };
        let n = segments(dist(p0, c1) + dist(c1, c2) + dist(c2, p));
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let mt = 1.0 - t;
            let (a, b, c, d) = (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
            self.cur.push(pt(
                a * p0.x + b * c1.x + c * c2.x + d * p.x,
                a * p0.y + b * c1.y + c * c2.y + d * p.y,
            ));
        }
    }

    pub fn close(&mut self) {
        self.flush();
    }

    fn flush(&mut self) {
        if self.cur.len() > 1 {
            self.contours.push(std::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
    }

    /// Yo'lni tugatadi (ochiq kontur ham yopiq deb hisoblanadi).
    pub fn finish(mut self) -> Self {
        self.flush();
        self
    }

    /// Yumaloq burchakli to'rtburchak (`r` — har bir burchak: chap-yuqori,
    /// o'ng-yuqori, o'ng-past, chap-past). `ccw` — teskari yo'nalish (teshik uchun).
    pub fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: [f32; 4], ccw: bool) {
        self.shaped_rect(x, y, w, h, r, ccw, 0);
    }

    /// `corner-shape`: 0 round, 1 bevel, 2 notch, 3 scoop, 4 squircle, 5 square.
    #[allow(clippy::too_many_arguments)]
    pub fn shaped_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: [f32; 4],
        ccw: bool,
        shape: u8,
    ) {
        let max = (w.min(h) / 2.0).max(0.0);
        let r = if shape == 5 {
            [0.0; 4]
        } else {
            r.map(|v| v.clamp(0.0, max))
        };
        let shape = if shape == 5 { 0 } else { shape };
        if shape == 0 || r.iter().all(|v| *v <= 0.01) {
            self.shapes.push((RRect { x, y, w, h, r }, ccw));
        }
        let mut pts = Vec::with_capacity(48);
        // Burchak markazlari va boshlang'ich burchaklar (soat yo'nalishida, y pastga).
        let corners = [
            (x + w - r[1], y + r[1], r[1], -90.0f32),
            (x + w - r[2], y + h - r[2], r[2], 0.0),
            (x + r[3], y + h - r[3], r[3], 90.0),
            (x + r[0], y + r[0], r[0], 180.0),
        ];
        for (cx, cy, rad, start) in corners {
            if rad <= 0.01 {
                let (dx, dy) = match start as i32 {
                    -90 => (rad, -rad),
                    0 => (rad, rad),
                    90 => (-rad, rad),
                    _ => (-rad, -rad),
                };
                pts.push(pt(cx + dx, cy + dy));
                continue;
            }
            let n = segments(rad * 1.6).max(2);
            let arc = |deg: f32| {
                let a = deg.to_radians();
                (cx + rad * a.cos(), cy + rad * a.sin())
            };
            let (ps, pe) = (arc(start), arc(start + 90.0));
            match shape {
                1 => {
                    pts.push(pt(ps.0, ps.1));
                    pts.push(pt(pe.0, pe.1));
                }
                2 => {
                    // Notch: ichkariga to'g'ri burchakli kesik.
                    pts.push(pt(ps.0, ps.1));
                    pts.push(pt(cx, cy));
                    pts.push(pt(pe.0, pe.1));
                }
                3 => {
                    // Scoop: yoyning vatar o'rtasiga nisbatan aksi — botiq yoy.
                    for i in 0..=n {
                        let p = arc(start + 90.0 - 90.0 * i as f32 / n as f32);
                        pts.push(pt(ps.0 + pe.0 - p.0, ps.1 + pe.1 - p.1));
                    }
                }
                4 => {
                    // Squircle: superellips (n = 4).
                    for i in 0..=n {
                        let a = (start + 90.0 * i as f32 / n as f32).to_radians();
                        let (c, s) = (a.cos(), a.sin());
                        pts.push(pt(
                            cx + rad * c.signum() * c.abs().sqrt(),
                            cy + rad * s.signum() * s.abs().sqrt(),
                        ));
                    }
                }
                _ => {
                    for i in 0..=n {
                        let p = arc(start + 90.0 * i as f32 / n as f32);
                        pts.push(pt(p.0, p.1));
                    }
                }
            }
        }
        if ccw {
            pts.reverse();
        }
        self.flush();
        self.contours.push(pts);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32) {
        self.rounded_rect(cx - r, cy - r, 2.0 * r, 2.0 * r, [r; 4], false);
    }

    /// Yo'l faqat yumaloq to'rtburchaklardan iboratmi.
    fn rrects(&self) -> Option<&[(RRect, bool)]> {
        (self.cur.is_empty() && self.contours.len() == self.shapes.len())
            .then_some(self.shapes.as_slice())
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        for (s, _) in &mut self.shapes {
            s.x += dx;
            s.y += dy;
        }
        for c in &mut self.contours {
            for p in c {
                p.x += dx;
                p.y += dy;
            }
        }
    }

    /// Yo'l bitta o'qlarga parallel to'rtburchakmi: (x0, y0, x1, y1).
    pub fn as_rect(&self) -> Option<(f32, f32, f32, f32)> {
        let [c] = self.contours.as_slice() else {
            return None;
        };
        let pts: &[Point] = match c.len() {
            4 => c,
            5 if dist(c[0], c[4]) < 1e-4 => &c[..4],
            _ => return None,
        };
        let (x0, y0, x1, y1) = self.bounds()?;
        let corner = |p: &Point| {
            ((p.x - x0).abs() < 1e-4 || (p.x - x1).abs() < 1e-4)
                && ((p.y - y0).abs() < 1e-4 || (p.y - y1).abs() < 1e-4)
        };
        // To'rtta burchak, qo'shnilari bir o'qda.
        let axis = (0..4).all(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % 4]);
            (a.x - b.x).abs() < 1e-4 || (a.y - b.y).abs() < 1e-4
        });
        (pts.iter().all(corner) && axis).then_some((x0, y0, x1, y1))
    }

    fn bounds(&self) -> Option<(f32, f32, f32, f32)> {
        let mut it = self.contours.iter().flatten();
        let first = it.next()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for p in it {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Some((x0, y0, x1, y1))
    }
}

fn dist(a: Point, b: Point) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

/// Egri chiziq uchun bo'laklar soni: uzunligiga qarab (taxminan 1.5px dan).
fn segments(len: f32) -> usize {
    ((len / 1.5).sqrt() * 2.0).clamp(1.0, 64.0) as usize
}

/// Chiziqli (stroke) yo'lni to'ldiriladigan shaklga aylantiradi: har bir
/// bo'lak — to'rtburchak, uchlar va burilishlar — doira (round cap/join).
pub fn stroke(lines: &[Vec<Point>], width: f32) -> Path {
    let hw = width / 2.0;
    let mut out = Path::new();
    for line in lines {
        if line.len() == 1 || line.windows(2).all(|w| dist(w[0], w[1]) < 0.001) {
            out.circle(line[0].x, line[0].y, hw);
            continue;
        }
        for w in line.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = dist(a, b);
            if len < 0.001 {
                continue;
            }
            let (nx, ny) = (-(b.y - a.y) / len * hw, (b.x - a.x) / len * hw);
            let quad = vec![
                pt(a.x + nx, a.y + ny),
                pt(b.x + nx, b.y + ny),
                pt(b.x - nx, b.y - ny),
                pt(a.x - nx, a.y - ny),
            ];
            out.contours.push(orient(quad));
        }
        for p in line {
            out.circle(p.x, p.y, hw);
        }
    }
    out
}

/// Konturni musbat yo'nalishga keltiradi (ustma-ust qo'shilganda teshik ochilmasin).
fn orient(mut c: Vec<Point>) -> Vec<Point> {
    let area: f32 = c
        .iter()
        .zip(c.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    if area < 0.0 {
        c.reverse();
    }
    c
}

/// To'rtburchakli kesish maydoni (piksel, butun).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Clip {
    pub fn intersect(self, o: Clip) -> Clip {
        Clip {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }

    pub fn is_empty(self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
}

/// [`Canvas::apply_filter`] uchun: rang matritsasi, shaffoflik, xiralik (σ, px) va
/// soya (siljish px, σ px, rang).
pub struct FilterOp {
    pub matrix: [f32; 12],
    pub alpha: f32,
    pub blur: f32,
    pub drop: Option<(i32, i32, f32, Color)>,
}

/// Uch marta box blur (Gaussga yaqin) — `f32` bufer ustida, o'lcham o'zgarmaydi.
fn box_blur3(buf: &mut [f32], w: usize, h: usize, sigma: f32) {
    // 3 ta box: kenglik ≈ sqrt(12σ²/3 + 1).
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0)
        .round()
        .max(1.0) as usize;
    let mut tmp = vec![0.0f32; buf.len()];
    for _ in 0..3 {
        for y in 0..h {
            let row = &buf[y * w..(y + 1) * w];
            let out = &mut tmp[y * w..(y + 1) * w];
            let mut acc: f32 = row[..r.min(w)].iter().sum();
            for x in 0..w {
                if x + r < w {
                    acc += row[x + r];
                }
                if x > r {
                    acc -= row[x - r - 1];
                }
                out[x] = acc / (2 * r + 1) as f32;
            }
        }
        for x in 0..w {
            let mut acc: f32 = (0..r.min(h)).map(|y| tmp[y * w + x]).sum();
            for y in 0..h {
                if y + r < h {
                    acc += tmp[(y + r) * w + x];
                }
                if y > r {
                    acc -= tmp[(y - r - 1) * w + x];
                }
                buf[y * w + x] = acc / (2 * r + 1) as f32;
            }
        }
    }
}

/// Qoplama niqobi: `w × h`, (x, y) dan boshlab, qiymatlar 0..1.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub data: Vec<f32>,
}

/// Rangli rasm (emoji): oldindan alfa'ga ko'paytirilgan RGBA, `x, y` — siljish
/// (masalan, harf uchun tayanch nuqtaga nisbatan).
pub struct Bitmap {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

impl Bitmap {
    /// Oddiy RGBA rasmni `dw × dh` ga kichraytiradi (maydon bo'yicha o'rtacha —
    /// katta emoji kichik o'lchamda ham silliq chiqadi).
    /// Eng yaqin piksel bo'yicha o'lchamlash (`image-rendering: pixelated`).
    pub fn nearest(sw: usize, sh: usize, rgba: &[u8], dw: usize, dh: usize) -> Bitmap {
        let (dw, dh) = (dw.max(1), dh.max(1));
        if sw == 0 || sh == 0 {
            return Self::scaled(sw, sh, rgba, dw, dh);
        }
        let src = Self::scaled(sw, sh, rgba, sw, sh);
        let mut px = Vec::with_capacity(dw * dh);
        for y in 0..dh {
            let sy = (y * sh / dh).min(sh - 1);
            for x in 0..dw {
                let sx = (x * sw / dw).min(sw - 1);
                px.push(src.px[sy * sw + sx]);
            }
        }
        Bitmap {
            x: 0,
            y: 0,
            w: dw,
            h: dh,
            px,
        }
    }

    pub fn scaled(sw: usize, sh: usize, rgba: &[u8], dw: usize, dh: usize) -> Bitmap {
        let (dw, dh) = (dw.max(1), dh.max(1));
        if (dw > sw || dh > sh) && sw > 0 && sh > 0 {
            return Self::bilinear(sw, sh, rgba, dw, dh);
        }
        let (fx, fy) = (sw as f32 / dw as f32, sh as f32 / dh as f32);
        let mut px = Vec::with_capacity(dw * dh);
        for y in 0..dh {
            let (y0, y1) = (y as f32 * fy, (y + 1) as f32 * fy);
            for x in 0..dw {
                let (x0, x1) = (x as f32 * fx, (x + 1) as f32 * fx);
                let mut acc = [0f32; 4];
                let mut total = 0.0;
                let mut sy = y0.floor() as usize;
                while (sy as f32) < y1 && sy < sh {
                    let wy = (y1.min(sy as f32 + 1.0) - y0.max(sy as f32)).max(0.0);
                    let mut sx = x0.floor() as usize;
                    while (sx as f32) < x1 && sx < sw {
                        let wx = (x1.min(sx as f32 + 1.0) - x0.max(sx as f32)).max(0.0);
                        let wgt = wx * wy;
                        let i = (sy * sw + sx) * 4;
                        let a = f32::from(rgba[i + 3]) / 255.0;
                        acc[0] += f32::from(rgba[i]) * a * wgt;
                        acc[1] += f32::from(rgba[i + 1]) * a * wgt;
                        acc[2] += f32::from(rgba[i + 2]) * a * wgt;
                        acc[3] += a * 255.0 * wgt;
                        total += wgt;
                        sx += 1;
                    }
                    sy += 1;
                }
                let t = if total > 0.0 { 1.0 / total } else { 0.0 };
                px.push(acc.map(|v| (v * t).round().clamp(0.0, 255.0) as u8));
            }
        }
        Bitmap {
            x: 0,
            y: 0,
            w: dw,
            h: dh,
            px,
        }
    }

    /// Kattalashtirish: bilinear (oldindan ko'paytirilgan alfa bilan — chetlarda
    /// qora hoshiya chiqmaydi).
    fn bilinear(sw: usize, sh: usize, rgba: &[u8], dw: usize, dh: usize) -> Bitmap {
        let at = |x: usize, y: usize| {
            let i = (y * sw + x) * 4;
            let a = f32::from(rgba[i + 3]) / 255.0;
            [
                f32::from(rgba[i]) * a,
                f32::from(rgba[i + 1]) * a,
                f32::from(rgba[i + 2]) * a,
                a * 255.0,
            ]
        };
        let mut px = Vec::with_capacity(dw * dh);
        for y in 0..dh {
            let fy = ((y as f32 + 0.5) * sh as f32 / dh as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
            let (y0, ty) = (fy.floor() as usize, fy.fract());
            let y1 = (y0 + 1).min(sh - 1);
            for x in 0..dw {
                let fx =
                    ((x as f32 + 0.5) * sw as f32 / dw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
                let (x0, tx) = (fx.floor() as usize, fx.fract());
                let x1 = (x0 + 1).min(sw - 1);
                let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
                let mut out = [0u8; 4];
                for k in 0..4 {
                    let top = a[k] + (b[k] - a[k]) * tx;
                    let bot = c[k] + (d[k] - c[k]) * tx;
                    out[k] = (top + (bot - top) * ty).round().clamp(0.0, 255.0) as u8;
                }
                px.push(out);
            }
        }
        Bitmap {
            x: 0,
            y: 0,
            w: dw,
            h: dh,
            px,
        }
    }
}

/// Yo'lni `clip` ichida qoplama niqobiga aylantiradi.
pub fn rasterize(path: &Path, clip: Clip) -> Option<Mask> {
    let (bx0, by0, bx1, by1) = path.bounds()?;
    let area = Clip {
        x0: bx0.floor() as i32,
        y0: by0.floor() as i32,
        x1: bx1.ceil() as i32 + 1,
        y1: by1.ceil() as i32 + 1,
    }
    .intersect(clip);
    if area.is_empty() {
        return None;
    }
    let (w, h) = ((area.x1 - area.x0) as usize, (area.y1 - area.y0) as usize);
    // Bitta yumaloq to'rtburchak (kesish niqoblari, soyalar): analitik.
    if let Some([(r, false)]) = path.rrects() {
        let mut data = vec![0.0f32; w * h];
        for (row, py) in (area.y0..area.y1).enumerate() {
            let s = r.row(py as f32);
            if s.1 == 0 {
                continue;
            }
            let (a, fa, fb, b) = span_bounds(&s);
            let line = &mut data[row * w..(row + 1) * w];
            for px in a.max(area.x0)..b.min(area.x1) {
                line[(px - area.x0) as usize] = if px >= fa && px < fb {
                    1.0
                } else {
                    span_cover(&s, px as f32).min(1.0)
                };
            }
        }
        return Some(Mask {
            x: area.x0,
            y: area.y0,
            w,
            h,
            data,
        });
    }
    let stride = w + 2;
    let mut acc = vec![0.0f32; stride * h];
    let (ox, oy) = (area.x0 as f32, area.y0 as f32);
    for c in &path.contours {
        for (i, &a) in c.iter().enumerate() {
            let b = c[(i + 1) % c.len()];
            // Chap/o'ngdan chiqqan qismlarni chegaraga proyeksiya qilamiz:
            // ichkaridagi piksellar uchun qoplama o'zgarmaydi.
            let p0 = pt((a.x - ox).clamp(0.0, w as f32), a.y - oy);
            let p1 = pt((b.x - ox).clamp(0.0, w as f32), b.y - oy);
            line(&mut acc, stride, h, p0, p1);
        }
    }
    let mut data = vec![0.0f32; w * h];
    for y in 0..h {
        let mut sum = 0.0f32;
        for x in 0..w {
            sum += acc[y * stride + x];
            data[y * w + x] = sum.abs().min(1.0);
        }
    }
    Some(Mask {
        x: area.x0,
        y: area.y0,
        w,
        h,
        data,
    })
}

fn line(acc: &mut [f32], stride: usize, h: usize, p0: Point, p1: Point) {
    if (p0.y - p1.y).abs() < f32::EPSILON {
        return;
    }
    let (dir, p0, p1) = if p0.y < p1.y {
        (1.0, p0, p1)
    } else {
        (-1.0, p1, p0)
    };
    let dxdy = (p1.x - p0.x) / (p1.y - p0.y);
    let mut x = p0.x;
    let y_start = if p0.y < 0.0 {
        x -= p0.y * dxdy;
        0
    } else {
        p0.y as usize
    };
    let y_end = (p1.y.ceil().max(0.0) as usize).min(h);
    let max_x = (stride - 1) as i32;
    for y in y_start..y_end {
        let row = y * stride;
        let dy = (y as f32 + 1.0).min(p1.y) - (y as f32).max(p0.y);
        let xnext = x + dxdy * dy;
        let d = dy * dir;
        let (x0, x1) = if x < xnext { (x, xnext) } else { (xnext, x) };
        let x0floor = x0.floor();
        let x0i = x0floor as i32;
        let x1ceil = x1.ceil();
        let x1i = x1ceil as i32;
        let idx = |i: i32| row + i.clamp(0, max_x) as usize;
        if x1i <= x0i + 1 {
            let xmf = 0.5 * (x + xnext) - x0floor;
            acc[idx(x0i)] += d - d * xmf;
            acc[idx(x0i + 1)] += d * xmf;
        } else {
            let s = (x1 - x0).recip();
            let x0f = x0 - x0floor;
            let a0 = 0.5 * s * (1.0 - x0f) * (1.0 - x0f);
            let x1f = x1 - x1ceil + 1.0;
            let am = 0.5 * s * x1f * x1f;
            acc[idx(x0i)] += d * a0;
            if x1i == x0i + 2 {
                acc[idx(x0i + 1)] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - x0f);
                acc[idx(x0i + 1)] += d * (a1 - a0);
                for xi in x0i + 2..x1i - 1 {
                    acc[idx(xi)] += d * s;
                }
                let a2 = a1 + (x1i - x0i - 3) as f32 * s;
                acc[idx(x1i - 1)] += d * (1.0 - a2 - am);
            }
            acc[idx(x1i)] += d * am;
        }
        x = xnext;
    }
}

/// Niqobni xiralashtiradi: uch marta "box blur" — Gauss taqsimotiga yaqin.
/// `sigma` — piksellarda. Niqob chetlari xiralik uchun kengaytiriladi.
/// Shakl chegarasi bo'ylab `width` qalinlikdagi chiziq (morfologik gradient:
/// kengaytirilgan minus toraytirilgan niqob) — `-webkit-text-stroke` uchun.
pub fn outline(m: &Mask, width: f32) -> Mask {
    let r = (width / 2.0).max(0.25);
    let ri = r.ceil() as i32;
    let pad = ri as usize + 1;
    let (w, h) = (m.w + 2 * pad, m.h + 2 * pad);
    let get = |x: i32, y: i32| -> f32 {
        let (x, y) = (x - pad as i32, y - pad as i32);
        if x < 0 || y < 0 || x >= m.w as i32 || y >= m.h as i32 {
            0.0
        } else {
            m.data[y as usize * m.w + x as usize]
        }
    };
    let mut disc = Vec::new();
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            let cov = (r + 1.0 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
            if cov > 0.0 {
                disc.push((dx, dy, cov));
            }
        }
    }
    let mut data = vec![0.0f32; w * h];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let (mut hi, mut lo) = (0.0f32, 1.0f32);
            for &(dx, dy, cov) in &disc {
                let v = get(x + dx, y + dy);
                hi = hi.max(v * cov);
                lo = lo.min(1.0 - (1.0 - v) * cov);
            }
            data[y as usize * w + x as usize] = (hi - lo).max(0.0);
        }
    }
    Mask {
        x: m.x - pad as i32,
        y: m.y - pad as i32,
        w,
        h,
        data,
    }
}

pub fn blur(m: &Mask, sigma: f32) -> Mask {
    let r = ((sigma * 0.94).round() as usize).max(1);
    let pad = 3 * r + 1;
    let (w, h) = (m.w + 2 * pad, m.h + 2 * pad);
    let mut data = vec![0.0f32; w * h];
    for y in 0..m.h {
        let row = (y + pad) * w + pad;
        data[row..row + m.w].copy_from_slice(&m.data[y * m.w..(y + 1) * m.w]);
    }
    let mut tmp = vec![0.0f32; w.max(h)];
    for _ in 0..3 {
        for y in 0..h {
            box_pass(&mut data[y * w..(y + 1) * w], r, &mut tmp);
        }
        let mut col = vec![0.0f32; h];
        for x in 0..w {
            for y in 0..h {
                col[y] = data[y * w + x];
            }
            box_pass(&mut col, r, &mut tmp);
            for y in 0..h {
                data[y * w + x] = col[y];
            }
        }
    }
    Mask {
        x: m.x - pad as i32,
        y: m.y - pad as i32,
        w,
        h,
        data,
    }
}

fn box_pass(line: &mut [f32], r: usize, tmp: &mut [f32]) {
    let n = line.len();
    let k = 1.0 / (2 * r + 1) as f32;
    let mut sum = 0.0;
    sum += line[..=r.min(n - 1)].iter().sum::<f32>();
    for i in 0..n {
        tmp[i] = sum * k;
        if i + r + 1 < n {
            sum += line[i + r + 1];
        }
        if i >= r {
            sum -= line[i - r];
        }
    }
    line.copy_from_slice(&tmp[..n]);
}

/// Bitta qator ustida "box blur" (chetlar takrorlanadi), uchta kanal birga.
/// `line` — `0x00RRGGBB` qiymatlar, `tmp` — kamida shuncha joy.
fn box_row(line: &mut [u32], r: usize, tmp: &mut [u32]) {
    let n = line.len();
    if n == 0 {
        return;
    }
    let d = (2 * r + 1) as u32;
    let inv = (1u32 << 16) / d + 1;
    let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
    for i in 0..=2 * r {
        let p = line[i.saturating_sub(r).min(n - 1)];
        sr += (p >> 16) & 255;
        sg += (p >> 8) & 255;
        sb += p & 255;
    }
    for i in 0..n {
        tmp[i] = ((sr * inv) >> 16) << 16 | ((sg * inv) >> 16) << 8 | (sb * inv) >> 16;
        let a = line[(i + r + 1).min(n - 1)];
        let o = line[i.saturating_sub(r)];
        sr = sr + ((a >> 16) & 255) - ((o >> 16) & 255);
        sg = sg + ((a >> 8) & 255) - ((o >> 8) & 255);
        sb = sb + (a & 255) - (o & 255);
    }
    line.copy_from_slice(&tmp[..n]);
}

/// `w × h` piksellar ustida uch marta box blur (qatorlar, keyin ustunlar).
fn blur_buf(buf: &mut Vec<u32>, w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u32; w];
    let mut out = vec![0u32; w * h];
    let d = (2 * r + 1) as u32;
    let inv = (1u32 << 16) / d + 1;
    let mut sums = vec![[0u32; 3]; w];
    for _ in 0..3 {
        for row in buf.chunks_exact_mut(w) {
            box_row(row, r, &mut tmp);
        }
        // Ustunlar: qatorma-qator siljuvchi yig'indi (keshga qulay).
        sums.fill([0; 3]);
        for i in 0..=2 * r {
            let row = &buf[i.saturating_sub(r).min(h - 1) * w..][..w];
            for (s, p) in sums.iter_mut().zip(row) {
                s[0] += (p >> 16) & 255;
                s[1] += (p >> 8) & 255;
                s[2] += p & 255;
            }
        }
        for y in 0..h {
            let dst = &mut out[y * w..(y + 1) * w];
            for (o, s) in dst.iter_mut().zip(&sums) {
                *o = ((s[0] * inv) >> 16) << 16 | ((s[1] * inv) >> 16) << 8 | (s[2] * inv) >> 16;
            }
            let add = &buf[(y + r + 1).min(h - 1) * w..][..w];
            let sub = &buf[y.saturating_sub(r) * w..][..w];
            for ((s, a), o) in sums.iter_mut().zip(add).zip(sub) {
                s[0] = s[0] + ((a >> 16) & 255) - ((o >> 16) & 255);
                s[1] = s[1] + ((a >> 8) & 255) - ((o >> 8) & 255);
                s[2] = s[2] + (a & 255) - (o & 255);
            }
        }
        std::mem::swap(buf, &mut out);
    }
}

/// Piksel tasviri: har bir piksel `0x00RRGGBB` (X11 ZPixmap 24/32 bit bilan bir xil).
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
    /// Yumaloq kesish niqobi (`overflow: hidden` + `border-radius`): har bir
    /// chizilgan piksel qoplamasi shu niqob qiymatiga ko'paytiriladi.
    pub clip_mask: Option<std::rc::Rc<Mask>>,
    /// Gradient bo'yog'i: `fill_*` shu bilan bo'yaydi.
    gradient: Option<Shader>,
}

/// Gradient geometriyasi (piksel koordinatalarida).
#[derive(Clone, Debug)]
pub enum ShaderKind {
    /// `p0` → `p1` o'qi bo'ylab.
    Linear { p0: Point, p1: Point },
    /// Markaz va ellips radiuslari (t = 1 — radiusda).
    Radial { c: Point, rx: f32, ry: f32 },
    /// Markaz atrofida, `from` (radian, 0 — yuqoriga, soat yo'nalishida).
    Conic { c: Point, from: f32 },
}

/// Ko'p to'xtashli gradient: `stops` — (o'rin 0..1 gradient chizig'ida, rang), o'sib boradi.
#[derive(Clone, Debug)]
pub struct Shader {
    pub kind: ShaderKind,
    pub stops: Vec<(f32, Color)>,
    /// `repeating-*-gradient`: oxirgi to'xtashdan keyin qaytadan.
    pub repeat: bool,
}

impl Shader {
    pub fn linear(p0: Point, p1: Point, a: Color, b: Color) -> Self {
        Self {
            kind: ShaderKind::Linear { p0, p1 },
            stops: vec![(0.0, a), (1.0, b)],
            repeat: false,
        }
    }

    /// Piksel markazidagi rang.
    pub fn at(&self, x: f32, y: f32) -> Color {
        let mut t = match self.kind {
            ShaderKind::Linear { p0, p1 } => {
                let (dx, dy) = (p1.x - p0.x, p1.y - p0.y);
                let len2 = (dx * dx + dy * dy).max(1e-6);
                ((x - p0.x) * dx + (y - p0.y) * dy) / len2
            }
            ShaderKind::Radial { c, rx, ry } => {
                let (u, v) = ((x - c.x) / rx.max(1e-3), (y - c.y) / ry.max(1e-3));
                (u * u + v * v).sqrt()
            }
            ShaderKind::Conic { c, from } => {
                let a = (x - c.x).atan2(-(y - c.y)) - from;
                a.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU
            }
        };
        let (Some(first), Some(last)) = (self.stops.first(), self.stops.last()) else {
            return Color::TRANSPARENT;
        };
        if self.repeat {
            let span = last.0 - first.0;
            if span > 1e-4 {
                t = first.0 + (t - first.0).rem_euclid(span);
            }
        }
        if t <= first.0 {
            return first.1;
        }
        for w in self.stops.windows(2) {
            let ((a, ca), (b, cb)) = (w[0], w[1]);
            if t <= b {
                if b - a < 1e-6 {
                    return cb;
                }
                return ca.mix(cb, (t - a) / (b - a));
            }
        }
        last.1
    }
}

impl Mask {
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let (cx, cy) = (x - self.x, y - self.y);
        if cx < 0 || cy < 0 || cx >= self.w as i32 || cy >= self.h as i32 {
            return 0.0;
        }
        self.data[cy as usize * self.w + cx as usize]
    }

    /// Ikki niqob kesishmasi (ko'paytma), `self` maydonida.
    pub fn intersect(&self, other: &Mask) -> Mask {
        let mut out = Mask {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            data: self.data.clone(),
        };
        for row in 0..self.h {
            for col in 0..self.w {
                out.data[row * self.w + col] *= other.at(self.x + col as i32, self.y + row as i32);
            }
        }
        out
    }
}

impl Canvas {
    /// `backdrop-filter: saturate()`: rang to'yinganligini `f` marta o'zgartiradi
    /// (yorqinlik — Rec. 709 bo'yicha — saqlanadi).
    pub fn saturate_rect(&mut self, area: Clip, f: f32) {
        let area = area.intersect(self.full());
        if area.is_empty() {
            return;
        }
        let fi = (f * 256.0).round() as i32;
        for y in area.y0 as usize..area.y1 as usize {
            let row = y * self.w;
            for p in &mut self.px[row + area.x0 as usize..row + area.x1 as usize] {
                let (r, g, b) = (
                    ((*p >> 16) & 255) as i32,
                    ((*p >> 8) & 255) as i32,
                    (*p & 255) as i32,
                );
                let l = (54 * r + 183 * g + 19 * b) >> 8;
                let ch = |c: i32| (l + (((c - l) * fi) >> 8)).clamp(0, 255) as u32;
                *p = ch(r) << 16 | ch(g) << 8 | ch(b);
            }
        }
    }

    /// CSS `filter`: `area` ichida `before`dan farq qiladigan (element chizgan) piksellar —
    /// element. Ularga rang matritsasi, so'ng `blur` (premultiplied), `drop-shadow`
    /// (alfa niqobi bo'yicha, element ostida) va `alpha` bilan avvalgisiga aralashtirish.
    pub fn apply_filter(&mut self, area: Clip, before: &[u32], f: &FilterOp) {
        let w = (area.x1 - area.x0) as usize;
        let h = (area.y1 - area.y0) as usize;
        let after = self.copy_rect(area);
        let unpack = |p: u32| {
            [
                ((p >> 16) & 255) as f32 / 255.0,
                ((p >> 8) & 255) as f32 / 255.0,
                (p & 255) as f32 / 255.0,
            ]
        };
        let pack = |c: [f32; 3]| {
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            q(c[0]) << 16 | q(c[1]) << 8 | q(c[2])
        };
        let m = &f.matrix;
        // Element qatlami: rang (premultiplied) va alfa.
        let mut a = vec![0.0f32; w * h];
        let mut col = vec![[0.0f32; 3]; w * h];
        for i in 0..w * h {
            if after[i] != before[i] {
                let [r, g, b] = unpack(after[i]);
                let ch =
                    |k: usize| (m[k] * r + m[k + 1] * g + m[k + 2] * b + m[k + 3]).clamp(0.0, 1.0);
                a[i] = 1.0;
                col[i] = [ch(0), ch(4), ch(8)];
            }
        }
        if f.blur > 0.0 {
            box_blur3(&mut a, w, h, f.blur);
            for c in 0..3 {
                let mut ch: Vec<f32> = col.iter().map(|p| p[c]).collect();
                box_blur3(&mut ch, w, h, f.blur);
                for (p, v) in col.iter_mut().zip(ch) {
                    p[c] = v;
                }
            }
        }
        // Orqa fon (+ soya).
        let mut base: Vec<[f32; 3]> = before.iter().map(|p| unpack(*p)).collect();
        if let Some((dx, dy, sigma, sc)) = f.drop {
            let mut sh = vec![0.0f32; w * h];
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let (sx, sy) = (x - dx, y - dy);
                    if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                        sh[y as usize * w + x as usize] = a[sy as usize * w + sx as usize];
                    }
                }
            }
            if sigma > 0.0 {
                box_blur3(&mut sh, w, h, sigma);
            }
            for (p, s) in base.iter_mut().zip(&sh) {
                let k = s * sc.a;
                for c in 0..3 {
                    let sc = [sc.r, sc.g, sc.b][c] as f32 / 255.0;
                    p[c] = p[c] * (1.0 - k) + sc * k;
                }
            }
        }
        for y in 0..h {
            let row = (area.y0 as usize + y) * self.w + area.x0 as usize;
            for x in 0..w {
                let i = y * w + x;
                let k = a[i] * f.alpha;
                let p = &base[i];
                // `col` — premultiplied (blur'dan keyin) yoki alfa 1 da to'liq.
                let out = [
                    p[0] * (1.0 - k) + col[i][0] * f.alpha,
                    p[1] * (1.0 - k) + col[i][1] * f.alpha,
                    p[2] * (1.0 - k) + col[i][2] * f.alpha,
                ];
                self.px[row + x] = pack(out);
            }
        }
    }

    /// Hudud piksellari nusxasi (qator-qator).
    pub fn copy_rect(&self, area: Clip) -> Vec<u32> {
        let mut out = Vec::new();
        for y in area.y0..area.y1 {
            let row = y as usize * self.w;
            out.extend_from_slice(&self.px[row + area.x0 as usize..row + area.x1 as usize]);
        }
        out
    }

    /// `mix-blend-mode`: `area` da yangi chizilgan piksellarni (`before` — shu
    /// sohaning oldingi nusxasi) orqa fon bilan aralashtirish rejimida birlashtiradi.
    /// 1 multiply, 2 screen, 3 overlay, 4 darken, 5 lighten, 6 color-dodge,
    /// 7 color-burn, 8 hard-light, 9 soft-light, 10 difference, 11 exclusion.
    pub fn blend_mode(&mut self, area: Clip, before: &[u32], mode: u8) {
        let aw = (area.x1 - area.x0).max(0) as usize;
        let f = |b: f32, s: f32| -> f32 {
            match mode {
                1 => b * s,
                2 => b + s - b * s,
                3 => {
                    if b <= 0.5 {
                        2.0 * b * s
                    } else {
                        1.0 - 2.0 * (1.0 - b) * (1.0 - s)
                    }
                }
                4 => b.min(s),
                5 => b.max(s),
                6 => {
                    if b <= 0.0 {
                        0.0
                    } else if s >= 1.0 {
                        1.0
                    } else {
                        (b / (1.0 - s)).min(1.0)
                    }
                }
                7 => {
                    if b >= 1.0 {
                        1.0
                    } else if s <= 0.0 {
                        0.0
                    } else {
                        1.0 - ((1.0 - b) / s).min(1.0)
                    }
                }
                8 => {
                    if s <= 0.5 {
                        2.0 * b * s
                    } else {
                        1.0 - 2.0 * (1.0 - b) * (1.0 - s)
                    }
                }
                9 => {
                    if s <= 0.5 {
                        b - (1.0 - 2.0 * s) * b * (1.0 - b)
                    } else {
                        let d = if b <= 0.25 {
                            ((16.0 * b - 12.0) * b + 4.0) * b
                        } else {
                            b.sqrt()
                        };
                        b + (2.0 * s - 1.0) * (d - b)
                    }
                }
                10 => (b - s).abs(),
                11 => b + s - 2.0 * b * s,
                _ => s,
            }
        };
        for y in area.y0.max(0)..area.y1.min(self.h as i32) {
            for x in area.x0.max(0)..area.x1.min(self.w as i32) {
                let i = y as usize * self.w + x as usize;
                let o = before[(y - area.y0) as usize * aw + (x - area.x0) as usize];
                let n = self.px[i];
                if n == o {
                    continue;
                }
                let ch = |sh: u32| {
                    let b = ((o >> sh) & 255) as f32 / 255.0;
                    let s = ((n >> sh) & 255) as f32 / 255.0;
                    ((f(b, s).clamp(0.0, 1.0) * 255.0).round() as u32) << sh
                };
                self.px[i] = ch(16) | ch(8) | ch(0);
            }
        }
    }

    /// `backdrop-filter: blur()`: `area` ichidagi piksellarni xiralashtiradi
    /// (uch marta box blur — Gaussga yaqin; `sigma` — piksellarda). Katta
    /// xiralikda yarim o'lchamda hisoblanib, bilinear kattalashtiriladi.
    pub fn blur_rect(&mut self, area: Clip, sigma: f32) {
        let area = area.intersect(Clip {
            x0: 0,
            y0: 0,
            x1: self.w as i32,
            y1: self.h as i32,
        });
        let r = (sigma * 0.94).round() as usize;
        if area.is_empty() || r == 0 {
            return;
        }
        let (x0, y0) = (area.x0 as usize, area.y0 as usize);
        let (w, h) = ((area.x1 - area.x0) as usize, (area.y1 - area.y0) as usize);
        let at = |x: usize, y: usize| self.px[(y0 + y) * self.w + x0 + x];
        if r < 3 || w < 4 || h < 4 {
            let mut buf: Vec<u32> = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| at(x, y))
                .collect();
            blur_buf(&mut buf, w, h, r);
            for (y, row) in buf.chunks_exact(w).enumerate() {
                let o = (y0 + y) * self.w + x0;
                self.px[o..o + w].copy_from_slice(row);
            }
            return;
        }
        // f×f o'rtacha bilan kichraytirish (katta xiralikda 4×, aks holda 2×).
        let f = if r >= 12 && w >= 8 && h >= 8 { 4 } else { 2 };
        let (sw, sh) = (w.div_ceil(f), h.div_ceil(f));
        let mut small = Vec::with_capacity(sw * sh);
        for y in 0..sh {
            let ys = (f * y..(f * y + f).min(h)).collect::<Vec<_>>();
            for x in 0..sw {
                let xs = f * x..(f * x + f).min(w);
                let (mut sr, mut sg, mut sb, mut n) = (0u32, 0u32, 0u32, 0u32);
                for &yy in &ys {
                    for xx in xs.clone() {
                        let p = at(xx, yy);
                        sr += (p >> 16) & 255;
                        sg += (p >> 8) & 255;
                        sb += p & 255;
                        n += 1;
                    }
                }
                let ch = |v: u32| (v + n / 2) / n;
                small.push(ch(sr) << 16 | ch(sg) << 8 | ch(sb));
            }
        }
        blur_buf(&mut small, sw, sh, r.div_ceil(f));
        // Bilinear kattalashtirish (piksel markazlari bo'yicha): og'irliklar
        // oldindan, R va B bitta so'zda (0x00RR00BB) aralashtiriladi.
        let taps = |n: usize, m: usize| -> Vec<(usize, usize, u32)> {
            (0..n)
                .map(|i| {
                    let f = ((i as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, (m - 1) as f32);
                    let a = f as usize;
                    (a, (a + 1).min(m - 1), (f.fract() * 256.0) as u32)
                })
                .collect()
        };
        let (xs, ys) = (taps(w, sw), taps(h, sh));
        const RB: u32 = 0x00ff_00ff;
        let lerp = |a: u32, b: u32, t: u32| {
            let rb = (((a & RB) * (256 - t) + (b & RB) * t) >> 8) & RB;
            let g = (((a & 0xff00) * (256 - t) + (b & 0xff00) * t) >> 8) & 0xff00;
            rb | g
        };
        let mut top = vec![0u32; w];
        let mut bot = vec![0u32; w];
        for (y, &(ya, yb, wy)) in ys.iter().enumerate() {
            let (ra, rb) = (
                &small[ya * sw..(ya + 1) * sw],
                &small[yb * sw..(yb + 1) * sw],
            );
            for (x, &(xa, xb, wx)) in xs.iter().enumerate() {
                top[x] = lerp(ra[xa], ra[xb], wx);
                bot[x] = lerp(rb[xa], rb[xb], wx);
            }
            let row = (y0 + y) * self.w + x0;
            for (dst, (t, b)) in self.px[row..row + w].iter_mut().zip(top.iter().zip(&bot)) {
                *dst = lerp(*t, *b, wy);
            }
        }
    }

    pub fn new(w: usize, h: usize, bg: Color) -> Self {
        let c = (u32::from(bg.r) << 16) | (u32::from(bg.g) << 8) | u32::from(bg.b);
        Self {
            w,
            h,
            px: vec![c; w * h],
            clip_mask: None,
            gradient: None,
        }
    }

    pub fn full(&self) -> Clip {
        Clip {
            x0: 0,
            y0: 0,
            x1: self.w as i32,
            y1: self.h as i32,
        }
    }

    pub fn fill_path(&mut self, path: &Path, color: Color, clip: Clip) {
        if !color.is_visible() {
            return;
        }
        if let Some(r) = path.as_rect() {
            self.fill_rect(r, color, clip);
            return;
        }
        // Yumaloq to'rtburchak yoki ramka (ichida teshik): qatorma-qator analitik.
        if self.gradient.is_none() {
            match path.rrects() {
                Some([(o, false)]) => return self.fill_rrect(*o, None, color, clip),
                Some([(o, false), (h, true)]) => {
                    return self.fill_rrect(*o, Some(*h), color, clip);
                }
                _ => {}
            }
        }
        if let Some(mask) = rasterize(path, clip.intersect(self.full())) {
            self.fill_mask(&mask, color);
        }
    }

    /// Yumaloq to'rtburchak (ixtiyoriy teshik bilan) — niqobsiz: ichki to'liq
    /// qoplangan qism bir rangda to'ldiriladi, faqat chetlar aralashtiriladi.
    fn fill_rrect(&mut self, outer: RRect, hole: Option<RRect>, color: Color, clip: Clip) {
        let clip = clip.intersect(self.full());
        let y0 = (outer.y.floor() as i32).max(clip.y0);
        let y1 = ((outer.y + outer.h).ceil() as i32).min(clip.y1);
        let solid = (u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b);
        let (cr, cg, cb) = (u32::from(color.r), u32::from(color.g), u32::from(color.b));
        let blend = |p: &mut u32, a: f32| {
            if a >= 0.998 {
                *p = solid;
                return;
            }
            let a = (a * 256.0) as u32;
            let inv = 256 - a;
            let d = *p;
            let (dr, dg, db) = ((d >> 16) & 255, (d >> 8) & 255, d & 255);
            *p = (((cr * a + dr * inv) >> 8) << 16)
                | (((cg * a + dg * inv) >> 8) << 8)
                | ((cb * a + db * inv) >> 8);
        };
        const NONE: (i32, i32, i32, i32) = (i32::MAX, i32::MAX, i32::MAX, i32::MAX);
        // Yumaloq kesish niqobi bo'lsa — har bir piksel uning qiymatiga ko'paytiriladi.
        let cm = self.clip_mask.clone();
        for py in y0..y1 {
            let o = outer.row(py as f32);
            if o.1 == 0 {
                continue;
            }
            let mrow: Option<(&[f32], i32)> = match &cm {
                Some(m) => {
                    let r = py - m.y;
                    if r < 0 || r >= m.h as i32 {
                        continue;
                    }
                    let r = r as usize;
                    Some((&m.data[r * m.w..(r + 1) * m.w], m.x))
                }
                None => None,
            };
            let mval = |px: i32| match mrow {
                Some((d, mx)) => d.get((px - mx) as usize).copied().unwrap_or(0.0),
                None => 1.0,
            };
            let h = hole.map(|h| h.row(py as f32)).filter(|h| h.1 > 0);
            let (oa, ofa, ofb, ob) = span_bounds(&o);
            // Teshik: ta'sir qiladigan oraliq va to'liq bo'sh oraliq.
            let (haa, hfa, hfb, hab) = h.as_ref().map_or(NONE, span_bounds);
            let (mut xa, mut xb) = (oa.max(clip.x0), ob.min(clip.x1));
            if let (Some((d, mx)), Some(_)) = (mrow, &cm) {
                xa = xa.max(mx);
                xb = xb.min(mx + d.len() as i32);
            }
            let row = py as usize * self.w;
            let mut px = xa;
            while px < xb {
                if px >= hfa && px < hfb {
                    px = hfb;
                    continue;
                }
                let in_hole_edge = px >= haa && px < hab;
                if px >= ofa && px < ofb && !in_hole_edge {
                    let mut end = ofb.min(xb);
                    if px < haa {
                        end = end.min(haa);
                    }
                    let run = &mut self.px[row + px as usize..row + end as usize];
                    match mrow {
                        Some((d, mx)) => {
                            let m = &d[(px - mx) as usize..(end - mx) as usize];
                            for (p, &mv) in run.iter_mut().zip(m) {
                                let a = color.a * mv;
                                if a > 0.002 {
                                    blend(p, a);
                                }
                            }
                        }
                        None if color.a >= 0.998 => run.fill(solid),
                        None => {
                            for p in run {
                                blend(p, color.a);
                            }
                        }
                    }
                    px = end;
                    continue;
                }
                let mut cov = span_cover(&o, px as f32);
                if let Some(h) = &h
                    && in_hole_edge
                {
                    cov -= span_cover(h, px as f32);
                }
                let a = color.a * cov.clamp(0.0, 1.0) * mval(px);
                if a > 0.002 {
                    blend(&mut self.px[row + px as usize], a);
                }
                px += 1;
            }
        }
    }

    pub fn fill_mask(&mut self, m: &Mask, color: Color) {
        let full = self.full();
        self.fill_mask_at(m, 0, 0, color, full);
    }

    /// Niqobni (masalan, harf) siljitib chizadi.
    pub fn fill_mask_at(&mut self, m: &Mask, dx: i32, dy: i32, color: Color, clip: Clip) {
        self.fill_mask_except(m, (dx, dy), color, clip, None);
    }

    /// [`Self::fill_mask_at`], lekin `hole` ichidagi piksellar o'tkazib yuboriladi
    /// (masalan, soyaning ustidan baribir shaffofsiz fon chiziladigan qismi).
    pub fn fill_mask_except(
        &mut self,
        m: &Mask,
        (dx, dy): (i32, i32),
        color: Color,
        clip: Clip,
        hole: Option<Clip>,
    ) {
        let clip = clip.intersect(self.full());
        let (ox, oy) = (m.x + dx, m.y + dy);
        let (c0, c1) = ((clip.x0 - ox).max(0), (clip.x1 - ox).min(m.w as i32));
        let (r0, r1) = ((clip.y0 - oy).max(0), (clip.y1 - oy).min(m.h as i32));
        if c0 >= c1 || r0 >= r1 {
            return;
        }
        // Tez yo'l: gradient yo'q — butun sonli aralashtirish (kesish niqobi bilan ham).
        let simple = self.gradient.is_none();
        let cm = self.clip_mask.clone();
        let solid = (u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b);
        let (cr, cg, cb) = (u32::from(color.r), u32::from(color.g), u32::from(color.b));
        let (c0, c1) = (c0 as usize, c1 as usize);
        for row in r0..r1 {
            let y = (oy + row) as usize;
            let src = &m.data[row as usize * m.w + c0..row as usize * m.w + c1];
            if !simple {
                for (i, &cov) in src.iter().enumerate() {
                    if cov > 0.002 {
                        self.blend((ox as usize).wrapping_add(c0 + i), y, color, cov);
                    }
                }
                continue;
            }
            let start = y * self.w + (ox + c0 as i32) as usize;
            let dst = &mut self.px[start..start + (c1 - c0)];
            let x0 = ox + c0 as i32;
            // Teshik shu qatorda bo'lsa — uning ustunlari (dst ichidagi indekslar).
            let skip = match hole {
                Some(h) if (y as i32) >= h.y0 && (y as i32) < h.y1 => {
                    ((h.x0 - x0).max(0) as usize, (h.x1 - x0).max(0) as usize)
                }
                _ => (0, 0),
            };
            let n = dst.len();
            let (s0, s1) = (skip.0.min(n), skip.1.min(n).max(skip.0.min(n)));
            for i in (0..s0).chain(s1..n) {
                let (p, cov) = (&mut dst[i], src[i]);
                if cov <= 0.002 {
                    continue;
                }
                let cov = match &cm {
                    Some(m) => cov * m.at(x0 + i as i32, y as i32),
                    None => cov,
                };
                let a = color.a * cov;
                if a <= 0.002 {
                    continue;
                }
                if a >= 0.998 {
                    *p = solid;
                    continue;
                }
                let a = (a * 256.0) as u32;
                let inv = 256 - a;
                let d = *p;
                let (dr, dg, db) = ((d >> 16) & 255, (d >> 8) & 255, d & 255);
                *p = (((cr * a + dr * inv) >> 8) << 16)
                    | (((cg * a + dg * inv) >> 8) << 8)
                    | ((cb * a + db * inv) >> 8);
            }
        }
    }

    /// Yo'lni chiziqli gradient bilan bo'yaydi (`p0` → `p1` o'qi bo'ylab).
    pub fn fill_path_gradient(&mut self, path: &Path, g: (Point, Point, Color, Color), clip: Clip) {
        self.fill_path_shader(path, Shader::linear(g.0, g.1, g.2, g.3), 1.0, clip);
    }

    /// Yo'lni gradient bilan bo'yaydi; `opacity` — umumiy shaffoflik.
    pub fn fill_path_shader(&mut self, path: &Path, g: Shader, opacity: f32, clip: Clip) {
        self.gradient = Some(g);
        if let Some(mask) = rasterize(path, clip.intersect(self.full())) {
            self.fill_mask(&mask, Color::BLACK.with_alpha(opacity));
        }
        self.gradient = None;
    }

    /// Niqobni gradient bilan bo'yaydi (`background-clip: text`).
    pub fn fill_mask_shader(&mut self, m: &Mask, g: Shader, opacity: f32, clip: Clip) {
        self.gradient = Some(g);
        self.fill_mask_at(m, 0, 0, Color::BLACK.with_alpha(opacity), clip);
        self.gradient = None;
    }

    /// Rangli rasmni (`Bitmap`) `dx, dy` ga chizadi; `opacity` — umumiy shaffoflik.
    pub fn draw_bitmap(&mut self, b: &Bitmap, dx: i32, dy: i32, opacity: f32, clip: Clip) {
        let clip = clip.intersect(self.full());
        let (ox, oy) = (b.x + dx, b.y + dy);
        let (c0, c1) = ((clip.x0 - ox).max(0), (clip.x1 - ox).min(b.w as i32));
        let (r0, r1) = ((clip.y0 - oy).max(0), (clip.y1 - oy).min(b.h as i32));
        for row in r0..r1 {
            let y = oy + row;
            for col in c0..c1 {
                let x = ox + col;
                let [r, g, bl, a] = b.px[row as usize * b.w + col as usize];
                if a == 0 {
                    continue;
                }
                let k = match &self.clip_mask {
                    Some(m) => opacity * m.at(x, y),
                    None => opacity,
                };
                if k <= 0.002 {
                    continue;
                }
                // Oldindan ko'paytirilgan alfa: natija = manba·k + fon·(1 − a·k).
                let inv = 1.0 - f32::from(a) / 255.0 * k;
                let p = &mut self.px[y as usize * self.w + x as usize];
                let (dr, dg, db) = ((*p >> 16) & 255, (*p >> 8) & 255, *p & 255);
                let mix = |s: u8, d: u32| {
                    (f32::from(s) * k + d as f32 * inv)
                        .round()
                        .clamp(0.0, 255.0) as u32
                };
                *p = (mix(r, dr) << 16) | (mix(g, dg) << 8) | mix(bl, db);
            }
        }
    }

    fn blend(&mut self, x: usize, y: usize, c: Color, cov: f32) {
        let cov = match &self.clip_mask {
            Some(m) => cov * m.at(x as i32, y as i32),
            None => cov,
        };
        if cov <= 0.002 {
            return;
        }
        let c = match &self.gradient {
            Some(g) => {
                let gc = g.at(x as f32 + 0.5, y as f32 + 0.5);
                gc.with_alpha(c.a)
            }
            None => c,
        };
        let a = c.a * cov;
        let p = &mut self.px[y * self.w + x];
        let (dr, dg, db) = ((*p >> 16) & 255, (*p >> 8) & 255, *p & 255);
        let mix = |s: u8, d: u32| (f32::from(s) * a + d as f32 * (1.0 - a)).round() as u32;
        *p = (mix(c.r, dr) << 16) | (mix(c.g, dg) << 8) | mix(c.b, db);
    }

    /// O'qlarga parallel to'rtburchak (piksellarda, kasr chetlari bilan): niqobsiz.
    fn fill_rect(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), color: Color, clip: Clip) {
        if self.gradient.is_none() {
            let r = RRect {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
                r: [0.0; 4],
            };
            return self.fill_rrect(r, None, color, clip);
        }
        let clip = clip.intersect(self.full());
        let (ix0, iy0) = (
            (x0.floor() as i32).max(clip.x0),
            (y0.floor() as i32).max(clip.y0),
        );
        let (ix1, iy1) = (
            (x1.ceil() as i32).min(clip.x1),
            (y1.ceil() as i32).min(clip.y1),
        );
        if ix0 >= ix1 || iy0 >= iy1 {
            return;
        }
        // Qoplama = gorizontal ulush × vertikal ulush (to'rtburchak uchun aniq).
        let span =
            |a: f32, b: f32, i: i32| (b.min(i as f32 + 1.0) - a.max(i as f32)).clamp(0.0, 1.0);
        let w = (ix1 - ix0) as usize;
        let cols: Vec<f32> = (ix0..ix1).map(|x| span(x0, x1, x)).collect();
        let mut data = vec![0.0f32; w * (iy1 - iy0) as usize];
        for (r, y) in (iy0..iy1).enumerate() {
            let cy = span(y0, y1, y);
            for (d, c) in data[r * w..(r + 1) * w].iter_mut().zip(&cols) {
                *d = c * cy;
            }
        }
        let m = Mask {
            x: ix0,
            y: iy0,
            w,
            h: (iy1 - iy0) as usize,
            data,
        };
        self.fill_mask_at(&m, 0, 0, color, clip);
    }

    /// Guruh shaffofligi: `clip` ichida hozirgi rasmni `before` bilan aralashtiradi
    /// (`alpha` — yangi chizilganning ulushi).
    pub fn blend_with(&mut self, before: &[u32], alpha: f32, clip: Clip) {
        let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
        let (x0, y0) = (clip.x0.max(0) as usize, clip.y0.max(0) as usize);
        let (x1, y1) = (
            (clip.x1.max(0) as usize).min(self.w),
            (clip.y1.max(0) as usize).min(self.h),
        );
        if x0 >= x1 {
            return;
        }
        for y in y0..y1 {
            let (s, e) = (y * self.w + x0, y * self.w + x1);
            for (p, &o) in self.px[s..e].iter_mut().zip(&before[s..e]) {
                let n = *p;
                if n == o {
                    continue;
                }
                let ch = |sh: u32| {
                    let (nv, ov) = ((n >> sh) & 255, (o >> sh) & 255);
                    ((nv * a + ov * (256 - a)) >> 8) << sh
                };
                *p = ch(16) | ch(8) | ch(0);
            }
        }
    }

    /// Ikki kadr orasida o'zgargan to'rtburchak (x, y, w, h); o'lcham boshqa bo'lsa — hammasi.
    pub fn diff(&self, prev: &Canvas) -> Option<(usize, usize, usize, usize)> {
        if (self.w, self.h) != (prev.w, prev.h) {
            return Some((0, 0, self.w, self.h));
        }
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0, 0);
        for y in 0..self.h {
            let (a, b) = (
                &self.px[y * self.w..(y + 1) * self.w],
                &prev.px[y * self.w..(y + 1) * self.w],
            );
            if a == b {
                continue;
            }
            let first = a.iter().zip(b).position(|(p, q)| p != q).unwrap_or(0);
            let last = a.iter().zip(b).rposition(|(p, q)| p != q).unwrap_or(0);
            x0 = x0.min(first);
            x1 = x1.max(last + 1);
            y0 = y0.min(y);
            y1 = y + 1;
        }
        (y1 > y0).then(|| (x0, y0, x1 - x0, y1 - y0))
    }

    /// O'zgartirilgan (aylantirilgan, qiyshaytirilgan) qatlamni qo'shadi. `black` va `white` — qatlam qora va oq fonda
    /// chizilgan holda: ularning farqidan shaffoflik tiklanadi (`a = 1 − (W − B)`,
    /// `B` esa oldindan ko'paytirilgan rang). `(cx, cy)` atrofida `angle` radianga
    /// `m` matritsa bilan o'zgartiriladi (`d → m·d`), bilinear interpolatsiya bilan.
    pub fn composite_linear(
        &mut self,
        black: &Canvas,
        white: &Canvas,
        (cx, cy): (f32, f32),
        m: [f32; 4],
        clip: Clip,
    ) {
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() < 1e-6 {
            return;
        }
        let inv = [m[3] / det, -m[1] / det, -m[2] / det, m[0] / det];
        // Qatlam egallagan to'rtburchak (manba).
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..black.h {
            for x in 0..black.w {
                let i = y * black.w + x;
                if black.px[i] != 0 || white.px[i] != 0x00FF_FFFF {
                    x0 = x0.min(x);
                    x1 = x1.max(x + 1);
                    y0 = y0.min(y);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if x0 >= x1 {
            return;
        }
        let rot = |x: f32, y: f32| {
            let (dx, dy) = (x - cx, y - cy);
            (cx + m[0] * dx + m[1] * dy, cy + m[2] * dx + m[3] * dy)
        };
        // Natija chegarasi: manba burchaklarini aylantiramiz.
        let corners = [
            rot(x0 as f32, y0 as f32),
            rot(x1 as f32, y0 as f32),
            rot(x0 as f32, y1 as f32),
            rot(x1 as f32, y1 as f32),
        ];
        let clip = clip.intersect(self.full());
        let bx0 =
            (corners.iter().map(|c| c.0).fold(f32::MAX, f32::min).floor() as i32).max(clip.x0);
        let by0 =
            (corners.iter().map(|c| c.1).fold(f32::MAX, f32::min).floor() as i32).max(clip.y0);
        let bx1 = (corners.iter().map(|c| c.0).fold(f32::MIN, f32::max).ceil() as i32).min(clip.x1);
        let by1 = (corners.iter().map(|c| c.1).fold(f32::MIN, f32::max).ceil() as i32).min(clip.y1);
        let ch = |p: u32, sh: u32| ((p >> sh) & 255) as f32;
        // Bitta kanal uchun bilinear tanlov (chegaradan tashqari — fon).
        let sample = |c: &Canvas, bg: u32, x: f32, y: f32| -> [f32; 3] {
            let (fx, fy) = (x - 0.5, y - 0.5);
            let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
            let (tx, ty) = (fx - ix as f32, fy - iy as f32);
            let at = |x: i32, y: i32| {
                if x < 0 || y < 0 || x >= c.w as i32 || y >= c.h as i32 {
                    bg
                } else {
                    c.px[y as usize * c.w + x as usize]
                }
            };
            let (p00, p10, p01, p11) = (
                at(ix, iy),
                at(ix + 1, iy),
                at(ix, iy + 1),
                at(ix + 1, iy + 1),
            );
            let mut out = [0.0; 3];
            for (k, sh) in [16u32, 8, 0].into_iter().enumerate() {
                let top = ch(p00, sh) * (1.0 - tx) + ch(p10, sh) * tx;
                let bot = ch(p01, sh) * (1.0 - tx) + ch(p11, sh) * tx;
                out[k] = top * (1.0 - ty) + bot * ty;
            }
            out
        };
        for y in by0..by1 {
            for x in bx0..bx1 {
                // Teskari aylantirish: natija pikseli markazi → manba.
                let (px, py) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let sx = cx + inv[0] * px + inv[1] * py;
                let sy = cy + inv[2] * px + inv[3] * py;
                let b = sample(black, 0, sx, sy);
                let w = sample(white, 0x00FF_FFFF, sx, sy);
                let a = (1.0 - ((w[0] - b[0]) + (w[1] - b[1]) + (w[2] - b[2])) / (3.0 * 255.0))
                    .clamp(0.0, 1.0);
                if a <= 0.002 {
                    continue;
                }
                let m = match &self.clip_mask {
                    Some(mask) => mask.at(x, y),
                    None => 1.0,
                };
                let i = y as usize * self.w + x as usize;
                let d = self.px[i];
                let mut out = 0u32;
                for (k, sh) in [16u32, 8, 0].into_iter().enumerate() {
                    let dv = ch(d, sh);
                    let v = dv + m * (b[k] - dv * a);
                    out |= (v.round().clamp(0.0, 255.0) as u32) << sh;
                }
                self.px[i] = out;
            }
        }
    }

    /// RGB baytlar (PNG uchun).
    pub fn rgb(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 3);
        for p in &self.px {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_covers_exact_pixels() {
        let mut p = Path::new();
        p.rounded_rect(2.0, 2.0, 4.0, 4.0, [0.0; 4], false);
        let m = rasterize(
            &p,
            Clip {
                x0: 0,
                y0: 0,
                x1: 10,
                y1: 10,
            },
        )
        .unwrap();
        let at = |x: i32, y: i32| {
            let (cx, cy) = (x - m.x, y - m.y);
            if cx < 0 || cy < 0 || cx >= m.w as i32 || cy >= m.h as i32 {
                return 0.0;
            }
            m.data[cy as usize * m.w + cx as usize]
        };
        assert!((at(3, 3) - 1.0).abs() < 1e-4);
        assert!((at(5, 5) - 1.0).abs() < 1e-4);
        assert!(at(6, 3).abs() < 1e-4);
        assert!(at(1, 3).abs() < 1e-4);
    }

    #[test]
    fn half_pixel_edge_is_half_covered() {
        let mut p = Path::new();
        p.rounded_rect(2.5, 0.0, 4.0, 4.0, [0.0; 4], false);
        let m = rasterize(
            &p,
            Clip {
                x0: 0,
                y0: 0,
                x1: 10,
                y1: 10,
            },
        )
        .unwrap();
        let v = m.data[(1 - m.y) as usize * m.w + (2 - m.x) as usize];
        assert!((v - 0.5).abs() < 1e-3, "{v}");
    }

    #[test]
    fn diff_finds_changed_rectangle() {
        let a = Canvas::new(10, 8, Color::WHITE);
        let mut b = Canvas::new(10, 8, Color::WHITE);
        assert_eq!(b.diff(&a), None);
        b.px[2 * 10 + 3] = 0;
        b.px[5 * 10 + 6] = 0;
        assert_eq!(b.diff(&a), Some((3, 2, 4, 4)));
    }

    #[test]
    fn hole_is_empty() {
        let mut p = Path::new();
        p.rounded_rect(0.0, 0.0, 10.0, 10.0, [0.0; 4], false);
        p.rounded_rect(2.0, 2.0, 6.0, 6.0, [0.0; 4], true);
        let m = rasterize(
            &p,
            Clip {
                x0: 0,
                y0: 0,
                x1: 10,
                y1: 10,
            },
        )
        .unwrap();
        assert!(m.data[5 * m.w + 5] < 1e-4);
        assert!((m.data[m.w + 1] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn overlapping_strokes_do_not_cancel() {
        let p = stroke(
            &[
                vec![pt(1.0, 5.0), pt(9.0, 5.0)],
                vec![pt(5.0, 1.0), pt(5.0, 9.0)],
            ],
            2.0,
        );
        let m = rasterize(
            &p,
            Clip {
                x0: 0,
                y0: 0,
                x1: 12,
                y1: 12,
            },
        )
        .unwrap();
        let center = m.data[(5 - m.y) as usize * m.w + (5 - m.x) as usize];
        assert!(center > 0.99, "{center}");
    }
}

#[cfg(test)]
mod blur_tests {
    use super::*;

    #[test]
    fn blur_rect_smooths_edge_and_keeps_flat_areas() {
        let mut c = Canvas::new(40, 10, Color::rgb(0, 0, 0));
        for y in 0..10 {
            for x in 20..40 {
                c.px[y * 40 + x] = 0x00ff_ffff;
            }
        }
        // Katta xiralik (yarim o'lchamdagi yo'l): o'ng yarmi oq, 80×40.
        let mut big = Canvas::new(80, 40, Color::rgb(0, 0, 0));
        for y in 0..40 {
            for x in 40..80 {
                big.px[y * 80 + x] = 0x00ff_ffff;
            }
        }
        let all = Clip {
            x0: 0,
            y0: 0,
            x1: 80,
            y1: 40,
        };
        big.blur_rect(all, 8.0);
        assert_eq!(big.px[20 * 80], 0);
        assert_eq!(big.px[20 * 80 + 79], 0x00ff_ffff);
        let row: Vec<u32> = (0..80).map(|x| big.px[20 * 80 + x] & 255).collect();
        assert!(row.windows(2).all(|p| p[0] <= p[1]), "monoton: {row:?}");
        assert!((90..170).contains(&row[40]), "{row:?}");
        c.blur_rect(
            Clip {
                x0: 0,
                y0: 0,
                x1: 40,
                y1: 10,
            },
            3.0,
        );
        assert_eq!(c.px[5 * 40], 0, "uzoq qora qoladi");
        assert_eq!(c.px[5 * 40 + 39], 0x00ff_ffff, "uzoq oq qoladi");
        let mid = c.px[5 * 40 + 20] & 255;
        assert!((60..200).contains(&mid), "chegara o'rtasi kulrang: {mid}");
    }
}
