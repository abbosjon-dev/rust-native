//! # Oyna sarlavhasi (client-side decorations)
//!
//! Kompozitor oyna ramkasini chizmasa (masalan, GNOME), sarlavha qatorini o'zimiz
//! chizamiz: nom, "yig'ish", "kattalashtirish", "yopish" tugmalari. Rangi ilova
//! yuqori chetidan olinadi — sarlavha ilova sarlavhasi bilan qo'shilib ketadi.

use crate::font::Fonts;
use crate::raster::{Canvas, Color, Path, Point, stroke};

/// Sarlavha balandligi (mantiqiy px).
pub const HEIGHT: f32 = 36.0;
const BUTTON: f32 = 24.0;
const GAP: f32 = 8.0;
const PAD: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Minimize,
    Maximize,
    Close,
    /// Sarlavhaning bo'sh joyi: sudrash — oynani surish.
    Bar,
}

pub struct TitleBar {
    pub title: String,
    fonts: Option<Fonts>,
    pub hover: Option<Part>,
    pub active: bool,
    pub maximized: bool,
    pub bg: Color,
}

impl TitleBar {
    pub fn new(title: &str) -> Self {
        TitleBar {
            title: title.to_owned(),
            fonts: Fonts::system(),
            hover: None,
            active: true,
            maximized: false,
            bg: Color::rgb(0xf4, 0xf5, 0xf9),
        }
    }

    /// Tugma markazi (mantiqiy px), o'ngdan: yopish, kattalashtirish, yig'ish.
    fn button_center(part: Part, w: f32) -> Option<(f32, f32)> {
        let i = match part {
            Part::Close => 0.0,
            Part::Maximize => 1.0,
            Part::Minimize => 2.0,
            Part::Bar => return None,
        };
        Some((w - PAD - BUTTON / 2.0 - i * (BUTTON + GAP), HEIGHT / 2.0))
    }

    /// Mantiqiy koordinatadagi qism (`y < HEIGHT` deb faraz qilinadi).
    pub fn hit(&self, x: f32, y: f32, w: f32) -> Part {
        for part in [Part::Close, Part::Maximize, Part::Minimize] {
            if let Some((cx, cy)) = Self::button_center(part, w)
                && (x - cx).abs() <= BUTTON / 2.0 + GAP / 2.0
                && (y - cy).abs() <= BUTTON / 2.0 + 4.0
            {
                return part;
            }
        }
        Part::Bar
    }

    fn ink(&self) -> Color {
        // Fon yorqinligiga qarab: qorong'i fonda och, och fonda to'q yozuv.
        let lum = 0.299 * f32::from(self.bg.r)
            + 0.587 * f32::from(self.bg.g)
            + 0.114 * f32::from(self.bg.b);
        let ink = if lum < 128.0 {
            Color::rgb(0xee, 0xee, 0xf2)
        } else {
            Color::rgb(0x2a, 0x2c, 0x33)
        };
        if self.active {
            ink
        } else {
            ink.mix(self.bg, 0.45)
        }
    }

    /// `w` — fizik kenglik, `k` — masshtab. Natija: `w × HEIGHT·k` rasm.
    pub fn draw(&self, w: usize, k: f32) -> Canvas {
        let h = (HEIGHT * k).round() as usize;
        let mut c = Canvas::new(w, h, self.bg);
        let clip = c.full();
        let ink = self.ink();
        let lw = w as f32 / k;
        // Pastki ingichka chiziq — sarlavha va ilova orasida.
        let mut line = Path::new();
        line.rounded_rect(
            0.0,
            h as f32 - k.max(1.0),
            w as f32,
            k.max(1.0),
            [0.0; 4],
            false,
        );
        c.fill_path(&line, ink.with_alpha(0.08), clip);

        for part in [Part::Close, Part::Maximize, Part::Minimize] {
            let Some((cx, cy)) = Self::button_center(part, lw) else {
                continue;
            };
            let (cx, cy) = (cx * k, cy * k);
            let r = BUTTON / 2.0 * k;
            let hovered = self.hover == Some(part);
            let bg = match (part, hovered) {
                (Part::Close, true) => Some(Color::rgb(0xe5, 0x48, 0x4d)),
                (_, true) => Some(ink.with_alpha(0.14)),
                _ => Some(ink.with_alpha(0.06)),
            };
            if let Some(bg) = bg {
                let mut p = Path::new();
                p.circle(cx, cy, r);
                c.fill_path(&p, bg, clip);
            }
            let icon = if part == Part::Close && hovered {
                Color::WHITE
            } else {
                ink
            };
            let s = 4.0 * k;
            let pt = |x: f32, y: f32| Point {
                x: cx + x * s,
                y: cy + y * s,
            };
            let lines: Vec<Vec<Point>> = match part {
                Part::Close => vec![
                    vec![pt(-1.0, -1.0), pt(1.0, 1.0)],
                    vec![pt(1.0, -1.0), pt(-1.0, 1.0)],
                ],
                Part::Minimize => vec![vec![pt(-1.0, 0.5), pt(1.0, 0.5)]],
                Part::Maximize if self.maximized => vec![
                    vec![
                        pt(-1.0, -0.5),
                        pt(0.5, -0.5),
                        pt(0.5, 1.0),
                        pt(-1.0, 1.0),
                        pt(-1.0, -0.5),
                    ],
                    vec![
                        pt(-0.5, -0.5),
                        pt(-0.5, -1.0),
                        pt(1.0, -1.0),
                        pt(1.0, 0.5),
                        pt(0.5, 0.5),
                    ],
                ],
                Part::Maximize => vec![vec![
                    pt(-1.0, -1.0),
                    pt(1.0, -1.0),
                    pt(1.0, 1.0),
                    pt(-1.0, 1.0),
                    pt(-1.0, -1.0),
                ]],
                Part::Bar => Vec::new(),
            };
            c.fill_path(&stroke(&lines, 1.3 * k), icon, clip);
        }

        // Nom: o'rtada, tugmalarga tegmasdan (sig'masa — "…" bilan).
        if let Some(fonts) = &self.fonts {
            let size = 13.5 * k;
            let room = (lw - 2.0 * (PAD + 3.0 * BUTTON + 2.0 * GAP) - 2.0 * PAD).max(0.0) * k;
            let mut title = self.title.clone();
            if fonts.measure(&title, size, true, 0.0) > room {
                while !title.is_empty() && fonts.measure(&title, size, true, 0.0) + size > room {
                    title.pop();
                }
                title = format!("{}…", title.trim_end());
            }
            let tw = fonts.measure(&title, size, true, 0.0);
            let face = fonts.face(true);
            let asc = face.ascender * size;
            let desc = -face.descender * size;
            let baseline = ((h as f32 - (asc + desc)) / 2.0 + asc).round() as i32;
            let mut pen = (w as f32 - tw) / 2.0;
            for ch in title.chars() {
                let gid = face.glyph_id(ch);
                let gx = pen.round() as i32;
                fonts.glyph_mask(true, gid, size, |m| {
                    if let Some(m) = m {
                        c.fill_mask_at(m, gx, baseline, ink, clip);
                    }
                });
                pen += face.advance(gid) * size;
            }
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_buttons_from_the_right() {
        let bar = TitleBar::new("Vazifa");
        let w = 400.0;
        let y = HEIGHT / 2.0;
        assert_eq!(bar.hit(w - PAD - BUTTON / 2.0, y, w), Part::Close);
        assert_eq!(bar.hit(w - PAD - BUTTON * 1.5 - GAP, y, w), Part::Maximize);
        assert_eq!(
            bar.hit(w - PAD - BUTTON * 2.5 - GAP * 2.0, y, w),
            Part::Minimize
        );
        assert_eq!(bar.hit(100.0, y, w), Part::Bar);
    }

    #[test]
    fn draws_at_scale() {
        let bar = TitleBar::new("Vazifa");
        let c = bar.draw(800, 2.0);
        assert_eq!((c.w, c.h), (800, 72));
        // Yopish tugmasi foni chizilgan (bir xil fon emas).
        let (cx, cy) = TitleBar::button_center(Part::Close, 400.0).unwrap();
        let px = c.px[(cy * 2.0) as usize * c.w + (cx * 2.0 - 16.0) as usize];
        assert_ne!(px, c.px[0]);
    }
}
