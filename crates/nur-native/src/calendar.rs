//! # Sana tanlagich (`<input type=date>`)
//!
//! Brauzerdagi tizim kalendari o'rnida: oy jadvali (dushanbadan boshlanadi), oylar
//! orasida o'tish, bugungi kun va tanlangan kun belgilari, "Bugun" va "Tozalash".
//! Bu yerda faqat hisob-kitob va joylashuv; chizish — [`crate::render::paint_calendar`].

use nur::backend::NodeId;

use crate::layout::Rect;

pub const W: f32 = 296.0;
pub const PAD: f32 = 12.0;
pub const HEAD: f32 = 44.0;
pub const WEEK: f32 = 26.0;
pub const CELL_H: f32 = 36.0;
pub const FOOT: f32 = 48.0;
pub const H: f32 = PAD + HEAD + WEEK + 6.0 * CELL_H + FOOT;

pub const MONTHS: [&str; 12] = [
    "Yanvar", "Fevral", "Mart", "Aprel", "May", "Iyun", "Iyul", "Avgust", "Sentabr", "Oktabr",
    "Noyabr", "Dekabr",
];
pub const DAYS: [&str; 7] = ["Du", "Se", "Ch", "Pa", "Ju", "Sh", "Ya"];

/// Kalendardagi bosiladigan joy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Prev,
    Next,
    Day(u32),
    Today,
    Clear,
}

/// Sana: (yil, oy 1–12, kun 1–31).
pub type Date = (i32, u32, u32);

pub fn parse(s: &str) -> Option<Date> {
    let mut it = s.trim().splitn(3, '-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=days_in_month(y, m)).contains(&d)).then_some((y, m, d))
}

pub fn format((y, m, d): Date) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Hafta kuni: 0 — dushanba, ..., 6 — yakshanba.
pub fn weekday((y, m, d): Date) -> u32 {
    // Howard Hinnant: 1970-01-01 dan beri kunlar (u payshanba edi).
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days + 3).rem_euclid(7) as u32
}

pub struct Calendar {
    pub field: NodeId,
    pub year: i32,
    pub month: u32,
    /// Klaviatura bilan tanlanayotgan kun (ko'rsatilgan oyda).
    pub cursor: u32,
    pub selected: Option<Date>,
    pub today: Date,
    pub panel: Rect,
    pub hover: Option<Part>,
}

impl Calendar {
    /// `anchor` — maydon joyi; panel uning ostida (joy bo'lmasa — ustida).
    pub fn new(
        field: NodeId,
        value: &str,
        today: &str,
        anchor: Rect,
        (vw, vh): (f32, f32),
    ) -> Self {
        let today = parse(today).unwrap_or((2026, 1, 1));
        let selected = parse(value);
        let (year, month, cursor) = selected.unwrap_or(today);
        let w = W.min(vw - 16.0);
        let below = anchor.y + anchor.h + 6.0;
        let y = if below + H <= vh - 8.0 {
            below
        } else if anchor.y - 6.0 - H >= 8.0 {
            anchor.y - 6.0 - H
        } else {
            (vh - 8.0 - H).max(8.0)
        };
        let x = anchor.x.min(vw - 8.0 - w).max(8.0);
        Calendar {
            field,
            year,
            month,
            cursor,
            selected,
            today,
            panel: Rect { x, y, w, h: H },
            hover: None,
        }
    }

    pub fn days(&self) -> u32 {
        days_in_month(self.year, self.month)
    }

    /// Oyning birinchi kuni qaysi ustunda (0 — dushanba).
    pub fn offset(&self) -> u32 {
        weekday((self.year, self.month, 1))
    }

    fn cell_w(&self) -> f32 {
        (self.panel.w - 2.0 * PAD) / 7.0
    }

    pub fn part_rect(&self, part: Part) -> Rect {
        let p = self.panel;
        match part {
            Part::Prev => Rect {
                x: p.x + p.w - PAD - 2.0 * 36.0,
                y: p.y + PAD + 4.0,
                w: 36.0,
                h: 36.0,
            },
            Part::Next => Rect {
                x: p.x + p.w - PAD - 36.0,
                y: p.y + PAD + 4.0,
                w: 36.0,
                h: 36.0,
            },
            Part::Day(d) => {
                let i = self.offset() + d - 1;
                let cw = self.cell_w();
                Rect {
                    x: p.x + PAD + (i % 7) as f32 * cw,
                    y: p.y + PAD + HEAD + WEEK + (i / 7) as f32 * CELL_H,
                    w: cw,
                    h: CELL_H,
                }
            }
            Part::Clear => Rect {
                x: p.x + PAD,
                y: p.y + p.h - FOOT + 6.0,
                w: 96.0,
                h: 36.0,
            },
            Part::Today => Rect {
                x: p.x + p.w - PAD - 96.0,
                y: p.y + p.h - FOOT + 6.0,
                w: 96.0,
                h: 36.0,
            },
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let p = self.panel;
        x >= p.x && y >= p.y && x < p.x + p.w && y < p.y + p.h
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Part> {
        let inside = |r: Rect| x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h;
        [Part::Prev, Part::Next, Part::Today, Part::Clear]
            .into_iter()
            .chain((1..=self.days()).map(Part::Day))
            .find(|p| inside(self.part_rect(*p)))
    }

    /// Ko'rsatilgan oyni `n` ga suradi (kursor kuni oyga sig'diriladi).
    pub fn shift_month(&mut self, n: i32) {
        let m = self.year * 12 + self.month as i32 - 1 + n;
        self.year = m.div_euclid(12);
        self.month = m.rem_euclid(12) as u32 + 1;
        self.cursor = self.cursor.min(self.days());
    }

    /// Kursorni `n` kunga suradi (kerak bo'lsa — qo'shni oyga o'tadi).
    pub fn move_cursor(&mut self, n: i32) {
        let mut d = self.cursor as i32 + n;
        while d < 1 {
            self.shift_month(-1);
            d += self.days() as i32;
        }
        while d > self.days() as i32 {
            d -= self.days() as i32;
            self.shift_month(1);
        }
        self.cursor = d as u32;
    }

    pub fn title(&self) -> String {
        format!("{} {}", MONTHS[self.month as usize - 1], self.year)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(weekday((1970, 1, 1)), 3);
        assert_eq!(weekday((2026, 1, 1)), 3, "payshanba");
        assert_eq!(weekday((2024, 2, 29)), 3);
        assert_eq!(weekday((2000, 3, 1)), 2);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(parse("2026-02-30"), None);
        assert_eq!(parse("2026-12-08"), Some((2026, 12, 8)));
        assert_eq!(format((2026, 3, 5)), "2026-03-05");
    }

    #[test]
    fn navigation() {
        let r = Rect {
            x: 10.0,
            y: 10.0,
            w: 200.0,
            h: 40.0,
        };
        let mut c = Calendar::new(NodeId(1), "2026-01-31", "2026-12-08", r, (420.0, 760.0));
        assert_eq!((c.year, c.month, c.cursor), (2026, 1, 31));
        c.shift_month(1);
        assert_eq!((c.year, c.month, c.cursor), (2026, 2, 28));
        c.move_cursor(1);
        assert_eq!((c.month, c.cursor), (3, 1));
        c.move_cursor(-1);
        assert_eq!((c.month, c.cursor), (2, 28));
        c.shift_month(-2);
        assert_eq!((c.year, c.month), (2025, 12));
        // Birinchi kun to'g'ri ustunda: 2025-12-01 — dushanba.
        assert_eq!(c.offset(), 0);
        let d = c.part_rect(Part::Day(1));
        assert_eq!(c.hit(d.x + 2.0, d.y + 2.0), Some(Part::Day(1)));
    }
}
