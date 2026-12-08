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

#[test]
fn rows_templates_spans_and_explicit_placement() {
    // Muqaddas joy: chapda sidebar (2 qator), tepada header, pastda kontent.
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div").style("padding", "0").child(
            el("div")
                .attr("id", "g")
                .style("width", "300px")
                .style("height", "200px")
                .style("display", "grid")
                .style("grid-template-columns", "80px 1fr")
                .style("grid-template-rows", "50px 1fr")
                .style("gap", "10px")
                .child(el("div").attr("id", "side").style("grid-row", "1 / span 2"))
                .child(el("div").attr("id", "head"))
                .child(el("div").attr("id", "main"))
                .child(
                    el("div")
                        .attr("id", "corner")
                        .style("grid-area", "3 / 1 / 4 / 3")
                        .style("height", "15px"),
                ),
        )
    }) else {
        return;
    };
    h.settle();
    let g = rects(&h, &["g"])[0];
    let r = rects(&h, &["side", "head", "main", "corner"]);
    let rel: Vec<_> = r
        .iter()
        .map(|&(x, y, w, hh)| (x - g.0, y - g.1, w, hh))
        .collect();
    // 1fr qator: 200 - 50 - 15 - 2*10 = 115.
    assert_eq!(rel[0], (0.0, 0.0, 80.0, 175.0), "sidebar ikki qatorda");
    assert_eq!(rel[1], (90.0, 0.0, 210.0, 50.0), "header");
    assert_eq!(rel[2], (90.0, 60.0, 210.0, 115.0), "kontent — 1fr qator");
    assert_eq!(
        rel[3],
        (0.0, 185.0, 300.0, 15.0),
        "grid-area: yashirin 3-qator"
    );
}

#[test]
fn auto_rows_and_dense_cursor() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div").style("padding", "0").child(
            el("div")
                .attr("id", "g")
                .style("width", "300px")
                .style("display", "grid")
                .style("grid-template-columns", "repeat(3, 1fr)")
                .style("grid-auto-rows", "40px")
                .child(el("div").attr("id", "a").style("grid-column", "2 / span 2"))
                .child(el("div").attr("id", "b"))
                .child(el("div").attr("id", "c").style("grid-row", "span 2")),
        )
    }) else {
        return;
    };
    h.settle();
    let g = rects(&h, &["g"])[0];
    let r = rects(&h, &["a", "b", "c"]);
    let rel: Vec<_> = r
        .iter()
        .map(|&(x, y, w, hh)| (x - g.0, y - g.1, w, hh))
        .collect();
    assert_eq!((rel[0].0, rel[0].1), (100.0, 0.0), "a — 2-ustundan");
    assert_eq!(
        (rel[1].0, rel[1].1),
        (0.0, 40.0),
        "b — kursor a'dan keyin: keyingi qator"
    );
    assert_eq!(
        (rel[2].0, rel[2].1, rel[2].3),
        (100.0, 40.0, 80.0),
        "c — ikki qator"
    );
    assert_eq!(g.3, 120.0, "3 qator × 40px");
}

#[test]
fn named_template_areas() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 300), || {
        el("div").style("padding", "0").child(
            el("div")
                .attr("id", "g")
                .style("width", "300px")
                .style("display", "grid")
                .style("grid-template-columns", "100px 1fr")
                .style(
                    "grid-template-areas",
                    "\"head head\" \"nav main\" \"nav foot\"",
                )
                .child(
                    el("div")
                        .attr("id", "f")
                        .style("grid-area", "foot")
                        .style("height", "10px"),
                )
                .child(
                    el("div")
                        .attr("id", "m")
                        .style("grid-area", "main")
                        .style("height", "30px"),
                )
                .child(el("div").attr("id", "n").style("grid-area", "nav"))
                .child(
                    el("div")
                        .attr("id", "h")
                        .style("grid-area", "head")
                        .style("height", "20px"),
                ),
        )
    }) else {
        return;
    };
    h.settle();
    let g = rects(&h, &["g"])[0];
    let r = rects(&h, &["h", "n", "m", "f"]);
    let rel: Vec<_> = r
        .iter()
        .map(|&(x, y, w, hh)| (x - g.0, y - g.1, w, hh))
        .collect();
    assert_eq!(rel[0], (0.0, 0.0, 300.0, 20.0), "head — ikki ustun");
    assert_eq!(
        rel[1],
        (0.0, 20.0, 100.0, 40.0),
        "nav — ikki qator (30 + 10)"
    );
    assert_eq!(rel[2], (100.0, 20.0, 200.0, 30.0));
    assert_eq!(rel[3], (100.0, 50.0, 200.0, 10.0));
}
