//! SVG `path` ma'lumotini (`d="M5 12h14"`) chiziqlarga aylantiradi.

use crate::raster::{Path, Point, pt};

/// Har bir kichik yo'l: nuqtalar va yopiqmi.
pub fn parse(d: &str, scale: f32, dx: f32, dy: f32) -> Vec<(Vec<Point>, bool)> {
    let mut out: Vec<(Vec<Point>, bool)> = Vec::new();
    let mut nums = Numbers {
        s: d.as_bytes(),
        i: 0,
    };
    let mut cur = pt(0.0, 0.0);
    let mut start = cur;
    let mut last_ctrl: Option<Point> = None;
    let mut cmd = b'M';
    let mut path = Path::new();
    let tr = |p: Point| pt(p.x * scale + dx, p.y * scale + dy);
    let flush = |path: &mut Path, out: &mut Vec<(Vec<Point>, bool)>, closed: bool| {
        let done = std::mem::take(path).finish();
        for c in done.contours {
            out.push((c, closed));
        }
    };
    loop {
        nums.skip_sep();
        if let Some(&c) = nums.s.get(nums.i)
            && c.is_ascii_alphabetic()
        {
            cmd = c;
            nums.i += 1;
        } else if nums.i >= nums.s.len() {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { cur } else { pt(0.0, 0.0) };
        let p = |n: &mut Numbers| -> Option<Point> {
            let x = n.next()?;
            let y = n.next()?;
            Some(pt(base.x + x, base.y + y))
        };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let Some(to) = p(&mut nums) else { break };
                flush(&mut path, &mut out, false);
                path.move_to(tr(to));
                cur = to;
                start = to;
                // Keyingi juftliklar — chiziq.
                cmd = if rel { b'l' } else { b'L' };
                last_ctrl = None;
            }
            b'L' => {
                let Some(to) = p(&mut nums) else { break };
                path.line_to(tr(to));
                cur = to;
                last_ctrl = None;
            }
            b'H' => {
                let Some(x) = nums.next() else { break };
                cur = pt(if rel { cur.x + x } else { x }, cur.y);
                path.line_to(tr(cur));
                last_ctrl = None;
            }
            b'V' => {
                let Some(y) = nums.next() else { break };
                cur = pt(cur.x, if rel { cur.y + y } else { y });
                path.line_to(tr(cur));
                last_ctrl = None;
            }
            b'C' => {
                let (Some(c1), Some(c2), Some(to)) = (p(&mut nums), p(&mut nums), p(&mut nums))
                else {
                    break;
                };
                path.cubic_to(tr(c1), tr(c2), tr(to));
                last_ctrl = Some(c2);
                cur = to;
            }
            b'S' => {
                let (Some(c2), Some(to)) = (p(&mut nums), p(&mut nums)) else {
                    break;
                };
                let c1 = last_ctrl.map_or(cur, |c| pt(2.0 * cur.x - c.x, 2.0 * cur.y - c.y));
                path.cubic_to(tr(c1), tr(c2), tr(to));
                last_ctrl = Some(c2);
                cur = to;
            }
            b'Q' => {
                let (Some(c), Some(to)) = (p(&mut nums), p(&mut nums)) else {
                    break;
                };
                path.quad_to(tr(c), tr(to));
                last_ctrl = Some(c);
                cur = to;
            }
            b'T' => {
                let Some(to) = p(&mut nums) else { break };
                let c = last_ctrl.map_or(cur, |c| pt(2.0 * cur.x - c.x, 2.0 * cur.y - c.y));
                path.quad_to(tr(c), tr(to));
                last_ctrl = Some(c);
                cur = to;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(large), Some(sweep)) = (
                    nums.next(),
                    nums.next(),
                    nums.next(),
                    nums.flag(),
                    nums.flag(),
                ) else {
                    break;
                };
                let Some(to) = p(&mut nums) else { break };
                for q in arc(cur, to, rx, ry, rot, large, sweep) {
                    path.line_to(tr(q));
                }
                cur = to;
                last_ctrl = None;
            }
            b'Z' => {
                flush(&mut path, &mut out, true);
                cur = start;
                path.move_to(tr(cur));
                last_ctrl = None;
            }
            _ => break,
        }
    }
    flush(&mut path, &mut out, false);
    out
}

struct Numbers<'a> {
    s: &'a [u8],
    i: usize,
}

impl Numbers<'_> {
    fn skip_sep(&mut self) {
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_whitespace() || self.s[self.i] == b',')
        {
            self.i += 1;
        }
    }

    fn next(&mut self) -> Option<f32> {
        self.skip_sep();
        let start = self.i;
        let b = self.s;
        let mut i = self.i;
        if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
            i += 1;
        }
        let mut dot = false;
        while i < b.len() && (b[i].is_ascii_digit() || (b[i] == b'.' && !dot)) {
            dot |= b[i] == b'.';
            i += 1;
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        }
        if i == start {
            return None;
        }
        self.i = i;
        std::str::from_utf8(&b[start..i]).ok()?.parse().ok()
    }

    /// Yoy bayroqlari bitta raqam: "a9 9 0 1 0 0 18" da "1" va "0" ajratilmagan bo'lishi mumkin.
    fn flag(&mut self) -> Option<bool> {
        self.skip_sep();
        let c = *self.s.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

/// Yoyni nuqtalarga bo'ladi (SVG spetsifikatsiyasidagi markaz parametrlashuvi).
fn arc(p0: Point, p1: Point, rx: f32, ry: f32, rot: f32, large: bool, sweep: bool) -> Vec<Point> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 {
        return vec![p1];
    }
    let phi = rot.to_radians();
    let (cos, sin) = (phi.cos(), phi.sin());
    let dx = (p0.x - p1.x) / 2.0;
    let dy = (p0.y - p1.y) / 2.0;
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    let lambda = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lambda > 1.0 {
        let k = lambda.sqrt();
        rx *= k;
        ry *= k;
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut co = (num / den).max(0.0).sqrt();
    if large == sweep {
        co = -co;
    }
    let cx1 = co * rx * y1 / ry;
    let cy1 = -co * ry * x1 / rx;
    let cx = cos * cx1 - sin * cy1 + (p0.x + p1.x) / 2.0;
    let cy = sin * cx1 + cos * cy1 + (p0.y + p1.y) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let t1 = angle(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dt = angle(
        (x1 - cx1) / rx,
        (y1 - cy1) / ry,
        (-x1 - cx1) / rx,
        (-y1 - cy1) / ry,
    );
    if !sweep && dt > 0.0 {
        dt -= std::f32::consts::TAU;
    } else if sweep && dt < 0.0 {
        dt += std::f32::consts::TAU;
    }
    let n = ((dt.abs() * rx.max(ry)).sqrt() * 3.0).clamp(4.0, 64.0) as usize;
    (1..=n)
        .map(|i| {
            let t = t1 + dt * i as f32 / n as f32;
            let (x, y) = (rx * t.cos(), ry * t.sin());
            pt(cos * x - sin * y + cx, sin * x + cos * y + cy)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_relative_commands() {
        let p = parse("M12 5v14M5 12h14", 1.0, 0.0, 0.0);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].0, vec![pt(12.0, 5.0), pt(12.0, 19.0)]);
        assert_eq!(p[1].0, vec![pt(5.0, 12.0), pt(19.0, 12.0)]);
    }

    #[test]
    fn full_circle_from_two_arcs() {
        let p = parse("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z", 1.0, 0.0, 0.0);
        let pts = &p[0].0;
        assert!(p[0].1, "yopiq");
        for q in pts {
            let r = ((q.x - 12.0).powi(2) + (q.y - 12.0).powi(2)).sqrt();
            assert!((r - 9.0).abs() < 0.05, "{q:?} {r}");
        }
        assert!(pts.iter().any(|q| q.x < 4.0), "chap tomonga ham boradi");
    }
}
