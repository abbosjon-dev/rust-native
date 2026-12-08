//! `position: relative` siljishi va `position: sticky`.

use nur::el;
use nur_native::{Headless, Options};

#[test]
fn relative_offsets_shift_paint_and_hits() {
    let Some(h) = Headless::new(&Options::new("t").ephemeral().size(300, 200), || {
        el("div")
            .style("padding", "0")
            .child(
                el("div")
                    .attr("id", "a")
                    .style("height", "20px")
                    .style("position", "relative")
                    .style("top", "10px")
                    .style("left", "20px")
                    .child(el("span").attr("id", "in").child("ichida")),
            )
            .child(el("div").attr("id", "b").style("height", "20px"))
            .child(
                el("div")
                    .attr("id", "c")
                    .style("height", "20px")
                    .style("position", "relative")
                    .style("bottom", "5px")
                    .style("right", "4px"),
            )
    }) else {
        return;
    };
    h.settle();
    let b = &h.backend;
    let rect = |id: &str| b.rect_of(b.find_by_attr("id", id).unwrap()).unwrap();
    let (a, bb, c) = (rect("a"), rect("b"), rect("c"));
    assert_eq!(
        (a.x - bb.x, a.y - bb.y),
        (20.0, -10.0),
        "a siljidi, b joyida"
    );
    let t = b.rect_of(b.find_text("ichida").unwrap()).unwrap();
    assert!(t.x >= a.x && t.y >= a.y, "bolasi ham birga: {t:?} {a:?}");
    assert_eq!((c.x - bb.x, c.y - bb.y), (-4.0, 15.0));
}
