//! Ko'p ustunli matn: `column-count`, `column-width`, `column-gap`, `column-rule`.

use nur::backend::Backend as _;
use nur::el;
use nur_native::{Headless, Options};

const TEXT: &str = "Lorem ipsum dolor sit amet consectetur adipiscing elit sed do \
    eiusmod tempor incididunt ut labore et dolore magna aliqua ut enim ad minim \
    veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo \
    consequat duis aute irure dolor in reprehenderit in voluptate velit esse cillum";

fn page(css: &str) -> Option<Headless> {
    let h = Headless::new(&Options::new("t").ephemeral().size(500, 500), || {
        el("div")
            .attr("id", "m")
            .child(el("h3").attr("id", "h").child("Sarlavha"))
            .child(el("p").child(TEXT))
            .child(el("p").attr("id", "last").child(TEXT))
    })?;
    h.backend.add_stylesheet(css);
    h.settle();
    Some(h)
}

#[test]
fn balanced_three_columns() {
    let Some(h) = page(
        "body { margin: 0 } #m { width: 460px; column-count: 3; column-gap: 20px;
         column-rule: 2px solid red; font-size: 14px; line-height: 20px }
         p, h3 { margin: 0 0 10px }",
    ) else {
        return;
    };
    if std::env::var_os("NUR_SHOTS").is_some() {
        let _ = h.save_png("/tmp/columns.png");
    }
    let m = h
        .backend
        .rect_of(h.backend.find_by_attr("id", "m").unwrap())
        .unwrap();
    // Bitta ustunda (140px) matn ancha baland — uchga bo'linib ~uchdan biri.
    let one = Headless::new(&Options::new("t").ephemeral().size(500, 2000), || {
        el("div")
            .attr("id", "m")
            .child(el("h3").child("Sarlavha"))
            .child(el("p").child(TEXT))
            .child(el("p").child(TEXT))
    })
    .unwrap();
    one.backend.add_stylesheet(
        "body { margin: 0 } #m { width: 140px; font-size: 14px; line-height: 20px }
         p, h3 { margin: 0 0 10px }",
    );
    one.settle();
    let full = one
        .backend
        .rect_of(one.backend.find_by_attr("id", "m").unwrap())
        .unwrap()
        .h;
    assert!(
        m.h < full / 3.0 + 40.0 && m.h >= full / 3.0 - 10.0,
        "{} vs {full}",
        m.h
    );
    // Sarlavha 1-ustunda, oxirgi paragraf matni 3-ustunda.
    let frags_x: Vec<f32> = h.backend.text_rects().iter().map(|(_, r)| r.x).collect();
    let cols: std::collections::BTreeSet<i32> =
        frags_x.iter().map(|x| (*x / 160.0) as i32).collect();
    assert_eq!(cols.len(), 3, "uch ustun: {frags_x:?}");
    // Ustunlar orasida qizil chiziq (x = 140 + 10 - 1 .. +1).
    let c = h.render();
    let k = c.w / 500;
    let y = (m.h as usize / 2) * k;
    let red = (148 * k..152 * k).any(|x| c.px[y * c.w + x] & 0xffffff == 0xff0000);
    assert!(red, "column-rule");
}

#[test]
fn column_width_auto_count() {
    // 460px, `columns: 100px`, gap normal (1em = 14px) → 4 ustun.
    let Some(h) = page(
        "body { margin: 0 } #m { width: 460px; columns: 100px; font-size: 14px; line-height: 20px }
         p, h3 { margin: 0 }",
    ) else {
        return;
    };
    let xs: std::collections::BTreeSet<i32> = h
        .backend
        .text_rects()
        .iter()
        .map(|(_, r)| (r.x / 115.0) as i32)
        .collect();
    assert_eq!(xs.len(), 4, "{xs:?}");
}

#[test]
fn column_span_all() {
    let Some(h) = page(
        "body { margin: 0 } #m { width: 460px; column-count: 2; column-gap: 20px;
         font-size: 14px; line-height: 20px }
         p, h3 { margin: 0 0 10px } #last { column-span: all }",
    ) else {
        return;
    };
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let m = r("m");
    let last = r("last");
    // To'liq enli va birinchi (ustunli) bo'lakdan keyin.
    assert_eq!(last.w, 460.0);
    assert_eq!(last.x, m.x);
    let rects = b.text_rects();
    let right_col = rects
        .iter()
        .filter(|(_, rr)| rr.y < last.y && rr.x > m.x + 230.0)
        .count();
    assert!(right_col > 0, "birinchi bo'lak ikki ustunda");
    let before_max = rects
        .iter()
        .filter(|(_, rr)| rr.y < last.y)
        .map(|(_, rr)| rr.y + rr.h)
        .fold(0.0, f32::max);
    assert!(before_max <= last.y + 0.5);
    let end = last.y + last.h - m.y;
    assert!(m.h >= end && m.h <= end + 10.5, "{m:?} {last:?}");
}

#[test]
fn column_breaks() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(500, 500), || {
        el("div")
            .attr("id", "m")
            .child(el("div").attr("id", "a").style("height", "40px"))
            .child(el("div").attr("id", "b").style("height", "40px"))
            .child(el("div").attr("id", "c").style("height", "40px"))
            .child(el("div").attr("id", "d").style("height", "40px"))
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#m { width: 400px; column-count: 2; column-gap: 0 } #b { break-after: column }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let m = r("m");
    // a, b — birinchi ustunda; c, d — ikkinchisida (b dan keyin majburiy uzilish).
    assert_eq!((r("a").x, r("b").x), (m.x, m.x));
    assert_eq!((r("c").x, r("d").x), (m.x + 200.0, m.x + 200.0));
    assert_eq!(r("c").y, m.y);
}

#[test]
fn break_inside_avoid() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(500, 500), || {
        el("div")
            .attr("id", "m")
            .child(el("div").style("height", "50px"))
            .child(
                el("div")
                    .attr("id", "card")
                    .child(el("div").style("height", "30px"))
                    .child(el("div").attr("id", "inner2").style("height", "30px")),
            )
    }) else {
        return;
    };
    h.backend.add_stylesheet(
        "#m { width: 400px; column-count: 2; column-gap: 0 } #card { break-inside: avoid }",
    );
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (m, card) = (r("m"), r("card"));
    // Karta bo'linmaydi: butunligicha ikkinchi ustunda.
    assert_eq!((card.x, card.y), (m.x + 200.0, m.y));
    assert_eq!(r("inner2").x, card.x);
}
