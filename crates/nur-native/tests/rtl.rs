//! `direction: rtl` va `dir="rtl"`: matn o'ngdan, flex qatori ko'zgu aksida.

use nur::{El, el, text};
use nur_native::{Headless, Options};

fn page(body: impl FnOnce() -> El + 'static) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(300, 200), body)?;
    h.settle();
    Some(h)
}

/// Qora piksellar (matn) qaysi x oralig'ida.
fn ink_span(h: &Headless, y0: usize, y1: usize) -> Option<(usize, usize)> {
    let c = h.render();
    let mut span: Option<(usize, usize)> = None;
    for y in y0..y1 {
        for x in 0..c.w {
            if c.px[y * c.w + x] & 255 < 100 {
                span = Some(span.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
            }
        }
    }
    span
}

fn color_at(h: &Headless, x: usize, y: usize) -> u32 {
    let c = h.render();
    c.px[y * c.w + x]
}

fn para(dir: &'static str, align: Option<&'static str>) -> El {
    let mut d = el("div")
        .style("width", "300px")
        .style("font-size", "20px")
        .style("color", "#000")
        .child(text("Salom"));
    if !dir.is_empty() {
        d = d.style("direction", dir);
    }
    if let Some(a) = align {
        d = d.style("text-align", a);
    }
    d
}

#[test]
fn paragraph_starts_on_the_right() {
    let Some(h) = page(|| para("", None)) else {
        return;
    };
    let (a, _) = ink_span(&h, 0, 30).expect("matn");
    assert!(a < 20, "ltr: chapda ({a})");
    let Some(h) = page(|| para("rtl", None)) else {
        return;
    };
    let (_, z) = ink_span(&h, 0, 30).expect("matn");
    assert!(z > 280, "rtl: o'ngda ({z})");
    // `text-align: left` yo'nalishdan qat'i nazar chap; `end` — rtl'da chap.
    let Some(h) = page(|| para("rtl", Some("left"))) else {
        return;
    };
    assert!(ink_span(&h, 0, 30).unwrap().0 < 20);
    let Some(h) = page(|| para("rtl", Some("end"))) else {
        return;
    };
    assert!(ink_span(&h, 0, 30).unwrap().0 < 20);
    let Some(h) = page(|| para("", Some("right"))) else {
        return;
    };
    assert!(ink_span(&h, 0, 30).unwrap().1 > 280);
}

fn swatch(c: &'static str) -> El {
    el("div")
        .style("width", "50px")
        .style("height", "50px")
        .style("background", c)
}

#[test]
fn flex_row_and_blocks_mirror_with_dir_attribute() {
    let Some(h) = page(|| {
        el("div")
            .attr("dir", "rtl")
            .child(
                el("div")
                    .style("display", "flex")
                    .style("gap", "10px")
                    .child(swatch("rgb(255, 0, 0)"))
                    .child(swatch("rgb(0, 0, 255)")),
            )
            .child(swatch("rgb(0, 255, 0)"))
    }) else {
        return;
    };
    // Birinchi (qizil) — o'ng chetda, keyin ko'k; yashil blok ham o'ngda.
    assert_eq!(color_at(&h, 275, 25), 0xFF0000);
    assert_eq!(color_at(&h, 215, 25), 0x0000FF);
    assert_ne!(color_at(&h, 25, 25), 0xFF0000);
    assert_eq!(color_at(&h, 275, 75), 0x00FF00);
    assert_ne!(color_at(&h, 25, 75), 0x00FF00);
}

#[test]
fn input_text_aligns_right() {
    let Some(h) = page(|| {
        el("input")
            .attr("dir", "rtl")
            .attr("value", "abc")
            .style("width", "280px")
            .style("font-size", "20px")
            .style("color", "#000")
            .style("border", "none")
            .style("background", "#fff")
    }) else {
        return;
    };
    let (a, z) = ink_span(&h, 0, 30).expect("matn");
    assert!(a > 200 && z < 295, "o'ngda: {a}..{z}");
}
