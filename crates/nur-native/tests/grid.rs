//! `display: grid`: `grid-template-columns`, `repeat()`, `fr`, `gap`, `span`.

use nur::el;
use nur_native::{Headless, Options};

fn cell(id: &str) -> nur::El {
    el("div").attr("id", id).style("height", "20px")
}

fn rects(h: &Headless, ids: &[&str]) -> Vec<(f32, f32, f32, f32)> {
    let b = &h.backend;
    ids.iter()
        .map(|id| {
            let r = b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
            (r.x, r.y, r.w, r.h)
        })
        .collect()
}

#[test]
fn columns_fr_gap_and_span() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div").style("padding", "0").child(
            el("div")
                .attr("id", "g")
                .style("width", "310px")
                .style("display", "grid")
                .style("grid-template-columns", "100px 1fr 2fr")
                .style("gap", "10px 5px")
                .child(cell("a"))
                .child(cell("b").style("height", "auto"))
                .child(cell("c").style("height", "30px"))
                .child(cell("d").style("grid-column", "span 2"))
                .child(cell("e"))
                .child(
                    cell("f")
                        .style("grid-column", "1 / -1")
                        .style("height", "auto"),
                ),
        )
    }) else {
        return;
    };
    h.settle();
    let g = rects(&h, &["g"])[0];
    let r = rects(&h, &["a", "b", "c", "d", "e", "f"]);
    let rel: Vec<_> = r
        .iter()
        .map(|&(x, y, w, hh)| (x - g.0, y - g.1, w, hh))
        .collect();
    // 310 - 100 - 2*5 = 200 → 1fr = 66.67, 2fr = 133.33.
    assert_eq!(rel[0], (0.0, 0.0, 100.0, 20.0));
    assert!(
        (rel[1].0 - 105.0).abs() < 0.01 && (rel[1].2 - 200.0 / 3.0).abs() < 0.01,
        "{:?}",
        rel[1]
    );
    assert!((rel[2].2 - 400.0 / 3.0).abs() < 0.01);
    // 1-qator balandligi 30 (c), gap 10 → 2-qator y=40.
    assert_eq!((rel[3].0, rel[3].1), (0.0, 40.0));
    assert!(
        (rel[3].2 - (100.0 + 5.0 + 200.0 / 3.0)).abs() < 0.01,
        "span 2: {:?}",
        rel[3]
    );
    assert_eq!(rel[4].1, 40.0);
    assert_eq!(
        (rel[5].0, rel[5].1, rel[5].2),
        (0.0, 70.0, 310.0),
        "1 / -1 — butun qator"
    );
    assert_eq!(rel[1].3, 30.0, "align: stretch — qator balandligigacha");
    assert_eq!(g.3, 70.0, "f bo'sh: balandligi 0");
}

#[test]
fn auto_fill_minmax_and_place_items() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div").style("padding", "0").child(
            el("div")
                .attr("id", "g")
                .style("width", "350px")
                .style("display", "grid")
                .style(
                    "grid-template-columns",
                    "repeat(auto-fill, minmax(100px, 1fr))",
                )
                .style("gap", "10px")
                .style("place-items", "center")
                .child(cell("a").style("width", "40px"))
                .child(cell("b").style("width", "40px"))
                .child(cell("c").style("width", "40px"))
                .child(cell("d").style("width", "40px")),
        )
    }) else {
        return;
    };
    h.settle();
    let g = rects(&h, &["g"])[0];
    let r = rects(&h, &["a", "b", "c", "d"]);
    // (350 + 10) / 110 = 3 ustun, har biri (350 - 20) / 3 = 110.
    assert_eq!(r[0].0 - g.0, 35.0, "markazda");
    assert_eq!(r[1].0 - g.0, 120.0 + 35.0);
    assert_eq!(
        (r[3].0 - g.0, r[3].1 - g.1),
        (35.0, 30.0),
        "4-element — 2-qatorda"
    );
}
