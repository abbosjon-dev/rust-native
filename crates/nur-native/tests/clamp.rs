//! `clamp()`, `min()`, `max()` foizlar bilan — ota o'lchami ma'lum bo'lganda hisoblanadi.

use nur::el;
use nur_native::{Headless, Options};

fn width(parent: f32, w: &str) -> Option<f32> {
    let pw = format!("{parent}px");
    let w = w.to_owned();
    let h = Headless::new(&Options::new("t").ephemeral().size(1000, 200), move || {
        el("div").style("width", pw.as_str()).child(
            el("div")
                .attr("id", "x")
                .style("width", w.as_str())
                .style("height", "10px"),
        )
    })?;
    h.settle();
    let b = &h.backend;
    Some(b.rect_of(b.find_by_attr("id", "x")?)?.w)
}

#[test]
fn clamp_min_max() {
    let Some(w) = width(150.0, "clamp(100px, 50%, 300px)") else {
        return;
    };
    assert_eq!(w, 100.0, "pastki chegara");
    assert_eq!(width(400.0, "clamp(100px, 50%, 300px)"), Some(200.0));
    assert_eq!(
        width(800.0, "clamp(100px, 50%, 300px)"),
        Some(300.0),
        "yuqori chegara"
    );
    assert_eq!(width(200.0, "min(100%, 250px)"), Some(200.0));
    assert_eq!(width(600.0, "min(100%, 250px)"), Some(250.0));
    assert_eq!(width(600.0, "max(50%, 100px, 120px)"), Some(300.0));
    assert_eq!(width(100.0, "max(50%, 100px, 120px)"), Some(120.0));
    assert_eq!(
        width(500.0, "clamp(10px, 30px, 20px)"),
        Some(20.0),
        "px clamp"
    );
}

#[test]
fn fluid_font_size() {
    // 1000px oyna: 2vw = 20px; 20 + 16 = 36 → clamp(16, 36, 32) = 32.
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(1000, 200), || {
        el("div")
            .child(
                el("p")
                    .attr("id", "a")
                    .style("font-size", "clamp(16px, 2vw + 16px, 32px)")
                    .style("line-height", "1")
                    .child("A"),
            )
            .child(
                el("p")
                    .attr("id", "b")
                    .style("font-size", "max(16px, 1vw + 4px)")
                    .style("line-height", "1")
                    .child("B"),
            )
            .child(
                el("p")
                    .attr("id", "c")
                    .style("font-size", "32px")
                    .style("line-height", "1")
                    .child("C"),
            )
            .child(
                el("p")
                    .attr("id", "d")
                    .style("font-size", "16px")
                    .style("line-height", "1")
                    .child("D"),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let hgt = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap().h;
    assert_eq!(hgt("a"), hgt("c"), "36px → 32px gacha");
    assert_eq!(hgt("b"), hgt("d"), "14px → 16px dan kam emas");
}

#[test]
fn css_zoom() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(600, 400), || {
        el("div")
            .child(
                el("div")
                    .attr("id", "z")
                    .style("zoom", "2")
                    .style("width", "100px")
                    .child(
                        el("div")
                            .attr("id", "c")
                            .style("width", "50px")
                            .style("height", "20px")
                            .style("margin-left", "5px"),
                    )
                    .child(
                        el("p")
                            .attr("id", "t")
                            .style("font-size", "10px")
                            .child("Hi"),
                    ),
            )
            .child(
                el("div").style("zoom", "50%").child(
                    el("div")
                        .attr("id", "half")
                        .style("width", "80px")
                        .style("height", "8px"),
                ),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!(r("z").w, 200.0);
    let (z, c) = (r("z"), r("c"));
    assert_eq!((c.w, c.h, c.x - z.x), (100.0, 40.0, 10.0));
    assert_eq!((r("half").w, r("half").h), (40.0, 4.0));
    let hi = b.text_rects().into_iter().find(|t| t.0 == "Hi").unwrap().1;
    assert!(hi.h > 18.0, "{hi:?}");
}

#[test]
fn css_math_functions() {
    use nur::backend::Backend as _;
    let Some(h) = nur_native::Headless::new(
        &nur_native::Options::new("t").ephemeral().size(400, 300),
        || {
            nur::el("div")
                .child(nur::el("div").attr("id", "a"))
                .child(nur::el("div").attr("id", "b"))
                .child(nur::el("div").attr("id", "c"))
                .child(nur::el("div").attr("id", "d"))
                .child(nur::el("div").attr("id", "e"))
                .child(nur::el("div").attr("id", "f"))
        },
    ) else {
        return;
    };
    h.backend.add_stylesheet(
        "div div { height: 5px } \
         #a { width: round(up, 101px, 25px) } \
         #b { width: mod(130px, 50px) } \
         #c { width: abs(calc(10px - 50px)) } \
         #d { width: hypot(30px, 40px) } \
         #e { width: env(safe-area-inset-left, 77px) } \
         #f { width: round(2.6rem) }",
    );
    h.settle();
    let w = |id| {
        h.backend
            .rect_of(h.backend.find_by_attr("id", id).unwrap())
            .unwrap()
            .w
    };
    assert_eq!(w("a"), 125.0);
    assert_eq!(w("b"), 30.0);
    assert_eq!(w("c"), 40.0);
    assert_eq!(w("d"), 50.0);
    assert_eq!(w("e"), 77.0);
    assert_eq!(w("f"), 39.0);
}
