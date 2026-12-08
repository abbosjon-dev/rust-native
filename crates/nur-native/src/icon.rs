//! Oyna ikonkasi: kichik SVG (`<rect>`, `<circle>`, `<path>`; `fill`, `stroke`,
//! `stroke-width`, `rx`) → ARGB piksellar (X11 `_NET_WM_ICON` uchun).

use crate::raster::{Canvas, Color, Path, Point, stroke};

/// SVG matnini `size × size` ARGB (`0xAARRGGBB`, oldindan ko'paytirilmagan) ga.
pub fn rasterize(svg: &str, size: usize) -> Option<Vec<u32>> {
    let view = attr(svg, "viewBox")
        .and_then(|vb| vb.split_whitespace().nth(2)?.parse::<f32>().ok())
        .unwrap_or(24.0);
    let k = size as f32 / view;
    // Ikki fon (qora/oq) ustida chizib, shaffoflik tiklanadi.
    let mut black = Canvas::new(size, size, Color::BLACK);
    let mut white = Canvas::new(size, size, Color::WHITE);
    let mut drawn = false;
    for (tag, el) in elements(svg) {
        let fill = match attr(el, "fill").as_deref() {
            Some("none") => None,
            Some(c) => crate::style::parse_color(c, Color::BLACK),
            None => Some(Color::BLACK),
        };
        let stroke_style = attr(el, "stroke")
            .filter(|s| s != "none")
            .and_then(|c| crate::style::parse_color(&c, Color::BLACK))
            .map(|c| (c, num(el, "stroke-width").unwrap_or(1.0)));
        let mut p = Path::new();
        let mut lines: Vec<Vec<Point>> = Vec::new();
        match tag {
            "rect" => {
                let (x, y) = (num(el, "x").unwrap_or(0.0), num(el, "y").unwrap_or(0.0));
                let (w, h) = (num(el, "width")?, num(el, "height")?);
                let r = num(el, "rx").unwrap_or(0.0).min(w / 2.0).min(h / 2.0);
                p.rounded_rect(x * k, y * k, w * k, h * k, [r * k; 4], false);
            }
            "circle" => {
                let (cx, cy, r) = (num(el, "cx")?, num(el, "cy")?, num(el, "r")?);
                p.circle(cx * k, cy * k, r * k);
            }
            "path" => {
                let d = attr(el, "d")?;
                for (pts, closed) in crate::svg::parse(&d, k, 0.0, 0.0) {
                    let mut line = pts.clone();
                    if closed && let Some(first) = pts.first() {
                        line.push(*first);
                    }
                    lines.push(line);
                    p.contours.push(pts);
                }
            }
            _ => continue,
        }
        let full = black.full();
        for c in [&mut black, &mut white] {
            if let Some(f) = fill {
                c.fill_path(&p, f, full);
            }
            if let Some((sc, sw)) = stroke_style {
                let outline = if lines.is_empty() {
                    p.contours
                        .iter()
                        .map(|c| {
                            let mut l = c.clone();
                            if let Some(first) = c.first() {
                                l.push(*first);
                            }
                            l
                        })
                        .collect()
                } else {
                    lines.clone()
                };
                c.fill_path(&stroke(&outline, sw * k), sc, full);
            }
        }
        drawn = true;
    }
    drawn.then(|| {
        black
            .px
            .iter()
            .zip(&white.px)
            .map(|(&b, &w)| {
                let ch = |v: u32, s: u32| (v >> s) & 255;
                // oq − qora = 255·(1 − α) har bir kanalda.
                let a = 255 - (ch(w, 8).saturating_sub(ch(b, 8)));
                if a == 0 {
                    return 0;
                }
                let un = |s: u32| (ch(b, s) * 255 + a / 2) / a;
                a << 24 | un(16).min(255) << 16 | un(8).min(255) << 8 | un(0).min(255)
            })
            .collect()
    })
}

/// `<teg ...>` elementlari (teg nomi, atributlar matni).
fn elements(svg: &str) -> impl Iterator<Item = (&str, &str)> {
    svg.split('<').skip(1).filter_map(|part| {
        let end = part.find('>')?;
        let body = &part[..end];
        let name_end = body
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(body.len());
        Some((&body[..name_end], &body[name_end..]))
    })
}

/// Atribut qiymati (`name="…"` yoki `name='…'`).
fn attr(el: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = el[from..].find(name) {
        let at = from + i;
        let before_ok = at == 0 || el[..at].ends_with(|c: char| c.is_whitespace());
        let rest = &el[at + name.len()..];
        if before_ok && let Some(rest) = rest.strip_prefix('=') {
            let q = rest.chars().next()?;
            let v = &rest[1..];
            return Some(v[..v.find(q)?].to_owned());
        }
        from = at + name.len();
    }
    None
}

fn num(el: &str, name: &str) -> Option<f32> {
    attr(el, name)?.trim().trim_end_matches("px").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'>\
        <rect width='32' height='32' rx='8' fill='#5b5bd6'/>\
        <path d='M9 16.5l4.5 4.5L23 11' fill='none' stroke='white' stroke-width='3.2'/></svg>";

    #[test]
    fn rect_and_stroked_path() {
        let px = rasterize(ICON, 32).expect("chizildi");
        assert_eq!(px.len(), 32 * 32);
        assert_eq!(px[0] >> 24, 0, "yumaloq burchak shaffof");
        assert_eq!(px[16 * 32 + 4], 0xFF5B_5BD6, "fon rangi");
        let tick = px[(21 * 32) + 14];
        assert!(
            tick >> 24 == 255 && (tick & 255) > 230,
            "oq belgi: {tick:08x}"
        );
        assert!(rasterize("<svg></svg>", 16).is_none());
    }
}
