//! `align-content` (va `place-content`) ko'p qatorli flex konteynerda.

use nur::el;
use nur_native::{Headless, Options};

fn tops(ac: &str) -> Option<Vec<(f32, f32)>> {
    let ac = ac.to_owned();
    let h = Headless::new(&Options::new("t").ephemeral().size(400, 400), move || {
        let mut c = el("div")
            .style("display", "flex")
            .style("flex-wrap", "wrap")
            .style("width", "200px")
            .style("height", "300px");
        if !ac.is_empty() {
            c = c.style("align-content", ac.as_str());
        }
        for i in 0..4 {
            c = c.child(
                el("div")
                    .attr("id", format!("i{i}"))
                    .style("width", "100px")
                    .style("min-height", "50px"),
            );
        }
        el("div").child(c)
    })?;
    h.settle();
    let b = &h.backend;
    Some(
        (0..4)
            .map(|i| {
                let r = b
                    .rect_of(b.find_by_attr("id", &format!("i{i}")).unwrap())
                    .unwrap();
                (r.y, r.h)
            })
            .collect(),
    )
}

#[test]
fn align_content_modes() {
    let Some(normal) = tops("") else {
        return;
    };
    // normal = stretch: ikki qator 150px dan.
    assert_eq!(normal[0], (0.0, 150.0), "{normal:?}");
    assert_eq!(normal[2], (150.0, 150.0), "{normal:?}");
    let start = tops("flex-start").unwrap();
    assert_eq!((start[0], start[2]), ((0.0, 50.0), (50.0, 50.0)));
    let center = tops("center").unwrap();
    assert_eq!((center[0].0, center[2].0), (100.0, 150.0));
    let between = tops("space-between").unwrap();
    assert_eq!((between[0].0, between[2].0), (0.0, 250.0));
    let end = tops("end").unwrap();
    assert_eq!((end[0].0, end[2].0), (200.0, 250.0));
}

#[test]
fn grid_content_alignment() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("div").child(
            el("div")
                .style("display", "grid")
                .style("grid-template-columns", "50px 50px")
                .style("grid-auto-rows", "40px")
                .style("width", "300px")
                .style("height", "200px")
                .style("place-content", "center space-between")
                .child(el("div").attr("id", "a"))
                .child(el("div").attr("id", "b"))
                .child(el("div").attr("id", "c")),
        )
    }) else {
        return;
    };
    h.settle();
    let bk = &h.backend;
    let r = |id: &str| bk.rect_of(bk.find_by_attr("id", id).unwrap()).unwrap();
    let (a, b, c) = (r("a"), r("b"), r("c"));
    assert_eq!((a.x, b.x), (0.0, 250.0), "space-between ustunlar");
    // Ikki qator (80px) 200px ichida markazda: 60px dan.
    assert_eq!((a.y, c.y), (60.0, 100.0), "center qatorlar");
}

#[test]
fn grid_template_shorthand_and_dense() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(400, 400), || {
        el("div")
            .child(
                el("div")
                    .style("display", "grid")
                    .style("width", "300px")
                    .style(
                        "grid-template",
                        "\"hd hd\" 40px \"sb main\" 100px / 80px 1fr",
                    )
                    .child(el("div").attr("id", "hd").style("grid-area", "hd"))
                    .child(el("div").attr("id", "sb").style("grid-area", "sb"))
                    .child(el("div").attr("id", "main").style("grid-area", "main")),
            )
            .child(
                el("div")
                    .style("display", "grid")
                    .style("grid-template-columns", "repeat(3, 50px)")
                    .style("grid-auto-flow", "row dense")
                    .child(el("div").attr("id", "d1").style("height", "10px"))
                    .child(
                        el("div")
                            .attr("id", "d2")
                            .style("grid-column", "span 3")
                            .style("height", "10px"),
                    )
                    .child(el("div").attr("id", "d3").style("height", "10px")),
            )
    }) else {
        return;
    };
    h.settle();
    let bk = &h.backend;
    let r = |id: &str| bk.rect_of(bk.find_by_attr("id", id).unwrap()).unwrap();
    let (hd, sb, main) = (r("hd"), r("sb"), r("main"));
    assert_eq!((hd.w, hd.h), (300.0, 40.0), "{hd:?}");
    assert_eq!((sb.x, sb.y, sb.w, sb.h), (0.0, 40.0, 80.0, 100.0), "{sb:?}");
    assert_eq!((main.x, main.w), (80.0, 220.0));
    // dense: d3 birinchi qatordagi bo'sh joyga (d1 yonida) tushadi.
    let (d1, d3) = (r("d1"), r("d3"));
    assert_eq!(d3.y, d1.y, "dense");
    assert_eq!(d3.x, 50.0);
}

#[test]
fn grid_column_flow() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(600, 300), || {
        let mut g = el("div")
            .style("display", "grid")
            .style("grid-template-rows", "50px 50px")
            .style("grid-auto-flow", "column")
            .style("grid-auto-columns", "80px")
            .style("width", "500px");
        for i in 0..5 {
            g = g.child(el("div").attr("id", format!("c{i}")));
        }
        g.child(el("div").attr("id", "wide").style("grid-row", "span 2"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let pos = |id: &str| (r(id).x, r(id).y, r(id).w);
    let (x0, y0, _) = pos("c0");
    assert_eq!(pos("c1"), (x0, y0 + 50.0, 80.0));
    assert_eq!(pos("c2"), (x0 + 80.0, y0, 80.0));
    assert_eq!(pos("c4"), (x0 + 160.0, y0, 80.0));
    // c4 dan keyingi bo'sh katak (2-qator) ikki qatorli elementga sig'maydi — yangi ustun.
    assert_eq!((r("wide").x, r("wide").h), (x0 + 240.0, 100.0));
}

#[test]
fn subgrid_columns_align_across_rows() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(400, 300),
        || {
            let row = |id: &'static str, label: &'static str| {
                nur::el("div")
                    .attr("class", "row")
                    .child(nur::el("span").child(label))
                    .child(nur::el("span").attr("id", id).child("qiymat"))
            };
            nur::el("div")
                .attr("class", "g")
                .child(row("a", "Ism"))
                .child(row("b", "Juda uzun yorliq"))
        },
    ) else {
        return;
    };
    h.backend.add_stylesheet(
        ".g { display: grid; grid-template-columns: auto 1fr; column-gap: 10px; width: 400px } \
         .row { display: grid; grid-column: span 2; grid-template-columns: subgrid }",
    );
    h.settle();
    let x = |id| {
        h.backend
            .rect_of(h.backend.find_by_attr("id", id).unwrap())
            .unwrap()
            .x
    };
    let (a, b) = (x("a"), x("b"));
    assert!((a - b).abs() < 0.5, "qiymatlar bir ustunda: {a} {b}");
    assert!(a > 60.0, "eng uzun yorliqdan keyin: {a}");
}
