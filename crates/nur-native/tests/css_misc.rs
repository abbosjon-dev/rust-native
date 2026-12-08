//! `-webkit-line-clamp`, `aspect-ratio`, `order`.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn clamps_to_two_lines_with_ellipsis() {
    let long =
        "Bu juda uzun izoh matni bo'lib u bir necha qatorga bo'linadi va oxiri ko'rinmasligi kerak";
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), move || {
        el("div")
            .style("padding", "0")
            .style("font-size", "16px")
            .style("line-height", "20px")
            .child(
                el("p")
                    .attr("id", "p")
                    .style("margin", "0")
                    .style("width", "150px")
                    .style("display", "-webkit-box")
                    .style("-webkit-box-orient", "vertical")
                    .style("-webkit-line-clamp", "2")
                    .style("overflow", "hidden")
                    .child(long),
            )
            .child(el("div").attr("id", "next").style("height", "4px"))
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let p = b.rect_of(b.find_by_attr("id", "p").unwrap()).unwrap();
    assert_eq!(p.h, 40.0, "ikki qator");
    assert_eq!(
        b.rect_of(b.find_by_attr("id", "next").unwrap()).unwrap().y,
        p.y + 40.0
    );
    let text = b.painted_text();
    assert!(text.contains('…'), "{text}");
    assert!(!text.contains("kerak"), "oxiri kesilgan: {text}");
}

#[test]
fn aspect_ratio_and_order() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 300), || {
        el("div")
            .style("padding", "0")
            .child(
                el("div")
                    .attr("id", "r")
                    .style("width", "160px")
                    .style("aspect-ratio", "16 / 9"),
            )
            .child(
                el("div")
                    .style("display", "flex")
                    .child(
                        el("div")
                            .attr("id", "x")
                            .style("width", "10px")
                            .style("order", "2"),
                    )
                    .child(el("div").attr("id", "y").style("width", "20px"))
                    .child(
                        el("div")
                            .attr("id", "z")
                            .style("width", "30px")
                            .style("order", "-1"),
                    ),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let r = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    assert_eq!(r("r").h, 90.0);
    let (x, y, z) = (r("x"), r("y"), r("z"));
    assert_eq!((z.x, y.x, x.x), (0.0, 30.0, 50.0), "order: z, y, x");
}
