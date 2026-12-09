//! `list-style-position`, `text-underline-offset`, `scrollbar-color` / `scrollbar-width: thin`.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn list_inside_marker() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div")
            .child(el("ul").attr("id", "out").child(el("li").child("Bir")))
            .child(
                el("ul")
                    .attr("id", "in")
                    .style("list-style-position", "inside")
                    .child(el("li").attr("id", "li").child("Ikki")),
            )
            .child(
                el("ol")
                    .style("list-style", "decimal inside")
                    .child(el("li").child("Uch")),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let li = b.rect_of(b.find_by_attr("id", "li").unwrap()).unwrap();
    let rects = b.text_rects();
    let find = |t: &str| rects.iter().find(|(s, _)| s.contains(t)).map(|r| r.1);
    let ikki = find("Ikki").unwrap();
    // Ichkarida: marker li chegarasi ichida, matn undan keyin.
    let inside = find("•").unwrap();
    assert!(
        (inside.y - ikki.y).abs() < 2.0 && inside.x >= li.x - 0.5,
        "{rects:?}"
    );
    assert!(ikki.x > inside.x + 4.0);
    // Tashqi marker oddiy matn qatoriga qo'shilmaydi.
    assert_eq!(rects.iter().filter(|(s, _)| s.contains('•')).count(), 1);
    assert!(b.painted_text().contains("1."), "{}", b.painted_text());
}

fn red_rows(c: &nur_native::raster::Canvas) -> Vec<usize> {
    (0..c.h)
        .filter(|y| {
            (0..c.w).any(|x| {
                let p = c.px[y * c.w + x];
                (p >> 16) & 255 > 200 && (p >> 8) & 255 < 60 && p & 255 < 60
            })
        })
        .collect()
}

#[test]
fn underline_offset() {
    let line = |off: &'static str| {
        let h = Headless::new(&Options::new("t").ephemeral().size(200, 100), move || {
            el("p")
                .style("text-decoration", "underline red 2px")
                .style("color", "white")
                .style("text-underline-offset", off)
                .child("Matn")
        })?;
        h.settle();
        let c = h.render();
        let k = c.w as f32 / 200.0;
        Some(*red_rows(&c).last()? as f32 / k)
    };
    let (Some(a), Some(b)) = (line("auto"), line("10px")) else {
        return;
    };
    assert!(b - a > 6.0 && b - a < 12.0, "{a} {b}");
}

#[test]
fn scrollbar_colors() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div")
            .attr("id", "s")
            .style("height", "100px")
            .style("width", "200px")
            .style("overflow", "auto")
            .style("scrollbar-color", "rgb(255,0,0) rgb(0,0,255)")
            .style("scrollbar-width", "thin")
            .child(el("div").style("height", "400px"))
    }) else {
        return;
    };
    h.settle();
    let c = h.render();
    let k = c.w as f32 / 300.0;
    let (mut red, mut blue) = (0, 0);
    for y in 0..(100.0 * k) as usize {
        for x in (150.0 * k) as usize..(200.0 * k) as usize {
            let p = c.px[y * c.w + x];
            let (r, g, bl) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            if r > 200 && g < 80 && bl < 80 {
                red += 1;
            }
            if bl > 200 && r < 80 && g < 80 {
                blue += 1;
            }
        }
    }
    assert!(red > 0 && blue > red, "red {red} blue {blue}");
    // Ingichka: 3 px enli.
    let cols = (0..c.w)
        .filter(|x| {
            (0..c.h).any(|y| c.px[y * c.w + x] & 255 > 200 && (c.px[y * c.w + x] >> 16) & 255 < 80)
        })
        .count();
    assert!((cols as f32 / k - 3.0).abs() < 1.5, "{cols}");
}

#[test]
fn underline_position_under() {
    let line = |pos: &'static str| {
        let h = Headless::new(&Options::new("t").ephemeral().size(200, 100), move || {
            el("p")
                .style("text-decoration", "underline red 2px")
                .style("color", "white")
                .style("font-size", "20px")
                .style("text-underline-position", pos)
                .child("Matn")
        })?;
        h.settle();
        let c = h.render();
        let k = c.w as f32 / 200.0;
        Some(*red_rows(&c).last()? as f32 / k)
    };
    let (Some(a), Some(b)) = (line("auto"), line("under")) else {
        return;
    };
    assert!(b - a > 2.0, "{a} {b}");
}
